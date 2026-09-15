//! Historical native per-request receipts, never current consent or permission.

pub mod personal;

use crate::homewalk_native_json::encode;
use crate::homewalk_native_timestamp::timestamp_micros;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;

/// Closed, value-free failures. Sensitive participants, aliases and source bytes
/// are never attached to errors or default Debug output.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeAccessReceiptError {
    ResourceLimit,
    InvalidShape,
    InvalidReceipt,
    HashMismatch,
}

impl fmt::Display for NativeAccessReceiptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ResourceLimit => "native access receipt resource limit",
            Self::InvalidShape => "invalid native access receipt shape",
            Self::InvalidReceipt => "inconsistent native access receipt",
            Self::HashMismatch => "native access receipt hash mismatch",
        })
    }
}
impl std::error::Error for NativeAccessReceiptError {}
type Error = NativeAccessReceiptError;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ConsentDocument {
    schema_version: String,
    status: String,
    authorized: bool,
    decision_code: String,
    operation: String,
    purpose: String,
    participant_ids: Vec<String>,
    participant_aliases: Vec<String>,
    consent_record_sha256: Vec<String>,
    zone_id: String,
    planned_at_utc: String,
    commit_at_utc: String,
    privacy_label: String,
    operation_id: String,
    operation_receipt_sha256: String,
}

/// Consistent historical `evaluate_request` output. Its source still needs
/// authentication, underlying record verification and complete current consent
/// reevaluation. No boolean or conversion supplies those missing authorities.
///
/// ```compile_fail
/// use engram_core::homewalk_native_access_receipts::HistoricalConsentReceipt;
/// let forged = HistoricalConsentReceipt { document: (), exact_sha256: [0; 32] };
/// ```
pub struct HistoricalConsentReceipt {
    document: ConsentDocument,
    exact_sha256: [u8; 32],
}

impl fmt::Debug for HistoricalConsentReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HistoricalConsentReceipt([REDACTED])")
    }
}

impl HistoricalConsentReceipt {
    #[must_use]
    pub const fn exact_sha256(&self) -> &[u8; 32] {
        &self.exact_sha256
    }
    #[must_use]
    pub fn receipt_sha256(&self) -> &str {
        &self.document.operation_receipt_sha256
    }
    #[must_use]
    pub fn operation_id(&self) -> &str {
        &self.document.operation_id
    }
    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.document.purpose
    }
    #[must_use]
    pub fn participant_ids(&self) -> &[String] {
        &self.document.participant_ids
    }
    #[must_use]
    pub fn participant_aliases(&self) -> &[String] {
        &self.document.participant_aliases
    }
    #[must_use]
    pub fn consent_record_sha256(&self) -> &[String] {
        &self.document.consent_record_sha256
    }
    #[must_use]
    pub fn zone_id(&self) -> &str {
        &self.document.zone_id
    }
    #[must_use]
    pub fn planned_at_utc(&self) -> &str {
        &self.document.planned_at_utc
    }
    #[must_use]
    pub fn commit_at_utc(&self) -> &str {
        &self.document.commit_at_utc
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportDocument {
    schema_version: String,
    label_sha256: String,
    operation: String,
    purpose: String,
    tenant_id: String,
    site_id: String,
    evaluated_at_utc: String,
    authorized: bool,
    decision_code: String,
    operation_receipt_sha256: String,
}

/// Historical privacy `authorize_access` output, not a currently valid export
/// permission, participant-consent result, native execution or admission proof.
///
/// ```compile_fail
/// use engram_core::homewalk_native_access_receipts::HistoricalExportReceipt;
/// let forged: HistoricalExportReceipt = serde_json::from_str("{}").unwrap();
/// ```
pub struct HistoricalExportReceipt {
    document: ExportDocument,
    exact_sha256: [u8; 32],
}

impl fmt::Debug for HistoricalExportReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HistoricalExportReceipt([REDACTED])")
    }
}

impl HistoricalExportReceipt {
    #[must_use]
    pub const fn exact_sha256(&self) -> &[u8; 32] {
        &self.exact_sha256
    }
    #[must_use]
    pub fn receipt_sha256(&self) -> &str {
        &self.document.operation_receipt_sha256
    }
    #[must_use]
    pub fn label_sha256(&self) -> &str {
        &self.document.label_sha256
    }
    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.document.purpose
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
    pub fn evaluated_at_utc(&self) -> &str {
        &self.document.evaluated_at_utc
    }
}

/// Check the exact native per-request consent receipt used by document role 9.
/// This receiving profile selects operation EXPORT and RFC3339 input times.
/// It does not read consent records, authenticate their authority, know the
/// current time, establish revocation completeness or grant permission.
/// # Errors
/// Rejects malformed/unsupported documents, inconsistent intrinsic metadata,
/// excessive bytes/collections and either independently mismatched native hash.
pub fn decode_consent_receipt(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<HistoricalConsentReceipt, Error> {
    let document: ConsentDocument = decode(wire, maximum_bytes)?;
    let count = document.participant_ids.len();
    if !(1..=64).contains(&count) {
        return Err(Error::ResourceLimit);
    }
    if document.schema_version != "1.0.0"
        || document.status != "AUTHORIZED"
        || !document.authorized
        || document.decision_code != "EXPLICIT_CONSENT_ACTIVE_AT_COMMIT"
        || document.operation != "EXPORT"
        || !purpose(&document.purpose)
        || document.privacy_label != "RESTRICTED"
        || document.participant_aliases.len() != count
        || document.consent_record_sha256.len() != count
        || !document
            .participant_ids
            .windows(2)
            .all(|pair| pair[0] < pair[1])
        || !document
            .consent_record_sha256
            .windows(2)
            .all(|pair| pair[0] <= pair[1])
        || !document
            .consent_record_sha256
            .iter()
            .all(|value| digest(value))
        || !token(&document.zone_id, "zone:", 3, 96, b".-")
        || !document.participant_aliases.iter().all(|value| {
            token(value, "", 3, 64, b"-")
                && value
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
        })
        || document
            .participant_aliases
            .iter()
            .collect::<BTreeSet<_>>()
            .len()
            != count
    {
        return Err(Error::InvalidReceipt);
    }
    let mut sites = BTreeSet::new();
    for participant in &document.participant_ids {
        sites.insert(scoped_id(participant, "participant")?);
    }
    if sites.len() != 1
        || consent_time(&document.commit_at_utc)? < consent_time(&document.planned_at_utc)?
    {
        return Err(Error::InvalidReceipt);
    }
    let value = serde_json::to_value(&document).map_err(|_| Error::InvalidShape)?;
    let identity: Value = [
        "operation",
        "purpose",
        "participant_ids",
        "consent_record_sha256",
        "zone_id",
        "commit_at_utc",
    ]
    .into_iter()
    .map(|name| (name.to_owned(), value[name].clone()))
    .collect::<serde_json::Map<_, _>>()
    .into();
    if document.operation_id != format!("consent-access-{}", &canonical_digest(&identity)?[..24]) {
        return Err(Error::HashMismatch);
    }
    check_receipt(value, &document.operation_receipt_sha256)?;
    Ok(HistoricalConsentReceipt {
        document,
        exact_sha256: Sha256::digest(wire).into(),
    })
}

/// Check role 10's exact native privacy EXPORT decision, not a seal/publication
/// receipt or a contract-test summary. Current receiving authorization is a
/// separate mandatory owner operation, not a property of these retained bytes.
/// # Errors
/// Rejects unsupported shape, scope, timestamp, operation, hash or byte budget.
pub fn decode_export_receipt(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<HistoricalExportReceipt, Error> {
    let document: ExportDocument = decode(wire, maximum_bytes)?;
    let tenant = document.tenant_id.strip_prefix("tenant:").unwrap_or("");
    if document.schema_version != "1.0.0"
        || document.operation != "EXPORT"
        || !document.authorized
        || document.decision_code != "AUTHORIZED"
        || !purpose(&document.purpose)
        || !digest(&document.label_sha256)
        || !(3..=64).contains(&tenant.len())
        || !tenant
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        || !tenant.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
    {
        return Err(Error::InvalidReceipt);
    }
    scoped_id(&document.site_id, "site")?;
    timestamp_micros(&document.evaluated_at_utc).map_err(|_| Error::InvalidReceipt)?;
    check_receipt(
        serde_json::to_value(&document).map_err(|_| Error::InvalidShape)?,
        &document.operation_receipt_sha256,
    )?;
    Ok(HistoricalExportReceipt {
        document,
        exact_sha256: Sha256::digest(wire).into(),
    })
}

fn decode<T: for<'de> Deserialize<'de>>(wire: &[u8], maximum: usize) -> Result<T, Error> {
    // Explicit new receiver cap, not a claimed native source-file limit.
    if maximum == 0 || maximum > 1_048_576 || wire.len() > maximum {
        return Err(Error::ResourceLimit);
    }
    serde_json::from_slice(wire).map_err(|_| Error::InvalidShape)
}

fn canonical_digest(value: &Value) -> Result<String, Error> {
    Ok(format!(
        "{:x}",
        Sha256::digest(encode(value).map_err(|_| Error::InvalidShape)?)
    ))
}

fn consent_time(value: &str) -> Result<i64, Error> {
    let micros = timestamp_micros(value).map_err(|_| Error::InvalidReceipt)?;
    // Unlike native privacy/manifest comparisons, consent's parse_utc performs
    // astimezone(UTC), which cannot return a datetime outside years 1..=9999.
    if !(-62_135_596_800_000_000..=253_402_300_799_999_999).contains(&micros) {
        return Err(Error::InvalidReceipt);
    }
    Ok(micros)
}

fn check_receipt(mut value: Value, expected: &str) -> Result<(), Error> {
    value
        .as_object_mut()
        .ok_or(Error::InvalidShape)?
        .remove("operation_receipt_sha256");
    if !digest(expected) || canonical_digest(&value)? != expected {
        return Err(Error::HashMismatch);
    }
    Ok(())
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn token(value: &str, prefix: &str, minimum: usize, maximum: usize, extra: &[u8]) -> bool {
    value.strip_prefix(prefix).is_some_and(|body| {
        (minimum..=maximum).contains(&body.len())
            && body.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && body.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || extra.contains(&byte)
            })
    })
}

fn scoped_id<'a>(value: &'a str, kind: &str) -> Result<&'a str, Error> {
    let mut pieces = value.split(':');
    let parts = std::array::from_fn::<_, 5, _>(|_| pieces.next().unwrap_or(""));
    if pieces.next().is_some() || parts[0] != "hw" || parts[1] != "v2" || parts[2] != kind {
        return Err(Error::InvalidReceipt);
    }
    for part in &parts[3..] {
        if part.len() != 32
            || !part
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(Error::InvalidReceipt);
        }
    }
    if parts[4].bytes().all(|byte| byte == b'0')
        || (parts[3].bytes().all(|byte| byte == b'0')) != (kind == "site")
    {
        return Err(Error::InvalidReceipt);
    }
    Ok(if kind == "site" { parts[4] } else { parts[3] })
}

fn purpose(value: &str) -> bool {
    matches!(
        value,
        "CAPTURE"
            | "RECONSTRUCTION"
            | "REVIEW"
            | "SIMULATION"
            | "SUPPORT"
            | "EXPORT"
            | "BENCHMARK"
            | "DELETION"
    )
}
