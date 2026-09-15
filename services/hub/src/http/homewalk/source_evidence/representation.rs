//! Locator-free coordinates of the original messages and their derived container.
use super::{ImportFailure, StatusCode};
use crate::homewalk::admission::SourceImportEvidence;
use engram_evidence::PrivacyClass;
use std::fmt::Write as _;

pub(super) fn encode(
    read: &SourceImportEvidence,
    contract: &str,
) -> Result<Vec<u8>, ImportFailure> {
    let source = read.source();
    let projection = read.projection();
    if source.topic().len() > 4096 || projection.source_coordinates.len() > 256 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE.into());
    }
    if source.topic().is_empty() || source.topic().chars().any(char::is_control) {
        return Err(StatusCode::SERVICE_UNAVAILABLE.into());
    }
    let reference = source.signed_reference();
    let scope = read.scope();
    let tenant =
        uuid::Uuid::from_slice(&scope.tenant_id).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let site =
        uuid::Uuid::from_slice(&scope.site_id).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let start = reference
        .start_time
        .as_ref()
        .map(|time| timestamp_ns(time.seconds, time.nanos))
        .transpose()?;
    let end = reference
        .end_time
        .as_ref()
        .map(|time| timestamp_ns(time.seconds, time.nanos))
        .transpose()?;
    let messages: Vec<_> = projection
        .source_coordinates
        .iter()
        .map(|message| {
            serde_json::json!({
                "record_ordinal": message.record_ordinal.to_string(),
                "message_ordinal": message.message_ordinal.to_string(),
                "channel_message_ordinal": message.channel_message_ordinal.to_string(),
                "channel_id": message.channel_id.to_string(),
                "sequence": message.sequence.to_string(),
                "log_time_ns": message.log_time_ns.to_string(),
                "publish_time_ns": message.publish_time_ns.to_string(),
                "data_bytes": message.data_bytes.to_string(),
                "data_sha256": hex(message.data_byte_sha256.as_bytes()),
            })
        })
        .collect();
    let body = serde_json::to_vec(&serde_json::json!({
        "contract_version": contract,
        "representation": "SELECTED_ORIGINAL_MESSAGES_IN_DERIVED_MCAP",
        "import_id": source.import_id().to_string(),
        "checked_at": {
            "seconds": source.checked_at().seconds().to_string(),
            "nanos": source.checked_at().nanos().to_string(),
        },
        "request_sha256": hex(source.request_sha256()),
        "receipt_revision": read.receipt_revision().to_string(),
        "receipt_sha256": hex(read.receipt_sha256()),
        "scope": {
            "tenant_id": tenant.to_string(),
            "site_id": site.to_string(),
            "purpose": scope.purpose,
            "privacy_class": scope.privacy_class,
        },
        "source_policy_sha256": hex(source.source_policy_sha256()),
        "event_id": source.event_id().to_string(),
        "event_wire_sha256": hex(source.event_wire_sha256()),
        "reference_ordinal": source.reference_ordinal().to_string(),
        "evidence_id": source.evidence_id().to_string(),
        "selector_profile": "mcap-log-time-channel-order-half-open-v0",
        "content_sha256": hex(source.content_sha256()),
        "file_bytes": source.file_bytes().to_string(),
        "privacy_class": match source.privacy_class() {
            PrivacyClass::Public => "PUBLIC",
            PrivacyClass::SiteInternal => "SITE_INTERNAL",
            PrivacyClass::Personal => "PERSONAL",
            PrivacyClass::SensitivePersonal => "SENSITIVE_PERSONAL",
            PrivacyClass::RestrictedOperational => "RESTRICTED_OPERATIONAL",
            PrivacyClass::SafetyCritical => "SAFETY_CRITICAL",
        },
        "topic": source.topic(),
        "selection": {
            "start_time_ns": start,
            "end_time_exclusive_ns": end,
            "frame_start": reference.frame_start.map(|value| value.to_string()),
            "frame_end_exclusive": reference.frame_end.map(|value| value.to_string()),
        },
        "messages": messages,
        "projection_sha256": hex(projection.byte_integrity_sha256.as_bytes()),
        "projection_bytes": projection.bytes.len().to_string(),
    }))
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if body.len() > 1_048_576 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE.into());
    }
    Ok(body)
}

fn timestamp_ns(seconds: i64, nanos: i32) -> Result<String, StatusCode> {
    if !(0..1_000_000_000).contains(&nanos) {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    u64::try_from(seconds)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1_000_000_000))
        .and_then(|seconds| seconds.checked_add(u64::try_from(nanos).ok()?))
        .map(|value| value.to_string())
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)
}

pub(super) fn hex(bytes: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for byte in bytes {
        write!(text, "{byte:02x}").expect("writing to a String cannot fail");
    }
    text
}
