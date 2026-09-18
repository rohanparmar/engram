//! Authenticated controller history is reconciliation evidence, never success.
use super::{
    append, database, execution, execution_postgres, execution_wire, postgres, wire,
    AuthenticatedActor, MissionStore,
};
use crate::events::{
    append_local_candidate_event_in_transaction, require_current_local_candidate,
    scope_transaction, EventAppendDisposition,
};
use engram_core::demo::{self, mission_execution_event::Operation, AdapterPhase, ProcessRole};
use engram_mission::MissionError;
use prost::Message;
use uuid::Uuid;

impl MissionStore<'_> {
    /// Retain exact signed driver reports for the original execution, including
    /// STARTED so a cold process recovers original production observations.
    /// Uncalibrated producer UTC never represents an exact actuation trace.
    /// Local completion never closes a task or releases reservations.
    ///
    /// # Errors
    /// Wrong authority/scope/run, conflicting cursors, regressions, or failed
    /// admission leave both canonical source and mission history unchanged.
    #[allow(
        clippy::too_many_lines,
        reason = "source report, retained cursor and mission order commit atomically"
    )]
    pub async fn record_adapter_report(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        signed_event: &[u8],
    ) -> Result<Uuid, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Driver {
            return Err(MissionError::ScopeDenied);
        }
        let validated = self
            .ledger
            .schema_admission
            .decode(signed_event)
            .map_err(|_| MissionError::AdmissionDenied)?;
        let envelope = validated.event();
        if envelope.event_type != execution_wire::REPORT_EVENT_TYPE
            || envelope.source_actor_id != actor.actor_id.as_bytes()
        {
            return Err(MissionError::ScopeDenied);
        }
        let report = demo::AdapterReport::decode(
            envelope
                .payload
                .as_ref()
                .ok_or(MissionError::AdmissionDenied)?
                .value
                .as_slice(),
        )
        .map_err(|_| MissionError::AdmissionDenied)?;
        let event = wire::id(&envelope.event_id)?;
        let execution_id = wire::id(&report.execution_id)?;
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let mut state = postgres::load(&tx, &self.configuration, mission, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        if actor.generation != state.coordinator_generation {
            return Err(MissionError::StaleGeneration);
        }
        let s = &state.definition.scope;
        let profile = execution_postgres::profile(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?
        .ok_or(MissionError::ScopeDenied)?;
        execution::check_sources(&self.candidate, &self.configuration, &profile)?;
        if envelope.tenant_id != s.tenant_id.as_bytes()
            || envelope.site_id != s.site_id.as_bytes()
            || profile.driver_actor_id != actor.actor_id.as_bytes()
        {
            return Err(MissionError::ScopeDenied);
        }
        self.candidate
            .evaluate(validated)
            .map_err(|_| MissionError::AdmissionDenied)?;
        let (request, _) = execution_postgres::execution_request(
            &tx,
            &state,
            execution_id,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        check_lineage(&report, &request, &profile)?;
        if let Some(row)=tx.query_opt("SELECT r.event_id,a.protobuf FROM engram.swarm_execution_reports r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.execution_id=$5 AND r.report_cursor=$6::text::numeric",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution_id,&report.report_cursor.to_string()]).await.map_err(database)? {
            if row.get::<_,Uuid>(0)!=event || row.get::<_,Vec<u8>>(1)!=signed_event {return Err(MissionError::IdempotencyConflict);}
            return Ok(event);
        }
        let reports = execution_postgres::reports(
            &tx,
            &state,
            execution_id,
            &request,
            &profile,
            &self.ledger.schema_admission,
            &self.candidate,
        )
        .await?;
        if reports.len() >= 4096 {
            return Err(MissionError::InvalidArgument);
        }
        check_progress(reports.last().map(|entry| &entry.report), &report)?;
        let admitted = append_local_candidate_event_in_transaction(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            signed_event,
        )
        .await
        .map_err(|_| MissionError::Database)?;
        if !matches!(admitted.disposition,EventAppendDisposition::Accepted(ref durable)|EventAppendDisposition::Duplicate(ref durable) if durable.event_id==event)
        {
            return Err(MissionError::AdmissionDenied);
        }
        tx.execute("INSERT INTO engram.swarm_execution_reports(tenant_id,site_id,purpose,purpose_scope,mission_id,execution_id,report_cursor,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6::text::numeric,$7)",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution_id,&report.report_cursor.to_string(),&event]).await.map_err(database)?;
        let delivery = if report.phase == AdapterPhase::Unknown as i32 {
            "UNKNOWN"
        } else {
            "ACKNOWLEDGED"
        };
        tx.execute("UPDATE engram.swarm_command_outbox SET state=$6 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND execution_id=$5",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution_id,&delivery]).await.map_err(database)?;
        let key = format!("report-{execution_id}-{}", report.report_cursor);
        let hash = wire::request_hash("adapter-report", &[signed_event]);
        state.mission_sequence = state
            .mission_sequence
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?;
        let change = execution::history(
            &state,
            actor,
            &key,
            hash,
            Operation::Reported(demo::SimulationExecutionReported {
                report: Some(report),
                report_event_id: event.as_bytes().to_vec(),
            }),
        );
        let previous = postgres::last_event(&tx, &state).await?;
        let history = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            execution_wire::payload(&change),
            Some(previous),
        )
        .await?;
        postgres::update_head(&tx, &state, history).await?;
        postgres::record(
            &tx,
            &state,
            actor,
            &super::receipt(&state, &key, hash, vec![]),
            history,
        )
        .await?;
        tx.commit().await.map_err(database)?;
        Ok(event)
    }
}

pub(super) fn check_lineage(
    report: &demo::AdapterReport,
    request: &demo::SimulationExecutionRequested,
    profile: &demo::SimulationExecutionProfile,
) -> Result<(), MissionError> {
    let command = request
        .command
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let input = request
        .input
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let scope = command
        .scope
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let time = report
        .time
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    if report.execution_id != command.execution_id
        || report.gateway_boot_id
            != command
                .lease
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?
                .gateway_boot_id
        || command.run_epoch != profile.run_epoch
        || time.run_id != scope.run_id
        || time.epoch != command.run_epoch
        || time.tick < input.run_tick
        || report.produced_monotonic_ns < input.gateway_monotonic_ns
    {
        return Err(MissionError::ScopeDenied);
    }
    Ok(())
}
pub(super) fn terminal(phase: i32) -> bool {
    matches!(
        AdapterPhase::try_from(phase),
        Ok(AdapterPhase::Completed
            | AdapterPhase::Stopped
            | AdapterPhase::Unknown
            | AdapterPhase::Failed)
    )
}
pub(super) fn check_progress(
    previous: Option<&demo::AdapterReport>,
    report: &demo::AdapterReport,
) -> Result<(), MissionError> {
    let phase = AdapterPhase::try_from(report.phase).map_err(|_| MissionError::ScopeDenied)?;
    let allowed = if let Some(previous) = previous {
        report.report_cursor > previous.report_cursor
            && report.produced_monotonic_ns > previous.produced_monotonic_ns
            && execution_wire::production_time(report)? >= execution_wire::production_time(previous)?
            && report
                .time
                .as_ref()
                .zip(previous.time.as_ref())
                .is_some_and(|(now, before)| now.tick >= before.tick)
            // Loss of an authenticated durable cut may conservatively append
            // UNKNOWN after completion; it can never resurrect execution.
            && (!terminal(previous.phase)
                || (previous.phase != AdapterPhase::Unknown as i32 && phase == AdapterPhase::Unknown))
            && phase != AdapterPhase::Accepted
            && (previous.phase != AdapterPhase::StopRequested as i32
                || matches!(
                    phase,
                    AdapterPhase::Stopped | AdapterPhase::Unknown | AdapterPhase::Failed
                ))
            && !(previous.phase != AdapterPhase::Accepted as i32 && phase == AdapterPhase::Started)
    } else {
        matches!(
            phase,
            AdapterPhase::Accepted
                | AdapterPhase::Started
                | AdapterPhase::Unknown
                | AdapterPhase::Failed
        )
    };
    if !allowed {
        return Err(MissionError::ScopeDenied);
    }
    Ok(())
}
