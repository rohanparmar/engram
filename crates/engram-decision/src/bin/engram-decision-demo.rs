use std::{error::Error, process::ExitCode};

use engram_decision::{
    commit, evaluate, ActionProposal, AuthorityState, CommitRequest, DecisionRequest, EffectRisk,
    Id, MemoryInput, MemoryStatus, ObservedEffect, OutcomeRequest, OutcomeStatus,
    PlannerPreference, PolicyInput, PolicyVerdict, RepairAvailability, SafetyVerdict, UnixMillis,
    VersionStamp,
};
use serde_json::{json, Value};

fn main() -> ExitCode {
    match run() {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("decision demo failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<Vec<Value>, Box<dyn Error>> {
    let known_request = known_bob_request();
    let known = evaluate(known_request)?;
    let current = &known.input().request;
    let receipt = commit(CommitRequest {
        execution_id: id("01989abc-0000-7000-8000-000000000610"),
        now: UnixMillis::new(1_700_000_001_000),
        decision: &known,
        safety: SafetyVerdict::Clear,
        policy: current.policy.clone(),
        authority: current.authority.clone(),
        memory: current.memory.clone(),
    })?;
    let receipt_json = serde_json::to_value(&receipt)?;
    let outcome = receipt.record_outcome(OutcomeRequest {
        outcome_id: id("01989abc-0000-7000-8000-000000000701"),
        started_at: UnixMillis::new(1_700_000_001_100),
        ended_at: Some(UnixMillis::new(1_700_000_002_000)),
        status: OutcomeStatus::Succeeded,
        observed_effects: vec![ObservedEffect::new(
            "handoff_completed",
            id("01989abc-0000-7000-8000-000000000404"),
            "recipient=bob",
        )?],
    })?;

    let mut disputed_request = known_bob_request();
    disputed_request.decision_id = id("01989abc-0000-7000-8000-000000000302");
    disputed_request.proposal.proposal_id = id("01989abc-0000-7000-8000-000000000202");
    disputed_request.memory.status = MemoryStatus::Disputed;
    let disputed = evaluate(disputed_request)?;

    let mut policy_denied_request = known_bob_request();
    policy_denied_request.decision_id = id("01989abc-0000-7000-8000-000000000303");
    policy_denied_request.proposal.proposal_id = id("01989abc-0000-7000-8000-000000000203");
    policy_denied_request.policy.verdict = PolicyVerdict::Deny;
    let policy_denied = evaluate(policy_denied_request)?;

    Ok(vec![
        json!({
            "scenario": "known_bob",
            "decision": known,
            "commit": receipt_json,
            "outcome": outcome,
        }),
        json!({
            "scenario": "disputed_owner",
            "decision": disputed,
        }),
        json!({
            "scenario": "policy_denied",
            "decision": policy_denied,
        }),
    ])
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

fn id(value: &str) -> Id {
    Id::new(value).expect("embedded demo IDs are exact")
}

fn version(name: &str, version: &str, byte: &str) -> VersionStamp {
    VersionStamp::new(name, version, byte.repeat(64)).expect("embedded demo versions are complete")
}
