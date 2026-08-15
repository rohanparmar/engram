//! Localhost event-linked evidence catalog composition.

use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::http::{header, HeaderValue, Method, Request, StatusCode, Uri};
use engram_core::event::EVIDENCE_OBJECT_TYPE_URL;
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, PrivacyClass as EventPrivacyClass,
};
use engram_evidence::{
    ContentSha256, EvidenceId, LocalLocator, PrivacyClass, ResolvedEvidence, StableLocator,
    MCAP_SELECTOR_PROFILE,
};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalog, EvidenceCatalogError,
    EvidenceOperation, InMemoryMcapCatalogStore, IndexMcap, LocalMcapSource, ReadCapability,
};
use engram_mcap_adapter::projection::{
    project_exact_messages, ExactMcapProjection, ExactMessageCoordinate, ProjectionError,
    ProjectionLimits,
};
use engram_mcap_adapter::{read_indexed_file, AdapterByteSha256, IndexError, IndexLimits};
use http_body_util::{BodyExt as _, Collected, Empty, LengthLimitError, Limited};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use prost::Message;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use uuid::Uuid;

const MANIFEST_PROFILE: &str = "engram.local-evidence-catalog/v0";
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_MANIFEST_ENTRIES: usize = 4_096;
const CAPABILITY_HASH_CONTEXT: &str = "engram.local-evidence-catalog.read-capability.v1";
const MINIMUM_CAPABILITY_BYTES: usize = 32;
const MAXIMUM_CAPABILITY_BYTES: usize = 256;
const MAX_INSPECTOR_EVIDENCE_MESSAGES: usize = 256;
const MAX_HUB_EVIDENCE_RESPONSE_BYTES: usize = 512 * 1024;
pub(crate) const MAX_RERUN_PROJECTION_BYTES: u64 = 64 * 1024 * 1024;

type LocalCatalog =
    EvidenceCatalog<LocalMcapSource, LocalCandidatePolicy, InMemoryMcapCatalogStore>;

/// Configured local-only evidence catalog used by the Inspector route.
pub(crate) struct EventEvidence {
    context: EvidenceAccessContext,
    catalog: Mutex<LocalCatalog>,
    authorities: HashMap<EvidenceId, LocalObjectAuthority>,
    capability_hash: [u8; 32],
    evidence_root: PathBuf,
    index_limits: IndexLimits,
}

/// Server-side Inspector client for the localhost Hub evidence endpoint.
pub(crate) struct HubEventEvidence {
    origin: String,
    client: Client<HttpConnector, Empty<Bytes>>,
    hub_capability: HeaderValue,
    browser_capability_hash: [u8; 32],
    request_timeout: Duration,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExactMcapProjectionError {
    Missing,
    Unavailable,
    InvalidStoredState,
    ResourceLimit,
    ContentChanged,
}

impl EventEvidence {
    /// Loads and indexes one bounded, server-owned local catalog manifest.
    pub(crate) async fn load(
        manifest_path: &Path,
        evidence_root: &Path,
        limits: IndexLimits,
        capability: &str,
    ) -> Result<Arc<Self>, String> {
        if !valid_local_capability(capability) {
            return Err("local evidence capability is invalid".to_owned());
        }
        let metadata = fs::metadata(manifest_path)
            .map_err(|_| "local evidence catalog manifest is unavailable".to_owned())?;
        if !metadata.is_file() || metadata.len() > MAX_MANIFEST_BYTES {
            return Err("local evidence catalog manifest is invalid".to_owned());
        }
        let bytes = fs::read(manifest_path)
            .map_err(|_| "local evidence catalog manifest is unavailable".to_owned())?;
        let byte_len = u64::try_from(bytes.len())
            .map_err(|_| "local evidence catalog manifest is invalid".to_owned())?;
        if byte_len > MAX_MANIFEST_BYTES {
            return Err("local evidence catalog manifest is invalid".to_owned());
        }
        let manifest: LocalCatalogManifest = serde_json::from_slice(&bytes)
            .map_err(|_| "local evidence catalog manifest is invalid".to_owned())?;
        if manifest.profile != MANIFEST_PROFILE
            || manifest.entries.is_empty()
            || manifest.entries.len() > MAX_MANIFEST_ENTRIES
        {
            return Err("local evidence catalog manifest is invalid".to_owned());
        }

        let context = EvidenceAccessContext::new(
            parse_uuid(&manifest.tenant_id)?,
            parse_uuid(&manifest.site_id)?,
            parse_uuid(&manifest.actor_id)?,
            &manifest.purpose,
        )
        .map_err(|_| "local evidence catalog access context is invalid".to_owned())?;
        let source = LocalMcapSource::new(&manifest.root_id, evidence_root, limits.clone())
            .map_err(|_| "local evidence catalog root is invalid".to_owned())?;

        let mut entries = Vec::with_capacity(manifest.entries.len());
        let mut authorized = HashMap::with_capacity(manifest.entries.len());
        for entry in manifest.entries {
            let evidence_id = EvidenceId::new(parse_uuid(&entry.evidence_id)?);
            let locator = StableLocator::Local(
                LocalLocator::new(&manifest.root_id, &entry.relative_path)
                    .map_err(|_| "local evidence catalog entry is invalid".to_owned())?,
            );
            let expected_content = parse_digest(&entry.content_sha256)?;
            let privacy = parse_privacy(&entry.privacy_class)?;
            if authorized
                .insert(evidence_id, (locator.clone(), privacy))
                .is_some()
            {
                return Err("local evidence catalog contains a duplicate identity".to_owned());
            }
            entries.push(IndexMcap {
                evidence_id,
                locator,
                expected_content: Some(expected_content),
                privacy,
            });
        }

        let policy = LocalCandidatePolicy {
            context: context.clone(),
            entries: authorized,
        };
        let mut catalog = EvidenceCatalog::with_policy(source, policy);
        let mut authorities = HashMap::with_capacity(entries.len());
        for entry in &entries {
            let receipt = catalog
                .index_mcap(&context, entry, &ReadCapability::CatalogLocator)
                .await
                .map_err(|_| "local evidence catalog entry could not be indexed".to_owned())?;
            authorities.insert(
                entry.evidence_id,
                LocalObjectAuthority {
                    content: receipt.content(),
                    file_bytes: receipt.file_bytes(),
                    privacy: entry.privacy,
                },
            );
        }
        Ok(Arc::new(Self {
            context,
            catalog: Mutex::new(catalog),
            authorities,
            capability_hash: blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
            evidence_root: evidence_root.to_owned(),
            index_limits: limits,
        }))
    }

    pub(crate) fn authorize_capability(&self, capability: &str) -> bool {
        valid_local_capability(capability)
            && constant_time_eq(
                &blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
                &self.capability_hash,
            )
    }

    pub(crate) async fn open(
        &self,
        exact_event_wire: &[u8],
        event: &EventEnvelope,
        reference_ordinal: usize,
    ) -> Result<EventEvidenceResponse, EvidenceCatalogError> {
        let reference = event
            .evidence_refs
            .get(reference_ordinal)
            .ok_or(EvidenceCatalogError::InvalidReference)?;
        let selection = selection_response(reference)?;
        let resolved = self
            .resolve(exact_event_wire, event, reference_ordinal)
            .await?;
        let event_id: [u8; 16] = event
            .event_id
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceCatalogError::InvalidReference)?;
        Ok(EventEvidenceResponse {
            event_id: Uuid::from_bytes(event_id).to_string(),
            reference_ordinal: reference_ordinal.to_string(),
            evidence_id: Uuid::from_bytes(*resolved.evidence_id().as_bytes()).to_string(),
            selector_profile: MCAP_SELECTOR_PROFILE,
            content_sha256: hex(resolved.content().as_bytes()),
            file_bytes: resolved.file_bytes().to_string(),
            privacy_class: privacy_name(resolved.privacy()),
            topic: resolved.topic().to_owned(),
            selection,
            messages: resolved
                .messages()
                .iter()
                .map(|message| EventEvidenceMessageResponse {
                    message_ordinal: message.message_order().to_string(),
                    channel_message_ordinal: message.channel_message_order().to_string(),
                    channel_id: message.channel_id().get().to_string(),
                    log_time_ns: message.log_time_ns().to_string(),
                    publish_time_ns: message.publish_time_ns().to_string(),
                })
                .collect(),
        })
    }

    /// Resolves and materializes only the signed exact MCAP messages required
    /// by the native Rerun handoff. Source paths remain inside this local
    /// catalog boundary and are never returned to the Viewer adapter.
    /// Keeps `guard` alive inside the blocking projection once that work has
    /// started, even if the caller's asynchronous request is cancelled.
    pub(crate) async fn project_exact_mcap_guarded<Guard: Send + 'static>(
        &self,
        exact_event_wire: &[u8],
        reference_ordinal: u8,
        guard: Guard,
    ) -> Result<(ExactMcapProjection, Guard), ExactMcapProjectionError> {
        let event = EventEnvelope::decode(exact_event_wire)
            .map_err(|_| ExactMcapProjectionError::InvalidStoredState)?;
        let resolved = self
            .resolve(exact_event_wire, &event, usize::from(reference_ordinal))
            .await
            .map_err(map_exact_projection_catalog_error)?;
        let StableLocator::Local(locator) = resolved.locator() else {
            return Err(ExactMcapProjectionError::InvalidStoredState);
        };

        let root = self.evidence_root.clone();
        let relative_path = PathBuf::from(locator.relative_path());
        let expected_source_sha256 = AdapterByteSha256::from_bytes(*resolved.content().as_bytes());
        let selected_messages = resolved.messages().to_vec();
        let index_limits = self.index_limits.clone();
        let (projection, guard) = tokio::task::spawn_blocking(move || {
            let projection = (|| {
                let source = read_indexed_file(
                    &root,
                    &relative_path,
                    Some(expected_source_sha256),
                    &index_limits,
                )
                .map_err(|error| map_exact_projection_index_error(&error))?;
                let coordinates = selected_messages
                    .iter()
                    .map(|selected| {
                        let ordinal = usize::try_from(selected.message_order())
                            .map_err(|_| ExactMcapProjectionError::InvalidStoredState)?;
                        let raw = source
                            .index()
                            .messages
                            .get(ordinal)
                            .filter(|raw| {
                                raw.message_ordinal == selected.message_order()
                                    && raw.channel_message_ordinal
                                        == selected.channel_message_order()
                                    && raw.channel_id == selected.channel_id().get()
                                    && raw.log_time_ns == selected.log_time_ns()
                                    && raw.publish_time_ns == selected.publish_time_ns()
                            })
                            .ok_or(ExactMcapProjectionError::InvalidStoredState)?;
                        Ok(ExactMessageCoordinate {
                            record_ordinal: raw.record_ordinal,
                            message_ordinal: raw.message_ordinal,
                            channel_message_ordinal: raw.channel_message_ordinal,
                            channel_id: raw.channel_id,
                            sequence: raw.sequence,
                            log_time_ns: raw.log_time_ns,
                            publish_time_ns: raw.publish_time_ns,
                            data_bytes: raw.data_bytes,
                            data_byte_sha256: raw.data_byte_sha256,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                project_exact_messages(
                    source.bytes(),
                    expected_source_sha256,
                    &coordinates,
                    &index_limits,
                    &ProjectionLimits {
                        max_selected_messages: MAX_INSPECTOR_EVIDENCE_MESSAGES as u64,
                        max_output_bytes: MAX_RERUN_PROJECTION_BYTES,
                    },
                )
                .map_err(map_exact_projection_error)
            })();
            (projection, guard)
        })
        .await
        .map_err(|_| ExactMcapProjectionError::Unavailable)?;
        projection.map(|projection| (projection, guard))
    }

    async fn resolve(
        &self,
        exact_event_wire: &[u8],
        event: &EventEnvelope,
        reference_ordinal: usize,
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        if event.tenant_id.as_slice() != self.context.tenant_id()
            || event.site_id.as_slice() != self.context.site_id()
        {
            return Err(EvidenceCatalogError::ScopeMismatch);
        }
        let reference = event
            .evidence_refs
            .get(reference_ordinal)
            .ok_or(EvidenceCatalogError::InvalidReference)?;
        let evidence_id = EvidenceId::new(
            reference
                .evidence_id
                .as_slice()
                .try_into()
                .map_err(|_| EvidenceCatalogError::InvalidReference)?,
        );
        let authority = self
            .authorities
            .get(&evidence_id)
            .ok_or(EvidenceCatalogError::NotFound)?;
        validate_parent(event, evidence_id, *authority)?;
        let resolved = self
            .catalog
            .lock()
            .await
            .open_event_reference(
                &self.context,
                exact_event_wire,
                event,
                reference_ordinal,
                &ReadCapability::CatalogLocator,
            )
            .await?;
        validate_response_message_count(resolved.messages().len())?;
        Ok(resolved)
    }
}

impl HubEventEvidence {
    pub(crate) fn new(
        origin: &str,
        browser_capability: &str,
        hub_capability: &str,
        request_timeout: Duration,
    ) -> Result<Arc<Self>, String> {
        if !valid_local_capability(browser_capability) || !valid_local_capability(hub_capability) {
            return Err("Inspector and Hub evidence capabilities are invalid".to_owned());
        }
        if constant_time_eq(browser_capability.as_bytes(), hub_capability.as_bytes()) {
            return Err("Inspector and Hub evidence capabilities must be distinct".to_owned());
        }
        if request_timeout.is_zero() {
            return Err("Hub evidence request timeout is invalid".to_owned());
        }
        let origin = validate_hub_origin(origin)?;
        let mut hub_capability = HeaderValue::from_str(hub_capability)
            .map_err(|_| "Hub evidence capability is invalid".to_owned())?;
        hub_capability.set_sensitive(true);
        let mut connector = HttpConnector::new();
        connector.enforce_http(true);
        connector.set_connect_timeout(Some(request_timeout));
        let mut client_builder = Client::builder(TokioExecutor::new());
        client_builder.retry_canceled_requests(false);
        let client = client_builder.build(connector);
        Ok(Arc::new(Self {
            origin,
            client,
            hub_capability,
            browser_capability_hash: blake3::derive_key(
                CAPABILITY_HASH_CONTEXT,
                browser_capability.as_bytes(),
            ),
            request_timeout,
        }))
    }

    pub(crate) fn authorize_capability(&self, capability: &str) -> bool {
        valid_local_capability(capability)
            && constant_time_eq(
                &blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
                &self.browser_capability_hash,
            )
    }

    pub(crate) async fn open(
        &self,
        event_id: Uuid,
        reference_ordinal: u8,
    ) -> Result<EventEvidenceResponse, EvidenceCatalogError> {
        let uri = format!(
            "{}/v1/events/{event_id}/evidence/{reference_ordinal}",
            self.origin
        )
        .parse::<Uri>()
        .map_err(|_| EvidenceCatalogError::InvalidSource)?;
        let request = Request::builder()
            .method(Method::GET)
            .uri(uri)
            .header(header::ACCEPT, "application/json")
            .header("x-engram-evidence-capability", self.hub_capability.clone())
            .body(Empty::new())
            .map_err(|_| EvidenceCatalogError::InvalidCapability)?;
        let response_bytes = tokio::time::timeout(self.request_timeout, async {
            let response = self
                .client
                .request(request)
                .await
                .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
            if response.status() != StatusCode::OK {
                return Err(map_hub_status(response.status()));
            }
            if response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .is_none_or(|value| value != "application/json")
            {
                return Err(EvidenceCatalogError::InvalidSource);
            }
            Limited::new(response.into_body(), MAX_HUB_EVIDENCE_RESPONSE_BYTES)
                .collect()
                .await
                .map(Collected::to_bytes)
                .map_err(|error| map_hub_body_error(error.as_ref()))
        })
        .await
        .map_err(|_| EvidenceCatalogError::StorageUnavailable)??;
        let response: HubEvidenceResponse = serde_json::from_slice(&response_bytes)
            .map_err(|_| EvidenceCatalogError::InvalidSource)?;
        response.validate(event_id, reference_ordinal)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HubEvidenceResponse {
    event_id: String,
    reference_ordinal: String,
    evidence_id: String,
    selector_profile: String,
    content_sha256: String,
    file_bytes: String,
    privacy_class: String,
    topic: String,
    selection: HubEvidenceSelectionResponse,
    messages: Vec<HubEvidenceMessageResponse>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HubEvidenceSelectionResponse {
    start_time_ns: Option<String>,
    end_time_exclusive_ns: Option<String>,
    frame_start: Option<String>,
    frame_end_exclusive: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HubEvidenceMessageResponse {
    message_ordinal: String,
    channel_message_ordinal: String,
    channel_id: String,
    log_time_ns: String,
    publish_time_ns: String,
}

#[derive(Clone, Copy)]
struct HubSelectionBounds {
    start_time_ns: Option<u64>,
    end_time_exclusive_ns: Option<u64>,
    frame_start: Option<u64>,
    frame_end_exclusive: Option<u64>,
}

impl HubEvidenceResponse {
    fn validate(
        self,
        requested_event_id: Uuid,
        requested_ordinal: u8,
    ) -> Result<EventEvidenceResponse, EvidenceCatalogError> {
        if self.event_id != requested_event_id.to_string()
            || self.reference_ordinal != requested_ordinal.to_string()
            || !is_canonical_uuid_v7(&self.evidence_id)
            || self.selector_profile != MCAP_SELECTOR_PROFILE
            || !is_lower_sha256(&self.content_sha256)
            || canonical_u64(&self.file_bytes).is_none_or(|bytes| bytes == 0)
            || !valid_topic(&self.topic)
            || self.messages.is_empty()
            || self.messages.len() > MAX_INSPECTOR_EVIDENCE_MESSAGES
        {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        let privacy_class =
            canonical_privacy(&self.privacy_class).ok_or(EvidenceCatalogError::InvalidSource)?;
        let selection = validate_hub_selection(&self.selection)?;
        validate_hub_messages(&self.messages, selection)?;
        Ok(EventEvidenceResponse {
            event_id: self.event_id,
            reference_ordinal: self.reference_ordinal,
            evidence_id: self.evidence_id,
            selector_profile: MCAP_SELECTOR_PROFILE,
            content_sha256: self.content_sha256,
            file_bytes: self.file_bytes,
            privacy_class,
            topic: self.topic,
            selection: EventEvidenceSelectionResponse {
                start_time_ns: self.selection.start_time_ns,
                end_time_exclusive_ns: self.selection.end_time_exclusive_ns,
                frame_start: self.selection.frame_start,
                frame_end_exclusive: self.selection.frame_end_exclusive,
            },
            messages: self
                .messages
                .into_iter()
                .map(|message| EventEvidenceMessageResponse {
                    message_ordinal: message.message_ordinal,
                    channel_message_ordinal: message.channel_message_ordinal,
                    channel_id: message.channel_id,
                    log_time_ns: message.log_time_ns,
                    publish_time_ns: message.publish_time_ns,
                })
                .collect(),
        })
    }
}

fn validate_hub_origin(origin: &str) -> Result<String, String> {
    let uri = origin
        .parse::<Uri>()
        .map_err(|_| "Hub evidence origin is invalid".to_owned())?;
    if uri.scheme_str() != Some("http") || uri.query().is_some() || !matches!(uri.path(), "" | "/")
    {
        return Err("Hub evidence origin must be an HTTP loopback origin".to_owned());
    }
    let address = uri
        .authority()
        .and_then(|authority| authority.as_str().parse::<SocketAddr>().ok())
        .filter(|address| address.ip().is_loopback() && address.port() != 0)
        .ok_or_else(|| "Hub evidence origin must be an HTTP loopback origin".to_owned())?;
    Ok(format!("http://{address}"))
}

const fn map_hub_status(status: StatusCode) -> EvidenceCatalogError {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => EvidenceCatalogError::InvalidCapability,
        StatusCode::NOT_FOUND => EvidenceCatalogError::NotFound,
        StatusCode::CONFLICT => EvidenceCatalogError::ContentChanged,
        StatusCode::PAYLOAD_TOO_LARGE => EvidenceCatalogError::LimitExceeded,
        StatusCode::SERVICE_UNAVAILABLE => EvidenceCatalogError::StorageUnavailable,
        _ => EvidenceCatalogError::InvalidSource,
    }
}

fn map_hub_body_error(
    error: &(dyn std::error::Error + Send + Sync + 'static),
) -> EvidenceCatalogError {
    if error.is::<LengthLimitError>() {
        EvidenceCatalogError::LimitExceeded
    } else {
        EvidenceCatalogError::StorageUnavailable
    }
}

fn validate_hub_selection(
    selection: &HubEvidenceSelectionResponse,
) -> Result<HubSelectionBounds, EvidenceCatalogError> {
    let start = optional_canonical_u64(selection.start_time_ns.as_deref())?;
    let end = optional_canonical_u64(selection.end_time_exclusive_ns.as_deref())?;
    let frame_start = optional_canonical_u64(selection.frame_start.as_deref())?;
    let frame_end = optional_canonical_u64(selection.frame_end_exclusive.as_deref())?;
    if end.is_some_and(|end| start.is_none_or(|start| end <= start))
        || frame_end.is_some_and(|end| frame_start.is_none_or(|start| end <= start))
    {
        return Err(EvidenceCatalogError::InvalidSource);
    }
    Ok(HubSelectionBounds {
        start_time_ns: start,
        end_time_exclusive_ns: end,
        frame_start,
        frame_end_exclusive: frame_end,
    })
}

fn validate_hub_messages(
    messages: &[HubEvidenceMessageResponse],
    selection: HubSelectionBounds,
) -> Result<(), EvidenceCatalogError> {
    let mut previous_message = None;
    let mut previous_channel_message = None;
    let mut expected_channel = None;
    for message in messages {
        let message_ordinal =
            canonical_u64(&message.message_ordinal).ok_or(EvidenceCatalogError::InvalidSource)?;
        let channel_message_ordinal = canonical_u64(&message.channel_message_ordinal)
            .ok_or(EvidenceCatalogError::InvalidSource)?;
        let channel_id = message
            .channel_id
            .parse::<u16>()
            .ok()
            .filter(|value| *value != 0)
            .filter(|value| value.to_string() == message.channel_id)
            .ok_or(EvidenceCatalogError::InvalidSource)?;
        let log_time_ns =
            canonical_u64(&message.log_time_ns).ok_or(EvidenceCatalogError::InvalidSource)?;
        let _ =
            canonical_u64(&message.publish_time_ns).ok_or(EvidenceCatalogError::InvalidSource)?;
        if previous_message.is_some_and(|previous| message_ordinal <= previous)
            || previous_channel_message.is_some_and(|previous| channel_message_ordinal <= previous)
            || expected_channel.is_some_and(|expected| channel_id != expected)
            || !within_hub_selection(
                log_time_ns,
                selection.start_time_ns,
                selection.end_time_exclusive_ns,
            )
            || !within_hub_selection(
                channel_message_ordinal,
                selection.frame_start,
                selection.frame_end_exclusive,
            )
        {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        previous_message = Some(message_ordinal);
        previous_channel_message = Some(channel_message_ordinal);
        expected_channel = Some(channel_id);
    }
    Ok(())
}

const fn within_hub_selection(value: u64, start: Option<u64>, end: Option<u64>) -> bool {
    match (start, end) {
        (None, None) => true,
        (Some(start), None) => value == start,
        (Some(start), Some(end)) => value >= start && value < end,
        (None, Some(_)) => false,
    }
}

fn optional_canonical_u64(value: Option<&str>) -> Result<Option<u64>, EvidenceCatalogError> {
    value
        .map(|value| canonical_u64(value).ok_or(EvidenceCatalogError::InvalidSource))
        .transpose()
}

fn canonical_u64(value: &str) -> Option<u64> {
    value
        .parse::<u64>()
        .ok()
        .filter(|parsed| parsed.to_string() == value)
}

fn is_canonical_uuid_v7(value: &str) -> bool {
    Uuid::parse_str(value)
        .is_ok_and(|uuid| uuid.get_version_num() == 7 && uuid.hyphenated().to_string() == value)
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn canonical_privacy(value: &str) -> Option<&'static str> {
    match value {
        "PUBLIC" => Some("PUBLIC"),
        "SITE_INTERNAL" => Some("SITE_INTERNAL"),
        "PERSONAL" => Some("PERSONAL"),
        "SENSITIVE_PERSONAL" => Some("SENSITIVE_PERSONAL"),
        "RESTRICTED_OPERATIONAL" => Some("RESTRICTED_OPERATIONAL"),
        "SAFETY_CRITICAL" => Some("SAFETY_CRITICAL"),
        _ => None,
    }
}

fn valid_topic(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1_024
        && !value.bytes().any(|byte| byte.is_ascii_control())
        && value.trim_matches(char::is_whitespace) == value
}

const fn map_exact_projection_catalog_error(
    error: EvidenceCatalogError,
) -> ExactMcapProjectionError {
    match error {
        EvidenceCatalogError::NotFound
        | EvidenceCatalogError::InvalidReference
        | EvidenceCatalogError::SelectionEmpty
        | EvidenceCatalogError::PolicyDenied
        | EvidenceCatalogError::ScopeMismatch => ExactMcapProjectionError::Missing,
        EvidenceCatalogError::LimitExceeded => ExactMcapProjectionError::ResourceLimit,
        EvidenceCatalogError::ContentChanged
        | EvidenceCatalogError::CatalogConflict
        | EvidenceCatalogError::SelectionAmbiguous
        | EvidenceCatalogError::Corrupt => ExactMcapProjectionError::ContentChanged,
        EvidenceCatalogError::StorageUnavailable => ExactMcapProjectionError::Unavailable,
        EvidenceCatalogError::InvalidContext
        | EvidenceCatalogError::InvalidCapability
        | EvidenceCatalogError::InvalidSource
        | EvidenceCatalogError::UnsupportedSource => ExactMcapProjectionError::InvalidStoredState,
    }
}

fn map_exact_projection_index_error(error: &IndexError) -> ExactMcapProjectionError {
    match error {
        IndexError::LimitExceeded(_) => ExactMcapProjectionError::ResourceLimit,
        IndexError::SourceChanged | IndexError::HashMismatch | IndexError::SizeMismatch => {
            ExactMcapProjectionError::ContentChanged
        }
        IndexError::Corrupt(_)
        | IndexError::DuplicateDefinition(_)
        | IndexError::UnsupportedCompression => ExactMcapProjectionError::InvalidStoredState,
        IndexError::Path(_) | IndexError::ReadFailed | IndexError::UnsupportedPlatform => {
            ExactMcapProjectionError::Unavailable
        }
    }
}

fn map_exact_projection_error(error: ProjectionError) -> ExactMcapProjectionError {
    match error {
        ProjectionError::SelectionLimitExceeded | ProjectionError::OutputLimitExceeded => {
            ExactMcapProjectionError::ResourceLimit
        }
        ProjectionError::SourceRejected(error) => map_exact_projection_index_error(&error),
        ProjectionError::EmptySelection
        | ProjectionError::DuplicateCoordinate
        | ProjectionError::CoordinateMismatch
        | ProjectionError::OutputRejected
        | ProjectionError::VerificationFailed => ExactMcapProjectionError::InvalidStoredState,
    }
}

pub(crate) fn valid_local_capability(capability: &str) -> bool {
    (MINIMUM_CAPABILITY_BYTES..=MAXIMUM_CAPABILITY_BYTES).contains(&capability.len())
        && capability.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
}

#[derive(Clone, Copy)]
struct LocalObjectAuthority {
    content: ContentSha256,
    file_bytes: u64,
    privacy: PrivacyClass,
}

#[derive(Clone)]
struct LocalCandidatePolicy {
    context: EvidenceAccessContext,
    entries: HashMap<EvidenceId, (StableLocator, PrivacyClass)>,
}

impl EvidenceAccessPolicy for LocalCandidatePolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool {
        context == &self.context && self.entries.contains_key(&evidence_id)
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && self
                .entries
                .get(&evidence_id)
                .is_some_and(|(_, expected)| *expected == privacy)
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && self
                .entries
                .get(&evidence_id)
                .is_some_and(|(expected, _)| expected == locator)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalCatalogManifest {
    profile: String,
    root_id: String,
    tenant_id: String,
    site_id: String,
    actor_id: String,
    purpose: String,
    entries: Vec<LocalCatalogEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalCatalogEntry {
    evidence_id: String,
    relative_path: String,
    content_sha256: String,
    privacy_class: String,
}

#[derive(Serialize)]
pub(crate) struct EventEvidenceResponse {
    event_id: String,
    reference_ordinal: String,
    evidence_id: String,
    selector_profile: &'static str,
    content_sha256: String,
    file_bytes: String,
    privacy_class: &'static str,
    topic: String,
    selection: EventEvidenceSelectionResponse,
    messages: Vec<EventEvidenceMessageResponse>,
}

#[derive(Serialize)]
struct EventEvidenceSelectionResponse {
    start_time_ns: Option<String>,
    end_time_exclusive_ns: Option<String>,
    frame_start: Option<String>,
    frame_end_exclusive: Option<String>,
}

#[derive(Serialize)]
struct EventEvidenceMessageResponse {
    message_ordinal: String,
    channel_message_ordinal: String,
    channel_id: String,
    log_time_ns: String,
    publish_time_ns: String,
}

fn parse_uuid(value: &str) -> Result<[u8; 16], String> {
    Uuid::parse_str(value)
        .map(|value| *value.as_bytes())
        .map_err(|_| "local evidence catalog UUID is invalid".to_owned())
}

fn parse_digest(value: &str) -> Result<ContentSha256, String> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("local evidence catalog digest is invalid".to_owned());
    }
    let mut bytes = [0_u8; 32];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let pair = std::str::from_utf8(pair)
            .map_err(|_| "local evidence catalog digest is invalid".to_owned())?;
        bytes[index] = u8::from_str_radix(pair, 16)
            .map_err(|_| "local evidence catalog digest is invalid".to_owned())?;
    }
    Ok(ContentSha256::from_bytes(bytes))
}

fn parse_privacy(value: &str) -> Result<PrivacyClass, String> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err("local evidence catalog privacy class is invalid".to_owned()),
    }
}

fn validate_parent(
    event: &EventEnvelope,
    evidence_id: EvidenceId,
    authority: LocalObjectAuthority,
) -> Result<(), EvidenceCatalogError> {
    let payload = event
        .payload
        .as_ref()
        .filter(|payload| payload.type_url == EVIDENCE_OBJECT_TYPE_URL)
        .ok_or(EvidenceCatalogError::CatalogConflict)?;
    let object = EvidenceObject::decode(payload.value.as_slice())
        .map_err(|_| EvidenceCatalogError::CatalogConflict)?;
    let parent_evidence_id = EvidenceId::new(
        object
            .evidence_id
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceCatalogError::CatalogConflict)?,
    );
    if parent_evidence_id != evidence_id
        || object.site_id != event.site_id
        || object.kind != EvidenceKind::Mcap as i32
        || object.sha256.as_slice() != authority.content.as_bytes()
        || object.byte_size != authority.file_bytes
        || event_privacy(object.privacy_class) != Some(authority.privacy)
    {
        return Err(EvidenceCatalogError::CatalogConflict);
    }
    Ok(())
}

fn selection_response(
    reference: &engram_core::proto::EvidenceReference,
) -> Result<EventEvidenceSelectionResponse, EvidenceCatalogError> {
    Ok(EventEvidenceSelectionResponse {
        start_time_ns: reference
            .start_time
            .as_ref()
            .map(timestamp_ns)
            .transpose()?
            .map(|value| value.to_string()),
        end_time_exclusive_ns: reference
            .end_time
            .as_ref()
            .map(timestamp_ns)
            .transpose()?
            .map(|value| value.to_string()),
        frame_start: reference.frame_start.map(|value| value.to_string()),
        frame_end_exclusive: reference.frame_end.map(|value| value.to_string()),
    })
}

fn timestamp_ns(value: &prost_types::Timestamp) -> Result<u64, EvidenceCatalogError> {
    let seconds =
        u64::try_from(value.seconds).map_err(|_| EvidenceCatalogError::InvalidReference)?;
    let nanos = u32::try_from(value.nanos).map_err(|_| EvidenceCatalogError::InvalidReference)?;
    if nanos >= 1_000_000_000 {
        return Err(EvidenceCatalogError::InvalidReference);
    }
    seconds
        .checked_mul(1_000_000_000)
        .and_then(|value| value.checked_add(u64::from(nanos)))
        .ok_or(EvidenceCatalogError::InvalidReference)
}

fn event_privacy(value: i32) -> Option<PrivacyClass> {
    match EventPrivacyClass::try_from(value).ok()? {
        EventPrivacyClass::Public => Some(PrivacyClass::Public),
        EventPrivacyClass::SiteInternal => Some(PrivacyClass::SiteInternal),
        EventPrivacyClass::Personal => Some(PrivacyClass::Personal),
        EventPrivacyClass::SensitivePersonal => Some(PrivacyClass::SensitivePersonal),
        EventPrivacyClass::RestrictedOperational => Some(PrivacyClass::RestrictedOperational),
        EventPrivacyClass::SafetyCritical => Some(PrivacyClass::SafetyCritical),
        EventPrivacyClass::Unspecified => None,
    }
}

const fn privacy_name(value: PrivacyClass) -> &'static str {
    match value {
        PrivacyClass::Public => "PUBLIC",
        PrivacyClass::SiteInternal => "SITE_INTERNAL",
        PrivacyClass::Personal => "PERSONAL",
        PrivacyClass::SensitivePersonal => "SENSITIVE_PERSONAL",
        PrivacyClass::RestrictedOperational => "RESTRICTED_OPERATIONAL",
        PrivacyClass::SafetyCritical => "SAFETY_CRITICAL",
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(encoded, "{byte:02x}").expect("writing to String cannot fail");
    }
    encoded
}

fn validate_response_message_count(count: usize) -> Result<(), EvidenceCatalogError> {
    if count > MAX_INSPECTOR_EVIDENCE_MESSAGES {
        return Err(EvidenceCatalogError::LimitExceeded);
    }
    Ok(())
}

pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0_u8, |difference, (left, right)| {
            difference | (left ^ right)
        })
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROWSER_CAPABILITY: &str = "browser-evidence-capability-0123456789abcdef";
    const HUB_CAPABILITY: &str = "server-hub-evidence-capability-0123456789abcdef";

    #[test]
    fn inspector_response_message_limit_fails_closed_without_truncation() {
        assert!(validate_response_message_count(MAX_INSPECTOR_EVIDENCE_MESSAGES).is_ok());
        assert_eq!(
            validate_response_message_count(MAX_INSPECTOR_EVIDENCE_MESSAGES + 1),
            Err(EvidenceCatalogError::LimitExceeded)
        );
    }

    #[test]
    fn exact_projection_preserves_evidence_catalog_http_taxonomy() {
        for error in [
            EvidenceCatalogError::NotFound,
            EvidenceCatalogError::InvalidReference,
            EvidenceCatalogError::SelectionEmpty,
            EvidenceCatalogError::PolicyDenied,
            EvidenceCatalogError::ScopeMismatch,
        ] {
            assert_eq!(
                map_exact_projection_catalog_error(error),
                ExactMcapProjectionError::Missing
            );
        }
        for error in [
            EvidenceCatalogError::ContentChanged,
            EvidenceCatalogError::CatalogConflict,
            EvidenceCatalogError::SelectionAmbiguous,
            EvidenceCatalogError::Corrupt,
        ] {
            assert_eq!(
                map_exact_projection_catalog_error(error),
                ExactMcapProjectionError::ContentChanged
            );
        }
        assert_eq!(
            map_exact_projection_catalog_error(EvidenceCatalogError::StorageUnavailable),
            ExactMcapProjectionError::Unavailable
        );
    }

    #[test]
    fn hub_client_accepts_only_literal_loopback_http_origins_and_distinct_capabilities() {
        for origin in ["http://127.0.0.1:8081", "http://[::1]:8081/"] {
            let client = HubEventEvidence::new(
                origin,
                BROWSER_CAPABILITY,
                HUB_CAPABILITY,
                Duration::from_secs(2),
            )
            .unwrap();
            assert!(client.hub_capability.is_sensitive());
        }
        for origin in [
            "https://127.0.0.1:8081",
            "http://localhost:8081",
            "http://192.0.2.1:8081",
            "http://127.0.0.1:8081/private",
            "http://127.0.0.1:8081/?token=forbidden",
            "http://user@127.0.0.1:8081",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://[::1]:0",
        ] {
            assert!(HubEventEvidence::new(
                origin,
                BROWSER_CAPABILITY,
                HUB_CAPABILITY,
                Duration::from_secs(2),
            )
            .is_err());
        }
        assert!(HubEventEvidence::new(
            "http://127.0.0.1:8081",
            BROWSER_CAPABILITY,
            BROWSER_CAPABILITY,
            Duration::from_secs(2),
        )
        .is_err());
        assert!(HubEventEvidence::new(
            "http://127.0.0.1:8081",
            BROWSER_CAPABILITY,
            HUB_CAPABILITY,
            Duration::ZERO,
        )
        .is_err());
    }

    #[tokio::test]
    async fn hub_body_errors_distinguish_size_limits_from_transport_failures() {
        let limit_error =
            Limited::new(http_body_util::Full::new(Bytes::from_static(b"too big")), 1)
                .collect()
                .await
                .unwrap_err();
        assert_eq!(
            map_hub_body_error(limit_error.as_ref()),
            EvidenceCatalogError::LimitExceeded
        );

        let transport_error = std::io::Error::other("fixture transport failure");
        assert_eq!(
            map_hub_body_error(&transport_error),
            EvidenceCatalogError::StorageUnavailable
        );
    }

    #[test]
    fn hub_messages_must_match_signed_selection_and_strict_channel_order() {
        let selection = HubSelectionBounds {
            start_time_ns: Some(101),
            end_time_exclusive_ns: None,
            frame_start: None,
            frame_end_exclusive: None,
        };
        let mut messages = vec![hub_message("0", "0", "101"), hub_message("2", "1", "101")];
        assert!(validate_hub_messages(&messages, selection).is_ok());

        messages[1].log_time_ns = "102".to_owned();
        assert_eq!(
            validate_hub_messages(&messages, selection),
            Err(EvidenceCatalogError::InvalidSource)
        );
        messages[1].log_time_ns = "101".to_owned();
        messages[1].channel_message_ordinal = "0".to_owned();
        assert_eq!(
            validate_hub_messages(&messages, selection),
            Err(EvidenceCatalogError::InvalidSource)
        );
    }

    #[tokio::test]
    async fn hub_client_whole_request_timeout_is_retryable_storage_unavailability() {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _connection = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_millis(50)).await;
        });
        let client = HubEventEvidence::new(
            &format!("http://{address}"),
            BROWSER_CAPABILITY,
            HUB_CAPABILITY,
            Duration::from_millis(5),
        )
        .unwrap();
        let Err(error) = client
            .open(
                Uuid::parse_str("01989abc-0000-7000-8000-000000000001").unwrap(),
                0,
            )
            .await
        else {
            panic!("fixture Hub must exceed the whole-request timeout");
        };
        assert_eq!(error, EvidenceCatalogError::StorageUnavailable);
        server.await.unwrap();
    }

    #[test]
    fn hub_status_mapping_preserves_the_stable_inspector_taxonomy() {
        for (status, expected) in [
            (
                StatusCode::UNAUTHORIZED,
                EvidenceCatalogError::InvalidCapability,
            ),
            (
                StatusCode::FORBIDDEN,
                EvidenceCatalogError::InvalidCapability,
            ),
            (StatusCode::NOT_FOUND, EvidenceCatalogError::NotFound),
            (StatusCode::CONFLICT, EvidenceCatalogError::ContentChanged),
            (
                StatusCode::PAYLOAD_TOO_LARGE,
                EvidenceCatalogError::LimitExceeded,
            ),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                EvidenceCatalogError::StorageUnavailable,
            ),
            (StatusCode::BAD_REQUEST, EvidenceCatalogError::InvalidSource),
            (StatusCode::FOUND, EvidenceCatalogError::InvalidSource),
        ] {
            assert_eq!(map_hub_status(status), expected);
        }
    }

    fn hub_message(
        message_ordinal: &str,
        channel_message_ordinal: &str,
        log_time_ns: &str,
    ) -> HubEvidenceMessageResponse {
        HubEvidenceMessageResponse {
            message_ordinal: message_ordinal.to_owned(),
            channel_message_ordinal: channel_message_ordinal.to_owned(),
            channel_id: "1".to_owned(),
            log_time_ns: log_time_ns.to_owned(),
            publish_time_ns: "100".to_owned(),
        }
    }
}
