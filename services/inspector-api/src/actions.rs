use std::error::Error;
use std::fmt;

use chrono::{DateTime, SecondsFormat, TimeZone, Utc};
use engram_decision::{
    commit, evaluate, ActionProposal, AuthorityStageResult, AuthorityState, CommitRejectionReason,
    CommitRequest, Decision, DecisionRequest, EffectRisk, Id, MemoryInput, MemoryStageResult,
    MemoryStatus, ObservedEffect, OutcomeRequest, OutcomeStatus, PlannerPreference, PolicyInput,
    PolicyStageResult, PolicyVerdict, ReasonCode, RepairAvailability, SafetyVerdict, StageTrace,
    UnixMillis, VersionStamp, DECISION_LOGIC_VERSION, LOW_RISK_MAX_TTL_MS, PROTECTED_MAX_TTL_MS,
};
use serde::Serialize;
use serde_json::{json, Value};
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::ownership::{OwnershipStore, OwnershipStoreError};

const POLICY_NAME: &str = "engram-http/starter-policy";
const POLICY_VERSION: &str = "v0";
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
    InvalidInput,
    InvalidStoredState,
}

impl fmt::Display for ActionLoopError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Database => "action-loop database operation failed",
            Self::DecisionRejected { .. } => "action Decision rejected at commit",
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

pub(crate) async fn evaluate_action(
    store: &OwnershipStore,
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
    let policy_plan = starter_policy(&input.action);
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
        },
        policy: PolicyInput {
            verdict: policy_plan.verdict,
            version: policy_version.clone(),
        },
        authority: policy_plan.authority,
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
            authority_epoch: "0".to_owned(),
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
    let original_trace = reconstruct_trace(&stored)?;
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
    let current_policy_plan = starter_policy(&stored.action);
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
) -> Result<engram_decision::DecisionTrace, ActionLoopError> {
    let effect_risk = match stored.risk_group.as_str() {
        "LOW" => EffectRisk::LowRisk,
        "HIGH" => EffectRisk::Protected,
        _ => return Err(ActionLoopError::InvalidStoredState),
    };
    let policy_verdict = match stored.policy_result.as_str() {
        "ALLOW" => PolicyVerdict::Allow,
        "DENY" => PolicyVerdict::Deny,
        _ => return Err(ActionLoopError::InvalidStoredState),
    };
    if stored.authority_epoch != "0" {
        return Err(ActionLoopError::InvalidStoredState);
    }
    let authority = match effect_risk {
        EffectRisk::LowRisk => AuthorityState::NotRequired,
        EffectRisk::Protected => AuthorityState::Missing,
    };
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
            effect_risk,
        },
        policy: PolicyInput {
            verdict: policy_verdict,
            version: stored.policy_version.clone(),
        },
        authority,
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
    let authority_epoch = "0";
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

fn starter_policy(action: &str) -> StarterPolicy {
    if action == "handoff_item" {
        StarterPolicy {
            effect_risk: EffectRisk::LowRisk,
            verdict: PolicyVerdict::Allow,
            authority: AuthorityState::NotRequired,
            risk_group: "LOW",
        }
    } else {
        StarterPolicy {
            effect_risk: EffectRisk::Protected,
            verdict: PolicyVerdict::Deny,
            authority: AuthorityState::Missing,
            risk_group: "HIGH",
        }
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
