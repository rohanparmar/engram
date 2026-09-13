//! Closed public HUMAN intent, not authentication, native I/O or acceptance.

use engram_core::homewalk_image_teaching::decode_human_image_teaching;
use engram_core::proto::homewalk_image_entity_intent::Decision;
use prost::Message;
use prost_types::Timestamp;

#[path = "../../../tests/fixtures/homewalk_image_teaching.rs"]
mod fixture;
use fixture::assertion;

#[test]
fn explicit_image_teaching_preserves_create_select_zero_and_exact_world_time() {
    let expected = assertion();
    let wire = expected.encode_to_vec();
    let decoded = decode_human_image_teaching(&wire).unwrap();
    assert_eq!(decoded, expected);
    assert_eq!(decoded.initial_confidence, Some(0.0));
    assert_eq!(
        decoded.world_valid_time.unwrap().start.unwrap().nanos,
        123_456_789
    );
}

#[test]
fn image_teaching_refuses_missing_decisions_confidence_and_substituted_semantics() {
    for confidence in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(-0.001),
        Some(1.001),
    ] {
        let mut value = assertion();
        value.initial_confidence = confidence;
        assert!(decode_human_image_teaching(&value.encode_to_vec()).is_err());
    }
    let mut cases = Vec::new();
    let mut value = assertion();
    value.object = None;
    cases.push(value);
    let mut value = assertion();
    value.place.as_mut().unwrap().decision = None;
    cases.push(value);
    let mut value = assertion();
    value.predicate = "observed_at".into();
    cases.push(value);
    let mut value = assertion();
    value.source_import_id[6] = 0x40;
    cases.push(value);
    let mut value = assertion();
    value.source_import_request_sha256.pop();
    cases.push(value);
    let mut value = assertion();
    value.world_valid_time.as_mut().unwrap().start = None;
    cases.push(value);
    let mut value = assertion();
    value.world_valid_time.as_mut().unwrap().end = Some(Timestamp {
        seconds: 0,
        nanos: 0,
    });
    cases.push(value);
    for value in cases {
        assert!(decode_human_image_teaching(&value.encode_to_vec()).is_err());
    }
    let mut signed_zero = assertion();
    signed_zero.initial_confidence = Some(-0.0);
    let decoded = decode_human_image_teaching(&signed_zero.encode_to_vec()).unwrap();
    assert_eq!(
        decoded.initial_confidence.unwrap().to_bits(),
        (-0.0_f64).to_bits()
    );
}

#[test]
fn image_teaching_refuses_inexact_name_time_image_binding_and_points() {
    let mut cases = Vec::new();
    let mut value = assertion();
    value
        .image
        .as_mut()
        .unwrap()
        .source
        .as_mut()
        .unwrap()
        .evidence_ref_ordinal = None;
    cases.push(value);
    let mut value = assertion();
    value.image.as_mut().unwrap().header_wire_sha256.clear();
    cases.push(value);
    let mut value = assertion();
    value.image.as_mut().unwrap().width = 0;
    cases.push(value);
    let mut value = assertion();
    value.image.as_mut().unwrap().width = 16_384;
    value.image.as_mut().unwrap().height = 16_384;
    cases.push(value);
    let mut value = assertion();
    value
        .object
        .as_mut()
        .unwrap()
        .image_point
        .as_mut()
        .unwrap()
        .x = None;
    cases.push(value);
    let mut value = assertion();
    value
        .object
        .as_mut()
        .unwrap()
        .image_point
        .as_mut()
        .unwrap()
        .y = Some(481.0);
    cases.push(value);
    let mut value = assertion();
    value
        .object
        .as_mut()
        .unwrap()
        .image_point
        .as_mut()
        .unwrap()
        .x = Some(f64::NAN);
    cases.push(value);
    for name in [" ".to_string(), "a\nb".to_string(), "x".repeat(257)] {
        let mut value = assertion();
        let Some(Decision::CreateDistinct(named)) = &mut value.object.as_mut().unwrap().decision
        else {
            panic!()
        };
        named.name = name;
        cases.push(value);
    }
    let mut value = assertion();
    let Some(Decision::CreateDistinct(named)) = &mut value.object.as_mut().unwrap().decision else {
        panic!()
    };
    named
        .alias_valid_time
        .as_mut()
        .unwrap()
        .start
        .as_mut()
        .unwrap()
        .nanos += 1;
    cases.push(value);
    for value in cases {
        assert!(decode_human_image_teaching(&value.encode_to_vec()).is_err());
    }
}

#[test]
fn image_teaching_refuses_unknown_duplicate_and_oversized_wire() {
    let wire = assertion().encode_to_vec();
    let mut unknown = wire.clone();
    prost::encoding::encode_varint(99 << 3, &mut unknown);
    unknown.push(1);
    assert!(decode_human_image_teaching(&unknown).is_err());
    let mut duplicate = wire.clone();
    duplicate.extend(&wire);
    assert!(decode_human_image_teaching(&duplicate).is_err());
    assert!(decode_human_image_teaching(&[]).is_err());
    assert!(decode_human_image_teaching(&vec![0; 1_048_577]).is_err());
    // A known root field with an oversized nested message must fail its bounded
    // path scan before the generated decoder allocates a large child graph.
    let mut nested = vec![0x2a];
    prost::encoding::encode_varint(9000, &mut nested);
    nested.extend([0x28, 1].repeat(4500));
    assert!(decode_human_image_teaching(&nested).is_err());
}
