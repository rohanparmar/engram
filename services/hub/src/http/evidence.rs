//! HTTP/JSON adapter for exact event-linked MCAP evidence metadata.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::sync::Arc;

use axum::extract::{OriginalUri, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use engram_core::proto::EvidenceReference;
use engram_evidence::{PrivacyClass, ResolvedEvidence, MCAP_SELECTOR_PROFILE};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::evidence::{
    EvidenceAccessPolicy, EvidenceCatalogError, McapIndexSource, SiteMcapCatalog,
};

const CAPABILITY_HASH_CONTEXT: &[u8] = b"engram.local-hub-evidence.read-capability.v1\0";
const MINIMUM_CAPABILITY_BYTES: usize = 32;
const MAXIMUM_CAPABILITY_BYTES: usize = 256;
const EVIDENCE_CAPABILITY_HEADER: &str = "x-engram-evidence-capability";
const MAX_HTTP_MESSAGES: usize = 256;

/// Invalid startup configuration for the local evidence HTTP adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceHttpConfigurationError {
    /// The local capability is absent, too short, too long, or not visible ASCII.
    InvalidCapability,
}

impl Display for EvidenceHttpConfigurationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("local evidence HTTP capability is invalid")
    }
}

impl Error for EvidenceHttpConfigurationError {}

struct EvidenceHttpState<Source, Policy> {
    catalog: Arc<SiteMcapCatalog<Source, Policy>>,
    capability_hash: [u8; 32],
}

impl<Source, Policy> Clone for EvidenceHttpState<Source, Policy> {
    fn clone(&self) -> Self {
        Self {
            catalog: Arc::clone(&self.catalog),
            capability_hash: self.capability_hash,
        }
    }
}

/// Builds the capability-gated local exact-evidence Router.
///
/// This Draft capability is a local operational gate, not production caller
/// authentication or authorization.
///
/// # Errors
///
/// Rejects invalid capability material before the Router can be served.
pub fn router<Source, Policy>(
    catalog: Arc<SiteMcapCatalog<Source, Policy>>,
    capability: &str,
) -> Result<Router, EvidenceHttpConfigurationError>
where
    Source: McapIndexSource + Clone + Send + Sync + 'static,
    Policy: EvidenceAccessPolicy + Clone + Send + Sync + 'static,
{
    let capability_hash = capability_hash(capability)?;
    Ok(Router::new()
        .route(
            "/v1/events/{event_id}/evidence/{ordinal}",
            get(open_event_reference::<Source, Policy>),
        )
        .with_state(EvidenceHttpState {
            catalog,
            capability_hash,
        }))
}

async fn open_event_reference<Source, Policy>(
    State(state): State<EvidenceHttpState<Source, Policy>>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Response, EvidenceHttpError>
where
    Source: McapIndexSource + Clone + Send + Sync + 'static,
    Policy: EvidenceAccessPolicy + Clone + Send + Sync + 'static,
{
    if !state.authorizes(&headers) {
        return Err(EvidenceHttpError::access_denied());
    }
    let (event_id, reference_ordinal) = parse_reference_path(&uri)?;
    let (resolved, signed_reference) = state
        .catalog
        .open_event_reference_with_signed_reference(event_id, usize::from(reference_ordinal))
        .await
        .map_err(EvidenceHttpError::from_catalog)?;
    let mut response = Json(EvidenceResponse::from_resolved(
        event_id,
        reference_ordinal,
        &resolved,
        &signed_reference,
    )?)
    .into_response();
    private_headers(response.headers_mut());
    Ok(response)
}

impl<Source, Policy> EvidenceHttpState<Source, Policy> {
    fn authorizes(&self, headers: &HeaderMap) -> bool {
        let mut values = headers.get_all(EVIDENCE_CAPABILITY_HEADER).iter();
        let Some(capability) = values
            .next()
            .and_then(|value| value.to_str().ok())
            .filter(|_| values.next().is_none())
        else {
            return false;
        };
        capability_hash(capability)
            .is_ok_and(|candidate| constant_time_eq(&candidate, &self.capability_hash))
    }
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
    retryable: bool,
    trace_id: Option<&'static str>,
    related_object_ids: Vec<String>,
    reason_code: Option<&'static str>,
    suggested_recovery: &'static str,
}

struct EvidenceHttpError {
    status: StatusCode,
    body: ErrorBody,
}

impl EvidenceHttpError {
    const fn access_denied() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            body: ErrorBody {
                code: "ENGRAM_EVIDENCE_ACCESS_DENIED",
                message: "event evidence access was denied",
                retryable: false,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery: "Present the configured Draft local evidence capability.",
            },
        }
    }

    const fn invalid() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            body: ErrorBody {
                code: "ENGRAM_INVALID_ARGUMENT",
                message: "exact event evidence request is invalid",
                retryable: false,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery: "Use one canonical Event UUIDv7 and reference ordinal.",
            },
        }
    }

    const fn unavailable() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            body: ErrorBody {
                code: "ENGRAM_EVIDENCE_MISSING",
                message: "event evidence is unavailable",
                retryable: false,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery:
                    "Check the authorized event binding and exact evidence reference.",
            },
        }
    }

    const fn changed() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: ErrorBody {
                code: "ENGRAM_EVIDENCE_CHANGED",
                message: "event evidence no longer matches its immutable catalog",
                retryable: false,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery: "Restore the exact cataloged MCAP object before retrying.",
            },
        }
    }

    const fn retryable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            body: ErrorBody {
                code: "ENGRAM_RETRYABLE",
                message: "event evidence storage is temporarily unavailable",
                retryable: true,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery: "Retry after the configured evidence storage is available.",
            },
        }
    }

    const fn resource_limit() -> Self {
        Self {
            status: StatusCode::PAYLOAD_TOO_LARGE,
            body: ErrorBody {
                code: "ENGRAM_RESOURCE_LIMIT",
                message: "event evidence exceeds the configured local resource limits",
                retryable: false,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery: "Use evidence within the reviewed local catalog limits.",
            },
        }
    }

    const fn internal() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            body: ErrorBody {
                code: "ENGRAM_INTERNAL",
                message: "event evidence catalog configuration is invalid",
                retryable: false,
                trace_id: None,
                related_object_ids: Vec::new(),
                reason_code: None,
                suggested_recovery:
                    "Inspect the local evidence catalog configuration before retrying.",
            },
        }
    }

    const fn from_catalog(error: EvidenceCatalogError) -> Self {
        match error {
            EvidenceCatalogError::NotFound
            | EvidenceCatalogError::InvalidReference
            | EvidenceCatalogError::SelectionEmpty
            | EvidenceCatalogError::PolicyDenied
            | EvidenceCatalogError::ScopeMismatch => Self::unavailable(),
            EvidenceCatalogError::ContentChanged
            | EvidenceCatalogError::Corrupt
            | EvidenceCatalogError::CatalogConflict
            | EvidenceCatalogError::SelectionAmbiguous => Self::changed(),
            EvidenceCatalogError::StorageUnavailable => Self::retryable(),
            EvidenceCatalogError::LimitExceeded => Self::resource_limit(),
            EvidenceCatalogError::InvalidContext
            | EvidenceCatalogError::InvalidCapability
            | EvidenceCatalogError::InvalidSource
            | EvidenceCatalogError::UnsupportedSource => Self::internal(),
        }
    }
}

impl IntoResponse for EvidenceHttpError {
    fn into_response(self) -> Response {
        let mut response = (self.status, Json(ErrorEnvelope { error: self.body })).into_response();
        private_headers(response.headers_mut());
        response
    }
}

fn private_headers(headers: &mut HeaderMap) {
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::VARY,
        HeaderValue::from_static("X-Engram-Evidence-Capability"),
    );
}

#[derive(Serialize)]
struct EvidenceResponse {
    event_id: String,
    reference_ordinal: String,
    evidence_id: String,
    selector_profile: &'static str,
    content_sha256: String,
    file_bytes: String,
    privacy_class: &'static str,
    topic: String,
    selection: EvidenceSelectionResponse,
    messages: Vec<EvidenceMessageResponse>,
}

#[derive(Serialize)]
struct EvidenceSelectionResponse {
    start_time_ns: Option<String>,
    end_time_exclusive_ns: Option<String>,
    frame_start: Option<String>,
    frame_end_exclusive: Option<String>,
}

#[derive(Serialize)]
struct EvidenceMessageResponse {
    message_ordinal: String,
    channel_message_ordinal: String,
    channel_id: String,
    log_time_ns: String,
    publish_time_ns: String,
}

impl EvidenceResponse {
    fn from_resolved(
        event_id: Uuid,
        reference_ordinal: u8,
        resolved: &ResolvedEvidence,
        signed_reference: &EvidenceReference,
    ) -> Result<Self, EvidenceHttpError> {
        if resolved.messages().len() > MAX_HTTP_MESSAGES {
            return Err(EvidenceHttpError::resource_limit());
        }
        Ok(Self {
            event_id: event_id.to_string(),
            reference_ordinal: reference_ordinal.to_string(),
            evidence_id: Uuid::from_bytes(*resolved.evidence_id().as_bytes()).to_string(),
            selector_profile: MCAP_SELECTOR_PROFILE,
            content_sha256: hex(resolved.content().as_bytes()),
            file_bytes: resolved.file_bytes().to_string(),
            privacy_class: privacy_name(resolved.privacy()),
            topic: resolved.topic().to_owned(),
            selection: selection_response(signed_reference)?,
            messages: resolved
                .messages()
                .iter()
                .map(|message| EvidenceMessageResponse {
                    message_ordinal: message.message_order().to_string(),
                    channel_message_ordinal: message.channel_message_order().to_string(),
                    channel_id: message.channel_id().get().to_string(),
                    log_time_ns: message.log_time_ns().to_string(),
                    publish_time_ns: message.publish_time_ns().to_string(),
                })
                .collect(),
        })
    }
}

fn selection_response(
    reference: &EvidenceReference,
) -> Result<EvidenceSelectionResponse, EvidenceHttpError> {
    Ok(EvidenceSelectionResponse {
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

fn timestamp_ns(value: &prost_types::Timestamp) -> Result<u64, EvidenceHttpError> {
    let seconds = u64::try_from(value.seconds).map_err(|_| EvidenceHttpError::invalid())?;
    let nanos = u32::try_from(value.nanos).map_err(|_| EvidenceHttpError::invalid())?;
    if nanos >= 1_000_000_000 {
        return Err(EvidenceHttpError::invalid());
    }
    seconds
        .checked_mul(1_000_000_000)
        .and_then(|value| value.checked_add(u64::from(nanos)))
        .ok_or_else(EvidenceHttpError::invalid)
}

fn parse_reference_path(uri: &axum::http::Uri) -> Result<(Uuid, u8), EvidenceHttpError> {
    if uri.query().is_some() {
        return Err(EvidenceHttpError::invalid());
    }
    let (event_id_text, ordinal_text) = uri
        .path()
        .strip_prefix("/v1/events/")
        .and_then(|path| path.split_once("/evidence/"))
        .filter(|(event_id, ordinal)| {
            !event_id.is_empty()
                && !event_id.contains('/')
                && !ordinal.is_empty()
                && !ordinal.contains('/')
        })
        .ok_or_else(EvidenceHttpError::invalid)?;
    let event_id = Uuid::parse_str(event_id_text).map_err(|_| EvidenceHttpError::invalid())?;
    if event_id.get_version_num() != 7 || event_id.hyphenated().to_string() != event_id_text {
        return Err(EvidenceHttpError::invalid());
    }
    let ordinal = ordinal_text
        .parse::<u8>()
        .map_err(|_| EvidenceHttpError::invalid())?;
    if ordinal.to_string() != ordinal_text {
        return Err(EvidenceHttpError::invalid());
    }
    Ok((event_id, ordinal))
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

fn capability_hash(capability: &str) -> Result<[u8; 32], EvidenceHttpConfigurationError> {
    if !(MINIMUM_CAPABILITY_BYTES..=MAXIMUM_CAPABILITY_BYTES).contains(&capability.len())
        || !capability.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return Err(EvidenceHttpConfigurationError::InvalidCapability);
    }
    let mut digest = Sha256::new();
    digest.update(CAPABILITY_HASH_CONTEXT);
    digest.update(capability.as_bytes());
    Ok(digest.finalize().into())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0_u8, |difference, (left, right)| {
                difference | (left ^ right)
            })
            == 0
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::{to_bytes, Body};
    use axum::http::{header, Request, StatusCode};
    use engram_evidence::{
        CatalogedMcap, ChannelId, ContentSha256, EvidenceId, LocalLocator, McapChannel,
        McapMessage, McapSelection, StableLocator,
    };
    use engram_mcap_adapter::{IndexLimits, RawMcapIndex};
    use serde_json::Value;
    use tower::ServiceExt as _;

    use crate::evidence::{
        DenyAllEvidencePolicy, EvidenceAccessContext, ExpectedMcapObject, LocalSiteMcapCatalog,
        PresignedReadCapability, ReadCapability,
    };

    use super::*;

    const CAPABILITY: &str = "local-hub-evidence-capability-0123456789";

    #[derive(Clone, Copy)]
    struct FixtureSource;

    impl McapIndexSource for FixtureSource {
        async fn index(
            &self,
            _locator: &StableLocator,
            _capability: &ReadCapability,
            _expected: ExpectedMcapObject,
        ) -> Result<RawMcapIndex, EvidenceCatalogError> {
            Err(EvidenceCatalogError::StorageUnavailable)
        }
    }

    #[test]
    fn router_rejects_invalid_startup_capability() {
        assert_eq!(
            capability_hash("short"),
            Err(EvidenceHttpConfigurationError::InvalidCapability)
        );
        assert_eq!(
            capability_hash(&"x".repeat(257)),
            Err(EvidenceHttpConfigurationError::InvalidCapability)
        );
        assert_eq!(
            capability_hash("valid-length-capability with-a-space"),
            Err(EvidenceHttpConfigurationError::InvalidCapability)
        );
        assert!(capability_hash(CAPABILITY).is_ok());
        assert!(matches!(
            router(test_catalog(), "short"),
            Err(EvidenceHttpConfigurationError::InvalidCapability)
        ));
    }

    #[test]
    fn router_accepts_an_injected_source_and_private_read_capability() {
        let context = EvidenceAccessContext::new([1; 16], [2; 16], [3; 16], "testing")
            .expect("valid context");
        let catalog = SiteMcapCatalog::with_source(
            "postgresql://engram@127.0.0.1:1/engram",
            context,
            FixtureSource,
            ReadCapability::Presigned(
                PresignedReadCapability::new(
                    "https://evidence.example.invalid/bucket/object.mcap?signature=private",
                    u64::MAX,
                )
                .expect("valid private read capability"),
            ),
            DenyAllEvidencePolicy,
        )
        .expect("valid injected-source catalog");

        assert!(router(Arc::new(catalog), CAPABILITY).is_ok());
    }

    #[tokio::test]
    async fn capability_denial_is_uniform_and_precedes_catalog_lookup() {
        let app = router(test_catalog(), CAPABILITY).expect("valid router configuration");
        let request = Request::builder()
            .uri("/v1/events/01989abc-0000-7000-8000-000000000001/evidence/0")
            .body(Body::empty())
            .expect("valid request");

        let response = app.oneshot(request).await.expect("router response");
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL),
            Some(&"no-store".parse().expect("header value"))
        );
        let body: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), 16 * 1024)
                .await
                .expect("bounded response body"),
        )
        .expect("JSON response");
        assert_eq!(body["error"]["code"], "ENGRAM_EVIDENCE_ACCESS_DENIED");
    }

    #[tokio::test]
    async fn authorized_request_maps_catalog_storage_failure() {
        let app = router(test_catalog(), CAPABILITY).expect("valid router configuration");
        let request = Request::builder()
            .uri("/v1/events/01989abc-0000-7000-8000-000000000001/evidence/0")
            .header(EVIDENCE_CAPABILITY_HEADER, CAPABILITY)
            .body(Body::empty())
            .expect("valid request");

        let response = app.oneshot(request).await.expect("router response");
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), 16 * 1024)
                .await
                .expect("bounded response body"),
        )
        .expect("JSON response");
        assert_eq!(body["error"]["code"], "ENGRAM_RETRYABLE");
        assert_eq!(body["error"]["retryable"], true);
    }

    #[tokio::test]
    async fn changed_content_has_the_stable_conflict_error() {
        let response =
            EvidenceHttpError::from_catalog(EvidenceCatalogError::ContentChanged).into_response();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL),
            Some(&"no-store".parse().expect("header value"))
        );
        let body: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), 16 * 1024)
                .await
                .expect("bounded response body"),
        )
        .expect("JSON response");
        assert_eq!(body["error"]["code"], "ENGRAM_EVIDENCE_CHANGED");
        assert_eq!(body["error"]["retryable"], false);
    }

    #[test]
    fn success_body_contains_metadata_but_not_the_source_locator() {
        let content = ContentSha256::from_bytes([7; 32]);
        let catalog = CatalogedMcap::new(
            EvidenceId::new([8; 16]),
            StableLocator::Local(
                LocalLocator::new("test-root", "private/session.mcap")
                    .expect("valid local locator"),
            ),
            content,
            857,
            PrivacyClass::SensitivePersonal,
            vec![McapChannel::new(
                ChannelId::new(1),
                "/camera/front/raw",
                "json",
                std::collections::BTreeMap::new(),
            )
            .expect("valid channel")],
            vec![McapMessage::new(1, 2, 0, 101, 102)],
        )
        .expect("valid catalog");
        let reference = catalog
            .reference(McapSelection::at("/camera/front/raw", 101).expect("valid selection"))
            .expect("matching reference");
        let resolved = catalog
            .resolve(&reference, content)
            .expect("resolved evidence");

        let signed_reference = EvidenceReference {
            start_time: Some(prost_types::Timestamp {
                seconds: 0,
                nanos: 101,
            }),
            frame_start: Some(7),
            ..EvidenceReference::default()
        };
        let response = EvidenceResponse::from_resolved(
            Uuid::parse_str("01989abc-0000-7000-8000-000000000001").expect("valid event ID"),
            0,
            &resolved,
            &signed_reference,
        )
        .unwrap_or_else(|_| panic!("fixture must produce a bounded response"));
        let body = serde_json::to_value(response).expect("serializable response");
        assert_eq!(body["file_bytes"], "857");
        assert_eq!(body["selection"]["start_time_ns"], "101");
        assert_eq!(body["selection"]["frame_start"], "7");
        assert_eq!(body["messages"][0]["message_ordinal"], "2");
        assert!(body.get("locator").is_none());
        assert!(!body.to_string().contains("private/session.mcap"));
    }

    fn test_catalog() -> Arc<LocalSiteMcapCatalog<DenyAllEvidencePolicy>> {
        let context = EvidenceAccessContext::new([1; 16], [2; 16], [3; 16], "testing")
            .expect("valid context");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .canonicalize()
            .expect("fixture root");
        Arc::new(
            LocalSiteMcapCatalog::new(
                "postgresql://engram@127.0.0.1:1/engram",
                context,
                "test-root",
                root,
                IndexLimits {
                    max_file_bytes: 1,
                    max_record_bytes: 1,
                    max_chunks: 1,
                    max_decoded_chunk_bytes: 1,
                    max_total_decoded_chunk_bytes: 1,
                    max_schema_records: 1,
                    max_schema_bytes: 1,
                    max_channel_records: 1,
                    max_message_records: 1,
                    max_message_bytes: 1,
                    max_metadata_records: 1,
                    max_metadata_bytes: 1,
                    max_string_bytes: 1,
                    max_attachment_records: 1,
                },
                DenyAllEvidencePolicy,
            )
            .expect("valid local catalog"),
        )
    }
}
