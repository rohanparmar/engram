use engram_core::claim::{ExactTimestamp, WorldValidInterval};
use engram_validators::homewalk_demo::{validate_time, Reason, Verdict};

fn timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
    ExactTimestamp::new(seconds, nanos).unwrap()
}

#[test]
fn local_reason_catalog_is_versioned_and_frozen_independently_of_starter_v0() {
    let mut actual = format!("{}\n", engram_validators::homewalk_demo::VERSION);
    for reason in Reason::ALL {
        let verdict = match reason.verdict() {
            Verdict::Support => "SUPPORT",
            Verdict::Contradict => "CONTRADICT",
            Verdict::Unknown => "UNKNOWN",
        };
        actual.push_str(reason.code());
        actual.push('\t');
        actual.push_str(verdict);
        actual.push('\n');
    }
    assert_eq!(actual, include_str!("../homewalk-demo/reasons.tsv"));
}

#[test]
fn support_requires_explicit_up_axis_contact_gap_and_overlap() {
    use engram_core::claim::Region3DValue;
    use engram_validators::homewalk_demo::{validate_support, GeometryInput};
    let valid = WorldValidInterval::new(timestamp(10, 0), Some(timestamp(20, 0))).unwrap();
    let object = Region3DValue::new("map", [1.0, 1.0, 1.01], [2.0, 2.0, 2.0]).unwrap();
    let table = Region3DValue::new("map", [0.0; 3], [3.0, 3.0, 1.0]).unwrap();
    let mut inner = GeometryInput {
        region: &object,
        valid_time: valid,
        maximum_error_m: Some(0.001),
    };
    let outer = GeometryInput {
        region: &table,
        valid_time: valid,
        maximum_error_m: Some(0.001),
    };
    assert_eq!(
        validate_support(&inner, &outer, Some(2), Some(0.02)),
        Reason::GeometrySupported
    );
    assert_eq!(
        validate_support(&inner, &outer, None, Some(0.02)),
        Reason::GeometryInputUnavailable
    );
    assert_eq!(
        validate_support(&inner, &outer, Some(2), None),
        Reason::GeometryInputUnavailable
    );
    assert_eq!(
        validate_support(&inner, &outer, Some(0), Some(0.02)),
        Reason::GeometryNotSupported
    );
    assert_eq!(
        validate_support(&inner, &outer, Some(2), Some(0.005)),
        Reason::GeometryNotSupported
    );
    assert_eq!(
        validate_support(&inner, &outer, Some(2), Some(0.01)),
        Reason::GeometryUncertain
    );
    inner.maximum_error_m = Some(0.1);
    assert_eq!(
        validate_support(&inner, &outer, Some(2), Some(0.02)),
        Reason::GeometryUncertain
    );
    inner.maximum_error_m = Some(0.001);
    let beside = Region3DValue::new("map", [4.0, 4.0, 1.01], [5.0, 5.0, 2.0]).unwrap();
    inner.region = &beside;
    assert_eq!(
        validate_support(&inner, &outer, Some(2), Some(0.02)),
        Reason::GeometryNotSupported
    );
}

#[test]
fn observation_bounds_cover_uncertainty_without_rounding_or_defaults() {
    use engram_validators::homewalk_demo::validate_observation;
    let observed = timestamp(10, 10);
    let at = timestamp(10, 20);
    assert_eq!(
        validate_observation(observed, at, None, Some(5), Some(15)),
        Reason::ClockInputUnavailable
    );
    assert_eq!(
        validate_observation(observed, at, Some(5), Some(5), Some(15)),
        Reason::ObservationFresh
    );
    assert_eq!(
        validate_observation(observed, at, Some(5), Some(5), Some(14)),
        Reason::ObservationStale
    );
    assert_eq!(
        validate_observation(observed, at, Some(6), Some(5), Some(15)),
        Reason::ClockUncertain
    );
    assert_eq!(
        validate_observation(observed, timestamp(10, 14), Some(5), Some(5), Some(15)),
        Reason::ObservationInFuture
    );
    assert_eq!(
        validate_observation(
            timestamp(-1, 999_999_999),
            timestamp(0, 0),
            Some(0),
            Some(0),
            Some(1)
        ),
        Reason::ObservationFresh
    );
    assert_eq!(
        validate_observation(observed, at, Some(0), None, Some(15)),
        Reason::ClockInputUnavailable
    );
}

#[test]
fn applicability_preserves_half_open_nanosecond_world_time() {
    let valid = WorldValidInterval::new(timestamp(10, 1), Some(timestamp(11, 1))).unwrap();
    assert_eq!(
        validate_time(valid, timestamp(10, 1)),
        Reason::TimeWithinInterval
    );
    assert_eq!(
        validate_time(valid, timestamp(11, 0)).verdict(),
        Verdict::Support
    );
    assert_eq!(
        validate_time(valid, timestamp(10, 0)),
        Reason::TimeNotYetValid
    );
    assert_eq!(validate_time(valid, timestamp(11, 1)), Reason::TimeExpired);
}

#[test]
fn containment_requires_exact_frame_time_and_explicit_metric_error() {
    use engram_core::claim::Region3DValue;
    use engram_validators::homewalk_demo::{validate_containment, GeometryInput};
    let valid = WorldValidInterval::new(timestamp(10, 0), Some(timestamp(20, 0))).unwrap();
    let inner_region = Region3DValue::new("map", [1.0; 3], [2.0; 3]).unwrap();
    let outer_region = Region3DValue::new("map", [0.0; 3], [3.0; 3]).unwrap();
    let mut inner = GeometryInput {
        region: &inner_region,
        valid_time: valid,
        maximum_error_m: None,
    };
    let outer = GeometryInput {
        region: &outer_region,
        valid_time: valid,
        maximum_error_m: Some(0.1),
    };
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::GeometryInputUnavailable
    );
    inner.maximum_error_m = Some(0.1);
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::GeometryContained
    );
    let different_frame = Region3DValue::new("camera", [1.0; 3], [2.0; 3]).unwrap();
    inner.region = &different_frame;
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::FrameTransformUnavailable
    );
    let outside = Region3DValue::new("map", [4.0; 3], [5.0; 3]).unwrap();
    inner.region = &outside;
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::GeometryOutside
    );
    let uncertain = Region3DValue::new("map", [0.0; 3], [2.0; 3]).unwrap();
    inner.region = &uncertain;
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::GeometryUncertain
    );
    inner.maximum_error_m = Some(f64::NAN);
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::GeometryInputUnavailable
    );
    inner.maximum_error_m = Some(0.1);
    inner.valid_time = WorldValidInterval::new(timestamp(20, 0), None).unwrap();
    assert_eq!(
        validate_containment(&inner, &outer),
        Reason::GeometryTimeDisjoint
    );
}

#[test]
fn observation_cannot_change_ownership_or_traversability_value_kind() {
    use engram_core::proto::{
        homewalk_world_candidate::ProposedValue, scalar_value::Value, HomewalkWorldCandidate,
        ScalarValue,
    };
    use engram_validators::homewalk_demo::validate_type;
    let mut candidate = HomewalkWorldCandidate {
        predicate: "owned_by".into(),
        proposed_value: Some(ProposedValue::CanonicalValue(ScalarValue {
            value: Some(Value::BooleanValue(true)),
        })),
        ..Default::default()
    };
    assert_eq!(validate_type(&candidate), Reason::CandidateTypeMismatch);
    candidate.proposed_value = Some(ProposedValue::ExternalEntityValue("person-1".into()));
    for predicate in [
        "owned_by",
        "normal_location",
        "observed_at",
        "inside",
        "on",
        "in_room",
    ] {
        candidate.predicate = predicate.into();
        assert_eq!(validate_type(&candidate), Reason::CandidateTypeValid);
    }
    candidate.predicate = "owned_by".into();
    candidate.proposed_value = Some(ProposedValue::CanonicalValue(ScalarValue {
        value: Some(Value::EntityId(vec![
            1, 152, 154, 188, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, 1,
        ])),
    }));
    assert_eq!(validate_type(&candidate), Reason::CandidateTypeValid);
    candidate.predicate = "traversable".into();
    assert_eq!(validate_type(&candidate), Reason::CandidateTypeMismatch);
    candidate.proposed_value = Some(ProposedValue::CanonicalValue(ScalarValue {
        value: Some(Value::BooleanValue(false)),
    }));
    assert_eq!(validate_type(&candidate), Reason::CandidateTypeValid);
    candidate.predicate = "authority".into();
    assert_eq!(validate_type(&candidate), Reason::CandidateTypeMismatch);
}
