use engram_core::homewalk_profiles::{ProfileError, RecoveryProfile, WorldMemoryProfile};

#[test]
fn profile_retains_exact_bytes_and_cannot_assert_qualification_or_authority() {
    let wire = br#"{"contract_version":"engram.homewalk-world-profile/v1","provenance":"SIMULATED","status":"LOCAL_UNQUALIFIED","maximum_observation_age_ns":{"owned_by":null,"normal_location":null,"observed_at":null,"inside":null,"on":null,"in_room":null,"traversable":null},"maximum_clock_uncertainty_ns":null}"#;
    let profile = WorldMemoryProfile::decode_exact(wire.to_vec()).unwrap();
    assert_eq!(profile.exact_bytes(), wire);
    assert_eq!(profile.maximum_observation_age_ns("observed_at"), None);
    assert_eq!(profile.maximum_observation_age_ns("normal_location"), None);
    assert!(profile.missing_qualification());

    let mut forged: serde_json::Value = serde_json::from_slice(wire).unwrap();
    forged["status"] = "QUALIFIED".into();
    assert_eq!(
        WorldMemoryProfile::decode_exact(serde_json::to_vec(&forged).unwrap()).err(),
        Some(ProfileError::UnsupportedProfile)
    );
    forged["status"] = "LOCAL_UNQUALIFIED".into();
    forged["authority"] = true.into();
    assert_eq!(
        WorldMemoryProfile::decode_exact(serde_json::to_vec(&forged).unwrap()).err(),
        Some(ProfileError::MalformedProfile)
    );
}

#[test]
fn recovery_profile_requires_simulation_and_keeps_missing_artifacts_explicit() {
    let wire = br#"{"contract_version":"engram.homewalk-recovery-profile/v1","provenance":"SIMULATED","status":"LOCAL_UNQUALIFIED","automatic_activation":false,"artifacts":[],"evaluation_budget":{"held_out_triples":40,"maximum_steps":null,"maximum_model_tokens":null,"maximum_wall_time_ms":null}}"#;
    let profile = RecoveryProfile::decode_exact(wire.to_vec()).unwrap();
    assert_eq!(profile.exact_bytes(), wire);
    assert!(profile.missing_artifact_roles().contains(&"scene"));
    assert!(profile.missing_artifact_roles().contains(&"robot_manifest"));
    assert!(profile
        .missing_artifact_roles()
        .contains(&"primitive_catalog"));
    let mut forged: serde_json::Value = serde_json::from_slice(wire).unwrap();
    forged["automatic_activation"] = true.into();
    assert_eq!(
        RecoveryProfile::decode_exact(serde_json::to_vec(&forged).unwrap()).err(),
        Some(ProfileError::UnsupportedProfile)
    );
}

#[test]
fn checked_in_profiles_do_not_invent_missing_qualification_and_thresholds_are_independent() {
    let wire = include_bytes!("../../../config/demo/world-memory-profile.json");
    let original = WorldMemoryProfile::decode_exact(wire.to_vec()).unwrap();
    let mut candidate: serde_json::Value = serde_json::from_slice(wire).unwrap();
    candidate["maximum_observation_age_ns"]["observed_at"] = 1000.into();
    let changed =
        WorldMemoryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).unwrap();
    assert_ne!(original.sha256(), changed.sha256());
    assert_eq!(
        changed.maximum_observation_age_ns("observed_at"),
        Some(1000)
    );
    assert_eq!(changed.maximum_observation_age_ns("normal_location"), None);
    assert_eq!(changed.maximum_clock_uncertainty_ns(), None);
    let mut whitespace = wire.to_vec();
    whitespace.push(b' ');
    assert_ne!(
        original.sha256(),
        WorldMemoryProfile::decode_exact(whitespace)
            .unwrap()
            .sha256()
    );
    let recovery = RecoveryProfile::decode_exact(
        include_bytes!("../../../config/demo/recovery-profile.json").to_vec(),
    )
    .unwrap();
    assert_eq!(recovery.missing_artifact_roles().len(), 10);
    assert_eq!(recovery.evaluation_budget().held_out_triples, 40);
    assert_eq!(recovery.evaluation_budget().maximum_steps, None);
    assert_eq!(recovery.evaluation_budget().maximum_model_tokens, None);
    assert_eq!(recovery.evaluation_budget().maximum_wall_time_ms, None);
}

#[test]
fn duplicate_fields_predicates_and_artifacts_fail_closed_with_value_free_errors() {
    let wire = include_str!("../../../config/demo/world-memory-profile.json");
    let duplicate = wire.replace(
        "\"observed_at\": null",
        "\"observed_at\": 1, \"observed_at\": 2",
    );
    assert_eq!(
        WorldMemoryProfile::decode_exact(duplicate.into_bytes()).err(),
        Some(ProfileError::MalformedProfile)
    );
    let wire = include_bytes!("../../../config/demo/recovery-profile.json");
    let mut candidate: serde_json::Value = serde_json::from_slice(wire).unwrap();
    let artifact = serde_json::json!({"role":"scene", "version":"synthetic-test-only", "sha256":"11".repeat(32)});
    candidate["artifacts"] = serde_json::json!([artifact.clone(), artifact.clone()]);
    assert_eq!(
        RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).err(),
        Some(ProfileError::MalformedProfile)
    );
    candidate["artifacts"] = serde_json::json!([artifact]);
    let pinned = RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap()).unwrap();
    assert!(!pinned.missing_artifact_roles().contains(&"scene"));
    candidate["artifacts"][0]["sha256"] = "private-do-not-echo".into();
    let error = RecoveryProfile::decode_exact(serde_json::to_vec(&candidate).unwrap())
        .err()
        .unwrap();
    assert_eq!(error.to_string(), "malformed_homewalk_profile");
}
