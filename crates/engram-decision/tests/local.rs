use engram_decision::local::*;
use serde_json::json;
use std::time::{Duration, Instant};
#[test]
fn cedar_permit_cannot_override_commit_guards() {
    let policy = EmbeddedCedarEvaluator::new("permit(principal,action,resource);").unwrap();
    let hash = "a".repeat(64);
    let mut req:LocalCommitRequest=serde_json::from_value(json!({"action":"move","robot_id":"a","target_entity":"b","risk_class":"HAZARDOUS","degraded_mode":"NORMAL","world_time_ns":1,"estop_active":false,"action_bytes_hex":"01","frame_hashes":[hash],"manifest_digest":hash,"lease_ttl_ms":99999})).unwrap();
    let mut evidence = GuardEvidence {
        known: true,
        fresh: true,
        robot_matches: true,
        authority_current: true,
        beliefs: json!({}),
        frame_hashes_verified: true,
        live_estop: Some(false),
        manifest_digest: Some(hash),
    };
    let now = Instant::now();
    let result = policy.evaluate(&req, &evidence, now);
    let lease = result.lease.unwrap();
    assert_eq!(lease.ttl, Duration::from_secs(2));
    assert!(!lease.valid_at(now + lease.ttl, &result.action_digest));
    assert!(!lease.valid_at(now, "other"));
    for mode in [
        DegradedMode::Caution,
        DegradedMode::AbstainProtected,
        DegradedMode::FailClosed,
    ] {
        req.degraded_mode = mode;
        assert!(policy.evaluate(&req, &evidence, now).lease.is_none());
    }
    req.degraded_mode = DegradedMode::Normal;
    req.estop_active = Some(true);
    assert!(policy.evaluate(&req, &evidence, now).lease.is_none());
    req.estop_active = Some(false);
    evidence.fresh = false;
    assert!(policy.evaluate(&req, &evidence, now).lease.is_none());
    evidence.fresh = true;
    req.lease_ttl_ms = Some(0);
    assert!(policy.evaluate(&req, &evidence, now).lease.is_none());
    req.lease_ttl_ms = Some(1000);
    assert!(
        EmbeddedCedarEvaluator::new("forbid(principal,action,resource);")
            .unwrap()
            .evaluate(&req, &evidence, now)
            .lease
            .is_none()
    );
}
