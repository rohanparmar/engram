//! Pinned native session consistency, never capture, consent or package authority.

mod validation;

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::homewalk_native_json;
use validation::{array, hash, integer, object, text};

/// Value-free failures at the native manifest consumer seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeManifestError {
    InputLimit,
    InvalidJson,
    UnsupportedNumber,
    UnsupportedVersion,
    InvalidShape,
    InvalidReference,
    InvalidTemporal,
    HashMismatch,
    InputPinMismatch,
    ReceiptMismatch,
}

impl fmt::Display for NativeManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputLimit => "native manifest input limit",
            Self::InvalidJson => "invalid native manifest JSON",
            Self::UnsupportedNumber => "unsupported native numeric representation",
            Self::UnsupportedVersion => "unsupported native manifest version",
            Self::InvalidShape => "invalid native manifest shape",
            Self::InvalidReference => "invalid native manifest reference",
            Self::InvalidTemporal => "invalid native manifest time",
            Self::HashMismatch => "native manifest hash mismatch",
            Self::InputPinMismatch => "native manifest input pin mismatch",
            Self::ReceiptMismatch => "native manifest receipt mismatch",
        })
    }
}
impl std::error::Error for NativeManifestError {}
type Error = NativeManifestError;

/// Explicit trusted allocation and nesting budget, not a native qualification.
#[derive(Clone, Copy, Debug)]
pub struct ManifestParseLimits {
    maximum_bytes: usize,
    maximum_depth: usize,
}

impl ManifestParseLimits {
    /// The byte ceiling is caller-owned; the supported JSON nesting ceiling is 64.
    ///
    /// # Errors
    /// Rejects a zero byte limit or a depth outside 1..=64.
    pub fn new(maximum_bytes: usize, maximum_depth: usize) -> Result<Self, Error> {
        if maximum_bytes == 0 || !(1..=64).contains(&maximum_depth) {
            return Err(Error::InputLimit);
        }
        Ok(Self {
            maximum_bytes,
            maximum_depth,
        })
    }
}

/// Immutable manifest facts after complete intrinsic validation and native hashes.
/// No public constructor or Deserialize path can bypass the decoder.
///
/// ```compile_fail
/// use engram_core::homewalk_native_manifest::NativeSessionManifest;
/// let forged: NativeSessionManifest = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeSessionManifest {
    document: Value,
    facts: ManifestFacts,
    raw_sha256: String,
    artifacts: Vec<NativeManifestArtifact>,
    created_at_micros: i64,
    privacy_canonical_bytes: Vec<u8>,
}

// Extracted only after complete validation, never exposed as a Deserialize
// constructor. Keeping typed facts avoids repeating JSON assumptions in getters.
#[derive(serde::Deserialize)]
struct ManifestFacts {
    session_id: String,
    site_id: String,
    manifest_sha256: String,
    status: String,
    created_at_utc: String,
    applicability: String,
    degraded_state: Option<String>,
    parent_receipt_sha256: Option<String>,
    participant_ids: Vec<String>,
    privacy: PrivacyFacts,
}

#[derive(serde::Deserialize)]
struct PrivacyFacts {
    label_id: String,
    privacy_label: String,
}

impl fmt::Debug for NativeSessionManifest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeSessionManifest([REDACTED])")
    }
}

impl NativeSessionManifest {
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.facts.session_id
    }
    #[must_use]
    pub fn site_id(&self) -> &str {
        &self.facts.site_id
    }
    #[must_use]
    pub fn raw_sha256_hex(&self) -> &str {
        &self.raw_sha256
    }
    #[must_use]
    pub fn manifest_sha256_hex(&self) -> &str {
        &self.facts.manifest_sha256
    }
    #[must_use]
    pub fn privacy_label_id(&self) -> &str {
        &self.facts.privacy.label_id
    }
    #[must_use]
    pub fn privacy_label(&self) -> &str {
        &self.facts.privacy.privacy_label
    }
    #[must_use]
    pub fn status(&self) -> &str {
        &self.facts.status
    }
    #[must_use]
    pub fn created_at_utc(&self) -> &str {
        &self.facts.created_at_utc
    }
    /// Python-native comparison key; fractions truncate to microseconds before
    /// epoch conversion. This is not a calibrated observation clock.
    #[must_use]
    pub const fn created_at_micros(&self) -> i64 {
        self.created_at_micros
    }
    #[must_use]
    pub fn applicability(&self) -> &str {
        &self.facts.applicability
    }
    #[must_use]
    pub fn degraded_state(&self) -> Option<&str> {
        self.facts.degraded_state.as_deref()
    }
    #[must_use]
    pub fn parent_receipt_sha256(&self) -> Option<&str> {
        self.facts.parent_receipt_sha256.as_deref()
    }
    #[must_use]
    pub fn participant_ids(&self) -> impl ExactSizeIterator<Item = &str> {
        self.facts.participant_ids.iter().map(String::as_str)
    }
    #[must_use]
    pub fn artifacts(&self) -> &[NativeManifestArtifact] {
        &self.artifacts
    }
    /// Canonical complete native privacy label bytes, not an authorization receipt.
    #[must_use]
    pub fn privacy_canonical_bytes(&self) -> &[u8] {
        &self.privacy_canonical_bytes
    }
}

/// Original native artifact references; a hash is not proof that the bytes exist.
///
/// ```compile_fail
/// use engram_core::homewalk_native_manifest::NativeManifestArtifact;
/// let forged: NativeManifestArtifact = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeManifestArtifact {
    artifact_id: String,
    sha256: String,
    byte_count: u64,
    stream_id: Option<String>,
    role: String,
    privacy_label: String,
}

impl fmt::Debug for NativeManifestArtifact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeManifestArtifact([REDACTED])")
    }
}

impl NativeManifestArtifact {
    #[must_use]
    pub fn artifact_id(&self) -> &str {
        &self.artifact_id
    }
    #[must_use]
    pub fn sha256_hex(&self) -> &str {
        &self.sha256
    }
    #[must_use]
    pub const fn byte_count(&self) -> u64 {
        self.byte_count
    }
    #[must_use]
    pub fn stream_id(&self) -> Option<&str> {
        self.stream_id.as_deref()
    }
    #[must_use]
    pub fn role(&self) -> &str {
        &self.role
    }
    #[must_use]
    pub fn privacy_label(&self) -> &str {
        &self.privacy_label
    }
}

/// Validate original native metadata without reading media or granting authority.
///
/// # Errors
/// Rejects input/number limits, duplicate/unknown fields, unsupported versions,
/// invalid native shape/scope/order/privacy/time/references and either self hash.
pub fn decode_session_manifest(
    wire: &[u8],
    limits: ManifestParseLimits,
) -> Result<NativeSessionManifest, Error> {
    let document = validation::parse(wire, limits)?;
    validation::manifest(&document)?;
    finish_manifest(wire, document)
}

fn finish_manifest(wire: &[u8], document: Value) -> Result<NativeSessionManifest, Error> {
    let mut material = document.clone();
    material
        .as_object_mut()
        .ok_or(Error::InvalidJson)?
        .remove("manifest_sha256");
    if hash(&material)? != text(&document["manifest_sha256"])? {
        return Err(Error::HashMismatch);
    }
    let artifacts = document["artifacts"]
        .as_array()
        .ok_or(Error::InvalidShape)?
        .iter()
        .map(|value| {
            Ok(NativeManifestArtifact {
                artifact_id: text(&value["artifact_id"])?.into(),
                sha256: text(&value["sha256"])?.into(),
                byte_count: integer(&value["size_bytes"], 0, u64::MAX)?,
                stream_id: value["stream_id"].as_str().map(str::to_owned),
                role: text(&value["role"])?.into(),
                privacy_label: text(&value["privacy_label"])?.into(),
            })
        })
        .collect::<Result<_, Error>>()?;
    let created_at_micros =
        crate::homewalk_native_timestamp::timestamp_micros(text(&document["created_at_utc"])?)
            .map_err(|_| Error::InvalidTemporal)?;
    let privacy_canonical_bytes =
        homewalk_native_json::encode(&document["privacy"]).map_err(|_| Error::InvalidJson)?;
    let facts = serde_json::from_value(document.clone()).map_err(|_| Error::InvalidShape)?;
    Ok(NativeSessionManifest {
        document,
        facts,
        artifacts,
        created_at_micros,
        privacy_canonical_bytes,
        raw_sha256: hex(&Sha256::digest(wire)),
    })
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(
        String::with_capacity(bytes.len() * 2),
        |mut result, byte| {
            write!(result, "{byte:02x}").expect("String write");
            result
        },
    )
}

/// Explicit personal 1.1 manifest consistency under a checked original policy.
/// The ordinary decoder retains participant semantics. This authenticates no
/// source and supplies neither a manifest-validation receipt nor current access.
/// # Errors
/// Rejects unsupported versions, altered personal policy scope/privacy, invalid
/// native structure, hashes, references or resource limits.
pub fn decode_personal_session_manifest(
    wire: &[u8],
    limits: ManifestParseLimits,
    policy: &crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
) -> Result<NativeSessionManifest, Error> {
    let document = validation::parse(wire, limits)?;
    validation::personal_manifest(&document, policy)?;
    finish_manifest(wire, document)
}

/// Explicit bounded personal 1.2 metadata under the original checked policy.
/// This admits no source and grants no current access or physical qualification.
/// # Errors
/// Rejects wrong versions/source profiles, altered personal scope/privacy,
/// invalid references, hashes or resource limits.
pub fn decode_bounded_personal_session_manifest(
    wire: &[u8],
    limits: ManifestParseLimits,
    policy: &crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
) -> Result<NativeSessionManifest, Error> {
    let document = validation::parse(wire, limits)?;
    validation::bounded_personal_manifest(&document, policy)?;
    finish_manifest(wire, document)
}

/// Immutable installed pins, reviewed from the exact native `INPUT_PATHS`.
/// These identify source inputs; they never assert that producer execution ran.
pub struct ManifestValidationInputs {
    files: BTreeMap<String, String>,
}

impl ManifestValidationInputs {
    /// Exact fixed-revision installed pins; no caller-supplied digest constructor.
    ///
    /// # Panics
    /// Only if the compiled, checked-in source-pin contract is malformed.
    #[must_use]
    pub fn pinned_fceb11b() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs.json"
        ))
        .expect("compiled source pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }
    /// Separately reviewed aa9 source pins; no caller-supplied digest constructor.
    ///
    /// # Panics
    /// Only if the compiled, checked-in source-pin contract is malformed.
    #[must_use]
    pub fn pinned_aa9aad6() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs-aa9aad6.json"
        ))
        .expect("compiled aa9 source pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }
    /// Separately audited app source pins; no caller-supplied digest constructor.
    /// # Panics
    /// Only if the compiled, checked-in source-pin contract is malformed.
    #[must_use]
    pub fn pinned_8f16d1b() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs-8f16d1b.json"
        ))
        .expect("compiled app source pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }
    /// Independently audited 2271d48 pins; equal input bytes retain distinct provenance.
    /// # Panics
    /// Only if the compiled, checked-in source-pin contract is malformed.
    #[must_use]
    pub fn pinned_2271d48() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs-2271d48.json"
        ))
        .expect("compiled 2271d48 source pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }
    #[must_use]
    pub fn files(&self) -> impl ExactSizeIterator<Item = (&str, &str)> {
        self.files
            .iter()
            .map(|(path, digest)| (path.as_str(), digest.as_str()))
    }

    pub(crate) fn personal_29ffae6() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs-personal-29ffae6.json"
        ))
        .expect("compiled personal validator pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }

    pub(crate) fn personal_b830c82() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs-personal-b830c82.json"
        ))
        .expect("compiled b830 personal validator pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }

    pub(crate) fn personal_bounded_ba715806() -> Self {
        let pins: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/native-manifest-inputs-personal-bounded-ba715806.json"
        ))
        .expect("compiled bounded personal validator pins");
        Self {
            files: serde_json::from_value(pins["files"].clone()).expect("compiled exact input map"),
        }
    }
}

/// Correlated native receipt facts, not native execution or source authorization.
///
/// ```compile_fail
/// use engram_core::homewalk_native_manifest::NativeManifestValidationReceipt;
/// let forged: NativeManifestValidationReceipt = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeManifestValidationReceipt {
    facts: ReceiptFacts,
    raw_sha256: String,
}

#[derive(serde::Deserialize)]
struct ReceiptFacts {
    receipt_sha256: String,
    operation_id: String,
    session_id: String,
    manifest_path: String,
    repository_root: String,
}

impl fmt::Debug for NativeManifestValidationReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeManifestValidationReceipt([REDACTED])")
    }
}

impl NativeManifestValidationReceipt {
    #[must_use]
    pub fn raw_sha256_hex(&self) -> &str {
        &self.raw_sha256
    }
    #[must_use]
    pub fn receipt_sha256_hex(&self) -> &str {
        &self.facts.receipt_sha256
    }
    #[must_use]
    pub fn operation_id(&self) -> &str {
        &self.facts.operation_id
    }
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.facts.session_id
    }
    #[must_use]
    pub fn manifest_path(&self) -> &str {
        &self.facts.manifest_path
    }
    #[must_use]
    pub fn repository_root(&self) -> &str {
        &self.facts.repository_root
    }
}

/// Decode the actual native `validate()` output, correlated to checked metadata.
///
/// Input files use the immutable installed pin set. The manifest's original
/// relative path adds its exact raw digest; a collision cannot replace a pin.
/// Paths remain provenance strings and no source filesystem is accessed.
///
/// # Errors
/// Rejects malformed/unknown receipt fields, wrong versions/counts/metadata,
/// changed/missing/extra input pins, invalid source paths and either receipt hash.
pub fn decode_manifest_validation_receipt(
    wire: &[u8],
    manifest: &NativeSessionManifest,
    inputs: &ManifestValidationInputs,
    limits: ManifestParseLimits,
) -> Result<NativeManifestValidationReceipt, Error> {
    decode_receipt(wire, manifest, inputs, limits, ReceiptProfile::Participant)
}

#[derive(Clone, Copy)]
enum ReceiptProfile {
    Participant,
    Personal,
    PersonalBounded,
}

impl ReceiptProfile {
    const fn version(self) -> &'static str {
        match self {
            Self::Participant => "1.0.0",
            Self::Personal => "1.1.0",
            Self::PersonalBounded => "1.2.0",
        }
    }

    fn validate_shape(self, document: &Value) -> Result<(), Error> {
        let fields = "schema_version contract_version operation_id status exit_code repository_root manifest_path manifest_sha256 session_id capability_count clock_count stream_count participant_count artifact_count model_count interruption_count media_payload_reads privacy_label parent_receipt_sha256 applicability degraded_state input_sha256 receipt_sha256";
        match self {
            Self::Participant => {
                object(document, fields, "")?;
            }
            Self::Personal | Self::PersonalBounded => {
                object(document, &format!("{fields} validation_profile"), "")?;
                let expected = if matches!(self, Self::PersonalBounded) {
                    "PERSONAL_DEVICE_BOUNDED_1_2"
                } else {
                    "PERSONAL_DEVICE_1_1"
                };
                if document["validation_profile"] != expected {
                    return Err(Error::UnsupportedVersion);
                }
            }
        }
        Ok(())
    }
}

fn decode_receipt(
    wire: &[u8],
    manifest: &NativeSessionManifest,
    inputs: &ManifestValidationInputs,
    limits: ManifestParseLimits,
    profile: ReceiptProfile,
) -> Result<NativeManifestValidationReceipt, Error> {
    let document = validation::parse(wire, limits)?;
    profile.validate_shape(&document)?;
    if document["schema_version"] != profile.version()
        || document["contract_version"] != profile.version()
        || manifest.document["schema_version"] != profile.version()
    {
        return Err(Error::UnsupportedVersion);
    }
    if document["status"] != "PASS"
        || document["exit_code"].as_u64() != Some(0)
        || document["media_payload_reads"].as_u64() != Some(0)
    {
        return Err(Error::ReceiptMismatch);
    }
    let root = text(&document["repository_root"])?;
    let path = text(&document["manifest_path"])?;
    validation::check(
        root.starts_with('/')
            && !root.contains('\0')
            && !path.contains('\0')
            && path
                .split('/')
                .all(|part| !part.is_empty() && !matches!(part, "." | "..")),
    )?;
    let mut expected_inputs = inputs.files.clone();
    if expected_inputs
        .get(path)
        .is_some_and(|digest| digest != manifest.raw_sha256_hex())
    {
        return Err(Error::InputPinMismatch);
    }
    expected_inputs.insert(path.into(), manifest.raw_sha256_hex().into());
    let expected_inputs = Value::Object(
        expected_inputs
            .into_iter()
            .map(|(path, digest)| (path, Value::String(digest)))
            .collect(),
    );
    if document["input_sha256"] != expected_inputs {
        return Err(Error::InputPinMismatch);
    }
    for field in [
        "manifest_sha256",
        "session_id",
        "parent_receipt_sha256",
        "applicability",
        "degraded_state",
    ] {
        if document[field] != manifest.document[field] {
            return Err(Error::ReceiptMismatch);
        }
    }
    if document["privacy_label"] != manifest.document["privacy"]["privacy_label"] {
        return Err(Error::ReceiptMismatch);
    }
    for (collection, count) in [
        ("capabilities", "capability_count"),
        ("clocks", "clock_count"),
        ("streams", "stream_count"),
        ("participant_ids", "participant_count"),
        ("artifacts", "artifact_count"),
        ("models", "model_count"),
        ("interruptions", "interruption_count"),
    ] {
        let maximum =
            if collection == "artifacts" && matches!(profile, ReceiptProfile::PersonalBounded) {
                32768
            } else {
                4096
            };
        let expected = u64::try_from(array(&manifest.document[collection], 0, maximum)?.len())
            .map_err(|_| Error::InputLimit)?;
        if document[count].as_u64() != Some(expected) {
            return Err(Error::ReceiptMismatch);
        }
    }
    let identity = serde_json::json!({"version":profile.version(), "manifest_sha256":manifest.manifest_sha256_hex(), "inputs":document["input_sha256"]});
    if document["operation_id"] != format!("session-manifest-{}", &hash(&identity)?[..24]) {
        return Err(Error::ReceiptMismatch);
    }
    let mut material = document.clone();
    material
        .as_object_mut()
        .ok_or(Error::InvalidJson)?
        .remove("receipt_sha256");
    if text(&document["receipt_sha256"])? != hash(&material)? {
        return Err(Error::HashMismatch);
    }
    Ok(NativeManifestValidationReceipt {
        facts: serde_json::from_value(document).map_err(|_| Error::InvalidShape)?,
        raw_sha256: hex(&Sha256::digest(wire)),
    })
}

/// Explicit personal receipt validation under the separately pinned 29ff validator.
/// # Errors
/// Rejects unsupported profiles, altered metadata, input pins or receipt hashes.
pub fn decode_personal_manifest_validation_receipt(
    wire: &[u8],
    manifest: &NativeSessionManifest,
    limits: ManifestParseLimits,
) -> Result<NativeManifestValidationReceipt, Error> {
    decode_personal_manifest_receipt_with_inputs(
        wire,
        manifest,
        &ManifestValidationInputs::personal_29ffae6(),
        limits,
    )
}

/// Explicit bounded 1.2 receipt under the immutable ba715806 validator inputs.
/// A consistent receipt proves neither producer execution nor current access.
/// # Errors
/// Rejects unsupported profiles, altered metadata, input pins or receipt hashes.
pub fn decode_bounded_personal_manifest_validation_receipt(
    wire: &[u8],
    manifest: &NativeSessionManifest,
    limits: ManifestParseLimits,
) -> Result<NativeManifestValidationReceipt, Error> {
    decode_receipt(
        wire,
        manifest,
        &ManifestValidationInputs::personal_bounded_ba715806(),
        limits,
        ReceiptProfile::PersonalBounded,
    )
}

pub(crate) fn decode_personal_manifest_receipt_with_inputs(
    wire: &[u8],
    manifest: &NativeSessionManifest,
    inputs: &ManifestValidationInputs,
    limits: ManifestParseLimits,
) -> Result<NativeManifestValidationReceipt, Error> {
    decode_receipt(wire, manifest, inputs, limits, ReceiptProfile::Personal)
}
