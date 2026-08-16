//! Shared exact-wire hashing for the unreleased Draft sync protocol.

use sha2::{Digest as _, Sha256};

const OPERATION_DIGEST_DOMAIN: &[u8] = b"ENGRAM\0SYNC_OPERATION\0DRAFT1\0";
const EVENT_BATCH_HASH_DOMAIN: &[u8] = b"engram.append-events.batch-hash/draft-v1\0";

/// Maximum UTF-8 byte length for canonical runtime observation text.
pub const MAX_RUNTIME_TEXT_BYTES: usize = 1_024;

/// Returns whether text is nonempty, byte-bounded, and printable US-ASCII.
#[must_use]
pub fn is_canonical_runtime_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_RUNTIME_TEXT_BYTES
        && value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

/// Maximum exact Event-envelope wires in one Draft sync batch.
pub const MAX_EVENT_BATCH_COUNT: usize = 64;
/// Maximum bytes in one exact Event-envelope wire.
pub const MAX_EVENT_WIRE_BYTES: usize = crate::event::MAX_EVENT_ENVELOPE_BYTES;
/// Maximum aggregate exact Event-envelope bytes in one Draft sync batch.
pub const MAX_EVENT_BATCH_BYTES: usize = 4 * 1024 * 1024;

/// Computes the Draft operation digest over one exact nested sync body.
///
/// `body_field_number` is the allocated `SyncMessage.body` oneof field number;
/// this function derives its length-delimited Protobuf tag.
#[must_use]
pub fn operation_digest(body_field_number: u32, exact_body_wire: &[u8]) -> [u8; 32] {
    Sha256::new()
        .chain_update(OPERATION_DIGEST_DOMAIN)
        .chain_update(((body_field_number << 3) | 2).to_be_bytes())
        .chain_update(
            u64::try_from(exact_body_wire.len())
                .unwrap_or(u64::MAX)
                .to_be_bytes(),
        )
        .chain_update(exact_body_wire)
        .finalize()
        .into()
}

/// Computes the Draft batch hash over ordered exact Event-envelope wires.
///
/// This pure hash accepts any slice; protocol callers enforce non-empty input
/// and the exported count and byte limits before applying an operation.
#[must_use]
pub fn ordered_event_batch_hash<T: AsRef<[u8]>>(wires: &[T]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(EVENT_BATCH_HASH_DOMAIN);
    hash.update(u64::try_from(wires.len()).unwrap_or(u64::MAX).to_be_bytes());
    for wire in wires {
        let wire = wire.as_ref();
        hash.update(u64::try_from(wire.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(wire);
    }
    hash.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::{
        is_canonical_runtime_text, operation_digest, ordered_event_batch_hash,
        MAX_EVENT_BATCH_BYTES, MAX_EVENT_BATCH_COUNT, MAX_EVENT_WIRE_BYTES, MAX_RUNTIME_TEXT_BYTES,
    };

    const GOLDEN_EVENT_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");

    #[test]
    fn operation_digest_matches_the_known_draft_vector() {
        let body_wire = [0x0a, 0x02, b'o', b'k', 0x10, 0x01];
        let expected = [
            0xc9, 0xd7, 0xd0, 0xff, 0xc3, 0x40, 0x34, 0x76, 0x8f, 0xe9, 0xa9, 0xa0, 0x84, 0x29,
            0x5a, 0xfc, 0xc1, 0xc8, 0xe0, 0xea, 0x1c, 0xd0, 0xc6, 0x4b, 0x1c, 0x41, 0x11, 0xd8,
            0xaa, 0xec, 0xfe, 0x07,
        ];

        assert_eq!(operation_digest(19, &body_wire), expected);
    }

    #[test]
    fn ordered_event_batch_hash_matches_the_golden_event_vector() {
        let expected = [
            0xa5, 0x95, 0x77, 0xe4, 0x17, 0x5c, 0xa4, 0x11, 0x9b, 0xf4, 0xbe, 0x59, 0x79, 0xbd,
            0xdf, 0x5e, 0x8b, 0x55, 0x47, 0x46, 0xf4, 0x4c, 0xd1, 0x96, 0xd2, 0x93, 0xda, 0x2d,
            0xb6, 0x92, 0x0f, 0xfa,
        ];

        assert_eq!(ordered_event_batch_hash(&[GOLDEN_EVENT_WIRE]), expected);
    }

    #[test]
    fn ordered_event_batch_hash_frames_empty_split_and_reordered_inputs() {
        let empty: [&[u8]; 0] = [];
        let empty_expected = [
            0xd5, 0xe0, 0x9f, 0xa8, 0x56, 0xb7, 0x0c, 0x1f, 0xc7, 0xf1, 0x57, 0xe5, 0x75, 0x23,
            0x17, 0xf2, 0x9f, 0x46, 0x68, 0x1d, 0x62, 0x92, 0xf1, 0x11, 0x84, 0x33, 0x3c, 0xd0,
            0xb0, 0x2a, 0xfc, 0x2f,
        ];
        assert_eq!(ordered_event_batch_hash(&empty), empty_expected);

        let first = ordered_event_batch_hash(&[&b"a"[..], &b"bc"[..]]);
        assert_ne!(first, ordered_event_batch_hash(&[&b"ab"[..], &b"c"[..]]));
        assert_ne!(first, ordered_event_batch_hash(&[&b"bc"[..], &b"a"[..]]));
    }

    #[test]
    fn event_batch_limits_match_the_draft_profile() {
        assert_eq!(MAX_EVENT_BATCH_COUNT, 64);
        assert_eq!(MAX_EVENT_WIRE_BYTES, 1_048_576);
        assert_eq!(MAX_EVENT_BATCH_BYTES, 4_194_304);
    }

    #[test]
    fn runtime_observation_text_uses_the_printable_ascii_byte_boundary() {
        assert!(is_canonical_runtime_text(
            &"x".repeat(MAX_RUNTIME_TEXT_BYTES)
        ));
        assert!(is_canonical_runtime_text(" ~"));
        assert!(!is_canonical_runtime_text(
            &"x".repeat(MAX_RUNTIME_TEXT_BYTES + 1)
        ));
        assert!(!is_canonical_runtime_text(""));
        assert!(!is_canonical_runtime_text("line\nbreak"));
        assert!(!is_canonical_runtime_text("tab\tvalue"));
        assert!(!is_canonical_runtime_text("unit\x1fseparator"));
        assert!(!is_canonical_runtime_text("delete\x7f"));
        assert!(!is_canonical_runtime_text("café"));
    }
}
