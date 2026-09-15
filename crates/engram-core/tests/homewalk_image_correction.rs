//! Exact signed correction intent; decoding never grants correction permission.

use engram_core::homewalk_image_correction::decode_human_image_correction;
use engram_core::proto::{
    scalar_value::Value, CorrectionAssertion, HomewalkHumanImageCorrection, ScalarValue,
};
use prost::Message;

#[path = "../../../tests/fixtures/homewalk_image_teaching.rs"]
mod fixture;

fn correction() -> HomewalkHumanImageCorrection {
    let original = fixture::assertion();
    let id = |last: u8| vec![1, 152, 154, 188, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, last];
    HomewalkHumanImageCorrection {
        contract_version: "engram.homewalk-human-image-correction/v1".into(),
        scope: original.scope,
        source_import_id: original.source_import_id,
        source_import_request_sha256: original.source_import_request_sha256,
        image_assertion_event_id: id(20),
        target_claim_id: id(21),
        correction: Some(CorrectionAssertion {
            subject_entity_id: id(22),
            predicate: "normal_location".into(),
            corrected_value: Some(ScalarValue {
                value: Some(Value::EntityId(id(23))),
            }),
        }),
        world_valid_time: original.world_valid_time,
        initial_confidence: Some(-0.0),
        reason: "I chose the wrong usual storage place.".into(),
    }
}

#[test]
fn correction_preserves_explicit_world_validity_target_and_signed_zero_prior() {
    let expected = correction();
    let decoded = decode_human_image_correction(&expected.encode_to_vec()).unwrap();
    assert_eq!(decoded, expected);
    assert_eq!(
        decoded.world_valid_time.unwrap().start.unwrap().nanos,
        123_456_789
    );
    assert_eq!(
        decoded.initial_confidence.unwrap().to_bits(),
        (-0.0_f64).to_bits()
    );
}

#[test]
fn correction_requires_explicit_confidence_and_same_predicate_value_kind() {
    for confidence in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(-0.001),
        Some(1.001),
    ] {
        let mut value = correction();
        value.initial_confidence = confidence;
        assert!(decode_human_image_correction(&value.encode_to_vec()).is_err());
    }
    for predicate in ["observed_at", "owned_by", ""] {
        let mut value = correction();
        value.correction.as_mut().unwrap().predicate = predicate.into();
        assert!(decode_human_image_correction(&value.encode_to_vec()).is_err());
    }
    let mut value = correction();
    value.correction.as_mut().unwrap().corrected_value = Some(ScalarValue {
        value: Some(Value::StringValue("the drawer".into())),
    });
    assert!(decode_human_image_correction(&value.encode_to_vec()).is_err());
}

#[test]
fn correction_refuses_missing_correlation_scope_time_and_rationale() {
    let mut cases = Vec::new();
    let mut value = correction();
    value.scope = None;
    cases.push(value);
    let mut value = correction();
    value.world_valid_time = None;
    cases.push(value);
    let mut value = correction();
    value.world_valid_time.as_mut().unwrap().start = None;
    cases.push(value);
    let mut value = correction();
    value.world_valid_time.as_mut().unwrap().end = Some(prost_types::Timestamp {
        seconds: 1,
        nanos: 0,
    });
    cases.push(value);
    let mut value = correction();
    value.correction = None;
    cases.push(value);
    for field in [0, 1, 2, 3] {
        let mut value = correction();
        match field {
            0 => value.source_import_id.clear(),
            1 => value.source_import_request_sha256.truncate(31),
            2 => value.image_assertion_event_id[6] = 0x40,
            _ => value.target_claim_id.clear(),
        }
        cases.push(value);
    }
    for reason in [String::new(), " ".into(), "a\nb".into(), "é".repeat(129)] {
        let mut value = correction();
        value.reason = reason;
        cases.push(value);
    }
    for value in cases {
        assert!(decode_human_image_correction(&value.encode_to_vec()).is_err());
    }
}

#[test]
fn correction_refuses_unknown_duplicate_oversized_and_legacy_wire() {
    let wire = correction().encode_to_vec();
    let mut unknown = wire.clone();
    prost::encoding::encode_varint(99 << 3, &mut unknown);
    unknown.push(1);
    let mut duplicate = wire.clone();
    duplicate.extend(&wire);
    for invalid in [Vec::new(), unknown, duplicate, vec![0; 1_048_577]] {
        assert!(decode_human_image_correction(&invalid).is_err());
    }
    assert!(engram_core::homewalk_image_teaching::decode_human_image_teaching(&wire).is_err());
    assert!(decode_human_image_correction(&fixture::assertion().encode_to_vec()).is_err());
}
