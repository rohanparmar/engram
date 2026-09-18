//! Trusted native delivery and report reconciliation; never Outcome authority.

#[path = "driver_journal.rs"]
mod journal;

#[path = "driver_observations.rs"]
mod observations;

#[path = "driver_generation.rs"]
mod generation;

#[path = "driver_checkpoint.rs"]
mod checkpoint;

pub use checkpoint::{CheckpointSeal, FrozenCheckpoint, FrozenCheckpointHost};

pub use observations::{
    NativeOdometryCollector, ObservationModality, OdometrySource, OdometryWindow,
};

use std::path::Path;

use ed25519_dalek::SigningKey;
use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use engram_core::signature::KeyValidity;
use engram_hub::mission::{AuthenticatedActor, DriverWork, MissionStore};
use engram_mission::MissionError;
use uuid::Uuid;

use super::gateway::{GatewayBinding, GatewayClient, GatewayCredentials};

/// Operator-provisioned source key. It grants no authority by itself.
pub struct DriverReportSource {
    pub actor_id: Uuid,
    pub signing_key: SigningKey,
    pub key_validity: KeyValidity,
}

/// Delivery observations from one bounded sweep, not task completion.
#[derive(Default)]
pub struct DriverPoll {
    pub dispatched: Vec<Uuid>,
    pub admitted_reports: u32,
    pub dispatch_refusals: Vec<(Uuid, MissionError)>,
}

/// One bounded part of a sweep. A complete sweep starts at zero and follows
/// every returned cursor before restarting; no retained execution is omitted.
pub struct DriverPollPage {
    pub progress: DriverPoll,
    pub next_after_request_sequence: Option<u64>,
}

/// The owner releases the exact command; native reports return to that owner.
/// The private journal retains only original signed Event bytes for retries.
pub struct NativeMissionDriver {
    binding: GatewayBinding,
    operator: GatewayCredentials,
    driver: GatewayCredentials,
    actor: AuthenticatedActor,
    reports: journal::ReportJournal,
}

impl NativeMissionDriver {
    /// Open a dedicated, owned mode-0700 delivery directory. An existing
    /// journal must match the exact scope, boot, configuration and source key.
    ///
    /// # Errors
    /// Invalid identities, changed bindings, busy/nonprivate/unsafe files or
    /// exceeded journal capacity fail closed. This releases no command.
    pub fn open(
        binding: GatewayBinding,
        operator: GatewayCredentials,
        driver: GatewayCredentials,
        actor: AuthenticatedActor,
        source: DriverReportSource,
        directory: &Path,
    ) -> Result<Self, MissionError> {
        if operator.peer_uid != driver.peer_uid {
            return Err(MissionError::InvalidArgument);
        }
        let reports = journal::ReportJournal::open(directory, &binding, source, driver.peer_uid)?;
        Ok(Self {
            binding,
            operator,
            driver,
            actor,
            reports,
        })
    }

    /// Reconcile original IDs before any retry. Each sweep rescans original
    /// request sequence zero because delivery updates do not advance that key.
    /// No new execution ID, lease, source trust or verified result is minted.
    ///
    /// # Errors
    /// Authentication, scope, native protocol or durable report failures stop
    /// the sweep. Current owner dispatch refusals are reported per execution.
    pub async fn poll(&mut self, owner: &mut MissionStore<'_>) -> Result<DriverPoll, MissionError> {
        let mut result = DriverPoll::default();
        let mut after = 0;
        loop {
            let page = self.poll_bounded(owner, after, 16).await?;
            result.dispatched.extend(page.progress.dispatched);
            result.admitted_reports += page.progress.admitted_reports;
            result
                .dispatch_refusals
                .extend(page.progress.dispatch_refusals);
            let Some(next) = page.next_after_request_sequence else {
                break;
            };
            after = next;
        }
        Ok(result)
    }

    /// Reconcile at most one original execution with fresh owner discovery.
    /// Start at zero and follow every returned cursor to finish the sweep.
    /// Callers may release the owner lock between pages, never during an owner
    /// transaction. Historical verified stages still reconcile their native cut.
    ///
    /// # Errors
    /// The same current-source, authority, protocol and durability failures as
    /// `poll` stop the page. This does not extend any command or I/O deadline.
    pub async fn poll_page(
        &mut self,
        owner: &mut MissionStore<'_>,
        after: u64,
    ) -> Result<DriverPollPage, MissionError> {
        self.poll_bounded(owner, after, 1).await
    }

    async fn poll_bounded(
        &mut self,
        owner: &mut MissionStore<'_>,
        after: u64,
        maximum: u32,
    ) -> Result<DriverPollPage, MissionError> {
        let mission = Uuid::from_slice(&self.binding.scope.mission_id)
            .map_err(|_| MissionError::InvalidArgument)?;
        let mut result = DriverPoll::default();
        let page = owner
            .read_driver_work(&self.actor, mission, after, maximum)
            .await?;
        for work in page.items {
            let (mut native, _) = GatewayClient::connect(&self.driver)
                .await
                .map_err(|_| MissionError::InvalidStoredState)?;
            // Fresh authenticated observation validates the initialized
            // full binding before reconciliation as well as dispatch.
            let current = native
                .sample_session(&self.binding, work.robot_id)
                .await
                .map_err(|_| MissionError::InvalidStoredState)?;
            let reconciled = native
                .request(Payload::Reconcile(demo::GatewayReconcile {
                    execution_ids: vec![work.execution_id.as_bytes().to_vec()],
                }))
                .await
                .map_err(|_| MissionError::InvalidStoredState)?;
            let reports = match reconciled.result {
                Some(Reply::Reports(reports)) => reports,
                Some(Reply::Error(error))
                    if error.code == demo::ErrorCode::UnknownEffect as i32
                        && error.reason == "EXECUTION_NOT_ACCEPTED"
                        && matches!(
                            work.delivery,
                            demo::CommandDeliveryState::Pending
                                | demo::CommandDeliveryState::Dispatched
                        ) =>
                {
                    let command = match owner
                        .dispatch_command(&self.actor, mission, work.execution_id, &current)
                        .await
                    {
                        Ok(command) => command,
                        Err(error) => {
                            result.dispatch_refusals.push((work.execution_id, error));
                            continue;
                        }
                    };
                    if command.scope.as_ref() != Some(&self.binding.scope)
                        || command.execution_id != work.execution_id.as_bytes()
                        || command.robot_id != work.robot_id.as_bytes()
                    {
                        return Err(MissionError::InvalidStoredState);
                    }
                    let (mut operator, _) = GatewayClient::connect(&self.operator)
                        .await
                        .map_err(|_| MissionError::InvalidStoredState)?;
                    if operator.boot_id() != self.binding.boot_id.as_bytes() {
                        return Err(MissionError::InvalidStoredState);
                    }
                    let granted = operator
                        .request(Payload::Grant(demo::GatewayGrant {
                            command: Some(command.clone()),
                        }))
                        .await
                        .map_err(|_| MissionError::InvalidStoredState)?;
                    if granted.result != Some(Reply::Grant(command.clone())) {
                        return Err(MissionError::AdmissionDenied);
                    }
                    let executed = native
                        .request(Payload::Execute(command))
                        .await
                        .map_err(|_| MissionError::InvalidStoredState)?;
                    let Some(Reply::Reports(reports)) = executed.result else {
                        return Err(MissionError::AdmissionDenied);
                    };
                    result.dispatched.push(work.execution_id);
                    reports
                }
                _ => return Err(MissionError::InvalidStoredState),
            };
            result.admitted_reports += self.admit_reports(owner, mission, &work, reports).await?;
        }
        if page.has_more && page.next_after_request_sequence <= after {
            return Err(MissionError::InvalidStoredState);
        }
        Ok(DriverPollPage {
            progress: result,
            next_after_request_sequence: page.has_more.then_some(page.next_after_request_sequence),
        })
    }

    async fn admit_reports(
        &mut self,
        owner: &mut MissionStore<'_>,
        mission: Uuid,
        work: &DriverWork,
        reports: demo::GatewayReports,
    ) -> Result<u32, MissionError> {
        if reports.reports.is_empty() || reports.reports.len() > 512 {
            return Err(MissionError::InvalidStoredState);
        }
        let mut previous = 0;
        let mut admitted = 0;
        for report in reports.reports {
            if report.execution_id != work.execution_id.as_bytes()
                || report.report_cursor <= previous
            {
                return Err(MissionError::InvalidStoredState);
            }
            previous = report.report_cursor;
            if report.report_cursor <= work.last_report_cursor {
                continue;
            }
            let signed = self.reports.retain(&report)?;
            owner
                .record_adapter_report(&self.actor, mission, &signed)
                .await?;
            admitted += 1;
        }
        Ok(admitted)
    }
}
