//! Explicit, unreleased SIMULATED execution profiles. No ownership Beliefs.
//!
//! The Hub supplies authenticated, locked current facts and a separately
//! provisioned simulation grant. This is not physical authority or calibrated
//! `MemTrust`. The planner can abstain, but cannot supply or promote these facts.
use crate::{
    AuthorityEpoch, Decision, ExecutionReceipt, ExecutionTargetReceipt, Id, PlannerPreference,
    PolicyInput, PolicyVerdict, SafetyVerdict, UnixMillis,
};
use serde::Serialize;

pub const LOGIC_VERSION: &str = "engram-decision/simulation-navigate-park-v1";
pub const MANIPULATION_LOGIC_VERSION: &str = "engram-decision/simulation-manipulation-v1";
pub const CONSTRUCTION_LOGIC_VERSION: &str = "engram-decision/simulation-construction-v1";
pub const COMPOSED_LOGIC_VERSION: &str = "engram-decision/simulation-composed-construction-v1";
pub const SERVICE_LOGIC_VERSION: &str = "engram-decision/simulation-service-v1";
pub const ADAPTER_ID: &str = "engram-sim/mujoco-swarm-v1";

/// Evaluate a separately provisioned single-arm simulation profile.
/// # Errors
/// Malformed input and unsupported adapters refuse evaluation.
pub fn evaluate_manipulation(
    input: SimulationDecisionInput,
) -> Result<SimulationDecisionTrace, SimulationReason> {
    evaluate_bounded(
        input,
        60_000_000_000,
        b"engram-simulation-manipulation-decision-input-v1\0",
    )
}

/// Evaluate the explicitly selected staged construction capability.
/// # Errors
/// Malformed input and unsupported adapters refuse evaluation. The owner must
/// enforce each typed operation's frozen duration within this outer ceiling.
pub fn evaluate_construction(
    input: SimulationDecisionInput,
) -> Result<SimulationDecisionTrace, SimulationReason> {
    evaluate_bounded(
        input,
        60_000_000_000,
        b"engram-simulation-construction-decision-input-v1\0",
    )
}

/// Evaluate construction within the explicitly composed v6 profile.
/// # Errors
/// Malformed input refuses; typed owner gates retain shorter operation limits.
pub fn evaluate_composed(
    input: SimulationDecisionInput,
) -> Result<SimulationDecisionTrace, SimulationReason> {
    evaluate_bounded(
        input,
        180_000_000_000,
        b"engram-simulation-composed-construction-decision-input-v1\0",
    )
}

/// Evaluate the explicitly provisioned mobile service wall-clock budget.
/// # Errors
/// Malformed inputs refuse; the owner independently binds <=200 simulated seconds.
pub fn evaluate_service(
    input: SimulationDecisionInput,
) -> Result<SimulationDecisionTrace, SimulationReason> {
    evaluate_bounded(
        input,
        600_000_000_000,
        b"engram-simulation-service-decision-input-v1\0",
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum Eligibility {
    Eligible,
    Ineligible,
    Unknown,
}

/// Deterministic stage selected only for the frozen, memory-independent profile.
/// It reports no trained model result or probability estimate.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum SimulationMemoryStage {
    MemoryIndependent,
    Abstain,
}

/// Operator-provisioned simulation dispatch permission, separate from assignment.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SimulationGrant {
    pub grant_id: Id,
    pub epoch: AuthorityEpoch,
    pub grantee_id: Id,
    pub robot_id: Id,
    pub gateway_boot_id: Id,
    pub run_epoch: u64,
    pub expires_monotonic_ns: u64,
}

/// Trusted current-state receipt. The SHA-256 binds canonical scope, goal,
/// task/robot revisions, complete resource fences and manifest activation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SimulationState {
    pub authenticated_actor: Id,
    pub coordinator_generation: u64,
    pub gateway_boot_id: Id,
    pub run_epoch: u64,
    pub target: ExecutionTargetReceipt,
    pub current_state_sha256: [u8; 32],
    pub safety: SafetyVerdict,
    pub policy: PolicyInput,
    pub grant: Option<SimulationGrant>,
    pub eligibility: Eligibility,
    pub memory_stage: Option<SimulationMemoryStage>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SimulationDecisionInput {
    pub proposal_id: Id,
    pub decision_id: Id,
    pub now: UnixMillis,
    pub monotonic_ns: u64,
    pub requested_expires_monotonic_ns: u64,
    pub planner: PlannerPreference,
    pub state: SimulationState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum SimulationReason {
    InvalidInput,
    HardwareSafetyDenied,
    EmergencyStop,
    PolicyDenied,
    AuthorityMissing,
    AuthorityExpired,
    ActorDenied,
    RobotDenied,
    GatewayChanged,
    IneligibleState,
    UnknownState,
    MemoryStageAbstained,
    PlannerAbstained,
    Eligible,
    DecisionNotExecutable,
    DecisionExpired,
    CurrentStateChanged,
}
impl std::fmt::Display for SimulationReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}
impl std::error::Error for SimulationReason {}

/// Only evaluation constructs a trace; serialization grants no reconstruction.
#[derive(Debug, Serialize)]
pub struct SimulationDecisionTrace {
    input: SimulationDecisionInput,
    decision: Decision,
    reason: SimulationReason,
    expires_monotonic_ns: u64,
    input_snapshot_hash: String,
}
impl SimulationDecisionTrace {
    #[must_use]
    pub const fn input(&self) -> &SimulationDecisionInput {
        &self.input
    }
    #[must_use]
    pub const fn final_decision(&self) -> Decision {
        self.decision
    }
    #[must_use]
    pub const fn reason(&self) -> SimulationReason {
        self.reason
    }
    #[must_use]
    pub const fn expires_monotonic_ns(&self) -> u64 {
        self.expires_monotonic_ns
    }
    #[must_use]
    pub fn input_snapshot_hash(&self) -> &str {
        &self.input_snapshot_hash
    }
}

/// Evaluate the explicit simulation profile with denial dominance.
/// # Errors
/// Malformed state or unsupported physical adapter refuses evaluation.
pub fn evaluate(
    input: SimulationDecisionInput,
) -> Result<SimulationDecisionTrace, SimulationReason> {
    evaluate_bounded(
        input,
        10_000_000_000,
        b"engram-simulation-decision-input-v1\0",
    )
}

fn evaluate_bounded(
    input: SimulationDecisionInput,
    maximum_duration_ns: u64,
    receipt_domain: &[u8],
) -> Result<SimulationDecisionTrace, SimulationReason> {
    if input.state.target.adapter_id() != ADAPTER_ID
        || input.state.current_state_sha256 == [0; 32]
        || input.state.coordinator_generation == 0
        || input.state.run_epoch == 0
        || input.requested_expires_monotonic_ns <= input.monotonic_ns
    {
        return Err(SimulationReason::InvalidInput);
    }
    let mut expires = input
        .requested_expires_monotonic_ns
        .min(input.monotonic_ns.saturating_add(maximum_duration_ns));
    if let Some(grant) = &input.state.grant {
        expires = expires.min(grant.expires_monotonic_ns);
    }
    let (mut decision, mut reason) = assess(&input.state, input.monotonic_ns);
    if decision == Decision::Use && input.planner == PlannerPreference::Abstain {
        decision = Decision::Abstain;
        reason = SimulationReason::PlannerAbstained;
    }
    Ok(SimulationDecisionTrace {
        expires_monotonic_ns: expires,
        input_snapshot_hash: crate::receipt_hash(receipt_domain, &input),
        input,
        decision,
        reason,
    })
}

fn assess(state: &SimulationState, monotonic_ns: u64) -> (Decision, SimulationReason) {
    let denied = |reason| (Decision::Deny, reason);
    match state.safety {
        SafetyVerdict::HardwareDenied => return denied(SimulationReason::HardwareSafetyDenied),
        SafetyVerdict::EmergencyStop => return denied(SimulationReason::EmergencyStop),
        SafetyVerdict::Clear => {}
    }
    if state.policy.verdict == PolicyVerdict::Deny {
        return denied(SimulationReason::PolicyDenied);
    }
    let Some(grant) = &state.grant else {
        return denied(SimulationReason::AuthorityMissing);
    };
    if grant.epoch.value() == 0 || grant.expires_monotonic_ns <= monotonic_ns {
        return denied(SimulationReason::AuthorityExpired);
    }
    if grant.grantee_id != state.authenticated_actor {
        return denied(SimulationReason::ActorDenied);
    }
    if grant.robot_id.as_str() != state.target.robot_id() {
        return denied(SimulationReason::RobotDenied);
    }
    if grant.gateway_boot_id != state.gateway_boot_id || grant.run_epoch != state.run_epoch {
        return denied(SimulationReason::GatewayChanged);
    }
    if state.memory_stage != Some(SimulationMemoryStage::MemoryIndependent) {
        return (Decision::Abstain, SimulationReason::MemoryStageAbstained);
    }
    match state.eligibility {
        Eligibility::Eligible => (Decision::Use, SimulationReason::Eligible),
        Eligibility::Ineligible => denied(SimulationReason::IneligibleState),
        Eligibility::Unknown => (Decision::Abstain, SimulationReason::UnknownState),
    }
}

/// Commit only after rechecking current trusted input and monotonic expiry.
/// # Errors
/// Denied, expired or stale decisions never yield an execution receipt.
pub fn commit(
    trace: &SimulationDecisionTrace,
    current: &SimulationState,
    monotonic_ns: u64,
    now: UnixMillis,
    execution_id: Id,
) -> Result<ExecutionReceipt, SimulationReason> {
    if trace.decision != Decision::Use {
        return Err(SimulationReason::DecisionNotExecutable);
    }
    if monotonic_ns < trace.input.monotonic_ns || now < trace.input.now {
        return Err(SimulationReason::InvalidInput);
    }
    if monotonic_ns >= trace.expires_monotonic_ns {
        return Err(SimulationReason::DecisionExpired);
    }
    let (decision, reason) = assess(current, monotonic_ns);
    if decision != Decision::Use {
        return Err(reason);
    }
    if current != &trace.input.state {
        return Err(SimulationReason::CurrentStateChanged);
    }
    Ok(ExecutionReceipt {
        execution_id,
        proposal_id: trace.input.proposal_id.clone(),
        decision_id: trace.input.decision_id.clone(),
        execution_target: Some(current.target.clone()),
        committed_at: now,
        input_snapshot_hash: trace.input_snapshot_hash.clone(),
        policy_version: current.policy.version.clone(),
        authority_epoch: current.grant.as_ref().map(|grant| grant.epoch),
    })
}
