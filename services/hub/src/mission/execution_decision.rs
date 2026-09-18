use super::{
    execution::GatewaySession, execution_policy::EvaluatedPolicy, execution_wire,
    execution_wire::hex, wire, AuthenticatedActor,
};
use chrono::{DateTime, Utc};
use engram_core::{demo, proto};
use engram_decision::{self as policy, swarm};
use engram_mission::{AssignmentRequest, MissionError, MissionSnapshot, TaskStatus};
use prost::Message;
use prost_types::{Duration, Timestamp};
use uuid::Uuid;

pub(super) struct PreparedRequest {
    pub record: demo::SimulationExecutionRequested,
    pub executable: bool,
}

pub(super) fn request(
    intent: &demo::WorkerIntent,
) -> Result<(&demo::SkillIntent, AssignmentRequest), MissionError> {
    let Some(demo::worker_intent::Operation::Skill(skill)) = &intent.operation else {
        return Err(MissionError::InvalidArgument);
    };
    execution_wire::skill(
        skill
            .request
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?,
    )?;
    if (skill.stage_name.is_empty() && intent.schema_version != "engram.swarm-demo/intent.v1")
        || (!skill.stage_name.is_empty()
            && (intent.schema_version != super::execution_construction::INTENT
                || !engram_mission::valid_name(&skill.stage_name)))
    {
        return Err(MissionError::InvalidArgument);
    }
    let mut assignment = intent.clone();
    assignment.schema_version = "engram.swarm-demo/intent.v1".into();
    assignment.operation = Some(demo::worker_intent::Operation::Assignment(
        demo::AssignmentIntent {
            task_name: skill.task_name.clone(),
            robot_id: skill.robot_id.clone(),
        },
    ));
    Ok((skill, wire::assignment_request(&assignment)?))
}

#[allow(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "assemble the sealed simulation input and exact canonical command together"
)]
pub(super) fn prepare(
    state: &MissionSnapshot,
    actor: &AuthenticatedActor,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    intent: &demo::WorkerIntent,
    gateway: &GatewaySession,
    hash: [u8; 32],
    evaluated: &EvaluatedPolicy,
    participants: Vec<demo::SimulationParticipantAuthority>,
) -> Result<PreparedRequest, MissionError> {
    let (_, request) = request(intent)?;
    let task = state
        .tasks
        .get(&request.task_name)
        .ok_or(MissionError::ScopeDenied)?;
    let resources = state.assignment_resources(&request)?;
    let robot_revision = *state
        .robots
        .get(&request.robot_id)
        .ok_or(MissionError::ScopeDenied)?;
    let now = Utc::now();
    let millis = policy::UnixMillis::new(
        u64::try_from(now.timestamp_millis()).map_err(|_| MissionError::InvalidArgument)?,
    );
    let duration = super::execution_service::duration(binding, &profile.schema_version)?;
    let expires = gateway
        .monotonic_ns
        .checked_add(duration)
        .ok_or(MissionError::InvalidArgument)?;
    let profile_hash = execution_wire::digest(profile);
    let mut snapshot = demo::SimulationDecisionSnapshot {
        execution_profile_version: if profile.schema_version == super::execution_carrier::PROFILE {
            profile.schema_version.clone()
        } else {
            String::new()
        },
        stage_name: binding
            .stage
            .as_ref()
            .map_or_else(String::new, |s| s.stage_name.clone()),
        participants,
        execution_profile_sha256: profile_hash.to_vec(),
        authenticated_actor_id: actor.actor_id.as_bytes().to_vec(),
        task_name: request.task_name.clone(),
        task_revision: task.revision,
        robot_revision,
        assignment_fence: task.assignment_fence,
        resource_fences: resources
            .iter()
            .map(|name| demo::SimulationResourceFence {
                resource_name: name.clone(),
                fence: state.resources[name].fence,
            })
            .collect(),
        manifest_activation_generation: binding.manifest_activation_generation,
        manifest_sha256: binding.manifest_sha256.clone(),
        authority_grant_id: profile.authority_grant_id.clone(),
        authority_epoch: profile.authority_epoch,
        gateway_monotonic_ns: gateway.monotonic_ns,
        expires_monotonic_ns: expires,
        policy_logic_version: if binding.service.is_some() {
            swarm::SERVICE_LOGIC_VERSION
        } else if super::execution_carrier::full_profile(&profile.schema_version) {
            swarm::COMPOSED_LOGIC_VERSION
        } else if binding.stage.is_some() {
            swarm::CONSTRUCTION_LOGIC_VERSION
        } else if binding.manipulation.is_some() {
            swarm::MANIPULATION_LOGIC_VERSION
        } else {
            swarm::LOGIC_VERSION
        }
        .into(),
        current_state_sha256: vec![],
        run_tick: gateway.tick,
        policy_evaluation: Some(evaluated.receipt.clone()),
    };
    snapshot.current_state_sha256 = wire::request_hash(
        "decision-current",
        &[
            &wire::scope_proto(&state.definition.scope).encode_to_vec(),
            &state.definition.goal_sha256,
            &state.definition.design_sha256,
            &snapshot.encode_to_vec(),
        ],
    )
    .to_vec();
    let procedure = binding
        .procedure
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let grant = swarm::SimulationGrant {
        grant_id: id(wire::id(&profile.authority_grant_id)?)?,
        epoch: policy::AuthorityEpoch::new(profile.authority_epoch),
        grantee_id: id(actor.actor_id)?,
        robot_id: id(request.robot_id)?,
        gateway_boot_id: id(wire::id(&profile.gateway_boot_id)?)?,
        run_epoch: profile.run_epoch,
        expires_monotonic_ns: expires,
    };
    let current = swarm::SimulationState {
        authenticated_actor: id(actor.actor_id)?,
        coordinator_generation: state.coordinator_generation,
        gateway_boot_id: id(gateway.boot_id)?,
        run_epoch: gateway.run_epoch,
        target: policy::ExecutionTargetReceipt::new(
            wire::id(&procedure.procedure_id)?.to_string(),
            &procedure.version,
            hex(&binding.procedure_sha256),
            hex(&binding.binding_sha256),
            request.robot_id.to_string(),
            &binding.manifest_version,
            swarm::ADAPTER_ID,
            "1",
        )
        .map_err(|_| MissionError::InvalidArgument)?,
        current_state_sha256: snapshot
            .current_state_sha256
            .as_slice()
            .try_into()
            .map_err(|_| MissionError::InvalidStoredState)?,
        safety: if gateway.safety_fault {
            policy::SafetyVerdict::EmergencyStop
        } else {
            policy::SafetyVerdict::Clear
        },
        policy: evaluated.input.clone(),
        grant: Some(grant),
        memory_stage: Some(swarm::SimulationMemoryStage::MemoryIndependent),
        eligibility: if (task.status == TaskStatus::Reserved
            || (binding.stage.is_some() && task.status == TaskStatus::Running))
            && task.robot_id == Some(request.robot_id)
            && task.revision == request.expected_task_revision
            && robot_revision == request.expected_robot_revision
            && resources
                .iter()
                .all(|name| state.resources[name].owner.as_deref() == Some(&request.task_name))
        {
            swarm::Eligibility::Eligible
        } else {
            swarm::Eligibility::Ineligible
        },
    };
    let proposal_id = Uuid::now_v7();
    let decision_id = Uuid::now_v7();
    let evaluate = if binding.service.is_some() {
        swarm::evaluate_service
    } else if super::execution_carrier::full_profile(&profile.schema_version) {
        swarm::evaluate_composed
    } else if binding.stage.is_some() {
        swarm::evaluate_construction
    } else if binding.manipulation.is_some() {
        swarm::evaluate_manipulation
    } else {
        swarm::evaluate
    };
    let trace = evaluate(swarm::SimulationDecisionInput {
        proposal_id: id(proposal_id)?,
        decision_id: id(decision_id)?,
        now: millis,
        monotonic_ns: gateway.monotonic_ns,
        requested_expires_monotonic_ns: expires,
        planner: policy::PlannerPreference::Accept,
        state: current.clone(),
    })
    .map_err(|_| MissionError::InvalidArgument)?;
    let executable = trace.final_decision() == policy::Decision::Use;
    let proposal = canonical_proposal(binding, proposal_id, duration, hash, now)?;
    let decision = canonical_decision(
        &trace,
        profile,
        proposal_id,
        decision_id,
        now,
        gateway.monotonic_ns,
        evaluated,
    )?;
    let command = if executable {
        let execution_id = Uuid::now_v7();
        let sealed = swarm::commit(
            &trace,
            &current,
            gateway.monotonic_ns,
            millis,
            id(execution_id)?,
        )
        .map_err(|_| MissionError::ScopeDenied)?;
        if sealed.execution_id().as_str() != execution_id.to_string() {
            return Err(MissionError::InvalidStoredState);
        }
        Some(demo::SkillCommand {
            stage_name: binding
                .stage
                .as_ref()
                .map_or_else(String::new, |s| s.stage_name.clone()),
            participants: snapshot.participants.clone(),
            schema_version: if profile.schema_version == super::execution_carrier::PROFILE {
                super::execution_carrier::COMMAND
            } else if super::execution_carrier::full_profile(&profile.schema_version) {
                super::execution_service::COMMAND
            } else if binding.stage.is_some() {
                super::execution_construction::COMMAND
            } else if binding.manipulation.is_some() {
                super::execution_manipulation::COMMAND
            } else {
                "engram.swarm-demo/command.v1"
            }
            .into(),
            scope: Some(wire::scope_proto(&state.definition.scope)),
            execution_id: execution_id.as_bytes().to_vec(),
            decision_id: decision_id.as_bytes().to_vec(),
            robot_id: binding.robot_id.clone(),
            run_epoch: profile.run_epoch,
            scene_sha256: profile.scene_sha256.clone(),
            binding_sha256: binding.binding_sha256.clone(),
            intent_sha256: hash.to_vec(),
            lease: Some(demo::Lease {
                lease_id: Uuid::now_v7().as_bytes().to_vec(),
                gateway_boot_id: profile.gateway_boot_id.clone(),
                coordinator_generation: state.coordinator_generation,
                assignment_fence: task.assignment_fence,
                policy_epoch: profile.authority_epoch,
                expires_monotonic_ns: trace.expires_monotonic_ns(),
                duration_ns: duration,
                resources: super::execution_construction::lease_resources(
                    &profile.schema_version,
                    &resources,
                    &snapshot.participants,
                )?,
            }),
            request: binding.request.clone(),
            max_duration_ticks: binding.max_duration_ticks,
            max_speed_m_s: binding.max_speed_m_s,
            evidence_class: "SIMULATED".into(),
        })
    } else {
        None
    };
    Ok(PreparedRequest {
        record: demo::SimulationExecutionRequested {
            intent: Some(intent.clone()),
            proposal: Some(proposal),
            decision: Some(decision),
            input: Some(snapshot),
            command,
            decision_input_blake3: decode_hash(trace.input_snapshot_hash())?,
        },
        executable,
    })
}
fn canonical_proposal(
    binding: &demo::SimulationSkillBinding,
    proposal_id: Uuid,
    duration: u64,
    hash: [u8; 32],
    now: DateTime<Utc>,
) -> Result<proto::ActionProposal, MissionError> {
    let procedure = binding
        .procedure
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let (name, zone) = execution_wire::skill(
        binding
            .request
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?,
    )?;
    let parameters = super::execution_lift::parameters(binding)?;
    let proposal = proto::ActionProposal {
        action_proposal_id: proposal_id.as_bytes().to_vec(),
        robot_id: binding.robot_id.clone(),
        skill: Some(proto::SkillInvocation {
            skill_invocation_id: Uuid::now_v7().as_bytes().to_vec(),
            procedure_id: procedure.procedure_id.clone(),
            procedure_version: procedure.version.clone(),
            skill_name: name.into(),
            parameters: Some(parameters.clone()),
            timeout: Some(Duration {
                seconds: i64::try_from(duration / 1_000_000_000)
                    .map_err(|_| MissionError::InvalidArgument)?,
                nanos: i32::try_from(duration % 1_000_000_000)
                    .map_err(|_| MissionError::InvalidArgument)?,
            }),
        }),
        parameters: Some(parameters),
        expected_effects: vec![proto::CandidatePhysicalEffect {
            effect_type: super::execution_lift::effect(
                binding
                    .request
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?,
            )
            .into(),
            resource_id: binding.robot_id.clone(),
            expected_value: Some(proto::ScalarValue {
                value: Some(proto::scalar_value::Value::StringValue(zone.into())),
            }),
            risk_group: proto::RiskGroup::Low as i32,
            context: None,
        }],
        planner_version: Some(artifact("authenticated-worker-intent", "1", &hash)),
        created_at: Some(timestamp(now)),
        ..Default::default()
    };
    Ok(proposal)
}
#[allow(
    clippy::too_many_arguments,
    reason = "canonical Decision retains the actual evaluated stage with its execution trace"
)]
fn canonical_decision(
    trace: &swarm::SimulationDecisionTrace,
    profile: &demo::SimulationExecutionProfile,
    proposal_id: Uuid,
    decision_id: Uuid,
    now: DateTime<Utc>,
    monotonic_ns: u64,
    evaluated: &EvaluatedPolicy,
) -> Result<proto::AuthorizationDecision, MissionError> {
    let profile_hash = execution_wire::digest(profile);
    let expiry_utc = now
        + chrono::TimeDelta::nanoseconds(
            i64::try_from(trace.expires_monotonic_ns() - monotonic_ns)
                .map_err(|_| MissionError::InvalidArgument)?,
        );
    let reason = trace.reason().to_string();
    let decision = proto::AuthorizationDecision {
        decision_id: decision_id.as_bytes().to_vec(),
        action_proposal_id: proposal_id.as_bytes().to_vec(),
        policy_result: evaluated.receipt.result,
        authority_result: if matches!(
            trace.reason(),
            swarm::SimulationReason::GatewayChanged
                | swarm::SimulationReason::AuthorityExpired
                | swarm::SimulationReason::AuthorityMissing
                | swarm::SimulationReason::ActorDenied
                | swarm::SimulationReason::RobotDenied
        ) {
            proto::EvaluationResult::Deny
        } else {
            proto::EvaluationResult::Allow
        } as i32,
        memtrust_result: if trace.reason() == swarm::SimulationReason::MemoryStageAbstained {
            proto::EvaluationResult::Abstain
        } else {
            proto::EvaluationResult::Allow
        } as i32,
        final_decision: match trace.final_decision() {
            policy::Decision::Use => proto::Decision::Use,
            policy::Decision::Inspect => proto::Decision::Inspect,
            policy::Decision::Ask => proto::Decision::Ask,
            policy::Decision::Abstain => proto::Decision::Abstain,
            policy::Decision::Deny => proto::Decision::Deny,
        } as i32,
        reason_codes: vec![
            reason,
            "SIMULATED_UNCALIBRATED_BOUND".into(),
            "MEMORY_INDEPENDENT_SIMULATION_PROFILE".into(),
        ],
        risk_group: proto::RiskGroup::Low as i32,
        risk_budget: 1.0,
        risk_upper_bound: 1.0,
        expires_at: Some(timestamp(expiry_utc)),
        policy_version: Some(evaluated.artifact.clone()),
        authority_epoch: profile.authority_epoch,
        decided_at: Some(timestamp(now)),
        risk_profile_version: Some(artifact(
            "simulation-uncalibrated-conservative",
            "1",
            &profile_hash,
        )),
        ..Default::default()
    };
    Ok(decision)
}

fn id(id: Uuid) -> Result<policy::Id, MissionError> {
    policy::Id::new(id.to_string()).map_err(|_| MissionError::InvalidArgument)
}
fn decode_hash(hex: &str) -> Result<Vec<u8>, MissionError> {
    (0..hex.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| MissionError::InvalidStoredState)
        })
        .collect()
}
fn artifact(name: &str, version: &str, hash: &[u8]) -> proto::ArtifactVersion {
    proto::ArtifactVersion {
        name: name.into(),
        version: version.into(),
        content_hash: hash.to_vec(),
    }
}
fn timestamp(now: DateTime<Utc>) -> Timestamp {
    Timestamp {
        seconds: now.timestamp(),
        nanos: i32::try_from(now.timestamp_subsec_nanos()).expect("nanoseconds fit i32"),
    }
}
