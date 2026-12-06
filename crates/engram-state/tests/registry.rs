use engram_state::{
    registry::{PredicateClaim, Status},
    PredicateRegistry, PredicateSpec,
};
use serde_json::json;
#[test]
fn registered_predicate_preserves_conflict_and_historical_cuts() {
    let mut registry = PredicateRegistry::default();
    registry
        .register(
            "ToolState",
            PredicateSpec::new(&json!({"type":"string","x-engram-max-age-ns":10})).unwrap(),
        )
        .unwrap();
    assert!(registry.validate("ToolState", &json!(1)).is_err());
    let claim = |id: &str, value: &str, world, record, supersedes: Vec<String>| PredicateClaim {
        event_id: id.into(),
        entity_id: "arm".into(),
        predicate: "ToolState".into(),
        value: json!(value),
        world_time_ns: world,
        record_time_ns: record,
        confidence: 0.9,
        supersedes,
        zone: None,
        evidence_hash: None,
    };
    let claims = [
        claim("a", "open", 2, 3, vec![]),
        claim("b", "closed", 3, 4, vec![]),
        claim("c", "open", 3, 6, vec!["a".into(), "b".into()]),
    ];
    let status = |world, record| {
        registry
            .belief("arm", "ToolState", &claims, world, record, None)
            .status
    };
    assert_eq!(status(1, 8), Status::Unknown);
    assert_eq!(status(2, 8), Status::Known);
    assert_eq!(status(3, 5), Status::Disputed);
    assert_eq!(status(3, 6), Status::Known);
    assert_eq!(status(14, 7), Status::Stale);
}
