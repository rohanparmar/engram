use std::collections::BTreeMap;

use blake3::Hasher;
use ed25519_dalek::{SigningKey, VerifyingKey};
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration, EventSchemaRegistration,
    SchemaValidatedEventEnvelope,
};
use engram_core::hash::{canonical_content_bytes, content_hash, CanonicalContentError};
use engram_core::proto::{EventEnvelope, EvidenceObject};
use engram_core::signature::{
    sign, verify, IntegrityError, KeyValidity, SigningKeyRecord, VerificationKeyRecord,
    INTEGRITY_PROFILE,
};
use prost::Message;
use prost_types::{value::Kind, ListValue, Struct, Value};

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
const LOW_ORDER_ED25519_ENCODINGS: [&str; 14] = [
    "0000000000000000000000000000000000000000000000000000000000000000",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "0000000000000000000000000000000000000000000000000000000000000080",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "0100000000000000000000000000000000000000000000000000000000000000",
    "0100000000000000000000000000000000000000000000000000000000000080",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
    "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85",
    "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
    "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
];

fn registry() -> [EventSchemaRegistration<'static>; 1] {
    [evidence_object_schema_registration()]
}

fn validated(wire: &[u8]) -> SchemaValidatedEventEnvelope {
    decode_and_validate(wire, &registry()).unwrap()
}

fn broad_validity() -> KeyValidity {
    KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap()
}

fn unsigned_golden() -> EventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event.content_hash.clear();
    event.signature = None;
    event
}

#[test]
fn independent_golden_vector_canonicalizes_hashes_signs_and_verifies() {
    let signed = validated(GOLDEN_WIRE);
    assert_eq!(canonical_content_bytes(&signed).unwrap(), GOLDEN_CONTENT);
    assert_eq!(content_hash(&signed).unwrap(), EXPECTED_HASH);

    let unsigned = validated(&unsigned_golden().encode_to_vec());
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let signing_record = SigningKeyRecord::new(&signing_key, broad_validity());
    let generated = sign(&unsigned, &signing_record).unwrap();
    assert_eq!(generated.wire(), GOLDEN_WIRE);

    let verifying_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY).unwrap();
    let verification_record = VerificationKeyRecord::new(&verifying_key, broad_validity());
    let verified = verify(validated(generated.wire()), &verification_record).unwrap();
    let receipt = verified.integrity_receipt();
    assert_eq!(receipt.format_version(), 1);
    assert_eq!(receipt.profile(), INTEGRITY_PROFILE);
    assert_eq!(
        receipt.integrity_profile_sha256(),
        &hex_32("b69f10334dea3e9535108e45cce48ba57d35a1e9a0588039f05eb6ec374e066d")
    );
    assert_eq!(
        receipt.exact_wire_sha256(),
        &hex_32("3f4f2c822f2602d5a623538dc5d51ec9cf04f903f0c2933e307d66c77c90c3c7")
    );
    assert_eq!(receipt.content_hash(), &EXPECTED_HASH);
    assert_eq!(receipt.key_id(), &KEY_ID);
    assert_eq!(receipt.signed_at_seconds(), 1_785_853_802);
    assert_eq!(receipt.signed_at_nanos(), 223_456_789);
    assert_eq!(verified.original_wire(), GOLDEN_WIRE);
    assert_eq!(verified.event().event_id, signed.event().event_id);
}

#[test]
fn canonical_profile_rejects_unknown_outer_wire_and_non_finite_metadata() {
    let mut unknown_wire = GOLDEN_WIRE.to_vec();
    unknown_wire.extend_from_slice(&[0xa0, 0x06, 0x01]);
    let unknown = validated(&unknown_wire);
    assert_eq!(
        canonical_content_bytes(&unknown),
        Err(CanonicalContentError::NonCanonicalWire)
    );

    let event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut duplicate_wire = GOLDEN_WIRE.to_vec();
    duplicate_wire.extend_from_slice(&[0x0a, 0x10]);
    duplicate_wire.extend_from_slice(&event.event_id);
    let duplicate = validated(&duplicate_wire);
    assert_eq!(
        canonical_content_bytes(&duplicate),
        Err(CanonicalContentError::NonCanonicalWire)
    );

    let mut event = unsigned_golden();
    event.evidence_refs[0]
        .metadata
        .get_or_insert_default()
        .fields
        .insert(
            "nonfinite".to_owned(),
            prost_types::Value {
                kind: Some(prost_types::value::Kind::NumberValue(f64::NAN)),
            },
        );
    let admitted = validated(&event.encode_to_vec());
    assert_eq!(
        canonical_content_bytes(&admitted),
        Err(CanonicalContentError::NonFiniteMetadataNumber)
    );
}

#[test]
fn admitted_opaque_payload_wire_variants_remain_distinct_content() {
    let base_event = unsigned_golden();
    let base = validated(&base_event.encode_to_vec());
    let base_hash = content_hash(&base).unwrap();

    let mut variant_event = base_event;
    // Duplicate payload field 6 with a non-minimal zero varint. The registered
    // Draft validator accepts it; the integrity profile preserves every byte.
    variant_event
        .payload
        .as_mut()
        .unwrap()
        .value
        .extend_from_slice(&[0x30, 0x80, 0x00]);
    let variant = validated(&variant_event.encode_to_vec());
    assert_ne!(content_hash(&variant).unwrap(), base_hash);

    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let signed = sign(
        &variant,
        &SigningKeyRecord::new(&signing_key, broad_validity()),
    )
    .unwrap();
    assert!(verify(
        validated(signed.wire()),
        &VerificationKeyRecord::new(&signing_key.verifying_key(), broad_validity())
    )
    .is_ok());
}

#[test]
fn payload_time_actor_and_evidence_tampering_are_detected() {
    let verifying_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY).unwrap();
    let verification_record = VerificationKeyRecord::new(&verifying_key, broad_validity());

    for mutation in 0..4 {
        let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
        match mutation {
            0 => {
                let payload = event.payload.as_mut().unwrap();
                let mut evidence = EvidenceObject::decode(payload.value.as_slice()).unwrap();
                evidence.byte_size += 1;
                payload.value = evidence.encode_to_vec();
            }
            1 => event.recorded_at.as_mut().unwrap().nanos += 1,
            2 => event.source_actor_id[15] ^= 1,
            3 => event.evidence_refs[0].evidence_id[15] ^= 1,
            _ => unreachable!(),
        }
        let tampered = validated(&event.encode_to_vec());
        assert_eq!(
            verify(tampered, &verification_record).unwrap_err(),
            IntegrityError::ContentHashMismatch,
            "mutation {mutation}"
        );
    }
}

#[test]
fn adjacent_key_windows_support_rotation_without_cross_key_acceptance() {
    let old_key = SigningKey::from_bytes(&TEST_SEED);
    let new_key = SigningKey::from_bytes(&[0x42; 32]);
    let boundary = 1_785_853_803;
    let old_validity = KeyValidity::new(1_785_853_000, 0, boundary, 0).unwrap();
    let new_validity = KeyValidity::new(boundary, 0, 1_785_854_000, 0).unwrap();

    let old_unsigned = validated(&unsigned_golden().encode_to_vec());
    let old_wire = sign(
        &old_unsigned,
        &SigningKeyRecord::new(&old_key, old_validity),
    )
    .unwrap();
    assert!(verify(
        validated(old_wire.wire()),
        &VerificationKeyRecord::new(&old_key.verifying_key(), old_validity)
    )
    .is_ok());
    assert_eq!(
        verify(
            validated(old_wire.wire()),
            &VerificationKeyRecord::new(&new_key.verifying_key(), new_validity)
        )
        .unwrap_err(),
        IntegrityError::KeyIdMismatch
    );

    let mut new_event = unsigned_golden();
    new_event.recorded_at.as_mut().unwrap().seconds = boundary;
    let new_unsigned = validated(&new_event.encode_to_vec());
    assert_eq!(
        sign(
            &new_unsigned,
            &SigningKeyRecord::new(&old_key, old_validity)
        )
        .unwrap_err(),
        IntegrityError::KeyOutsideValidity
    );
    let new_wire = sign(
        &new_unsigned,
        &SigningKeyRecord::new(&new_key, new_validity),
    )
    .unwrap();
    assert!(verify(
        validated(new_wire.wire()),
        &VerificationKeyRecord::new(&new_key.verifying_key(), new_validity)
    )
    .is_ok());
}

#[test]
fn strict_verification_rejects_low_order_public_key_and_signature_r() {
    let fixture_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY).unwrap();
    for encoded in LOW_ORDER_ED25519_ENCODINGS {
        let low_order = hex_32(encoded);
        if let Ok(weak_key) = VerifyingKey::from_bytes(&low_order) {
            let weak_result = verify(
                validated(GOLDEN_WIRE),
                &VerificationKeyRecord::new(&weak_key, broad_validity()),
            );
            assert_eq!(
                weak_result.unwrap_err(),
                IntegrityError::WeakVerificationKey,
                "low-order A encoding {encoded}"
            );
        }

        let mut small_order_r_event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
        small_order_r_event.signature.as_mut().unwrap().value[..32].copy_from_slice(&low_order);
        let small_order_r_result = verify(
            validated(&small_order_r_event.encode_to_vec()),
            &VerificationKeyRecord::new(&fixture_key, broad_validity()),
        );
        assert_eq!(
            small_order_r_result.unwrap_err(),
            IntegrityError::SmallOrderSignatureR,
            "low-order R encoding {encoded}"
        );
    }
}

#[test]
fn strict_verification_rejects_noncanonical_public_key_signature_r_and_scalar() {
    let noncanonical_point =
        hex_32("f0ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f");
    let noncanonical_key = VerifyingKey::from_bytes(&noncanonical_point).unwrap();
    assert_eq!(
        verify(
            validated(GOLDEN_WIRE),
            &VerificationKeyRecord::new(&noncanonical_key, broad_validity()),
        )
        .unwrap_err(),
        IntegrityError::InvalidSignature
    );

    let fixture_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY).unwrap();
    let mut signature_point_event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    signature_point_event.signature.as_mut().unwrap().value[..32]
        .copy_from_slice(&noncanonical_point);
    assert_eq!(
        verify(
            validated(&signature_point_event.encode_to_vec()),
            &VerificationKeyRecord::new(&fixture_key, broad_validity()),
        )
        .unwrap_err(),
        IntegrityError::InvalidSignature
    );

    let mut scalar_overflow_event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    scalar_overflow_event.signature.as_mut().unwrap().value[32..].copy_from_slice(&hex_32(
        "edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010",
    ));
    assert_eq!(
        verify(
            validated(&scalar_overflow_event.encode_to_vec()),
            &VerificationKeyRecord::new(&fixture_key, broad_validity()),
        )
        .unwrap_err(),
        IntegrityError::InvalidSignature
    );
}

#[test]
fn empty_struct_map_key_uses_ordinary_default_omission() {
    let mut event = unsigned_golden();
    event.evidence_refs[0].metadata = Some(Struct {
        fields: BTreeMap::from([(
            String::new(),
            Value {
                kind: Some(Kind::StringValue("empty-key".to_owned())),
            },
        )]),
    });
    let admitted = validated(&event.encode_to_vec());
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let signed = sign(
        &admitted,
        &SigningKeyRecord::new(&signing_key, broad_validity()),
    )
    .unwrap();
    verify(
        validated(signed.wire()),
        &VerificationKeyRecord::new(&signing_key.verifying_key(), broad_validity()),
    )
    .unwrap();
    let mut aggregate = Hasher::new();
    aggregate.update(b"ENGRAM\0M1-002_EMPTY_STRUCT_KEY\0V1\0");
    aggregate.update(&u32::try_from(signed.wire().len()).unwrap().to_be_bytes());
    aggregate.update(signed.wire());
    assert_eq!(
        aggregate.finalize().to_hex().as_str(),
        "7e960f70fffc4eac4d067b599cb7d40a93301c736efd26a7e3378298b865e714"
    );
}

#[test]
fn seeded_property_cases_have_a_frozen_cross_language_aggregate() {
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let signing_record = SigningKeyRecord::new(&signing_key, broad_validity());
    let mut state = 0x8f3c_a5d7_91e2_b406_u64;
    let mut aggregate = Hasher::new();
    aggregate.update(b"ENGRAM\0M1-002_RANDOM_CASES\0V1\0");

    for _ in 0..64 {
        let actor_byte = u8::try_from(next_random(&mut state) & 0xff).unwrap();
        let evidence_byte = u8::try_from(next_random(&mut state) & 0xff).unwrap();
        let nanos = (next_random(&mut state) % 1_000_000_000) as i32;
        let byte_size = next_random(&mut state);
        let mut event = unsigned_golden();
        event.source_actor_id[15] = actor_byte;
        event.evidence_refs[0].evidence_id[15] = evidence_byte;
        event.evidence_refs[0].metadata = Some(randomized_metadata(byte_size));
        event.recorded_at.as_mut().unwrap().nanos = nanos;
        let payload = event.payload.as_mut().unwrap();
        let mut evidence = EvidenceObject::decode(payload.value.as_slice()).unwrap();
        evidence.byte_size = byte_size;
        payload.value = evidence.encode_to_vec();

        let admitted = validated(&event.encode_to_vec());
        let wire = sign(&admitted, &signing_record).unwrap();
        aggregate.update(&u32::try_from(wire.wire().len()).unwrap().to_be_bytes());
        aggregate.update(wire.wire());
    }

    assert_eq!(
        aggregate.finalize().to_hex().as_str(),
        "04dc503b80d572adfc3c1f7556e2d60b808d0b8334688ee90c587d97bf9f0bbc"
    );
}

fn next_random(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn randomized_metadata(random: u64) -> Struct {
    Struct {
        fields: BTreeMap::from([
            (
                "alpha".to_owned(),
                Value {
                    kind: Some(Kind::BoolValue(random & 1 == 1)),
                },
            ),
            (
                "list".to_owned(),
                Value {
                    kind: Some(Kind::ListValue(ListValue {
                        values: vec![
                            Value {
                                kind: Some(Kind::NullValue(0)),
                            },
                            Value {
                                kind: Some(Kind::StringValue("fixed".to_owned())),
                            },
                        ],
                    })),
                },
            ),
            (
                "negative-zero".to_owned(),
                Value {
                    kind: Some(Kind::NumberValue(-0.0)),
                },
            ),
            (
                "zeta".to_owned(),
                Value {
                    kind: Some(Kind::NumberValue(
                        f64::from(u16::try_from(random & 0xffff).unwrap()) / 16.0,
                    )),
                },
            ),
            (
                "é".to_owned(),
                Value {
                    kind: Some(Kind::StringValue("utf8".to_owned())),
                },
            ),
        ]),
    }
}

fn hex_32(value: &str) -> [u8; 32] {
    let mut output = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        output[index] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), 16).unwrap();
    }
    output
}
