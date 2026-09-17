//! Public candidate validation costs; no policy admission or activation.
use engram_core::demo::SimulationCedarPolicy;
use engram_hub::mission::{
    validate_simulation_cedar_policy as validate, SIMULATION_CEDAR_SERVICE_SCHEMA,
};
use std::{hint::black_box, time::Instant};

fn bundle() -> SimulationCedarPolicy {
    SimulationCedarPolicy {
        schema_version: "engram.swarm-demo/cedar-policy.v1".into(),
        policy_epoch: 1,
        execution_profile_sha256: vec![1; 32],
        cedar_schema_json: serde_json::to_vec(
            &serde_json::from_str::<serde_json::Value>(SIMULATION_CEDAR_SERVICE_SCHEMA).unwrap(),
        )
        .unwrap(),
        cedar_policy_text: "permit(principal, action, resource);".into(),
        engine_version: "cedar-policy/4.12.0".into(),
        context_mapping_version: "engram-simulation-cedar-context-v6".into(),
        policy_name: "compile-cost".into(),
        policy_version: "1".into(),
    }
}

#[test]
fn previously_valid_bundle_does_not_admit_changed_invalid_fields() {
    let original = bundle();
    validate(&original).unwrap();
    for field in 0..9 {
        let mut changed = original.clone();
        match field {
            0 => changed.schema_version = "unsupported".into(),
            1 => changed.policy_epoch = 0,
            2 => changed.execution_profile_sha256.clear(),
            3 => changed.cedar_schema_json = b"{}".to_vec(),
            4 => changed.cedar_policy_text = "invalid policy".into(),
            5 => changed.engine_version = "cedar-policy/unqualified".into(),
            6 => changed.context_mapping_version = "engram-simulation-cedar-context-v1".into(),
            7 => changed.policy_name.clear(),
            8 => changed.policy_version.clear(),
            _ => unreachable!(),
        }
        assert!(validate(&changed).is_err(), "changed field {field}");
        assert!(
            validate(&changed).is_err(),
            "invalid result must not become success"
        );
        validate(&original).unwrap();
    }
}

#[test]
fn valid_replacement_and_original_bundles_both_remain_valid() {
    let original = bundle();
    validate(&original).unwrap();
    let mut replacement = original.clone();
    replacement.policy_epoch = 2;
    replacement.policy_version = "2".into();
    replacement.execution_profile_sha256 = vec![2; 32];
    replacement.cedar_policy_text = "forbid(principal, action, resource);".into();
    validate(&replacement).unwrap();
    validate(&original).unwrap();
}

#[test]
#[ignore = "bounded manual timing comparison; run alone with --ignored --nocapture"]
fn repeated_policy_validation_avoids_compilation_cost() {
    let mut policy = bundle();
    let count = 32;
    let start = Instant::now();
    for epoch in 1..=count {
        policy.policy_epoch = epoch;
        validate(black_box(&policy)).unwrap();
    }
    let cold = start.elapsed();
    let start = Instant::now();
    for _ in 0..count {
        validate(black_box(&policy)).unwrap();
    }
    let repeated = start.elapsed();
    eprintln!(
        "POLICY_COMPILE_COST count={count} distinct_bundle_us={} repeated_bundle_us={}",
        cold.as_micros(),
        repeated.as_micros()
    );
    assert!(
        repeated * 8 < cold,
        "repeated full bundle must avoid compilation work"
    );
}
