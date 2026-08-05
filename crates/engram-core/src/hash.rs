//! Canonical content bytes and BLAKE3 hashing for the integrity prototype.
//!
//! This deliberately reuses the frozen `engram-golden-event-v1` profile. It
//! proves the M1-001 candidate can preserve the existing vector; it is not the
//! still-unresolved production canonicalization contract for arbitrary maps,
//! unknown fields, duplicate fields, or floating-point encodings.

use prost::Message;

use crate::event::{immutable_content_projection, SchemaValidatedEventEnvelope};

const HASH_DOMAIN: &[u8] = b"ENGRAM\0GOLDEN_EVENT_HASH\0V1\0";

/// Encodes the immutable-content projection using the frozen prototype profile.
#[must_use]
pub fn canonical_content_bytes(event: &SchemaValidatedEventEnvelope) -> Vec<u8> {
    immutable_content_projection(event.event()).encode_to_vec()
}

/// Computes the domain-separated BLAKE3 hash of the canonical content bytes.
///
/// # Panics
///
/// Panics only on a platform where a validated, at-most-1-MiB envelope length
/// cannot be represented by `u64`.
#[must_use]
pub fn content_hash(event: &SchemaValidatedEventEnvelope) -> [u8; 32] {
    let content = canonical_content_bytes(event);
    let length = u64::try_from(content.len()).expect("validated envelope length fits u64");
    let mut hasher = blake3::Hasher::new();
    hasher.update(HASH_DOMAIN);
    hasher.update(&length.to_be_bytes());
    hasher.update(&content);
    *hasher.finalize().as_bytes()
}
