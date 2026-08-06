use ed25519_dalek::{SigningKey, VerifyingKey};
use engram_core::event::{
    decode_and_validate, EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError,
    SchemaValidatedEventEnvelope,
};
use engram_core::hash::{canonical_content_bytes, content_hash};
use engram_core::proto::{EventEnvelope, EvidenceObject};
use engram_core::signature::{sign, verify, IntegrityError};
use prost::Message;

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const GOLDEN_CONTENT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.content.pb"
));
const EXPECTED_HASH: [u8; 32] = [
    0x7c, 0x06, 0x02, 0x39, 0x74, 0xbb, 0xe1, 0xe6, 0x08, 0xcc, 0xb4, 0x16, 0xfd, 0x73, 0x74, 0x54,
    0x7f, 0x11, 0x84, 0x3a, 0xd2, 0xe0, 0x87, 0x26, 0xf7, 0x7c, 0x84, 0xa6, 0xee, 0x5c, 0xc2, 0x7a,
];
const KEY_ID: [u8; 16] = [
    0x6c, 0x31, 0x04, 0x12, 0x68, 0xf4, 0x71, 0x60, 0x9c, 0x79, 0xf5, 0xf2, 0xdb, 0xcc, 0x38, 0xe4,
];
const TEST_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];
const TEST_PUBLIC_KEY: [u8; 32] = [
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
];

fn validate_payload(
    wire: &[u8],
    _limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    EvidenceObject::decode(wire)
        .map(|_| ())
        .map_err(|_| PayloadValidationError::Malformed)
}

fn registry() -> [EventSchemaRegistration<'static>; 1] {
    [EventSchemaRegistration {
        event_type: "engram.evidence.image.observed",
        payload_type_url: "type.googleapis.com/engram.v1.EvidenceObject",
        schema_version: "draft-0001",
        validator: validate_payload,
    }]
}

fn validated(wire: &[u8]) -> SchemaValidatedEventEnvelope {
    decode_and_validate(wire, registry().as_slice()).expect("fixture must pass schema validation")
}

#[test]
fn golden_event_canonicalizes_hashes_signs_and_verifies() {
    let signed = validated(GOLDEN_WIRE);
    assert_eq!(canonical_content_bytes(&signed), GOLDEN_CONTENT);
    assert_eq!(content_hash(&signed), EXPECTED_HASH);

    let mut unsigned_event = signed.event().clone();
    unsigned_event.content_hash.clear();
    unsigned_event.signature = None;
    let unsigned = validated(&unsigned_event.encode_to_vec());
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let generated = sign(&unsigned, &KEY_ID, &signing_key).unwrap();

    assert_eq!(generated.encode_to_vec(), GOLDEN_WIRE);
    let generated = validated(&generated.encode_to_vec());
    let verifying_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY).unwrap();
    assert_eq!(verify(&generated, &KEY_ID, &verifying_key), Ok(()));
}

#[test]
fn tampered_event_is_rejected() {
    let mut tampered = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    tampered.observed_at.as_mut().unwrap().nanos += 1;
    let tampered = validated(&tampered.encode_to_vec());
    let verifying_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY).unwrap();

    assert_eq!(
        verify(&tampered, &KEY_ID, &verifying_key),
        Err(IntegrityError::ContentHashMismatch)
    );
}
