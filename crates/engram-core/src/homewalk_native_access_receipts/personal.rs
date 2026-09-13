//! Personal-device policy consistency, never current Engram authorization.

use super::{
    canonical_digest, check_receipt, decode, scoped_id, NativeAccessReceiptError as Error,
};
use crate::homewalk_native_json::encode;
use crate::homewalk_native_timestamp::timestamp_micros;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fmt;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PolicyDocument {
    #[serde(rename = "schemaVersion")]
    schema_version: String,
    #[serde(rename = "tenantID")]
    tenant_id: String,
    #[serde(rename = "siteID")]
    site_id: String,
    #[serde(rename = "sessionID")]
    session_id: String,
    #[serde(rename = "operatorID")]
    operator_id: String,
    #[serde(rename = "createdAtUTC")]
    created_at_utc: String,
    #[serde(rename = "participantConsent")]
    participant_consent: String,
    retention: String,
    transfer: String,
}

/// Exact original personal policy, never a participant grant or Engram capability.
/// Native operator tokens are source identifiers, not enrolled participants or
/// canonical Engram Actor identities. All getters contain sensitive source facts.
///
/// ```compile_fail
/// use engram_core::homewalk_native_access_receipts::personal::PersonalDevicePolicy;
/// let forged: PersonalDevicePolicy = serde_json::from_str("{}").unwrap();
/// ```
pub struct PersonalDevicePolicy {
    document: PolicyDocument,
    exact_sha256: [u8; 32],
}

impl fmt::Debug for PersonalDevicePolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PersonalDevicePolicy([REDACTED])")
    }
}

impl PersonalDevicePolicy {
    #[must_use]
    pub const fn exact_sha256(&self) -> &[u8; 32] {
        &self.exact_sha256
    }
    #[must_use]
    pub fn tenant_id(&self) -> &str {
        &self.document.tenant_id
    }
    #[must_use]
    pub fn site_id(&self) -> &str {
        &self.document.site_id
    }
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.document.session_id
    }
    #[must_use]
    pub fn operator_id(&self) -> &str {
        &self.document.operator_id
    }
    #[must_use]
    pub fn created_at_utc(&self) -> &str {
        &self.document.created_at_utc
    }
}

/// Decode the explicitly selected personal policy.
/// # Errors
/// Rejects unsupported, malformed, noncanonical or over-budget policy bytes.
/// This performs no I/O and cannot select an installed receiving profile.
pub fn decode_personal_policy(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<PersonalDevicePolicy, Error> {
    let document: PolicyDocument = decode(wire, maximum_bytes)?;
    let tenant = document.tenant_id.strip_prefix("tenant:").unwrap_or("");
    let site = scoped_id(&document.site_id, "site")?;
    if document.schema_version != "homewalk.personal-device-policy/v1"
        || document.participant_consent != "NOT_REQUIRED"
        || document.retention != "UNTIL_MANUAL_DELETION"
        || document.transfer != "MANUAL_EXPORT_ONLY"
        || !(3..=64).contains(&tenant.len())
        || !tenant
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        || !tenant.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
        || scoped_id(&document.session_id, "session")? != site
        || scoped_id(&document.operator_id, "participant")? != site
        || timestamp_micros(&document.created_at_utc).map_err(|_| Error::InvalidReceipt)? < 0
    {
        return Err(Error::InvalidReceipt);
    }
    // Every accepted field is ASCII. The existing canonical encoder therefore
    // matches the producer's sorted, unescaped-slash JSONEncoder output exactly.
    let value = serde_json::to_value(&document).map_err(|_| Error::InvalidShape)?;
    if encode(&value).map_err(|_| Error::InvalidShape)? != wire {
        return Err(Error::HashMismatch);
    }
    Ok(PersonalDevicePolicy {
        document,
        exact_sha256: Sha256::digest(wire).into(),
    })
}

/// Verify the exact policy-derived privacy label; no permission is returned.
/// # Errors
/// Rejects any changed purpose, scope, retention, consent, label hash or byte cap.
pub fn verify_personal_privacy(
    policy: &PersonalDevicePolicy,
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<[u8; 32], Error> {
    let _: Value = decode(wire, maximum_bytes)?;
    let policy_hash = hex(policy.exact_sha256());
    let mut expected = json!({
        "schema_version": "1.1.0",
        "target_kind": "SESSION",
        "resource_id": policy.session_id(),
        "privacy_label": "RESTRICTED",
        "tenant_id": policy.tenant_id(),
        "site_id": policy.site_id(),
        "subject_ids": [],
        "consent": {"state": "NOT_REQUIRED", "receipt_sha256": null, "decided_at_utc": null},
        "allowed_purposes": ["CAPTURE", "DELETION", "EXPORT", "REVIEW"],
        "retention": {"policy_id": "personal-device-until-deleted-v1", "expires_at_utc": null, "action": "MANUAL_DELETE"},
        "deidentification": {"state": "NONE", "method": null, "transformation_receipt_sha256": null},
        "source_label_sha256": [],
        "authorized_narrowing": null,
        "created_at_utc": policy.created_at_utc(),
        "parent_receipt_sha256": policy_hash,
        "applicability": "APPLICABLE",
        "degraded_state": null,
        "personal_device_policy_sha256": policy_hash,
    });
    expected["label_id"] = format!("privacy:{}", canonical_digest(&expected)?).into();
    // Compare the full original canonical document, so duplicate/extra fields,
    // alternate encodings and altered scope/purpose/retention cannot disappear
    // through a Value parse. This is the producer's fixed personal label shape.
    if encode(&expected).map_err(|_| Error::InvalidShape)? != wire {
        return Err(Error::InvalidReceipt);
    }
    Ok(Sha256::digest(wire).into())
}

/// Check both original personal export decisions against the checked policy,
/// complete archive hash and exact privacy bytes' hash. This grants no access.
/// # Errors
/// Rejects malformed, mismatched, unsupported or excessive receipt material.
pub fn verify_personal_export(
    policy: &PersonalDevicePolicy,
    source_receipt: &[u8],
    privacy_receipt: &[u8],
    archive_sha256: [u8; 32],
    privacy_sha256: [u8; 32],
    maximum_bytes: usize,
) -> Result<(), Error> {
    let source: PersonalExportDocument = decode(source_receipt, maximum_bytes)?;
    let privacy: PersonalPrivacyExportDocument = decode(privacy_receipt, maximum_bytes)?;
    let policy_hash = hex(policy.exact_sha256());
    let archive_hash = hex(&archive_sha256);
    if source.schema_version != "homewalk.personal-device-export-authorization/v1"
        || source.operation != "EXPORT"
        || source.purpose != "EXPORT"
        || !source.authorized
        || source.decision_code != "PERSONAL_DEVICE_MANUAL_EXPORT"
        || source.participant_consent != "NOT_REQUIRED"
        || source.personal_device_policy_sha256 != policy_hash
        || source.session_id != policy.session_id()
        || source.artifact_sha256 != [archive_hash.clone()]
        || privacy.schema_version != "1.1.0"
        || privacy.operation != "EXPORT"
        || privacy.purpose != "EXPORT"
        || !privacy.authorized
        || privacy.decision_code != "PERSONAL_DEVICE_MANUAL_EXPORT"
        || privacy.personal_device_policy_sha256 != policy_hash
        || privacy.label_sha256 != hex(&privacy_sha256)
        || privacy.tenant_id != policy.tenant_id()
        || privacy.site_id != policy.site_id()
        || privacy.evaluated_at_utc != source.evaluated_at_utc
        || timestamp_micros(&source.evaluated_at_utc).map_err(|_| Error::InvalidReceipt)?
            < timestamp_micros(policy.created_at_utc()).map_err(|_| Error::InvalidReceipt)?
    {
        return Err(Error::InvalidReceipt);
    }
    let preimage = [
        "homewalk.personal-device-evidence-access/v1",
        &policy_hash,
        "EXPORT",
        policy.session_id(),
        "zone:personal-device",
        &source.evaluated_at_utc,
        &archive_hash,
    ]
    .join("\u{1f}");
    if source.access_receipt_sha256 != format!("{:x}", Sha256::digest(preimage.as_bytes())) {
        return Err(Error::HashMismatch);
    }
    check_receipt(
        serde_json::to_value(&source).map_err(|_| Error::InvalidShape)?,
        &source.operation_receipt_sha256,
    )?;
    check_receipt(
        serde_json::to_value(&privacy).map_err(|_| Error::InvalidShape)?,
        &privacy.operation_receipt_sha256,
    )
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PersonalExportDocument {
    schema_version: String,
    operation: String,
    purpose: String,
    session_id: String,
    personal_device_policy_sha256: String,
    participant_consent: String,
    artifact_sha256: Vec<String>,
    evaluated_at_utc: String,
    authorized: bool,
    decision_code: String,
    access_receipt_sha256: String,
    operation_receipt_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PersonalPrivacyExportDocument {
    schema_version: String,
    label_sha256: String,
    operation: String,
    purpose: String,
    tenant_id: String,
    site_id: String,
    evaluated_at_utc: String,
    authorized: bool,
    decision_code: String,
    personal_device_policy_sha256: String,
    operation_receipt_sha256: String,
}

fn hex(value: &[u8; 32]) -> String {
    use fmt::Write;
    let mut output = String::with_capacity(64);
    for byte in value {
        write!(output, "{byte:02x}").expect("String write");
    }
    output
}
