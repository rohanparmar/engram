use engram_hub::homewalk::admission::{
    CapabilityKind, CapabilitySecret, LocalHomewalkContext, SourceRole,
};

#[test]
fn source_profile_is_explicit_closed_and_never_enables_hardware() {
    let profile = serde_json::json!({
        "contract_version": "engram.homewalk-source-profile/v1",
        "admission_scope": "local-development-only",
        "execution_mode": "SIMULATION_ONLY",
        "tenant_id": "01989abc-0000-7000-8000-000000000002",
        "site_id": "01989abc-0000-7000-8000-000000000003",
        "operator_actor_id": "01989abc-0000-7000-8000-000000000004",
        "purpose": "fixture",
        "producer_namespace": "synthetic-homewalk",
        "privacy_class": "PRIVACY_CLASS_SITE_INTERNAL",
        "simulated_robot_ids": []
    });
    assert!(LocalHomewalkContext::decode_profile(&serde_json::to_vec(&profile).unwrap()).is_ok());
    let legacy_robot = uuid::Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
    let scope = engram_hub::append::TrustedEventScope::new(
        uuid::Uuid::parse_str(profile["tenant_id"].as_str().unwrap()).unwrap(),
        uuid::Uuid::parse_str(profile["site_id"].as_str().unwrap()).unwrap(),
        uuid::Uuid::parse_str(profile["operator_actor_id"].as_str().unwrap()).unwrap(),
        legacy_robot,
        "fixture",
    )
    .unwrap();
    assert!(
        LocalHomewalkContext::decode_profile(&serde_json::to_vec(&profile).unwrap())
            .unwrap()
            .matches_hub_scope(&scope)
    );
    let mut overlap = profile.clone();
    overlap["simulated_robot_ids"] = serde_json::json!([legacy_robot.to_string()]);
    assert!(
        !LocalHomewalkContext::decode_profile(&serde_json::to_vec(&overlap).unwrap())
            .unwrap()
            .matches_hub_scope(&scope)
    );
    for (field, value) in [
        ("purpose", serde_json::json!("*")),
        ("admission_scope", serde_json::json!("production")),
        ("execution_mode", serde_json::json!("HARDWARE")),
        (
            "privacy_class",
            serde_json::json!("PRIVACY_CLASS_UNSPECIFIED"),
        ),
        ("contract_version", serde_json::json!("unsupported")),
        ("operator_actor_id", serde_json::json!("not-an-id")),
        ("credentials", serde_json::json!("do-not-accept-secrets")),
    ] {
        let mut bad = profile.clone();
        bad[field] = value;
        assert!(
            LocalHomewalkContext::decode_profile(&serde_json::to_vec(&bad).unwrap()).is_err(),
            "{field}"
        );
    }
    let mut exact = serde_json::to_vec(&profile).unwrap();
    exact.resize(65_536, b' ');
    assert!(LocalHomewalkContext::decode_profile(&exact).is_ok());
    exact.push(b' ');
    assert!(LocalHomewalkContext::decode_profile(&exact).is_err());
}

#[test]
fn local_capabilities_use_independent_secrets_and_never_format_as_credentials() {
    let mut secrets = std::collections::BTreeSet::new();
    for _ in 0..5 {
        let secret = CapabilitySecret::generate().unwrap();
        let header = secret.expose_header();
        assert_eq!(header.len(), 64);
        assert!(secrets.insert(header.clone()));
        assert_eq!(format!("{secret:?}"), "CapabilitySecret([REDACTED])");
        assert_eq!(
            CapabilitySecret::from_header(&header)
                .unwrap()
                .expose_header(),
            header
        );
    }
    for header in [
        String::new(),
        "a".repeat(63),
        "a".repeat(65),
        "A".repeat(64),
        format!("{}\n", "a".repeat(64)),
        "g".repeat(64),
    ] {
        assert!(CapabilitySecret::from_header(&header).is_err());
    }
}

#[test]
fn model_and_capture_sources_cannot_obtain_human_review_or_simulator_control() {
    assert!(CapabilityKind::Review.allows_role(SourceRole::Human));
    assert!(!CapabilityKind::Review.allows_role(SourceRole::Model));
    assert!(!CapabilityKind::Review.allows_role(SourceRole::Capture));
    assert!(!CapabilityKind::Review.allows_role(SourceRole::Bridge));
    assert!(!CapabilityKind::SimulatorControl.allows_role(SourceRole::Model));
    assert!(CapabilityKind::Import.allows_role(SourceRole::Model));
    assert_eq!(
        CapabilityKind::Review.header_name(),
        "x-engram-review-capability"
    );
    assert_ne!(
        CapabilityKind::Import.header_name(),
        CapabilityKind::MemoryRead.header_name()
    );
}
