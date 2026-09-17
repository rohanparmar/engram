//! Plan proposals share admitted mission history; no separate authority store.
use engram_core::demo::{self, mission_plan_history_event::Operation, ProcessRole};
use engram_mission::plans::{self as kernel, AcceptedPlan, NominalPlanInputs, PlanCatalogue};
use engram_mission::{valid_name, MissionError, MissionSnapshot};
use prost::Message;
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use super::{
    append, authorize, authorize_reader, database, plan_codec, plan_wire, postgres, receipt,
    receipt_result, wire, AuthenticatedActor, EventPayload, MissionStore, OwnerConfiguration,
};
use crate::append::TrustedEventScope;
use crate::events::{require_current_local_candidate, scope_transaction};
use crate::robots::load_active_for_update;

#[derive(Default)]
pub(super) struct PlanReplay {
    pub catalogue: Option<PlanCatalogue>,
    pub accepted: Option<AcceptedPlan>,
}

impl PlanReplay {
    pub(super) fn check_task(
        &self,
        state: &MissionSnapshot,
        task: &str,
        robot: Uuid,
    ) -> Result<(), MissionError> {
        if self.catalogue.is_none() {
            return Ok(());
        }
        let plan = self.accepted.as_ref().ok_or(MissionError::ResourceBusy)?;
        if !plan.prerequisites_satisfied(state, task)? {
            return Err(MissionError::ResourceBusy);
        }
        let node = plan.nodes.get(task).ok_or(MissionError::InvalidArgument)?;
        if !node
            .preferred_worker_names
            .iter()
            .any(|name| plan.nominal.workers[name].robot_id == robot)
        {
            return Err(MissionError::ScopeDenied);
        }
        Ok(())
    }

    pub(super) async fn check_current_task(
        &self,
        tx: &Transaction<'_>,
        config: &OwnerConfiguration,
        state: &MissionSnapshot,
        task: &str,
        robot: Uuid,
    ) -> Result<(), MissionError> {
        self.check_task(state, task, robot)?;
        if let Some(plan) = &self.accepted {
            current_manifests(tx, config, &plan.nominal, Some(robot)).await?;
        }
        Ok(())
    }

    pub(super) fn replay(
        &mut self,
        state: &mut Option<MissionSnapshot>,
        event: &demo::MissionPlanHistoryEvent,
    ) -> Result<(), MissionError> {
        let state = state.as_mut().ok_or(MissionError::InvalidStoredState)?;
        if event.scope.as_ref() != Some(&wire::scope_proto(&state.definition.scope))
            || state.mission_sequence.checked_add(1) != Some(event.mission_sequence)
            || event.coordinator_generation != state.coordinator_generation
        {
            return Err(MissionError::InvalidStoredState);
        }
        match event
            .operation
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
        {
            Operation::CatalogueFrozen(value) => {
                if event.actor_id != state.definition.operator_actor_id.as_bytes()
                    || self.catalogue.is_some()
                    || state.tasks.values().any(|task| {
                        task.status != engram_mission::TaskStatus::Ready || task.robot_id.is_some()
                    })
                {
                    return Err(MissionError::InvalidStoredState);
                }
                self.catalogue = Some(plan_codec::catalogue_from_proto(state, value)?);
            }
            Operation::PlanAccepted(value) => {
                if event.actor_id != state.supervisor_actor_id.as_bytes() {
                    return Err(MissionError::InvalidStoredState);
                }
                let catalogue = self
                    .catalogue
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?;
                let accepted = plan_codec::accepted_from_proto(state, catalogue, value)?;
                let proposal = kernel::PlanProposal {
                    expected_revision: value.previous_revision,
                    nodes: accepted.nodes.values().cloned().collect(),
                };
                let checked = kernel::accept_plan(
                    state,
                    catalogue,
                    self.accepted.as_ref(),
                    &proposal,
                    &accepted.nominal,
                )?;
                if accepted != checked {
                    return Err(MissionError::InvalidStoredState);
                }
                self.accepted = Some(accepted);
            }
        }
        state.mission_sequence = event.mission_sequence;
        Ok(())
    }
}

async fn current_manifests(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    nominal: &NominalPlanInputs,
    selected_robot: Option<Uuid>,
) -> Result<(), MissionError> {
    // Stable lock order prevents concurrent plan candidates deadlocking while
    // still comparing the current immutable manifest, not a model assertion.
    let mut workers: Vec<_> = nominal.workers.values().collect();
    workers.sort_by_key(|worker| worker.robot_id);
    for worker in workers {
        if selected_robot.is_some_and(|robot| robot != worker.robot_id) {
            continue;
        }
        let scope = TrustedEventScope::new(
            config.tenant_id,
            config.site_id,
            config.source_actor_id,
            worker.robot_id,
            &config.purpose,
        )
        .map_err(|_| MissionError::ScopeDenied)?;
        let active = load_active_for_update(tx, &scope)
            .await
            .map_err(|_| MissionError::InvalidStoredState)?
            .ok_or(MissionError::ScopeDenied)?;
        if active.token.manifest_storage_sha256 != worker.manifest_sha256 {
            return Err(MissionError::ScopeDenied);
        }
    }
    Ok(())
}

impl MissionStore<'_> {
    /// Freeze the complete authenticated operator goal catalogue once.
    /// # Errors
    /// Refuses non-operators, changed frozen bytes, stale sessions and started work.
    pub async fn freeze_catalogue(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        catalogue: &demo::ConstructionPlanCatalogue,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if !valid_name(key) {
            return Err(MissionError::InvalidArgument);
        }
        let digest = wire::request_hash("freeze-catalogue", &[&catalogue.encode_to_vec()]);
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
        authorize(actor, &state, ProcessRole::Operator)?;
        if let Some(retained) =
            postgres::retained(&tx, &self.configuration, actor, mission, key, &digest).await?
        {
            return receipt_result(retained);
        }
        plan_codec::catalogue_from_proto(&state, catalogue)?;
        let (_, mut plans) = postgres::history_with_plans(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if !catalogue.ancillary_task_names.is_empty() {
            let profile = super::execution_postgres::profile(
                &tx,
                &state,
                &self.ledger.schema_admission,
                &self.candidate,
                self.configuration.source_actor_id,
            )
            .await?
            .ok_or(MissionError::ScopeDenied)?;
            validate_ancillary_bindings(catalogue, &profile)?;
        }
        let event = history(
            &state,
            actor,
            key,
            digest,
            Operation::CatalogueFrozen(catalogue.clone()),
        )?;
        let mut replay_state = Some(state.clone());
        plans.replay(&mut replay_state, &event)?;
        state = replay_state.ok_or(MissionError::InvalidStoredState)?;
        let previous = postgres::last_event(&tx, &state).await?;
        let event_id = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            payload(&event),
            Some(previous),
        )
        .await?;
        postgres::update_head(&tx, &state, event_id).await?;
        let result = receipt(
            &state,
            key,
            digest,
            vec![demo::AggregateRevision {
                aggregate: "plan".into(),
                revision: 0,
            }],
        );
        postgres::record(&tx, &state, actor, &result, event_id).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    /// Accept model order/preferences using separately authenticated owner inputs.
    /// `nominal` must come from trusted current CAD qualification, never tool JSON.
    /// Acceptance grants neither assignment nor physical-action authority.
    /// # Errors
    /// Refuses stale revisions, missing catalogue, changed committed nodes,
    /// unqualified combinations, or mismatched current manifest identities.
    pub async fn accept_plan(
        &mut self,
        actor: &AuthenticatedActor,
        intent: &demo::ConstructionPlanIntent,
        nominal: &demo::ConstructionPlanNominalInputs,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        let mission = wire::id(&intent.mission_id)?;
        let digest = wire::request_hash(
            "accept-plan",
            &[&intent.encode_to_vec(), &nominal.encode_to_vec()],
        );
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
        authorize(actor, &state, ProcessRole::Supervisor)?;
        let proposal = plan_codec::proposal_from_proto(&state, intent)?;
        let inputs = plan_codec::nominal_from_proto(nominal)?;
        if let Some(retained) = postgres::retained(
            &tx,
            &self.configuration,
            actor,
            mission,
            &intent.idempotency_key,
            &digest,
        )
        .await?
        {
            return receipt_result(retained);
        }
        // An authorized exact retry reads history; only a new acceptance must
        // qualify against today's manifests. Assignment/skill checks stay current.
        current_manifests(&tx, &self.configuration, &inputs, None).await?;
        let (_, plans) = postgres::history_with_plans(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let catalogue = plans.catalogue.as_ref().ok_or(MissionError::ScopeDenied)?;
        let accepted = kernel::accept_plan(
            &state,
            catalogue,
            plans.accepted.as_ref(),
            &proposal,
            &inputs,
        )?;
        let value = plan_codec::accepted_to_proto(&state, &accepted)?;
        let event = history(
            &state,
            actor,
            &intent.idempotency_key,
            digest,
            Operation::PlanAccepted(value),
        )?;
        state.mission_sequence = event.mission_sequence;
        let previous = postgres::last_event(&tx, &state).await?;
        let event_id = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            payload(&event),
            Some(previous),
        )
        .await?;
        postgres::update_head(&tx, &state, event_id).await?;
        let result = receipt(
            &state,
            &intent.idempotency_key,
            digest,
            vec![demo::AggregateRevision {
                aggregate: "plan".into(),
                revision: accepted.revision,
            }],
        );
        postgres::record(&tx, &state, actor, &result, event_id).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    /// Validate a proposal without appending history or allocating a revision.
    /// The returned candidate is informational and must be revalidated on acceptance.
    /// `nominal` is separately supplied trusted CAD/current-manifest input.
    /// # Errors
    /// Uses the same scope, generation, catalogue, dependency, committed-node and
    /// current manifest validation as acceptance; no model input confers authority.
    pub async fn preview_plan(
        &mut self,
        actor: &AuthenticatedActor,
        intent: &demo::ConstructionPlanIntent,
        nominal: &demo::ConstructionPlanNominalInputs,
    ) -> Result<demo::ConstructionPlanAccepted, MissionError> {
        self.scope(actor)?;
        let mission = wire::id(&intent.mission_id)?;
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&tx, &self.configuration, mission, false)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, ProcessRole::Supervisor)?;
        let proposal = plan_codec::proposal_from_proto(&state, intent)?;
        let inputs = plan_codec::nominal_from_proto(nominal)?;
        current_manifests(&tx, &self.configuration, &inputs, None).await?;
        let (_, plans) = postgres::history_with_plans(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let catalogue = plans.catalogue.as_ref().ok_or(MissionError::ScopeDenied)?;
        let accepted = kernel::accept_plan(
            &state,
            catalogue,
            plans.accepted.as_ref(),
            &proposal,
            &inputs,
        )?;
        let result = plan_codec::accepted_to_proto(&state, &accepted)?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    /// Read a frozen catalogue/current acceptance from signed admitted history.
    /// # Errors
    /// Refuses stale/unauthorized sessions, corruption and noncontiguous history.
    pub async fn read_plan(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
    ) -> Result<
        (
            u64,
            Option<demo::ConstructionPlanCatalogue>,
            Option<demo::ConstructionPlanAccepted>,
        ),
        MissionError,
    > {
        self.scope(actor)?;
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
        authorize_reader(actor, &state)?;
        let (_, plans) = postgres::history_with_plans(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let result = (
            state.mission_sequence,
            plans.catalogue.as_ref().map(plan_codec::catalogue_to_proto),
            plans
                .accepted
                .as_ref()
                .map(|plan| plan_codec::accepted_to_proto(&state, plan))
                .transpose()?,
        );
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

fn history(
    state: &MissionSnapshot,
    actor: &AuthenticatedActor,
    key: &str,
    digest: [u8; 32],
    operation: Operation,
) -> Result<demo::MissionPlanHistoryEvent, MissionError> {
    Ok(demo::MissionPlanHistoryEvent {
        schema_version: if matches!(&operation, Operation::CatalogueFrozen(c) if !c.ancillary_task_names.is_empty()) {plan_wire::ANCILLARY_VERSION} else {plan_wire::VERSION}.into(),
        scope: Some(wire::scope_proto(&state.definition.scope)),
        mission_sequence: state
            .mission_sequence
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?,
        coordinator_generation: state.coordinator_generation,
        actor_id: actor.actor_id.as_bytes().to_vec(),
        idempotency_key: key.into(),
        request_sha256: digest.to_vec(),
        operation: Some(operation),
    })
}
fn payload(event: &demo::MissionPlanHistoryEvent) -> EventPayload {
    EventPayload {
        event_type: plan_wire::EVENT_TYPE,
        type_url: plan_wire::TYPE_URL,
        schema_version: if event.schema_version == plan_wire::ANCILLARY_VERSION {
            plan_wire::ANCILLARY_VERSION
        } else {
            plan_wire::VERSION
        },
        bytes: event.encode_to_vec(),
    }
}

fn validate_ancillary_bindings(
    catalogue: &demo::ConstructionPlanCatalogue,
    profile: &demo::SimulationExecutionProfile,
) -> Result<(), MissionError> {
    if profile.schema_version != super::execution_service::PROFILE {
        return Err(MissionError::ScopeDenied);
    }
    for task in &catalogue.ancillary_task_names {
        let bindings = profile
            .skills
            .iter()
            .filter(|b| &b.task_name == task)
            .collect::<Vec<_>>();
        if bindings.len() != 1
            || bindings[0].stage.is_some()
            || !(bindings[0].service.is_some()
                || matches!(
                    bindings[0]
                        .request
                        .as_ref()
                        .and_then(|r| r.operation.as_ref()),
                    Some(demo::skill_request::Operation::Navigate(_))
                ))
        {
            return Err(MissionError::ScopeDenied);
        }
    }
    if profile
        .skills
        .iter()
        .any(|b| b.stage.is_none() && !catalogue.ancillary_task_names.contains(&b.task_name))
    {
        return Err(MissionError::ScopeDenied);
    }
    Ok(())
}
