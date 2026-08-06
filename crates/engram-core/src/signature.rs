//! Ed25519 signing and verification for schema-validated event envelopes.
//!
//! The preimage reproduces the frozen `engram-golden-event-v1` prototype; key
//! policy and the production integrity profile remain intentionally unresolved.

use std::error::Error;
use std::fmt::{Display, Formatter};

use ed25519_dalek::{Signature as Ed25519Signature, Signer, SigningKey, Verifier, VerifyingKey};

use crate::event::SchemaValidatedEventEnvelope;
use crate::hash::content_hash;
use crate::proto::{EventEnvelope, Signature as EventSignature};

const SIGNATURE_ALGORITHM: &str = "Ed25519";
const SIGNATURE_DOMAIN: &[u8] = b"ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0";

/// A prototype integrity failure that carries no event or key material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrityError {
    ContentHashMismatch,
    MissingSignature,
    UnsupportedAlgorithm,
    KeyIdMismatch,
    InvalidSignatureMetadata,
    InvalidSignature,
}

impl Display for IntegrityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::ContentHashMismatch => "event content hash does not match immutable content",
            Self::MissingSignature => "event signature is missing",
            Self::UnsupportedAlgorithm => "event signature algorithm is unsupported",
            Self::KeyIdMismatch => "event signature key ID does not match the selected key",
            Self::InvalidSignatureMetadata => "event signature metadata is invalid",
            Self::InvalidSignature => "event signature verification failed",
        })
    }
}

impl Error for IntegrityError {}

/// Signs a schema-validated envelope using the caller-selected key identity.
///
/// The prototype binds `signed_at` to the already validated first durable
/// `recorded_at` timestamp so it reproduces the frozen interoperability vector.
/// Key lookup, authorization, rotation, revocation, and storage remain caller
/// responsibilities.
///
/// # Errors
///
/// Returns [`IntegrityError::InvalidSignatureMetadata`] when the selected key
/// ID is empty or required signature metadata cannot be represented.
pub fn sign(
    event: &SchemaValidatedEventEnvelope,
    key_id: &[u8],
    signing_key: &SigningKey,
) -> Result<EventEnvelope, IntegrityError> {
    if key_id.is_empty() {
        return Err(IntegrityError::InvalidSignatureMetadata);
    }

    let mut signed = event.event().clone();
    signed.content_hash = content_hash(event).to_vec();
    let signed_at = signed.recorded_at;
    signed.signature = Some(EventSignature {
        algorithm: SIGNATURE_ALGORITHM.to_owned(),
        key_id: key_id.to_vec(),
        value: Vec::new(),
        signed_at,
    });
    let value = signing_key.sign(&signature_preimage(&signed)?);
    let signature = signed
        .signature
        .as_mut()
        .ok_or(IntegrityError::InvalidSignatureMetadata)?;
    signature.value = value.to_bytes().to_vec();
    Ok(signed)
}

/// Verifies content integrity and an Ed25519 signature using a selected key.
///
/// `expected_key_id` is supplied by the caller's key registry; successful
/// verification does not itself grant source authority or durable admission.
///
/// # Errors
///
/// Returns [`IntegrityError`] when content, algorithm, selected key identity,
/// signature metadata, or the Ed25519 signature does not verify.
pub fn verify(
    event: &SchemaValidatedEventEnvelope,
    expected_key_id: &[u8],
    verifying_key: &VerifyingKey,
) -> Result<(), IntegrityError> {
    let signature = event
        .event()
        .signature
        .as_ref()
        .ok_or(IntegrityError::MissingSignature)?;
    if signature.algorithm != SIGNATURE_ALGORITHM {
        return Err(IntegrityError::UnsupportedAlgorithm);
    }
    if signature.key_id != expected_key_id {
        return Err(IntegrityError::KeyIdMismatch);
    }
    if event.event().content_hash.as_slice() != content_hash(event) {
        return Err(IntegrityError::ContentHashMismatch);
    }

    let signature = Ed25519Signature::from_slice(&signature.value)
        .map_err(|_| IntegrityError::InvalidSignature)?;
    verifying_key
        .verify(&signature_preimage(event.event())?, &signature)
        .map_err(|_| IntegrityError::InvalidSignature)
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
