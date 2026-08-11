use std::collections::BTreeMap;

use engram_core::claim::{
    ClaimError, ExactDuration, ExactTimestamp, FiniteFloat, GeometryValue, Region2DValue,
    Region3DValue, ScalarBytes, ScalarKind, ScalarText, ScalarValue, SpatialPoseValue,
    StructuredValue, MAX_SCALAR_BYTES, MAX_SCALAR_PROTOBUF_BYTES, MAX_SCALAR_TEXT_BYTES,
};
use engram_core::entity::EntityId;
use engram_core::proto::scalar_value::Value as ProtoValue;
use prost::Message;
use prost_types::{value::Kind, Struct, Value};

#[test]
fn scalar_value_retains_all_eleven_typed_arms() {
    let timestamp = ExactTimestamp::new(1_700_000_000, 999_999_999).unwrap();
    let duration = ExactDuration::new(-3, -4).unwrap();
    let pose = SpatialPoseValue::new(
        "map",
        [1.0, 2.0, 3.0],
        [0.0, 0.0, 0.0, 1.0],
        vec![0.25; 36],
        "tf-v7",
    )
    .unwrap();
    let json = StructuredValue::new(Struct {
        fields: BTreeMap::from([(
            "answer".to_owned(),
            Value {
                kind: Some(Kind::NumberValue(42.0)),
            },
        )]),
    })
    .unwrap();
    let geometry = GeometryValue::Region3D(
        Region3DValue::new("map", [-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]).unwrap(),
    );

    let values = [
        ScalarValue::Entity(entity_id(1)),
        ScalarValue::String(ScalarText::new("blue mug").unwrap()),
        ScalarValue::Integer(-7),
        ScalarValue::Float(FiniteFloat::new(-0.0).unwrap()),
        ScalarValue::Boolean(true),
        ScalarValue::Timestamp(timestamp),
        ScalarValue::Duration(duration),
        ScalarValue::SpatialPose(pose),
        ScalarValue::Json(json),
        ScalarValue::Bytes(ScalarBytes::new(vec![0, 1, 2]).unwrap()),
        ScalarValue::Geometry(geometry),
    ];

    assert_eq!(
        values.each_ref().map(ScalarValue::kind),
        [
            ScalarKind::Entity,
            ScalarKind::String,
            ScalarKind::Integer,
            ScalarKind::Float,
            ScalarKind::Boolean,
            ScalarKind::Timestamp,
            ScalarKind::Duration,
            ScalarKind::SpatialPose,
            ScalarKind::Json,
            ScalarKind::Bytes,
            ScalarKind::Geometry,
        ]
    );

    for value in &values {
        let bytes = value.draft_protobuf_bytes();
        let decoded = engram_core::proto::ScalarValue::decode(bytes.as_slice()).unwrap();
        assert_eq!(decoded.encode_to_vec(), bytes);
        assert_eq!(proto_kind(decoded.value.as_ref().unwrap()), value.kind());
    }
}

#[test]
fn typed_values_reject_unbounded_or_non_finite_content() {
    assert_eq!(
        ScalarText::new("x".repeat(MAX_SCALAR_TEXT_BYTES + 1)),
        Err(ClaimError::ScalarTextTooLarge)
    );
    assert_eq!(
        ScalarBytes::new(vec![0; MAX_SCALAR_BYTES + 1]),
        Err(ClaimError::ScalarBytesTooLarge)
    );
    assert_eq!(FiniteFloat::new(f64::NAN), Err(ClaimError::NonFiniteFloat));
    assert_eq!(ExactDuration::new(1, -1), Err(ClaimError::InvalidDuration));
    assert_eq!(
        Region2DValue::new(0.0, 0.0, -1.0, 1.0),
        Err(ClaimError::InvalidGeometry)
    );
    assert_eq!(
        SpatialPoseValue::new(
            "map",
            [f64::INFINITY, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            vec![],
            "tf-v7",
        ),
        Err(ClaimError::InvalidSpatialPose)
    );

    let non_finite_json = Struct {
        fields: BTreeMap::from([(
            "bad".to_owned(),
            Value {
                kind: Some(Kind::NumberValue(f64::INFINITY)),
            },
        )]),
    };
    assert_eq!(
        StructuredValue::new(non_finite_json),
        Err(ClaimError::InvalidStructuredValue)
    );
}

#[test]
fn finite_float_seeded_property_retains_every_finite_bit_pattern_exactly() {
    let mut state = 0x6a09_e667_f3bc_c909_u64;
    for _ in 0..10_000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let value = f64::from_bits(state);
        match FiniteFloat::new(value) {
            Ok(retained) => {
                assert!(value.is_finite());
                assert_eq!(retained.to_bits(), state);
            }
            Err(error) => {
                assert!(!value.is_finite());
                assert_eq!(error, ClaimError::NonFiniteFloat);
            }
        }
    }
}

#[test]
fn maximum_opaque_value_keeps_the_complete_wire_value_in_budget() {
    let value = ScalarValue::Bytes(ScalarBytes::new(vec![0; MAX_SCALAR_BYTES]).unwrap());

    assert_eq!(
        value.draft_protobuf_bytes().len(),
        MAX_SCALAR_PROTOBUF_BYTES
    );
}

#[test]
fn structured_value_rejects_unknown_null_enum_values() {
    let value = Struct {
        fields: BTreeMap::from([(
            "null".to_owned(),
            Value {
                kind: Some(Kind::NullValue(7)),
            },
        )]),
    };

    assert_eq!(
        StructuredValue::new(value),
        Err(ClaimError::InvalidStructuredValue)
    );
}

#[test]
fn structured_value_preflights_deep_nesting_on_a_small_stack() {
    let result = std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let mut value = Struct {
                fields: BTreeMap::from([(
                    "leaf".to_owned(),
                    Value {
                        kind: Some(Kind::NullValue(0)),
                    },
                )]),
            };
            for _ in 0..2_048 {
                value = Struct {
                    fields: BTreeMap::from([(
                        "next".to_owned(),
                        Value {
                            kind: Some(Kind::StructValue(value)),
                        },
                    )]),
                };
            }
            StructuredValue::new(value)
        })
        .unwrap()
        .join()
        .expect("deep input must not overflow the validation thread");

    assert_eq!(result, Err(ClaimError::InvalidStructuredValue));
}

fn entity_id(suffix: u8) -> EntityId {
    EntityId::from_bytes(uuid_v7(suffix)).expect("fixture is UUIDv7")
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}

const fn proto_kind(value: &ProtoValue) -> ScalarKind {
    match value {
        ProtoValue::EntityId(_) => ScalarKind::Entity,
        ProtoValue::StringValue(_) => ScalarKind::String,
        ProtoValue::IntegerValue(_) => ScalarKind::Integer,
        ProtoValue::FloatValue(_) => ScalarKind::Float,
        ProtoValue::BooleanValue(_) => ScalarKind::Boolean,
        ProtoValue::TimestampValue(_) => ScalarKind::Timestamp,
        ProtoValue::DurationValue(_) => ScalarKind::Duration,
        ProtoValue::SpatialPoseValue(_) => ScalarKind::SpatialPose,
        ProtoValue::JsonValue(_) => ScalarKind::Json,
        ProtoValue::BytesValue(_) => ScalarKind::Bytes,
        ProtoValue::GeometryValue(_) => ScalarKind::Geometry,
    }
}
