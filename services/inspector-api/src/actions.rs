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
    ExecuteAuthorized, ExecutionError, ProcedureRunEvent, ProcedureRunReceipt, ProcedureRunStatus,
};
use engram_skill::BoundProcedure;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::ownership::{OwnershipStore, OwnershipStoreError};
use crate::procedure_fixtures::{bind_for, PROCEDURE_ID};
use crate::procedure_runtime::ProcedureRuntime;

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
    steps: Vec<ProcedureStepResponse>,
    outcome: ProcedureOutcomeResponse,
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
    decision_id: Uuid,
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
    response_receipt: Option<Value>,
}

#[derive(Clone, Copy)]
enum RuntimeInvocation {
    Start,
    Reconcile,
}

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
        )?;
        if let Some(receipt) = existing.response_receipt.clone() {
            let mut response = serde_json::from_value::<ExecuteProcedureResponse>(receipt)
                .map_err(|_| ActionLoopError::InvalidStoredState)?;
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
        transaction.commit().await?;
        return execute_and_finalize_procedure(
            store,
            procedure_runtime,
            &input,
            &bound,
            &stored,
            execution,
            RuntimeInvocation::Reconcile,
            &request_hash,
            &lock_keys,
        )
        .await
        .map(Some);
    }
    if procedure_execution_exists(&transaction, store, input.proposal_id, input.decision_id).await?
    {
        return Err(ActionLoopError::IdempotencyConflict {
            idempotency_key: input.idempotency_key,
        });
    }

    let Some(stored) =
        load_stored_evaluation(&transaction, store, input.proposal_id, input.decision_id).await?
    else {
        return Ok(None);
    };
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
    transaction.commit().await?;
    execute_and_finalize_procedure(
        store,
        procedure_runtime,
        &input,
        &bound,
        &stored,
        execution,
        RuntimeInvocation::Start,
        &request_hash,
        &lock_keys,
    )
    .await
    .map(Some)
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
) -> Result<(), ActionLoopError> {
    if reservation.proposal_id != input.proposal_id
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

async fn execute_and_finalize_procedure(
    store: &OwnershipStore,
    procedure_runtime: &ProcedureRuntime,
    input: &ExecuteProcedureInput,
    bound: &BoundProcedure,
    stored: &StoredEvaluation,
    execution: ExecutionReceipt,
    invocation: RuntimeInvocation,
    request_hash: &[u8],
    lock_keys: &[String],
) -> Result<ExecuteProcedureResponse, ActionLoopError> {
    let execution_id = input_execution_id(&execution)?;
    let fallback_started_at = whole_millisecond_now();
    let request = ExecuteAuthorized {
        idempotency_key: &input.idempotency_key,
        execution: &execution,
        procedure: bound,
    };
    let run = match invocation {
        RuntimeInvocation::Start => procedure_runtime.execute_authorized(request).await,
        RuntimeInvocation::Reconcile => procedure_runtime.reconcile_authorized(request).await,
    }
    .map_err(|error| procedure_execution_error(error, execution_id))?;
    let fallback_ended_at = whole_millisecond_now();
    let (started_at, ended_at) =
        procedure_runtime_window(&run, fallback_started_at, fallback_ended_at)?;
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
        request_hash,
        lock_keys,
    )
    .await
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
    fallback_started_at: DateTime<Utc>,
    fallback_ended_at: DateTime<Utc>,
) -> Result<(DateTime<Utc>, DateTime<Utc>), ActionLoopError> {
    match (
        run.runtime_started_at_unix_millis(),
        run.runtime_ended_at_unix_millis(),
    ) {
        (Some(started_at), Some(ended_at)) if ended_at >= started_at => Ok((
            datetime_from_millis(started_at)?,
            datetime_from_millis(ended_at)?,
        )),
        (None, None) if fallback_ended_at >= fallback_started_at => {
            Ok((fallback_started_at, fallback_ended_at))
        }
        _ => Err(ActionLoopError::InvalidStoredState),
    }
}

#[allow(clippy::too_many_arguments)]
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
    request_hash: &[u8],
    lock_keys: &[String],
) -> Result<ExecuteProcedureResponse, ActionLoopError> {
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
    validate_procedure_reservation(&reservation, input, bound, procedure_runtime, request_hash)?;
    if reservation.execution_id != execution_id
        || reservation.decision_input_snapshot_hash != execution.input_snapshot_hash()
    {
        return Err(ActionLoopError::InvalidStoredState);
    }
    if let Some(receipt) = reservation.response_receipt {
        let mut response = serde_json::from_value::<ExecuteProcedureResponse>(receipt)
            .map_err(|_| ActionLoopError::InvalidStoredState)?;
        response.replayed = true;
        transaction.commit().await?;
        return Ok(response);
    }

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
    Ok(response)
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

async fn procedure_execution_exists(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    proposal_id: Uuid,
    decision_id: Uuid,
) -> Result<bool, ActionLoopError> {
    Ok(transaction
        .query_opt(
            "SELECT execution_id
             FROM engram.procedure_run_reservations
             WHERE tenant_id = $1
               AND site_id = $2
               AND action_proposal_id = $3
               AND decision_id = $4",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &proposal_id,
                &decision_id,
            ],
        )
        .await?
        .is_some())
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
                 reservation.decision_id,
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
                 receipt.response_receipt
             FROM engram.procedure_run_reservations AS reservation
             LEFT JOIN engram.procedure_run_receipts AS receipt
               ON receipt.tenant_id = reservation.tenant_id
              AND receipt.site_id = reservation.site_id
              AND receipt.execution_id = reservation.execution_id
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
            decision_id: row.get("decision_id"),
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
            response_receipt: row.get("response_receipt"),
        }))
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

fn valid_idempotency_key(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128 && value.trim() == value && !value.contains('\0')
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

    bound
        .bindings()
        .iter()
        .enumerate()
        .map(|(index, binding)| {
            let mut successful_effects = None;
            let mut failure = None;
            for event in receipt.trace() {
                if let ProcedureRunEvent::Step {
                    slot,
                    attempt,
                    succeeded,
                    observed_effects,
                    failure_code,
                    ..
                } = event
                {
                    if slot != binding.slot() {
                        continue;
                    }
                    if *succeeded {
                        successful_effects = Some(observed_effects.clone());
                    } else if let Some(code) = failure_code {
                        failure = Some((*attempt, code.clone()));
                    }
                }
            }
            let observed_effects = successful_effects.clone().unwrap_or_default();
            let achieved_expected_effect = observed_effects
                .iter()
                .any(|effect| effect == binding.required_effect());
            let recovery = failure.as_ref().and_then(|(attempt, failure_code)| {
                receipt.trace().iter().find_map(|event| match event {
                    ProcedureRunEvent::Recovery {
                        failure_code: recovered_code,
                        actions,
                        ..
                    } if recovered_code == failure_code => {
                        actions.last().map(|action| ProcedureRecoveryResponse {
                            failure_code: failure_code.to_ascii_uppercase(),
                            action: action.clone(),
                            attempt: *attempt,
                            bounded: true,
                        })
                    }
                    _ => None,
                })
            });
            let checkpoint = receipt.trace().iter().find_map(|event| match event {
                ProcedureRunEvent::Checkpoint {
                    after_slot,
                    expected_effect,
                    passed: true,
                    ..
                } if after_slot == binding.slot() => Some(expected_effect.clone()),
                _ => None,
            });
            let status = match (
                successful_effects.is_some() && achieved_expected_effect,
                recovery.is_some(),
                receipt.status(),
            ) {
                (true, true, _) => "RECOVERED",
                (true, false, _) => "SUCCEEDED",
                (false, _, ProcedureRunStatus::OutcomeUnknown) => "OUTCOME_UNKNOWN",
                (false, _, _) => "FAILED",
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
        ProcedureRunStatus::OutcomeUnknown => "OUTCOME_UNKNOWN",
    }
}

const fn procedure_outcome_status(status: ProcedureRunStatus) -> OutcomeStatus {
    match status {
        ProcedureRunStatus::Succeeded => OutcomeStatus::Succeeded,
        ProcedureRunStatus::Failed => OutcomeStatus::Failed,
        ProcedureRunStatus::OutcomeUnknown => OutcomeStatus::OutcomeUnknown,
    }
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

#[allow(clippy::too_many_arguments)]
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
}
