//! Authenticated peer consent reserves current authority; proposals never do.
use super::{
    append, database, execution, execution_construction, execution_policy_owner, execution_wire,
    postgres, receipt, wire, AuthenticatedActor, MissionStore,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::demo::{self, mission_execution_event::Operation, ProcessRole};
use engram_mission::{AssignmentRequest, MissionError, MissionSnapshot};
use prost::Message;
use std::collections::BTreeMap;
use uuid::Uuid;

pub(super) type Consents = BTreeMap<Vec<u8>, (Uuid, demo::SimulationCooperativeConsent)>;

pub(super) fn request(
    intent: &demo::WorkerIntent,
) -> Result<(&demo::CooperativeConsentIntent, AssignmentRequest), MissionError> {
    let Some(demo::worker_intent::Operation::CooperativeConsent(consent)) = &intent.operation
    else {
        return Err(MissionError::InvalidArgument);
    };
    if intent.schema_version != execution_construction::INTENT
        || (!consent.stage_name.is_empty() && !engram_mission::valid_name(&consent.stage_name))
        || consent.primary_robot_id == consent.partner_robot_id
    {
        return Err(MissionError::InvalidArgument);
    }
    wire::id(&consent.primary_robot_id)?;
    let mut assignment = intent.clone();
    assignment.schema_version = "engram.swarm-demo/intent.v1".into();
    assignment.operation = Some(demo::worker_intent::Operation::Assignment(
        demo::AssignmentIntent {
            task_name: consent.task_name.clone(),
            robot_id: consent.partner_robot_id.clone(),
        },
    ));
    Ok((consent, wire::assignment_request(&assignment)?))
}

pub(super) fn binding<'a>(
    profile: &'a demo::SimulationExecutionProfile,
    consent: &demo::CooperativeConsentIntent,
) -> Result<&'a demo::SimulationSkillBinding, MissionError> {
    let bound = execution_construction::binding(
        profile,
        &demo::SkillIntent {
            task_name: consent.task_name.clone(),
            robot_id: consent.primary_robot_id.clone(),
            stage_name: consent.stage_name.clone(),
            request: None,
        },
    )?;
    if partner(bound)?.is_none_or(|q| q.robot_id != consent.partner_robot_id)
        || (consent.stage_name.is_empty()
            && (!super::execution_carrier::full_profile(&profile.schema_version)
                || bound.service.is_none()))
    {
        return Err(MissionError::ScopeDenied);
    }

    Ok(bound)
}

pub(super) fn partner_robot(binding: &demo::SimulationSkillBinding) -> Option<&[u8]> {
    binding
        .cooperative
        .as_ref()
        .map(|q| q.partner_robot_id.as_slice())
        .or_else(|| super::execution_service::participant_robot_id(binding))
        .or_else(|| {
            binding
                .carrier
                .as_ref()
                .map(|q| q.carrier_robot_id.as_slice())
        })
}
pub(super) fn partner(
    binding: &demo::SimulationSkillBinding,
) -> Result<Option<demo::SimulationSkillBinding>, MissionError> {
    if binding.cooperative.is_some() {
        partner_binding(binding).map(Some)
    } else {
        Ok(super::execution_service::partner_binding(binding)
            .or_else(|| super::execution_carrier::partner_binding(binding)))
    }
}
pub(super) fn partner_binding(
    binding: &demo::SimulationSkillBinding,
) -> Result<demo::SimulationSkillBinding, MissionError> {
    if let Some(partner) = super::execution_service::partner_binding(binding) {
        return Ok(partner);
    }
    if let Some(peer) = super::execution_carrier::partner_binding(binding) {
        return Ok(peer);
    }
    let q = binding
        .cooperative
        .as_ref()
        .ok_or(MissionError::InvalidArgument)?;
    let mut partner = binding.clone();
    partner.robot_id.clone_from(&q.partner_robot_id);
    partner
        .manifest_version
        .clone_from(&q.partner_manifest_version);
    partner.manifest_activation_generation = q.partner_manifest_activation_generation;
    partner
        .manifest_sha256
        .clone_from(&q.partner_manifest_sha256);
    partner.manipulation.clone_from(&q.partner);
    partner.cooperative = None;
    Ok(partner)
}

pub(super) fn validate(
    event: &demo::MissionExecutionEvent,
    record: &demo::SimulationCooperativeConsent,
) -> Result<(), MissionError> {
    let intent = record
        .intent
        .as_ref()
        .ok_or(MissionError::InvalidArgument)?;
    request(intent)?;
    if event.schema_version
        != if request(intent)?.0.stage_name.is_empty() {
            super::execution_service::VERSION
        } else {
            execution_construction::VERSION
        }
        || intent.mission_id
            != event
                .scope
                .as_ref()
                .ok_or(MissionError::InvalidArgument)?
                .mission_id
        || intent.idempotency_key != event.idempotency_key
        || event.request_sha256
            != wire::request_hash("cooperative-consent", &[&intent.encode_to_vec()])
        || record.binding_sha256.len() != 32
        || record.assignment_fence == 0
        || record.policy_epoch == 0
        || record.partner_robot_revision == 0
        || record.partner_resource_fence == 0
    {
        return Err(MissionError::InvalidArgument);
    }
    Ok(())
}

pub(super) fn replay(
    state: &mut MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    stages: Option<&engram_mission::stages::StageState>,
    policy: &demo::SimulationCedarPolicy,
    event: &demo::MissionExecutionEvent,
    record: &demo::SimulationCooperativeConsent,
) -> Result<(), MissionError> {
    validate(event, record)?;
    let (consent, expected) = request(
        record
            .intent
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?,
    )?;
    let bound = binding(profile, consent)?;
    if bound.stage.is_some() {
        execution_construction::ready(
            stages.ok_or(MissionError::InvalidStoredState)?,
            profile,
            bound,
        )?;
    }
    if !profile
        .workers
        .iter()
        .any(|w| w.robot_id == consent.partner_robot_id && w.actor_id == event.actor_id)
        || bound.binding_sha256 != record.binding_sha256
        || policy.policy_epoch != record.policy_epoch
        || state
            .tasks
            .get(&consent.task_name)
            .is_none_or(|t| t.assignment_fence != record.assignment_fence)
    {
        return Err(MissionError::InvalidStoredState);
    }
    state.reserve_participant(
        &consent.task_name,
        wire::id(&consent.primary_robot_id)?,
        expected.robot_id,
        expected.expected_task_revision,
        expected.expected_robot_revision,
    )?;
    if state.robots[&expected.robot_id] != record.partner_robot_revision
        || state.resources[&format!("robot.{}", expected.robot_id)].fence
            != record.partner_resource_fence
    {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(())
}

impl MissionStore<'_> {
    /// Reserve the authenticated partner for one exact frozen cooperative stage.
    /// This consent cannot dispatch; current primary policy and both manifests
    /// are checked again when the shared execution is requested.
    /// # Errors
    /// Wrong actor/binding, stale revisions, busy resources and unresolved stages
    /// leave the complete Event/projection transaction unchanged.
    #[allow(
        clippy::too_many_lines,
        reason = "one atomic consent and reservation owner transaction"
    )]
    pub async fn consent_cooperative(
        &mut self,
        actor: &AuthenticatedActor,
        intent: &demo::WorkerIntent,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Worker {
            return Err(MissionError::ScopeDenied);
        }
        let (consent, expected) = request(intent)?;
        let mission = wire::id(&intent.mission_id)?;
        let hash = wire::request_hash("cooperative-consent", &[&intent.encode_to_vec()]);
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
        let (_, _, history) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let profile = history.profile.as_ref().ok_or(MissionError::ScopeDenied)?;
        execution::check_sources(&self.candidate, &self.configuration, profile)?;
        let bound = binding(profile, consent)?;
        if !profile.workers.iter().any(|w| {
            w.robot_id == consent.partner_robot_id && w.actor_id == actor.actor_id.as_bytes()
        }) {
            return Err(MissionError::ScopeDenied);
        }
        execution::check_manifest(&tx, &self.configuration, bound).await?;
        execution::check_manifest(&tx, &self.configuration, &partner_binding(bound)?).await?;
        let policy = execution_policy_owner::current(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?
        .ok_or(MissionError::ScopeDenied)?;
        if policy.execution_profile_sha256 != execution_wire::digest(profile) {
            return Err(MissionError::InvalidStoredState);
        }
        if let Some(retained) = postgres::retained(
            &tx,
            &self.configuration,
            actor,
            mission,
            &intent.idempotency_key,
            &hash,
        )
        .await?
        {
            return Ok(retained);
        }
        if bound.stage.is_some() {
            execution_construction::ready(
                history
                    .stages
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?,
                profile,
                bound,
            )?;
        }
        let mut resources = state.assignment_resources(&AssignmentRequest {
            robot_id: wire::id(&consent.primary_robot_id)?,
            ..expected.clone()
        })?;
        resources.push(format!("robot.{}", expected.robot_id));
        resources.sort();
        resources.dedup();
        postgres::lock_resources(&tx, &state, &resources).await?;
        state.reserve_participant(
            &consent.task_name,
            wire::id(&consent.primary_robot_id)?,
            expected.robot_id,
            expected.expected_task_revision,
            expected.expected_robot_revision,
        )?;
        let record = demo::SimulationCooperativeConsent {
            intent: Some(intent.clone()),
            binding_sha256: bound.binding_sha256.clone(),
            assignment_fence: state.tasks[&consent.task_name].assignment_fence,
            policy_epoch: policy.policy_epoch,
            partner_robot_revision: state.robots[&expected.robot_id],
            partner_resource_fence: state.resources[&format!("robot.{}", expected.robot_id)].fence,
        };
        let event = execution::history(
            &state,
            actor,
            &intent.idempotency_key,
            hash,
            Operation::CooperativeConsent(record),
        );
        let previous = postgres::last_event(&tx, &state).await?;
        let event_id = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            execution_wire::payload(&event),
            Some(previous),
        )
        .await?;
        postgres::replace_projections(&tx, &state, event_id).await?;
        postgres::update_head(&tx, &state, event_id).await?;
        let result = receipt(
            &state,
            &intent.idempotency_key,
            hash,
            vec![
                demo::AggregateRevision {
                    aggregate: format!("task.{}", consent.task_name),
                    revision: state.tasks[&consent.task_name].revision,
                },
                demo::AggregateRevision {
                    aggregate: format!("robot.{}", expected.robot_id),
                    revision: state.robots[&expected.robot_id],
                },
            ],
        );
        postgres::record(&tx, &state, actor, &result, event_id).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}
