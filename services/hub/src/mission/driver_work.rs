//! Read-only discovery for the trusted driver, independent of dispatch eligibility.
use super::{
    context::PublicScope,
    context_history::{ExecutionReader, RequestSelector},
    database, execution, execution_postgres, execution_reports, execution_wire, postgres,
    AuthenticatedActor, MissionStore,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::demo::{CommandDeliveryState, ProcessRole};
use engram_mission::MissionError;
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

/// Original command identity and current reconciliation progress. No grant is released.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverWork {
    pub execution_id: Uuid,
    pub robot_id: Uuid,
    /// Exact retained participants whose public sensors can support this effect.
    pub participant_robot_ids: Vec<Uuid>,
    pub binding_sha256: [u8; 32],
    pub requested_sequence: u64,
    pub delivery: CommandDeliveryState,
    pub last_report_cursor: u64,
    /// Exact v6 stage is canonically VERIFIED for this original execution.
    /// Scheduling only: original work and history remain discoverable.
    pub stage_verified: bool,
}

/// A bounded page ordered by original, mission-local request sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverWorkPage {
    pub mission_sequence: u64,
    pub items: Vec<DriverWork>,
    pub next_after_request_sequence: u64,
    pub has_more: bool,
}

impl MissionStore<'_> {
    /// Discover pending and unresolved commands for the current trusted driver.
    /// Start each polling sweep at zero: delivery/report changes do not advance
    /// the original request cursor. Zero items requests the default 16; max 64.
    /// This is a Rust launcher seam, not a public model or HTTP operation.
    ///
    /// Changed Cedar policy, manifest or expired lease still blocks dispatch,
    /// but cannot conceal an original execution that needs reconciliation.
    /// Only VERIFIED tasks are omitted; no report is represented by cursor 0.
    /// V6 stage finality is projected without omitting its original row. The
    /// driver must still reconcile it to detect loss of its retained native cut.
    ///
    /// # Errors
    /// Refuses stale identity/generation/source admission, invalid page bounds
    /// and inconsistent admitted request/report lineage. Appends no state.
    #[allow(
        clippy::too_many_lines,
        reason = "current driver authentication and bounded admitted lineage share one read transaction"
    )]
    pub async fn read_driver_work(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        after_request_sequence: u64,
        max_items: u32,
    ) -> Result<DriverWorkPage, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Driver {
            return Err(MissionError::ScopeDenied);
        }
        let count = if max_items == 0 { 16 } else { max_items };
        if count > 64 {
            return Err(MissionError::InvalidArgument);
        }
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&tx, &self.configuration, mission, false)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        if actor.generation != state.coordinator_generation {
            return Err(MissionError::StaleGeneration);
        }
        let (_, _, execution) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let profile = execution.profile.clone().ok_or(MissionError::ScopeDenied)?;
        if profile.driver_actor_id != actor.actor_id.as_bytes() {
            return Err(MissionError::ScopeDenied);
        }
        // Discovery authenticates its own reporting source. Unrelated sensor
        // or verifier expiry cannot conceal an original execution to reconcile.
        execution::check_driver_source(
            &self.candidate,
            &self.configuration,
            &profile.driver_actor_id,
        )?;
        if after_request_sequence > state.mission_sequence {
            return Err(MissionError::InvalidArgument);
        }
        let s = &state.definition.scope;
        // Missing history/task indexes must refuse, not hide unresolved work.
        // The reader also validates each returned original request and outbox.
        let rows = tx.query("SELECT r.execution_id,h.mission_sequence::text FROM engram.swarm_execution_requests r LEFT JOIN engram.swarm_mission_history h USING(tenant_id,site_id,purpose,mission_id,event_id) LEFT JOIN engram.swarm_tasks t USING(tenant_id,site_id,purpose,mission_id,task_name) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.execution_id IS NOT NULL AND t.state IS DISTINCT FROM 'VERIFIED' AND (h.mission_sequence>$5::text::numeric OR h.mission_sequence IS NULL) ORDER BY h.mission_sequence ASC NULLS FIRST LIMIT $6", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&after_request_sequence.to_string(),&(i64::from(count)+1)]).await.map_err(database)?;
        let view = PublicScope {
            state,
            profile: Some(profile),
            worker_robot: None,
            execution: Box::new(execution),
        };
        let reader = ExecutionReader {
            tx: &tx,
            view: &view,
            config: &self.configuration,
            candidate: &self.candidate,
            admission: &self.ledger.schema_admission,
        };
        let profile = view
            .profile
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let mut page = DriverWorkPage {
            mission_sequence: view.state.mission_sequence,
            items: Vec::with_capacity(rows.len()),
            next_after_request_sequence: after_request_sequence,
            has_more: rows.len() > count as usize,
        };
        let mut previous = after_request_sequence;
        for row in rows {
            let execution: Uuid = row.get(0);
            let sequence = row
                .get::<_, Option<String>>(1)
                .ok_or(MissionError::InvalidStoredState)?
                .parse::<u64>()
                .map_err(|_| MissionError::InvalidStoredState)?;
            let request = reader
                .request(RequestSelector::Execution(execution))
                .await?
                .ok_or(MissionError::InvalidStoredState)?;
            let input = request
                .record
                .input
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            if sequence <= previous
                || request.sequence != sequence
                || !view.state.tasks.contains_key(&input.task_name)
                || input.execution_profile_sha256 != execution_wire::digest(profile)
            {
                return Err(MissionError::InvalidStoredState);
            }
            let report = execution_postgres::latest_report(
                &tx,
                &view.state,
                execution,
                &request.record,
                profile,
                &self.ledger.schema_admission,
                &self.candidate,
            )
            .await?;
            if let Some(report) = &report {
                execution_reports::check_lineage(&report.report, &request.record, profile)?;
            }
            previous = sequence;
            let delivery = request.delivery()?;
            // Validate the lookahead as well, including strict cursor order.
            if page.items.len() < count as usize {
                page.items.push(DriverWork {
                    execution_id: execution,
                    robot_id: request.robot,
                    binding_sha256: request
                        .record
                        .command
                        .as_ref()
                        .ok_or(MissionError::InvalidStoredState)?
                        .binding_sha256
                        .as_slice()
                        .try_into()
                        .map_err(|_| MissionError::InvalidStoredState)?,
                    participant_robot_ids: if input.participants.is_empty() {
                        vec![request.robot]
                    } else {
                        input
                            .participants
                            .iter()
                            .map(|participant| super::wire::id(&participant.robot_id))
                            .collect::<Result<_, _>>()?
                    },
                    requested_sequence: sequence,
                    delivery,
                    last_report_cursor: report.map_or(0, |value| value.report.report_cursor),
                    stage_verified: verified_stage(
                        &profile.schema_version,
                        view.execution.stages.as_ref(),
                        &input.task_name,
                        &request
                            .record
                            .command
                            .as_ref()
                            .ok_or(MissionError::InvalidStoredState)?
                            .stage_name,
                        execution,
                    )?,
                });
                page.next_after_request_sequence = sequence;
            }
        }
        tx.commit().await.map_err(database)?;
        Ok(page)
    }
}

fn verified_stage(
    profile: &str,
    stages: Option<&engram_mission::stages::StageState>,
    task: &str,
    stage: &str,
    execution: Uuid,
) -> Result<bool, MissionError> {
    if !super::execution_carrier::full_profile(profile) || stage.is_empty() {
        return Ok(false);
    }
    let progress = stages
        .ok_or(MissionError::InvalidStoredState)?
        .progress(task, stage)
        .map_err(|_| MissionError::InvalidStoredState)?;
    if progress.execution_id != Some(execution) {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(progress.status == engram_mission::stages::StageStatus::Verified)
}

#[cfg(test)]
#[path = "driver_work_tests.rs"]
mod tests;
