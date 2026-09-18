//! Admit original native reports before opening an already-persisted restart fence.
use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use engram_hub::mission::MissionStore;
use engram_mission::{valid_id, MissionError};
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{GatewayClient, NativeMissionDriver};

impl NativeMissionDriver {
    /// Reconcile every accepted native execution into the current canonical
    /// generation before activating its already-begun operator barrier.
    /// The trusted restart owner persists BEGIN before canonical replacement,
    /// then reopens this driver with exactly the next generation.
    /// No new command, lease, policy or Outcome is created here.
    ///
    /// # Errors
    /// Stale authority, failed admission, changed native reports or unavailable
    /// terminal cuts refuse activation. Retrying preserves original Event bytes.
    pub async fn reconcile_generation(
        &mut self,
        owner: &mut MissionStore<'_>,
        transition: &demo::GatewayGenerationTransition,
    ) -> Result<demo::GatewayGenerationState, MissionError> {
        let identity = Uuid::from_slice(&transition.transition_id)
            .map_err(|_| MissionError::InvalidArgument)?;
        if !valid_id(identity)
            || transition.configuration_sha256 != self.binding.configuration_sha256
            || transition.expected_generation == 0
            || transition.expected_generation.checked_add(1) != Some(transition.next_generation)
            || transition.phase != demo::GatewayGenerationPhase::Begin as i32
            || !transition.reconciled.is_empty()
        {
            return Err(MissionError::InvalidArgument);
        }
        if self.actor.generation() != transition.next_generation {
            return Err(MissionError::StaleGeneration);
        }
        let mission = Uuid::from_slice(&self.binding.scope.mission_id)
            .map_err(|_| MissionError::InvalidArgument)?;
        // Even an empty page checks current canonical identity, generation,
        // profile and reporting-source admission. It is not our accepted-ID set:
        // finalized parents can be omitted from ordinary driver scheduling.
        owner.read_driver_work(&self.actor, mission, 0, 1).await?;
        let state = self.generation_transition(transition.clone()).await?;
        if state.current_generation == transition.next_generation && !state.dispatch_blocked {
            return Ok(state);
        }
        if state.current_generation != transition.expected_generation || !state.dispatch_blocked {
            return Err(MissionError::StaleGeneration);
        }
        if state.required_reconciliation.len() > 4096
            || state
                .required_reconciliation
                .windows(2)
                .any(|pair| pair[0].execution_id >= pair[1].execution_id)
        {
            return Err(MissionError::InvalidStoredState);
        }
        let mut activation = transition.clone();
        activation.phase = demo::GatewayGenerationPhase::Activate as i32;
        for required in state.required_reconciliation {
            activation.reconciled.push(
                self.reconcile_original_execution(owner, mission, required)
                    .await?,
            );
        }
        owner.read_driver_work(&self.actor, mission, 0, 1).await?;
        let activated = self.generation_transition(activation).await?;
        if activated.current_generation != transition.next_generation || activated.dispatch_blocked
        {
            return Err(MissionError::StaleGeneration);
        }
        Ok(activated)
    }

    pub(super) async fn reconcile_original_execution(
        &mut self,
        owner: &mut MissionStore<'_>,
        mission: Uuid,
        required: demo::GatewayExecutionReconciliation,
    ) -> Result<demo::GatewayExecutionReconciliation, MissionError> {
        let (current, reports) = self.read_original_execution(&required).await?;
        for report in reports.reports {
            let signed = self.reports.retain(&report)?;
            owner
                .record_adapter_report(&self.actor, mission, &signed)
                .await?;
        }
        Ok(current)
    }

    // The read still asks native Reconcile to validate each original terminal CAS.
    // An exact canonical checkpoint needs no new signature under the active boot.
    pub(super) async fn read_original_execution(
        &self,
        required: &demo::GatewayExecutionReconciliation,
    ) -> Result<(demo::GatewayExecutionReconciliation, demo::GatewayReports), MissionError> {
        let execution = Uuid::from_slice(&required.execution_id)
            .map_err(|_| MissionError::InvalidStoredState)?;
        if !valid_id(execution) || required.report_cursor == 0 || required.report_sha256.len() != 32
        {
            return Err(MissionError::InvalidStoredState);
        }
        // A fresh connection per original ID cannot inherit a partly-read
        // or expired socket across a database admission failure.
        let (mut native, _) = GatewayClient::connect(&self.driver)
            .await
            .map_err(|_| MissionError::InvalidStoredState)?;
        if native.boot_id() != self.binding.boot_id.as_bytes() {
            return Err(MissionError::InvalidStoredState);
        }
        let reply = native
            .request(Payload::Reconcile(demo::GatewayReconcile {
                execution_ids: vec![required.execution_id.clone()],
            }))
            .await
            .map_err(|_| MissionError::InvalidStoredState)?;
        self.require_generation_binding(&reply)?;
        let Some(Reply::Reports(reports)) = reply.result else {
            return Err(MissionError::AdmissionDenied);
        };
        if reports.reports.is_empty() || reports.reports.len() > 512 {
            return Err(MissionError::InvalidStoredState);
        }
        let mut current = demo::GatewayExecutionReconciliation::default();
        for report in &reports.reports {
            if report.execution_id != required.execution_id
                || report.report_cursor <= current.report_cursor
            {
                return Err(MissionError::InvalidStoredState);
            }
            current = demo::GatewayExecutionReconciliation {
                execution_id: report.execution_id.clone(),
                report_cursor: report.report_cursor,
                report_sha256: Sha256::digest(report.encode_to_vec()).to_vec(),
            };
        }
        if current.report_cursor < required.report_cursor
            || (current.report_cursor == required.report_cursor && current != *required)
        {
            return Err(MissionError::InvalidStoredState);
        }
        Ok((current, reports))
    }

    pub(crate) async fn generation_transition(
        &self,
        transition: demo::GatewayGenerationTransition,
    ) -> Result<demo::GatewayGenerationState, MissionError> {
        let identity = transition.transition_id.clone();
        let (mut operator, hello) = GatewayClient::connect(&self.operator)
            .await
            .map_err(|_| MissionError::InvalidStoredState)?;
        if operator.boot_id() != self.binding.boot_id.as_bytes()
            || !hello.initialized
            || hello.configuration_sha256 != self.binding.configuration_sha256
        {
            return Err(MissionError::InvalidStoredState);
        }
        let reply = operator
            .request(Payload::GenerationTransition(transition))
            .await
            .map_err(|_| MissionError::InvalidStoredState)?;
        self.require_generation_binding(&reply)?;
        let Some(Reply::Generation(state)) = reply.result else {
            return Err(MissionError::AdmissionDenied);
        };
        if state.transition_id != identity {
            return Err(MissionError::InvalidStoredState);
        }
        Ok(state)
    }

    fn require_generation_binding(&self, reply: &demo::GatewayReply) -> Result<(), MissionError> {
        let status = reply
            .status
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let time = status
            .time
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if status.configuration_sha256 != self.binding.configuration_sha256
            || time.run_id != self.binding.scope.run_id
            || time.epoch != self.binding.run_epoch
            || time.dt_numerator != self.binding.dt_numerator
            || time.dt_denominator != self.binding.dt_denominator
        {
            return Err(MissionError::InvalidStoredState);
        }
        Ok(())
    }
}
