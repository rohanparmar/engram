//! Simulation execution authority is distinct from task responsibility.
use crate::append::TrustedEventScope;
use crate::robots::load_active_for_update;
use engram_core::demo::{self, mission_execution_event::Operation, ProcessRole};
use engram_mission::MissionSnapshot;
use engram_mission::{valid_id, MissionError};
use prost::Message;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{
    append, authorize, database, execution_decision, execution_policy, execution_policy_owner,
    execution_postgres, execution_wire, postgres, receipt, wire, AuthenticatedActor, MissionStore,
    OwnerConfiguration,
};
use crate::events::{require_current_local_candidate, scope_transaction};

/// Trusted gateway Hello/reply state, supplied by the authenticated driver connection.
/// `monotonic_ns` is relative to this gateway boot, never a Rust `Instant` epoch.
/// The owner computes a deadline once; transport and retries can only shorten it.
#[derive(Clone, Debug)]
pub struct GatewaySession {
    pub(super) boot_id: Uuid,
    pub(super) run_epoch: u64,
    pub(super) monotonic_ns: u64,
    pub(super) tick: u64,
    pub(super) safety_fault: bool,
}

impl GatewaySession {
    /// Native tick from this authenticated gateway cut; never a wall-clock estimate.
    #[must_use]
    pub const fn observed_tick(&self) -> u64 {
        self.tick
    }

    /// Bind an already authenticated gateway Hello/reply. No model argument may
    /// construct the connection identity or its clock/safety state.
    ///
    /// # Errors
    /// Invalid boot, epoch, or exhausted monotonic clock fails closed.
    pub fn from_authenticated_driver(
        boot_id: Uuid,
        run_epoch: u64,
        monotonic_ns: u64,
        tick: u64,
        safety_fault: bool,
    ) -> Result<Self, MissionError> {
        if !valid_id(boot_id) || run_epoch == 0 || monotonic_ns == u64::MAX {
            return Err(MissionError::InvalidArgument);
        }
        Ok(Self {
            boot_id,
            run_epoch,
            monotonic_ns,
            tick,
            safety_fault,
        })
    }
}

impl MissionStore<'_> {
    /// Request a bounded skill under current authenticated worker authority.
    /// Assignment alone never permits dispatch.
    ///
    /// # Errors
    /// Missing execution configuration, stale sessions, or scope mismatch fail
    /// before any Action, Event, reservation, or outbox mutation.
    #[allow(
        clippy::too_many_lines,
        reason = "one locked authorization and Event/projection commit is reviewed together"
    )]
    pub async fn request_skill(
        &mut self,
        actor: &AuthenticatedActor,
        intent: &demo::WorkerIntent,
        gateway: &GatewaySession,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Worker {
            return Err(MissionError::ScopeDenied);
        }
        let (skill, request) = execution_decision::request(intent)?;
        let mission = wire::id(&intent.mission_id)?;
        let hash = wire::request_hash("skill", &[&intent.encode_to_vec()]);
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
        let (_, planning, mut executions) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if executions.restore.blocked() {
            return Err(MissionError::ResourceBusy);
        }
        let profile = executions
            .profile
            .clone()
            .ok_or(MissionError::ScopeDenied)?;
        check_sources(&self.candidate, &self.configuration, &profile)?;
        if !profile.workers.iter().any(|worker| {
            worker.actor_id == actor.actor_id.as_bytes() && worker.robot_id == skill.robot_id
        }) {
            return Err(MissionError::ScopeDenied);
        }
        let binding = super::execution_construction::binding(&profile, skill)?;
        check_manifest(&tx, &self.configuration, binding).await?;
        if super::execution_cooperative::partner(binding)?.is_some() {
            check_manifest(
                &tx,
                &self.configuration,
                &super::execution_cooperative::partner_binding(binding)?,
            )
            .await?;
        }
        let bundle = execution_policy_owner::current(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?
        .ok_or(MissionError::ScopeDenied)?;
        if bundle.execution_profile_sha256 != execution_wire::digest(&profile) {
            return Err(MissionError::InvalidStoredState);
        }
        let evaluated = execution_policy::evaluate(
            &bundle,
            &execution_policy::request(&state, &profile, binding, actor.actor_id, gateway)?,
        )?;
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
            if (!retained.execution_id.is_empty()
                && evaluated.receipt.result != engram_core::proto::EvaluationResult::Allow as i32)
                || execution_policy_owner::retained_bundle(
                    &tx,
                    &state,
                    wire::id(&retained.decision_id)?,
                    &self.ledger.schema_admission,
                    &self.candidate,
                    self.configuration.source_actor_id,
                )
                .await?
                    != execution_wire::digest(&bundle)
            {
                return Err(MissionError::ScopeDenied);
            }
            return Ok(retained);
        }
        if binding.request != skill.request {
            return Err(MissionError::ScopeDenied);
        }
        if binding.inspection.is_some() {
            super::plans::validate_inspection_catalogue(
                binding,
                planning
                    .catalogue
                    .as_ref()
                    .ok_or(MissionError::ScopeDenied)?,
            )?;
        }
        planning
            .check_current_task(
                &tx,
                &self.configuration,
                &state,
                &request.task_name,
                request.robot_id,
            )
            .await?;
        executions.custody.check_binding(
            request.robot_id,
            skill
                .request
                .as_ref()
                .ok_or(MissionError::InvalidArgument)?,
            binding,
        )?;
        if let Some(stages) = executions
            .stages
            .as_ref()
            .filter(|_| binding.stage.is_some())
        {
            super::execution_construction::ready(stages, &profile, binding)?;
        }
        let resources = state.assignment_resources(&request)?;
        postgres::lock_resources(&tx, &state, &resources).await?;
        let prepared = execution_decision::prepare(
            &state,
            actor,
            &profile,
            executions.restore.boot(&profile),
            binding,
            intent,
            gateway,
            hash,
            &evaluated,
            super::execution_construction::participants(
                &state,
                &profile,
                binding,
                &executions.consents,
                bundle.policy_epoch,
            )?,
        )?;
        if prepared.executable {
            if let Some(stages) = executions
                .stages
                .as_mut()
                .filter(|_| binding.stage.is_some())
            {
                let step = binding
                    .stage
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?;
                stages.begin(
                    &request.task_name,
                    &step.stage_name,
                    wire::id(
                        &prepared
                            .record
                            .command
                            .as_ref()
                            .ok_or(MissionError::InvalidStoredState)?
                            .execution_id,
                    )?,
                )?;
                state.begin_stage_execution(
                    &request.task_name,
                    request.robot_id,
                    request.expected_task_revision,
                )?;
            } else {
                state.begin_execution(
                    &request.task_name,
                    request.robot_id,
                    request.expected_task_revision,
                )?;
            }
        } else {
            state.mission_sequence = state
                .mission_sequence
                .checked_add(1)
                .ok_or(MissionError::InvalidStoredState)?;
        }
        let change = history(
            &state,
            actor,
            &intent.idempotency_key,
            hash,
            Operation::Requested(prepared.record.clone()),
        );
        let previous = postgres::last_event(&tx, &state).await?;
        let event = append(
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
        execution_postgres::insert_request(&tx, &state, actor, &prepared.record, event).await?;
        if prepared.executable {
            postgres::replace_projections(&tx, &state, event).await?;
        }
        postgres::update_head(&tx, &state, event).await?;
        let mut result = receipt(
            &state,
            &intent.idempotency_key,
            hash,
            vec![
                demo::AggregateRevision {
                    aggregate: format!("task.{}", request.task_name),
                    revision: state.tasks[&request.task_name].revision,
                },
                demo::AggregateRevision {
                    aggregate: format!("robot.{}", request.robot_id),
                    revision: state.robots[&request.robot_id],
                },
            ],
        );
        result.decision_id = prepared
            .record
            .decision
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .decision_id
            .clone();
        if let Some(command) = &prepared.record.command {
            result.execution_id = command.execution_id.clone();
        } else {
            result.error = Some(demo::Error {
                code: demo::ErrorCode::ScopeDenied as i32,
                retryable: false,
                correlation_id: Uuid::now_v7().as_bytes().to_vec(),
                reason: "SIMULATION_DECISION_NOT_EXECUTABLE".into(),
            });
        }
        postgres::record(&tx, &state, actor, &result, event).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

impl MissionStore<'_> {
    /// Freeze one complete operator-approved simulation execution profile.
    /// Exact retries recheck current role, generation and source policy.
    ///
    /// # Errors
    /// A changed or second profile, unsupported Procedure, or inactive manifest
    /// refuses the entire Event/projection transaction.
    pub async fn configure_execution(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        profile: &demo::SimulationExecutionProfile,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if !engram_mission::valid_name(key) {
            return Err(MissionError::InvalidArgument);
        }
        let hash = wire::request_hash("execution-profile", &[&profile.encode_to_vec()]);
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
        let retained =
            postgres::retained(&tx, &self.configuration, actor, mission, key, &hash).await?;
        if retained.is_none()
            && execution_postgres::profile(
                &tx,
                &state,
                &self.ledger.schema_admission,
                &self.candidate,
                self.configuration.source_actor_id,
            )
            .await?
            .is_some()
        {
            return Err(MissionError::IdempotencyConflict);
        }
        execution_wire::validate_profile(profile)?;
        validate_scope(&state, &self.configuration, profile)?;
        check_sources(&self.candidate, &self.configuration, profile)?;
        check_actors(&tx, &state, profile).await?;
        for binding in &profile.skills {
            check_manifest(&tx, &self.configuration, binding).await?;
            if super::execution_cooperative::partner(binding)?.is_some() {
                check_manifest(
                    &tx,
                    &self.configuration,
                    &super::execution_cooperative::partner_binding(binding)?,
                )
                .await?;
            }
        }
        if let Some(retained) = retained {
            return Ok(retained);
        }
        state.mission_sequence = state
            .mission_sequence
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?;
        let history = history(
            &state,
            actor,
            key,
            hash,
            Operation::Configured(profile.clone()),
        );
        let previous = postgres::last_event(&tx, &state).await?;
        let event = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            execution_wire::payload(&history),
            Some(previous),
        )
        .await?;
        execution_postgres::insert_profile(&tx, &state, profile, event).await?;
        postgres::update_head(&tx, &state, event).await?;
        let result = receipt(&state, key, hash, vec![]);
        postgres::record(&tx, &state, actor, &result, event).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

fn validate_scope(
    state: &MissionSnapshot,
    config: &OwnerConfiguration,
    profile: &demo::SimulationExecutionProfile,
) -> Result<(), MissionError> {
    if profile.scene_sha256 != state.definition.scene_sha256
        || profile.physics_profile_sha256 != state.definition.profile_sha256
        || profile.workers.len() != state.robots.len()
        || if [
            super::execution_construction::PROFILE,
            super::execution_service::PROFILE,
            super::execution_carrier::PROFILE,
        ]
        .contains(&profile.schema_version.as_str())
        {
            profile
                .skills
                .iter()
                .map(|b| b.task_name.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                != state.tasks.keys().map(String::as_str).collect()
        } else {
            profile.skills.len() != state.tasks.len()
        }
    {
        return Err(MissionError::ScopeDenied);
    }
    let protected = [
        config.operator_actor_id,
        config.source_actor_id,
        state.supervisor_actor_id,
    ];
    for bytes in [&profile.driver_actor_id, &profile.verifier_actor_id]
        .into_iter()
        .chain(
            profile
                .workers
                .iter()
                .flat_map(|w| [&w.actor_id, &w.sensor_actor_id]),
        )
    {
        if protected.contains(&wire::id(bytes)?) {
            return Err(MissionError::ScopeDenied);
        }
    }
    for worker in &profile.workers {
        if !state.robots.contains_key(&wire::id(&worker.robot_id)?) {
            return Err(MissionError::ScopeDenied);
        }
    }
    for binding in &profile.skills {
        let task = state
            .definition
            .tasks
            .iter()
            .find(|task| task.task_name == binding.task_name);
        let (_, zone) = execution_wire::skill(
            binding
                .request
                .as_ref()
                .ok_or(MissionError::InvalidArgument)?,
        )?;
        if binding.inspection.as_ref().is_some_and(|q| {
            q.goal_sha256 != state.definition.goal_sha256
                || q.design_sha256 != state.definition.design_sha256
                || q.sensor_profile_sha256 != profile.physics_profile_sha256
        }) {
            return Err(MissionError::ScopeDenied);
        }
        let required = binding_resources(binding, zone)?;
        if !task.is_some_and(|task| {
            required
                .iter()
                .all(|resource| task.resources.contains(resource))
        }) {
            return Err(MissionError::ScopeDenied);
        }
    }
    Ok(())
}

fn binding_resources(
    binding: &demo::SimulationSkillBinding,
    zone: &str,
) -> Result<Vec<String>, MissionError> {
    if let Some(q) = &binding.service {
        return Ok(vec![
            format!("mechanism.{}.arm", q.service_worker_name),
            format!("mechanism.{}.lift", q.recipient_robot_name),
            format!("asset.{}", q.old_pack_name),
            format!("asset.{}", q.replacement_pack_name),
            format!("service.{}", q.service_bay_name),
            format!("cradle.{}", q.depleted_cradle_name),
        ]);
    }
    if let Some(q) = &binding.inspection {
        return Ok(q
            .parts
            .iter()
            .map(|p| format!("asset.{}", p.part_name))
            .chain(q.mate_names.iter().map(|m| format!("mate.{m}")))
            .chain(std::iter::once(format!("sensor.{}", q.sensor_name)))
            .collect());
    }
    if binding.cooperative.is_some() || binding.manipulation.is_some() {
        return manipulation_resources(binding, zone);
    }
    Ok(vec![if let Some(lift) = &binding.lift {
        format!(
            "mechanism.{}",
            lift.joint_name
                .strip_suffix(".z")
                .ok_or(MissionError::InvalidArgument)?
        )
    } else {
        format!("zone.{zone}")
    }])
}

fn manipulation_resources(
    binding: &demo::SimulationSkillBinding,
    zone: &str,
) -> Result<Vec<String>, MissionError> {
    let q = binding
        .manipulation
        .as_ref()
        .or_else(|| {
            binding
                .cooperative
                .as_ref()
                .and_then(|pair| pair.primary.as_ref())
        })
        .ok_or(MissionError::InvalidArgument)?;
    let mut required = vec![
        format!("asset.{}", q.part_name),
        format!("mechanism.{}.arm", q.robot_name),
    ];
    if let Some(pair) = &binding.cooperative {
        let peer = pair.partner.as_ref().ok_or(MissionError::InvalidArgument)?;
        required.push(format!("mechanism.{}.arm", peer.robot_name));
    }
    if let Some(carrier) = &binding.carrier {
        required.push(format!("support.{}", carrier.support_target_name));
        required.push(format!("mechanism.{}.lift", carrier.carrier_name));
    }
    if !q.destination_name.is_empty() && binding.carrier.is_none() {
        required.push(if q.support_target_name.is_empty() {
            format!("mate.{}", q.destination_name)
        } else {
            format!("support.{}", q.support_target_name)
        });
        required.extend(
            q.additional_mate_names
                .iter()
                .map(|name| format!("mate.{name}")),
        );
    }
    if super::execution_manipulation::is_transport(
        binding
            .request
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?,
    ) {
        required.push(format!("zone.{zone}"));
    }
    Ok(required)
}

pub(super) async fn check_manifest(
    tx: &Transaction<'_>,
    config: &OwnerConfiguration,
    binding: &demo::SimulationSkillBinding,
) -> Result<crate::robots::ActiveRobotManifest, MissionError> {
    let robot = wire::id(&binding.robot_id)?;
    let scope = TrustedEventScope::new(
        config.tenant_id,
        config.site_id,
        config.source_actor_id,
        robot,
        &config.purpose,
    )
    .map_err(|_| MissionError::ScopeDenied)?;
    let active = load_active_for_update(tx, &scope)
        .await
        .map_err(|_| MissionError::InvalidStoredState)?
        .ok_or(MissionError::ScopeDenied)?;
    let (name, _) = execution_wire::skill(
        binding
            .request
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?,
    )?;
    let procedure = binding
        .procedure
        .as_ref()
        .ok_or(MissionError::InvalidArgument)?;
    if active.token.manifest_version != binding.manifest_version
        || active.token.activation_generation != binding.manifest_activation_generation
        || active.token.manifest_storage_sha256.as_slice() != binding.manifest_sha256
        || (!super::execution_carrier::passive_participant(binding)
            && !active.manifest.as_proto().skills.iter().any(|skill| {
                skill.skill_name == name
                    && skill.status == engram_core::proto::CapabilityStatus::Available as i32
                    && skill.adapter_id == engram_decision::swarm::ADAPTER_ID
                    && skill.versions.contains(&procedure.version)
                    && skill.procedure_ids.contains(&procedure.procedure_id)
            }))
    {
        return Err(MissionError::ScopeDenied);
    }
    if !active
        .manifest
        .as_proto()
        .sensor_capabilities
        .iter()
        .any(|sensor| {
            sensor.modality == "odometry"
                && sensor.status == engram_core::proto::CapabilityStatus::Available as i32
        })
        || active
            .manifest
            .as_proto()
            .sensor_capabilities
            .iter()
            .filter(|sensor| {
                sensor.modality == "proximity"
                    && sensor.status == engram_core::proto::CapabilityStatus::Available as i32
            })
            .count()
            < 3
    {
        return Err(MissionError::ScopeDenied);
    }
    if !qualified_sensors_available(binding, active.manifest.as_proto()) {
        return Err(MissionError::ScopeDenied);
    }
    if !super::execution_lift::sensor_available(binding, active.manifest.as_proto()) {
        return Err(MissionError::ScopeDenied);
    }
    Ok(active)
}
fn qualified_sensors_available(
    binding: &demo::SimulationSkillBinding,
    manifest: &engram_core::proto::RobotManifest,
) -> bool {
    let available = |name: &str, modality: &str| {
        manifest.sensor_capabilities.iter().any(|s| {
            s.capability_id == name
                && s.modality == modality
                && s.status == engram_core::proto::CapabilityStatus::Available as i32
        })
    };
    binding.carrier.as_ref().is_none_or(|q| {
        binding.robot_id != q.carrier_robot_id || available(&q.fork_sensor_name, "carrier")
    }) && binding
        .manipulation
        .as_ref()
        .or_else(|| {
            binding
                .cooperative
                .as_ref()
                .and_then(|p| p.primary.as_ref())
        })
        .is_none_or(|q| available(&q.sensor_name, "manipulation"))
        && binding
            .inspection
            .as_ref()
            .is_none_or(|q| available(&q.sensor_name, "construction-inspection"))
        && binding.service.as_ref().is_none_or(|q| {
            if binding.robot_id == q.recipient_robot_id {
                available("C1.lift.joints", "joints")
            } else {
                available(&q.sensor_name, "battery-service")
            }
        })
}

pub(super) fn history(
    state: &MissionSnapshot,
    actor: &AuthenticatedActor,
    key: &str,
    hash: [u8; 32],
    operation: Operation,
) -> demo::MissionExecutionEvent {
    demo::MissionExecutionEvent {
        schema_version: execution_wire::history_version(&operation).into(),
        scope: Some(wire::scope_proto(&state.definition.scope)),
        actor_id: actor.actor_id.as_bytes().to_vec(),
        coordinator_generation: state.coordinator_generation,
        idempotency_key: key.into(),
        request_sha256: hash.to_vec(),
        mission_sequence: state.mission_sequence,
        operation: Some(operation),
    }
}

pub(super) fn check_sources(
    candidate: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    config: &OwnerConfiguration,
    profile: &demo::SimulationExecutionProfile,
) -> Result<(), MissionError> {
    let bindings = [
        (
            profile.driver_actor_id.as_slice(),
            None,
            execution_wire::REPORT_EVENT_TYPE,
        ),
        (
            profile.verifier_actor_id.as_slice(),
            None,
            "engram.swarm.verification.recorded",
        ),
    ]
    .into_iter()
    .chain(profile.workers.iter().map(|worker| {
        (
            worker.sensor_actor_id.as_slice(),
            Some(worker.robot_id.as_slice()),
            execution_wire::OBSERVATION_EVENT_TYPE,
        )
    }));
    check_source_bindings(candidate, config, bindings)
}

pub(super) fn check_driver_source(
    candidate: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    config: &OwnerConfiguration,
    driver: &[u8],
) -> Result<(), MissionError> {
    check_source_bindings(
        candidate,
        config,
        [(driver, None, execution_wire::REPORT_EVENT_TYPE)],
    )
}

fn check_source_bindings<'a>(
    candidate: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    config: &OwnerConfiguration,
    bindings: impl IntoIterator<Item = (&'a [u8], Option<&'a [u8]>, &'static str)>,
) -> Result<(), MissionError> {
    let document: serde_json::Value = serde_json::from_slice(candidate.exact_bytes())
        .map_err(|_| MissionError::AdmissionDenied)?;
    let sources = document["sources"]
        .as_array()
        .ok_or(MissionError::AdmissionDenied)?;
    let now = chrono::Utc::now();
    let current = (now.timestamp(), i64::from(now.timestamp_subsec_nanos()));
    let timestamp = |value: &serde_json::Value| -> Option<(i64, i64)> {
        Some((value["seconds"].as_i64()?, value["nanos"].as_i64()?))
    };
    let allowed = |actor: &[u8], robot: Option<&[u8]>, event_type: &str| -> bool {
        sources.iter().any(|source| {
            source["tenant_id"].as_str() == Some(&execution_wire::hex(config.tenant_id.as_bytes()))
                && source["site_id"].as_str()
                    == Some(&execution_wire::hex(config.site_id.as_bytes()))
                && source["source_actor_id"].as_str() == Some(&execution_wire::hex(actor))
                && source["robot_id"].as_str() == robot.map(execution_wire::hex).as_deref()
                && source["allowed_event_types"]
                    .as_array()
                    .is_some_and(|types| types.iter().any(|kind| kind.as_str() == Some(event_type)))
                && source["keys"].as_array().is_some_and(|keys| {
                    keys.iter().any(|key| {
                        key["lifecycle"] == "ACTIVE"
                            && timestamp(&key["not_before"]).is_some_and(|start| start <= current)
                            && timestamp(&key["not_after"]).is_some_and(|end| current < end)
                    })
                })
        })
    };
    if bindings
        .into_iter()
        .any(|(actor, robot, event_type)| !allowed(actor, robot, event_type))
    {
        return Err(MissionError::AdmissionDenied);
    }
    Ok(())
}
async fn check_actors(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
) -> Result<(), MissionError> {
    let mut actors = vec![
        wire::id(&profile.driver_actor_id)?,
        wire::id(&profile.verifier_actor_id)?,
    ];
    for worker in &profile.workers {
        actors.extend([
            wire::id(&worker.actor_id)?,
            wire::id(&worker.sensor_actor_id)?,
        ]);
    }
    let s = &state.definition.scope;
    let rows=tx.query("SELECT actor_id FROM engram.actors WHERE tenant_id=$1 AND site_id=$2 AND actor_id=ANY($3) AND $4=ANY(purpose_scope)",&[&s.tenant_id,&s.site_id,&actors,&s.purpose]).await.map_err(database)?;
    if rows.len() != actors.len() {
        return Err(MissionError::ScopeDenied);
    }
    Ok(())
}

impl MissionStore<'_> {
    /// Recheck dispatch against current authority and return the original command.
    /// Lost replies never rebase its deadline or allocate another execution ID.
    ///
    /// # Errors
    /// Expired leases, changed gateway/manifest/fences, safety faults, revoked
    /// generations and terminal/unknown deliveries cannot be dispatched.
    #[allow(
        clippy::too_many_lines,
        reason = "the exact command is released only after one complete current-authority recheck"
    )]
    pub async fn dispatch_command(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        execution: Uuid,
        gateway: &GatewaySession,
    ) -> Result<demo::SkillCommand, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Driver {
            return Err(MissionError::ScopeDenied);
        }
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&tx, &self.configuration, mission, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        if actor.generation != state.coordinator_generation {
            return Err(MissionError::StaleGeneration);
        }
        let (_, _, executions) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if executions.restore.blocked() {
            return Err(MissionError::ResourceBusy);
        }
        let profile = executions
            .profile
            .clone()
            .ok_or(MissionError::ScopeDenied)?;
        if profile.driver_actor_id != actor.actor_id.as_bytes() {
            return Err(MissionError::ScopeDenied);
        }
        check_sources(&self.candidate, &self.configuration, &profile)?;
        let (request, status) = execution_postgres::execution_request(
            &tx,
            &state,
            execution,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if !["PENDING", "DISPATCHED"].contains(&status.as_str()) {
            return Err(MissionError::ScopeDenied);
        }
        let command = request
            .command
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let input = request
            .input
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let lease = command
            .lease
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let task = state
            .tasks
            .get(&input.task_name)
            .ok_or(MissionError::InvalidStoredState)?;
        let robot = wire::id(&command.robot_id)?;
        let binding = super::execution_construction::command_binding(&profile, command)?;
        check_manifest(&tx, &self.configuration, binding).await?;
        if super::execution_cooperative::partner(binding)?.is_some() {
            check_manifest(
                &tx,
                &self.configuration,
                &super::execution_cooperative::partner_binding(binding)?,
            )
            .await?;
        }
        let bundle = execution_policy_owner::current(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?
        .ok_or(MissionError::ScopeDenied)?;
        let original = input
            .policy_evaluation
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if original.policy_epoch != bundle.policy_epoch
            || original.policy_bundle_sha256 != execution_wire::digest(&bundle)
            || bundle.execution_profile_sha256 != execution_wire::digest(&profile)
        {
            return Err(MissionError::ScopeDenied);
        }
        let evaluated = execution_policy::evaluate(
            &bundle,
            &execution_policy::request(
                &state,
                &profile,
                binding,
                wire::id(&input.authenticated_actor_id)?,
                gateway,
            )?,
        )?;
        if evaluated.receipt.result != engram_core::proto::EvaluationResult::Allow as i32 {
            return Err(MissionError::ScopeDenied);
        }
        if gateway.safety_fault
            || executions.restore.boot(&profile) != gateway.boot_id.as_bytes()
            || lease.gateway_boot_id != gateway.boot_id.as_bytes()
            || gateway.run_epoch != profile.run_epoch
            || gateway.monotonic_ns < input.gateway_monotonic_ns
            || gateway.monotonic_ns >= lease.expires_monotonic_ns
            || gateway.tick < input.run_tick
            || lease.coordinator_generation != state.coordinator_generation
            || lease.policy_epoch != profile.authority_epoch
            || task.status != engram_mission::TaskStatus::Running
            || task.robot_id != Some(robot)
            || Some(task.revision) != input.task_revision.checked_add(1)
            || Some(state.robots[&robot]) != input.robot_revision.checked_add(1)
            || input.participants.iter().any(|p| {
                let Ok(id) = wire::id(&p.robot_id) else {
                    return true;
                };
                state.robots.get(&id).copied() != p.robot_revision.checked_add(1)
                    || state.resources.get(&format!("robot.{id}")).is_none_or(|r| {
                        r.owner.as_deref() != Some(&input.task_name) || r.fence != p.resource_fence
                    })
            })
            || task.assignment_fence != lease.assignment_fence
            || input.execution_profile_sha256 != execution_wire::digest(&profile)
            || command.binding_sha256 != binding.binding_sha256
            || input.resource_fences.iter().any(|fence| {
                state
                    .resources
                    .get(&fence.resource_name)
                    .is_none_or(|resource| {
                        resource.fence != fence.fence
                            || resource.owner.as_deref() != Some(&input.task_name)
                    })
            })
        {
            return Err(MissionError::ScopeDenied);
        }
        let s = &state.definition.scope;
        tx.execute("UPDATE engram.swarm_command_outbox SET state='DISPATCHED' WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4 AND execution_id=$5",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution]).await.map_err(database)?;
        tx.commit().await.map_err(database)?;
        Ok(command.clone())
    }
}
