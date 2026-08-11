//! Draft default-deny source admission for integrity-verified events.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::sync::Arc;

use ed25519_dalek::VerifyingKey;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::event::{valid_registration_text, SchemaAdmissionReceipt, SchemaValidatedEventEnvelope};
use crate::proto::EventEnvelope;
use crate::signature::{
    has_canonical_compressed_y, key_id, verify, IntegrityError, IntegrityReceipt,
    IntegrityVerifiedEventEnvelope, KeyValidity, VerificationKeyRecord, INTEGRITY_PROFILE,
};

const POLICY_STATUS: &str = "draft-candidate-not-approved";
const DECISION_FORMAT_VERSION: u8 = 1;
const MAX_POLICY_BYTES: usize = 1_048_576;
const MAX_SOURCES: usize = 4_096;
const MAX_KEYS_PER_SOURCE: usize = 64;
const MAX_EVENT_TYPES_PER_SOURCE: usize = 256;
const INTEGRITY_PROFILE_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-integrity/draft-m1-002-profile.json"
));

/// Draft source-admission profile implemented by this candidate.
pub const SOURCE_ADMISSION_PROFILE: &str = "engram.event-source-admission/draft-m1-002-v1";

/// Key lifecycle state applied by one immutable policy snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyLifecycle {
    /// The key admits events inside its half-open validity interval.
    Active,
    /// The key admits delayed events from its completed historical interval.
    Retired,
    /// The key admits no new event under this snapshot.
    Revoked,
    /// The key admits no new event under this snapshot because compromise is known.
    Compromised,
}

/// Immutable receipt retained only inside a source-policy-matched envelope.
#[derive(PartialEq, Eq)]
pub struct SourcePolicyMatchReceipt {
    format_version: u8,
    policy_snapshot_sha256: [u8; 32],
    policy_epoch: u64,
    key_lifecycle: KeyLifecycle,
}

impl Debug for SourcePolicyMatchReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SourcePolicyMatchReceipt")
            .field("format_version", &self.format_version)
            .field("profile", &SOURCE_ADMISSION_PROFILE)
            .field("policy_snapshot_sha256", &"<redacted>")
            .field("policy_epoch", &"<redacted>")
            .field("key_lifecycle", &self.key_lifecycle)
            .finish()
    }
}

impl SourcePolicyMatchReceipt {
    /// Receipt format revision.
    #[must_use]
    pub const fn format_version(&self) -> u8 {
        self.format_version
    }

    /// Draft source-admission profile identifier.
    #[must_use]
    pub const fn profile(&self) -> &'static str {
        SOURCE_ADMISSION_PROFILE
    }

    /// SHA-256 of the exact immutable policy bytes used for this decision.
    #[must_use]
    pub const fn policy_snapshot_sha256(&self) -> &[u8; 32] {
        &self.policy_snapshot_sha256
    }

    /// Monotonic epoch declared by the exact policy snapshot.
    #[must_use]
    pub const fn policy_epoch(&self) -> u64 {
        self.policy_epoch
    }

    /// Lifecycle state applied by the immutable snapshot.
    #[must_use]
    pub const fn key_lifecycle(&self) -> KeyLifecycle {
        self.key_lifecycle
    }
}

/// An integrity-verified event that matches one exact source-policy snapshot.
///
/// This type does not prove that the snapshot is currently activated. A ledger
/// must atomically compare the receipt digest and policy epoch with its active
/// authority before append.
pub struct SourcePolicyMatchedEventEnvelope {
    verified: IntegrityVerifiedEventEnvelope,
    receipt: SourcePolicyMatchReceipt,
}

impl Debug for SourcePolicyMatchedEventEnvelope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SourcePolicyMatchedEventEnvelope")
            .field("verified", &"<redacted>")
            .field("receipt", &"<redacted>")
            .finish()
    }
}

impl SourcePolicyMatchedEventEnvelope {
    /// Returns the source-policy-matched typed event by borrow.
    #[must_use]
    pub const fn event(&self) -> &EventEnvelope {
        self.verified.event()
    }

    /// Returns the exact signed bytes by borrow.
    #[must_use]
    pub fn original_wire(&self) -> &[u8] {
        self.verified.original_wire()
    }

    /// Returns the prior schema-admission receipt by borrow.
    #[must_use]
    pub const fn schema_receipt(&self) -> &SchemaAdmissionReceipt {
        self.verified.schema_receipt()
    }

    /// Returns the prior integrity receipt by borrow.
    #[must_use]
    pub const fn integrity_receipt(&self) -> &IntegrityReceipt {
        self.verified.integrity_receipt()
    }

    /// Returns the source-policy match receipt by borrow.
    #[must_use]
    pub const fn source_policy_match_receipt(&self) -> &SourcePolicyMatchReceipt {
        &self.receipt
    }
}

/// A compiled immutable, default-deny source-admission snapshot.
pub struct SourceAdmissionPolicySnapshot {
    exact_bytes: Arc<[u8]>,
    sha256: [u8; 32],
    policy_epoch: u64,
    sources: Vec<SourceRecord>,
}

impl Debug for SourceAdmissionPolicySnapshot {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SourceAdmissionPolicySnapshot")
            .field("exact_bytes", &"<redacted>")
            .field("sha256", &"<redacted>")
            .field("policy_epoch", &"<redacted>")
            .field("source_count", &self.sources.len())
            .finish()
    }
}

impl SourceAdmissionPolicySnapshot {
    /// Compiles exact JSON policy bytes into a bounded immutable snapshot.
    ///
    /// Parsing a Draft fixture does not activate it as a production policy.
    ///
    /// # Errors
    ///
    /// Returns a bounded [`SourceAdmissionPolicyError`] for malformed,
    /// unsupported, ambiguous, or noncanonical policy data.
    pub fn compile(exact_policy_bytes: Box<[u8]>) -> Result<Self, SourceAdmissionPolicyError> {
        if exact_policy_bytes.is_empty() {
            return Err(SourceAdmissionPolicyError::MalformedPolicy);
        }
        if exact_policy_bytes.len() > MAX_POLICY_BYTES {
            return Err(SourceAdmissionPolicyError::PolicyTooLarge);
        }
        let document: PolicyDocument = serde_json::from_slice(&exact_policy_bytes)
            .map_err(|_| SourceAdmissionPolicyError::MalformedPolicy)?;
        if document.profile != SOURCE_ADMISSION_PROFILE || document.status != POLICY_STATUS {
            return Err(SourceAdmissionPolicyError::UnsupportedPolicyProfile);
        }
        if document.policy_epoch == 0 {
            return Err(SourceAdmissionPolicyError::UnsupportedPolicyProfile);
        }
        let expected_integrity_digest: [u8; 32] = Sha256::digest(INTEGRITY_PROFILE_MANIFEST).into();
        let declared_integrity_digest = decode_hex::<32>(&document.integrity_profile_sha256)
            .ok_or(SourceAdmissionPolicyError::UnsupportedIntegrityProfile)?;
        if document.integrity_profile != INTEGRITY_PROFILE
            || declared_integrity_digest != expected_integrity_digest
        {
            return Err(SourceAdmissionPolicyError::UnsupportedIntegrityProfile);
        }
        let effective_at = compile_timestamp(document.effective_at)?;
        if document.sources.is_empty() || document.sources.len() > MAX_SOURCES {
            return Err(SourceAdmissionPolicyError::InvalidSourceBinding);
        }

        let mut sources = Vec::with_capacity(document.sources.len());
        let mut global_key_ids = BTreeSet::new();
        let mut previous_binding = None;
        for source in document.sources {
            let compiled = compile_source(source, effective_at)?;
            let binding = compiled.binding.sort_key();
            if previous_binding
                .as_ref()
                .is_some_and(|previous| previous >= &binding)
            {
                return Err(SourceAdmissionPolicyError::DuplicateOrAmbiguousSource);
            }
            for key in &compiled.keys {
                if !global_key_ids.insert(key.key_id) {
                    return Err(SourceAdmissionPolicyError::DuplicateOrAmbiguousKey);
                }
            }
            previous_binding = Some(binding);
            sources.push(compiled);
        }

        let sha256 = Sha256::digest(&exact_policy_bytes).into();
        Ok(Self {
            exact_bytes: Arc::from(exact_policy_bytes),
            sha256,
            policy_epoch: document.policy_epoch,
            sources,
        })
    }

    /// SHA-256 of the exact policy bytes.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Monotonic epoch declared by these exact policy bytes.
    ///
    /// This accessor identifies the compiled snapshot only. It does not prove
    /// that any authority authenticated, approved, or activated the snapshot.
    #[must_use]
    pub const fn policy_epoch(&self) -> u64 {
        self.policy_epoch
    }

    /// Returns the exact immutable policy bytes.
    #[must_use]
    pub fn exact_bytes(&self) -> &[u8] {
        &self.exact_bytes
    }

    /// Verifies one signed event against one uniquely matched source policy.
    ///
    /// This decision proves a match under these exact snapshot bytes only. It
    /// grants no current-policy status, ledger eligibility, physical-action
    /// authority, truth status, or durable acknowledgement.
    ///
    /// # Errors
    ///
    /// Returns [`SourceAdmissionError`] when the source, capability, key,
    /// lifecycle, profile, or cryptographic integrity is not admitted.
    pub fn evaluate(
        &self,
        event: SchemaValidatedEventEnvelope,
    ) -> Result<SourcePolicyMatchedEventEnvelope, SourceAdmissionError> {
        let signature = event
            .event()
            .signature
            .as_ref()
            .ok_or(SourceAdmissionError::SignatureRequired)?;
        let binding = SourceBinding::from_event(event.event());
        let source = self
            .sources
            .binary_search_by_key(&binding.sort_key(), |candidate| {
                candidate.binding.sort_key()
            })
            .ok()
            .map(|index| &self.sources[index])
            .ok_or(SourceAdmissionError::SourceAuthenticationRejected)?;
        let signature_key_id: [u8; 16] = signature
            .key_id
            .as_slice()
            .try_into()
            .map_err(|_| SourceAdmissionError::SourceAuthenticationRejected)?;
        let key = source
            .keys
            .binary_search_by_key(&signature_key_id, |candidate| candidate.key_id)
            .ok()
            .map(|index| &source.keys[index])
            .ok_or(SourceAdmissionError::SourceAuthenticationRejected)?;
        let verification_record = VerificationKeyRecord::new(&key.public_key, key.validity);
        let verified = verify(event, &verification_record).map_err(|error| {
            if key.lifecycle == KeyLifecycle::Retired && error == IntegrityError::KeyOutsideValidity
            {
                SourceAdmissionError::KeyRetiredOutsideHistoricalWindow
            } else if error == IntegrityError::KeyOutsideValidity {
                SourceAdmissionError::IntegrityRejected(error)
            } else {
                SourceAdmissionError::SourceAuthenticationRejected
            }
        })?;
        match key.lifecycle {
            KeyLifecycle::Revoked => return Err(SourceAdmissionError::KeyRevoked),
            KeyLifecycle::Compromised => return Err(SourceAdmissionError::KeyCompromised),
            KeyLifecycle::Active | KeyLifecycle::Retired => {}
        }
        if source
            .allowed_event_types
            .binary_search(&verified.event().event_type)
            .is_err()
        {
            return Err(SourceAdmissionError::SourceCapabilityDenied);
        }
        let receipt = SourcePolicyMatchReceipt {
            format_version: DECISION_FORMAT_VERSION,
            policy_snapshot_sha256: self.sha256,
            policy_epoch: self.policy_epoch,
            key_lifecycle: key.lifecycle,
        };
        Ok(SourcePolicyMatchedEventEnvelope { verified, receipt })
    }
}

/// Stable policy-compilation failure without source or key material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceAdmissionPolicyError {
    /// The exact policy exceeds the bounded compiler input limit.
    PolicyTooLarge,
    /// The exact policy bytes do not decode as the bounded declared shape.
    MalformedPolicy,
    /// The policy profile, status, defaults, or receipt version is unsupported.
    UnsupportedPolicyProfile,
    /// The integrity profile identifier or manifest digest is unsupported.
    UnsupportedIntegrityProfile,
    /// A source binding is malformed or unbounded.
    InvalidSourceBinding,
    /// A key record, lifecycle timestamp, or key identity is invalid.
    InvalidKeyRecord,
    /// Source records are duplicated, ambiguous, or not strictly sorted.
    DuplicateOrAmbiguousSource,
    /// Key records are duplicated, ambiguous, or not strictly sorted.
    DuplicateOrAmbiguousKey,
    /// Key validity intervals overlap or are not ordered by start time.
    InvalidRotationSchedule,
}

impl Display for SourceAdmissionPolicyError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::PolicyTooLarge => "source-admission policy exceeds its size limit",
            Self::MalformedPolicy => "source-admission policy is malformed",
            Self::UnsupportedPolicyProfile => "source-admission policy profile is unsupported",
            Self::UnsupportedIntegrityProfile => "integrity profile is unsupported by policy",
            Self::InvalidSourceBinding => "source-admission binding is invalid",
            Self::InvalidKeyRecord => "source-admission key record is invalid",
            Self::DuplicateOrAmbiguousSource => "source-admission source is ambiguous",
            Self::DuplicateOrAmbiguousKey => "source-admission key is ambiguous",
            Self::InvalidRotationSchedule => "source-admission key rotation is invalid",
        })
    }
}

impl Error for SourceAdmissionPolicyError {}

/// Stable per-event source-admission failure without source or key material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceAdmissionError {
    /// Canonical ledger admission requires a signature.
    SignatureRequired,
    /// Source, key, or signature authentication failed without registry disclosure.
    SourceAuthenticationRejected,
    /// The source is not allowed to emit this exact event type.
    SourceCapabilityDenied,
    /// A retired key signed outside its historical interval.
    KeyRetiredOutsideHistoricalWindow,
    /// The selected key is revoked in the current snapshot.
    KeyRevoked,
    /// The selected key is compromised in the current snapshot.
    KeyCompromised,
    /// Cryptographic integrity verification rejected the event.
    IntegrityRejected(IntegrityError),
}

impl Display for SourceAdmissionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::SignatureRequired => "signed source is required",
            Self::SourceAuthenticationRejected => "event source authentication is rejected",
            Self::SourceCapabilityDenied => "event source capability is denied",
            Self::KeyRetiredOutsideHistoricalWindow => {
                "retired event key is outside its historical interval"
            }
            Self::KeyRevoked => "event key is revoked",
            Self::KeyCompromised => "event key is compromised",
            Self::IntegrityRejected(_) => "event integrity is rejected",
        })
    }
}

impl Error for SourceAdmissionError {}

struct SourceRecord {
    binding: SourceBinding,
    allowed_event_types: Vec<String>,
    keys: Vec<KeyRecord>,
}

struct KeyRecord {
    public_key: VerifyingKey,
    key_id: [u8; 16],
    validity: KeyValidity,
    not_before: Timestamp,
    not_after: Timestamp,
    lifecycle: KeyLifecycle,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SourceBinding {
    tenant: [u8; 16],
    site: [u8; 16],
    source_actor: [u8; 16],
    robot: Option<[u8; 16]>,
}

impl SourceBinding {
    fn from_event(event: &EventEnvelope) -> Self {
        Self {
            tenant: event
                .tenant_id
                .as_slice()
                .try_into()
                .expect("schema-valid tenant UUID"),
            site: event
                .site_id
                .as_slice()
                .try_into()
                .expect("schema-valid site UUID"),
            source_actor: event
                .source_actor_id
                .as_slice()
                .try_into()
                .expect("schema-valid source UUID"),
            robot: (!event.robot_id.is_empty()).then(|| {
                event
                    .robot_id
                    .as_slice()
                    .try_into()
                    .expect("schema-valid robot UUID")
            }),
        }
    }

    const fn sort_key(self) -> ([u8; 16], [u8; 16], [u8; 16], Option<[u8; 16]>) {
        (self.tenant, self.site, self.source_actor, self.robot)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Timestamp {
    seconds: i64,
    nanos: u32,
}

fn compile_source(
    source: SourceDocument,
    effective_at: Timestamp,
) -> Result<SourceRecord, SourceAdmissionPolicyError> {
    let binding = SourceBinding {
        tenant: decode_uuid_v7(&source.tenant_id)?,
        site: decode_uuid_v7(&source.site_id)?,
        source_actor: decode_uuid_v7(&source.source_actor_id)?,
        robot: source.robot_id.as_deref().map(decode_uuid_v7).transpose()?,
    };
    if source.allowed_event_types.is_empty()
        || source.allowed_event_types.len() > MAX_EVENT_TYPES_PER_SOURCE
        || !strictly_sorted(&source.allowed_event_types)
        || source
            .allowed_event_types
            .iter()
            .any(|value| !valid_event_type(value))
    {
        return Err(SourceAdmissionPolicyError::InvalidSourceBinding);
    }
    if source.keys.is_empty() || source.keys.len() > MAX_KEYS_PER_SOURCE {
        return Err(SourceAdmissionPolicyError::InvalidKeyRecord);
    }

    let mut keys = Vec::with_capacity(source.keys.len());
    let mut source_key_ids = BTreeSet::new();
    let mut previous_not_before = None;
    let mut previous_not_after = None;
    for document in &source.keys {
        let key = compile_key(document)?;
        if key.lifecycle == KeyLifecycle::Retired && key.not_after > effective_at {
            return Err(SourceAdmissionPolicyError::InvalidKeyRecord);
        }
        if previous_not_before.is_some_and(|previous| previous >= key.not_before)
            || previous_not_after.is_some_and(|previous| previous > key.not_before)
        {
            return Err(SourceAdmissionPolicyError::InvalidRotationSchedule);
        }
        if !source_key_ids.insert(key.key_id) {
            return Err(SourceAdmissionPolicyError::DuplicateOrAmbiguousKey);
        }
        previous_not_before = Some(key.not_before);
        previous_not_after = Some(key.not_after);
        keys.push(key);
    }
    keys.sort_by_key(|key| key.key_id);
    Ok(SourceRecord {
        binding,
        allowed_event_types: source.allowed_event_types,
        keys,
    })
}

fn compile_key(document: &KeyDocument) -> Result<KeyRecord, SourceAdmissionPolicyError> {
    let public_key_bytes = decode_hex::<32>(&document.public_key)
        .ok_or(SourceAdmissionPolicyError::InvalidKeyRecord)?;
    let public_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|_| SourceAdmissionPolicyError::InvalidKeyRecord)?;
    if public_key.is_weak() || !has_canonical_compressed_y(&public_key_bytes) {
        return Err(SourceAdmissionPolicyError::InvalidKeyRecord);
    }
    let derived_key_id = key_id(&public_key);
    let not_before = compile_timestamp(document.not_before)?;
    let not_after = compile_timestamp(document.not_after)?;
    let validity = KeyValidity::new(
        not_before.seconds,
        not_before.nanos,
        not_after.seconds,
        not_after.nanos,
    )
    .map_err(|_| SourceAdmissionPolicyError::InvalidKeyRecord)?;
    let lifecycle = match document.lifecycle {
        LifecycleDocument::Active => KeyLifecycle::Active,
        LifecycleDocument::Retired => KeyLifecycle::Retired,
        LifecycleDocument::Revoked => KeyLifecycle::Revoked,
        LifecycleDocument::Compromised => KeyLifecycle::Compromised,
    };
    Ok(KeyRecord {
        public_key,
        key_id: derived_key_id,
        validity,
        not_before,
        not_after,
        lifecycle,
    })
}

fn compile_timestamp(document: TimestampDocument) -> Result<Timestamp, SourceAdmissionPolicyError> {
    if document.nanos >= 1_000_000_000 {
        return Err(SourceAdmissionPolicyError::InvalidKeyRecord);
    }
    Ok(Timestamp {
        seconds: document.seconds,
        nanos: document.nanos,
    })
}

fn decode_uuid_v7(value: &str) -> Result<[u8; 16], SourceAdmissionPolicyError> {
    let decoded =
        decode_hex::<16>(value).ok_or(SourceAdmissionPolicyError::InvalidSourceBinding)?;
    if decoded[6] >> 4 != 7 || decoded[8] & 0xc0 != 0x80 {
        return Err(SourceAdmissionPolicyError::InvalidSourceBinding);
    }
    Ok(decoded)
}

fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
    if value.len() != N * 2 || value.bytes().any(|byte| !byte.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = value.as_bytes();
    let mut output = [0_u8; N];
    for (index, target) in output.iter_mut().enumerate() {
        let high = hex_nibble(bytes[index * 2])?;
        let low = hex_nibble(bytes[index * 2 + 1])?;
        *target = high << 4 | low;
    }
    Some(output)
}

const fn hex_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        _ => None,
    }
}

fn strictly_sorted<T: Ord>(values: &[T]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

fn valid_event_type(value: &str) -> bool {
    valid_registration_text(value)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyDocument {
    profile: String,
    status: String,
    policy_epoch: u64,
    integrity_profile: String,
    integrity_profile_sha256: String,
    effective_at: TimestampDocument,
    sources: Vec<SourceDocument>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceDocument {
    tenant_id: String,
    site_id: String,
    source_actor_id: String,
    robot_id: Option<String>,
    allowed_event_types: Vec<String>,
    keys: Vec<KeyDocument>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyDocument {
    public_key: String,
    not_before: TimestampDocument,
    not_after: TimestampDocument,
    lifecycle: LifecycleDocument,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimestampDocument {
    seconds: i64,
    nanos: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum LifecycleDocument {
    Active,
    Retired,
    Revoked,
    Compromised,
}
