//! Read-only comparison of retained bootstrap material before process recovery.
use super::{
    authorize, database, execution, plan_codec, postgres, wire, AuthenticatedActor, MissionStore,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::demo;
use engram_mission::{valid_name, MissionDefinition, MissionError};
use prost::Message;
use tokio_postgres::IsolationLevel;

/// Exact operator-retained material. Supplying it creates no authority.
pub struct RetainedMissionSetup<'a> {
    pub definition: &'a MissionDefinition,
    pub profile: &'a demo::SimulationExecutionProfile,
    pub catalogue: Option<&'a demo::ConstructionPlanCatalogue>,
    /// When present, recovery requires this exact already-admitted policy.
    pub policy: Option<&'a demo::SimulationCedarPolicy>,
    /// Original creation key binds the complete candidate, including its native bytes.
    pub creation_key: &'a str,
}

impl MissionStore<'_> {
    /// Reauthorize the current operator and compare the complete signed setup.
    /// Missing history, profile, frozen catalogue or active skill manifests are
    /// refused; nothing is provisioned or rebuilt by this read.
    ///
    /// # Errors
    /// Stale authority, altered candidate, missing admitted history or current
    /// source/manifest mismatch refuses attachment without appending Events.
    pub async fn check_retained_setup(
        &mut self,
        actor: &AuthenticatedActor,
        expected: &RetainedMissionSetup<'_>,
    ) -> Result<(), MissionError> {
        self.scope(actor)?;
        if !valid_name(expected.creation_key) {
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
        let state = postgres::load(
            &tx,
            &self.configuration,
            expected.definition.scope.mission_id,
            false,
        )
        .await?
        .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, demo::ProcessRole::Operator)?;
        if &state.definition != expected.definition {
            return Err(MissionError::IdempotencyConflict);
        }
        let (_, plans, execution) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if execution.profile.as_ref() != Some(expected.profile)
            || expected
                .policy
                .is_some_and(|policy| execution.policy.as_ref() != Some(policy))
            || plans.catalogue
                != expected
                    .catalogue
                    .map(|c| plan_codec::catalogue_from_proto(&state, c))
                    .transpose()?
        {
            return Err(MissionError::IdempotencyConflict);
        }
        let digest = wire::request_hash(
            "create",
            &[
                &wire::scope_proto(&expected.definition.scope).encode_to_vec(),
                &wire::created_proto(expected.definition).encode_to_vec(),
            ],
        );
        let created = postgres::retained(
            &tx,
            &self.configuration,
            actor,
            expected.definition.scope.mission_id,
            expected.creation_key,
            &digest,
        )
        .await?
        .ok_or(MissionError::IdempotencyConflict)?;
        super::receipt_result(created)?;
        execution::check_sources(&self.candidate, &self.configuration, expected.profile)?;
        for binding in &expected.profile.skills {
            execution::check_manifest(&tx, &self.configuration, binding).await?;
            if super::execution_cooperative::partner_robot(binding).is_some() {
                execution::check_manifest(
                    &tx,
                    &self.configuration,
                    &super::execution_cooperative::partner_binding(binding)?,
                )
                .await?;
            }
        }
        tx.commit().await.map_err(database)
    }
}
