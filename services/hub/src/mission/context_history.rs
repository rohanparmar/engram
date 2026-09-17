//! Bounded public projections from admitted execution history and its indexes.
use super::{
    context::PublicScope, database, execution_wire, wire, AuthenticatedActor, OwnerConfiguration,
};
use engram_core::{
    demo::{
        self, mission_execution_entry::Operation as PublicOperation,
        mission_execution_event::Operation, ProcessRole,
    },
    event::SchemaAdmission,
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_mission::MissionError;
use prost::Message;
use tokio_postgres::{Row, Transaction};
use uuid::Uuid;

pub(super) enum RequestSelector<'a> {
    Decision(Uuid),
    Execution(Uuid),
    Task(&'a str),
}
pub(super) struct ExecutionRequest {
    pub record: demo::SimulationExecutionRequested,
    event: Uuid,
    pub sequence: u64,
    actor: Uuid,
    pub robot: Uuid,
    execution: Option<Uuid>,
    delivery: Option<String>,
}
impl ExecutionRequest {
    pub fn delivery(&self) -> Result<demo::CommandDeliveryState, MissionError> {
        match (self.execution, self.delivery.as_deref()) {
            (None, None) => Ok(demo::CommandDeliveryState::Unspecified),
            (Some(_), Some("PENDING")) => Ok(demo::CommandDeliveryState::Pending),
            (Some(_), Some("DISPATCHED")) => Ok(demo::CommandDeliveryState::Dispatched),
            (Some(_), Some("ACKNOWLEDGED")) => Ok(demo::CommandDeliveryState::Acknowledged),
            (Some(_), Some("UNKNOWN")) => Ok(demo::CommandDeliveryState::Unknown),
            _ => Err(MissionError::InvalidStoredState),
        }
    }
}
pub(super) struct ExecutionReader<'a, 'tx, 'registry> {
    pub tx: &'a Transaction<'tx>,
    pub view: &'a PublicScope,
    pub config: &'a OwnerConfiguration,
    pub candidate: &'a SourceAdmissionPolicySnapshot,
    pub admission: &'a SchemaAdmission<'registry>,
}

impl ExecutionReader<'_, '_, '_> {
    pub async fn receipt(
        &self,
        actor: &AuthenticatedActor,
        key: &str,
    ) -> Result<Option<demo::IntentReceipt>, MissionError> {
        let s = &self.view.state.definition.scope;
        let Some(row)=self.tx.query_opt("SELECT request_sha256,receipt_wire FROM engram.swarm_operations WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND actor_id=$5 AND idempotency_key=$6",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&actor.actor_id,&key]).await.map_err(database)? else {return Ok(None);};
        let bytes: Vec<u8> = row.get(1);
        let receipt = demo::IntentReceipt::decode(bytes.as_slice())
            .map_err(|_| MissionError::InvalidStoredState)?;
        if receipt.encode_to_vec() != bytes
            || receipt.intent_sha256 != row.get::<_, Vec<u8>>(0)
            || receipt.idempotency_key != key
            || receipt.mission_id != s.mission_id.as_bytes()
            || receipt.event_cursor > self.view.state.mission_sequence
        {
            return Err(MissionError::InvalidStoredState);
        }
        Ok(Some(receipt))
    }

    pub async fn request(
        &self,
        selector: RequestSelector<'_>,
    ) -> Result<Option<ExecutionRequest>, MissionError> {
        let (decision, execution, task) = match selector {
            RequestSelector::Decision(id) => (Some(id), None, None),
            RequestSelector::Execution(id) => (None, Some(id), None),
            RequestSelector::Task(name) => (None, None, Some(name)),
        };
        let s = &self.view.state.definition.scope;
        let row=self.tx.query_opt("SELECT h.mission_sequence::text,r.event_id,a.protobuf,r.actor_id,r.robot_id,r.proposal_id,r.decision_id,r.task_name,r.execution_id,o.state FROM engram.swarm_execution_requests r JOIN engram.swarm_mission_history h USING(tenant_id,site_id,purpose,mission_id,event_id) JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) LEFT JOIN engram.swarm_command_outbox o USING(tenant_id,site_id,purpose,mission_id,execution_id) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND (r.decision_id=$5 OR r.execution_id=$6 OR (r.task_name=$7 AND r.execution_id IS NOT NULL)) ORDER BY h.mission_sequence DESC LIMIT 1",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&decision,&execution,&task]).await.map_err(database)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let history = self.admitted(&row)?;
        let Some(Operation::Requested(record)) = history.operation else {
            return Err(MissionError::InvalidStoredState);
        };
        let proposal = record
            .proposal
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let decision = record
            .decision
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let input = record
            .input
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let robot: Uuid = row.get(4);
        let actor: Uuid = row.get(3);
        let execution: Option<Uuid> = row.get(8);
        if history.actor_id != actor.as_bytes()
            || proposal.action_proposal_id != row.get::<_, Uuid>(5).as_bytes()
            || proposal.robot_id != robot.as_bytes()
            || decision.decision_id != row.get::<_, Uuid>(6).as_bytes()
            || input.task_name != row.get::<_, String>(7)
            || input.authenticated_actor_id != actor.as_bytes()
            || record
                .command
                .as_ref()
                .map(|c| wire::id(&c.execution_id))
                .transpose()?
                != execution
        {
            return Err(MissionError::InvalidStoredState);
        }
        Ok(Some(ExecutionRequest {
            record,
            event: row.get(1),
            sequence: history.mission_sequence,
            actor,
            robot,
            execution,
            delivery: row.get(9),
        }))
    }

    pub fn authorize_request(
        &self,
        actor: &AuthenticatedActor,
        request: &ExecutionRequest,
    ) -> Result<(), MissionError> {
        if actor.role == ProcessRole::Worker
            && (request.actor != actor.actor_id || Some(request.robot) != self.view.worker_robot)
        {
            return Err(MissionError::ScopeDenied);
        }
        Ok(())
    }
    pub fn check_receipt(
        actor: &AuthenticatedActor,
        receipt: &demo::IntentReceipt,
        request: &ExecutionRequest,
    ) -> Result<(), MissionError> {
        let intent = request
            .record
            .intent
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if request.actor != actor.actor_id
            || intent.idempotency_key != receipt.idempotency_key
            || wire::request_hash("skill", &[&intent.encode_to_vec()]).as_slice()
                != receipt.intent_sha256
            || decision_context(request)?.execution_id != receipt.execution_id
            || request.sequence != receipt.event_cursor
        {
            return Err(MissionError::InvalidStoredState);
        }
        Ok(())
    }
    pub async fn summary(
        &self,
        request: &ExecutionRequest,
    ) -> Result<demo::MissionExecutionSummary, MissionError> {
        let mut summary = demo::MissionExecutionSummary {
            decision: Some(decision_context(request)?),
            command_delivery: request.delivery()? as i32,
            ..Default::default()
        };
        if request.execution.is_some() {
            for kind in ["report", "outcome"] {
                if let Some(entry) = self.entries(request, 0, 1, kind, true).await?.pop() {
                    match entry.operation {
                        Some(PublicOperation::Report(report)) => {
                            summary.latest_report = Some(report);
                        }
                        Some(PublicOperation::Outcome(outcome)) => {
                            summary.latest_outcome = Some(outcome);
                        }
                        _ => return Err(MissionError::InvalidStoredState),
                    }
                }
            }
        }
        Ok(summary)
    }

    pub async fn entries(
        &self,
        request: &ExecutionRequest,
        after: u64,
        count: usize,
        kind: &str,
        descending: bool,
    ) -> Result<Vec<demo::MissionExecutionEntry>, MissionError> {
        let s = &self.view.state.definition.scope;
        let profile = self
            .view
            .profile
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let driver = wire::id(&profile.driver_actor_id)?;
        // The retained driver operation links each original report index to its
        // owner history Event. No report payload or global ID implies order.
        let order = if descending { "DESC" } else { "ASC" };
        let sql=format!("WITH origins(kind,event_id) AS (SELECT 'decision',$6::uuid UNION ALL SELECT 'report',o.event_id FROM engram.swarm_execution_reports r JOIN engram.swarm_operations o ON o.tenant_id=r.tenant_id AND o.site_id=r.site_id AND o.purpose=r.purpose AND o.mission_id=r.mission_id AND o.actor_id=$7 AND o.idempotency_key='report-' || r.execution_id::text || '-' || r.report_cursor::text WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.execution_id=$5 UNION ALL SELECT 'outcome',event_id FROM engram.swarm_execution_verifications WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND execution_id=$5) SELECT h.mission_sequence::text,h.event_id,a.protobuf,k.kind FROM origins k JOIN engram.swarm_mission_history h ON h.event_id=k.event_id JOIN engram.event_admission_records a ON a.tenant_id=h.tenant_id AND a.site_id=h.site_id AND a.event_id=h.event_id WHERE h.tenant_id=$1 AND h.site_id=$2 AND h.purpose=$3 AND h.mission_id=$4 AND h.mission_sequence>$8::text::numeric AND ($9::text='' OR k.kind=$9) ORDER BY h.mission_sequence {order} LIMIT $10");
        let rows = self
            .tx
            .query(
                &sql,
                &[
                    &s.tenant_id,
                    &s.site_id,
                    &s.purpose,
                    &s.mission_id,
                    &request.execution,
                    &request.event,
                    &driver,
                    &after.to_string(),
                    &kind,
                    &i64::try_from(count).map_err(|_| MissionError::InvalidArgument)?,
                ],
            )
            .await
            .map_err(database)?;
        rows.iter().map(|row| self.entry(row, request)).collect()
    }

    fn admitted(&self, row: &Row) -> Result<demo::MissionExecutionEvent, MissionError> {
        let bytes: Vec<u8> = row.get(2);
        let valid = self
            .admission
            .decode(&bytes)
            .map_err(|_| MissionError::InvalidStoredState)?;
        let event = valid.event();
        let s = &self.view.state.definition.scope;
        if event.source_actor_id != self.config.source_actor_id.as_bytes()
            || event.tenant_id != s.tenant_id.as_bytes()
            || event.site_id != s.site_id.as_bytes()
            || event.event_id != row.get::<_, Uuid>(1).as_bytes()
            || event.event_type != execution_wire::EVENT_TYPE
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
            || history.mission_sequence
                != row
                    .get::<_, String>(0)
                    .parse::<u64>()
                    .map_err(|_| MissionError::InvalidStoredState)?
            || history.mission_sequence > self.view.state.mission_sequence
        {
            return Err(MissionError::InvalidStoredState);
        }
        self.candidate
            .evaluate(valid)
            .map_err(|_| MissionError::AdmissionDenied)?;
        Ok(history)
    }
    fn entry(
        &self,
        row: &Row,
        request: &ExecutionRequest,
    ) -> Result<demo::MissionExecutionEntry, MissionError> {
        let history = self.admitted(row)?;
        let profile = self
            .view
            .profile
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let kind: String = row.get(3);
        let operation = match history.operation {
            Some(Operation::Requested(record))
                if kind == "decision"
                    && row.get::<_, Uuid>(1) == request.event
                    && record == request.record =>
            {
                PublicOperation::Decision(decision_context(request)?)
            }
            Some(Operation::Reported(record))
                if kind == "report" && history.actor_id == profile.driver_actor_id =>
            {
                let report = record.report.ok_or(MissionError::InvalidStoredState)?;
                if Some(wire::id(&report.execution_id)?) != request.execution
                    || history.idempotency_key
                        != format!(
                            "report-{}-{}",
                            wire::id(&report.execution_id)?,
                            report.report_cursor
                        )
                {
                    return Err(MissionError::InvalidStoredState);
                }
                PublicOperation::Report(demo::MissionReportContext {
                    report_cursor: report.report_cursor,
                    phase: report.phase,
                    sample_time: report.time,
                    produced_at: report.produced_at,
                })
            }
            Some(Operation::Verified(record))
                if kind == "outcome" && history.actor_id == profile.verifier_actor_id =>
            {
                let outcome = record.outcome.ok_or(MissionError::InvalidStoredState)?;
                let verification = record
                    .verification
                    .ok_or(MissionError::InvalidStoredState)?;
                if Some(wire::id(&verification.execution_id)?) != request.execution
                    || outcome.authorization_decision_id != decision_context(request)?.decision_id
                    || outcome.action_proposal_id != decision_context(request)?.proposal_id
                {
                    return Err(MissionError::InvalidStoredState);
                }
                PublicOperation::Outcome(demo::MissionOutcomeContext {
                    outcome_id: outcome.action_outcome_id,
                    verification_id: verification.verification_id,
                    status: outcome.status,
                    verdict: verification.verdict,
                    failure_codes: outcome.failure_codes,
                    started_at: outcome.started_at,
                    ended_at: outcome.ended_at,
                    observation_ids: verification.observation_ids,
                    task_revision: verification.task_revision,
                })
            }
            _ => return Err(MissionError::InvalidStoredState),
        };
        Ok(demo::MissionExecutionEntry {
            mission_sequence: history.mission_sequence,
            event_id: row.get::<_, Uuid>(1).as_bytes().to_vec(),
            operation: Some(operation),
        })
    }
}
fn decision_context(
    request: &ExecutionRequest,
) -> Result<demo::MissionDecisionContext, MissionError> {
    let proposal = request
        .record
        .proposal
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let decision = request
        .record
        .decision
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    Ok(demo::MissionDecisionContext {
        proposal_id: proposal.action_proposal_id.clone(),
        decision_id: decision.decision_id.clone(),
        execution_id: request
            .execution
            .map(|id| id.as_bytes().to_vec())
            .unwrap_or_default(),
        final_decision: decision.final_decision,
        reason_codes: decision.reason_codes.clone(),
    })
}
