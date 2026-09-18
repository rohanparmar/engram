//! One retained transition closes native dispatch before canonical replacement.
use engram_core::event::EventSchemaRegistration;
use engram_hub::mission::MissionStore;
use engram_mission::{valid_id, MissionError};

use super::{
    demo, invalid, BootstrapError, Deserialize, G1BootstrapCandidate, NativeMissionDriver,
    PreparedRun, Uuid,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RuntimeRestart {
    transition_id: Uuid,
    expected_generation: u64,
}

impl RuntimeRestart {
    pub(super) fn next_generation(&self) -> Result<u64, BootstrapError> {
        if !valid_id(self.transition_id) || self.expected_generation == 0 {
            return Err(invalid("restart identity"));
        }
        self.expected_generation
            .checked_add(1)
            .ok_or(invalid("restart generation"))
    }

    pub(super) async fn open<'registry>(
        &self,
        candidate: &G1BootstrapCandidate,
        database_url: &str,
        registry: &'registry [EventSchemaRegistration<'registry>],
        require_policy: bool,
    ) -> Result<(MissionStore<'registry>, u64), BootstrapError> {
        let next = self.next_generation()?;
        match candidate
            .reopen(
                database_url,
                registry,
                self.expected_generation,
                require_policy,
            )
            .await
        {
            Ok(store) => Ok((store, self.expected_generation)),
            Err(BootstrapError::Mission(MissionError::StaleGeneration)) => Ok((
                candidate
                    .reopen(database_url, registry, next, require_policy)
                    .await?,
                next,
            )),
            Err(error) => Err(error),
        }
    }

    pub(super) async fn apply(
        &self,
        prepared: &PreparedRun,
        candidate: &G1BootstrapCandidate,
        driver: &mut NativeMissionDriver,
        store: &mut MissionStore<'_>,
        canonical_generation: u64,
    ) -> Result<(), BootstrapError> {
        let next = self.next_generation()?;
        let transition = demo::GatewayGenerationTransition {
            transition_id: self.transition_id.as_bytes().to_vec(),
            expected_generation: self.expected_generation,
            next_generation: next,
            configuration_sha256: prepared.binding(candidate)?.configuration_sha256.to_vec(),
            phase: demo::GatewayGenerationPhase::Begin as i32,
            reconciled: vec![],
        };
        let native = driver.generation_transition(transition.clone()).await?;
        if !((native.current_generation == self.expected_generation && native.dispatch_blocked)
            || (native.current_generation == next
                && !native.dispatch_blocked
                && canonical_generation == next))
        {
            return Err(MissionError::StaleGeneration.into());
        }
        // Only this exact key can recover a committed replacement whose reply
        // was lost. An unknown key at next generation cannot advance it again.
        store
            .replace_supervisor_at(
                &prepared.actor_at(
                    prepared.identity.operator_actor_id,
                    demo::ProcessRole::Operator,
                    canonical_generation,
                )?,
                prepared.identity.mission_id,
                prepared.identity.supervisor_actor_id,
                self.expected_generation,
                &format!("runtime-restart.{}", self.transition_id),
            )
            .await?;
        driver.reconcile_generation(store, &transition).await?;
        Ok(())
    }
}
