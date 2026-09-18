use super::{database, execution_wire, wire};
use engram_core::demo::{self, mission_execution_event::Operation};
use engram_core::event::SchemaAdmission;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_mission::{MissionError, MissionSnapshot};
use prost::Message;
use serde_json::json;
use tokio_postgres::Transaction;
use uuid::Uuid;

pub(super) async fn profile(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<Option<demo::SimulationExecutionProfile>, MissionError> {
    let s = &state.definition.scope;
    let Some(row)=tx.query_opt("SELECT p.profile_sha256,a.protobuf FROM engram.swarm_execution_profiles p JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE p.tenant_id=$1 AND p.site_id=$2 AND p.purpose=$3 AND p.mission_id=$4",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id]).await.map_err(database)? else {return Ok(None);};
    let bytes: Vec<u8> = row.get(1);
    let validated = admission
        .decode(&bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let event = validated.event();
    if event.source_actor_id != source.as_bytes()
        || event.event_type != execution_wire::EVENT_TYPE
        || event.tenant_id != s.tenant_id.as_bytes()
        || event.site_id != s.site_id.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    let history = demo::MissionExecutionEvent::decode(
        event
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .value
            .as_slice(),
    )
    .map_err(|_| MissionError::InvalidStoredState)?;
    if history.scope.as_ref() != Some(&wire::scope_proto(s))
        || history.actor_id != state.definition.operator_actor_id.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    candidate
        .evaluate(validated)
        .map_err(|_| MissionError::AdmissionDenied)?;
    let Some(Operation::Configured(profile)) = history.operation else {
        return Err(MissionError::InvalidStoredState);
    };
    if execution_wire::digest(&profile).as_slice() != row.get::<_, Vec<u8>>(0) {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(Some(profile))
}

pub(super) async fn insert_profile(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    tx.execute("INSERT INTO engram.swarm_execution_profiles(tenant_id,site_id,purpose,purpose_scope,mission_id,profile_sha256,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6)",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution_wire::digest(profile).as_slice(),&event]).await.map_err(database)?;
    for binding in &profile.skills {
        let p = binding
            .procedure
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?;
        let slots=json!(p.skill_slots.iter().map(|slot|json!({"slot_name":slot.slot_name,"kind":"EFFECTOR","compatible_skill_names":slot.compatible_skill_names})).collect::<Vec<_>>());
        // Profile admission limits this version to a parameterless effector;
        // all unsupported Procedure structures are rejected before this write.
        let procedure_id = wire::id(&p.procedure_id)?;
        tx.execute("INSERT INTO engram.procedures(tenant_id,site_id,procedure_id,version,goal,skill_slots,source_event_id,purpose_scope) VALUES($1,$2,$3,$4,$5,$6,$7,ARRAY[$8]) ON CONFLICT (tenant_id,site_id,procedure_id,version) DO NOTHING",&[&s.tenant_id,&s.site_id,&procedure_id,&p.version,&p.goal,&slots,&event,&s.purpose]).await.map_err(database)?;
        // Reuse only the complete supported canonical shape. Never overwrite
        // an immutable version or replace its original source Event.
        let compatible = tx.query_opt("SELECT goal=$5 AND skill_slots=$6 AND parameters='[]'::jsonb AND preconditions='[]'::jsonb AND desired_effects='[]'::jsonb AND constraints='[]'::jsonb AND checkpoints='[]'::jsonb AND failure_recovery='[]'::jsonb AND embodiment_requirements='[]'::jsonb AND success_statistics='{}'::jsonb AND validity_conditions='[]'::jsonb AND $7=ANY(purpose_scope) AND NOT EXISTS (SELECT 1 FROM engram.procedure_demonstrations d WHERE d.tenant_id=$1 AND d.site_id=$2 AND d.procedure_id=$3 AND d.procedure_version=$4) AND NOT EXISTS (SELECT 1 FROM engram.procedure_source_outcomes o WHERE o.tenant_id=$1 AND o.site_id=$2 AND o.procedure_id=$3 AND o.procedure_version=$4) FROM engram.procedures WHERE tenant_id=$1 AND site_id=$2 AND procedure_id=$3 AND version=$4",&[&s.tenant_id,&s.site_id,&procedure_id,&p.version,&p.goal,&slots,&s.purpose]).await.map_err(database)?;
        if !compatible.is_some_and(|row| row.get::<_, bool>(0)) {
            return Err(MissionError::IdempotencyConflict);
        }
    }
    Ok(())
}

pub(super) async fn insert_request(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    actor: &super::AuthenticatedActor,
    record: &demo::SimulationExecutionRequested,
    event: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    let proposal = record
        .proposal
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let decision = record
        .decision
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let intent = record
        .intent
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let (skill, assignment) = super::execution_decision::request(intent)?;
    let (name, zone) = execution_wire::skill(
        skill
            .request
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?,
    )?;
    let proposal_id = wire::id(&proposal.action_proposal_id)?;
    let decision_id = wire::id(&decision.decision_id)?;
    let expected = json!([{"effect_type":super::execution_lift::effect(skill.request.as_ref().ok_or(MissionError::InvalidStoredState)?),"resource_id":assignment.robot_id.to_string(),"expected_value":{"string_value":zone},"risk_group":"LOW"}]);
    let parameters = serde_json::Value::Object(
        proposal
            .parameters
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .fields
            .iter()
            .map(|(k, v)| {
                let value = match &v.kind {
                    Some(prost_types::value::Kind::StringValue(s)) => json!(s),
                    Some(prost_types::value::Kind::NumberValue(n)) => json!(n),
                    _ => serde_json::Value::Null,
                };
                (k.clone(), value)
            })
            .collect(),
    );
    tx.execute("INSERT INTO engram.action_proposals(action_proposal_id,tenant_id,site_id,robot_id,task_id,skill,parameters,expected_effects,planner_version,created_at,purpose_scope) VALUES($1,$2,$3,$4,NULL,$5,$6,$7,$8,$9,ARRAY[$10])",&[&proposal_id,&s.tenant_id,&s.site_id,&assignment.robot_id,&name,&parameters,&expected,&proposal.planner_version.as_ref().ok_or(MissionError::InvalidStoredState)?.version,&utc(proposal.created_at.as_ref())?,&s.purpose]).await.map_err(database)?;
    let final_decision = engram_core::proto::Decision::try_from(decision.final_decision)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let decision_name = final_decision
        .as_str_name()
        .strip_prefix("DECISION_")
        .ok_or(MissionError::InvalidStoredState)?;
    tx.execute("INSERT INTO engram.authorization_decisions(decision_id,tenant_id,site_id,action_proposal_id,policy_result,authority_result,memtrust_result,final_decision,reason_codes,risk_group,risk_budget,risk_upper_bound,validity_estimates,repair_options,expires_at,policy_version,authority_epoch,model_versions,decided_at,purpose_scope) VALUES($1,$2,$3,$4,$5::text::engram.evaluation_result_kind,$6::text::engram.evaluation_result_kind,$7::text::engram.evaluation_result_kind,$8::text::engram.decision_kind,$9,'LOW',$10,$11,'[]','[]',$12,$13,$14::text::numeric,'[]',$15,ARRAY[$16])",&[&decision_id,&s.tenant_id,&s.site_id,&proposal_id,&evaluation(decision.policy_result)?,&evaluation(decision.authority_result)?,&evaluation(decision.memtrust_result)?,&decision_name,&decision.reason_codes,&decision.risk_budget,&decision.risk_upper_bound,&utc(decision.expires_at.as_ref())?,&{let v=decision.policy_version.as_ref().ok_or(MissionError::InvalidStoredState)?; format!("{}/{}@{}",v.name,v.version,execution_wire::hex(&v.content_hash))},&decision.authority_epoch.to_string(),&utc(decision.decided_at.as_ref())?,&s.purpose]).await.map_err(database)?;
    let execution = record
        .command
        .as_ref()
        .map(|command| wire::id(&command.execution_id))
        .transpose()?;
    tx.execute("INSERT INTO engram.swarm_execution_requests(tenant_id,site_id,purpose,purpose_scope,mission_id,proposal_id,decision_id,execution_id,task_name,robot_id,actor_id,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6,$7,$8,$9,$10,$11)",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&proposal_id,&decision_id,&execution,&assignment.task_name,&assignment.robot_id,&actor.actor_id,&event]).await.map_err(database)?;
    if let Some(execution) = execution {
        tx.execute("INSERT INTO engram.swarm_command_outbox(tenant_id,site_id,purpose,purpose_scope,mission_id,execution_id,state) VALUES($1,$2,$3,ARRAY[$3],$4,$5,'PENDING')",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution]).await.map_err(database)?;
    }
    Ok(())
}
fn evaluation(value: i32) -> Result<&'static str, MissionError> {
    engram_core::proto::EvaluationResult::try_from(value)
        .ok()
        .and_then(|value| value.as_str_name().strip_prefix("EVALUATION_RESULT_"))
        .ok_or(MissionError::InvalidStoredState)
}
pub(super) fn utc(
    timestamp: Option<&prost_types::Timestamp>,
) -> Result<chrono::DateTime<chrono::Utc>, MissionError> {
    let timestamp = timestamp.ok_or(MissionError::InvalidStoredState)?;
    chrono::DateTime::from_timestamp(
        timestamp.seconds,
        u32::try_from(timestamp.nanos).map_err(|_| MissionError::InvalidStoredState)?,
    )
    .ok_or(MissionError::InvalidStoredState)
}

pub(super) async fn execution_request(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    execution: Uuid,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<(demo::SimulationExecutionRequested, String), MissionError> {
    let s = &state.definition.scope;
    let row=tx.query_opt("SELECT a.protobuf,o.state,r.actor_id,r.robot_id,r.proposal_id,r.decision_id,r.task_name FROM engram.swarm_execution_requests r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) JOIN engram.swarm_command_outbox o USING(tenant_id,site_id,purpose,mission_id,execution_id) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.execution_id=$5 FOR UPDATE OF o",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution]).await.map_err(database)?.ok_or(MissionError::ScopeDenied)?;
    let bytes: Vec<u8> = row.get(0);
    let validated = admission
        .decode(&bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let event = validated.event();
    if event.source_actor_id != source.as_bytes()
        || event.event_type != execution_wire::EVENT_TYPE
        || event.tenant_id != s.tenant_id.as_bytes()
        || event.site_id != s.site_id.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    let history = demo::MissionExecutionEvent::decode(
        event
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .value
            .as_slice(),
    )
    .map_err(|_| MissionError::InvalidStoredState)?;
    if history.scope.as_ref() != Some(&wire::scope_proto(s))
        || history.actor_id != row.get::<_, Uuid>(2).as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    candidate
        .evaluate(validated)
        .map_err(|_| MissionError::AdmissionDenied)?;
    let Some(Operation::Requested(request)) = history.operation else {
        return Err(MissionError::InvalidStoredState);
    };
    let command = request
        .command
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let proposal = request
        .proposal
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let decision = request
        .decision
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let input = request
        .input
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    if command.execution_id != execution.as_bytes()
        || command.robot_id != row.get::<_, Uuid>(3).as_bytes()
        || proposal.action_proposal_id != row.get::<_, Uuid>(4).as_bytes()
        || decision.decision_id != row.get::<_, Uuid>(5).as_bytes()
        || input.task_name != row.get::<_, String>(6)
    {
        return Err(MissionError::InvalidStoredState);
    }
    Ok((request, row.get(1)))
}

pub(super) struct AdmittedReport {
    pub report: demo::AdapterReport,
    pub event_id: Uuid,
    pub observed_at: prost_types::Timestamp,
}
pub(super) async fn reports(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    execution: Uuid,
    request: &demo::SimulationExecutionRequested,
    profile: &demo::SimulationExecutionProfile,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
) -> Result<Vec<AdmittedReport>, MissionError> {
    let s = &state.definition.scope;
    let rows=tx.query("SELECT r.event_id,r.report_cursor::text,a.protobuf FROM engram.swarm_execution_reports r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.execution_id=$5 ORDER BY r.report_cursor LIMIT 4097",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution]).await.map_err(database)?;
    if rows.len() > 4096 {
        return Err(MissionError::InvalidStoredState);
    }
    rows.iter()
        .map(|row| {
            admitted_report(
                row, state, execution, request, profile, admission, candidate,
            )
        })
        .collect()
}

pub(super) async fn latest_report(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    execution: Uuid,
    request: &demo::SimulationExecutionRequested,
    profile: &demo::SimulationExecutionProfile,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
) -> Result<Option<AdmittedReport>, MissionError> {
    let s = &state.definition.scope;
    let row = tx.query_opt("SELECT r.event_id,r.report_cursor::text,a.protobuf FROM engram.swarm_execution_reports r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.execution_id=$5 ORDER BY r.report_cursor DESC LIMIT 1", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution]).await.map_err(database)?;
    row.as_ref()
        .map(|row| {
            admitted_report(
                row, state, execution, request, profile, admission, candidate,
            )
        })
        .transpose()
}

fn admitted_report(
    row: &tokio_postgres::Row,
    state: &MissionSnapshot,
    execution: Uuid,
    request: &demo::SimulationExecutionRequested,
    profile: &demo::SimulationExecutionProfile,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
) -> Result<AdmittedReport, MissionError> {
    let s = &state.definition.scope;
    let bytes: Vec<u8> = row.get(2);
    let validated = admission
        .decode(&bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let envelope = validated.event();
    if envelope.tenant_id != s.tenant_id.as_bytes()
        || envelope.site_id != s.site_id.as_bytes()
        || envelope.source_actor_id != profile.driver_actor_id
        || envelope.event_type != execution_wire::REPORT_EVENT_TYPE
        || envelope.event_id != row.get::<_, Uuid>(0).as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    let report = demo::AdapterReport::decode(
        envelope
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .value
            .as_slice(),
    )
    .map_err(|_| MissionError::InvalidStoredState)?;
    let time = report
        .time
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    if report.execution_id != execution.as_bytes()
        || report.report_cursor.to_string() != row.get::<_, String>(1)
        || time.epoch != profile.run_epoch
        || time.run_id != s.run_id.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    super::execution_reports::check_lineage(&report, request, profile)?;
    let observed_at = envelope
        .observed_at
        .ok_or(MissionError::InvalidStoredState)?;
    candidate
        .evaluate(validated)
        .map_err(|_| MissionError::AdmissionDenied)?;
    Ok(AdmittedReport {
        report,
        event_id: row.get(0),
        observed_at,
    })
}
