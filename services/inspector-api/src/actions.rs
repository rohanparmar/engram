use std::error::Error;
use std::fmt;

use chrono::{DateTime, SecondsFormat, TimeZone, Utc};
use engram_decision::{
    commit, evaluate, ActionProposal, AuthorityEpoch, AuthorityStageResult, AuthorityState,
    CommitRejectionReason, CommitRequest, Decision, DecisionRequest, EffectRisk, ExecutionReceipt,
    ExecutionTargetReceipt, Id, MemoryInput, MemoryStageResult, MemoryStatus, ObservedEffect,
    OutcomeRequest, OutcomeStatus, PlannerPreference, PolicyInput, PolicyStageResult,
    PolicyVerdict, ReasonCode, RepairAvailability, SafetyVerdict, StageTrace, UnixMillis,
    VersionStamp, DECISION_LOGIC_VERSION, LOW_RISK_MAX_TTL_MS, PROTECTED_MAX_TTL_MS,
};
use engram_execution::{
    ExecuteAuthorized, ExecutionError, ProcedureEffectVerdict, ProcedureRunEvent,
    ProcedureRunProgress, ProcedureRunReceipt, ProcedureRunStatus, ProcedureRunTermination,
    ProcessLifecycleEvent, ProcessRunCommand, ProcessRunPhase,
};
use engram_skill::BoundProcedure;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::ownership::{OwnershipStore, OwnershipStoreError};
use crate::procedure_assessments::{
    ProcedureCompensationProjection, ProcedureLateEvidenceProjection, ProcedureOperatorEffect,
    ProcedureOperatorProjection, ProcedureOperatorTermination,
};
use crate::procedure_fixtures::{bind_for, PROCEDURE_ID};
use crate::procedure_runtime::{
    ProcedureRuntime, PROCESS_FIXTURE_CAPABILITY, SIMULATOR_CAPABILITY,
};

const POLICY_NAME: &str = "engram-http/starter-policy";
const POLICY_VERSION: &str = "v1";
const SIMULATED_AUTHORITY_ID: &str = "01920000-0000-7000-8000-000000001101";
const SIMULATED_AUTHORITY_EPOCH: u64 = 1;
const PLANNER_NAME: &str = "engram-http/starter-planner";
const PLANNER_VERSION: &str = "v0";
const RISK_PROFILE_NAME: &str = "engram-http/starter-risk-profile";
const RISK_PROFILE_VERSION: &str = "v0";

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ActionLoopError {
    Database,
    DecisionRejected {
        proposal_id: Uuid,
        decision_id: Uuid,
        reason: CommitRejectionReason,
    },
    IdempotencyConflict {
        idempotency_key: String,
    },
    ExecutionPending {
        execution_id: Uuid,
    },
    InvalidInput,
    InvalidStoredState,
}

impl fmt::Display for ActionLoopError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Database => "action-loop database operation failed",
            Self::DecisionRejected { .. } => "action Decision rejected at commit",
            Self::IdempotencyConflict { .. } => "procedure-run idempotency key collision",
            Self::ExecutionPending { .. } => "procedure run is reserved without a receipt",
            Self::InvalidInput => "action-loop input is invalid",
            Self::InvalidStoredState => "stored action-loop state is invalid",
        })
    }
}

impl Error for ActionLoopError {}

impl From<tokio_postgres::Error> for ActionLoopError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

impl From<OwnershipStoreError> for ActionLoopError {
    fn from(error: OwnershipStoreError) -> Self {
        match error {
            OwnershipStoreError::Database => Self::Database,
            OwnershipStoreError::InvalidStoredState | OwnershipStoreError::Projection => {
                Self::InvalidStoredState
            }
        }
    }
}

pub(crate) struct EvaluateActionInput {
    pub(crate) subject_entity_id: Uuid,
    pub(crate) intended_recipient_id: Uuid,
    pub(crate) action: String,
    pub(crate) robot_id: Option<String>,
    pub(crate) repairs: RepairAvailability,
}

pub(crate) struct CommitActionInput {
    pub(crate) proposal_id: Uuid,
    pub(crate) decision_id: Uuid,
    pub(crate) started_at: DateTime<Utc>,
    pub(crate) ended_at: Option<DateTime<Utc>>,
    pub(crate) status: OutcomeStatus,
    pub(crate) observed_effects: Vec<CommitObservedEffectInput>,
}

pub(crate) struct ExecuteProcedureInput {
    pub(crate) proposal_id: Uuid,
    pub(crate) decision_id: Uuid,
    pub(crate) robot_id: String,
    pub(crate) idempotency_key: String,
}

pub(crate) struct ReconnectProcedureInput {
    pub(crate) execution_id: Uuid,
    pub(crate) after_cursor: u64,
}

pub(crate) struct CancelProcedureInput {
    pub(crate) execution_id: Uuid,
    pub(crate) cancel_request_id: Uuid,
    pub(crate) reason: String,
}

#[derive(Clone, Serialize)]
pub(crate) struct CommitObservedEffectInput {
    pub(crate) effect_type: String,
    pub(crate) resource_id: Uuid,
    pub(crate) observed_value: String,
}

#[derive(Serialize)]
pub(crate) struct EvaluateActionResponse {
    proposal: ProposalResponse,
    decision: DecisionResponse,
}

#[derive(Serialize)]
pub(crate) struct CommitActionResponse {
    execution: ExecutionResponse,
    outcome: OutcomeResponse,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ExecuteProcedureResponse {
    capability: String,
    replayed: bool,
    #[serde(default)]
    runtime_replayed: bool,
    idempotency_key: String,
    proposal_id: Uuid,
    decision_id: Uuid,
    execution_id: Uuid,
    procedure_id: String,
    procedure_version: String,
    source_procedure_hash: String,
    robot_id: String,
    robot_manifest_version: String,
    adapter_id: String,
    adapter_version: String,
    binding_hash: String,
    status: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_present_operator_projection"
    )]
    operator_projection: Option<ProcedureOperatorProjection>,
    steps: Vec<ProcedureStepResponse>,
    outcome: ProcedureOutcomeResponse,
}

fn deserialize_present_operator_projection<'de, D>(
    deserializer: D,
) -> Result<Option<ProcedureOperatorProjection>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<ProcedureOperatorProjection>::deserialize(deserializer)?
        .map(Some)
        .ok_or_else(|| serde::de::Error::custom("operator_projection cannot be null"))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ProcedureSessionResponse {
    execution_id: Uuid,
    state: ProcedureSessionStateResponse,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct ProcedureProgressResponse {
    source: &'static str,
    provisional: bool,
    version: String,
    items: Vec<ProcedureRunEvent>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
enum ProcedureSessionStateResponse {
    Running {
        cursor: String,
        progress: ProcedureProgressResponse,
    },
    CancelRequested {
        cursor: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        cancel_request_id: Option<Uuid>,
        progress: ProcedureProgressResponse,
    },
    ReconciliationRequired {
        cursor: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        cancel_request_id: Option<Uuid>,
    },
    Terminal {
        cursor: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        cancel_request_id: Option<Uuid>,
        receipt: Box<ExecuteProcedureResponse>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct ProcedureStepResponse {
    sequence: u32,
    slot: String,
    skill_id: String,
    skill_version: String,
    status: String,
    expected_effect: String,
    observed_effects: Vec<String>,
    checkpoint: Option<String>,
    recovery: Option<ProcedureRecoveryResponse>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct ProcedureRecoveryResponse {
    failure_code: String,
    action: String,
    attempt: u32,
    bounded: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct ProcedureOutcomeResponse {
    outcome_id: Uuid,
    status: String,
    started_at: String,
    ended_at: String,
    observed_effects: Vec<String>,
    #[serde(default)]
    evidence_refs: Vec<String>,
}

#[derive(Serialize)]
struct ExecutionResponse {
    execution_id: Uuid,
    proposal_id: Uuid,
    decision_id: Uuid,
    committed_at: String,
    input_snapshot_hash: String,
}

#[derive(Serialize)]
struct OutcomeResponse {
    outcome_id: Uuid,
    status: OutcomeStatus,
    started_at: String,
    ended_at: Option<String>,
    observed_effects: Vec<CommitObservedEffectInput>,
}

#[derive(Serialize)]
struct ProposalResponse {
    proposal_id: Uuid,
    subject_entity_id: Uuid,
    intended_recipient_id: Uuid,
    action: String,
    execution_target: Option<ExecutionTargetReceipt>,
    created_at: String,
}

#[derive(Serialize)]
struct DecisionResponse {
    decision_id: Uuid,
    final_decision: Decision,
    reason_codes: Vec<ReasonCode>,
    expires_at: String,
    stages: StageTrace,
    input_snapshot_hash: String,
    policy_version: VersionStamp,
    authority_epoch: String,
    belief: BeliefResponse,
}

#[derive(Serialize)]
struct BeliefResponse {
    belief_id: Uuid,
    belief_history_id: Uuid,
    claim_ids: Vec<Uuid>,
    selected_owner: Option<Uuid>,
    status: String,
    projection_version: String,
    adjudicator_version: String,
}

struct PersistedMemory {
    belief_id: Uuid,
    belief_history_id: Uuid,
    subject_entity_id: Uuid,
    claim_ids: Vec<Uuid>,
    selected_owner_id: Option<Uuid>,
    status: MemoryStatus,
    status_text: String,
    probability: f64,
    projection_version: String,
    adjudicator_version: String,
}

struct StarterPolicy {
    effect_risk: EffectRisk,
    verdict: PolicyVerdict,
    authority: AuthorityState,
    risk_group: &'static str,
}

struct StoredEvaluation {
    proposal_id: Uuid,
    decision_id: Uuid,
    robot_id: Uuid,
    task_id: Uuid,
    action: String,
    execution_target: Option<ExecutionTargetReceipt>,
    subject_entity_id: Uuid,
    intended_recipient_id: Uuid,
    repairs: RepairAvailability,
    risk_group: String,
    policy_result: String,
    final_decision: String,
    authority_epoch: String,
    policy_version_text: String,
    decided_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    input_snapshot_hash: String,
    belief_snapshot_hash: String,
    policy_version: VersionStamp,
    planner_version: VersionStamp,
    risk_profile_version: VersionStamp,
    projection_version: VersionStamp,
    adjudicator_version: VersionStamp,
    memory: PersistedMemory,
}

struct StoredProcedureReservation {
    execution_id: Uuid,
    proposal_id: Uuid,
    proposal_actor_id: Uuid,
    decision_id: Uuid,
    idempotency_key: String,
    semantic_request_hash: Vec<u8>,
    decision_input_snapshot_hash: String,
    procedure_id: String,
    procedure_version: String,
    source_procedure_hash: String,
    target_binding_hash: String,
    robot_id: String,
    robot_manifest_version: String,
    adapter_id: String,
    adapter_version: String,
    committed_at: DateTime<Utc>,
    runtime_receipt: Option<Value>,
    response_receipt: Option<Value>,
    cancel_request_id: Option<Uuid>,
    cancel_requested_by: Option<Uuid>,
    cancel_reason: Option<String>,
}

struct PreparedExistingProcedure {
    input: ExecuteProcedureInput,
    bound: BoundProcedure,
    stored: StoredEvaluation,
    execution: ExecutionReceipt,
    request_hash: Vec<u8>,
    lock_keys: Vec<String>,
    committed_at: DateTime<Utc>,
    cancel_request_id: Option<Uuid>,
    cancel_reason: Option<String>,
}

struct FinalizedProcedure {
    response: ExecuteProcedureResponse,
    cancel_request_id: Option<Uuid>,
}

enum ExistingProcedure {
    Terminal {
        response: ProcedureSessionResponse,
        runtime_cursor: u64,
    },
    Active(Box<PreparedExistingProcedure>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum ExistingRuntimeInvocation {
    Observe,
    RequestCancel {
        cancel_request_id: Uuid,
        reason: String,
    },
}

fn existing_runtime_invocation(
    cancel_request_id: Option<Uuid>,
    cancel_reason: Option<&str>,
) -> Result<ExistingRuntimeInvocation, ActionLoopError> {
    match (cancel_request_id, cancel_reason) {
        (Some(cancel_request_id), Some(reason)) => Ok(ExistingRuntimeInvocation::RequestCancel {
            cancel_request_id,
            reason: reason.to_owned(),
        }),
        (None, None) => Ok(ExistingRuntimeInvocation::Observe),
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype transaction kept local until its formal task"
)]
pub(crate) async fn evaluate_action(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: EvaluateActionInput,
) -> Result<Option<EvaluateActionResponse>, ActionLoopError> {
    let mut client = store.connect().await?;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await?;
    store.scope_transaction(&transaction).await?;
    ensure_robot_actor(&transaction, store).await?;

    let Some(memory) = load_current_memory(&transaction, store, input.subject_entity_id).await?
    else {
        return Ok(None);
    };
    let identity_row = transaction
        .query_one(
            "SELECT
                uuidv7() AS proposal_id,
                uuidv7() AS decision_id,
                uuidv7() AS task_id,
                date_trunc('milliseconds', clock_timestamp()) AS evaluated_at",
            &[],
        )
        .await?;
    let proposal_id: Uuid = identity_row.get("proposal_id");
    let decision_id: Uuid = identity_row.get("decision_id");
    let task_id: Uuid = identity_row.get("task_id");
    let evaluated_at: DateTime<Utc> = identity_row.get("evaluated_at");
    let evaluated_at_ms = unix_millis(evaluated_at)?;
    let execution_target = execution_target_for_action(
        &input.action,
        input.robot_id.as_deref(),
        Some(procedure_runtime),
    )?;
    let policy_plan = starter_policy(&input.action, evaluated_at_ms)?;
    let authority_epoch = authority_epoch_text(&policy_plan.authority);
    let decision_ttl = match policy_plan.effect_risk {
        EffectRisk::LowRisk => LOW_RISK_MAX_TTL_MS,
        EffectRisk::Protected => PROTECTED_MAX_TTL_MS,
    };
    let policy_version = artifact_version(POLICY_NAME, POLICY_VERSION)?;
    let planner_version = artifact_version(PLANNER_NAME, PLANNER_VERSION)?;
    let risk_profile_version = artifact_version(RISK_PROFILE_NAME, RISK_PROFILE_VERSION)?;
    let projection_version = artifact_version(
        "engram-state/ownership-projector",
        &memory.projection_version,
    )?;
    let adjudicator_version = artifact_version(
        "engram-state/ownership-adjudicator",
        &memory.adjudicator_version,
    )?;
    let request = DecisionRequest {
        decision_id: decision_id_value(decision_id)?,
        now: UnixMillis::new(evaluated_at_ms),
        requested_expires_at: UnixMillis::new(
            evaluated_at_ms
                .checked_add(decision_ttl)
                .ok_or(ActionLoopError::InvalidStoredState)?,
        ),
        safety: SafetyVerdict::Clear,
        proposal: ActionProposal {
            proposal_id: decision_id_value(proposal_id)?,
            robot_id: decision_id_value(store.context().actor_id)?,
            task_id: decision_id_value(task_id)?,
            action: input.action.clone(),
            intended_recipient_id: decision_id_value(input.intended_recipient_id)?,
            effect_risk: policy_plan.effect_risk,
            execution_target: execution_target.clone(),
        },
        policy: PolicyInput {
            verdict: policy_plan.verdict,
            version: policy_version.clone(),
        },
        authority: policy_plan.authority.clone(),
        memory: MemoryInput {
            snapshot_id: decision_id_value(memory.belief_history_id)?,
            belief_id: decision_id_value(memory.belief_id)?,
            belief_history_id: decision_id_value(memory.belief_history_id)?,
            subject_entity_id: decision_id_value(memory.subject_entity_id)?,
            selected_owner_id: memory
                .selected_owner_id
                .map(decision_id_value)
                .transpose()?,
            status: memory.status,
            projection_version: projection_version.clone(),
            adjudicator_version: adjudicator_version.clone(),
        },
        repairs: input.repairs,
        planner_preference: PlannerPreference::Accept,
        planner_version: planner_version.clone(),
        risk_profile_version: risk_profile_version.clone(),
    };
    let trace = evaluate(request).map_err(|_| ActionLoopError::InvalidInput)?;
    let expires_at = datetime_from_millis(trace.expires_at().value())?;

    persist_evaluation(
        &transaction,
        store,
        &input,
        &memory,
        proposal_id,
        decision_id,
        task_id,
        evaluated_at,
        expires_at,
        policy_plan.risk_group,
        &authority_epoch,
        execution_target.as_ref(),
        &policy_version,
        &planner_version,
        &risk_profile_version,
        &projection_version,
        &adjudicator_version,
        &trace,
    )
    .await?;

    let response = EvaluateActionResponse {
        proposal: ProposalResponse {
            proposal_id,
            subject_entity_id: input.subject_entity_id,
            intended_recipient_id: input.intended_recipient_id,
            action: input.action,
            execution_target,
            created_at: format_time(evaluated_at),
        },
        decision: DecisionResponse {
            decision_id,
            final_decision: trace.final_decision(),
            reason_codes: trace.reason_codes().to_vec(),
            expires_at: format_time(expires_at),
            stages: trace.stages().clone(),
            input_snapshot_hash: trace.input_snapshot_hash().to_owned(),
            policy_version,
            authority_epoch,
            belief: BeliefResponse {
                belief_id: memory.belief_id,
                belief_history_id: memory.belief_history_id,
                claim_ids: memory.claim_ids,
                selected_owner: memory.selected_owner_id,
                status: memory.status_text,
                projection_version: memory.projection_version,
                adjudicator_version: memory.adjudicator_version,
            },
        },
    };
    transaction.commit().await?;
    Ok(Some(response))
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype transaction kept local until its formal task"
)]
pub(crate) async fn commit_action(
    store: &OwnershipStore,
    input: CommitActionInput,
) -> Result<Option<CommitActionResponse>, ActionLoopError> {
    let mut client = store.connect().await?;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await?;
    store.scope_transaction(&transaction).await?;
    ensure_robot_actor(&transaction, store).await?;

    let Some(stored) =
        load_stored_evaluation(&transaction, store, input.proposal_id, input.decision_id).await?
    else {
        return Ok(None);
    };
    if stored.execution_target.is_some() {
        return Err(ActionLoopError::InvalidInput);
    }
    let original_trace = reconstruct_trace(&stored, None)?;
    let current_memory = load_current_memory(&transaction, store, stored.subject_entity_id)
        .await?
        .ok_or(ActionLoopError::DecisionRejected {
            proposal_id: stored.proposal_id,
            decision_id: stored.decision_id,
            reason: CommitRejectionReason::BeliefSnapshotChanged,
        })?;
    let identity_row = transaction
        .query_one(
            "SELECT
                uuidv7() AS execution_id,
                uuidv7() AS outcome_id,
                date_trunc('milliseconds', clock_timestamp()) AS committed_at",
            &[],
        )
        .await?;
    let execution_id: Uuid = identity_row.get("execution_id");
    let outcome_id: Uuid = identity_row.get("outcome_id");
    let committed_at: DateTime<Utc> = identity_row.get("committed_at");
    let current_policy_plan = starter_policy(&stored.action, unix_millis(committed_at)?)?;
    let current_policy = PolicyInput {
        verdict: current_policy_plan.verdict,
        version: artifact_version(POLICY_NAME, POLICY_VERSION)?,
    };
    let current_memory_input = decision_memory(&current_memory)?;
    let execution = commit(CommitRequest {
        execution_id: decision_id_value(execution_id)?,
        now: UnixMillis::new(unix_millis(committed_at)?),
        decision: &original_trace,
        safety: SafetyVerdict::Clear,
        policy: current_policy,
        authority: current_policy_plan.authority,
        memory: current_memory_input,
    })
    .map_err(|rejection| ActionLoopError::DecisionRejected {
        proposal_id: stored.proposal_id,
        decision_id: stored.decision_id,
        reason: rejection.reason,
    })?;
    let input_snapshot_hash = execution.input_snapshot_hash().to_owned();
    let observed_effects = input
        .observed_effects
        .iter()
        .map(|effect| {
            ObservedEffect::new(
                effect.effect_type.clone(),
                decision_id_value(effect.resource_id)?,
                effect.observed_value.clone(),
            )
            .map_err(|_| ActionLoopError::InvalidInput)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let outcome = execution
        .record_outcome(OutcomeRequest {
            outcome_id: decision_id_value(outcome_id)?,
            started_at: UnixMillis::new(unix_millis(input.started_at)?),
            ended_at: input
                .ended_at
                .map(unix_millis)
                .transpose()?
                .map(UnixMillis::new),
            status: input.status,
            observed_effects,
        })
        .map_err(|_| ActionLoopError::InvalidInput)?;
    if outcome.proposal_id().as_str() != stored.proposal_id.to_string()
        || outcome.decision_id().as_str() != stored.decision_id.to_string()
        || outcome.status() != input.status
    {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let observed_effects_json = serde_json::to_value(&input.observed_effects)
        .map_err(|_| ActionLoopError::InvalidStoredState)?;
    let outcome_status = enum_name(&input.status)?;
    transaction
        .execute(
            "INSERT INTO engram.action_outcomes (
                 action_outcome_id, tenant_id, site_id, action_proposal_id,
                 decision_id, started_at, ended_at, status, observed_effects,
                 purpose_scope
             ) VALUES (
                 $1, $2, $3, $4, $5, $6, $7,
                 $8::text::engram.action_outcome_status, $9, ARRAY[$10::text]
             )",
            &[
                &outcome_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &stored.proposal_id,
                &stored.decision_id,
                &input.started_at,
                &input.ended_at,
                &outcome_status,
                &observed_effects_json,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    let response = CommitActionResponse {
        execution: ExecutionResponse {
            execution_id,
            proposal_id: stored.proposal_id,
            decision_id: stored.decision_id,
            committed_at: format_time(committed_at),
            input_snapshot_hash,
        },
        outcome: OutcomeResponse {
            outcome_id,
            status: input.status,
            started_at: format_time(input.started_at),
            ended_at: input.ended_at.map(format_time),
            observed_effects: input.observed_effects,
        },
    };
    transaction.commit().await?;
    Ok(Some(response))
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype procedure state machine kept local until its formal task"
)]
pub(crate) async fn execute_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: ExecuteProcedureInput,
) -> Result<Option<ExecuteProcedureResponse>, ActionLoopError> {
    if !valid_idempotency_key(&input.idempotency_key)
        || !matches!(input.robot_id.as_str(), "robot_a" | "robot_b")
    {
        return Err(ActionLoopError::InvalidInput);
    }
    let bound = bind_for(&input.robot_id).map_err(|_| ActionLoopError::InvalidStoredState)?;
    let execution_target = execution_target_for_bound(&bound, procedure_runtime)?;
    let request_hash = procedure_request_hash(&input, &bound, procedure_runtime);
    let lock_keys = procedure_lock_keys(store, &input);

    let mut client = store.connect().await?;
    let transaction = client.transaction().await?;
    store.scope_transaction(&transaction).await?;
    ensure_robot_actor(&transaction, store).await?;
    acquire_procedure_locks(&transaction, &lock_keys).await?;

    if let Some(existing) =
        load_procedure_reservation(&transaction, store, &input.idempotency_key).await?
    {
        if !procedure_actor_is_current(existing.proposal_actor_id, store.context().actor_id) {
            return Ok(None);
        }
        if existing.semantic_request_hash != request_hash {
            return Err(ActionLoopError::IdempotencyConflict {
                idempotency_key: input.idempotency_key,
            });
        }
        validate_procedure_reservation(
            &existing,
            &input,
            &bound,
            procedure_runtime,
            &request_hash,
            store.context().actor_id,
        )?;
        if let Some(receipt) = existing.response_receipt.clone() {
            let mut response = serde_json::from_value::<ExecuteProcedureResponse>(receipt)
                .map_err(|_| ActionLoopError::InvalidStoredState)?;
            validate_stored_operator_projection_shape(
                &response,
                &bound,
                existing.cancel_request_id,
            )?;
            stored_procedure_runtime_cursor(&response, existing.runtime_receipt.as_ref())?;
            validate_stored_cancellation_evidence(
                &response,
                existing.runtime_receipt.as_ref(),
                existing.cancel_request_id,
            )?;
            validate_stored_cancel_actor(
                existing.cancel_request_id,
                existing.cancel_requested_by,
                existing.cancel_reason.as_deref(),
                store.context().actor_id,
            )?;
            response.replayed = true;
            transaction.commit().await?;
            return Ok(Some(response));
        }
        if !procedure_runtime.supports_durable_reconciliation() {
            let execution_id = existing.execution_id;
            transaction.commit().await?;
            return Err(ActionLoopError::ExecutionPending { execution_id });
        }
        let stored = load_stored_evaluation(
            &transaction,
            store,
            existing.proposal_id,
            existing.decision_id,
        )
        .await?
        .ok_or(ActionLoopError::InvalidStoredState)?;
        let original_trace = reconstruct_trace(&stored, Some(procedure_runtime))?;
        let execution = commit_procedure_execution(
            &stored,
            &original_trace,
            existing.execution_id,
            existing.committed_at,
            stored.policy_version.clone(),
            decision_memory_with_versions(
                &stored.memory,
                stored.projection_version.clone(),
                stored.adjudicator_version.clone(),
            )?,
        )
        .map_err(|error| match error {
            ActionLoopError::DecisionRejected { .. } => ActionLoopError::InvalidStoredState,
            other => other,
        })?;
        validate_rehydrated_execution(&execution, &existing, &execution_target)?;
        validate_stored_cancel_actor(
            existing.cancel_request_id,
            existing.cancel_requested_by,
            existing.cancel_reason.as_deref(),
            store.context().actor_id,
        )?;
        let invocation = existing_runtime_invocation(
            existing.cancel_request_id,
            existing.cancel_reason.as_deref(),
        )?;
        let committed_at = existing.committed_at;
        transaction.commit().await?;
        return execute_and_finalize_procedure(
            store,
            procedure_runtime,
            &input,
            &bound,
            &stored,
            execution,
            invocation,
            committed_at,
            &request_hash,
            &lock_keys,
        )
        .await
        .map(Some);
    }
    if let Some(proposal_actor_id) =
        procedure_execution_actor(&transaction, store, input.proposal_id, input.decision_id).await?
    {
        if !procedure_actor_is_current(proposal_actor_id, store.context().actor_id) {
            return Ok(None);
        }
        return Err(ActionLoopError::IdempotencyConflict {
            idempotency_key: input.idempotency_key,
        });
    }

    let Some(stored) =
        load_stored_evaluation(&transaction, store, input.proposal_id, input.decision_id).await?
    else {
        return Ok(None);
    };
    if !procedure_actor_is_current(stored.robot_id, store.context().actor_id) {
        return Ok(None);
    }
    if stored.action != PROCEDURE_ID
        || stored.execution_target.as_ref() != Some(&execution_target)
        || execution_target.robot_id() != input.robot_id
    {
        return Err(ActionLoopError::InvalidInput);
    }
    let original_trace = reconstruct_trace(&stored, Some(procedure_runtime))?;
    let current_memory = load_current_memory(&transaction, store, stored.subject_entity_id)
        .await?
        .ok_or(ActionLoopError::DecisionRejected {
            proposal_id: stored.proposal_id,
            decision_id: stored.decision_id,
            reason: CommitRejectionReason::BeliefSnapshotChanged,
        })?;
    let identity_row = transaction
        .query_one(
            "SELECT
                uuidv7() AS execution_id,
                date_trunc('milliseconds', clock_timestamp()) AS committed_at",
            &[],
        )
        .await?;
    let execution_id: Uuid = identity_row.get("execution_id");
    let committed_at: DateTime<Utc> = identity_row.get("committed_at");
    let execution = commit_procedure_execution(
        &stored,
        &original_trace,
        execution_id,
        committed_at,
        artifact_version(POLICY_NAME, POLICY_VERSION)?,
        decision_memory(&current_memory)?,
    )?;
    if execution.execution_id().as_str() != execution_id.to_string()
        || execution.proposal_id().as_str() != stored.proposal_id.to_string()
        || execution.decision_id().as_str() != stored.decision_id.to_string()
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let decision_input_snapshot_hash = execution.input_snapshot_hash().to_owned();
    let dispatch_lock_key = procedure_dispatch_lock_key(
        store.context().tenant_id,
        store.context().site_id,
        execution_id,
    );
    transaction
        .execute(
            "INSERT INTO engram.procedure_run_reservations (
                 execution_id, tenant_id, site_id, action_proposal_id, decision_id,
                 idempotency_key, semantic_request_hash, decision_input_snapshot_hash,
                 procedure_id, procedure_version, source_procedure_hash,
                 target_binding_hash, robot_id, robot_manifest_version,
                 adapter_id, adapter_version, committed_at, purpose_scope
             ) VALUES (
                 $1, $2, $3, $4, $5,
                 $6, $7, $8,
                 $9, $10, $11,
                 $12, $13, $14,
                 $15, $16, $17, ARRAY[$18::text]
             )",
            &[
                &execution_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &stored.proposal_id,
                &stored.decision_id,
                &input.idempotency_key,
                &request_hash,
                &decision_input_snapshot_hash,
                &bound.procedure_id(),
                &bound.procedure_version(),
                &bound.source_procedure_hash(),
                &bound.binding_hash(),
                &bound.robot_id(),
                &bound.robot_manifest_version(),
                &procedure_runtime.adapter_id(),
                &procedure_runtime.adapter_version(),
                &committed_at,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    acquire_procedure_dispatch_session_lock(&transaction, &dispatch_lock_key).await?;
    if let Err(error) = transaction.commit().await {
        let _ = release_procedure_dispatch_session_lock(&client, &dispatch_lock_key).await;
        return Err(error.into());
    }
    let runtime_result =
        invoke_procedure_runtime(procedure_runtime, &input, &bound, &execution, committed_at).await;
    // Cancellation takes reservation locks before this dispatch key, so release the session lock
    // before finalization tries to reacquire reservation locks on a new connection.
    release_procedure_dispatch_session_lock(&client, &dispatch_lock_key).await?;
    let (run, started_at, ended_at) = runtime_result?;
    finalize_procedure(
        store,
        procedure_runtime,
        &input,
        &bound,
        &stored,
        execution,
        run,
        started_at,
        ended_at,
        None,
        &request_hash,
        &lock_keys,
    )
    .await
    .map(|finalized| Some(finalized.response))
}

pub(crate) async fn reconnect_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: ReconnectProcedureInput,
) -> Result<Option<ProcedureSessionResponse>, ActionLoopError> {
    let Some(existing) =
        prepare_existing_procedure(store, procedure_runtime, input.execution_id, None).await?
    else {
        return Ok(None);
    };
    match existing {
        ExistingProcedure::Terminal {
            response,
            runtime_cursor,
        } => {
            validate_procedure_resume_cursor(input.after_cursor, runtime_cursor)?;
            Ok(Some(response))
        }
        ExistingProcedure::Active(prepared) => {
            let prepared = *prepared;
            let invocation = existing_runtime_invocation(
                prepared.cancel_request_id,
                prepared.cancel_reason.as_deref(),
            )?;
            resume_existing_procedure(
                store,
                procedure_runtime,
                prepared,
                invocation,
                input.after_cursor,
            )
            .await
            .map(Some)
        }
    }
}

pub(crate) async fn cancel_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: CancelProcedureInput,
) -> Result<Option<ProcedureSessionResponse>, ActionLoopError> {
    if !valid_cancel_reason(&input.reason) {
        return Err(ActionLoopError::InvalidInput);
    }
    let Some(existing) =
        prepare_existing_procedure(store, procedure_runtime, input.execution_id, Some(&input))
            .await?
    else {
        return Ok(None);
    };
    match existing {
        ExistingProcedure::Terminal { response, .. } => Ok(Some(response)),
        ExistingProcedure::Active(prepared) => resume_existing_procedure(
            store,
            procedure_runtime,
            *prepared,
            ExistingRuntimeInvocation::RequestCancel {
                cancel_request_id: input.cancel_request_id,
                reason: input.reason,
            },
            0,
        )
        .await
        .map(Some),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype procedure state machine kept local until its formal task"
)]
async fn prepare_existing_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    execution_id: Uuid,
    cancellation: Option<&CancelProcedureInput>,
) -> Result<Option<ExistingProcedure>, ActionLoopError> {
    let mut client = store.connect().await?;
    let transaction = client.transaction().await?;
    store.scope_transaction(&transaction).await?;
    ensure_robot_actor(&transaction, store).await?;
    let Some(initial) =
        load_procedure_reservation_by_execution(&transaction, store, execution_id).await?
    else {
        return Ok(None);
    };
    if !procedure_actor_is_current(initial.proposal_actor_id, store.context().actor_id) {
        return Ok(None);
    }
    let input = procedure_input_from_reservation(&initial);
    let bound = bind_for(&input.robot_id).map_err(|_| ActionLoopError::InvalidStoredState)?;
    let execution_target = execution_target_for_bound(&bound, procedure_runtime)?;
    let request_hash = procedure_request_hash(&input, &bound, procedure_runtime);
    let mut lock_keys = procedure_lock_keys(store, &input).to_vec();
    if let Some(cancellation) = cancellation {
        lock_keys.push(procedure_cancel_lock_key(
            store,
            cancellation.cancel_request_id,
        ));
    }
    acquire_procedure_locks(&transaction, &lock_keys).await?;
    let reservation = load_procedure_reservation_by_execution(&transaction, store, execution_id)
        .await?
        .ok_or(ActionLoopError::InvalidStoredState)?;
    validate_procedure_reservation(
        &reservation,
        &input,
        &bound,
        procedure_runtime,
        &request_hash,
        store.context().actor_id,
    )?;
    if let Some(receipt) = reservation.response_receipt.clone() {
        let mut receipt = serde_json::from_value::<ExecuteProcedureResponse>(receipt)
            .map_err(|_| ActionLoopError::InvalidStoredState)?;
        validate_stored_operator_projection_shape(&receipt, &bound, reservation.cancel_request_id)?;
        let runtime_cursor =
            stored_procedure_runtime_cursor(&receipt, reservation.runtime_receipt.as_ref())?;
        if let Some(cancellation) = cancellation {
            validate_terminal_cancel_replay(
                procedure_run_status(&receipt.status)?,
                reservation.cancel_request_id,
                reservation.cancel_requested_by,
                reservation.cancel_reason.as_deref(),
                cancellation,
                store.context().actor_id,
            )?;
        } else {
            validate_stored_cancel_actor(
                reservation.cancel_request_id,
                reservation.cancel_requested_by,
                reservation.cancel_reason.as_deref(),
                store.context().actor_id,
            )?;
        }
        validate_stored_cancellation_evidence(
            &receipt,
            reservation.runtime_receipt.as_ref(),
            reservation.cancel_request_id,
        )?;
        receipt.replayed = true;
        let response =
            terminal_procedure_session(receipt, reservation.cancel_request_id, runtime_cursor);
        transaction.commit().await?;
        return Ok(Some(ExistingProcedure::Terminal {
            response,
            runtime_cursor,
        }));
    }

    if cancellation.is_none() {
        validate_stored_cancel_actor(
            reservation.cancel_request_id,
            reservation.cancel_requested_by,
            reservation.cancel_reason.as_deref(),
            store.context().actor_id,
        )?;
    }

    let stored = load_stored_evaluation(
        &transaction,
        store,
        reservation.proposal_id,
        reservation.decision_id,
    )
    .await?
    .ok_or(ActionLoopError::InvalidStoredState)?;
    if stored.action != PROCEDURE_ID {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let original_trace = reconstruct_trace(&stored, Some(procedure_runtime))?;
    let execution = commit_procedure_execution(
        &stored,
        &original_trace,
        reservation.execution_id,
        reservation.committed_at,
        stored.policy_version.clone(),
        decision_memory_with_versions(
            &stored.memory,
            stored.projection_version.clone(),
            stored.adjudicator_version.clone(),
        )?,
    )
    .map_err(|error| match error {
        ActionLoopError::DecisionRejected { .. } => ActionLoopError::InvalidStoredState,
        other => other,
    })?;
    validate_rehydrated_execution(&execution, &reservation, &execution_target)?;

    let (cancel_request_id, cancel_reason) = if let Some(cancellation) = cancellation {
        // Persist the exact central intent before waiting for the in-flight Start acknowledgement.
        // RequestCancel is serialized behind Start after this transaction commits.
        record_cancel_request(&transaction, store, &reservation, cancellation).await?;
        (
            Some(cancellation.cancel_request_id),
            Some(cancellation.reason.clone()),
        )
    } else {
        (
            reservation.cancel_request_id,
            reservation.cancel_reason.clone(),
        )
    };
    if cancel_request_id.is_some() != cancel_reason.is_some() {
        return Err(ActionLoopError::InvalidStoredState);
    }
    transaction.commit().await?;
    Ok(Some(ExistingProcedure::Active(Box::new(
        PreparedExistingProcedure {
            input,
            bound,
            stored,
            execution,
            request_hash,
            lock_keys,
            committed_at: reservation.committed_at,
            cancel_request_id,
            cancel_reason,
        },
    ))))
}

async fn record_cancel_request(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    reservation: &StoredProcedureReservation,
    input: &CancelProcedureInput,
) -> Result<(), ActionLoopError> {
    let existing = transaction
        .query_opt(
            "SELECT cancel_request_id, requested_by, reason
             FROM engram.procedure_run_cancel_requests
             WHERE tenant_id = $1
               AND site_id = $2
               AND execution_id = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &reservation.execution_id,
            ],
        )
        .await?;
    if let Some(existing) = existing {
        let matches = existing.get::<_, Uuid>("cancel_request_id") == input.cancel_request_id
            && existing.get::<_, Uuid>("requested_by") == store.context().actor_id
            && existing.get::<_, String>("reason") == input.reason;
        return if matches {
            Ok(())
        } else {
            Err(ActionLoopError::IdempotencyConflict {
                idempotency_key: input.cancel_request_id.to_string(),
            })
        };
    }
    if transaction
        .query_opt(
            "SELECT execution_id
             FROM engram.procedure_run_cancel_requests
             WHERE tenant_id = $1
               AND site_id = $2
               AND cancel_request_id = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &input.cancel_request_id,
            ],
        )
        .await?
        .is_some()
    {
        return Err(ActionLoopError::IdempotencyConflict {
            idempotency_key: input.cancel_request_id.to_string(),
        });
    }
    transaction
        .execute(
            "INSERT INTO engram.procedure_run_cancel_requests (
                 cancel_request_id, execution_id, tenant_id, site_id,
                 requested_by, reason, requested_at, purpose_scope
             ) VALUES (
                 $1, $2, $3, $4,
                 $5, $6, date_trunc('milliseconds', clock_timestamp()),
                 ARRAY[$7::text]
             )",
            &[
                &input.cancel_request_id,
                &reservation.execution_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &store.context().actor_id,
                &input.reason,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    Ok(())
}

async fn resume_existing_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    prepared: PreparedExistingProcedure,
    invocation: ExistingRuntimeInvocation,
    after_cursor: u64,
) -> Result<ProcedureSessionResponse, ActionLoopError> {
    let PreparedExistingProcedure {
        input,
        bound,
        stored,
        execution,
        request_hash,
        lock_keys,
        committed_at,
        cancel_request_id,
        cancel_reason,
    } = prepared;
    let execution_id = input_execution_id(&execution)?;
    let fallback_started_at = whole_millisecond_now();
    let snapshot = apply_existing_procedure_runtime(
        store,
        procedure_runtime,
        &input,
        &bound,
        &execution,
        &invocation,
        after_cursor,
    )
    .await?;
    let fallback_ended_at = whole_millisecond_now();
    let (durable_cancel_request_id, durable_cancel_reason) = reload_procedure_cancel_intent(
        store,
        procedure_runtime,
        &input,
        &bound,
        &request_hash,
        &lock_keys,
    )
    .await?;
    let cancel_request_id = reconcile_observed_cancel_intent(
        cancel_request_id,
        cancel_reason.as_deref(),
        durable_cancel_request_id,
        durable_cancel_reason.as_deref(),
        snapshot.phase(),
        snapshot.lifecycle_history(),
    )?;
    if let Some(run) = snapshot.receipt().cloned() {
        if snapshot.phase() != ProcessRunPhase::Terminal(run.status()) {
            return Err(ActionLoopError::InvalidStoredState);
        }
        let (started_at, ended_at) =
            procedure_runtime_window(&run, committed_at, fallback_started_at, fallback_ended_at)?;
        let finalized = finalize_procedure(
            store,
            procedure_runtime,
            &input,
            &bound,
            &stored,
            execution,
            run,
            started_at,
            ended_at,
            Some(snapshot.lifecycle_history()),
            &request_hash,
            &lock_keys,
        )
        .await?;
        return Ok(terminal_procedure_session(
            finalized.response,
            finalized.cancel_request_id,
            snapshot.cursor(),
        ));
    }
    if matches!(snapshot.phase(), ProcessRunPhase::Terminal(_))
        || (snapshot.phase() == ProcessRunPhase::StopRequested && cancel_request_id.is_none())
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    procedure_session_response_with_cancel(
        execution_id,
        snapshot.phase(),
        snapshot.cursor(),
        cancel_request_id,
        snapshot.progress().map(procedure_progress_response),
    )
}

async fn reload_procedure_cancel_intent(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    request_hash: &[u8],
    lock_keys: &[String],
) -> Result<(Option<Uuid>, Option<String>), ActionLoopError> {
    let mut client = store.connect().await?;
    let transaction = client.transaction().await?;
    store.scope_transaction(&transaction).await?;
    ensure_robot_actor(&transaction, store).await?;
    acquire_procedure_locks(&transaction, lock_keys).await?;
    let reservation = load_procedure_reservation(&transaction, store, &input.idempotency_key)
        .await?
        .ok_or(ActionLoopError::InvalidStoredState)?;
    validate_procedure_reservation(
        &reservation,
        input,
        bound,
        procedure_runtime,
        request_hash,
        store.context().actor_id,
    )?;
    validate_stored_cancel_actor(
        reservation.cancel_request_id,
        reservation.cancel_requested_by,
        reservation.cancel_reason.as_deref(),
        store.context().actor_id,
    )?;
    let intent = (reservation.cancel_request_id, reservation.cancel_reason);
    transaction.commit().await?;
    Ok(intent)
}

fn reconcile_observed_cancel_intent(
    prepared_id: Option<Uuid>,
    prepared_reason: Option<&str>,
    durable_id: Option<Uuid>,
    durable_reason: Option<&str>,
    phase: ProcessRunPhase,
    lifecycle_history: &[ProcessLifecycleEvent],
) -> Result<Option<Uuid>, ActionLoopError> {
    match (prepared_id, prepared_reason, durable_id, durable_reason) {
        (None, None, None, None) | (None, None, Some(_), Some(_)) => {}
        (Some(prepared_id), Some(prepared_reason), Some(durable_id), Some(durable_reason))
            if prepared_id == durable_id && prepared_reason == durable_reason => {}
        _ => return Err(ActionLoopError::InvalidStoredState),
    }
    let mut observed_requests = lifecycle_history.iter().filter_map(|event| match event {
        ProcessLifecycleEvent::StopRequested {
            cancellation_id,
            reason,
            ..
        } => Some((cancellation_id.as_str(), reason.as_str())),
        ProcessLifecycleEvent::Started { .. }
        | ProcessLifecycleEvent::Completed { .. }
        | ProcessLifecycleEvent::SafeStopped { .. } => None,
    });
    let observed_request = observed_requests.next();
    if observed_requests.next().is_some() {
        return Err(ActionLoopError::InvalidStoredState);
    }
    if let Some((observed_id, observed_reason)) = observed_request {
        let (Some(durable_id), Some(durable_reason)) = (durable_id, durable_reason) else {
            return Err(ActionLoopError::InvalidStoredState);
        };
        if observed_id != durable_id.to_string() || observed_reason != durable_reason {
            return Err(ActionLoopError::InvalidStoredState);
        }
    }
    if matches!(
        phase,
        ProcessRunPhase::StopRequested | ProcessRunPhase::Terminal(ProcedureRunStatus::Cancelled)
    ) && (durable_id.is_none() || observed_request.is_none())
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(durable_id)
}

fn terminal_procedure_session(
    receipt: ExecuteProcedureResponse,
    cancel_request_id: Option<Uuid>,
    runtime_cursor: u64,
) -> ProcedureSessionResponse {
    ProcedureSessionResponse {
        execution_id: receipt.execution_id,
        state: ProcedureSessionStateResponse::Terminal {
            cursor: runtime_cursor.to_string(),
            cancel_request_id,
            receipt: Box::new(receipt),
        },
    }
}

fn commit_procedure_execution(
    stored: &StoredEvaluation,
    original_trace: &engram_decision::DecisionTrace,
    execution_id: Uuid,
    committed_at: DateTime<Utc>,
    policy_version: VersionStamp,
    memory: MemoryInput,
) -> Result<ExecutionReceipt, ActionLoopError> {
    let current_policy_plan = starter_policy(&stored.action, unix_millis(committed_at)?)?;
    let execution = commit(CommitRequest {
        execution_id: decision_id_value(execution_id)?,
        now: UnixMillis::new(unix_millis(committed_at)?),
        decision: original_trace,
        safety: SafetyVerdict::Clear,
        policy: PolicyInput {
            verdict: current_policy_plan.verdict,
            version: policy_version,
        },
        authority: current_policy_plan.authority,
        memory,
    })
    .map_err(|rejection| ActionLoopError::DecisionRejected {
        proposal_id: stored.proposal_id,
        decision_id: stored.decision_id,
        reason: rejection.reason,
    })?;
    if execution.execution_id().as_str() != execution_id.to_string()
        || execution.proposal_id().as_str() != stored.proposal_id.to_string()
        || execution.decision_id().as_str() != stored.decision_id.to_string()
        || execution.input_snapshot_hash() != stored.input_snapshot_hash
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(execution)
}

fn validate_procedure_reservation(
    reservation: &StoredProcedureReservation,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    procedure_runtime: &ProcedureRuntime,
    request_hash: &[u8],
    actor_id: Uuid,
) -> Result<(), ActionLoopError> {
    validate_procedure_actor(reservation.proposal_actor_id, actor_id)?;
    if reservation.idempotency_key != input.idempotency_key
        || reservation.proposal_id != input.proposal_id
        || reservation.decision_id != input.decision_id
        || reservation.semantic_request_hash != request_hash
        || reservation.procedure_id != bound.procedure_id()
        || reservation.procedure_version != bound.procedure_version()
        || reservation.source_procedure_hash != bound.source_procedure_hash()
        || reservation.target_binding_hash != bound.binding_hash()
        || reservation.robot_id != bound.robot_id()
        || reservation.robot_manifest_version != bound.robot_manifest_version()
        || reservation.adapter_id != procedure_runtime.adapter_id()
        || reservation.adapter_version != procedure_runtime.adapter_version()
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(())
}

fn validate_procedure_actor(
    proposal_actor_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ActionLoopError> {
    if !procedure_actor_is_current(proposal_actor_id, actor_id) {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(())
}

fn procedure_actor_is_current(proposal_actor_id: Uuid, actor_id: Uuid) -> bool {
    proposal_actor_id == actor_id
}

fn validate_rehydrated_execution(
    execution: &ExecutionReceipt,
    reservation: &StoredProcedureReservation,
    execution_target: &ExecutionTargetReceipt,
) -> Result<(), ActionLoopError> {
    if execution.execution_id().as_str() != reservation.execution_id.to_string()
        || execution.proposal_id().as_str() != reservation.proposal_id.to_string()
        || execution.decision_id().as_str() != reservation.decision_id.to_string()
        || execution.input_snapshot_hash() != reservation.decision_input_snapshot_hash
        || execution.execution_target() != Some(execution_target)
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "prototype procedure state machine kept local until its formal task"
)]
async fn execute_and_finalize_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    stored: &StoredEvaluation,
    execution: ExecutionReceipt,
    invocation: ExistingRuntimeInvocation,
    committed_at: DateTime<Utc>,
    request_hash: &[u8],
    lock_keys: &[String],
) -> Result<ExecuteProcedureResponse, ActionLoopError> {
    let execution_id = input_execution_id(&execution)?;
    let fallback_started_at = whole_millisecond_now();
    let snapshot = apply_existing_procedure_runtime(
        store,
        procedure_runtime,
        input,
        bound,
        &execution,
        &invocation,
        0,
    )
    .await?;
    let fallback_ended_at = whole_millisecond_now();
    let (prepared_cancel_request_id, prepared_cancel_reason) = match &invocation {
        ExistingRuntimeInvocation::Observe => (None, None),
        ExistingRuntimeInvocation::RequestCancel {
            cancel_request_id,
            reason,
        } => (Some(*cancel_request_id), Some(reason.as_str())),
    };
    let (durable_cancel_request_id, durable_cancel_reason) = reload_procedure_cancel_intent(
        store,
        procedure_runtime,
        input,
        bound,
        request_hash,
        lock_keys,
    )
    .await?;
    reconcile_observed_cancel_intent(
        prepared_cancel_request_id,
        prepared_cancel_reason,
        durable_cancel_request_id,
        durable_cancel_reason.as_deref(),
        snapshot.phase(),
        snapshot.lifecycle_history(),
    )?;
    let run = snapshot
        .receipt()
        .cloned()
        .ok_or(ActionLoopError::ExecutionPending { execution_id })?;
    if snapshot.phase() != ProcessRunPhase::Terminal(run.status()) {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let (started_at, ended_at) =
        procedure_runtime_window(&run, committed_at, fallback_started_at, fallback_ended_at)?;
    finalize_procedure(
        store,
        procedure_runtime,
        input,
        bound,
        stored,
        execution,
        run,
        started_at,
        ended_at,
        Some(snapshot.lifecycle_history()),
        request_hash,
        lock_keys,
    )
    .await
    .map(|finalized| finalized.response)
}

async fn apply_existing_procedure_runtime(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    execution: &ExecutionReceipt,
    invocation: &ExistingRuntimeInvocation,
    after_cursor: u64,
) -> Result<engram_execution::ProcessRunSnapshot, ActionLoopError> {
    let execution_id = input_execution_id(execution)?;
    let request = ExecuteAuthorized {
        idempotency_key: &input.idempotency_key,
        execution,
        procedure: bound,
    };
    let cancellation_id = match invocation {
        ExistingRuntimeInvocation::RequestCancel {
            cancel_request_id, ..
        } => Some(cancel_request_id.to_string()),
        ExistingRuntimeInvocation::Observe => None,
    };
    let command = match invocation {
        ExistingRuntimeInvocation::Observe => ProcessRunCommand::Observe {
            request,
            after_sequence: after_cursor,
        },
        ExistingRuntimeInvocation::RequestCancel { reason, .. } => {
            ProcessRunCommand::RequestCancel {
                request,
                cancellation_id: cancellation_id
                    .as_deref()
                    .expect("cancel invocation has an ID"),
                reason,
                after_sequence: after_cursor,
            }
        }
    };
    let dispatch_lock_key = procedure_dispatch_lock_key(
        store.context().tenant_id,
        store.context().site_id,
        execution_id,
    );
    let dispatch_client = if matches!(invocation, ExistingRuntimeInvocation::RequestCancel { .. }) {
        let client = store.connect().await?;
        acquire_procedure_dispatch_client_lock(&client, &dispatch_lock_key).await?;
        Some(client)
    } else {
        None
    };
    let runtime_result = procedure_runtime.apply_authorized(command).await;
    if let Some(client) = dispatch_client.as_ref() {
        // This dedicated connection releases the session lock on drop even if explicit unlock
        // fails. Release before finalization, which reacquires the reservation locks.
        release_procedure_dispatch_session_lock(client, &dispatch_lock_key).await?;
    }
    runtime_result.map_err(|error| procedure_execution_error(error, execution_id))
}

async fn invoke_procedure_runtime(
    procedure_runtime: &ProcedureRuntime,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    execution: &ExecutionReceipt,
    committed_at: DateTime<Utc>,
) -> Result<(ProcedureRunReceipt, DateTime<Utc>, DateTime<Utc>), ActionLoopError> {
    let execution_id = input_execution_id(execution)?;
    let fallback_started_at = whole_millisecond_now();
    let request = ExecuteAuthorized {
        idempotency_key: &input.idempotency_key,
        execution,
        procedure: bound,
    };
    let run = procedure_runtime
        .execute_authorized(request)
        .await
        .map_err(|error| procedure_execution_error(error, execution_id))?;
    let fallback_ended_at = whole_millisecond_now();
    let (started_at, ended_at) =
        procedure_runtime_window(&run, committed_at, fallback_started_at, fallback_ended_at)?;
    Ok((run, started_at, ended_at))
}

fn input_execution_id(execution: &ExecutionReceipt) -> Result<Uuid, ActionLoopError> {
    execution
        .execution_id()
        .as_str()
        .parse()
        .map_err(|_| ActionLoopError::InvalidStoredState)
}

fn procedure_execution_error(error: ExecutionError, execution_id: Uuid) -> ActionLoopError {
    match error {
        ExecutionError::IdempotencyConflict { idempotency_key } => {
            ActionLoopError::IdempotencyConflict { idempotency_key }
        }
        ExecutionError::ExecutionPending { .. }
        | ExecutionError::AdapterLaunchFailed
        | ExecutionError::AdapterIoFailed
        | ExecutionError::AdapterTimedOut { .. }
        | ExecutionError::AdapterExited
        | ExecutionError::AdapterOutputTooLarge
        | ExecutionError::MalformedAdapterReport
        | ExecutionError::AdapterReportMismatch
        | ExecutionError::InvalidAdapterTrace
        | ExecutionError::InvalidConfiguration
        | ExecutionError::RobotBindingMismatch { .. }
        | ExecutionError::ExecutionTargetMismatch => {
            ActionLoopError::ExecutionPending { execution_id }
        }
    }
}

fn procedure_runtime_window(
    run: &ProcedureRunReceipt,
    committed_at: DateTime<Utc>,
    fallback_started_at: DateTime<Utc>,
    fallback_ended_at: DateTime<Utc>,
) -> Result<(DateTime<Utc>, DateTime<Utc>), ActionLoopError> {
    bounded_procedure_runtime_window(
        run.runtime_started_at_unix_millis(),
        run.runtime_ended_at_unix_millis(),
        committed_at,
        fallback_started_at,
        fallback_ended_at,
    )
}

fn bounded_procedure_runtime_window(
    runtime_started_at: Option<u64>,
    runtime_ended_at: Option<u64>,
    committed_at: DateTime<Utc>,
    fallback_started_at: DateTime<Utc>,
    fallback_ended_at: DateTime<Utc>,
) -> Result<(DateTime<Utc>, DateTime<Utc>), ActionLoopError> {
    match (runtime_started_at, runtime_ended_at) {
        (Some(started_at), Some(ended_at)) => {
            let started_at = datetime_from_millis(started_at)?;
            let ended_at = datetime_from_millis(ended_at)?;
            if started_at < committed_at || ended_at < started_at || ended_at > fallback_ended_at {
                return Err(ActionLoopError::InvalidStoredState);
            }
            Ok((started_at, ended_at))
        }
        (None, None)
            if fallback_started_at >= committed_at && fallback_ended_at >= fallback_started_at =>
        {
            Ok((fallback_started_at, fallback_ended_at))
        }
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "prototype procedure state machine kept local until its formal task"
)]
async fn finalize_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    stored: &StoredEvaluation,
    execution: ExecutionReceipt,
    run: ProcedureRunReceipt,
    started_at: DateTime<Utc>,
    ended_at: DateTime<Utc>,
    lifecycle_history: Option<&[ProcessLifecycleEvent]>,
    request_hash: &[u8],
    lock_keys: &[String],
) -> Result<FinalizedProcedure, ActionLoopError> {
    let execution_id = input_execution_id(&execution)?;
    if run.decision_execution_id() != execution.execution_id().as_str()
        || run.adapter_id() != procedure_runtime.adapter_id()
        || run.adapter_version() != procedure_runtime.adapter_version()
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let steps = project_procedure_steps(bound, &run)?;

    let mut client = store.connect().await?;
    let transaction = client.transaction().await?;
    store.scope_transaction(&transaction).await?;
    ensure_robot_actor(&transaction, store).await?;
    acquire_procedure_locks(&transaction, lock_keys).await?;
    let reservation = load_procedure_reservation(&transaction, store, &input.idempotency_key)
        .await?
        .ok_or(ActionLoopError::InvalidStoredState)?;
    validate_procedure_reservation(
        &reservation,
        input,
        bound,
        procedure_runtime,
        request_hash,
        store.context().actor_id,
    )?;
    if reservation.execution_id != execution_id
        || reservation.decision_input_snapshot_hash != execution.input_snapshot_hash()
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    if let Some(lifecycle_history) = lifecycle_history {
        reconcile_observed_cancel_intent(
            reservation.cancel_request_id,
            reservation.cancel_reason.as_deref(),
            reservation.cancel_request_id,
            reservation.cancel_reason.as_deref(),
            ProcessRunPhase::Terminal(run.status()),
            lifecycle_history,
        )?;
    }
    if let Some(receipt) = reservation.response_receipt.as_ref() {
        let mut response = serde_json::from_value::<ExecuteProcedureResponse>(receipt.clone())
            .map_err(|_| ActionLoopError::InvalidStoredState)?;
        validate_stored_operator_projection_shape(&response, bound, reservation.cancel_request_id)?;
        let expected_projection = procedure_operator_projection(
            bound,
            run.conclusion().termination(),
            run.conclusion().effect_verdict_at_termination(),
            run.trace(),
            run.observed_effects(),
        )?;
        validate_stored_operator_projection(
            response.operator_projection.as_ref(),
            &expected_projection,
        )?;
        stored_procedure_runtime_cursor(&response, reservation.runtime_receipt.as_ref())?;
        validate_stored_cancellation_evidence(
            &response,
            reservation.runtime_receipt.as_ref(),
            reservation.cancel_request_id,
        )?;
        validate_stored_cancel_actor(
            reservation.cancel_request_id,
            reservation.cancel_requested_by,
            reservation.cancel_reason.as_deref(),
            store.context().actor_id,
        )?;
        response.replayed = true;
        transaction.commit().await?;
        return Ok(FinalizedProcedure {
            response,
            cancel_request_id: reservation.cancel_request_id,
        });
    }
    validate_stored_cancel_actor(
        reservation.cancel_request_id,
        reservation.cancel_requested_by,
        reservation.cancel_reason.as_deref(),
        store.context().actor_id,
    )?;
    validate_cancellation_evidence(
        run.status(),
        run.trace().iter().filter_map(|event| match event {
            ProcedureRunEvent::SafeStop {
                cancellation_id, ..
            } => Some(cancellation_id.as_str()),
            _ => None,
        }),
        reservation.cancel_request_id,
    )?;

    let outcome_id: Uuid = transaction
        .query_one("SELECT uuidv7() AS outcome_id", &[])
        .await?
        .get("outcome_id");
    let outcome_status = procedure_outcome_status(run.status());
    let observed_effects = run.observed_effects().to_vec();
    let evidence_refs = run.evidence_refs().to_vec();
    let decision_effects = observed_effects
        .iter()
        .map(|effect| {
            ObservedEffect::new(
                PROCEDURE_ID,
                decision_id_value(stored.subject_entity_id)?,
                effect,
            )
            .map_err(|_| ActionLoopError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let outcome = execution
        .record_outcome(OutcomeRequest {
            outcome_id: decision_id_value(outcome_id)?,
            started_at: UnixMillis::new(unix_millis(started_at)?),
            ended_at: Some(UnixMillis::new(unix_millis(ended_at)?)),
            status: outcome_status,
            observed_effects: decision_effects,
        })
        .map_err(|_| ActionLoopError::InvalidStoredState)?;
    if outcome.proposal_id().as_str() != stored.proposal_id.to_string()
        || outcome.decision_id().as_str() != stored.decision_id.to_string()
        || outcome.status() != outcome_status
    {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let status = procedure_status_text(run.status()).to_owned();
    let operator_projection = procedure_operator_projection(
        bound,
        run.conclusion().termination(),
        run.conclusion().effect_verdict_at_termination(),
        run.trace(),
        run.observed_effects(),
    )?;
    let response = ExecuteProcedureResponse {
        capability: procedure_runtime.capability().to_owned(),
        replayed: false,
        runtime_replayed: run.runtime_replayed(),
        idempotency_key: input.idempotency_key.clone(),
        proposal_id: stored.proposal_id,
        decision_id: stored.decision_id,
        execution_id,
        procedure_id: run.procedure_id().to_owned(),
        procedure_version: run.procedure_version().to_owned(),
        source_procedure_hash: run.source_procedure_hash().to_owned(),
        robot_id: run.robot_id().to_owned(),
        robot_manifest_version: run.robot_manifest_version().to_owned(),
        adapter_id: run.adapter_id().to_owned(),
        adapter_version: run.adapter_version().to_owned(),
        binding_hash: run.target_binding_hash().to_owned(),
        status: status.clone(),
        operator_projection: Some(operator_projection),
        steps,
        outcome: ProcedureOutcomeResponse {
            outcome_id,
            status: status.clone(),
            started_at: format_time(started_at),
            ended_at: format_time(ended_at),
            observed_effects: observed_effects.clone(),
            evidence_refs: evidence_refs.clone(),
        },
    };
    let runtime_receipt =
        serde_json::to_value(&run).map_err(|_| ActionLoopError::InvalidStoredState)?;
    let response_receipt =
        serde_json::to_value(&response).map_err(|_| ActionLoopError::InvalidStoredState)?;
    let observed_effects_receipt = Value::Array(
        observed_effects
            .iter()
            .map(|effect| {
                json!({
                    "effect_type": PROCEDURE_ID,
                    "resource_id": stored.subject_entity_id,
                    "observed_value": effect,
                    "evidence_refs": evidence_refs.clone(),
                })
            })
            .collect(),
    );
    transaction
        .execute(
            "INSERT INTO engram.action_outcomes (
                 action_outcome_id, tenant_id, site_id, action_proposal_id,
                 decision_id, started_at, ended_at, status, observed_effects,
                 purpose_scope
             ) VALUES (
                 $1, $2, $3, $4, $5, $6, $7,
                 $8::text::engram.action_outcome_status, $9, ARRAY[$10::text]
             )",
            &[
                &outcome_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &stored.proposal_id,
                &stored.decision_id,
                &started_at,
                &Some(ended_at),
                &status,
                &observed_effects_receipt,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    transaction
        .execute(
            "INSERT INTO engram.procedure_run_receipts (
                 execution_id, tenant_id, site_id, action_outcome_id, status,
                 simulation_receipt, response_receipt, purpose_scope
             ) VALUES (
                 $1, $2, $3, $4, $5::text::engram.action_outcome_status,
                 $6, $7, ARRAY[$8::text]
             )",
            &[
                &execution_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &outcome_id,
                &status,
                &runtime_receipt,
                &response_receipt,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    transaction.commit().await?;
    Ok(FinalizedProcedure {
        response,
        cancel_request_id: reservation.cancel_request_id,
    })
}

async fn acquire_procedure_locks(
    transaction: &Transaction<'_>,
    lock_keys: &[String],
) -> Result<(), ActionLoopError> {
    let mut ordered = lock_keys.to_vec();
    ordered.sort_unstable();
    ordered.dedup();
    for lock_key in &ordered {
        transaction
            .query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
                &[lock_key],
            )
            .await?;
    }
    Ok(())
}

async fn acquire_procedure_dispatch_session_lock(
    transaction: &Transaction<'_>,
    lock_key: &str,
) -> Result<(), ActionLoopError> {
    transaction
        .query_one(
            "SELECT pg_advisory_lock(hashtextextended($1, 0))",
            &[&lock_key],
        )
        .await?;
    Ok(())
}

async fn acquire_procedure_dispatch_client_lock(
    client: &Client,
    lock_key: &str,
) -> Result<(), ActionLoopError> {
    client
        .query_one(
            "SELECT pg_advisory_lock(hashtextextended($1, 0))",
            &[&lock_key],
        )
        .await?;
    Ok(())
}

async fn release_procedure_dispatch_session_lock(
    client: &Client,
    lock_key: &str,
) -> Result<(), ActionLoopError> {
    let released = client
        .query_one(
            "SELECT pg_advisory_unlock(hashtextextended($1, 0)) AS released",
            &[&lock_key],
        )
        .await?
        .get::<_, bool>("released");
    if !released {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(())
}

async fn procedure_execution_actor(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    proposal_id: Uuid,
    decision_id: Uuid,
) -> Result<Option<Uuid>, ActionLoopError> {
    Ok(transaction
        .query_opt(
            "SELECT proposal.robot_id
             FROM engram.procedure_run_reservations AS reservation
             JOIN engram.action_proposals AS proposal
               ON proposal.tenant_id = reservation.tenant_id
              AND proposal.site_id = reservation.site_id
              AND proposal.action_proposal_id = reservation.action_proposal_id
             WHERE reservation.tenant_id = $1
               AND reservation.site_id = $2
               AND reservation.action_proposal_id = $3
               AND reservation.decision_id = $4",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &proposal_id,
                &decision_id,
            ],
        )
        .await?
        .map(|row| row.get("robot_id")))
}

async fn load_procedure_reservation(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    idempotency_key: &str,
) -> Result<Option<StoredProcedureReservation>, ActionLoopError> {
    Ok(transaction
        .query_opt(
            "SELECT
                 reservation.execution_id,
                 reservation.action_proposal_id,
                 proposal.robot_id AS proposal_actor_id,
                 reservation.decision_id,
                 reservation.idempotency_key,
                 reservation.semantic_request_hash,
                 reservation.decision_input_snapshot_hash,
                 reservation.procedure_id,
                 reservation.procedure_version,
                 reservation.source_procedure_hash,
                 reservation.target_binding_hash,
                 reservation.robot_id,
                 reservation.robot_manifest_version,
                 reservation.adapter_id,
                 reservation.adapter_version,
                 reservation.committed_at,
                 receipt.simulation_receipt,
                 receipt.response_receipt,
                 cancel_request.cancel_request_id,
                 cancel_request.requested_by AS cancel_requested_by,
                 cancel_request.reason AS cancel_reason
             FROM engram.procedure_run_reservations AS reservation
             JOIN engram.action_proposals AS proposal
               ON proposal.tenant_id = reservation.tenant_id
              AND proposal.site_id = reservation.site_id
              AND proposal.action_proposal_id = reservation.action_proposal_id
             LEFT JOIN engram.procedure_run_receipts AS receipt
               ON receipt.tenant_id = reservation.tenant_id
              AND receipt.site_id = reservation.site_id
              AND receipt.execution_id = reservation.execution_id
             LEFT JOIN engram.procedure_run_cancel_requests AS cancel_request
               ON cancel_request.tenant_id = reservation.tenant_id
              AND cancel_request.site_id = reservation.site_id
              AND cancel_request.execution_id = reservation.execution_id
             WHERE reservation.tenant_id = $1
               AND reservation.site_id = $2
               AND reservation.idempotency_key = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &idempotency_key,
            ],
        )
        .await?
        .map(|row| StoredProcedureReservation {
            execution_id: row.get("execution_id"),
            proposal_id: row.get("action_proposal_id"),
            proposal_actor_id: row.get("proposal_actor_id"),
            decision_id: row.get("decision_id"),
            idempotency_key: row.get("idempotency_key"),
            semantic_request_hash: row.get("semantic_request_hash"),
            decision_input_snapshot_hash: row.get("decision_input_snapshot_hash"),
            procedure_id: row.get("procedure_id"),
            procedure_version: row.get("procedure_version"),
            source_procedure_hash: row.get("source_procedure_hash"),
            target_binding_hash: row.get("target_binding_hash"),
            robot_id: row.get("robot_id"),
            robot_manifest_version: row.get("robot_manifest_version"),
            adapter_id: row.get("adapter_id"),
            adapter_version: row.get("adapter_version"),
            committed_at: row.get("committed_at"),
            runtime_receipt: row.get("simulation_receipt"),
            response_receipt: row.get("response_receipt"),
            cancel_request_id: row.get("cancel_request_id"),
            cancel_requested_by: row.get("cancel_requested_by"),
            cancel_reason: row.get("cancel_reason"),
        }))
}

async fn load_procedure_reservation_by_execution(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    execution_id: Uuid,
) -> Result<Option<StoredProcedureReservation>, ActionLoopError> {
    let idempotency_key = transaction
        .query_opt(
            "SELECT idempotency_key
             FROM engram.procedure_run_reservations
             WHERE tenant_id = $1
               AND site_id = $2
               AND execution_id = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &execution_id,
            ],
        )
        .await?
        .map(|row| row.get::<_, String>("idempotency_key"));
    match idempotency_key {
        Some(idempotency_key) => {
            load_procedure_reservation(transaction, store, &idempotency_key).await
        }
        None => Ok(None),
    }
}

fn procedure_lock_keys(store: &OwnershipStore, input: &ExecuteProcedureInput) -> [String; 2] {
    let scope = format!("{}/{}", store.context().tenant_id, store.context().site_id);
    [
        format!(
            "engram/procedure-run/v2/{scope}/decision/{}/{}",
            input.proposal_id, input.decision_id
        ),
        format!(
            "engram/procedure-run/v2/{scope}/idempotency/{}",
            input.idempotency_key
        ),
    ]
}

fn procedure_input_from_reservation(
    reservation: &StoredProcedureReservation,
) -> ExecuteProcedureInput {
    ExecuteProcedureInput {
        proposal_id: reservation.proposal_id,
        decision_id: reservation.decision_id,
        robot_id: reservation.robot_id.clone(),
        idempotency_key: reservation.idempotency_key.clone(),
    }
}

fn procedure_cancel_lock_key(store: &OwnershipStore, cancel_request_id: Uuid) -> String {
    let scope = format!("{}/{}", store.context().tenant_id, store.context().site_id);
    format!("engram/procedure-run/v2/{scope}/cancel/{cancel_request_id}")
}

fn procedure_dispatch_lock_key(tenant_id: Uuid, site_id: Uuid, execution_id: Uuid) -> String {
    format!("engram/procedure-run/v2/{tenant_id}/{site_id}/dispatch/{execution_id}")
}

fn valid_idempotency_key(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128 && value.trim() == value && !value.contains('\0')
}

fn valid_cancel_reason(value: &str) -> bool {
    !value.is_empty() && value.len() <= 256 && value.trim() == value && !value.contains('\0')
}

fn procedure_request_hash(
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    procedure_runtime: &ProcedureRuntime,
) -> Vec<u8> {
    let proposal_id = input.proposal_id.to_string();
    let decision_id = input.decision_id.to_string();
    let values = [
        proposal_id.as_str(),
        decision_id.as_str(),
        input.robot_id.as_str(),
        bound.procedure_id(),
        bound.procedure_version(),
        bound.source_procedure_hash(),
        bound.binding_hash(),
        procedure_runtime.adapter_id(),
        procedure_runtime.adapter_version(),
    ];
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"engram/http/procedure-run-request/v2\0");
    for value in values {
        hasher.update(&(value.len() as u64).to_be_bytes());
        hasher.update(value.as_bytes());
    }
    hasher.finalize().as_bytes().to_vec()
}

fn project_procedure_steps(
    bound: &BoundProcedure,
    receipt: &ProcedureRunReceipt,
) -> Result<Vec<ProcedureStepResponse>, ActionLoopError> {
    if receipt.procedure_id() != bound.procedure_id()
        || receipt.procedure_version() != bound.procedure_version()
        || receipt.source_procedure_hash() != bound.source_procedure_hash()
        || receipt.target_binding_hash() != bound.binding_hash()
        || receipt.robot_id() != bound.robot_id()
        || receipt.robot_manifest_version() != bound.robot_manifest_version()
    {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let steps = project_procedure_steps_from_trace(bound, receipt.trace(), receipt.status())?;
    if !procedure_step_effects_match_receipt(&steps, receipt.observed_effects()) {
        return Err(ActionLoopError::InvalidStoredState);
    }

    Ok(steps)
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "prototype procedure state machine kept local until its formal task"
)]
fn procedure_expected_effect_verdict(
    safe_stopped: bool,
    effect_verdict_at_termination: ProcedureEffectVerdict,
    observed: bool,
    supported_observation: bool,
    conflicting_observation: bool,
    attempted: bool,
) -> Result<(&'static str, &'static str), ActionLoopError> {
    if observed && supported_observation {
        return Ok(("ACHIEVED", "EXPECTED_EFFECT_OBSERVED"));
    }
    if observed && conflicting_observation {
        return Ok(("UNKNOWN", "EFFECT_EVIDENCE_UNRESOLVED"));
    }
    if observed || supported_observation || conflicting_observation {
        return Err(ActionLoopError::InvalidStoredState);
    }
    if safe_stopped && attempted {
        return Ok(("UNKNOWN", "EFFECT_EVIDENCE_UNRESOLVED"));
    }
    if safe_stopped {
        return Ok(("UNKNOWN", "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED"));
    }
    match effect_verdict_at_termination {
        ProcedureEffectVerdict::Unknown => Ok(("UNKNOWN", "EFFECT_EVIDENCE_UNRESOLVED")),
        ProcedureEffectVerdict::NotAchieved => Ok(("NOT_ACHIEVED", "EXPECTED_EFFECT_NOT_ACHIEVED")),
        ProcedureEffectVerdict::Achieved => Err(ActionLoopError::InvalidStoredState),
    }
}

fn procedure_operator_projection(
    bound: &BoundProcedure,
    termination: &ProcedureRunTermination,
    effect_verdict_at_termination: ProcedureEffectVerdict,
    trace: &[ProcedureRunEvent],
    observed_effects: &[String],
) -> Result<ProcedureOperatorProjection, ActionLoopError> {
    let expected_effects = procedure_expected_effects(bound);
    let mut effects = Vec::new();
    for (effect, slots) in &expected_effects {
        let observed = observed_effects.iter().any(|observed| observed == effect);
        let (supported_observation, conflicting_observation, effect_evidence_refs) =
            procedure_expected_effect_observation(trace, effect);
        let (attempted, binding_evidence_refs) = procedure_binding_attempt(trace, slots);
        let (verdict, reason_code) = procedure_expected_effect_verdict(
            matches!(termination, ProcedureRunTermination::SafeStopped { .. }),
            effect_verdict_at_termination,
            observed,
            supported_observation,
            conflicting_observation,
            attempted,
        )?;
        let evidence_refs = if observed {
            effect_evidence_refs
        } else {
            binding_evidence_refs
        };
        effects.push(ProcedureOperatorEffect {
            sequence: u32::try_from(effects.len() + 1)
                .map_err(|_| ActionLoopError::InvalidStoredState)?,
            effect: effect.clone(),
            expected: true,
            verdict: verdict.to_owned(),
            reason_code: reason_code.to_owned(),
            evidence_refs,
        });
    }
    if effect_verdict_at_termination == ProcedureEffectVerdict::Achieved
        && effects
            .iter()
            .any(|effect| effect.expected && effect.verdict != "ACHIEVED")
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    for effect in observed_effects {
        if effects.iter().any(|projected| projected.effect == *effect) {
            continue;
        }
        effects.push(ProcedureOperatorEffect {
            sequence: u32::try_from(effects.len() + 1)
                .map_err(|_| ActionLoopError::InvalidStoredState)?,
            effect: effect.clone(),
            expected: false,
            verdict: "ACHIEVED".to_owned(),
            reason_code: "UNEXPECTED_EFFECT_OBSERVED".to_owned(),
            evidence_refs: procedure_effect_evidence_refs(trace, effect),
        });
    }

    let compensation_reason_codes =
        procedure_compensation_reason_codes(&effects, effect_verdict_at_termination);
    let termination = match termination {
        ProcedureRunTermination::Completed => ProcedureOperatorTermination::Completed,
        ProcedureRunTermination::SafeStopped {
            cancellation_id,
            evidence_ref,
        } => ProcedureOperatorTermination::SafeStopped {
            cancellation_id: cancellation_id.clone(),
            evidence_ref: evidence_ref.clone(),
        },
    };
    Ok(ProcedureOperatorProjection {
        schema_version: 1,
        revision: 0,
        termination,
        effect_verdict_at_termination,
        effects,
        compensation: ProcedureCompensationProjection {
            needed: "UNKNOWN".to_owned(),
            reason_codes: compensation_reason_codes,
            action_authorized: false,
        },
        late_evidence: ProcedureLateEvidenceProjection {
            apply_as: "APPEND_AND_REPROJECT".to_owned(),
            fresh_authorization_required: true,
            may_change: vec![
                "EFFECT_VERDICTS".to_owned(),
                "COMPENSATION_NEEDED".to_owned(),
                "CURRENT_ASSURANCE".to_owned(),
            ],
            cannot_change: vec![
                "ACTION_OUTCOME_STATUS".to_owned(),
                "EXECUTION_HISTORY".to_owned(),
                "RECORDED_TERMINATION".to_owned(),
            ],
        },
    })
}

fn validate_stored_operator_projection(
    stored: Option<&ProcedureOperatorProjection>,
    expected: &ProcedureOperatorProjection,
) -> Result<(), ActionLoopError> {
    if stored.is_none_or(|projection| projection == expected) {
        Ok(())
    } else {
        Err(ActionLoopError::InvalidStoredState)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype procedure state machine kept local until its formal task"
)]
fn validate_stored_operator_projection_shape(
    response: &ExecuteProcedureResponse,
    bound: &BoundProcedure,
    cancel_request_id: Option<Uuid>,
) -> Result<(), ActionLoopError> {
    let Some(projection) = response.operator_projection.as_ref() else {
        return Ok(());
    };
    if projection.schema_version != 1
        || projection.revision != 0
        || response.outcome.status != response.status
    {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let expected_status = match &projection.termination {
        ProcedureOperatorTermination::Completed => match projection.effect_verdict_at_termination {
            ProcedureEffectVerdict::Achieved => "SUCCEEDED",
            ProcedureEffectVerdict::NotAchieved => "FAILED",
            ProcedureEffectVerdict::Unknown => "OUTCOME_UNKNOWN",
        },
        ProcedureOperatorTermination::SafeStopped {
            cancellation_id,
            evidence_ref,
        } => {
            let cancellation_id = Uuid::parse_str(cancellation_id)
                .map_err(|_| ActionLoopError::InvalidStoredState)?;
            if cancel_request_id != Some(cancellation_id)
                || response.outcome.evidence_refs.last() != Some(evidence_ref)
            {
                return Err(ActionLoopError::InvalidStoredState);
            }
            "CANCELLED"
        }
    };
    if response.status != expected_status {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let expected_effects = procedure_expected_effects(bound);
    let unexpected_effects = response
        .outcome
        .observed_effects
        .iter()
        .filter(|effect| {
            !expected_effects
                .iter()
                .any(|(expected, _)| expected == effect.as_str())
        })
        .cloned()
        .collect::<Vec<_>>();
    if projection.effects.len() != expected_effects.len() + unexpected_effects.len() {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let mut projected_names = Vec::new();
    for (index, effect) in projection.effects.iter().enumerate() {
        let expected_sequence =
            u32::try_from(index + 1).map_err(|_| ActionLoopError::InvalidStoredState)?;
        if effect.sequence != expected_sequence
            || projected_names.contains(&effect.effect)
            || effect
                .evidence_refs
                .iter()
                .enumerate()
                .any(|(reference_index, reference)| {
                    effect.evidence_refs[..reference_index].contains(reference)
                })
            || effect
                .evidence_refs
                .iter()
                .any(|reference| !response.outcome.evidence_refs.contains(reference))
        {
            return Err(ActionLoopError::InvalidStoredState);
        }
        projected_names.push(effect.effect.clone());

        let expected = index < expected_effects.len();
        let expected_name = if expected {
            expected_effects[index].0.as_str()
        } else {
            unexpected_effects[index - expected_effects.len()].as_str()
        };
        if effect.expected != expected || effect.effect != expected_name {
            return Err(ActionLoopError::InvalidStoredState);
        }
        if expected {
            let observed = response.outcome.observed_effects.contains(&effect.effect);
            let supported_observation = response.steps.iter().any(|step| {
                step.observed_effects.contains(&effect.effect)
                    && matches!(step.status.as_str(), "SUCCEEDED" | "RECOVERED")
            });
            let conflicting_observation = response.steps.iter().any(|step| {
                step.observed_effects.contains(&effect.effect)
                    && matches!(step.status.as_str(), "FAILED" | "OUTCOME_UNKNOWN")
            });
            let attempted = expected_effects[index].1.iter().any(|slot| {
                response
                    .steps
                    .iter()
                    .any(|step| &step.slot == slot && step.status != "CANCELLED")
            });
            let (expected_verdict, expected_reason) = procedure_expected_effect_verdict(
                matches!(
                    &projection.termination,
                    ProcedureOperatorTermination::SafeStopped { .. }
                ),
                projection.effect_verdict_at_termination,
                observed,
                supported_observation,
                conflicting_observation,
                attempted,
            )?;
            if effect.verdict != expected_verdict || effect.reason_code != expected_reason {
                return Err(ActionLoopError::InvalidStoredState);
            }
        } else if effect.verdict != "ACHIEVED" || effect.reason_code != "UNEXPECTED_EFFECT_OBSERVED"
        {
            return Err(ActionLoopError::InvalidStoredState);
        }
    }
    if projection.effect_verdict_at_termination == ProcedureEffectVerdict::Achieved
        && projection
            .effects
            .iter()
            .any(|effect| effect.expected && effect.verdict != "ACHIEVED")
    {
        return Err(ActionLoopError::InvalidStoredState);
    }

    let mut unique_observations = Vec::new();
    for observed in &response.outcome.observed_effects {
        if unique_observations.contains(observed) {
            return Err(ActionLoopError::InvalidStoredState);
        }
        unique_observations.push(observed.clone());
        if !projection
            .effects
            .iter()
            .any(|effect| effect.effect == *observed)
        {
            return Err(ActionLoopError::InvalidStoredState);
        }
    }
    if projection
        .effects
        .iter()
        .filter(|effect| effect.verdict == "ACHIEVED")
        .any(|effect| !response.outcome.observed_effects.contains(&effect.effect))
    {
        return Err(ActionLoopError::InvalidStoredState);
    }

    if projection.compensation.needed != "UNKNOWN"
        || projection.compensation.action_authorized
        || projection.compensation.reason_codes
            != procedure_compensation_reason_codes(
                &projection.effects,
                projection.effect_verdict_at_termination,
            )
        || projection.late_evidence.apply_as != "APPEND_AND_REPROJECT"
        || !projection.late_evidence.fresh_authorization_required
        || !same_strings(
            &projection.late_evidence.may_change,
            &[
                "EFFECT_VERDICTS",
                "COMPENSATION_NEEDED",
                "CURRENT_ASSURANCE",
            ],
        )
        || !same_strings(
            &projection.late_evidence.cannot_change,
            &[
                "ACTION_OUTCOME_STATUS",
                "EXECUTION_HISTORY",
                "RECORDED_TERMINATION",
            ],
        )
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(())
}

fn same_strings(actual: &[String], expected: &[&str]) -> bool {
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(actual, expected)| actual == expected)
}

fn procedure_expected_effect_observation(
    trace: &[ProcedureRunEvent],
    effect: &str,
) -> (bool, bool, Vec<String>) {
    let mut supported = false;
    let mut conflicting = false;
    let mut evidence_refs = Vec::new();
    for event in trace {
        let ProcedureRunEvent::Step {
            succeeded,
            observed_effects,
            evidence_refs: event_evidence_refs,
            ..
        } = event
        else {
            continue;
        };
        if !observed_effects.iter().any(|observed| observed == effect) {
            continue;
        }
        supported |= *succeeded;
        conflicting |= !*succeeded;
        for evidence_ref in event_evidence_refs {
            if !evidence_refs.contains(evidence_ref) {
                evidence_refs.push(evidence_ref.clone());
            }
        }
    }
    (supported, conflicting, evidence_refs)
}

fn procedure_expected_effects(bound: &BoundProcedure) -> Vec<(String, Vec<String>)> {
    let mut expected_effects: Vec<(String, Vec<String>)> = Vec::new();
    for binding in bound.bindings() {
        if let Some((_, slots)) = expected_effects
            .iter_mut()
            .find(|(effect, _)| effect == binding.required_effect())
        {
            if !slots.iter().any(|slot| slot == binding.slot()) {
                slots.push(binding.slot().to_owned());
            }
        } else {
            expected_effects.push((
                binding.required_effect().to_owned(),
                vec![binding.slot().to_owned()],
            ));
        }
    }
    let goal = bound.goal_expression();
    if !expected_effects.iter().any(|(effect, _)| effect == &goal) {
        expected_effects.push((goal, Vec::new()));
    }
    expected_effects
}

fn procedure_compensation_reason_codes(
    effects: &[ProcedureOperatorEffect],
    effect_verdict_at_termination: ProcedureEffectVerdict,
) -> Vec<String> {
    let mut reason_codes = Vec::new();
    if effects.iter().any(|effect| effect.verdict == "ACHIEVED") {
        reason_codes.push("ACHIEVED_EFFECTS_REMAIN".to_owned());
    }
    if effect_verdict_at_termination == ProcedureEffectVerdict::Unknown
        || effects.iter().any(|effect| effect.verdict == "UNKNOWN")
    {
        reason_codes.push("EFFECTS_UNRESOLVED".to_owned());
    }
    reason_codes.push("NO_COMPENSATION_POLICY_DECISION".to_owned());
    reason_codes
}

fn procedure_effect_evidence_refs(trace: &[ProcedureRunEvent], effect: &str) -> Vec<String> {
    let mut evidence_refs = Vec::new();
    for event in trace {
        let ProcedureRunEvent::Step {
            observed_effects,
            evidence_refs: event_evidence_refs,
            ..
        } = event
        else {
            continue;
        };
        if !observed_effects.iter().any(|observed| observed == effect) {
            continue;
        }
        for evidence_ref in event_evidence_refs {
            if !evidence_refs.contains(evidence_ref) {
                evidence_refs.push(evidence_ref.clone());
            }
        }
    }
    evidence_refs
}

fn procedure_binding_attempt(trace: &[ProcedureRunEvent], slots: &[String]) -> (bool, Vec<String>) {
    let mut attempted = false;
    let mut evidence_refs = Vec::new();
    for event in trace {
        let ProcedureRunEvent::Step {
            slot,
            evidence_refs: event_evidence_refs,
            ..
        } = event
        else {
            continue;
        };
        if !slots.contains(slot) {
            continue;
        }
        attempted = true;
        for evidence_ref in event_evidence_refs {
            if !evidence_refs.contains(evidence_ref) {
                evidence_refs.push(evidence_ref.clone());
            }
        }
    }
    (attempted, evidence_refs)
}

fn procedure_step_effects_match_receipt(
    steps: &[ProcedureStepResponse],
    receipt_effects: &[String],
) -> bool {
    let mut projected_effects = Vec::new();
    for effect in steps.iter().flat_map(|step| &step.observed_effects) {
        if !projected_effects.contains(effect) {
            projected_effects.push(effect.clone());
        }
    }
    projected_effects == receipt_effects
}

fn project_procedure_steps_from_trace(
    bound: &BoundProcedure,
    trace: &[ProcedureRunEvent],
    run_status: ProcedureRunStatus,
) -> Result<Vec<ProcedureStepResponse>, ActionLoopError> {
    bound
        .bindings()
        .iter()
        .enumerate()
        .map(|(index, binding)| {
            let mut attempted = false;
            let mut succeeded = false;
            let mut observed_effects = Vec::new();
            for event in trace {
                if let ProcedureRunEvent::Step {
                    slot,
                    succeeded: step_succeeded,
                    observed_effects: step_effects,
                    ..
                } = event
                {
                    if slot != binding.slot() {
                        continue;
                    }
                    attempted = true;
                    for effect in step_effects {
                        if !observed_effects.contains(effect) {
                            observed_effects.push(effect.clone());
                        }
                    }
                    if *step_succeeded {
                        succeeded = true;
                    }
                }
            }
            let achieved_expected_effect = observed_effects
                .iter()
                .any(|effect| effect == binding.required_effect());
            let recovery = trace.windows(2).find_map(|events| match events {
                [ProcedureRunEvent::Step {
                    slot,
                    attempt,
                    succeeded: false,
                    failure_code: Some(failure_code),
                    ..
                }, ProcedureRunEvent::Recovery {
                    failure_code: recovered_code,
                    actions,
                    ..
                }] if slot == binding.slot() && recovered_code == failure_code => {
                    actions.last().map(|action| ProcedureRecoveryResponse {
                        failure_code: failure_code.to_ascii_uppercase(),
                        action: action.clone(),
                        attempt: *attempt,
                        bounded: true,
                    })
                }
                _ => None,
            });
            let checkpoint = trace.iter().find_map(|event| match event {
                ProcedureRunEvent::Checkpoint {
                    after_slot,
                    expected_effect,
                    passed: true,
                    ..
                } if after_slot == binding.slot() => Some(expected_effect.clone()),
                _ => None,
            });
            let status = match (
                succeeded && achieved_expected_effect,
                recovery.is_some(),
                attempted,
                run_status,
            ) {
                (true, true, _, _) => "RECOVERED",
                (true, false, _, _) => "SUCCEEDED",
                (false, _, false, ProcedureRunStatus::Cancelled) => "CANCELLED",
                (false, _, _, ProcedureRunStatus::OutcomeUnknown) => "OUTCOME_UNKNOWN",
                (false, _, _, _) => "FAILED",
            };
            Ok(ProcedureStepResponse {
                sequence: u32::try_from(index + 1)
                    .map_err(|_| ActionLoopError::InvalidStoredState)?,
                slot: binding.slot().to_owned(),
                skill_id: binding.skill_id().to_owned(),
                skill_version: binding.skill_version().to_owned(),
                status: status.to_owned(),
                expected_effect: binding.required_effect().to_owned(),
                observed_effects,
                checkpoint,
                recovery,
            })
        })
        .collect()
}

const fn procedure_status_text(status: ProcedureRunStatus) -> &'static str {
    match status {
        ProcedureRunStatus::Succeeded => "SUCCEEDED",
        ProcedureRunStatus::Failed => "FAILED",
        ProcedureRunStatus::Cancelled => "CANCELLED",
        ProcedureRunStatus::OutcomeUnknown => "OUTCOME_UNKNOWN",
    }
}

const fn procedure_outcome_status(status: ProcedureRunStatus) -> OutcomeStatus {
    match status {
        ProcedureRunStatus::Succeeded => OutcomeStatus::Succeeded,
        ProcedureRunStatus::Failed => OutcomeStatus::Failed,
        ProcedureRunStatus::Cancelled => OutcomeStatus::Cancelled,
        ProcedureRunStatus::OutcomeUnknown => OutcomeStatus::OutcomeUnknown,
    }
}

fn validate_cancellation_evidence<'a>(
    status: ProcedureRunStatus,
    safe_stop_cancellation_ids: impl IntoIterator<Item = &'a str>,
    cancel_request_id: Option<Uuid>,
) -> Result<(), ActionLoopError> {
    let mut safe_stop_cancellation_ids = safe_stop_cancellation_ids.into_iter();
    let safe_stop_cancellation_id = safe_stop_cancellation_ids.next();
    if safe_stop_cancellation_ids.next().is_some() {
        return Err(ActionLoopError::InvalidStoredState);
    }
    match status {
        ProcedureRunStatus::Cancelled => {
            let cancel_request_id = cancel_request_id
                .ok_or(ActionLoopError::InvalidStoredState)?
                .to_string();
            if safe_stop_cancellation_id != Some(cancel_request_id.as_str()) {
                return Err(ActionLoopError::InvalidStoredState);
            }
        }
        ProcedureRunStatus::Succeeded
        | ProcedureRunStatus::Failed
        | ProcedureRunStatus::OutcomeUnknown => {
            if safe_stop_cancellation_id.is_some() {
                return Err(ActionLoopError::InvalidStoredState);
            }
        }
    }
    Ok(())
}

fn validate_stored_cancel_actor(
    cancel_request_id: Option<Uuid>,
    requested_by: Option<Uuid>,
    reason: Option<&str>,
    actor_id: Uuid,
) -> Result<(), ActionLoopError> {
    match (cancel_request_id, requested_by, reason) {
        (None, None, None) => Ok(()),
        (Some(_), Some(requested_by), Some(reason))
            if requested_by == actor_id && valid_cancel_reason(reason) =>
        {
            Ok(())
        }
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

fn validate_terminal_cancel_replay(
    status: ProcedureRunStatus,
    cancel_request_id: Option<Uuid>,
    requested_by: Option<Uuid>,
    reason: Option<&str>,
    input: &CancelProcedureInput,
    actor_id: Uuid,
) -> Result<(), ActionLoopError> {
    match (cancel_request_id, requested_by, reason) {
        (None, None, None) if status != ProcedureRunStatus::Cancelled => Ok(()),
        (Some(cancel_request_id), Some(requested_by), Some(reason)) => {
            if cancel_request_id == input.cancel_request_id
                && requested_by == actor_id
                && reason == input.reason
            {
                Ok(())
            } else {
                Err(ActionLoopError::IdempotencyConflict {
                    idempotency_key: input.cancel_request_id.to_string(),
                })
            }
        }
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

fn validate_stored_cancellation_evidence(
    response: &ExecuteProcedureResponse,
    runtime_receipt: Option<&Value>,
    cancel_request_id: Option<Uuid>,
) -> Result<(), ActionLoopError> {
    let runtime_receipt = runtime_receipt.ok_or(ActionLoopError::InvalidStoredState)?;
    let runtime_status = runtime_receipt
        .get("status")
        .and_then(Value::as_str)
        .ok_or(ActionLoopError::InvalidStoredState)?;
    if runtime_status != response.status {
        return Err(ActionLoopError::InvalidStoredState);
    }
    if let Some(projection) = response.operator_projection.as_ref() {
        let conclusion = runtime_receipt
            .get("conclusion")
            .and_then(Value::as_object)
            .ok_or(ActionLoopError::InvalidStoredState)?;
        let expected_termination = serde_json::to_value(&projection.termination)
            .map_err(|_| ActionLoopError::InvalidStoredState)?;
        let expected_effect_verdict =
            serde_json::to_value(projection.effect_verdict_at_termination)
                .map_err(|_| ActionLoopError::InvalidStoredState)?;
        if conclusion.get("termination") != Some(&expected_termination)
            || conclusion.get("effect_verdict_at_termination") != Some(&expected_effect_verdict)
        {
            return Err(ActionLoopError::InvalidStoredState);
        }
    }
    let trace = runtime_receipt
        .get("trace")
        .and_then(Value::as_array)
        .ok_or(ActionLoopError::InvalidStoredState)?;
    let safe_stop_cancellation_ids = trace
        .iter()
        .filter(|event| event.get("kind").and_then(Value::as_str) == Some("SAFE_STOP"))
        .map(|event| {
            event
                .get("cancellation_id")
                .and_then(Value::as_str)
                .ok_or(ActionLoopError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    validate_cancellation_evidence(
        procedure_run_status(runtime_status)?,
        safe_stop_cancellation_ids,
        cancel_request_id,
    )
}

fn procedure_run_status(value: &str) -> Result<ProcedureRunStatus, ActionLoopError> {
    match value {
        "SUCCEEDED" => Ok(ProcedureRunStatus::Succeeded),
        "FAILED" => Ok(ProcedureRunStatus::Failed),
        "CANCELLED" => Ok(ProcedureRunStatus::Cancelled),
        "OUTCOME_UNKNOWN" => Ok(ProcedureRunStatus::OutcomeUnknown),
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

fn stored_procedure_runtime_cursor(
    response: &ExecuteProcedureResponse,
    runtime_receipt: Option<&Value>,
) -> Result<u64, ActionLoopError> {
    let cursor = runtime_receipt
        .and_then(|receipt| receipt.get("runtime_cursor"))
        .and_then(Value::as_u64)
        .ok_or(ActionLoopError::InvalidStoredState)?;
    let status = procedure_run_status(&response.status)?;
    let expected = match response.capability.as_str() {
        PROCESS_FIXTURE_CAPABILITY => {
            if status == ProcedureRunStatus::Cancelled {
                3
            } else {
                2
            }
        }
        SIMULATOR_CAPABILITY => 0,
        _ => return Err(ActionLoopError::InvalidStoredState),
    };
    if cursor != expected {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(cursor)
}

fn validate_procedure_resume_cursor(
    after_cursor: u64,
    runtime_cursor: u64,
) -> Result<(), ActionLoopError> {
    if after_cursor > runtime_cursor {
        return Err(ActionLoopError::InvalidInput);
    }
    Ok(())
}

fn procedure_session_response(
    execution_id: Uuid,
    phase: ProcessRunPhase,
    cursor: u64,
    progress: Option<ProcedureProgressResponse>,
) -> Result<ProcedureSessionResponse, ActionLoopError> {
    let cursor = cursor.to_string();
    let state = match phase {
        ProcessRunPhase::Running => ProcedureSessionStateResponse::Running {
            cursor,
            progress: progress.ok_or(ActionLoopError::InvalidStoredState)?,
        },
        ProcessRunPhase::StopRequested => ProcedureSessionStateResponse::CancelRequested {
            cursor,
            cancel_request_id: None,
            progress: progress.ok_or(ActionLoopError::InvalidStoredState)?,
        },
        ProcessRunPhase::StartUnconfirmed => {
            if progress.is_some() {
                return Err(ActionLoopError::InvalidStoredState);
            }
            ProcedureSessionStateResponse::ReconciliationRequired {
                cursor,
                cancel_request_id: None,
            }
        }
        ProcessRunPhase::Terminal(_) => return Err(ActionLoopError::InvalidStoredState),
    };
    Ok(ProcedureSessionResponse {
        execution_id,
        state,
    })
}

fn procedure_progress_response(progress: &ProcedureRunProgress) -> ProcedureProgressResponse {
    ProcedureProgressResponse {
        source: "ROBOT_LOCAL",
        provisional: true,
        version: progress.version().to_string(),
        items: progress.trace().to_vec(),
    }
}

fn procedure_session_response_with_cancel(
    execution_id: Uuid,
    phase: ProcessRunPhase,
    cursor: u64,
    cancel_request_id: Option<Uuid>,
    progress: Option<ProcedureProgressResponse>,
) -> Result<ProcedureSessionResponse, ActionLoopError> {
    // A cancellation can commit after Observe captured RUNNING but before the
    // post-runtime reservation-locked refresh. Never hide that durable intent
    // behind a stale RUNNING projection; cursor 1 still makes clear that the
    // robot-local STOP_REQUESTED event has not yet been observed.
    if phase == ProcessRunPhase::Running && cancel_request_id.is_some() {
        return Ok(ProcedureSessionResponse {
            execution_id,
            state: ProcedureSessionStateResponse::CancelRequested {
                cursor: cursor.to_string(),
                cancel_request_id,
                progress: progress.ok_or(ActionLoopError::InvalidStoredState)?,
            },
        });
    }
    let mut response = procedure_session_response(execution_id, phase, cursor, progress)?;
    match &mut response.state {
        ProcedureSessionStateResponse::CancelRequested {
            cancel_request_id: projected,
            ..
        }
        | ProcedureSessionStateResponse::ReconciliationRequired {
            cancel_request_id: projected,
            ..
        } => *projected = cancel_request_id,
        ProcedureSessionStateResponse::Running { .. }
        | ProcedureSessionStateResponse::Terminal { .. } => {}
    }
    Ok(response)
}

fn whole_millisecond_now() -> DateTime<Utc> {
    let now = Utc::now();
    DateTime::from_timestamp_millis(now.timestamp_millis()).unwrap_or(now)
}

async fn ensure_robot_actor(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
) -> Result<(), ActionLoopError> {
    let actor_type = transaction
        .query_opt(
            "SELECT actor_type::text AS actor_type
             FROM engram.actors
             WHERE tenant_id = $1 AND site_id = $2 AND actor_id = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &store.context().actor_id,
            ],
        )
        .await?
        .map(|row| row.get::<_, String>("actor_type"));
    if actor_type.as_deref() != Some("ROBOT") {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(())
}

async fn load_current_memory(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    subject_entity_id: Uuid,
) -> Result<Option<PersistedMemory>, ActionLoopError> {
    let row = transaction
        .query_opt(
            "SELECT
                belief.belief_id,
                belief.subject_entity_id,
                belief.selected_value ->> 'entity_id' AS selected_owner_id,
                belief.status::text AS status,
                belief.probability,
                belief.projection_version,
                belief.adjudicator_version,
                history.belief_history_id,
                history.snapshot ->> 'subject_entity_id' AS history_subject_entity_id,
                history.snapshot ->> 'selected_owner_entity_id' AS history_selected_owner_id,
                history.snapshot ->> 'status' AS history_status,
                history.snapshot ->> 'projection_version' AS history_projection_version,
                history.snapshot ->> 'adjudicator_version' AS history_adjudicator_version
             FROM engram.beliefs_current AS belief
             JOIN LATERAL (
                 SELECT belief_history_id, snapshot
                 FROM engram.belief_history
                 WHERE tenant_id = belief.tenant_id
                   AND site_id = belief.site_id
                   AND belief_id = belief.belief_id
                 ORDER BY
                   recorded_at DESC,
                   (snapshot ->> 'ordinal')::bigint DESC,
                   belief_history_id DESC
                 LIMIT 1
             ) AS history ON true
             WHERE belief.tenant_id = $1
               AND belief.site_id = $2
               AND belief.subject_entity_id = $3
               AND belief.predicate = 'owned_by'
             FOR SHARE OF belief",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &subject_entity_id,
            ],
        )
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let belief_id: Uuid = row.get("belief_id");
    let belief_history_id: Uuid = row.get("belief_history_id");
    let selected_owner_id = optional_uuid(&row, "selected_owner_id")?;
    let history_selected_owner_id = optional_uuid(&row, "history_selected_owner_id")?;
    let status: String = row.get("status");
    let history_status: String = row.get("history_status");
    let projection_version: String = row.get("projection_version");
    let adjudicator_version: String = row.get("adjudicator_version");
    let history_subject = required_uuid(&row, "history_subject_entity_id")?;
    if history_subject != subject_entity_id
        || selected_owner_id != history_selected_owner_id
        || status != history_status
        || projection_version != row.get::<_, String>("history_projection_version")
        || adjudicator_version != row.get::<_, String>("history_adjudicator_version")
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let claim_ids = transaction
        .query(
            "SELECT claim_id
             FROM engram.belief_history_claims
             WHERE tenant_id = $1 AND site_id = $2 AND belief_history_id = $3
             ORDER BY claim_id",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &belief_history_id,
            ],
        )
        .await?
        .iter()
        .map(|row| row.get("claim_id"))
        .collect::<Vec<_>>();
    if claim_ids.is_empty() {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(Some(PersistedMemory {
        belief_id,
        belief_history_id,
        subject_entity_id,
        claim_ids,
        selected_owner_id,
        status: memory_status(&status)?,
        status_text: status,
        probability: row.get("probability"),
        projection_version,
        adjudicator_version,
    }))
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype transaction kept local until its formal task"
)]
async fn load_stored_evaluation(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    proposal_id: Uuid,
    decision_id: Uuid,
) -> Result<Option<StoredEvaluation>, ActionLoopError> {
    let rows = transaction
        .query(
            "SELECT
                proposal.robot_id,
                proposal.task_id,
                proposal.skill,
                proposal.parameters,
                decision.policy_result::text AS policy_result,
                decision.final_decision::text AS final_decision,
                decision.risk_group::text AS risk_group,
                decision.expires_at,
                decision.policy_version,
                decision.authority_epoch::text AS authority_epoch,
                decision.model_versions,
                decision.validity_estimates,
                decision.decided_at,
                link.belief_id,
                link.belief_history_id,
                history.snapshot ->> 'subject_entity_id' AS history_subject_entity_id,
                history.snapshot ->> 'selected_owner_entity_id' AS history_selected_owner_id,
                history.snapshot ->> 'status' AS history_status,
                history.snapshot ->> 'probability' AS history_probability,
                history.snapshot ->> 'projection_version' AS history_projection_version,
                history.snapshot ->> 'adjudicator_version' AS history_adjudicator_version
             FROM engram.action_proposals AS proposal
             JOIN engram.authorization_decisions AS decision
               ON decision.tenant_id = proposal.tenant_id
              AND decision.site_id = proposal.site_id
              AND decision.action_proposal_id = proposal.action_proposal_id
             JOIN engram.action_proposal_beliefs AS link
               ON link.tenant_id = proposal.tenant_id
              AND link.site_id = proposal.site_id
              AND link.action_proposal_id = proposal.action_proposal_id
             JOIN engram.belief_history AS history
               ON history.tenant_id = link.tenant_id
              AND history.site_id = link.site_id
              AND history.belief_id = link.belief_id
              AND history.belief_history_id = link.belief_history_id
             WHERE proposal.tenant_id = $1
               AND proposal.site_id = $2
               AND proposal.action_proposal_id = $3
               AND decision.decision_id = $4",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &proposal_id,
                &decision_id,
            ],
        )
        .await?;
    if rows.len() > 1 {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let parameters: Value = row.get("parameters");
    let subject_entity_id = json_uuid(&parameters, "subject_entity_id")?;
    let intended_recipient_id = json_uuid(&parameters, "intended_recipient_id")?;
    let execution_target = stored_execution_target(&parameters)?;
    let repairs = RepairAvailability {
        inspect: json_bool(&parameters, &["repairs", "inspect"])?,
        ask_authorized_person: json_bool(&parameters, &["repairs", "ask_authorized_person"])?,
    };
    let history_subject = required_uuid(row, "history_subject_entity_id")?;
    if subject_entity_id != history_subject {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let belief_id: Uuid = row.get("belief_id");
    let belief_history_id: Uuid = row.get("belief_history_id");
    let claim_ids = transaction
        .query(
            "SELECT claim_id
             FROM engram.action_proposal_claims
             WHERE tenant_id = $1 AND site_id = $2 AND action_proposal_id = $3
             ORDER BY claim_id",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &proposal_id,
            ],
        )
        .await?
        .iter()
        .map(|row| row.get("claim_id"))
        .collect::<Vec<Uuid>>();
    let history_claim_ids = transaction
        .query(
            "SELECT claim_id
             FROM engram.belief_history_claims
             WHERE tenant_id = $1 AND site_id = $2 AND belief_history_id = $3
             ORDER BY claim_id",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &belief_history_id,
            ],
        )
        .await?
        .iter()
        .map(|row| row.get("claim_id"))
        .collect::<Vec<Uuid>>();
    if claim_ids.is_empty() || claim_ids != history_claim_ids {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let validity_estimates: Value = row.get("validity_estimates");
    let receipt = validity_estimates
        .as_array()
        .and_then(|values| values.first())
        .and_then(Value::as_object)
        .ok_or(ActionLoopError::InvalidStoredState)?;
    let input_snapshot_hash = receipt
        .get("input_snapshot_hash")
        .and_then(Value::as_str)
        .ok_or(ActionLoopError::InvalidStoredState)?
        .to_owned();
    let belief_snapshot_hash = receipt
        .get("belief_snapshot_hash")
        .and_then(Value::as_str)
        .ok_or(ActionLoopError::InvalidStoredState)?
        .to_owned();
    let model_versions: Value = row.get("model_versions");
    let policy_version = version_for_role(&model_versions, "policy")?;
    let planner_version = version_for_role(&model_versions, "planner")?;
    let risk_profile_version = version_for_role(&model_versions, "risk_profile")?;
    let projection_version = version_for_role(&model_versions, "projection")?;
    let adjudicator_version = version_for_role(&model_versions, "adjudicator")?;
    let decision_logic_version = version_for_role(&model_versions, "decision_logic")?;
    if decision_logic_version.version != DECISION_LOGIC_VERSION {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let policy_version_text: String = row.get("policy_version");
    if policy_version_text != artifact_text(&policy_version) {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let status_text: String = row.get("history_status");
    let probability = row
        .get::<_, String>("history_probability")
        .parse::<f64>()
        .map_err(|_| ActionLoopError::InvalidStoredState)?;
    let task_id = row
        .get::<_, Option<Uuid>>("task_id")
        .ok_or(ActionLoopError::InvalidStoredState)?;
    Ok(Some(StoredEvaluation {
        proposal_id,
        decision_id,
        robot_id: row.get("robot_id"),
        task_id,
        action: row.get("skill"),
        execution_target,
        subject_entity_id,
        intended_recipient_id,
        repairs,
        risk_group: row.get("risk_group"),
        policy_result: row.get("policy_result"),
        final_decision: row.get("final_decision"),
        authority_epoch: row.get("authority_epoch"),
        policy_version_text,
        decided_at: row.get("decided_at"),
        expires_at: row.get("expires_at"),
        input_snapshot_hash,
        belief_snapshot_hash,
        policy_version,
        planner_version,
        risk_profile_version,
        projection_version,
        adjudicator_version,
        memory: PersistedMemory {
            belief_id,
            belief_history_id,
            subject_entity_id,
            claim_ids,
            selected_owner_id: optional_uuid(row, "history_selected_owner_id")?,
            status: memory_status(&status_text)?,
            status_text,
            probability,
            projection_version: row.get("history_projection_version"),
            adjudicator_version: row.get("history_adjudicator_version"),
        },
    }))
}

fn reconstruct_trace(
    stored: &StoredEvaluation,
    procedure_runtime: Option<&ProcedureRuntime>,
) -> Result<engram_decision::DecisionTrace, ActionLoopError> {
    let decided_at_ms = unix_millis(stored.decided_at)?;
    let policy_plan = starter_policy(&stored.action, decided_at_ms)?;
    let policy_verdict = match policy_plan.verdict {
        PolicyVerdict::Allow => "ALLOW",
        PolicyVerdict::Deny => "DENY",
    };
    if stored.risk_group != policy_plan.risk_group
        || stored.policy_result != policy_verdict
        || stored.authority_epoch != authority_epoch_text(&policy_plan.authority)
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let expected_target = execution_target_for_action(
        &stored.action,
        stored
            .execution_target
            .as_ref()
            .map(ExecutionTargetReceipt::robot_id),
        procedure_runtime,
    )
    .map_err(|_| ActionLoopError::InvalidStoredState)?;
    if expected_target != stored.execution_target {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let request = DecisionRequest {
        decision_id: decision_id_value(stored.decision_id)?,
        now: UnixMillis::new(unix_millis(stored.decided_at)?),
        requested_expires_at: UnixMillis::new(unix_millis(stored.expires_at)?),
        safety: SafetyVerdict::Clear,
        proposal: ActionProposal {
            proposal_id: decision_id_value(stored.proposal_id)?,
            robot_id: decision_id_value(stored.robot_id)?,
            task_id: decision_id_value(stored.task_id)?,
            action: stored.action.clone(),
            intended_recipient_id: decision_id_value(stored.intended_recipient_id)?,
            effect_risk: policy_plan.effect_risk,
            execution_target: stored.execution_target.clone(),
        },
        policy: PolicyInput {
            verdict: policy_plan.verdict,
            version: stored.policy_version.clone(),
        },
        authority: policy_plan.authority,
        memory: decision_memory_with_versions(
            &stored.memory,
            stored.projection_version.clone(),
            stored.adjudicator_version.clone(),
        )?,
        repairs: stored.repairs,
        planner_preference: PlannerPreference::Accept,
        planner_version: stored.planner_version.clone(),
        risk_profile_version: stored.risk_profile_version.clone(),
    };
    let trace = evaluate(request).map_err(|_| ActionLoopError::InvalidStoredState)?;
    if enum_name(&trace.final_decision())? != stored.final_decision
        || trace.expires_at().value() != unix_millis(stored.expires_at)?
        || trace.input_snapshot_hash() != stored.input_snapshot_hash
        || trace.belief_snapshot_hash() != stored.belief_snapshot_hash
        || artifact_text(&stored.policy_version) != stored.policy_version_text
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(trace)
}

fn decision_memory(memory: &PersistedMemory) -> Result<MemoryInput, ActionLoopError> {
    decision_memory_with_versions(
        memory,
        artifact_version(
            "engram-state/ownership-projector",
            &memory.projection_version,
        )?,
        artifact_version(
            "engram-state/ownership-adjudicator",
            &memory.adjudicator_version,
        )?,
    )
}

fn decision_memory_with_versions(
    memory: &PersistedMemory,
    projection_version: VersionStamp,
    adjudicator_version: VersionStamp,
) -> Result<MemoryInput, ActionLoopError> {
    Ok(MemoryInput {
        snapshot_id: decision_id_value(memory.belief_history_id)?,
        belief_id: decision_id_value(memory.belief_id)?,
        belief_history_id: decision_id_value(memory.belief_history_id)?,
        subject_entity_id: decision_id_value(memory.subject_entity_id)?,
        selected_owner_id: memory
            .selected_owner_id
            .map(decision_id_value)
            .transpose()?,
        status: memory.status,
        projection_version,
        adjudicator_version,
    })
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "prototype transaction kept local until its formal task"
)]
async fn persist_evaluation(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    input: &EvaluateActionInput,
    memory: &PersistedMemory,
    proposal_id: Uuid,
    decision_id: Uuid,
    task_id: Uuid,
    evaluated_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    risk_group: &str,
    authority_epoch: &str,
    execution_target: Option<&ExecutionTargetReceipt>,
    policy_version: &VersionStamp,
    planner_version: &VersionStamp,
    risk_profile_version: &VersionStamp,
    projection_version: &VersionStamp,
    adjudicator_version: &VersionStamp,
    trace: &engram_decision::DecisionTrace,
) -> Result<(), ActionLoopError> {
    let parameters = json!({
        "subject_entity_id": input.subject_entity_id,
        "intended_recipient_id": input.intended_recipient_id,
        "robot_id": input.robot_id,
        "execution_target": execution_target,
        "repairs": input.repairs,
    });
    let expected_effects = json!([{
        "effect_type": input.action,
        "resource_id": input.subject_entity_id,
        "intended_recipient_id": input.intended_recipient_id,
        "risk_group": risk_group,
    }]);
    transaction
        .execute(
            "INSERT INTO engram.action_proposals (
                 action_proposal_id, tenant_id, site_id, robot_id, task_id,
                 skill, parameters, expected_effects, planner_version,
                 created_at, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, ARRAY[$11::text])",
            &[
                &proposal_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &store.context().actor_id,
                &task_id,
                &input.action,
                &parameters,
                &expected_effects,
                &artifact_text(planner_version),
                &evaluated_at,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    transaction
        .execute(
            "INSERT INTO engram.action_proposal_beliefs (
                 tenant_id, site_id, action_proposal_id, belief_id,
                 belief_history_id, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, ARRAY[$6::text])",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &proposal_id,
                &memory.belief_id,
                &memory.belief_history_id,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    for claim_id in &memory.claim_ids {
        transaction
            .execute(
                "INSERT INTO engram.action_proposal_claims (
                     tenant_id, site_id, action_proposal_id, claim_id, purpose_scope
                 ) VALUES ($1, $2, $3, $4, ARRAY[$5::text])",
                &[
                    &store.context().tenant_id,
                    &store.context().site_id,
                    &proposal_id,
                    claim_id,
                    &store.context().purpose.as_ref(),
                ],
            )
            .await?;
    }

    let reason_codes = trace
        .reason_codes()
        .iter()
        .map(enum_name)
        .collect::<Result<Vec<_>, _>>()?;
    let validity_estimates = json!([{
        "belief_id": memory.belief_id,
        "belief_history_id": memory.belief_history_id,
        "claim_ids": memory.claim_ids,
        "status": memory.status_text,
        "probability": memory.probability,
        "prototype_not_calibrated": true,
        "input_snapshot_hash": trace.input_snapshot_hash(),
        "belief_snapshot_hash": trace.belief_snapshot_hash(),
    }]);
    let repair_options = Value::Array(
        [
            input
                .repairs
                .inspect
                .then(|| json!({"repair_type": "INSPECT"})),
            input
                .repairs
                .ask_authorized_person
                .then(|| json!({"repair_type": "ASK"})),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    let decision_logic_version = artifact_version("engram-decision/logic", DECISION_LOGIC_VERSION)?;
    let model_versions = Value::Array(vec![
        version_receipt("policy", policy_version),
        version_receipt("planner", planner_version),
        version_receipt("risk_profile", risk_profile_version),
        version_receipt("projection", projection_version),
        version_receipt("adjudicator", adjudicator_version),
        version_receipt("decision_logic", &decision_logic_version),
    ]);
    let final_decision = enum_name(&trace.final_decision())?;
    transaction
        .execute(
            "INSERT INTO engram.authorization_decisions (
                 decision_id, tenant_id, site_id, action_proposal_id,
                 policy_result, authority_result, memtrust_result,
                 final_decision, reason_codes, risk_group, risk_budget,
                 risk_upper_bound, validity_estimates, repair_options,
                 expires_at, policy_version, authority_epoch, model_versions,
                 decided_at, purpose_scope
             ) VALUES (
                 $1, $2, $3, $4,
                 $5::text::engram.evaluation_result_kind,
                 $6::text::engram.evaluation_result_kind,
                 $7::text::engram.evaluation_result_kind,
                 $8::text::engram.decision_kind,
                 $9, $10::text::engram.risk_group_kind,
                 $11, $12, $13, $14, $15, $16,
                 $17::text::numeric, $18, $19, ARRAY[$20::text]
             )",
            &[
                &decision_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &proposal_id,
                &policy_result(trace.stages().policy),
                &authority_result(trace.stages().authority),
                &memory_result(trace.stages().memory),
                &final_decision,
                &reason_codes,
                &risk_group,
                &0.0_f64,
                &1.0_f64,
                &validity_estimates,
                &repair_options,
                &expires_at,
                &artifact_text(policy_version),
                &authority_epoch,
                &model_versions,
                &evaluated_at,
                &store.context().purpose.as_ref(),
            ],
        )
        .await?;
    Ok(())
}

fn execution_target_for_action(
    action: &str,
    robot_id: Option<&str>,
    procedure_runtime: Option<&ProcedureRuntime>,
) -> Result<Option<ExecutionTargetReceipt>, ActionLoopError> {
    if action == PROCEDURE_ID {
        let robot_id = robot_id.ok_or(ActionLoopError::InvalidInput)?;
        let procedure_runtime = procedure_runtime.ok_or(ActionLoopError::InvalidStoredState)?;
        let bound = bind_for(robot_id).map_err(|_| ActionLoopError::InvalidInput)?;
        return execution_target_for_bound(&bound, procedure_runtime).map(Some);
    }
    if robot_id.is_some() {
        return Err(ActionLoopError::InvalidInput);
    }
    Ok(None)
}

fn execution_target_for_bound(
    bound: &BoundProcedure,
    procedure_runtime: &ProcedureRuntime,
) -> Result<ExecutionTargetReceipt, ActionLoopError> {
    ExecutionTargetReceipt::new(
        bound.procedure_id(),
        bound.procedure_version(),
        bound.source_procedure_hash(),
        bound.binding_hash(),
        bound.robot_id(),
        bound.robot_manifest_version(),
        procedure_runtime.adapter_id(),
        procedure_runtime.adapter_version(),
    )
    .map_err(|_| ActionLoopError::InvalidStoredState)
}

fn stored_execution_target(
    parameters: &Value,
) -> Result<Option<ExecutionTargetReceipt>, ActionLoopError> {
    let Some(target) = parameters.get("execution_target") else {
        return Ok(None);
    };
    if target.is_null() {
        if parameters
            .get("robot_id")
            .is_some_and(|value| !value.is_null())
        {
            return Err(ActionLoopError::InvalidStoredState);
        }
        return Ok(None);
    }
    let text = |field| {
        target
            .get(field)
            .and_then(Value::as_str)
            .ok_or(ActionLoopError::InvalidStoredState)
    };
    let receipt = ExecutionTargetReceipt::new(
        text("procedure_id")?,
        text("procedure_version")?,
        text("source_procedure_hash")?,
        text("binding_hash")?,
        text("robot_id")?,
        text("robot_manifest_version")?,
        text("adapter_id")?,
        text("adapter_version")?,
    )
    .map_err(|_| ActionLoopError::InvalidStoredState)?;
    if parameters.get("robot_id").and_then(Value::as_str) != Some(receipt.robot_id()) {
        return Err(ActionLoopError::InvalidStoredState);
    }
    Ok(Some(receipt))
}

fn authority_epoch_text(authority: &AuthorityState) -> String {
    match authority {
        AuthorityState::Valid { epoch, .. } | AuthorityState::Expired { epoch, .. } => {
            epoch.value().to_string()
        }
        AuthorityState::NotRequired | AuthorityState::Missing => "0".to_owned(),
    }
}

fn starter_policy(action: &str, now_ms: u64) -> Result<StarterPolicy, ActionLoopError> {
    if action == "handoff_item" {
        Ok(StarterPolicy {
            effect_risk: EffectRisk::LowRisk,
            verdict: PolicyVerdict::Allow,
            authority: AuthorityState::NotRequired,
            risk_group: "LOW",
        })
    } else if action == PROCEDURE_ID {
        Ok(StarterPolicy {
            effect_risk: EffectRisk::Protected,
            verdict: PolicyVerdict::Allow,
            authority: AuthorityState::Valid {
                authority_id: Id::new(SIMULATED_AUTHORITY_ID)
                    .map_err(|_| ActionLoopError::InvalidStoredState)?,
                epoch: AuthorityEpoch::new(SIMULATED_AUTHORITY_EPOCH),
                expires_at: UnixMillis::new(
                    now_ms
                        .checked_add(PROTECTED_MAX_TTL_MS)
                        .ok_or(ActionLoopError::InvalidStoredState)?,
                ),
            },
            risk_group: "HIGH",
        })
    } else {
        Ok(StarterPolicy {
            effect_risk: EffectRisk::Protected,
            verdict: PolicyVerdict::Deny,
            authority: AuthorityState::Missing,
            risk_group: "HIGH",
        })
    }
}

fn artifact_version(name: &str, version: &str) -> Result<VersionStamp, ActionLoopError> {
    let hash = blake3::hash(format!("{name}\0{version}").as_bytes());
    VersionStamp::new(name, version, hash.to_hex().to_string())
        .map_err(|_| ActionLoopError::InvalidStoredState)
}

fn artifact_text(version: &VersionStamp) -> String {
    format!(
        "{}:{}@{}",
        version.name, version.version, version.content_hash
    )
}

fn version_receipt(role: &str, version: &VersionStamp) -> Value {
    json!({
        "role": role,
        "name": version.name,
        "version": version.version,
        "content_hash": version.content_hash,
    })
}

fn version_for_role(value: &Value, role: &str) -> Result<VersionStamp, ActionLoopError> {
    let receipt = value
        .as_array()
        .and_then(|receipts| {
            receipts
                .iter()
                .find(|receipt| receipt.get("role").and_then(Value::as_str) == Some(role))
        })
        .ok_or(ActionLoopError::InvalidStoredState)?;
    VersionStamp::new(
        receipt
            .get("name")
            .and_then(Value::as_str)
            .ok_or(ActionLoopError::InvalidStoredState)?,
        receipt
            .get("version")
            .and_then(Value::as_str)
            .ok_or(ActionLoopError::InvalidStoredState)?,
        receipt
            .get("content_hash")
            .and_then(Value::as_str)
            .ok_or(ActionLoopError::InvalidStoredState)?,
    )
    .map_err(|_| ActionLoopError::InvalidStoredState)
}

fn decision_id_value(value: Uuid) -> Result<Id, ActionLoopError> {
    Id::new(value.to_string()).map_err(|_| ActionLoopError::InvalidStoredState)
}

fn memory_status(value: &str) -> Result<MemoryStatus, ActionLoopError> {
    match value {
        "PROVISIONAL" => Ok(MemoryStatus::Provisional),
        "DISPUTED" => Ok(MemoryStatus::Disputed),
        "UNKNOWN" => Ok(MemoryStatus::Unknown),
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

fn policy_result(value: PolicyStageResult) -> &'static str {
    match value {
        PolicyStageResult::Allow => "ALLOW",
        PolicyStageResult::Deny => "DENY",
        PolicyStageResult::NotEvaluated => "ERROR",
    }
}

fn authority_result(value: AuthorityStageResult) -> &'static str {
    match value {
        AuthorityStageResult::NotRequired | AuthorityStageResult::Valid => "ALLOW",
        AuthorityStageResult::Missing | AuthorityStageResult::Expired => "DENY",
        AuthorityStageResult::NotEvaluated => "ERROR",
    }
}

fn memory_result(value: MemoryStageResult) -> &'static str {
    match value {
        MemoryStageResult::Use => "ALLOW",
        MemoryStageResult::Inspect => "REQUIRE_INSPECTION",
        MemoryStageResult::Ask => "REQUIRE_HUMAN",
        MemoryStageResult::Abstain => "ABSTAIN",
        MemoryStageResult::NotEvaluated => "ERROR",
    }
}

fn enum_name<T: Serialize>(value: &T) -> Result<String, ActionLoopError> {
    serde_json::to_value(value)
        .map_err(|_| ActionLoopError::InvalidStoredState)?
        .as_str()
        .map(str::to_owned)
        .ok_or(ActionLoopError::InvalidStoredState)
}

fn json_uuid(value: &Value, field: &str) -> Result<Uuid, ActionLoopError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .and_then(|value| value.parse().ok())
        .ok_or(ActionLoopError::InvalidStoredState)
}

fn json_bool(value: &Value, path: &[&str]) -> Result<bool, ActionLoopError> {
    path.iter()
        .try_fold(value, |current, key| current.get(*key))
        .and_then(Value::as_bool)
        .ok_or(ActionLoopError::InvalidStoredState)
}

fn required_uuid(row: &Row, column: &str) -> Result<Uuid, ActionLoopError> {
    row.get::<_, String>(column)
        .parse()
        .map_err(|_| ActionLoopError::InvalidStoredState)
}

fn optional_uuid(row: &Row, column: &str) -> Result<Option<Uuid>, ActionLoopError> {
    row.get::<_, Option<String>>(column)
        .map(|value| {
            value
                .parse()
                .map_err(|_| ActionLoopError::InvalidStoredState)
        })
        .transpose()
}

fn unix_millis(value: DateTime<Utc>) -> Result<u64, ActionLoopError> {
    u64::try_from(value.timestamp_millis()).map_err(|_| ActionLoopError::InvalidStoredState)
}

fn datetime_from_millis(value: u64) -> Result<DateTime<Utc>, ActionLoopError> {
    i64::try_from(value)
        .ok()
        .and_then(|value| Utc.timestamp_millis_opt(value).single())
        .ok_or(ActionLoopError::InvalidStoredState)
}

fn format_time(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub(crate) fn parse_action_time(value: &str) -> Option<DateTime<Utc>> {
    let parsed = DateTime::parse_from_rfc3339(value)
        .ok()?
        .with_timezone(&Utc);
    (parsed.timestamp_subsec_nanos() % 1_000_000 == 0).then_some(parsed)
}

pub(crate) fn parse_outcome_status(value: &str) -> Option<OutcomeStatus> {
    match value {
        "STARTED" => Some(OutcomeStatus::Started),
        "SUCCEEDED" => Some(OutcomeStatus::Succeeded),
        "FAILED" => Some(OutcomeStatus::Failed),
        "CANCELLED" => Some(OutcomeStatus::Cancelled),
        "OUTCOME_UNKNOWN" => Some(OutcomeStatus::OutcomeUnknown),
        _ => None,
    }
}

pub(crate) const fn rejection_reason_code(reason: CommitRejectionReason) -> &'static str {
    match reason {
        CommitRejectionReason::DecisionNotExecutable => "DECISION_NOT_EXECUTABLE",
        CommitRejectionReason::DecisionExpired => "DECISION_EXPIRED",
        CommitRejectionReason::HardwareSafetyDenied => "HARDWARE_SAFETY_DENIED",
        CommitRejectionReason::EmergencyStopActive => "EMERGENCY_STOP_ACTIVE",
        CommitRejectionReason::PolicyDenied => "POLICY_DENIED",
        CommitRejectionReason::PolicyVersionChanged => "POLICY_VERSION_CHANGED",
        CommitRejectionReason::AuthorityMissing => "AUTHORITY_MISSING",
        CommitRejectionReason::AuthorityExpired => "AUTHORITY_EXPIRED",
        CommitRejectionReason::AuthorityEpochChanged => "AUTHORITY_EPOCH_CHANGED",
        CommitRejectionReason::AuthoritySnapshotChanged => "AUTHORITY_SNAPSHOT_CHANGED",
        CommitRejectionReason::BeliefSnapshotChanged => "BELIEF_SNAPSHOT_CHANGED",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(robot_id: &str) -> ExecuteProcedureInput {
        ExecuteProcedureInput {
            proposal_id: Uuid::parse_str("01940000-0000-7000-8000-000000000801")
                .expect("fixture UUID is valid"),
            decision_id: Uuid::parse_str("01940000-0000-7000-8000-000000000901")
                .expect("fixture UUID is valid"),
            robot_id: robot_id.to_owned(),
            idempotency_key: "stable-procedure-run".to_owned(),
        }
    }

    fn terminal_receipt(execution_id: Uuid) -> ExecuteProcedureResponse {
        ExecuteProcedureResponse {
            capability: "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT".to_owned(),
            replayed: true,
            runtime_replayed: true,
            idempotency_key: "stable-procedure-run".to_owned(),
            proposal_id: Uuid::parse_str("01940000-0000-7000-8000-000000000801")
                .expect("fixture UUID is valid"),
            decision_id: Uuid::parse_str("01940000-0000-7000-8000-000000000901")
                .expect("fixture UUID is valid"),
            execution_id,
            procedure_id: PROCEDURE_ID.to_owned(),
            procedure_version: "7".to_owned(),
            source_procedure_hash: "a".repeat(64),
            robot_id: "robot_b".to_owned(),
            robot_manifest_version: "manifest-b5".to_owned(),
            adapter_id: "engram-sim/process-fixture".to_owned(),
            adapter_version: "v4".to_owned(),
            binding_hash: "b".repeat(64),
            status: "CANCELLED".to_owned(),
            operator_projection: Some(ProcedureOperatorProjection {
                schema_version: 1,
                revision: 0,
                termination: ProcedureOperatorTermination::SafeStopped {
                    cancellation_id: "01940000-0000-7000-8000-000000000703".to_owned(),
                    evidence_ref: "fixture://safe-stop".to_owned(),
                },
                effect_verdict_at_termination: ProcedureEffectVerdict::Unknown,
                effects: [
                    "identity_verified($item)",
                    "held($item)",
                    "robot_at($destination)",
                    "located_in($item,$destination)",
                ]
                .into_iter()
                .enumerate()
                .map(|(index, effect)| ProcedureOperatorEffect {
                    sequence: u32::try_from(index + 1).expect("fixture effect count fits u32"),
                    effect: effect.to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED".to_owned(),
                    evidence_refs: Vec::new(),
                })
                .collect(),
                compensation: ProcedureCompensationProjection {
                    needed: "UNKNOWN".to_owned(),
                    reason_codes: vec![
                        "EFFECTS_UNRESOLVED".to_owned(),
                        "NO_COMPENSATION_POLICY_DECISION".to_owned(),
                    ],
                    action_authorized: false,
                },
                late_evidence: ProcedureLateEvidenceProjection {
                    apply_as: "APPEND_AND_REPROJECT".to_owned(),
                    fresh_authorization_required: true,
                    may_change: vec![
                        "EFFECT_VERDICTS".to_owned(),
                        "COMPENSATION_NEEDED".to_owned(),
                        "CURRENT_ASSURANCE".to_owned(),
                    ],
                    cannot_change: vec![
                        "ACTION_OUTCOME_STATUS".to_owned(),
                        "EXECUTION_HISTORY".to_owned(),
                        "RECORDED_TERMINATION".to_owned(),
                    ],
                },
            }),
            steps: Vec::new(),
            outcome: ProcedureOutcomeResponse {
                outcome_id: Uuid::parse_str("01940000-0000-7000-8000-000000000902")
                    .expect("fixture UUID is valid"),
                status: "CANCELLED".to_owned(),
                started_at: "2026-08-05T00:00:00.000Z".to_owned(),
                ended_at: "2026-08-05T00:00:01.000Z".to_owned(),
                observed_effects: Vec::new(),
                evidence_refs: vec!["fixture://safe-stop".to_owned()],
            },
        }
    }

    fn progress_response() -> ProcedureProgressResponse {
        ProcedureProgressResponse {
            source: "ROBOT_LOCAL",
            provisional: true,
            version: "0".to_owned(),
            items: Vec::new(),
        }
    }

    #[test]
    fn new_terminal_execute_json_exposes_operator_projection() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");

        let wire = serde_json::to_value(terminal_receipt(execution_id))
            .expect("terminal execute response serializes");

        assert_eq!(
            wire.pointer("/operator_projection"),
            Some(&json!({
                "schema_version": 1,
                "revision": 0,
                "termination": {
                    "kind": "SAFE_STOPPED",
                    "cancellation_id": "01940000-0000-7000-8000-000000000703",
                    "evidence_ref": "fixture://safe-stop"
                },
                "effect_verdict_at_termination": "UNKNOWN",
                "effects": [
                    {
                        "sequence": 1,
                        "effect": "identity_verified($item)",
                        "expected": true,
                        "verdict": "UNKNOWN",
                        "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                        "evidence_refs": []
                    },
                    {
                        "sequence": 2,
                        "effect": "held($item)",
                        "expected": true,
                        "verdict": "UNKNOWN",
                        "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                        "evidence_refs": []
                    },
                    {
                        "sequence": 3,
                        "effect": "robot_at($destination)",
                        "expected": true,
                        "verdict": "UNKNOWN",
                        "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                        "evidence_refs": []
                    },
                    {
                        "sequence": 4,
                        "effect": "located_in($item,$destination)",
                        "expected": true,
                        "verdict": "UNKNOWN",
                        "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                        "evidence_refs": []
                    }
                ],
                "compensation": {
                    "needed": "UNKNOWN",
                    "reason_codes": [
                        "EFFECTS_UNRESOLVED",
                        "NO_COMPENSATION_POLICY_DECISION"
                    ],
                    "action_authorized": false
                },
                "late_evidence": {
                    "apply_as": "APPEND_AND_REPROJECT",
                    "fresh_authorization_required": true,
                    "may_change": [
                        "EFFECT_VERDICTS",
                        "COMPENSATION_NEEDED",
                        "CURRENT_ASSURANCE"
                    ],
                    "cannot_change": [
                        "ACTION_OUTCOME_STATUS",
                        "EXECUTION_HISTORY",
                        "RECORDED_TERMINATION"
                    ]
                }
            }))
        );
    }

    #[test]
    fn safe_stop_projection_keeps_achieved_prefix_and_appends_unexpected_effects() {
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let cancellation_id = "01940000-0000-7000-8000-000000000703";
        let safe_stop_evidence = "fixture://safe-stop";
        let trace = vec![
            ProcedureRunEvent::Step {
                sequence: 1,
                slot: "inspect_item".to_owned(),
                skill_id: "depth_inspect".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: true,
                observed_effects: vec![
                    "identity_verified($item)".to_owned(),
                    "object_shifted($item)".to_owned(),
                ],
                evidence_refs: vec!["fixture://inspect/1".to_owned()],
                failure_code: None,
            },
            ProcedureRunEvent::Step {
                sequence: 2,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: false,
                observed_effects: vec!["gripper_contact($item)".to_owned()],
                evidence_refs: vec!["fixture://grasp/1".to_owned()],
                failure_code: Some("grasp_failed".to_owned()),
            },
            ProcedureRunEvent::SafeStop {
                sequence: 3,
                cancellation_id: cancellation_id.to_owned(),
                evidence_ref: safe_stop_evidence.to_owned(),
            },
        ];
        let observed_effects = vec![
            "identity_verified($item)".to_owned(),
            "object_shifted($item)".to_owned(),
            "gripper_contact($item)".to_owned(),
            "identity_verified($item)".to_owned(),
        ];

        let projection = procedure_operator_projection(
            &bound,
            &ProcedureRunTermination::SafeStopped {
                cancellation_id: cancellation_id.to_owned(),
                evidence_ref: safe_stop_evidence.to_owned(),
            },
            ProcedureEffectVerdict::Unknown,
            &trace,
            &observed_effects,
        )
        .expect("safe-stopped prefix projects");

        let wire = serde_json::to_value(projection).expect("operator projection serializes");
        assert_eq!(
            wire["effects"],
            json!([
                {
                    "sequence": 1, "effect": "identity_verified($item)", "expected": true,
                    "verdict": "ACHIEVED", "reason_code": "EXPECTED_EFFECT_OBSERVED",
                    "evidence_refs": ["fixture://inspect/1"]
                },
                {
                    "sequence": 2, "effect": "held($item)", "expected": true,
                    "verdict": "UNKNOWN", "reason_code": "EFFECT_EVIDENCE_UNRESOLVED",
                    "evidence_refs": ["fixture://grasp/1"]
                },
                {
                    "sequence": 3, "effect": "robot_at($destination)", "expected": true,
                    "verdict": "UNKNOWN", "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                    "evidence_refs": []
                },
                {
                    "sequence": 4, "effect": "located_in($item,$destination)", "expected": true,
                    "verdict": "UNKNOWN", "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                    "evidence_refs": []
                },
                {
                    "sequence": 5, "effect": "object_shifted($item)", "expected": false,
                    "verdict": "ACHIEVED", "reason_code": "UNEXPECTED_EFFECT_OBSERVED",
                    "evidence_refs": ["fixture://inspect/1"]
                },
                {
                    "sequence": 6, "effect": "gripper_contact($item)", "expected": false,
                    "verdict": "ACHIEVED", "reason_code": "UNEXPECTED_EFFECT_OBSERVED",
                    "evidence_refs": ["fixture://grasp/1"]
                }
            ])
        );
        assert_eq!(
            wire.pointer("/compensation/reason_codes"),
            Some(&json!([
                "ACHIEVED_EFFECTS_REMAIN",
                "EFFECTS_UNRESOLVED",
                "NO_COMPENSATION_POLICY_DECISION"
            ]))
        );
    }

    #[test]
    fn conflicting_expected_observation_stays_unknown_in_operator_projection() {
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let trace = vec![ProcedureRunEvent::Step {
            sequence: 1,
            slot: "grasp".to_owned(),
            skill_id: "vacuum_pick".to_owned(),
            skill_version: "1".to_owned(),
            attempt: 1,
            succeeded: false,
            observed_effects: vec!["held($item)".to_owned()],
            evidence_refs: vec!["fixture://grasp/conflict".to_owned()],
            failure_code: Some("reported_failure".to_owned()),
        }];

        let projection = procedure_operator_projection(
            &bound,
            &ProcedureRunTermination::Completed,
            ProcedureEffectVerdict::Unknown,
            &trace,
            &["held($item)".to_owned()],
        )
        .expect("conflicting evidence projects conservatively");

        assert_eq!(projection.effects[1].effect, "held($item)");
        assert_eq!(projection.effects[1].verdict, "UNKNOWN");
        assert_eq!(
            projection.effects[1].reason_code,
            "EFFECT_EVIDENCE_UNRESOLVED"
        );
        assert_eq!(
            projection.effects[1].evidence_refs,
            ["fixture://grasp/conflict"]
        );
        assert_eq!(
            projection.compensation.reason_codes,
            ["EFFECTS_UNRESOLVED", "NO_COMPENSATION_POLICY_DECISION"]
        );
    }

    #[test]
    fn terminal_reconnect_returns_the_exact_stored_operator_projection() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let receipt = terminal_receipt(execution_id);
        let expected = serde_json::to_value(
            receipt
                .operator_projection
                .as_ref()
                .expect("new terminal receipt has an operator projection"),
        )
        .expect("operator projection serializes");

        let reconnect = serde_json::to_value(terminal_procedure_session(receipt, None, 3))
            .expect("terminal reconnect serializes");

        assert_eq!(
            reconnect.pointer("/state/receipt/operator_projection"),
            Some(&expected)
        );
    }

    #[test]
    fn legacy_stored_terminal_response_round_trips_without_operator_projection() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let mut legacy = serde_json::to_value(terminal_receipt(execution_id))
            .expect("fixture receipt serializes");
        legacy
            .as_object_mut()
            .expect("fixture receipt is an object")
            .remove("operator_projection");

        let decoded = serde_json::from_value::<ExecuteProcedureResponse>(legacy.clone())
            .expect("legacy immutable response receipt still deserializes");

        assert!(decoded.operator_projection.is_none());
        assert_eq!(
            serde_json::to_value(decoded).expect("legacy response reserializes"),
            legacy
        );

        let mut explicit_null = legacy;
        explicit_null
            .as_object_mut()
            .expect("fixture receipt is an object")
            .insert("operator_projection".to_owned(), Value::Null);
        assert!(
            serde_json::from_value::<ExecuteProcedureResponse>(explicit_null).is_err(),
            "an explicit null projection is malformed, not a legacy omission",
        );
    }

    #[test]
    fn stored_projection_must_match_the_runtime_derived_projection() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let receipt = terminal_receipt(execution_id);
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let cancellation_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        assert_eq!(
            validate_stored_operator_projection_shape(&receipt, &bound, Some(cancellation_id),),
            Ok(())
        );
        let expected = receipt
            .operator_projection
            .as_ref()
            .expect("new terminal receipt has a projection")
            .clone();

        assert_eq!(
            validate_stored_operator_projection(Some(&expected), &expected),
            Ok(())
        );
        assert_eq!(
            validate_stored_operator_projection(None, &expected),
            Ok(()),
            "a truly absent field remains the explicit legacy compatibility path",
        );

        let mut unauthorized = expected.clone();
        unauthorized.compensation.action_authorized = true;
        assert_eq!(
            validate_stored_operator_projection(Some(&unauthorized), &expected),
            Err(ActionLoopError::InvalidStoredState),
        );
        let mut unauthorized_receipt = receipt.clone();
        unauthorized_receipt
            .operator_projection
            .as_mut()
            .expect("fixture projection exists")
            .compensation
            .action_authorized = true;
        assert_eq!(
            validate_stored_operator_projection_shape(
                &unauthorized_receipt,
                &bound,
                Some(cancellation_id),
            ),
            Err(ActionLoopError::InvalidStoredState),
        );

        let mut weakened_fresh_authorization = expected.clone();
        weakened_fresh_authorization
            .late_evidence
            .fresh_authorization_required = false;
        assert_eq!(
            validate_stored_operator_projection(Some(&weakened_fresh_authorization), &expected,),
            Err(ActionLoopError::InvalidStoredState),
        );
    }

    #[test]
    fn stored_projection_rejects_conflict_only_effect_promoted_to_achieved() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let cancellation_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let mut receipt = terminal_receipt(execution_id);
        let effect = "identity_verified($item)".to_owned();
        let evidence_ref = "fixture://conflicting-observation".to_owned();
        receipt.steps.push(ProcedureStepResponse {
            sequence: 1,
            slot: "inspect_item".to_owned(),
            skill_id: "depth_inspect".to_owned(),
            skill_version: "1".to_owned(),
            status: "FAILED".to_owned(),
            expected_effect: effect.clone(),
            observed_effects: vec![effect.clone()],
            checkpoint: None,
            recovery: None,
        });
        receipt.outcome.observed_effects.push(effect);
        receipt
            .outcome
            .evidence_refs
            .insert(0, evidence_ref.clone());
        let projection = receipt
            .operator_projection
            .as_mut()
            .expect("fixture projection exists");
        projection.effects[0].verdict = "ACHIEVED".to_owned();
        projection.effects[0].reason_code = "EXPECTED_EFFECT_OBSERVED".to_owned();
        projection.effects[0].evidence_refs.push(evidence_ref);
        projection
            .compensation
            .reason_codes
            .insert(0, "ACHIEVED_EFFECTS_REMAIN".to_owned());

        assert_eq!(
            validate_stored_operator_projection_shape(&receipt, &bound, Some(cancellation_id)),
            Err(ActionLoopError::InvalidStoredState),
        );
    }

    #[test]
    fn achieved_aggregate_requires_every_expected_effect_to_be_achieved() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let cancellation_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let mut receipt = terminal_receipt(execution_id);
        receipt
            .operator_projection
            .as_mut()
            .expect("fixture projection exists")
            .effect_verdict_at_termination = ProcedureEffectVerdict::Achieved;

        assert_eq!(
            validate_stored_operator_projection_shape(&receipt, &bound, Some(cancellation_id)),
            Err(ActionLoopError::InvalidStoredState),
        );
        assert_eq!(
            procedure_operator_projection(
                &bound,
                &ProcedureRunTermination::SafeStopped {
                    cancellation_id: cancellation_id.to_string(),
                    evidence_ref: "fixture://safe-stop".to_owned(),
                },
                ProcedureEffectVerdict::Achieved,
                &[],
                &[],
            ),
            Err(ActionLoopError::InvalidStoredState),
        );
    }

    #[test]
    fn stored_projection_rejects_unobserved_effect_matrix_drift() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let cancellation_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let base = terminal_receipt(execution_id);

        let mut unattempted = base.clone();
        unattempted
            .operator_projection
            .as_mut()
            .expect("fixture projection exists")
            .effects[2]
            .reason_code = "EFFECT_EVIDENCE_UNRESOLVED".to_owned();
        assert_eq!(
            validate_stored_operator_projection_shape(&unattempted, &bound, Some(cancellation_id),),
            Err(ActionLoopError::InvalidStoredState),
        );

        let mut attempted = base.clone();
        attempted.steps.push(ProcedureStepResponse {
            sequence: 1,
            slot: "grasp".to_owned(),
            skill_id: "vacuum_pick".to_owned(),
            skill_version: "1".to_owned(),
            status: "FAILED".to_owned(),
            expected_effect: "held($item)".to_owned(),
            observed_effects: Vec::new(),
            checkpoint: None,
            recovery: None,
        });
        assert_eq!(
            validate_stored_operator_projection_shape(&attempted, &bound, Some(cancellation_id),),
            Err(ActionLoopError::InvalidStoredState),
        );

        let mut completed_unknown = base;
        completed_unknown.status = "OUTCOME_UNKNOWN".to_owned();
        completed_unknown.outcome.status = "OUTCOME_UNKNOWN".to_owned();
        let projection = completed_unknown
            .operator_projection
            .as_mut()
            .expect("fixture projection exists");
        projection.termination = ProcedureOperatorTermination::Completed;
        assert_eq!(
            validate_stored_operator_projection_shape(&completed_unknown, &bound, None),
            Err(ActionLoopError::InvalidStoredState),
        );
    }

    #[test]
    fn completed_projection_uses_the_conclusion_for_missing_expected_effects() {
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let achieved_prefix = vec!["identity_verified($item)".to_owned()];
        let achieved_trace = bound
            .bindings()
            .iter()
            .enumerate()
            .map(|(index, binding)| ProcedureRunEvent::Step {
                sequence: u32::try_from(index + 1).expect("fixture sequence fits u32"),
                slot: binding.slot().to_owned(),
                skill_id: binding.skill_id().to_owned(),
                skill_version: binding.skill_version().to_owned(),
                attempt: 1,
                succeeded: true,
                observed_effects: vec![binding.required_effect().to_owned()],
                evidence_refs: Vec::new(),
                failure_code: None,
            })
            .collect::<Vec<_>>();

        let not_achieved = procedure_operator_projection(
            &bound,
            &ProcedureRunTermination::Completed,
            ProcedureEffectVerdict::NotAchieved,
            &achieved_trace[..1],
            &achieved_prefix,
        )
        .expect("completed failure projects");
        assert_eq!(not_achieved.effects[0].verdict, "ACHIEVED");
        assert_eq!(not_achieved.effects[1].verdict, "NOT_ACHIEVED");
        assert_eq!(
            not_achieved.effects[1].reason_code,
            "EXPECTED_EFFECT_NOT_ACHIEVED"
        );

        let unknown = procedure_operator_projection(
            &bound,
            &ProcedureRunTermination::Completed,
            ProcedureEffectVerdict::Unknown,
            &achieved_trace[..1],
            &achieved_prefix,
        )
        .expect("completed unknown effect quality projects");
        assert_eq!(unknown.effects[1].verdict, "UNKNOWN");
        assert_eq!(unknown.effects[1].reason_code, "EFFECT_EVIDENCE_UNRESOLVED");

        assert_eq!(
            procedure_operator_projection(
                &bound,
                &ProcedureRunTermination::Completed,
                ProcedureEffectVerdict::Achieved,
                &achieved_trace[..1],
                &achieved_prefix,
            ),
            Err(ActionLoopError::InvalidStoredState),
            "an achieved conclusion cannot omit an expected effect",
        );

        let all_expected = bound
            .bindings()
            .iter()
            .map(|binding| binding.required_effect().to_owned())
            .collect::<Vec<_>>();
        let achieved = procedure_operator_projection(
            &bound,
            &ProcedureRunTermination::Completed,
            ProcedureEffectVerdict::Achieved,
            &achieved_trace,
            &all_expected,
        )
        .expect("completed achieved effects project");
        assert!(achieved
            .effects
            .iter()
            .all(|effect| effect.expected && effect.verdict == "ACHIEVED"));

        let aggregate_unknown = procedure_operator_projection(
            &bound,
            &ProcedureRunTermination::Completed,
            ProcedureEffectVerdict::Unknown,
            &achieved_trace,
            &all_expected,
        )
        .expect("unmapped aggregate uncertainty remains visible beyond named effects");
        assert!(aggregate_unknown
            .effects
            .iter()
            .all(|effect| effect.verdict == "ACHIEVED"));
        assert_eq!(
            aggregate_unknown.compensation.reason_codes,
            [
                "ACHIEVED_EFFECTS_REMAIN",
                "EFFECTS_UNRESOLVED",
                "NO_COMPENSATION_POLICY_DECISION",
            ]
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "prototype procedure state-machine scenario kept local until its formal task"
    )]
    fn cancelled_projection_preserves_completed_failed_and_unattempted_steps() {
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let trace = vec![
            ProcedureRunEvent::Step {
                sequence: 1,
                slot: "inspect_item".to_owned(),
                skill_id: "depth_inspect".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: true,
                observed_effects: vec![
                    "identity_verified($item)".to_owned(),
                    "identity_verified($item)".to_owned(),
                ],
                evidence_refs: Vec::new(),
                failure_code: None,
            },
            ProcedureRunEvent::Step {
                sequence: 2,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: false,
                observed_effects: vec!["gripper_contact($item)".to_owned()],
                evidence_refs: Vec::new(),
                failure_code: Some("grasp_failed".to_owned()),
            },
            ProcedureRunEvent::Recovery {
                sequence: 3,
                failure_code: "grasp_failed".to_owned(),
                actions: vec!["reobserve".to_owned(), "alternative_grasp".to_owned()],
            },
            ProcedureRunEvent::Step {
                sequence: 4,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 2,
                succeeded: true,
                observed_effects: vec![
                    "held($item)".to_owned(),
                    "gripper_contact($item)".to_owned(),
                ],
                evidence_refs: Vec::new(),
                failure_code: None,
            },
            ProcedureRunEvent::Checkpoint {
                sequence: 5,
                after_slot: "grasp".to_owned(),
                expected_effect: "held($item)".to_owned(),
                passed: true,
            },
            ProcedureRunEvent::Step {
                sequence: 6,
                slot: "navigate".to_owned(),
                skill_id: "omni_nav".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: false,
                observed_effects: vec![
                    "robot_near($destination)".to_owned(),
                    "robot_near($destination)".to_owned(),
                ],
                evidence_refs: Vec::new(),
                failure_code: Some("path_blocked".to_owned()),
            },
            ProcedureRunEvent::SafeStop {
                sequence: 7,
                cancellation_id: "01940000-0000-7000-8000-000000000703".to_owned(),
                evidence_ref: "fixture://safe-stop".to_owned(),
            },
        ];

        let steps =
            project_procedure_steps_from_trace(&bound, &trace, ProcedureRunStatus::Cancelled)
                .expect("valid fixture trace projects");

        assert_eq!(
            steps
                .iter()
                .map(|step| step.status.as_str())
                .collect::<Vec<_>>(),
            ["SUCCEEDED", "RECOVERED", "FAILED", "CANCELLED"]
        );
        assert_eq!(steps[0].observed_effects, ["identity_verified($item)"]);
        assert_eq!(
            steps[1].observed_effects,
            ["gripper_contact($item)", "held($item)"]
        );
        assert_eq!(steps[1].checkpoint.as_deref(), Some("held($item)"));
        assert_eq!(
            steps[1].recovery,
            Some(ProcedureRecoveryResponse {
                failure_code: "GRASP_FAILED".to_owned(),
                action: "alternative_grasp".to_owned(),
                attempt: 1,
                bounded: true,
            })
        );
        assert_eq!(steps[2].observed_effects, ["robot_near($destination)"]);
        assert!(steps[3].observed_effects.is_empty());
        let canonical_effects = vec![
            "identity_verified($item)".to_owned(),
            "gripper_contact($item)".to_owned(),
            "held($item)".to_owned(),
            "robot_near($destination)".to_owned(),
        ];
        assert!(procedure_step_effects_match_receipt(
            &steps,
            &canonical_effects
        ));
        let mut reordered_effects = canonical_effects;
        reordered_effects.swap(1, 2);
        assert!(!procedure_step_effects_match_receipt(
            &steps,
            &reordered_effects
        ));
    }

    #[test]
    fn failed_retry_keeps_recovery_bound_to_the_first_attempt() {
        let bound = bind_for("robot_b").expect("fixture procedure binds");
        let trace = vec![
            ProcedureRunEvent::Step {
                sequence: 1,
                slot: "inspect_item".to_owned(),
                skill_id: "depth_inspect".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: true,
                observed_effects: vec!["identity_verified($item)".to_owned()],
                evidence_refs: Vec::new(),
                failure_code: None,
            },
            ProcedureRunEvent::Step {
                sequence: 2,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 1,
                succeeded: false,
                observed_effects: vec!["gripper_contact($item)".to_owned()],
                evidence_refs: Vec::new(),
                failure_code: Some("grasp_failed".to_owned()),
            },
            ProcedureRunEvent::Recovery {
                sequence: 3,
                failure_code: "grasp_failed".to_owned(),
                actions: vec!["reobserve".to_owned(), "alternative_grasp".to_owned()],
            },
            ProcedureRunEvent::Step {
                sequence: 4,
                slot: "grasp".to_owned(),
                skill_id: "vacuum_pick".to_owned(),
                skill_version: "1".to_owned(),
                attempt: 2,
                succeeded: false,
                observed_effects: vec!["object_shifted($item)".to_owned()],
                evidence_refs: Vec::new(),
                failure_code: Some("grasp_failed".to_owned()),
            },
            ProcedureRunEvent::SafeStop {
                sequence: 5,
                cancellation_id: "01940000-0000-7000-8000-000000000703".to_owned(),
                evidence_ref: "fixture://safe-stop".to_owned(),
            },
        ];

        let steps =
            project_procedure_steps_from_trace(&bound, &trace, ProcedureRunStatus::Cancelled)
                .expect("valid cancelled retry trace projects");

        assert_eq!(steps[1].status, "FAILED");
        assert_eq!(
            steps[1].recovery,
            Some(ProcedureRecoveryResponse {
                failure_code: "GRASP_FAILED".to_owned(),
                action: "alternative_grasp".to_owned(),
                attempt: 1,
                bounded: true,
            })
        );
        assert_eq!(
            steps[1].observed_effects,
            ["gripper_contact($item)", "object_shifted($item)"]
        );
    }

    #[test]
    fn idempotency_keys_are_exact_and_bounded() {
        assert!(valid_idempotency_key("stable-procedure-run"));
        assert!(valid_idempotency_key(&"x".repeat(128)));
        assert!(!valid_idempotency_key(""));
        assert!(!valid_idempotency_key(" padded"));
        assert!(!valid_idempotency_key(&"x".repeat(129)));
        assert!(!valid_idempotency_key("embedded\0nul"));
    }

    #[test]
    fn cancellation_reasons_are_exact_and_bounded() {
        assert!(valid_cancel_reason("operator_requested"));
        assert!(valid_cancel_reason(&"x".repeat(256)));
        assert!(!valid_cancel_reason(""));
        assert!(!valid_cancel_reason(" padded"));
        assert!(!valid_cancel_reason(&"x".repeat(257)));
        assert!(!valid_cancel_reason("embedded\0nul"));
    }

    #[test]
    fn receiptless_reconciliation_replays_the_exact_central_cancel_intent() {
        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");

        assert_eq!(
            existing_runtime_invocation(
                Some(cancel_request_id),
                Some("operator requested exact reason"),
            ),
            Ok(ExistingRuntimeInvocation::RequestCancel {
                cancel_request_id,
                reason: "operator requested exact reason".to_owned(),
            })
        );
        assert_eq!(
            existing_runtime_invocation(None, None),
            Ok(ExistingRuntimeInvocation::Observe)
        );
        assert_eq!(
            existing_runtime_invocation(Some(cancel_request_id), None),
            Err(ActionLoopError::InvalidStoredState)
        );
    }

    fn started_lifecycle_history() -> Vec<ProcessLifecycleEvent> {
        vec![ProcessLifecycleEvent::Started {
            sequence: 1,
            timestamp_unix_millis: 1_000,
        }]
    }

    fn stopped_lifecycle_history(
        cancellation_id: Uuid,
        reason: &str,
    ) -> Vec<ProcessLifecycleEvent> {
        vec![
            started_lifecycle_history()[0].clone(),
            ProcessLifecycleEvent::StopRequested {
                sequence: 2,
                timestamp_unix_millis: 2_000,
                cancellation_id: cancellation_id.to_string(),
                reason: reason.to_owned(),
            },
        ]
    }

    fn completed_lifecycle_history() -> Vec<ProcessLifecycleEvent> {
        vec![
            started_lifecycle_history()[0].clone(),
            ProcessLifecycleEvent::Completed {
                sequence: 2,
                timestamp_unix_millis: 2_000,
            },
        ]
    }

    fn assert_cancel_history_drift_rejected(
        cancel_request_id: Uuid,
        other_cancel_request_id: Uuid,
    ) {
        for (observed_id, observed_reason, phase) in [
            (
                cancel_request_id,
                "drifted reason",
                ProcessRunPhase::Terminal(ProcedureRunStatus::Cancelled),
            ),
            (
                other_cancel_request_id,
                "operator requested exact reason",
                ProcessRunPhase::StopRequested,
            ),
        ] {
            assert_eq!(
                reconcile_observed_cancel_intent(
                    None,
                    None,
                    Some(cancel_request_id),
                    Some("operator requested exact reason"),
                    phase,
                    &stopped_lifecycle_history(observed_id, observed_reason),
                ),
                Err(ActionLoopError::InvalidStoredState)
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "prototype procedure state-machine scenario kept local until its formal task"
    )]
    fn reconnect_refreshes_a_cancel_committed_after_its_initial_snapshot() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let other_cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000704").expect("fixture UUID is valid");
        let running_history = started_lifecycle_history();
        let stopped_history =
            stopped_lifecycle_history(cancel_request_id, "operator requested exact reason");

        // Interleaving: reconnect prepared with no intent, then cancellation committed after a
        // RUNNING observation. The response must expose that durable request even though the
        // robot-local STOP_REQUESTED event was not in the stale snapshot.
        let refreshed = reconcile_observed_cancel_intent(
            None,
            None,
            Some(cancel_request_id),
            Some("operator requested exact reason"),
            ProcessRunPhase::Running,
            &running_history,
        )
        .expect("the post-runtime central refresh wins the running race");
        let cancellation_pending = procedure_session_response_with_cancel(
            execution_id,
            ProcessRunPhase::Running,
            1,
            refreshed,
            Some(progress_response()),
        )
        .expect("the stale running observation exposes durable cancellation");
        let cancellation_pending =
            serde_json::to_value(cancellation_pending).expect("pending cancellation serializes");
        assert_eq!(
            cancellation_pending.pointer("/state/kind"),
            Some(&json!("CANCEL_REQUESTED"))
        );
        assert_eq!(
            cancellation_pending.pointer("/state/cursor"),
            Some(&json!("1"))
        );
        assert_eq!(
            cancellation_pending.pointer("/state/cancel_request_id"),
            Some(&json!(cancel_request_id))
        );
        assert_eq!(
            cancellation_pending.pointer("/state/progress/version"),
            Some(&json!("0"))
        );

        // If the runtime also observed the exact request, project STOP_REQUESTED at cursor 2.
        let refreshed = reconcile_observed_cancel_intent(
            None,
            None,
            Some(cancel_request_id),
            Some("operator requested exact reason"),
            ProcessRunPhase::StopRequested,
            &stopped_history,
        )
        .expect("the post-runtime central refresh wins the race");
        let stop_requested = procedure_session_response_with_cancel(
            execution_id,
            ProcessRunPhase::StopRequested,
            2,
            refreshed,
            Some(progress_response()),
        )
        .expect("stop-requested state projects");
        assert_eq!(
            serde_json::to_value(stop_requested)
                .expect("stop-requested race response serializes")
                .pointer("/state/cancel_request_id"),
            Some(&json!(cancel_request_id))
        );

        let refreshed = reconcile_observed_cancel_intent(
            None,
            None,
            Some(cancel_request_id),
            Some("operator requested exact reason"),
            ProcessRunPhase::Terminal(ProcedureRunStatus::Cancelled),
            &stopped_history,
        )
        .expect("terminal cancellation uses the same durable refresh");
        let terminal = terminal_procedure_session(terminal_receipt(execution_id), refreshed, 3);
        assert_eq!(
            serde_json::to_value(terminal)
                .expect("terminal race response serializes")
                .pointer("/state/cancel_request_id"),
            Some(&json!(cancel_request_id))
        );
        assert_eq!(
            reconcile_observed_cancel_intent(
                None,
                None,
                None,
                None,
                ProcessRunPhase::StopRequested,
                &stopped_history,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
        assert_eq!(
            reconcile_observed_cancel_intent(
                None,
                None,
                Some(cancel_request_id),
                Some("operator requested exact reason"),
                ProcessRunPhase::Terminal(ProcedureRunStatus::Succeeded),
                &completed_lifecycle_history(),
            ),
            Ok(Some(cancel_request_id)),
        );
        assert_cancel_history_drift_rejected(cancel_request_id, other_cancel_request_id);
    }

    #[test]
    fn private_runtime_timestamps_are_bounded_by_commit_and_observation() {
        let committed_at = datetime_from_millis(1_000).expect("fixture time is valid");
        let observed_start = datetime_from_millis(1_100).expect("fixture time is valid");
        let observed_end = datetime_from_millis(2_000).expect("fixture time is valid");

        assert_eq!(
            bounded_procedure_runtime_window(
                Some(1_000),
                Some(2_000),
                committed_at,
                observed_start,
                observed_end,
            ),
            Ok((committed_at, observed_end))
        );
        assert_eq!(
            bounded_procedure_runtime_window(
                Some(999),
                Some(1_500),
                committed_at,
                observed_start,
                observed_end,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
        assert_eq!(
            bounded_procedure_runtime_window(
                Some(1_500),
                Some(2_001),
                committed_at,
                observed_start,
                observed_end,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
    }

    #[test]
    fn simulator_fallback_timestamps_are_bounded_by_commit_and_observation() {
        let committed_at = datetime_from_millis(1_000).expect("fixture time is valid");
        let observed_start = datetime_from_millis(1_100).expect("fixture time is valid");
        let observed_end = datetime_from_millis(2_000).expect("fixture time is valid");

        assert_eq!(
            bounded_procedure_runtime_window(
                None,
                None,
                committed_at,
                observed_start,
                observed_end,
            ),
            Ok((observed_start, observed_end))
        );
        assert_eq!(
            bounded_procedure_runtime_window(
                None,
                None,
                datetime_from_millis(1_200).expect("fixture time is valid"),
                observed_start,
                observed_end,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
    }

    #[test]
    fn terminal_runtime_cursor_matches_the_runtime_capability_and_status() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let mut response = terminal_receipt(execution_id);

        assert_eq!(
            stored_procedure_runtime_cursor(&response, Some(&json!({ "runtime_cursor": 3 })),),
            Ok(3)
        );
        assert_eq!(
            stored_procedure_runtime_cursor(&response, Some(&json!({ "runtime_cursor": 2 })),),
            Err(ActionLoopError::InvalidStoredState)
        );
        for status in ["SUCCEEDED", "FAILED", "OUTCOME_UNKNOWN"] {
            response.status = status.to_owned();
            assert_eq!(
                stored_procedure_runtime_cursor(&response, Some(&json!({ "runtime_cursor": 2 })),),
                Ok(2),
                "{status} has the completed process lifecycle cursor",
            );
            assert_eq!(
                stored_procedure_runtime_cursor(&response, Some(&json!({ "runtime_cursor": 3 })),),
                Err(ActionLoopError::InvalidStoredState),
                "{status} cannot carry the cancelled process lifecycle cursor",
            );
        }
        response.capability = "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT".to_owned();
        assert_eq!(
            stored_procedure_runtime_cursor(&response, Some(&json!({ "runtime_cursor": 0 })),),
            Ok(0)
        );
        assert_eq!(
            stored_procedure_runtime_cursor(&response, Some(&json!({ "runtime_cursor": 2 })),),
            Err(ActionLoopError::InvalidStoredState)
        );
        assert_eq!(
            stored_procedure_runtime_cursor(&response, None),
            Err(ActionLoopError::InvalidStoredState)
        );
    }

    #[test]
    fn terminal_reconnect_rejects_a_cursor_ahead_of_stored_runtime_evidence() {
        assert_eq!(validate_procedure_resume_cursor(2, 3), Ok(()));
        assert_eq!(validate_procedure_resume_cursor(3, 3), Ok(()));
        assert_eq!(
            validate_procedure_resume_cursor(4, 3),
            Err(ActionLoopError::InvalidInput)
        );
    }

    #[test]
    fn procedure_run_access_requires_the_exact_proposal_actor() {
        let proposal_actor =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let other_robot =
            Uuid::parse_str("01940000-0000-7000-8000-000000000702").expect("fixture UUID is valid");

        assert_eq!(
            validate_procedure_actor(proposal_actor, proposal_actor),
            Ok(())
        );
        assert!(procedure_actor_is_current(proposal_actor, proposal_actor));
        assert!(!procedure_actor_is_current(proposal_actor, other_robot));
        assert_eq!(
            validate_procedure_actor(proposal_actor, other_robot),
            Err(ActionLoopError::InvalidStoredState)
        );
    }

    #[test]
    fn cancelled_runtime_receipt_requires_matching_durable_cancel_evidence() {
        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let other_cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000704").expect("fixture UUID is valid");
        let matching_id = cancel_request_id.to_string();
        let other_id = other_cancel_request_id.to_string();

        assert_eq!(
            validate_cancellation_evidence(
                ProcedureRunStatus::Cancelled,
                [matching_id.as_str()],
                Some(cancel_request_id),
            ),
            Ok(())
        );
        assert_eq!(
            validate_cancellation_evidence(
                ProcedureRunStatus::Cancelled,
                [matching_id.as_str()],
                None,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
        assert_eq!(
            validate_cancellation_evidence(
                ProcedureRunStatus::Cancelled,
                [other_id.as_str()],
                Some(cancel_request_id),
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
        assert_eq!(
            validate_cancellation_evidence(
                ProcedureRunStatus::Succeeded,
                std::iter::empty(),
                Some(cancel_request_id),
            ),
            Ok(())
        );
    }

    #[test]
    fn stored_cancelled_receipt_preserves_the_safe_stop_cancel_id() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let response = terminal_receipt(execution_id);
        let mut runtime_receipt = json!({
            "status": "CANCELLED",
            "conclusion": {
                "termination": {
                    "kind": "SAFE_STOPPED",
                    "cancellation_id": cancel_request_id,
                    "evidence_ref": "fixture://safe-stop"
                },
                "effect_verdict_at_termination": "UNKNOWN"
            },
            "trace": [{
                "kind": "SAFE_STOP",
                "sequence": 1,
                "cancellation_id": cancel_request_id,
                "evidence_ref": "fixture://safe-stop"
            }]
        });

        assert_eq!(
            validate_stored_cancellation_evidence(
                &response,
                Some(&runtime_receipt),
                Some(cancel_request_id),
            ),
            Ok(())
        );
        assert_eq!(
            validate_stored_cancellation_evidence(&response, Some(&runtime_receipt), None),
            Err(ActionLoopError::InvalidStoredState)
        );
        runtime_receipt["conclusion"]["effect_verdict_at_termination"] = json!("NOT_ACHIEVED");
        assert_eq!(
            validate_stored_cancellation_evidence(
                &response,
                Some(&runtime_receipt),
                Some(cancel_request_id),
            ),
            Err(ActionLoopError::InvalidStoredState),
            "stored operator semantics must exactly match the immutable runtime conclusion",
        );
    }

    #[test]
    fn terminal_cancel_replay_matches_the_exact_durable_request() {
        let actor_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let other_actor =
            Uuid::parse_str("01940000-0000-7000-8000-000000000702").expect("fixture UUID is valid");
        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let input = CancelProcedureInput {
            execution_id: Uuid::parse_str("01940000-0000-7000-8000-000000000704")
                .expect("fixture UUID is valid"),
            cancel_request_id,
            reason: "operator_requested".to_owned(),
        };

        assert_eq!(
            validate_terminal_cancel_replay(
                ProcedureRunStatus::Succeeded,
                None,
                None,
                None,
                &input,
                actor_id,
            ),
            Ok(())
        );
        assert_eq!(
            validate_terminal_cancel_replay(
                ProcedureRunStatus::Cancelled,
                None,
                None,
                None,
                &input,
                actor_id,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );
        assert_eq!(
            validate_terminal_cancel_replay(
                ProcedureRunStatus::Cancelled,
                Some(cancel_request_id),
                Some(actor_id),
                Some("operator_requested"),
                &input,
                actor_id,
            ),
            Ok(())
        );
        assert_eq!(
            validate_terminal_cancel_replay(
                ProcedureRunStatus::Cancelled,
                Some(cancel_request_id),
                Some(other_actor),
                Some("operator_requested"),
                &input,
                actor_id,
            ),
            Err(ActionLoopError::IdempotencyConflict {
                idempotency_key: cancel_request_id.to_string(),
            })
        );
    }

    #[test]
    fn dispatch_lock_key_is_scope_and_execution_specific() {
        let tenant_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let site_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000702").expect("fixture UUID is valid");
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000703").expect("fixture UUID is valid");
        let other_execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000704").expect("fixture UUID is valid");

        assert_eq!(
            procedure_dispatch_lock_key(tenant_id, site_id, execution_id),
            format!("engram/procedure-run/v2/{tenant_id}/{site_id}/dispatch/{execution_id}")
        );
        assert_ne!(
            procedure_dispatch_lock_key(tenant_id, site_id, execution_id),
            procedure_dispatch_lock_key(tenant_id, site_id, other_execution_id)
        );
    }

    #[test]
    fn semantic_request_hash_is_stable_and_robot_scoped() {
        let runtime = ProcedureRuntime::Simulator;
        let robot_a = input("robot_a");
        let robot_b = input("robot_b");
        let bound_a = bind_for("robot_a").expect("Robot A binds");
        let bound_b = bind_for("robot_b").expect("Robot B binds");

        assert_eq!(
            procedure_request_hash(&robot_a, &bound_a, &runtime),
            procedure_request_hash(&robot_a, &bound_a, &runtime)
        );
        assert_ne!(
            procedure_request_hash(&robot_a, &bound_a, &runtime),
            procedure_request_hash(&robot_b, &bound_b, &runtime)
        );
        assert_eq!(
            procedure_request_hash(&robot_a, &bound_a, &runtime).len(),
            32
        );
    }

    #[test]
    fn procedure_evaluation_requires_and_receipts_the_exact_embodiment() {
        let runtime = ProcedureRuntime::Simulator;
        assert!(execution_target_for_action(PROCEDURE_ID, None, Some(&runtime)).is_err());
        assert!(
            execution_target_for_action(PROCEDURE_ID, Some("unknown"), Some(&runtime)).is_err()
        );
        assert!(
            execution_target_for_action("handoff_item", Some("robot_a"), Some(&runtime)).is_err()
        );

        let target = execution_target_for_action(PROCEDURE_ID, Some("robot_a"), Some(&runtime))
            .expect("known robot is accepted")
            .expect("procedure has a target");
        assert_eq!(target.robot_id(), "robot_a");
        assert_eq!(target.robot_manifest_version(), "manifest-a3");
        assert_eq!(target.adapter_id(), engram_execution::ADAPTER_ID);
        assert_eq!(target.adapter_version(), engram_execution::ADAPTER_VERSION);
    }

    #[test]
    fn procedure_policy_is_protected_and_carries_current_simulated_authority() {
        let now = 1_700_000_000_000;
        let policy = starter_policy(PROCEDURE_ID, now).expect("fixture policy is valid");
        assert_eq!(policy.effect_risk, EffectRisk::Protected);
        assert_eq!(policy.verdict, PolicyVerdict::Allow);
        assert_eq!(policy.risk_group, "HIGH");
        match policy.authority {
            AuthorityState::Valid {
                authority_id,
                epoch,
                expires_at,
            } => {
                assert_eq!(authority_id.as_str(), SIMULATED_AUTHORITY_ID);
                assert_eq!(epoch.value(), SIMULATED_AUTHORITY_EPOCH);
                assert_eq!(expires_at.value(), now + PROTECTED_MAX_TTL_MS);
            }
            other => panic!("expected valid authority, got {other:?}"),
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "prototype procedure state-machine scenario kept local until its formal task"
    )]
    fn procedure_session_projection_keeps_nonterminal_runtime_states_explicit() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");

        let running = procedure_session_response(
            execution_id,
            ProcessRunPhase::Running,
            9_007_199_254_740_993,
            Some(progress_response()),
        )
        .expect("running session projects");
        assert_eq!(
            serde_json::to_value(running).expect("running session serializes"),
            json!({
                "execution_id": execution_id,
                "state": {
                    "kind": "RUNNING",
                    "cursor": "9007199254740993",
                    "progress": {
                        "source": "ROBOT_LOCAL",
                        "provisional": true,
                        "version": "0",
                        "items": []
                    }
                }
            })
        );

        let cancel_requested = procedure_session_response(
            execution_id,
            ProcessRunPhase::StopRequested,
            5,
            Some(progress_response()),
        )
        .expect("cancel-requested session projects");
        let cancel_wire =
            serde_json::to_value(cancel_requested).expect("cancel-requested session serializes");
        assert_eq!(
            cancel_wire,
            json!({
                "execution_id": execution_id,
                "state": {
                    "kind": "CANCEL_REQUESTED",
                    "cursor": "5",
                    "progress": {
                        "source": "ROBOT_LOCAL",
                        "provisional": true,
                        "version": "0",
                        "items": []
                    }
                }
            })
        );
        assert!(cancel_wire.pointer("/state/outcome").is_none());

        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000702").expect("fixture UUID is valid");
        let identified_cancel = procedure_session_response_with_cancel(
            execution_id,
            ProcessRunPhase::StopRequested,
            5,
            Some(cancel_request_id),
            Some(progress_response()),
        )
        .expect("identified cancellation projects");
        assert_eq!(
            serde_json::to_value(identified_cancel)
                .expect("identified cancellation session serializes"),
            json!({
                "execution_id": execution_id,
                "state": {
                    "kind": "CANCEL_REQUESTED",
                    "cursor": "5",
                    "cancel_request_id": cancel_request_id,
                    "progress": {
                        "source": "ROBOT_LOCAL",
                        "provisional": true,
                        "version": "0",
                        "items": []
                    }
                }
            })
        );

        let unconfirmed =
            procedure_session_response(execution_id, ProcessRunPhase::StartUnconfirmed, 0, None)
                .expect("unconfirmed start projects");
        assert_eq!(
            serde_json::to_value(unconfirmed).expect("unconfirmed session serializes"),
            json!({
                "execution_id": execution_id,
                "state": {
                    "kind": "RECONCILIATION_REQUIRED",
                    "cursor": "0"
                }
            })
        );

        assert_eq!(
            procedure_session_response(
                execution_id,
                ProcessRunPhase::Terminal(ProcedureRunStatus::Cancelled),
                6,
                None,
            ),
            Err(ActionLoopError::InvalidStoredState)
        );

        let terminal = terminal_procedure_session(
            terminal_receipt(execution_id),
            Some(cancel_request_id),
            u64::MAX,
        );
        let terminal_wire = serde_json::to_value(terminal).expect("terminal session serializes");
        assert_eq!(
            terminal_wire.pointer("/state/cursor"),
            Some(&json!("18446744073709551615"))
        );
        assert_eq!(
            terminal_wire.pointer("/state/cancel_request_id"),
            Some(&json!(cancel_request_id))
        );
        assert_eq!(
            terminal_wire.pointer("/state/receipt/status"),
            Some(&json!("CANCELLED"))
        );
        assert!(terminal_wire.pointer("/state/progress").is_none());
    }

    #[test]
    fn active_progress_http_contract_is_required_and_never_fabricated() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");

        for phase in [ProcessRunPhase::Running, ProcessRunPhase::StopRequested] {
            assert_eq!(
                procedure_session_response(execution_id, phase, 1, None),
                Err(ActionLoopError::InvalidStoredState),
                "active states require validated robot-local progress",
            );
        }
        assert_eq!(
            procedure_session_response(
                execution_id,
                ProcessRunPhase::StartUnconfirmed,
                0,
                Some(progress_response()),
            ),
            Err(ActionLoopError::InvalidStoredState),
            "reconciliation-required cannot claim a current progress projection",
        );
    }

    #[test]
    fn reconciliation_required_exposes_the_central_cancel_request() {
        let execution_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000701").expect("fixture UUID is valid");
        let cancel_request_id =
            Uuid::parse_str("01940000-0000-7000-8000-000000000702").expect("fixture UUID is valid");

        let response = procedure_session_response_with_cancel(
            execution_id,
            ProcessRunPhase::StartUnconfirmed,
            0,
            Some(cancel_request_id),
            None,
        )
        .expect("central cancellation remains visible while start is unconfirmed");
        assert_eq!(
            serde_json::to_value(response).expect("identified reconciliation session serializes"),
            json!({
                "execution_id": execution_id,
                "state": {
                    "kind": "RECONCILIATION_REQUIRED",
                    "cursor": "0",
                    "cancel_request_id": cancel_request_id
                }
            })
        );
    }
}
