use engram_decision::{
    commit, evaluate, ActionProposal, AuthorityEpoch, AuthorityStageResult, AuthorityState,
    CommitRejectionReason, CommitRequest, Decision, DecisionRequest, EffectRisk,
    ExecutionTargetReceipt, Id, MemoryInput, MemoryStageResult, MemoryStatus, ObservedEffect,
    OutcomeRequest, OutcomeStatus, PlannerPreference, PolicyInput, PolicyStageResult,
    PolicyVerdict, ReasonCode, RepairAvailability, SafetyVerdict, UnixMillis, VersionStamp,
};

fn id(value: &str) -> Id {
    Id::new(value).expect("test ID is non-empty")
}

fn version(name: &str, version: &str, byte: &str) -> VersionStamp {
    VersionStamp::new(name, version, byte.repeat(64)).expect("test version is complete")
}

fn known_bob_request() -> DecisionRequest {
    DecisionRequest {
        decision_id: id("01989abc-0000-7000-8000-000000000301"),
        now: UnixMillis::new(1_700_000_000_000),
        requested_expires_at: UnixMillis::new(1_700_000_300_000),
        safety: SafetyVerdict::Clear,
        proposal: ActionProposal {
            proposal_id: id("01989abc-0000-7000-8000-000000000201"),
            robot_id: id("01989abc-0000-7000-8000-000000000005"),
            task_id: id("01989abc-0000-7000-8000-000000000101"),
            action: "handoff_item".to_owned(),
            intended_recipient_id: id("01989abc-0000-7000-8000-0000000000b0"),
            effect_risk: EffectRisk::LowRisk,
            execution_target: None,
        },
        policy: PolicyInput {
            verdict: PolicyVerdict::Allow,
            version: version("cedar-policy", "starter-v0", "a"),
        },
        authority: AuthorityState::NotRequired,
        memory: MemoryInput {
            snapshot_id: id("01989abc-0000-7000-8000-000000000401"),
            belief_id: id("01989abc-0000-7000-8000-000000000402"),
            belief_history_id: id("01989abc-0000-7000-8000-000000000403"),
            subject_entity_id: id("01989abc-0000-7000-8000-000000000404"),
            selected_owner_id: Some(id("01989abc-0000-7000-8000-0000000000b0")),
            status: MemoryStatus::Provisional,
            projection_version: version("ownership-projector", "starter-v0", "b"),
            adjudicator_version: version("ownership-adjudicator", "starter-v0", "c"),
        },
        repairs: RepairAvailability {
            inspect: true,
            ask_authorized_person: true,
        },
        planner_preference: PlannerPreference::Accept,
        planner_version: version("planner", "fixture-v0", "d"),
        risk_profile_version: version("risk-profile", "starter-v0", "e"),
    }
}

#[test]
fn low_risk_provisional_owner_match_uses_memory_with_short_expiry() {
    let request = known_bob_request();
    let trace = evaluate(request.clone()).expect("complete request evaluates");
    let repeated = evaluate(request).expect("same request evaluates");

    assert_eq!(trace.final_decision(), Decision::Use);
    assert_eq!(trace.stages().memory, MemoryStageResult::Use);
    assert_eq!(trace.expires_at(), UnixMillis::new(1_700_000_120_000));
    assert_eq!(
        trace.input().request.proposal.intended_recipient_id,
        id("01989abc-0000-7000-8000-0000000000b0")
    );
    assert_eq!(trace.input_snapshot_hash().len(), 64);
    assert_eq!(trace, repeated);
}

#[test]
fn exact_execution_target_is_bound_into_the_decision_snapshot() {
    let target = |robot_id: &str, manifest: &str, binding_byte: &str| {
        ExecutionTargetReceipt::new(
            "put_away_personal_item",
            "7",
            "a".repeat(64),
            binding_byte.repeat(64),
            robot_id,
            manifest,
            "engram-sim/in-process",
            "v0",
        )
        .expect("target receipt is exact")
    };
    let mut robot_a = known_bob_request();
    robot_a.proposal.execution_target = Some(target("robot_a", "manifest-a3", "b"));
    let robot_a = evaluate(robot_a).expect("Robot A request evaluates");
    let mut robot_b = known_bob_request();
    robot_b.proposal.execution_target = Some(target("robot_b", "manifest-b9", "c"));
    let robot_b = evaluate(robot_b).expect("Robot B request evaluates");

    assert_ne!(robot_a.input_snapshot_hash(), robot_b.input_snapshot_hash());
    assert_eq!(
        robot_a
            .input()
            .request
            .proposal
            .execution_target
            .as_ref()
            .expect("target is retained")
            .robot_id(),
        "robot_a"
    );
}

#[test]
fn safety_and_policy_denials_stop_lower_stages() {
    let mut emergency = known_bob_request();
    emergency.safety = SafetyVerdict::EmergencyStop;
    let emergency = evaluate(emergency).expect("request evaluates");
    assert_eq!(emergency.final_decision(), Decision::Deny);
    assert_eq!(emergency.reason_codes(), [ReasonCode::EmergencyStopActive]);
    assert_eq!(emergency.stages().policy, PolicyStageResult::NotEvaluated);
    assert_eq!(emergency.stages().memory, MemoryStageResult::NotEvaluated);

    let mut policy_denied = known_bob_request();
    policy_denied.proposal.effect_risk = EffectRisk::Protected;
    policy_denied.policy.verdict = PolicyVerdict::Deny;
    policy_denied.authority = AuthorityState::Valid {
        authority_id: id("01989abc-0000-7000-8000-000000000501"),
        epoch: AuthorityEpoch::new(9),
        expires_at: UnixMillis::new(1_700_000_100_000),
    };
    let policy_denied = evaluate(policy_denied).expect("request evaluates");
    assert_eq!(policy_denied.final_decision(), Decision::Deny);
    assert_eq!(policy_denied.reason_codes(), [ReasonCode::PolicyDenied]);
    assert_eq!(
        policy_denied.stages().authority,
        AuthorityStageResult::NotEvaluated
    );
    assert_eq!(
        policy_denied.stages().memory,
        MemoryStageResult::NotEvaluated
    );
}

#[test]
fn protected_effect_requires_current_authority() {
    let mut missing = known_bob_request();
    missing.proposal.effect_risk = EffectRisk::Protected;
    missing.authority = AuthorityState::Missing;
    let missing = evaluate(missing).expect("request evaluates");
    assert_eq!(missing.final_decision(), Decision::Deny);
    assert_eq!(missing.reason_codes(), [ReasonCode::AuthorityMissing]);

    let mut expired = known_bob_request();
    expired.proposal.effect_risk = EffectRisk::Protected;
    expired.authority = AuthorityState::Expired {
        authority_id: id("01989abc-0000-7000-8000-000000000502"),
        epoch: AuthorityEpoch::new(8),
        expired_at: UnixMillis::new(1_699_999_999_999),
    };
    let expired = evaluate(expired).expect("request evaluates");
    assert_eq!(expired.final_decision(), Decision::Deny);
    assert_eq!(expired.reason_codes(), [ReasonCode::AuthorityExpired]);
}

#[test]
fn disputed_memory_routes_to_inspect_then_ask_then_abstain() {
    let mut request = known_bob_request();
    request.memory.status = MemoryStatus::Disputed;
    let inspect = evaluate(request.clone()).expect("request evaluates");
    assert_eq!(inspect.final_decision(), Decision::Inspect);
    assert_eq!(inspect.stages().memory, MemoryStageResult::Inspect);

    request.repairs.inspect = false;
    let ask = evaluate(request.clone()).expect("request evaluates");
    assert_eq!(ask.final_decision(), Decision::Ask);
    assert_eq!(ask.stages().memory, MemoryStageResult::Ask);

    request.repairs.ask_authorized_person = false;
    let abstain = evaluate(request).expect("request evaluates");
    assert_eq!(abstain.final_decision(), Decision::Abstain);
    assert_eq!(abstain.stages().memory, MemoryStageResult::Abstain);
}

#[test]
fn unknown_or_mismatched_owner_never_uses_memory() {
    let mut unknown = known_bob_request();
    unknown.memory.status = MemoryStatus::Unknown;
    assert_ne!(
        evaluate(unknown)
            .expect("request evaluates")
            .final_decision(),
        Decision::Use
    );

    let mut mismatch = known_bob_request();
    mismatch.memory.selected_owner_id = Some(id("01989abc-0000-7000-8000-0000000000a1"));
    mismatch.repairs = RepairAvailability {
        inspect: false,
        ask_authorized_person: false,
    };
    let mismatch = evaluate(mismatch).expect("request evaluates");
    assert_eq!(mismatch.final_decision(), Decision::Abstain);
    assert!(mismatch
        .reason_codes()
        .contains(&ReasonCode::MemoryOwnerMismatch));
}

#[test]
fn planner_can_decline_but_cannot_promote_a_memory_decision() {
    let mut request = known_bob_request();
    request.planner_preference = PlannerPreference::Abstain;
    let trace = evaluate(request).expect("request evaluates");

    assert_eq!(trace.stages().memory, MemoryStageResult::Use);
    assert_eq!(trace.final_decision(), Decision::Abstain);
    assert!(trace.reason_codes().contains(&ReasonCode::PlannerAbstained));
}

#[test]
fn commit_rejects_every_changed_or_expired_pinned_input() {
    let trace = evaluate(known_bob_request()).expect("request evaluates");
    let current = &trace.input().request;

    let expired = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000601"),
        now: trace.expires_at(),
        decision: &trace,
        safety: SafetyVerdict::Clear,
        policy: current.policy.clone(),
        authority: current.authority.clone(),
        memory: current.memory.clone(),
    })
    .expect_err("expiry is exclusive");
    assert_eq!(expired.reason, CommitRejectionReason::DecisionExpired);

    let changed_policy = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000602"),
        now: UnixMillis::new(1_700_000_001_000),
        decision: &trace,
        safety: SafetyVerdict::Clear,
        policy: PolicyInput {
            verdict: PolicyVerdict::Allow,
            version: version("cedar-policy", "starter-v1", "f"),
        },
        authority: current.authority.clone(),
        memory: current.memory.clone(),
    })
    .expect_err("policy version changed");
    assert_eq!(
        changed_policy.reason,
        CommitRejectionReason::PolicyVersionChanged
    );

    let mut changed_memory = current.memory.clone();
    changed_memory.snapshot_id = id("01989abc-0000-7000-8000-000000000499");
    let changed_memory = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000603"),
        now: UnixMillis::new(1_700_000_001_000),
        decision: &trace,
        safety: SafetyVerdict::Clear,
        policy: current.policy.clone(),
        authority: current.authority.clone(),
        memory: changed_memory,
    })
    .expect_err("belief snapshot changed");
    assert_eq!(
        changed_memory.reason,
        CommitRejectionReason::BeliefSnapshotChanged
    );

    let mut protected = known_bob_request();
    protected.proposal.effect_risk = EffectRisk::Protected;
    protected.authority = AuthorityState::Valid {
        authority_id: id("01989abc-0000-7000-8000-000000000501"),
        epoch: AuthorityEpoch::new(9),
        expires_at: UnixMillis::new(1_700_000_100_000),
    };
    let protected = evaluate(protected).expect("protected request evaluates");
    let current = &protected.input().request;
    let changed_epoch = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000604"),
        now: UnixMillis::new(1_700_000_001_000),
        decision: &protected,
        safety: SafetyVerdict::Clear,
        policy: current.policy.clone(),
        authority: AuthorityState::Valid {
            authority_id: id("01989abc-0000-7000-8000-000000000501"),
            epoch: AuthorityEpoch::new(10),
            expires_at: UnixMillis::new(1_700_000_100_000),
        },
        memory: current.memory.clone(),
    })
    .expect_err("authority epoch changed");
    assert_eq!(
        changed_epoch.reason,
        CommitRejectionReason::AuthorityEpochChanged
    );
}

#[test]
fn successful_commit_is_required_to_create_a_tied_immutable_outcome() {
    let trace = evaluate(known_bob_request()).expect("request evaluates");
    let current = &trace.input().request;
    let receipt = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000610"),
        now: UnixMillis::new(1_700_000_001_000),
        decision: &trace,
        safety: SafetyVerdict::Clear,
        policy: current.policy.clone(),
        authority: current.authority.clone(),
        memory: current.memory.clone(),
    })
    .expect("all pinned inputs remain current");
    assert_eq!(receipt.proposal_id(), &current.proposal.proposal_id);
    assert_eq!(receipt.decision_id(), &current.decision_id);
    assert_eq!(receipt.input_snapshot_hash(), trace.input_snapshot_hash());

    let outcome = receipt
        .record_outcome(OutcomeRequest {
            outcome_id: id("01989abc-0000-7000-8000-000000000701"),
            started_at: UnixMillis::new(1_700_000_001_100),
            ended_at: Some(UnixMillis::new(1_700_000_002_000)),
            status: OutcomeStatus::Succeeded,
            observed_effects: vec![ObservedEffect::new(
                "handoff_completed",
                id("01989abc-0000-7000-8000-000000000404"),
                "recipient=bob",
            )
            .expect("effect is complete")],
        })
        .expect("outcome interval is valid");
    assert_eq!(outcome.proposal_id(), &current.proposal.proposal_id);
    assert_eq!(outcome.decision_id(), &current.decision_id);
    assert_eq!(outcome.status(), OutcomeStatus::Succeeded);

    let mut disputed = known_bob_request();
    disputed.memory.status = MemoryStatus::Disputed;
    let disputed = evaluate(disputed).expect("request evaluates");
    let current = &disputed.input().request;
    let rejected = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000611"),
        now: UnixMillis::new(1_700_000_001_000),
        decision: &disputed,
        safety: SafetyVerdict::Clear,
        policy: current.policy.clone(),
        authority: current.authority.clone(),
        memory: current.memory.clone(),
    })
    .expect_err("INSPECT is not executable");
    assert_eq!(
        rejected.reason,
        CommitRejectionReason::DecisionNotExecutable
    );
}
