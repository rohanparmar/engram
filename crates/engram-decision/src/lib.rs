//! Pure deterministic starter decision loop for the Engram product spine.
//!
//! This crate is not Cedar, an authority store, or trained `MemTrust`. Callers
//! supply those current results; this module preserves their precedence,
//! records an exact input receipt, and rejects stale commit attempts.

#![forbid(unsafe_code)]

pub mod swarm;

use std::{error::Error, fmt};

use serde::{Serialize, Serializer};

pub const DECISION_LOGIC_VERSION: &str = "engram-decision/deterministic-starter-v1";
pub const LOW_RISK_MAX_TTL_MS: u64 = 120_000;
pub const PROTECTED_MAX_TTL_MS: u64 = 10_000;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Id(String);

impl Id {
    /// Creates an exact prototype identifier.
    ///
    /// # Errors
    ///
    /// Returns [`InputError::InvalidIdentifier`] for empty text or surrounding
    /// whitespace.
    pub fn new(value: impl Into<String>) -> Result<Self, InputError> {
        let value = value.into();
        validate_exact_text(&value).map_err(|()| InputError::InvalidIdentifier)?;
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct UnixMillis(u64);

impl UnixMillis {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl Serialize for UnixMillis {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0.to_string())
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AuthorityEpoch(u64);

impl AuthorityEpoch {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl Serialize for AuthorityEpoch {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0.to_string())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct VersionStamp {
    pub name: String,
    pub version: String,
    pub content_hash: String,
}

impl VersionStamp {
    /// Creates a complete immutable artifact version receipt.
    ///
    /// # Errors
    ///
    /// Returns [`InputError::InvalidVersion`] for incomplete exact text or
    /// [`InputError::InvalidVersionHash`] unless the hash is 64 hexadecimal
    /// characters.
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        content_hash: impl Into<String>,
    ) -> Result<Self, InputError> {
        let result = Self {
            name: name.into(),
            version: version.into(),
            content_hash: content_hash.into(),
        };
        if validate_exact_text(&result.name).is_err()
            || validate_exact_text(&result.version).is_err()
        {
            return Err(InputError::InvalidVersion);
        }
        if result.content_hash.len() != 64
            || !result
                .content_hash
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(InputError::InvalidVersionHash);
        }
        Ok(result)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EffectRisk {
    LowRisk,
    Protected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SafetyVerdict {
    Clear,
    HardwareDenied,
    EmergencyStop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyVerdict {
    Allow,
    Deny,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MemoryStatus {
    Provisional,
    Disputed,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlannerPreference {
    Accept,
    Abstain,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ExecutionTargetReceipt {
    procedure_id: String,
    procedure_version: String,
    source_procedure_hash: String,
    binding_hash: String,
    robot_id: String,
    robot_manifest_version: String,
    adapter_id: String,
    adapter_version: String,
}

impl ExecutionTargetReceipt {
    /// Creates the exact procedure, embodiment, and adapter target authorized by a Decision.
    ///
    /// # Errors
    ///
    /// Returns [`InputError::InvalidExecutionTarget`] when identity/version text is padded or
    /// empty, or when either content hash is not lowercase 64-character hexadecimal text.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        procedure_id: impl Into<String>,
        procedure_version: impl Into<String>,
        source_procedure_hash: impl Into<String>,
        binding_hash: impl Into<String>,
        robot_id: impl Into<String>,
        robot_manifest_version: impl Into<String>,
        adapter_id: impl Into<String>,
        adapter_version: impl Into<String>,
    ) -> Result<Self, InputError> {
        let result = Self {
            procedure_id: procedure_id.into(),
            procedure_version: procedure_version.into(),
            source_procedure_hash: source_procedure_hash.into(),
            binding_hash: binding_hash.into(),
            robot_id: robot_id.into(),
            robot_manifest_version: robot_manifest_version.into(),
            adapter_id: adapter_id.into(),
            adapter_version: adapter_version.into(),
        };
        let exact = [
            result.procedure_id.as_str(),
            result.procedure_version.as_str(),
            result.robot_id.as_str(),
            result.robot_manifest_version.as_str(),
            result.adapter_id.as_str(),
            result.adapter_version.as_str(),
        ]
        .into_iter()
        .all(|value| validate_exact_text(value).is_ok());
        let hashes = [&result.source_procedure_hash, &result.binding_hash]
            .into_iter()
            .all(|value| {
                value.len() == 64
                    && value
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            });
        if !exact || !hashes {
            return Err(InputError::InvalidExecutionTarget);
        }
        Ok(result)
    }

    #[must_use]
    pub fn procedure_id(&self) -> &str {
        &self.procedure_id
    }

    #[must_use]
    pub fn procedure_version(&self) -> &str {
        &self.procedure_version
    }

    #[must_use]
    pub fn source_procedure_hash(&self) -> &str {
        &self.source_procedure_hash
    }

    #[must_use]
    pub fn binding_hash(&self) -> &str {
        &self.binding_hash
    }

    #[must_use]
    pub fn robot_id(&self) -> &str {
        &self.robot_id
    }

    #[must_use]
    pub fn robot_manifest_version(&self) -> &str {
        &self.robot_manifest_version
    }

    #[must_use]
    pub fn adapter_id(&self) -> &str {
        &self.adapter_id
    }

    #[must_use]
    pub fn adapter_version(&self) -> &str {
        &self.adapter_version
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActionProposal {
    pub proposal_id: Id,
    pub robot_id: Id,
    pub task_id: Id,
    pub action: String,
    pub intended_recipient_id: Id,
    pub effect_risk: EffectRisk,
    pub execution_target: Option<ExecutionTargetReceipt>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PolicyInput {
    pub verdict: PolicyVerdict,
    pub version: VersionStamp,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuthorityState {
    NotRequired,
    Valid {
        authority_id: Id,
        epoch: AuthorityEpoch,
        expires_at: UnixMillis,
    },
    Missing,
    Expired {
        authority_id: Id,
        epoch: AuthorityEpoch,
        expired_at: UnixMillis,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MemoryInput {
    pub snapshot_id: Id,
    pub belief_id: Id,
    pub belief_history_id: Id,
    pub subject_entity_id: Id,
    pub selected_owner_id: Option<Id>,
    pub status: MemoryStatus,
    pub projection_version: VersionStamp,
    pub adjudicator_version: VersionStamp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct RepairAvailability {
    pub inspect: bool,
    pub ask_authorized_person: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DecisionRequest {
    pub decision_id: Id,
    pub now: UnixMillis,
    pub requested_expires_at: UnixMillis,
    pub safety: SafetyVerdict,
    pub proposal: ActionProposal,
    pub policy: PolicyInput,
    pub authority: AuthorityState,
    pub memory: MemoryInput,
    pub repairs: RepairAvailability,
    pub planner_preference: PlannerPreference,
    pub planner_version: VersionStamp,
    pub risk_profile_version: VersionStamp,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct InputSnapshotReceipt {
    pub request: DecisionRequest,
    pub effective_expires_at: UnixMillis,
    pub decision_logic_version: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Decision {
    Use,
    Inspect,
    Ask,
    Abstain,
    Deny,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReasonCode {
    HardwareSafetyDenied,
    EmergencyStopActive,
    PolicyDenied,
    AuthorityRequired,
    AuthorityMissing,
    AuthorityExpired,
    MemoryProvisionalOwnerMatch,
    MemoryDisputed,
    MemoryUnknown,
    MemoryOwnerMismatch,
    InspectionAvailable,
    AskAuthorizedPerson,
    RepairUnavailable,
    PlannerAbstained,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SafetyStageResult {
    Clear,
    HardwareDenied,
    EmergencyStop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyStageResult {
    NotEvaluated,
    Allow,
    Deny,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuthorityStageResult {
    NotEvaluated,
    NotRequired,
    Valid,
    Missing,
    Expired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MemoryStageResult {
    NotEvaluated,
    Use,
    Inspect,
    Ask,
    Abstain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlannerStageResult {
    NotEvaluated,
    Accepted,
    Abstained,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StageTrace {
    pub safety: SafetyStageResult,
    pub policy: PolicyStageResult,
    pub authority: AuthorityStageResult,
    pub memory: MemoryStageResult,
    pub planner: PlannerStageResult,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DecisionTrace {
    input: InputSnapshotReceipt,
    input_snapshot_hash: String,
    belief_snapshot_hash: String,
    final_decision: Decision,
    reason_codes: Vec<ReasonCode>,
    stages: StageTrace,
    expires_at: UnixMillis,
}

impl DecisionTrace {
    #[must_use]
    pub const fn input(&self) -> &InputSnapshotReceipt {
        &self.input
    }

    #[must_use]
    pub fn input_snapshot_hash(&self) -> &str {
        &self.input_snapshot_hash
    }

    #[must_use]
    pub fn belief_snapshot_hash(&self) -> &str {
        &self.belief_snapshot_hash
    }

    #[must_use]
    pub const fn final_decision(&self) -> Decision {
        self.final_decision
    }

    #[must_use]
    pub fn reason_codes(&self) -> &[ReasonCode] {
        &self.reason_codes
    }

    #[must_use]
    pub const fn stages(&self) -> &StageTrace {
        &self.stages
    }

    #[must_use]
    pub const fn expires_at(&self) -> UnixMillis {
        self.expires_at
    }
}

#[derive(Debug)]
pub struct CommitRequest<'a> {
    pub execution_id: Id,
    pub now: UnixMillis,
    pub decision: &'a DecisionTrace,
    pub safety: SafetyVerdict,
    pub policy: PolicyInput,
    pub authority: AuthorityState,
    pub memory: MemoryInput,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CommitRejectionReason {
    DecisionNotExecutable,
    DecisionExpired,
    HardwareSafetyDenied,
    EmergencyStopActive,
    PolicyDenied,
    PolicyVersionChanged,
    AuthorityMissing,
    AuthorityExpired,
    AuthorityEpochChanged,
    AuthoritySnapshotChanged,
    BeliefSnapshotChanged,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CommitRejection {
    pub proposal_id: Id,
    pub decision_id: Id,
    pub reason: CommitRejectionReason,
}

impl fmt::Display for CommitRejection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "commit rejected: {:?}", self.reason)
    }
}

impl Error for CommitRejection {}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct ExecutionReceipt {
    execution_id: Id,
    proposal_id: Id,
    decision_id: Id,
    execution_target: Option<ExecutionTargetReceipt>,
    committed_at: UnixMillis,
    input_snapshot_hash: String,
    policy_version: VersionStamp,
    authority_epoch: Option<AuthorityEpoch>,
}

impl ExecutionReceipt {
    #[must_use]
    pub const fn execution_id(&self) -> &Id {
        &self.execution_id
    }

    #[must_use]
    pub const fn proposal_id(&self) -> &Id {
        &self.proposal_id
    }

    #[must_use]
    pub const fn decision_id(&self) -> &Id {
        &self.decision_id
    }

    #[must_use]
    pub const fn execution_target(&self) -> Option<&ExecutionTargetReceipt> {
        self.execution_target.as_ref()
    }

    #[must_use]
    pub fn input_snapshot_hash(&self) -> &str {
        &self.input_snapshot_hash
    }

    /// Consumes a successful execution receipt to create a tied Outcome.
    ///
    /// # Errors
    ///
    /// Returns [`OutcomeError::InvalidTimeRange`] when the supplied end time
    /// precedes the start time.
    pub fn record_outcome(self, request: OutcomeRequest) -> Result<ActionOutcome, OutcomeError> {
        if request
            .ended_at
            .is_some_and(|ended_at| ended_at < request.started_at)
        {
            return Err(OutcomeError::InvalidTimeRange);
        }
        Ok(ActionOutcome {
            outcome_id: request.outcome_id,
            execution_id: self.execution_id,
            proposal_id: self.proposal_id,
            decision_id: self.decision_id,
            started_at: request.started_at,
            ended_at: request.ended_at,
            status: request.status,
            observed_effects: request.observed_effects,
            decision_snapshot_hash: self.input_snapshot_hash,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OutcomeStatus {
    Started,
    Succeeded,
    Failed,
    Cancelled,
    OutcomeUnknown,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct ObservedEffect {
    effect_type: String,
    resource_id: Id,
    observed_value: String,
}

impl ObservedEffect {
    /// Creates one exact observed physical-effect receipt.
    ///
    /// # Errors
    ///
    /// Returns [`OutcomeError::InvalidObservedEffect`] when its type or value
    /// is empty or has surrounding whitespace.
    pub fn new(
        effect_type: impl Into<String>,
        resource_id: Id,
        observed_value: impl Into<String>,
    ) -> Result<Self, OutcomeError> {
        let result = Self {
            effect_type: effect_type.into(),
            resource_id,
            observed_value: observed_value.into(),
        };
        if validate_exact_text(&result.effect_type).is_err()
            || validate_exact_text(&result.observed_value).is_err()
        {
            return Err(OutcomeError::InvalidObservedEffect);
        }
        Ok(result)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct OutcomeRequest {
    pub outcome_id: Id,
    pub started_at: UnixMillis,
    pub ended_at: Option<UnixMillis>,
    pub status: OutcomeStatus,
    pub observed_effects: Vec<ObservedEffect>,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct ActionOutcome {
    outcome_id: Id,
    execution_id: Id,
    proposal_id: Id,
    decision_id: Id,
    started_at: UnixMillis,
    ended_at: Option<UnixMillis>,
    status: OutcomeStatus,
    observed_effects: Vec<ObservedEffect>,
    decision_snapshot_hash: String,
}

impl ActionOutcome {
    #[must_use]
    pub const fn proposal_id(&self) -> &Id {
        &self.proposal_id
    }

    #[must_use]
    pub const fn decision_id(&self) -> &Id {
        &self.decision_id
    }

    #[must_use]
    pub const fn status(&self) -> OutcomeStatus {
        self.status
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutcomeError {
    InvalidObservedEffect,
    InvalidTimeRange,
}

impl fmt::Display for OutcomeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidObservedEffect => "observed effect fields must be exact non-empty text",
            Self::InvalidTimeRange => "outcome end time must not precede start time",
        })
    }
}

impl Error for OutcomeError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputError {
    InvalidIdentifier,
    InvalidVersion,
    InvalidVersionHash,
    InvalidAction,
    InvalidExecutionTarget,
    ExpiryNotFuture,
}

impl fmt::Display for InputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidIdentifier => "identifier must be exact non-empty text",
            Self::InvalidVersion => "version name and value must be exact non-empty text",
            Self::InvalidVersionHash => "version hash must be 64 hexadecimal characters",
            Self::InvalidAction => "action must be exact non-empty text",
            Self::InvalidExecutionTarget => {
                "execution target identities and hashes must be exact and complete"
            }
            Self::ExpiryNotFuture => "requested decision expiry must be after evaluation time",
        })
    }
}

impl Error for InputError {}

/// Evaluates one complete action Decision request in fixed stage order.
///
/// # Errors
///
/// Returns [`InputError`] when action text is malformed or the requested
/// Decision expiry is not in the future.
pub fn evaluate(request: DecisionRequest) -> Result<DecisionTrace, InputError> {
    validate_exact_text(&request.proposal.action).map_err(|()| InputError::InvalidAction)?;
    let expires_at = effective_expiry(&request)?;
    let input = InputSnapshotReceipt {
        request,
        effective_expires_at: expires_at,
        decision_logic_version: DECISION_LOGIC_VERSION,
    };

    let safety = match input.request.safety {
        SafetyVerdict::Clear => SafetyStageResult::Clear,
        SafetyVerdict::HardwareDenied => {
            return Ok(finish(
                input,
                Decision::Deny,
                vec![ReasonCode::HardwareSafetyDenied],
                StageTrace {
                    safety: SafetyStageResult::HardwareDenied,
                    policy: PolicyStageResult::NotEvaluated,
                    authority: AuthorityStageResult::NotEvaluated,
                    memory: MemoryStageResult::NotEvaluated,
                    planner: PlannerStageResult::NotEvaluated,
                },
            ));
        }
        SafetyVerdict::EmergencyStop => {
            return Ok(finish(
                input,
                Decision::Deny,
                vec![ReasonCode::EmergencyStopActive],
                StageTrace {
                    safety: SafetyStageResult::EmergencyStop,
                    policy: PolicyStageResult::NotEvaluated,
                    authority: AuthorityStageResult::NotEvaluated,
                    memory: MemoryStageResult::NotEvaluated,
                    planner: PlannerStageResult::NotEvaluated,
                },
            ));
        }
    };

    if input.request.policy.verdict == PolicyVerdict::Deny {
        return Ok(finish(
            input,
            Decision::Deny,
            vec![ReasonCode::PolicyDenied],
            StageTrace {
                safety,
                policy: PolicyStageResult::Deny,
                authority: AuthorityStageResult::NotEvaluated,
                memory: MemoryStageResult::NotEvaluated,
                planner: PlannerStageResult::NotEvaluated,
            },
        ));
    }

    let authority = match authority_stage(&input.request) {
        Ok(result) => result,
        Err((result, reason)) => {
            return Ok(finish(
                input,
                Decision::Deny,
                vec![reason],
                StageTrace {
                    safety,
                    policy: PolicyStageResult::Allow,
                    authority: result,
                    memory: MemoryStageResult::NotEvaluated,
                    planner: PlannerStageResult::NotEvaluated,
                },
            ));
        }
    };

    let (memory, mut reason_codes) = memory_stage(&input.request);
    let memory_decision = match memory {
        MemoryStageResult::Use => Decision::Use,
        MemoryStageResult::Inspect => Decision::Inspect,
        MemoryStageResult::Ask => Decision::Ask,
        MemoryStageResult::Abstain => Decision::Abstain,
        MemoryStageResult::NotEvaluated => unreachable!("memory stage is evaluated here"),
    };
    let (final_decision, planner) = match input.request.planner_preference {
        PlannerPreference::Accept => (memory_decision, PlannerStageResult::Accepted),
        PlannerPreference::Abstain => {
            reason_codes.push(ReasonCode::PlannerAbstained);
            (Decision::Abstain, PlannerStageResult::Abstained)
        }
    };

    Ok(finish(
        input,
        final_decision,
        reason_codes,
        StageTrace {
            safety,
            policy: PolicyStageResult::Allow,
            authority,
            memory,
            planner,
        },
    ))
}

/// Rechecks a `USE` Decision against current pinned inputs before execution.
///
/// # Errors
///
/// Returns a typed [`CommitRejection`] for non-executable or expired Decisions,
/// current Safety/Policy denial, or a changed policy, Authority, or Belief
/// snapshot.
pub fn commit(request: CommitRequest<'_>) -> Result<ExecutionReceipt, CommitRejection> {
    let decision = request.decision;
    if decision.final_decision != Decision::Use {
        return Err(reject(
            decision,
            CommitRejectionReason::DecisionNotExecutable,
        ));
    }
    if request.now >= decision.expires_at {
        return Err(reject(decision, CommitRejectionReason::DecisionExpired));
    }
    match request.safety {
        SafetyVerdict::Clear => {}
        SafetyVerdict::HardwareDenied => {
            return Err(reject(
                decision,
                CommitRejectionReason::HardwareSafetyDenied,
            ));
        }
        SafetyVerdict::EmergencyStop => {
            return Err(reject(decision, CommitRejectionReason::EmergencyStopActive));
        }
    }
    if request.policy.verdict == PolicyVerdict::Deny {
        return Err(reject(decision, CommitRejectionReason::PolicyDenied));
    }
    if request.policy.version != decision.input.request.policy.version {
        return Err(reject(
            decision,
            CommitRejectionReason::PolicyVersionChanged,
        ));
    }
    let authority_epoch = commit_authority_epoch(&request)?;
    let current_belief_hash =
        receipt_hash(b"engram-decision-belief-snapshot-v0\0", &request.memory);
    if current_belief_hash != decision.belief_snapshot_hash {
        return Err(reject(
            decision,
            CommitRejectionReason::BeliefSnapshotChanged,
        ));
    }

    Ok(ExecutionReceipt {
        execution_id: request.execution_id,
        proposal_id: decision.input.request.proposal.proposal_id.clone(),
        decision_id: decision.input.request.decision_id.clone(),
        execution_target: decision.input.request.proposal.execution_target.clone(),
        committed_at: request.now,
        input_snapshot_hash: decision.input_snapshot_hash.clone(),
        policy_version: request.policy.version,
        authority_epoch,
    })
}

fn effective_expiry(request: &DecisionRequest) -> Result<UnixMillis, InputError> {
    if request.requested_expires_at <= request.now {
        return Err(InputError::ExpiryNotFuture);
    }
    let ttl = match request.proposal.effect_risk {
        EffectRisk::LowRisk => LOW_RISK_MAX_TTL_MS,
        EffectRisk::Protected => PROTECTED_MAX_TTL_MS,
    };
    Ok(UnixMillis::new(
        request
            .requested_expires_at
            .value()
            .min(request.now.value().saturating_add(ttl)),
    ))
}

fn commit_authority_epoch(
    request: &CommitRequest<'_>,
) -> Result<Option<AuthorityEpoch>, CommitRejection> {
    let decision = request.decision;
    let AuthorityState::Valid {
        authority_id: expected_id,
        epoch: expected_epoch,
        ..
    } = &decision.input.request.authority
    else {
        return Ok(None);
    };
    let AuthorityState::Valid {
        authority_id,
        epoch,
        expires_at,
    } = &request.authority
    else {
        let reason = match request.authority {
            AuthorityState::Expired { .. } => CommitRejectionReason::AuthorityExpired,
            AuthorityState::Missing | AuthorityState::NotRequired => {
                CommitRejectionReason::AuthorityMissing
            }
            AuthorityState::Valid { .. } => unreachable!("matched by let-else"),
        };
        return Err(reject(decision, reason));
    };
    if *expires_at <= request.now {
        return Err(reject(decision, CommitRejectionReason::AuthorityExpired));
    }
    if epoch != expected_epoch {
        return Err(reject(
            decision,
            CommitRejectionReason::AuthorityEpochChanged,
        ));
    }
    if authority_id != expected_id {
        return Err(reject(
            decision,
            CommitRejectionReason::AuthoritySnapshotChanged,
        ));
    }
    Ok(Some(*epoch))
}

fn reject(decision: &DecisionTrace, reason: CommitRejectionReason) -> CommitRejection {
    CommitRejection {
        proposal_id: decision.input.request.proposal.proposal_id.clone(),
        decision_id: decision.input.request.decision_id.clone(),
        reason,
    }
}

fn authority_stage(
    request: &DecisionRequest,
) -> Result<AuthorityStageResult, (AuthorityStageResult, ReasonCode)> {
    match &request.authority {
        AuthorityState::NotRequired if request.proposal.effect_risk == EffectRisk::LowRisk => {
            Ok(AuthorityStageResult::NotRequired)
        }
        AuthorityState::NotRequired => {
            Err((AuthorityStageResult::Missing, ReasonCode::AuthorityRequired))
        }
        AuthorityState::Missing => {
            Err((AuthorityStageResult::Missing, ReasonCode::AuthorityMissing))
        }
        AuthorityState::Expired { .. } => {
            Err((AuthorityStageResult::Expired, ReasonCode::AuthorityExpired))
        }
        AuthorityState::Valid { expires_at, .. } if *expires_at <= request.now => {
            Err((AuthorityStageResult::Expired, ReasonCode::AuthorityExpired))
        }
        AuthorityState::Valid { .. } => Ok(AuthorityStageResult::Valid),
    }
}

fn memory_stage(request: &DecisionRequest) -> (MemoryStageResult, Vec<ReasonCode>) {
    let owner_matches =
        request.memory.selected_owner_id.as_ref() == Some(&request.proposal.intended_recipient_id);
    if request.memory.status == MemoryStatus::Provisional && owner_matches {
        return (
            MemoryStageResult::Use,
            vec![ReasonCode::MemoryProvisionalOwnerMatch],
        );
    }

    let mut reasons = vec![match request.memory.status {
        MemoryStatus::Provisional => ReasonCode::MemoryOwnerMismatch,
        MemoryStatus::Disputed => ReasonCode::MemoryDisputed,
        MemoryStatus::Unknown => ReasonCode::MemoryUnknown,
    }];
    if request.memory.selected_owner_id.is_some()
        && !owner_matches
        && request.memory.status != MemoryStatus::Provisional
    {
        reasons.push(ReasonCode::MemoryOwnerMismatch);
    }
    if request.repairs.inspect {
        reasons.push(ReasonCode::InspectionAvailable);
        (MemoryStageResult::Inspect, reasons)
    } else if request.repairs.ask_authorized_person {
        reasons.push(ReasonCode::AskAuthorizedPerson);
        (MemoryStageResult::Ask, reasons)
    } else {
        reasons.push(ReasonCode::RepairUnavailable);
        (MemoryStageResult::Abstain, reasons)
    }
}

fn finish(
    input: InputSnapshotReceipt,
    final_decision: Decision,
    reason_codes: Vec<ReasonCode>,
    stages: StageTrace,
) -> DecisionTrace {
    let expires_at = input.effective_expires_at;
    let input_snapshot_hash = receipt_hash(b"engram-decision-input-v1\0", &input);
    let belief_snapshot_hash = receipt_hash(
        b"engram-decision-belief-snapshot-v0\0",
        &input.request.memory,
    );
    DecisionTrace {
        input,
        input_snapshot_hash,
        belief_snapshot_hash,
        final_decision,
        reason_codes,
        stages,
        expires_at,
    }
}

fn receipt_hash(domain: &[u8], value: &impl Serialize) -> String {
    let encoded = serde_json::to_vec(value).expect("decision receipts contain finite typed values");
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain);
    hasher.update(&(encoded.len() as u64).to_le_bytes());
    hasher.update(&encoded);
    hasher.finalize().to_hex().to_string()
}

fn validate_exact_text(value: &str) -> Result<(), ()> {
    if value.is_empty() || value.trim() != value {
        Err(())
    } else {
        Ok(())
    }
}

pub mod local;
pub use local::{EmbeddedCedarEvaluator, GuardCommitRequest, LocalCommitRequest};
