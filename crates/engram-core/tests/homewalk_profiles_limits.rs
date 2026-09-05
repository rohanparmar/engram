use engram_core::homewalk_profiles::{BodyRequirements, RecoveryProfile, WorldMemoryProfile};
use serde_json::{json, Value};

fn world() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../config/demo/world-memory-profile.json"
    ))
    .unwrap()
}

fn recovery() -> Value {
    serde_json::from_slice(include_bytes!("../../../config/demo/recovery-profile.json")).unwrap()
}

fn body() -> Value {
    json!({"contract_version":"engram.homewalk-body-requirements/v1", "sensors":[],
        "effectors":[], "skills":[], "coordinate_frames":[], "privacy_class":2,
        "minimum_payload_grams":null, "available_clearance_width_mm":null})
}

fn profile_byte_bound(value: &Value, accepts: impl Fn(&[u8]) -> bool) {
    assert!(!accepts(b""));
    let mut wire = serde_json::to_vec(value).unwrap();
    wire.resize(65_536, b' ');
    assert!(accepts(&wire));
    wire.push(b' ');
    assert!(!accepts(&wire));
}

#[test]
fn all_three_public_profiles_enforce_the_exact_byte_boundary() {
    profile_byte_bound(&world(), |wire| {
        WorldMemoryProfile::decode_exact(wire.to_vec()).is_ok()
    });
    profile_byte_bound(&recovery(), |wire| {
        RecoveryProfile::decode_exact(wire.to_vec()).is_ok()
    });
    profile_byte_bound(&body(), |wire| BodyRequirements::decode_exact(wire).is_ok());
}

#[test]
fn world_profile_versions_modes_and_nullable_u64_bounds_are_closed() {
    for (field, value) in [
        ("contract_version", "engram.homewalk-world-profile/v2"),
        ("provenance", "PHYSICAL"),
        ("status", "QUALIFIED"),
    ] {
        let mut candidate = world();
        candidate[field] = value.into();
        assert!(WorldMemoryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
    }
    for field in [
        "owned_by",
        "normal_location",
        "observed_at",
        "inside",
        "on",
        "in_room",
        "traversable",
    ] {
        for value in [Value::Null, json!(0), json!(u64::MAX)] {
            let mut candidate = world();
            candidate["maximum_observation_age_ns"][field] = value;
            assert!(
                WorldMemoryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_ok()
            );
        }
        for value in [json!(-1), json!(0.5), json!(true), json!("100")] {
            let mut candidate = world();
            candidate["maximum_observation_age_ns"][field] = value;
            assert!(
                WorldMemoryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err()
            );
        }
    }
    for (text, accepted) in [
        ("null", true),
        ("0", true),
        ("18446744073709551615", true),
        ("18446744073709551616", false),
        ("-1", false),
        ("1.5", false),
        ("true", false),
    ] {
        let wire = serde_json::to_string(&world()).unwrap().replace(
            "\"maximum_clock_uncertainty_ns\":null",
            &format!("\"maximum_clock_uncertainty_ns\":{text}"),
        );
        assert_eq!(
            WorldMemoryProfile::decode_exact(wire.into_bytes()).is_ok(),
            accepted,
            "{text}"
        );
        let wire = serde_json::to_string(&world())
            .unwrap()
            .replace("\"observed_at\":null", &format!("\"observed_at\":{text}"));
        assert_eq!(
            WorldMemoryProfile::decode_exact(wire.into_bytes()).is_ok(),
            accepted,
            "{text}"
        );
    }
}

#[test]
fn recovery_profile_versions_modes_budgets_and_overflows_are_closed() {
    for (field, value) in [
        ("contract_version", "engram.homewalk-recovery-profile/v2"),
        ("provenance", "PHYSICAL"),
        ("status", "QUALIFIED"),
    ] {
        let mut candidate = recovery();
        candidate[field] = value.into();
        assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
    }
    for (count, accepted) in [
        (39_u64, false),
        (40, true),
        (u64::from(u32::MAX), true),
        (u64::from(u32::MAX) + 1, false),
    ] {
        let mut candidate = recovery();
        candidate["evaluation_budget"]["held_out_triples"] = count.into();
        assert_eq!(
            RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_ok(),
            accepted
        );
    }
    for field in [
        "maximum_steps",
        "maximum_model_tokens",
        "maximum_wall_time_ms",
    ] {
        for (value, accepted) in [
            (Value::Null, true),
            (json!(1), true),
            (json!(0), false),
            (json!(-1), false),
            (json!(1.5), false),
            (json!("1"), false),
        ] {
            let mut candidate = recovery();
            candidate["evaluation_budget"][field] = value;
            assert_eq!(
                RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_ok(),
                accepted,
                "{field}"
            );
        }
    }
    let mut candidate = recovery();
    candidate["evaluation_budget"]["maximum_steps"] = json!(4_294_967_296_u64);
    assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
    candidate["evaluation_budget"]["maximum_steps"] = json!(u32::MAX);
    candidate["evaluation_budget"]["maximum_model_tokens"] = json!(u32::MAX);
    candidate["evaluation_budget"]["maximum_wall_time_ms"] = json!(u64::MAX);
    assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_ok());
    candidate["evaluation_budget"]["maximum_model_tokens"] = json!(4_294_967_296_u64);
    assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
    let wire = serde_json::to_string(&recovery()).unwrap().replace(
        "\"maximum_wall_time_ms\":null",
        "\"maximum_wall_time_ms\":18446744073709551616",
    );
    assert!(RecoveryProfile::decode_exact(wire.into_bytes()).is_err());
}

#[test]
fn artifact_role_count_hash_and_ascii_version_boundaries_are_independent() {
    let pin = json!({"role":"scene", "version":"synthetic", "sha256":"aa".repeat(32)});
    for (version, accepted) in [
        ("a".repeat(256), true),
        ("a".repeat(257), false),
        (String::new(), false),
        ("not ascii:é".into(), false),
        ("a b".into(), false),
    ] {
        let mut candidate = recovery();
        candidate["artifacts"] = json!([pin.clone()]);
        candidate["artifacts"][0]["version"] = version.into();
        assert_eq!(
            RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_ok(),
            accepted
        );
    }
    for hash in [
        "a".repeat(63),
        "a".repeat(65),
        "A".repeat(64),
        "g".repeat(64),
    ] {
        let mut candidate = recovery();
        candidate["artifacts"] = json!([pin.clone()]);
        candidate["artifacts"][0]["sha256"] = hash.into();
        assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
    }
    let mut candidate = recovery();
    candidate["artifacts"] = json!([pin.clone()]);
    candidate["artifacts"][0]["role"] = "unknown".into();
    assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
    let pins: Vec<Value> = [
        "scene",
        "runtime",
        "robot_manifest",
        "model",
        "prompt",
        "tool_schema",
        "primitive_catalog",
        "clock_qualification",
        "frame_qualification",
        "quality_profile",
    ]
    .into_iter()
    .map(|role| {
        let mut value = pin.clone();
        value["role"] = role.into();
        value
    })
    .collect();
    candidate["artifacts"] = json!(pins);
    assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_ok());
    candidate["artifacts"].as_array_mut().unwrap().push(pin);
    assert!(RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).is_err());
}

#[test]
fn body_requirements_bound_every_collection_token_quantity_and_privacy_class() {
    for field in ["sensors", "effectors", "skills", "coordinate_frames"] {
        for (count, accepted) in [(256, true), (257, false)] {
            let mut candidate = body();
            candidate[field] = json!((0..count).map(|i| format!("id-{i}")).collect::<Vec<_>>());
            assert_eq!(
                BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_ok(),
                accepted,
                "{field}"
            );
        }
        for (items, accepted) in [
            (json!(["a".repeat(256)]), true),
            (json!(["a".repeat(257)]), false),
            (json!([""]), false),
            (json!(["a", "a"]), false),
            (json!(["é"]), false),
            (json!(["a b"]), false),
        ] {
            let mut candidate = body();
            candidate[field] = items;
            assert_eq!(
                BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_ok(),
                accepted,
                "{field}"
            );
        }
    }
    for (value, accepted) in [(0, false), (1, true), (6, true), (7, false)] {
        let mut candidate = body();
        candidate["privacy_class"] = value.into();
        assert_eq!(
            BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_ok(),
            accepted
        );
    }
    for field in ["minimum_payload_grams", "available_clearance_width_mm"] {
        for (value, accepted) in [
            (json!(9_007_199_254_740_991_u64), true),
            (json!(9_007_199_254_740_992_u64), false),
            (json!(-1), false),
            (json!(0.5), false),
        ] {
            let mut candidate = body();
            candidate[field] = value;
            assert_eq!(
                BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_ok(),
                accepted,
                "{field}"
            );
        }
    }
    let mut candidate = body();
    candidate["minimum_payload_grams"] = 0.into();
    assert!(BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_ok());
    candidate["available_clearance_width_mm"] = 0.into();
    assert!(BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_err());
    candidate = body();
    candidate["contract_version"] = "engram.homewalk-body-requirements/v2".into();
    assert!(BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_err());
    candidate = body();
    candidate["ignored_authority"] = true.into();
    assert!(BodyRequirements::decode_exact(&serde_json::to_vec(&candidate).unwrap()).is_err());
}
