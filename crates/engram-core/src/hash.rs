//! Draft canonical content bytes and BLAKE3 hashing for `EventEnvelope` integrity.
//!
//! The encoder below is deliberately schema-specific. It does not delegate
//! canonicality to a Protobuf runtime's "deterministic" mode, which Protobuf
//! does not define as a portable canonical format.

use std::error::Error;
use std::fmt::{Display, Formatter};

use prost_types::{value::Kind, Any, ListValue, Struct, Timestamp, Value};

use crate::event::SchemaValidatedEventEnvelope;
use crate::proto::{
    EventEnvelope, EvidenceReference, HybridLogicalClock, Region2D, Region3D, Signature,
};

const HASH_DOMAIN: &[u8] = b"ENGRAM\0GOLDEN_EVENT_HASH\0V1\0";

/// A canonical-content failure that carries no event data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanonicalContentError {
    /// Exact outer wire is not the Draft profile's one permitted encoding.
    NonCanonicalWire,
    /// A `google.protobuf.Value.number_value` was NaN or infinite.
    NonFiniteMetadataNumber,
}

impl Display for CanonicalContentError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NonCanonicalWire => "event wire is not the canonical known-outer encoding",
            Self::NonFiniteMetadataNumber => "event metadata contains a non-finite number",
        })
    }
}

impl Error for CanonicalContentError {}

/// Encodes fields 1-17 and 20-21 with the Draft schema-specific canonicalizer.
///
/// `Any.value` is an opaque, byte-exact field after schema admission. All
/// other outer and nested values use ascending field order, shortest varints,
/// UTF-8-byte-sorted `Struct` keys, finite IEEE-754 values, and normalized
/// omission of ordinary scalar defaults. Exact input wire must already match
/// that encoding, including fields 18 and 19 when present.
///
/// # Errors
///
/// Returns [`CanonicalContentError`] for noncanonical outer wire or a
/// non-finite metadata number.
pub fn canonical_content_bytes(
    event: &SchemaValidatedEventEnvelope,
) -> Result<Vec<u8>, CanonicalContentError> {
    let canonical_wire = encode_event(event.event(), true)?;
    if canonical_wire != event.original_wire() {
        return Err(CanonicalContentError::NonCanonicalWire);
    }
    encode_event(event.event(), false)
}

/// Computes the domain-separated BLAKE3 hash of canonical content bytes.
///
/// # Errors
///
/// Returns [`CanonicalContentError`] when the event is outside the Draft
/// canonical profile.
pub fn content_hash(
    event: &SchemaValidatedEventEnvelope,
) -> Result<[u8; 32], CanonicalContentError> {
    let content = canonical_content_bytes(event)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(HASH_DOMAIN);
    hasher.update(&(content.len() as u64).to_be_bytes());
    hasher.update(&content);
    Ok(*hasher.finalize().as_bytes())
}

/// Encodes an `EventEnvelope` using the Draft canonical outer-wire profile.
///
/// This is crate-visible so signing can return exact bytes rather than relying
/// on a language runtime's serializer.
pub(crate) fn canonical_event_wire(
    event: &EventEnvelope,
) -> Result<Vec<u8>, CanonicalContentError> {
    encode_event(event, true)
}

fn encode_event(
    event: &EventEnvelope,
    include_integrity: bool,
) -> Result<Vec<u8>, CanonicalContentError> {
    let mut out = Vec::new();
    bytes_field(&mut out, 1, &event.event_id, false);
    bytes_field(&mut out, 2, &event.tenant_id, false);
    bytes_field(&mut out, 3, &event.site_id, false);
    bytes_field(&mut out, 4, &event.source_actor_id, false);
    bytes_field(&mut out, 5, &event.robot_id, false);
    bytes_field(&mut out, 6, &event.robot_boot_id, false);
    if let Some(value) = event.source_sequence {
        varint_field(&mut out, 7, value, true);
    }
    if let Some(value) = event.observed_at.as_ref() {
        message_field(&mut out, 8, &encode_timestamp(value));
    }
    if let Some(value) = event.recorded_at.as_ref() {
        message_field(&mut out, 9, &encode_timestamp(value));
    }
    varint_field(&mut out, 10, u64::from(event.clock_uncertainty_ms), false);
    if let Some(value) = event.hlc.as_ref() {
        message_field(&mut out, 11, &encode_hlc(value));
    }
    bytes_field(&mut out, 12, event.event_type.as_bytes(), false);
    bytes_field(&mut out, 13, event.schema_version.as_bytes(), false);
    if let Some(value) = event.payload.as_ref() {
        message_field(&mut out, 14, &encode_any(value));
    }
    for value in &event.causal_parent_ids {
        bytes_field(&mut out, 15, value, true);
    }
    for value in &event.evidence_refs {
        message_field(&mut out, 16, &encode_evidence_reference(value)?);
    }
    bytes_field(&mut out, 17, &event.trace_id, false);
    if include_integrity {
        bytes_field(&mut out, 18, &event.content_hash, false);
        if let Some(value) = event.signature.as_ref() {
            message_field(&mut out, 19, &encode_signature(value));
        }
    }
    enum_field(&mut out, 20, event.privacy_class);
    enum_field(&mut out, 21, event.retention_class);
    Ok(out)
}

fn encode_timestamp(value: &Timestamp) -> Vec<u8> {
    let mut out = Vec::new();
    signed_varint_field(&mut out, 1, value.seconds, false);
    signed_varint_field(&mut out, 2, i64::from(value.nanos), false);
    out
}

fn encode_hlc(value: &HybridLogicalClock) -> Vec<u8> {
    let mut out = Vec::new();
    signed_varint_field(&mut out, 1, value.physical_time_ms, false);
    varint_field(&mut out, 2, u64::from(value.logical_counter), false);
    bytes_field(&mut out, 3, &value.node_id, false);
    varint_field(
        &mut out,
        4,
        u64::from(value.source_clock_uncertainty_ms),
        false,
    );
    out
}

fn encode_any(value: &Any) -> Vec<u8> {
    let mut out = Vec::new();
    bytes_field(&mut out, 1, value.type_url.as_bytes(), false);
    // Payload bytes remain exact and opaque after the schema-stage validator.
    bytes_field(&mut out, 2, &value.value, false);
    out
}

fn encode_evidence_reference(value: &EvidenceReference) -> Result<Vec<u8>, CanonicalContentError> {
    let mut out = Vec::new();
    bytes_field(&mut out, 1, &value.evidence_id, false);
    if let Some(timestamp) = value.start_time.as_ref() {
        message_field(&mut out, 2, &encode_timestamp(timestamp));
    }
    if let Some(timestamp) = value.end_time.as_ref() {
        message_field(&mut out, 3, &encode_timestamp(timestamp));
    }
    if let Some(frame) = value.frame_start {
        varint_field(&mut out, 4, frame, true);
    }
    if let Some(frame) = value.frame_end {
        varint_field(&mut out, 5, frame, true);
    }
    if let Some(region) = value.region_2d.as_ref() {
        message_field(&mut out, 6, &encode_region_2d(region));
    }
    if let Some(region) = value.region_3d.as_ref() {
        message_field(&mut out, 7, &encode_region_3d(region));
    }
    bytes_field(&mut out, 8, value.coordinate_frame.as_bytes(), false);
    bytes_field(&mut out, 9, value.channel_or_topic.as_bytes(), false);
    bytes_field(&mut out, 10, value.transcript_span.as_bytes(), false);
    if let Some(metadata) = value.metadata.as_ref() {
        message_field(&mut out, 11, &encode_struct(metadata)?);
    }
    Ok(out)
}

fn encode_region_2d(value: &Region2D) -> Vec<u8> {
    let mut out = Vec::new();
    double_field(&mut out, 1, value.x, false);
    double_field(&mut out, 2, value.y, false);
    double_field(&mut out, 3, value.width, false);
    double_field(&mut out, 4, value.height, false);
    out
}

fn encode_region_3d(value: &Region3D) -> Vec<u8> {
    let mut out = Vec::new();
    bytes_field(&mut out, 1, value.coordinate_frame.as_bytes(), false);
    double_field(&mut out, 2, value.min_x_m, false);
    double_field(&mut out, 3, value.min_y_m, false);
    double_field(&mut out, 4, value.min_z_m, false);
    double_field(&mut out, 5, value.max_x_m, false);
    double_field(&mut out, 6, value.max_y_m, false);
    double_field(&mut out, 7, value.max_z_m, false);
    out
}

fn encode_struct(value: &Struct) -> Result<Vec<u8>, CanonicalContentError> {
    let mut entries: Vec<_> = value.fields.iter().collect();
    entries.sort_unstable_by(|(left, _), (right, _)| left.as_bytes().cmp(right.as_bytes()));
    let mut out = Vec::new();
    for (key, child) in entries {
        let mut entry = Vec::new();
        bytes_field(&mut entry, 1, key.as_bytes(), false);
        message_field(&mut entry, 2, &encode_value(child)?);
        message_field(&mut out, 1, &entry);
    }
    Ok(out)
}

fn encode_value(value: &Value) -> Result<Vec<u8>, CanonicalContentError> {
    let mut out = Vec::new();
    match value.kind.as_ref() {
        None => {}
        Some(Kind::NullValue(value)) => signed_varint_field(&mut out, 1, i64::from(*value), true),
        Some(Kind::NumberValue(value)) => {
            if !value.is_finite() {
                return Err(CanonicalContentError::NonFiniteMetadataNumber);
            }
            double_field(&mut out, 2, *value, true);
        }
        Some(Kind::StringValue(value)) => bytes_field(&mut out, 3, value.as_bytes(), true),
        Some(Kind::BoolValue(value)) => varint_field(&mut out, 4, u64::from(*value), true),
        Some(Kind::StructValue(value)) => message_field(&mut out, 5, &encode_struct(value)?),
        Some(Kind::ListValue(value)) => message_field(&mut out, 6, &encode_list(value)?),
    }
    Ok(out)
}

fn encode_list(value: &ListValue) -> Result<Vec<u8>, CanonicalContentError> {
    let mut out = Vec::new();
    for child in &value.values {
        message_field(&mut out, 1, &encode_value(child)?);
    }
    Ok(out)
}

fn encode_signature(value: &Signature) -> Vec<u8> {
    let mut out = Vec::new();
    bytes_field(&mut out, 1, value.algorithm.as_bytes(), false);
    bytes_field(&mut out, 2, &value.key_id, false);
    bytes_field(&mut out, 3, &value.value, false);
    if let Some(timestamp) = value.signed_at.as_ref() {
        message_field(&mut out, 4, &encode_timestamp(timestamp));
    }
    out
}

fn enum_field(out: &mut Vec<u8>, field: u32, value: i32) {
    signed_varint_field(out, field, i64::from(value), false);
}

fn signed_varint_field(out: &mut Vec<u8>, field: u32, value: i64, force: bool) {
    if force || value != 0 {
        key(out, field, 0);
        varint(out, value.cast_unsigned());
    }
}

fn varint_field(out: &mut Vec<u8>, field: u32, value: u64, force: bool) {
    if force || value != 0 {
        key(out, field, 0);
        varint(out, value);
    }
}

fn double_field(out: &mut Vec<u8>, field: u32, value: f64, force: bool) {
    // Ordinary proto3 -0.0 compares equal to the default and is normalized to
    // omission. Oneof numbers retain their exact finite IEEE-754 bits.
    if force || value != 0.0 {
        key(out, field, 1);
        out.extend_from_slice(&value.to_bits().to_le_bytes());
    }
}

fn bytes_field(out: &mut Vec<u8>, field: u32, value: &[u8], force: bool) {
    if force || !value.is_empty() {
        key(out, field, 2);
        varint(out, value.len() as u64);
        out.extend_from_slice(value);
    }
}

fn message_field(out: &mut Vec<u8>, field: u32, value: &[u8]) {
    bytes_field(out, field, value, true);
}

fn key(out: &mut Vec<u8>, field: u32, wire_type: u8) {
    varint(out, (u64::from(field) << 3) | u64::from(wire_type));
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        let low = u8::try_from(value & 0x7f).expect("masked varint octet fits u8");
        out.push(low | 0x80);
        value >>= 7;
    }
    out.push(u8::try_from(value).expect("terminal varint octet fits u8"));
}
