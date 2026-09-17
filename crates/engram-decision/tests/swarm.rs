use engram_decision::swarm::{
    self, Eligibility, SimulationDecisionInput, SimulationGrant, SimulationReason, SimulationState,
};
use engram_decision::{
    AuthorityEpoch, Decision, ExecutionTargetReceipt, Id, PlannerPreference, PolicyInput,
    PolicyVerdict, SafetyVerdict, UnixMillis, VersionStamp,
};

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}
fn state() -> SimulationState {
    SimulationState {
        authenticated_actor: id("worker"),
        coordinator_generation: 1,
        gateway_boot_id: id("boot"),
        run_epoch: 1,
        target: ExecutionTargetReceipt::new(
            "navigate",
            "v1",
            "11".repeat(32),
            "22".repeat(32),
            "robot",
            "v1",
            "engram-sim/mujoco-swarm-v1",
            "v1",
        )
        .unwrap(),
        current_state_sha256: [3; 32],
        safety: SafetyVerdict::Clear,
        policy: PolicyInput {
            verdict: PolicyVerdict::Allow,
            version: VersionStamp::new("swarm-simulation-only", "v1", "44".repeat(32)).unwrap(),
        },
        grant: Some(SimulationGrant {
            grant_id: id("grant"),
            epoch: AuthorityEpoch::new(1),
            grantee_id: id("worker"),
            robot_id: id("robot"),
            gateway_boot_id: id("boot"),
            run_epoch: 1,
            expires_monotonic_ns: 1_000_000_000,
        }),
        eligibility: Eligibility::Eligible,
        memory_stage: Some(swarm::SimulationMemoryStage::MemoryIndependent),
    }
}
fn input() -> SimulationDecisionInput {
    SimulationDecisionInput {
        proposal_id: id("proposal"),
        decision_id: id("decision"),
        now: UnixMillis::new(1_700_000_000_000),
        monotonic_ns: 100,
        requested_expires_monotonic_ns: 900_000_000,
        planner: PlannerPreference::Accept,
        state: state(),
    }
}
#[test]
fn simulation_denial_dominates_assignment_and_planner_without_ownership_memory() {
    let mut request = input();
    request.state.grant = None;
    let trace = swarm::evaluate(request).unwrap();
    assert_eq!(trace.final_decision(), Decision::Deny);
    assert_eq!(trace.reason(), SimulationReason::AuthorityMissing);
    assert!(swarm::commit(
        &trace,
        &state(),
        101,
        UnixMillis::new(1_700_000_000_001),
        id("execution")
    )
    .is_err());
    let mut request = input();
    request.state.safety = SafetyVerdict::EmergencyStop;
    request.state.policy.verdict = PolicyVerdict::Deny;
    request.state.grant = None;
    let trace = swarm::evaluate(request).unwrap();
    assert_eq!(trace.reason(), SimulationReason::EmergencyStop);
}
#[test]
fn only_current_permitted_simulation_state_yields_a_sealed_execution_receipt() {
    let trace = swarm::evaluate(input()).unwrap();
    assert_eq!(trace.final_decision(), Decision::Use);
    let receipt = swarm::commit(
        &trace,
        &state(),
        101,
        UnixMillis::new(1_700_000_000_001),
        id("execution"),
    )
    .unwrap();
    assert_eq!(receipt.execution_id().as_str(), "execution");
    assert_eq!(receipt.proposal_id().as_str(), "proposal");
    assert_eq!(
        receipt.execution_target().unwrap().adapter_id(),
        "engram-sim/mujoco-swarm-v1"
    );
    assert_eq!(receipt.input_snapshot_hash(), trace.input_snapshot_hash());
    let mut cases = Vec::new();
    let mut changed = state();
    changed.safety = SafetyVerdict::HardwareDenied;
    cases.push(changed);
    let mut changed = state();
    changed.policy.verdict = PolicyVerdict::Deny;
    cases.push(changed);
    let mut changed = state();
    changed.grant = None;
    cases.push(changed);
    let mut changed = state();
    changed.grant.as_mut().unwrap().epoch = AuthorityEpoch::new(2);
    cases.push(changed);
    let mut changed = state();
    changed.authenticated_actor = id("other-worker");
    cases.push(changed);
    let mut changed = state();
    changed.gateway_boot_id = id("new-boot");
    cases.push(changed);
    let mut changed = state();
    changed.run_epoch = 2;
    cases.push(changed);
    let mut changed = state();
    changed.coordinator_generation = 2;
    cases.push(changed);
    let mut changed = state();
    changed.current_state_sha256 = [9; 32];
    cases.push(changed);
    let mut changed = state();
    changed.eligibility = Eligibility::Unknown;
    cases.push(changed);
    for current in cases {
        assert!(swarm::commit(
            &trace,
            &current,
            101,
            UnixMillis::new(1_700_000_000_001),
            id("execution")
        )
        .is_err());
    }
    assert_eq!(
        swarm::commit(
            &trace,
            &state(),
            900_000_000,
            UnixMillis::new(1_700_000_001_000),
            id("execution")
        )
        .unwrap_err(),
        SimulationReason::DecisionExpired
    );
}

#[test]
fn an_absent_or_abstaining_simulation_memory_stage_prevents_use() {
    for stage in [None, Some(swarm::SimulationMemoryStage::Abstain)] {
        let mut request = input();
        request.state.memory_stage = stage;
        let trace = swarm::evaluate(request).unwrap();
        assert_eq!(trace.final_decision(), Decision::Abstain);
        assert!(swarm::commit(
            &trace,
            &state(),
            101,
            UnixMillis::new(1_700_000_000_001),
            id("execution")
        )
        .is_err());
    }
}

#[test]
fn explicit_manipulation_decision_is_bounded_and_has_a_distinct_receipt() {
    let mut request = input();
    request.monotonic_ns = 0;
    request.requested_expires_monotonic_ns = 70_000_000_000;
    request.state.grant.as_mut().unwrap().expires_monotonic_ns = 80_000_000_000;
    let legacy = swarm::evaluate(request.clone()).unwrap();
    assert_eq!(legacy.expires_monotonic_ns(), 10_000_000_000);
    let manipulation = swarm::evaluate_manipulation(request.clone()).unwrap();
    assert_eq!(manipulation.expires_monotonic_ns(), 60_000_000_000);
    assert_ne!(
        legacy.input_snapshot_hash(),
        manipulation.input_snapshot_hash()
    );
    assert!(swarm::commit(
        &manipulation,
        &request.state,
        59_000_000_000,
        UnixMillis::new(1_700_000_059_000),
        id("execution"),
    )
    .is_ok());
    assert_eq!(
        swarm::commit(
            &manipulation,
            &request.state,
            60_000_000_000,
            UnixMillis::new(1_700_000_060_000),
            id("execution"),
        )
        .unwrap_err(),
        SimulationReason::DecisionExpired
    );
    request.state.grant.as_mut().unwrap().expires_monotonic_ns = 20_000_000_000;
    assert_eq!(
        swarm::evaluate_manipulation(request.clone())
            .unwrap()
            .expires_monotonic_ns(),
        20_000_000_000
    );
    request.state.policy.verdict = PolicyVerdict::Deny;
    assert_eq!(
        swarm::evaluate_manipulation(request)
            .unwrap()
            .final_decision(),
        Decision::Deny
    );
}

#[test]
fn service_wall_budget_has_separate_identity_and_does_not_upgrade_prior_profiles() {
    let mut request = input();
    request.requested_expires_monotonic_ns = 600_000_000_100;
    request.state.grant.as_mut().unwrap().expires_monotonic_ns = 600_000_000_100;
    let service = swarm::evaluate_service(request.clone()).unwrap();
    assert_eq!(service.expires_monotonic_ns(), 600_000_000_100);
    let construction = swarm::evaluate_composed(request.clone()).unwrap();
    assert_eq!(construction.expires_monotonic_ns(), 180_000_000_100);
    assert_eq!(
        swarm::evaluate_construction(request.clone())
            .unwrap()
            .expires_monotonic_ns(),
        60_000_000_100
    );
    assert_eq!(
        swarm::evaluate(request.clone())
            .unwrap()
            .expires_monotonic_ns(),
        10_000_000_100
    );
    request.requested_expires_monotonic_ns = 900_000_000;
    assert_ne!(
        swarm::evaluate_service(request.clone())
            .unwrap()
            .input_snapshot_hash(),
        swarm::evaluate_composed(request.clone())
            .unwrap()
            .input_snapshot_hash()
    );
    assert_ne!(
        swarm::evaluate_composed(request.clone())
            .unwrap()
            .input_snapshot_hash(),
        swarm::evaluate_construction(request)
            .unwrap()
            .input_snapshot_hash()
    );
}
