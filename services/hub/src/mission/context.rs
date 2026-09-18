//! Public current mission projections, separated from privileged execution data.
use super::{
    authorize,
    context_history::{ExecutionReader, RequestSelector},
    database, execution, postgres, wire, AuthenticatedActor, MissionStore, OwnerConfiguration,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::{
    demo::{self, ProcessRole},
    event::SchemaAdmission,
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_mission::{valid_name, MissionError, MissionSnapshot, Task, TaskStatus};
use prost::Message;
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

#[path = "context_stages.rs"]
mod stages;

pub(super) struct PublicScope {
    pub state: MissionSnapshot,
    pub profile: Option<demo::SimulationExecutionProfile>,
    pub worker_robot: Option<Uuid>,
    pub execution: Box<super::execution_wire::ExecutionReplay>,
}

impl MissionStore<'_> {
    /// Check the trusted transport's complete immutable mission/run binding.
    /// This read returns no private projection and grants no later mutation
    /// authority; mutations still reauthorize in their own transaction.
    ///
    /// # Errors
    /// Invalid scope or stale role/generation/source/manifest fails closed.
    /// A mismatch with the admitted mission scope returns `ScopeDenied`.
    pub async fn check_scope(
        &mut self,
        actor: &AuthenticatedActor,
        expected: &demo::Scope,
    ) -> Result<(), MissionError> {
        self.scope(actor)?;
        public_role(actor)?;
        let expected = wire::scope_from_proto(expected)?;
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
        let view = load_scope(
            &tx,
            &self.configuration,
            &self.candidate,
            &self.ledger.schema_admission,
            actor,
            expected.mission_id,
        )
        .await?;
        if view.state.definition.scope != expected {
            return Err(MissionError::ScopeDenied);
        }
        tx.commit().await.map_err(database)
    }

    /// Read bounded current task responsibility and frozen public skill choices.
    /// Workers see assigned tasks and their exact partner consent contexts; reads grant no authority.
    /// V6 staged tasks expose current actions and exact verified direct
    /// predecessors; historical execution results remain independently paginated.
    /// The complete canonical protobuf response obeys the requested byte cap.
    /// The HTTP adapter must separately bound its serialized JSON response.
    ///
    /// # Errors
    /// Refuses stale role/generation/source/manifest, invalid bounds or a page
    /// whose first complete item cannot fit. Reads append no canonical state.
    #[allow(
        clippy::too_many_lines,
        reason = "current authority, task projections and exact page bounds share one read transaction"
    )]
    pub async fn read_context(
        &mut self,
        actor: &AuthenticatedActor,
        query: &demo::MissionContextRequest,
    ) -> Result<demo::MissionContext, MissionError> {
        self.scope(actor)?;
        public_role(actor)?;
        let mission = wire::id(&query.mission_id)?;
        let count = limit(query.max_tasks, 16, 32)?;
        let budget = byte_budget(query.max_response_bytes)?;
        if !query.after_task_name.is_empty() && !valid_name(&query.after_task_name) {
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
        let view = load_scope(
            &tx,
            &self.configuration,
            &self.candidate,
            &self.ledger.schema_admission,
            actor,
            mission,
        )
        .await?;
        if query.expected_mission_sequence != 0
            && query.expected_mission_sequence != view.state.mission_sequence
        {
            return Err(MissionError::StaleRevision);
        }
        let definition = &view.state.definition;
        let history = ExecutionReader {
            tx: &tx,
            view: &view,
            config: &self.configuration,
            candidate: &self.candidate,
            admission: &self.ledger.schema_admission,
        };
        let mut response = demo::MissionContext {
            schema_version: "engram.swarm-demo/context.v1".into(),
            scope: Some(wire::scope_proto(&definition.scope)),
            goal_sha256: definition.goal_sha256.to_vec(),
            design_sha256: definition.design_sha256.to_vec(),
            scene_sha256: definition.scene_sha256.to_vec(),
            profile_sha256: definition.profile_sha256.to_vec(),
            mission_sequence: view.state.mission_sequence,
            coordinator_generation: view.state.coordinator_generation,
            evidence_class: "SIMULATED".into(),
            ..Default::default()
        };
        let mut visible = Vec::new();
        for (name, task) in &view.state.tasks {
            if name.as_str() > query.after_task_name.as_str()
                && worker_task_visible(&view, name, task)?
            {
                visible.push((name, task));
            }
        }
        let mut visible = visible.into_iter().peekable();
        while let Some((name, task)) = visible.next() {
            if response.tasks.len() == count {
                response.has_more = true;
                break;
            }
            let mut item = task_context(&view, name, task)?;
            if let Some(request) = history.request(RequestSelector::Task(name)).await? {
                if history.authorize_request(actor, &request).is_ok() {
                    attach_execution_summary(
                        &view,
                        name,
                        &mut item,
                        history.summary(&request).await?,
                    );
                }
            }
            response.tasks.push(item);
            // Measure the actual continuation fields, including an exact-fit
            // final page. Never skip a whole item omitted by the byte budget.
            response.has_more = visible.peek().is_some();
            response.next_task_name = if response.has_more {
                name.clone()
            } else {
                String::new()
            };
            if response.encoded_len() > budget {
                response.tasks.pop();
                if response.tasks.is_empty() {
                    return Err(MissionError::ResponseBudgetExceeded);
                }
                response.has_more = true;
                break;
            }
        }
        response.next_task_name = if response.has_more {
            response
                .tasks
                .last()
                .ok_or(MissionError::InvalidStoredState)?
                .task_name
                .clone()
        } else {
            String::new()
        };
        if response.encoded_len() > budget {
            return Err(MissionError::ResponseBudgetExceeded);
        }
        tx.commit().await.map_err(database)?;
        Ok(response)
    }

    /// Recover an original own-key receipt or scoped execution history without
    /// issuing or retrying a command. Current identity and source admission are
    /// checked even for an absent key or a completed, unassigned worker task.
    /// The HTTP adapter must also cap its complete serialized JSON bytes.
    ///
    /// # Errors
    /// Refuses unauthorized history, stale generation/registration, invalid
    /// bounds, corrupt admission/index lineage and undersized response budgets.
    #[allow(
        clippy::too_many_lines,
        reason = "authorization, original receipt and bounded history share one consistent read transaction"
    )]
    pub async fn read_result(
        &mut self,
        actor: &AuthenticatedActor,
        query: &demo::MissionResultRequest,
    ) -> Result<demo::MissionResult, MissionError> {
        use demo::mission_result_request::Selector;
        self.scope(actor)?;
        public_role(actor)?;
        let mission = wire::id(&query.mission_id)?;
        let count = limit(query.max_items, 16, 64)?;
        let budget = byte_budget(query.max_response_bytes)?;
        let selector = query
            .selector
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?;
        match selector {
            Selector::IdempotencyKey(key) if !valid_name(key) => {
                return Err(MissionError::InvalidArgument)
            }
            Selector::ExecutionId(id) => {
                wire::id(id)?;
            }
            Selector::IdempotencyKey(_) => {}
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
        let view = load_scope(
            &tx,
            &self.configuration,
            &self.candidate,
            &self.ledger.schema_admission,
            actor,
            mission,
        )
        .await?;
        if query.after_mission_sequence > view.state.mission_sequence {
            return Err(MissionError::InvalidArgument);
        }
        let reader = ExecutionReader {
            tx: &tx,
            view: &view,
            config: &self.configuration,
            candidate: &self.candidate,
            admission: &self.ledger.schema_admission,
        };
        let mut response = demo::MissionResult {
            schema_version: "engram.swarm-demo/result.v1".into(),
            scope: Some(wire::scope_proto(&view.state.definition.scope)),
            mission_sequence: view.state.mission_sequence,
            next_after_mission_sequence: query.after_mission_sequence,
            ..Default::default()
        };
        let request = match selector {
            Selector::IdempotencyKey(key) => {
                if let Some(receipt) = reader.receipt(actor, key).await? {
                    response.found = true;
                    let request = if receipt.decision_id.is_empty() {
                        None
                    } else {
                        let record = reader
                            .request(RequestSelector::Decision(wire::id(&receipt.decision_id)?))
                            .await?
                            .ok_or(MissionError::InvalidStoredState)?;
                        ExecutionReader::check_receipt(actor, &receipt, &record)?;
                        if actor.role == ProcessRole::Worker {
                            response.original_intent.clone_from(&record.record.intent);
                        }
                        Some(record)
                    };
                    response.original_receipt = Some(receipt);
                    request
                } else {
                    None
                }
            }
            Selector::ExecutionId(id) => {
                let record = reader
                    .request(RequestSelector::Execution(wire::id(id)?))
                    .await?
                    .ok_or(MissionError::ScopeDenied)?;
                response.found = true;
                Some(record)
            }
        };
        if let Some(request) = request {
            reader.authorize_request(actor, &request)?;
            response.summary = Some(reader.summary(&request).await?);
            let entries = reader
                .entries(&request, query.after_mission_sequence, count + 1, "", false)
                .await?;
            let mut entries = entries.into_iter().peekable();
            while let Some(entry) = entries.next() {
                if response.history.len() == count {
                    response.has_more = true;
                    break;
                }
                response.next_after_mission_sequence = entry.mission_sequence;
                response.history.push(entry);
                response.has_more = entries.peek().is_some();
                if response.encoded_len() > budget {
                    response.history.pop();
                    if response.history.is_empty() {
                        return Err(MissionError::ResponseBudgetExceeded);
                    }
                    response.has_more = true;
                    break;
                }
            }
            response.next_after_mission_sequence = response
                .history
                .last()
                .map_or(query.after_mission_sequence, |entry| entry.mission_sequence);
        }
        if response.encoded_len() > budget {
            return Err(MissionError::ResponseBudgetExceeded);
        }
        tx.commit().await.map_err(database)?;
        Ok(response)
    }
}

fn public_role(actor: &AuthenticatedActor) -> Result<(), MissionError> {
    if matches!(actor.role, ProcessRole::Supervisor | ProcessRole::Worker) {
        Ok(())
    } else {
        Err(MissionError::ScopeDenied)
    }
}
fn limit(value: u32, default: u32, maximum: u32) -> Result<usize, MissionError> {
    let value = if value == 0 { default } else { value };
    if value > maximum {
        return Err(MissionError::InvalidArgument);
    }
    usize::try_from(value).map_err(|_| MissionError::InvalidArgument)
}
fn byte_budget(value: u32) -> Result<usize, MissionError> {
    let value = if value == 0 { 32_768 } else { value };
    if !(4096..=65_536).contains(&value) {
        return Err(MissionError::InvalidArgument);
    }
    usize::try_from(value).map_err(|_| MissionError::InvalidArgument)
}

async fn load_scope(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    candidate: &SourceAdmissionPolicySnapshot,
    admission: &SchemaAdmission<'_>,
    actor: &AuthenticatedActor,
    mission: Uuid,
) -> Result<PublicScope, MissionError> {
    let state = postgres::load(tx, config, mission, false)
        .await?
        .ok_or(MissionError::ScopeDenied)?;
    if actor.role == ProcessRole::Supervisor {
        authorize(actor, &state, ProcessRole::Supervisor)?;
    } else if actor.generation != state.coordinator_generation {
        return Err(MissionError::StaleGeneration);
    }
    let (_, _, execution) =
        postgres::history_with_execution(tx, &state, admission, candidate, config.source_actor_id)
            .await?;
    let profile = execution.profile.clone();
    let worker_robot = if actor.role == ProcessRole::Worker {
        Some(wire::id(
            &profile
                .as_ref()
                .ok_or(MissionError::ScopeDenied)?
                .workers
                .iter()
                .find(|worker| worker.actor_id == actor.actor_id.as_bytes())
                .ok_or(MissionError::ScopeDenied)?
                .robot_id,
        )?)
    } else {
        None
    };
    if let Some(robot) = worker_robot {
        let scope = crate::append::TrustedEventScope::new(
            config.tenant_id,
            config.site_id,
            config.source_actor_id,
            robot,
            &config.purpose,
        )
        .map_err(|_| MissionError::ScopeDenied)?;
        crate::robots::load_active_for_update(tx, &scope)
            .await
            .map_err(|_| MissionError::InvalidStoredState)?
            .ok_or(MissionError::ScopeDenied)?;
    }
    if let Some(profile) = &profile {
        execution::check_sources(candidate, config, profile)?;
        for binding in &profile.skills {
            if worker_robot.is_none_or(|robot| {
                binding.robot_id == robot.as_bytes()
                    || super::execution_cooperative::partner_robot(binding)
                        == Some(robot.as_bytes().as_slice())
            }) {
                execution::check_manifest(tx, config, binding).await?;
                if super::execution_cooperative::partner_robot(binding).is_some() {
                    execution::check_manifest(
                        tx,
                        config,
                        &super::execution_cooperative::partner_binding(binding)?,
                    )
                    .await?;
                }
            }
        }
    }
    Ok(PublicScope {
        state,
        profile,
        worker_robot,
        execution: Box::new(execution),
    })
}

fn worker_task_visible(view: &PublicScope, name: &str, task: &Task) -> Result<bool, MissionError> {
    let Some(robot) = view.worker_robot else {
        return Ok(true);
    };
    if task.robot_id == Some(robot) {
        return Ok(true);
    }
    if task.robot_id.is_none() {
        return Ok(false);
    }
    let Some(profile) = &view.profile else {
        return Ok(false);
    };
    let selection = stages::selection(view, name, profile)?;
    Ok(profile.skills.iter().any(|binding| {
        binding.task_name == name
            && super::execution_cooperative::partner_robot(binding)
                == Some(robot.as_bytes().as_slice())
            && match (&selection, &binding.stage) {
                (Some(selected), Some(stage)) => selected.contexts.contains(&stage.stage_name),
                _ => true,
            }
    }))
}

// Full staged context carries the exact current/predecessor execution IDs.
// Complete reports and observation references remain in get_execution/read_result.
fn attach_execution_summary(
    view: &PublicScope,
    name: &str,
    item: &mut demo::MissionTaskContext,
    summary: demo::MissionExecutionSummary,
) {
    let full_staged = view.profile.as_ref().is_some_and(|profile| {
        super::execution_carrier::full_profile(&profile.schema_version)
            && profile
                .skills
                .iter()
                .any(|binding| binding.task_name == name && binding.stage.is_some())
    });
    item.latest_execution = (!full_staged).then_some(summary);
}

fn task_context(
    view: &PublicScope,
    name: &str,
    task: &Task,
) -> Result<demo::MissionTaskContext, MissionError> {
    let state = match task.status {
        TaskStatus::Ready => demo::TaskState::Ready,
        TaskStatus::Reserved => demo::TaskState::Reserved,
        TaskStatus::Running => demo::TaskState::Running,
        TaskStatus::OutcomeUnknown => demo::TaskState::OutcomeUnknown,
        TaskStatus::Verified => demo::TaskState::Verified,
    } as i32;
    let mut response = demo::MissionTaskContext {
        task_name: name.into(),
        state,
        task_revision: task.revision,
        assigned_robot_id: task
            .robot_id
            .map(|id| id.as_bytes().to_vec())
            .unwrap_or_default(),
        ..Default::default()
    };
    append_skills(view, name, &mut response)?;
    let mut resources = view
        .state
        .definition
        .tasks
        .iter()
        .find(|task| task.task_name == name)
        .ok_or(MissionError::InvalidStoredState)?
        .resources
        .clone();
    resources.push(format!("task.{name}"));
    if let Some(robot) = task.robot_id {
        resources.push(format!("robot.{robot}"));
    }
    resources.extend(view.state.resources.iter().filter_map(|(name, resource)| {
        (name.starts_with("robot.")
            && resource.owner.as_deref() == Some(response.task_name.as_str()))
        .then_some(name.clone())
    }));
    resources.sort();
    resources.dedup();
    for resource in resources {
        let current = view
            .state
            .resources
            .get(&resource)
            .ok_or(MissionError::InvalidStoredState)?;
        response.resources.push(demo::MissionTaskResource {
            resource_name: resource,
            available: current.owner.is_none(),
            held_by_task: current.owner.as_deref() == Some(name),
        });
    }
    Ok(response)
}

fn append_skills(
    view: &PublicScope,
    name: &str,
    response: &mut demo::MissionTaskContext,
) -> Result<(), MissionError> {
    if let Some(profile) = &view.profile {
        let selection = stages::selection(view, name, profile)?;
        for binding in profile.skills.iter().filter(|b| b.task_name == name) {
            let robot = wire::id(&binding.robot_id)?;
            let own = view.worker_robot.is_none_or(|own| {
                own == robot
                    || super::execution_cooperative::partner_robot(binding)
                        == Some(own.as_bytes().as_slice())
            });
            let (include_stage, include_skill) = match (&selection, &binding.stage) {
                (Some(selected), Some(stage)) => (
                    selected.contexts.contains(&stage.stage_name),
                    selected.current.contains(&stage.stage_name),
                ),
                _ => (own, own),
            };
            if include_stage {
                if let Some(definition) = &binding.stage {
                    response
                        .stages
                        .push(stage_context(view, profile, binding, definition)?);
                }
            }
            if include_skill {
                response.skills.push(demo::MissionTaskSkill {
                    robot_id: binding.robot_id.clone(),
                    robot_revision: *view
                        .state
                        .robots
                        .get(&robot)
                        .ok_or(MissionError::InvalidStoredState)?,
                    partner_robot_id: super::execution_cooperative::partner_robot(binding)
                        .unwrap_or_default()
                        .to_vec(),
                    partner_robot_revision: super::execution_cooperative::partner_robot(binding)
                        .map(super::wire::id)
                        .transpose()?
                        .map_or(0, |id| view.state.robots[&id]),
                    partner_consent_current: consent_current(view, profile, binding),
                    request: binding.request.clone(),
                    stage_name: binding
                        .stage
                        .as_ref()
                        .map_or_else(String::new, |step| step.stage_name.clone()),
                    robot_available: view
                        .state
                        .resources
                        .get(&format!("robot.{robot}"))
                        .ok_or(MissionError::InvalidStoredState)?
                        .owner
                        .is_none(),
                });
            }
        }
        response.skills.sort_by(|a, b| a.robot_id.cmp(&b.robot_id));
    }
    Ok(())
}

fn stage_context(
    view: &PublicScope,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    definition: &demo::SimulationTaskStage,
) -> Result<demo::MissionTaskStageContext, MissionError> {
    let name = &binding.task_name;
    let robot = wire::id(&binding.robot_id)?;
    let progress = view
        .execution
        .stages
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?
        .progress(name, &definition.stage_name)?;
    let partner = binding
        .cooperative
        .as_ref()
        .map(|q| super::wire::id(&q.partner_robot_id))
        .transpose()?;
    Ok(demo::MissionTaskStageContext {
        definition: Some(definition.clone()),
        status: match progress.status {
            engram_mission::stages::StageStatus::Ready => "READY",
            engram_mission::stages::StageStatus::Running => "RUNNING",
            engram_mission::stages::StageStatus::Unknown => "UNKNOWN",
            engram_mission::stages::StageStatus::Verified => "VERIFIED",
        }
        .into(),
        execution_id: progress
            .execution_id
            .map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
        revision: progress.revision,
        primary_robot_id: binding.robot_id.clone(),
        partner_robot_id: partner.map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
        primary_robot_revision: view.state.robots[&robot],
        partner_robot_revision: partner.map_or(0, |id| view.state.robots[&id]),
        partner_consent_current: partner.is_some()
            && view.execution.policy.as_ref().is_some_and(|p| {
                super::execution_construction::participants(
                    &view.state,
                    profile,
                    binding,
                    &view.execution.consents,
                    p.policy_epoch,
                )
                .is_ok()
            }),
    })
}

fn consent_current(
    view: &PublicScope,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
) -> bool {
    super::execution_cooperative::partner_robot(binding).is_some()
        && view.execution.policy.as_ref().is_some_and(|p| {
            super::execution_construction::participants(
                &view.state,
                profile,
                binding,
                &view.execution.consents,
                p.policy_epoch,
            )
            .is_ok()
        })
}

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;
