use engram_core::demo;
use engram_core::event::SchemaAdmission;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_mission::{
    Assignment, MissionError, MissionSnapshot, Resource, Scope, Task, TaskStatus,
};
use prost::Message;
use sha2::Digest;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{database, wire, AuthenticatedActor, OwnerConfiguration};

fn number(row: &tokio_postgres::Row, column: usize) -> Result<u64, MissionError> {
    row.get::<_, String>(column)
        .parse()
        .map_err(|_| MissionError::InvalidStoredState)
}

pub(super) async fn lock_creation(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    mission: Uuid,
) -> Result<(), MissionError> {
    let name = format!(
        "swarm-mission:{}:{}:{}:{mission}",
        config.tenant_id, config.site_id, config.purpose
    );
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
        &[&name],
    )
    .await
    .map_err(database)?;
    Ok(())
}

pub(super) async fn load_head(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    mission: Uuid,
    locked: bool,
) -> Result<Option<MissionSnapshot>, MissionError> {
    let suffix = if locked { " FOR UPDATE" } else { " FOR SHARE" };
    let query = format!("SELECT run_id,definition_wire,coordinator_generation::text,supervisor_actor_id,mission_sequence::text FROM engram.swarm_missions WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4{suffix}");
    let Some(row) = tx
        .query_opt(
            &query,
            &[
                &config.tenant_id,
                &config.site_id,
                &config.purpose,
                &mission,
            ],
        )
        .await
        .map_err(database)?
    else {
        return Ok(None);
    };
    let scope = Scope {
        tenant_id: config.tenant_id,
        site_id: config.site_id,
        purpose: config.purpose.clone(),
        mission_id: mission,
        run_id: row.get(0),
    };
    let wire: Vec<u8> = row.get(1);
    let created = demo::MissionCreated::decode(wire.as_slice())
        .map_err(|_| MissionError::InvalidStoredState)?;
    if created.encode_to_vec() != wire {
        return Err(MissionError::InvalidStoredState);
    }
    let mut state = MissionSnapshot::create(wire::definition_from_proto(&scope, &created)?)?;
    state.coordinator_generation = number(&row, 2)?;
    state.supervisor_actor_id = row.get(3);
    state.mission_sequence = number(&row, 4)?;
    Ok(Some(state))
}

pub(super) async fn load(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    mission: Uuid,
    locked: bool,
) -> Result<Option<MissionSnapshot>, MissionError> {
    let Some(mut state) = load_head(tx, config, mission, locked).await? else {
        return Ok(None);
    };
    let expected_counts = (state.tasks.len(), state.robots.len(), state.resources.len());
    let tasks = tx.query("SELECT task_name,revision::text,assignment_fence::text,robot_id,state FROM engram.swarm_tasks WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4", &[&config.tenant_id,&config.site_id,&config.purpose,&mission]).await.map_err(database)?;
    let robots = tx.query("SELECT robot_id,revision::text FROM engram.swarm_robots WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4", &[&config.tenant_id,&config.site_id,&config.purpose,&mission]).await.map_err(database)?;
    let resources = tx.query("SELECT resource_name,fence::text,task_name FROM engram.swarm_resources WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4", &[&config.tenant_id,&config.site_id,&config.purpose,&mission]).await.map_err(database)?;
    if (tasks.len(), robots.len(), resources.len()) != expected_counts {
        return Err(MissionError::InvalidStoredState);
    }
    for row in tasks {
        let name: String = row.get(0);
        if !state.tasks.contains_key(&name) {
            return Err(MissionError::InvalidStoredState);
        }
        state.tasks.insert(
            name,
            Task {
                status: TaskStatus::try_from(row.get::<_, String>(4).as_str())?,
                revision: number(&row, 1)?,
                assignment_fence: number(&row, 2)?,
                robot_id: row.get(3),
            },
        );
    }
    for row in robots {
        let id = row.get(0);
        if !state.robots.contains_key(&id) {
            return Err(MissionError::InvalidStoredState);
        }
        state.robots.insert(id, number(&row, 1)?);
    }
    for row in resources {
        let name: String = row.get(0);
        if !state.resources.contains_key(&name) {
            return Err(MissionError::InvalidStoredState);
        }
        state.resources.insert(
            name,
            Resource {
                fence: number(&row, 1)?,
                owner: row.get(2),
            },
        );
    }
    Ok(Some(state))
}

pub(super) async fn retained(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    actor: &AuthenticatedActor,
    mission: Uuid,
    key: &str,
    digest: &[u8; 32],
) -> Result<Option<demo::IntentReceipt>, MissionError> {
    let row = tx.query_opt("SELECT request_sha256,receipt_wire FROM engram.swarm_operations WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND actor_id=$5 AND idempotency_key=$6",
        &[&config.tenant_id,&config.site_id,&config.purpose,&mission,&actor.actor_id,&key]).await.map_err(database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    if row.get::<_, Vec<u8>>(0) != digest {
        return Err(MissionError::IdempotencyConflict);
    }
    let bytes: Vec<u8> = row.get(1);
    let receipt = demo::IntentReceipt::decode(bytes.as_slice())
        .map_err(|_| MissionError::InvalidStoredState)?;
    if receipt.encode_to_vec() != bytes
        || receipt.idempotency_key != key
        || receipt.intent_sha256 != digest
        || receipt.mission_id != mission.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(Some(receipt))
}

pub(super) async fn insert_mission(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    tx.execute("INSERT INTO engram.swarm_missions(tenant_id,site_id,purpose,purpose_scope,mission_id,run_id,definition_wire,operator_actor_id,supervisor_actor_id,coordinator_generation,mission_sequence,created_event_id,last_event_id,evidence_class) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6,$7,$8,1,1,$9,$9,'SIMULATED')",
        &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&s.run_id,&wire::created_proto(&state.definition).encode_to_vec(),&state.definition.operator_actor_id,&state.supervisor_actor_id,&event]).await.map_err(database)?;
    Ok(())
}

pub(super) async fn replace_projections(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    for table in ["swarm_resources", "swarm_tasks", "swarm_robots"] {
        tx.execute(&format!("DELETE FROM engram.{table} WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4"), &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id]).await.map_err(database)?;
    }
    for (name, task) in &state.tasks {
        let status = task.status.as_str();
        tx.execute("INSERT INTO engram.swarm_tasks(tenant_id,site_id,purpose,purpose_scope,mission_id,task_name,revision,assignment_fence,robot_id,state,last_event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6::text::numeric,$7::text::numeric,$8,$9,$10)",
            &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&name,&task.revision.to_string(),&task.assignment_fence.to_string(),&task.robot_id,&status,&event]).await.map_err(database)?;
    }
    for (id, revision) in &state.robots {
        tx.execute("INSERT INTO engram.swarm_robots(tenant_id,site_id,purpose,purpose_scope,mission_id,robot_id,revision,last_event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6::text::numeric,$7)",
            &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&id,&revision.to_string(),&event]).await.map_err(database)?;
    }
    for (name, resource) in &state.resources {
        tx.execute("INSERT INTO engram.swarm_resources(tenant_id,site_id,purpose,purpose_scope,mission_id,resource_name,fence,task_name,last_event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6::text::numeric,$7,$8)",
            &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&name,&resource.fence.to_string(),&resource.owner,&event]).await.map_err(database)?;
    }
    Ok(())
}

pub(super) async fn lock_resources(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    resources: &[String],
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    let rows = tx.query("SELECT resource_name FROM engram.swarm_resources WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND resource_name=ANY($5) ORDER BY resource_name COLLATE \"C\" FOR UPDATE", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&resources]).await.map_err(database)?;
    if rows
        .iter()
        .map(|row| row.get::<_, String>(0))
        .collect::<Vec<_>>()
        != resources
    {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(())
}

pub(super) async fn write_assignment(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    assignment: &Assignment,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    tx.execute("UPDATE engram.swarm_tasks SET revision=$6::text::numeric,assignment_fence=$7::text::numeric,robot_id=$8,state='RESERVED',last_event_id=$9 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND task_name=$5",
        &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&assignment.task_name,&assignment.task_revision.to_string(),&assignment.assignment_fence.to_string(),&assignment.robot_id,&event]).await.map_err(database)?;
    tx.execute("UPDATE engram.swarm_robots SET revision=$6::text::numeric,last_event_id=$7 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND robot_id=$5",
        &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&assignment.robot_id,&assignment.robot_revision.to_string(),&event]).await.map_err(database)?;
    for name in &assignment.resources {
        tx.execute("UPDATE engram.swarm_resources SET fence=$6::text::numeric,task_name=$7,last_event_id=$8 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND resource_name=$5",
            &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&name,&state.resources[name].fence.to_string(),&assignment.task_name,&event]).await.map_err(database)?;
    }
    Ok(())
}

pub(super) async fn update_head(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    tx.execute("UPDATE engram.swarm_missions SET mission_sequence=$5::text::numeric,coordinator_generation=$6::text::numeric,supervisor_actor_id=$7,last_event_id=$8 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4",
        &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&state.mission_sequence.to_string(),&state.coordinator_generation.to_string(),&state.supervisor_actor_id,&event]).await.map_err(database)?;
    Ok(())
}

pub(super) async fn last_event(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
) -> Result<Uuid, MissionError> {
    let s = &state.definition.scope;
    Ok(tx.query_one("SELECT last_event_id FROM engram.swarm_missions WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id]).await.map_err(database)?.get(0))
}

pub(super) async fn record(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    actor: &AuthenticatedActor,
    receipt: &demo::IntentReceipt,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    tx.execute("INSERT INTO engram.swarm_mission_history(tenant_id,site_id,purpose,purpose_scope,mission_id,mission_sequence,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5::text::numeric,$6)", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&state.mission_sequence.to_string(),&event]).await.map_err(database)?;
    record_operation(tx, state, actor, receipt, event).await
}

pub(super) async fn record_operation(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    actor: &AuthenticatedActor,
    receipt: &demo::IntentReceipt,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    tx.execute("INSERT INTO engram.swarm_operations(tenant_id,site_id,purpose,purpose_scope,mission_id,actor_id,coordinator_generation,idempotency_key,request_sha256,receipt_wire,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6::text::numeric,$7,$8,$9,$10)",
        &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&actor.actor_id,&actor.generation.to_string(),&receipt.idempotency_key,&receipt.intent_sha256,&receipt.encode_to_vec(),&event]).await.map_err(database)?;
    Ok(())
}

pub(super) async fn history(
    tx: &Transaction<'_>,
    current: &MissionSnapshot,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<MissionSnapshot, MissionError> {
    Ok(
        history_with_plans(tx, current, admission, candidate, source)
            .await?
            .0,
    )
}

pub(super) async fn history_with_plans(
    tx: &Transaction<'_>,
    current: &MissionSnapshot,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<(MissionSnapshot, super::plans::PlanReplay), MissionError> {
    let (state, plans, _) =
        history_with_execution(tx, current, admission, candidate, source).await?;
    Ok((state, plans))
}

#[allow(
    clippy::too_many_lines,
    reason = "one ordered replay verifies all admitted mission event variants together"
)]
pub(super) async fn history_with_execution(
    tx: &Transaction<'_>,
    current: &MissionSnapshot,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<
    (
        MissionSnapshot,
        super::plans::PlanReplay,
        super::execution_wire::ExecutionReplay,
    ),
    MissionError,
> {
    let s = &current.definition.scope;
    let mut state = None;
    let mut planning = super::plans::PlanReplay::default();
    let mut cursor = 0_u64;
    let mut execution_profile = super::execution_wire::ExecutionReplay::default();
    loop {
        let rows = tx.query("SELECT h.mission_sequence::text,a.protobuf FROM engram.swarm_mission_history h JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE h.tenant_id=$1 AND h.site_id=$2 AND h.purpose=$3 AND h.mission_id=$4 AND h.mission_sequence > $5::text::numeric ORDER BY h.mission_sequence LIMIT 64", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&cursor.to_string()]).await.map_err(database)?;
        if rows.is_empty() {
            break;
        }
        for row in rows {
            let bytes: Vec<u8> = row.get(1);
            let validated = admission
                .decode(&bytes)
                .map_err(|_| MissionError::InvalidStoredState)?;
            let envelope = validated.event();
            let original_event_id = wire::id(&envelope.event_id)?;
            if execution_profile.restore.blocked()
                && envelope.event_type != super::restore_wire::EVENT_TYPE
            {
                return Err(MissionError::InvalidStoredState);
            }

            if envelope.tenant_id != s.tenant_id.as_bytes()
                || envelope.site_id != s.site_id.as_bytes()
                || envelope.source_actor_id != source.as_bytes()
                || ![
                    wire::EVENT_TYPE,
                    super::execution_wire::EVENT_TYPE,
                    super::plan_wire::EVENT_TYPE,
                    super::restore_wire::EVENT_TYPE,
                ]
                .contains(&envelope.event_type.as_str())
            {
                return Err(MissionError::InvalidStoredState);
            }
            let payload = envelope
                .payload
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let sequence = number(&row, 0)?;
            if envelope.event_type == wire::EVENT_TYPE {
                let event = demo::MissionHistoryEvent::decode(payload.value.as_slice())
                    .map_err(|_| MissionError::InvalidStoredState)?;
                if event.mission_sequence != sequence
                    || event.scope.as_ref() != Some(&wire::scope_proto(s))
                {
                    return Err(MissionError::InvalidStoredState);
                }
                candidate
                    .evaluate(validated)
                    .map_err(|_| MissionError::AdmissionDenied)?;
                if let Some(demo::mission_history_event::Operation::Assigned(assigned)) =
                    &event.operation
                {
                    execution_profile
                        .check_assignment(&assigned.task_name, wire::id(&assigned.robot_id)?)?;
                    planning.check_task(
                        state.as_ref().ok_or(MissionError::InvalidStoredState)?,
                        &assigned.task_name,
                        wire::id(&assigned.robot_id)?,
                    )?;
                }
                wire::replay_event(&mut state, &event)?;
            } else if envelope.event_type == super::restore_wire::EVENT_TYPE {
                let event = demo::MissionRestoreEvent::decode(payload.value.as_slice())
                    .map_err(|_| MissionError::InvalidStoredState)?;
                if event.mission_sequence != sequence
                    || event.scope.as_ref() != Some(&wire::scope_proto(s))
                {
                    return Err(MissionError::InvalidStoredState);
                }
                let current = state.as_mut().ok_or(MissionError::InvalidStoredState)?;
                if let Some(demo::mission_restore_event::Operation::Begun(binding)) =
                    &event.operation
                {
                    if binding.source_policy_sha256 != candidate.sha256()
                        || binding.canonical_watermark_sha256
                            != super::checkpoint::history_digest(tx, current, candidate, source)
                                .await?
                    {
                        return Err(MissionError::InvalidStoredState);
                    }
                }
                candidate
                    .evaluate(validated)
                    .map_err(|_| MissionError::AdmissionDenied)?;
                super::restore::replay(
                    current,
                    &mut execution_profile,
                    &event,
                    Some((original_event_id, sha2::Sha256::digest(&bytes).into())),
                )?;
            } else if envelope.event_type == super::plan_wire::EVENT_TYPE {
                let event = demo::MissionPlanHistoryEvent::decode(payload.value.as_slice())
                    .map_err(|_| MissionError::InvalidStoredState)?;
                if event.mission_sequence != sequence
                    || event.scope.as_ref() != Some(&wire::scope_proto(s))
                {
                    return Err(MissionError::InvalidStoredState);
                }
                candidate
                    .evaluate(validated)
                    .map_err(|_| MissionError::AdmissionDenied)?;
                planning.replay(&mut state, &event)?;
            } else {
                let event = demo::MissionExecutionEvent::decode(payload.value.as_slice())
                    .map_err(|_| MissionError::InvalidStoredState)?;
                if event.mission_sequence != sequence
                    || event.scope.as_ref() != Some(&wire::scope_proto(s))
                {
                    return Err(MissionError::InvalidStoredState);
                }
                candidate
                    .evaluate(validated)
                    .map_err(|_| MissionError::AdmissionDenied)?;
                if let Some(demo::mission_execution_event::Operation::Requested(requested)) =
                    &event.operation
                {
                    let intent = requested
                        .intent
                        .as_ref()
                        .ok_or(MissionError::InvalidStoredState)?;
                    let (_, request) = super::execution_decision::request(intent)?;
                    planning.check_task(
                        state.as_ref().ok_or(MissionError::InvalidStoredState)?,
                        &request.task_name,
                        request.robot_id,
                    )?;
                }
                super::execution_wire::replay(
                    &mut state,
                    &mut execution_profile,
                    &event,
                    original_event_id,
                )?;
            }
            cursor = sequence;
        }
    }
    let state = state.ok_or(MissionError::InvalidStoredState)?;
    if state.definition != current.definition
        || state.mission_sequence != current.mission_sequence
        || state.coordinator_generation != current.coordinator_generation
        || state.supervisor_actor_id != current.supervisor_actor_id
    {
        return Err(MissionError::InvalidStoredState);
    }
    Ok((state, planning, execution_profile))
}
