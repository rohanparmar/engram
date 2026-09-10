//! Draft Ed25519 signing and verification for schema-validated events.

use std::error::Error;
use std::fmt::{Debug, Display, Formatter};

use ed25519_dalek::{Signature as Ed25519Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::event::{
    SchemaAdmissionReceipt, SchemaValidatedEventEnvelope, MAX_EVENT_ENVELOPE_BYTES,
};
use crate::hash::{canonical_event_wire, content_hash, CanonicalContentError};
use crate::proto::{EventEnvelope, Signature as EventSignature};

const SIGNATURE_ALGORITHM: &str = "Ed25519";
const SIGNATURE_DOMAIN: &[u8] = b"ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0";
const KEY_ID_BYTES: usize = 16;
const RECEIPT_FORMAT_VERSION: u8 = 1;
const PROFILE_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-integrity/draft-m1-002-profile.json"
));

/// Draft integrity profile implemented by this bounded candidate.
pub const INTEGRITY_PROFILE: &str = "engram.event-integrity/draft-m1-002-v1";

/// Half-open validity interval `[not_before, not_after)` for one key version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyValidity {
    not_before: (i64, u32),
    not_after: (i64, u32),
}

impl KeyValidity {
    /// Constructs a bounded key interval.
    ///
    /// # Errors
    ///
    /// Returns [`IntegrityError::InvalidKeyValidity`] for invalid nanoseconds
    /// or an empty/reversed interval.
    pub fn new(
        not_before_seconds: i64,
        not_before_nanos: u32,
        not_after_seconds: i64,
        not_after_nanos: u32,
    ) -> Result<Self, IntegrityError> {
        if not_before_nanos >= 1_000_000_000
            || not_after_nanos >= 1_000_000_000
            || (not_before_seconds, not_before_nanos) >= (not_after_seconds, not_after_nanos)
        {
            return Err(IntegrityError::InvalidKeyValidity);
        }
        Ok(Self {
            not_before: (not_before_seconds, not_before_nanos),
            not_after: (not_after_seconds, not_after_nanos),
        })
    }

    fn contains(self, seconds: i64, nanos: u32) -> bool {
        self.not_before <= (seconds, nanos) && (seconds, nanos) < self.not_after
    }

    /// Temporal consistency only, not key lifecycle, trust or action Authority.
    /// Owners must supply their trusted current clock, including after waits;
    /// a historical Event timestamp is not a current-use check.
    #[must_use]
    pub fn valid_at(self, seconds: i64, nanos: u32) -> bool {
        crate::claim::ExactTimestamp::new(seconds, nanos).is_ok() && self.contains(seconds, nanos)
    }
}

/// A workload/device signing key paired with its bounded validity interval.
pub struct SigningKeyRecord<'a> {
    key: &'a SigningKey,
    validity: KeyValidity,
}

impl Debug for SigningKeyRecord<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SigningKeyRecord")
            .field("key", &"<redacted>")
            .field("key_id", &"<redacted>")
            .field("validity", &self.validity)
            .finish()
    }
}

impl<'a> SigningKeyRecord<'a> {
    /// Associates an Ed25519 private key with a reviewed validity interval.
    #[must_use]
    pub const fn new(key: &'a SigningKey, validity: KeyValidity) -> Self {
        Self { key, validity }
    }
}

/// A workload/device verification key paired with the same key-version window.
pub struct VerificationKeyRecord<'a> {
    key: &'a VerifyingKey,
    validity: KeyValidity,
}

impl Debug for VerificationKeyRecord<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VerificationKeyRecord")
            .field("key", &"<redacted>")
            .field("key_id", &"<redacted>")
            .field("validity", &self.validity)
            .finish()
    }
}

impl<'a> VerificationKeyRecord<'a> {
    /// Associates an Ed25519 public key with a reviewed validity interval.
    #[must_use]
    pub const fn new(key: &'a VerifyingKey, validity: KeyValidity) -> Self {
        Self { key, validity }
    }
}

/// Exact Draft-profile bytes produced by signing.
pub struct CanonicallySignedEventEnvelope {
    wire: Box<[u8]>,
}

impl Debug for CanonicallySignedEventEnvelope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CanonicallySignedEventEnvelope")
            .field("wire_len", &self.wire.len())
            .field("wire", &"<redacted>")
            .finish()
    }
}

impl CanonicallySignedEventEnvelope {
    /// Returns exact canonical bytes for schema re-admission and persistence.
    #[must_use]
    pub fn wire(&self) -> &[u8] {
        &self.wire
    }
}

/// Non-detachable integrity proof stored only inside a verified envelope.
#[derive(PartialEq, Eq)]
pub struct IntegrityReceipt {
    format_version: u8,
    integrity_profile_sha256: [u8; 32],
    exact_wire_sha256: [u8; 32],
    content_hash: [u8; 32],
    key_id: [u8; KEY_ID_BYTES],
    signed_at_seconds: i64,
    signed_at_nanos: u32,
}

impl Debug for IntegrityReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IntegrityReceipt")
            .field("format_version", &self.format_version)
            .field("profile", &INTEGRITY_PROFILE)
            .field("integrity_profile_sha256", &"<redacted>")
            .field("exact_wire_sha256", &"<redacted>")
            .field("content_hash", &"<redacted>")
            .field("key_id", &"<redacted>")
            .field("signed_at_seconds", &self.signed_at_seconds)
            .field("signed_at_nanos", &self.signed_at_nanos)
            .finish()
    }
}

impl IntegrityReceipt {
    /// Receipt format revision.
    #[must_use]
    pub const fn format_version(&self) -> u8 {
        self.format_version
    }

    /// Returns the Draft integrity profile identifier.
    #[must_use]
    pub const fn profile(&self) -> &'static str {
        INTEGRITY_PROFILE
    }

    /// SHA-256 of the exact integrity-profile manifest.
    #[must_use]
    pub const fn integrity_profile_sha256(&self) -> &[u8; 32] {
        &self.integrity_profile_sha256
    }

    /// SHA-256 of the exact signed outer wire associated with this receipt.
    #[must_use]
    pub const fn exact_wire_sha256(&self) -> &[u8; 32] {
        &self.exact_wire_sha256
    }

    /// Returns the verified BLAKE3 content hash.
    #[must_use]
    pub const fn content_hash(&self) -> &[u8; 32] {
        &self.content_hash
    }

    /// Returns the verified key identity.
    #[must_use]
    pub const fn key_id(&self) -> &[u8; KEY_ID_BYTES] {
        &self.key_id
    }

    /// Returns the signed-at whole seconds.
    #[must_use]
    pub const fn signed_at_seconds(&self) -> i64 {
        self.signed_at_seconds
    }

    /// Returns the signed-at nanoseconds.
    #[must_use]
    pub const fn signed_at_nanos(&self) -> u32 {
        self.signed_at_nanos
    }
}

/// A schema-validated event that also owns its successful integrity result.
pub struct IntegrityVerifiedEventEnvelope {
    event: SchemaValidatedEventEnvelope,
    receipt: IntegrityReceipt,
}

impl Debug for IntegrityVerifiedEventEnvelope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IntegrityVerifiedEventEnvelope")
            .field("wire_len", &self.event.original_wire().len())
            .field("event", &"<redacted>")
            .field("schema_receipt", &"<redacted>")
            .field("receipt", &"<redacted>")
            .finish()
    }
}

impl IntegrityVerifiedEventEnvelope {
    /// Returns the verified typed event by borrow.
    #[must_use]
    pub const fn event(&self) -> &EventEnvelope {
        self.event.event()
    }

    /// Returns exact signed bytes by borrow.
    #[must_use]
    pub fn original_wire(&self) -> &[u8] {
        self.event.original_wire()
    }

    /// Returns the prior schema-stage receipt by borrow.
    #[must_use]
    pub const fn schema_receipt(&self) -> &SchemaAdmissionReceipt {
        self.event.schema_receipt()
    }

    /// Returns the associated integrity receipt by borrow.
    #[must_use]
    pub const fn integrity_receipt(&self) -> &IntegrityReceipt {
        &self.receipt
    }
}

/// A stable integrity failure that carries no event or key material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrityError {
    NonCanonicalContent(CanonicalContentError),
    AlreadySigned,
    SignedEnvelopeTooLarge,
    ContentHashMismatch,
    MissingSignature,
    UnsupportedAlgorithm,
    KeyIdMismatch,
    WeakVerificationKey,
    SmallOrderSignatureR,
    InvalidSignatureMetadata,
    InvalidKeyValidity,
    KeyOutsideValidity,
    SignedAtMismatch,
    InvalidSignature,
}

impl Display for IntegrityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NonCanonicalContent(_) => "event content is not canonical",
            Self::AlreadySigned => "event already has integrity metadata",
            Self::SignedEnvelopeTooLarge => "signed event exceeds the envelope size limit",
            Self::ContentHashMismatch => "event content hash does not match immutable content",
            Self::MissingSignature => "event signature is missing",
            Self::UnsupportedAlgorithm => "event signature algorithm is unsupported",
            Self::KeyIdMismatch => "event signature key ID does not match the selected key",
            Self::WeakVerificationKey => "selected event verification key has low order",
            Self::SmallOrderSignatureR => "event signature R has low order",
            Self::InvalidSignatureMetadata => "event signature metadata is invalid",
            Self::InvalidKeyValidity => "key validity interval is invalid",
            Self::KeyOutsideValidity => "event signed time is outside the key validity interval",
            Self::SignedAtMismatch => "event signed time differs from recorded_at",
            Self::InvalidSignature => "event signature verification failed",
        })
    }
}

impl Error for IntegrityError {}

impl From<CanonicalContentError> for IntegrityError {
    fn from(error: CanonicalContentError) -> Self {
        Self::NonCanonicalContent(error)
    }
}

/// Signs one exact schema-validated, unsigned envelope with a bounded key.
///
/// `signed_at` is fixed to the already validated first durable `recorded_at`.
/// The returned wire is produced by the custom profile encoder and must pass
/// schema admission again before verification.
///
/// # Errors
///
/// Returns [`IntegrityError`] for pre-existing integrity metadata,
/// noncanonical input, invalid timestamps, or an out-of-window key.
pub fn sign(
    event: &SchemaValidatedEventEnvelope,
    signing_key: &SigningKeyRecord<'_>,
) -> Result<CanonicallySignedEventEnvelope, IntegrityError> {
    if !event.event().content_hash.is_empty() || event.event().signature.is_some() {
        return Err(IntegrityError::AlreadySigned);
    }
    let mut signed = event.event().clone();
    signed.content_hash = content_hash(event)?.to_vec();
    let signed_at = signed
        .recorded_at
        .ok_or(IntegrityError::InvalidSignatureMetadata)?;
    let signed_nanos =
        u32::try_from(signed_at.nanos).map_err(|_| IntegrityError::InvalidSignatureMetadata)?;
    if !signing_key
        .validity
        .contains(signed_at.seconds, signed_nanos)
    {
        return Err(IntegrityError::KeyOutsideValidity);
    }
    signed.signature = Some(EventSignature {
        algorithm: SIGNATURE_ALGORITHM.to_owned(),
        key_id: key_id(&signing_key.key.verifying_key()).to_vec(),
        value: Vec::new(),
        signed_at: Some(signed_at),
    });
    let value = signing_key.key.sign(&signature_preimage(&signed)?);
    signed
        .signature
        .as_mut()
        .ok_or(IntegrityError::InvalidSignatureMetadata)?
        .value = value.to_bytes().to_vec();
    let wire = canonical_event_wire(&signed)?;
    if wire.len() > MAX_EVENT_ENVELOPE_BYTES {
        return Err(IntegrityError::SignedEnvelopeTooLarge);
    }
    Ok(CanonicallySignedEventEnvelope {
        wire: wire.into_boxed_slice(),
    })
}

/// Consumes a schema-validated envelope and returns an owning verified wrapper.
///
/// Successful cryptographic verification does not grant source authority,
/// apply revocation policy, or acknowledge durable append; the bounded M1-002
/// source-admission continuation and later ledger tasks own those decisions.
///
/// # Errors
///
/// Returns [`IntegrityError`] when canonical content, selected key version,
/// signature metadata, content hash, or Ed25519 verification fails.
pub fn verify(
    event: SchemaValidatedEventEnvelope,
    verifying_key: &VerificationKeyRecord<'_>,
) -> Result<IntegrityVerifiedEventEnvelope, IntegrityError> {
    let signature = event
        .event()
        .signature
        .as_ref()
        .ok_or(IntegrityError::MissingSignature)?;
    if signature.algorithm != SIGNATURE_ALGORITHM {
        return Err(IntegrityError::UnsupportedAlgorithm);
    }
    if verifying_key.key.is_weak() {
        return Err(IntegrityError::WeakVerificationKey);
    }
    if !has_canonical_compressed_y(&verifying_key.key.to_bytes()) {
        return Err(IntegrityError::InvalidSignature);
    }
    let expected_key_id = key_id(verifying_key.key);
    if signature.key_id != expected_key_id {
        return Err(IntegrityError::KeyIdMismatch);
    }
    let expected_hash = content_hash(&event)?;
    if event.event().content_hash.as_slice() != expected_hash {
        return Err(IntegrityError::ContentHashMismatch);
    }
    let signed_at = signature
        .signed_at
        .as_ref()
        .ok_or(IntegrityError::InvalidSignatureMetadata)?;
    let signed_nanos =
        u32::try_from(signed_at.nanos).map_err(|_| IntegrityError::InvalidSignatureMetadata)?;
    let recorded_at = event
        .event()
        .recorded_at
        .as_ref()
        .ok_or(IntegrityError::InvalidSignatureMetadata)?;
    if signed_at != recorded_at {
        return Err(IntegrityError::SignedAtMismatch);
    }
    let parsed = Ed25519Signature::from_slice(&signature.value)
        .map_err(|_| IntegrityError::InvalidSignature)?;
    let signature_r: &[u8; 32] = signature.value[..32]
        .try_into()
        .map_err(|_| IntegrityError::InvalidSignature)?;
    if VerifyingKey::from_bytes(signature_r).is_ok_and(|point| point.is_weak()) {
        return Err(IntegrityError::SmallOrderSignatureR);
    }
    verifying_key
        .key
        .verify_strict(&signature_preimage(event.event())?, &parsed)
        .map_err(|_| IntegrityError::InvalidSignature)?;
    if !verifying_key
        .validity
        .contains(signed_at.seconds, signed_nanos)
    {
        return Err(IntegrityError::KeyOutsideValidity);
    }

    let receipt = IntegrityReceipt {
        format_version: RECEIPT_FORMAT_VERSION,
        integrity_profile_sha256: Sha256::digest(PROFILE_MANIFEST).into(),
        exact_wire_sha256: Sha256::digest(event.original_wire()).into(),
        content_hash: expected_hash,
        key_id: expected_key_id,
        signed_at_seconds: signed_at.seconds,
        signed_at_nanos: signed_nanos,
    };
    Ok(IntegrityVerifiedEventEnvelope { event, receipt })
}

pub(crate) fn has_canonical_compressed_y(encoded: &[u8; 32]) -> bool {
    const FIELD_MODULUS: [u8; 32] = [
        0xed, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0x7f,
    ];
    let mut encoded_y = *encoded;
    encoded_y[31] &= 0x7f;
    encoded_y
        .iter()
        .rev()
        .cmp(FIELD_MODULUS.iter().rev())
        .is_lt()
}

/// Derives the stable 16-byte identity of an Ed25519 public key.
///
/// # Panics
///
/// Panics only if BLAKE3-256 stops returning its specified 32-byte digest.
#[must_use]
pub fn key_id(verifying_key: &VerifyingKey) -> [u8; KEY_ID_BYTES] {
    blake3::hash(verifying_key.as_bytes()).as_bytes()[..KEY_ID_BYTES]
        .try_into()
        .expect("fixed BLAKE3 prefix length")
}

fn signature_preimage(event: &EventEnvelope) -> Result<Vec<u8>, IntegrityError> {
    let signature = event
        .signature
        .as_ref()
        .ok_or(IntegrityError::MissingSignature)?;
    let signed_at = signature
        .signed_at
        .as_ref()
        .ok_or(IntegrityError::InvalidSignatureMetadata)?;
    if event.content_hash.len() != 32 || !(0..1_000_000_000).contains(&signed_at.nanos) {
        return Err(IntegrityError::InvalidSignatureMetadata);
    }

    let hash_length = u32::try_from(event.content_hash.len())
        .map_err(|_| IntegrityError::InvalidSignatureMetadata)?;
    let algorithm = signature.algorithm.as_bytes();
    let algorithm_length =
        u32::try_from(algorithm.len()).map_err(|_| IntegrityError::InvalidSignatureMetadata)?;
    let key_id_length = u32::try_from(signature.key_id.len())
        .map_err(|_| IntegrityError::InvalidSignatureMetadata)?;
    let signed_nanos =
        u32::try_from(signed_at.nanos).map_err(|_| IntegrityError::InvalidSignatureMetadata)?;
    let mut output = Vec::new();
    output.extend_from_slice(SIGNATURE_DOMAIN);
    output.extend_from_slice(&hash_length.to_be_bytes());
    output.extend_from_slice(&event.content_hash);
    output.extend_from_slice(&algorithm_length.to_be_bytes());
    output.extend_from_slice(algorithm);
    output.extend_from_slice(&key_id_length.to_be_bytes());
    output.extend_from_slice(&signature.key_id);
    output.extend_from_slice(&signed_at.seconds.to_be_bytes());
    output.extend_from_slice(&signed_nanos.to_be_bytes());
    Ok(output)
}
