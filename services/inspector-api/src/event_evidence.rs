//! Localhost event-linked evidence catalog composition.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use engram_core::event::EVIDENCE_OBJECT_TYPE_URL;
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, PrivacyClass as EventPrivacyClass,
};
use engram_evidence::{
    ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator, MCAP_SELECTOR_PROFILE,
};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalog, EvidenceCatalogError,
    EvidenceOperation, InMemoryMcapCatalogStore, IndexMcap, LocalMcapSource, ReadCapability,
};
use engram_mcap_adapter::IndexLimits;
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

type LocalCatalog =
    EvidenceCatalog<LocalMcapSource, LocalCandidatePolicy, InMemoryMcapCatalogStore>;

/// Configured local-only evidence catalog used by the Inspector route.
pub(crate) struct EventEvidence {
    context: EvidenceAccessContext,
    catalog: Mutex<LocalCatalog>,
    authorities: HashMap<EvidenceId, LocalObjectAuthority>,
    capability_hash: [u8; 32],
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
        let source = LocalMcapSource::new(&manifest.root_id, evidence_root, limits)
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
        let selection = selection_response(reference)?;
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

    #[test]
    fn inspector_response_message_limit_fails_closed_without_truncation() {
        assert!(validate_response_message_count(MAX_INSPECTOR_EVIDENCE_MESSAGES).is_ok());
        assert_eq!(
            validate_response_message_count(MAX_INSPECTOR_EVIDENCE_MESSAGES + 1),
            Err(EvidenceCatalogError::LimitExceeded)
        );
    }
}
