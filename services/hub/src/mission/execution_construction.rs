//! Explicit construction stages beneath the immutable mission task catalogue.
use engram_core::demo;
use engram_mission::{
    stages::{StageDefinition, StageState, StageStatus},
    MissionError,
};
use std::collections::BTreeSet;

pub(super) const PROFILE: &str = "engram.swarm-demo/execution-profile.v5";
pub(super) const COMMAND: &str = "engram.swarm-demo/command.v5";
pub(super) const VERSION: &str = "swarm-mission-execution-v5";
pub(super) const INTENT: &str = "engram.swarm-demo/intent.v2";

pub(super) fn stages(
    profile: &demo::SimulationExecutionProfile,
) -> Result<Option<StageState>, MissionError> {
    if profile.schema_version != PROFILE {
        if profile
            .skills
            .iter()
            .any(|b| b.stage.is_some() || b.cooperative.is_some())
        {
            return Err(MissionError::InvalidArgument);
        }
        return Ok(None);
    }
    let mut parents = BTreeSet::new();
    let mut definitions = Vec::new();
    for binding in &profile.skills {
        let stage = binding
            .stage
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?;
        let expected = super::execution_lift::effect(
            binding
                .request
                .as_ref()
                .ok_or(MissionError::InvalidArgument)?,
        );
        if stage.expected_predicate != expected {
            return Err(MissionError::InvalidArgument);
        }
        parents.insert(binding.task_name.clone());
        definitions.push(StageDefinition {
            task_name: binding.task_name.clone(),
            stage_name: stage.stage_name.clone(),
            required_predecessors: stage.required_predecessors.clone(),
            expected_predicate: stage.expected_predicate.clone(),
            completes_task: stage.completes_task,
        });
    }
    StageState::create(&parents.into_iter().collect::<Vec<_>>(), definitions).map(Some)
}

pub(super) fn binding<'a>(
    profile: &'a demo::SimulationExecutionProfile,
    skill: &demo::SkillIntent,
) -> Result<&'a demo::SimulationSkillBinding, MissionError> {
    if (profile.schema_version == PROFILE) == skill.stage_name.is_empty() {
        return Err(MissionError::ScopeDenied);
    }
    profile
        .skills
        .iter()
        .find(|b| {
            b.task_name == skill.task_name
                && b.robot_id == skill.robot_id
                && b.stage.as_ref().map_or("", |s| s.stage_name.as_str()) == skill.stage_name
        })
        .ok_or(MissionError::ScopeDenied)
}

pub(super) fn command_binding<'a>(
    profile: &'a demo::SimulationExecutionProfile,
    command: &demo::SkillCommand,
) -> Result<&'a demo::SimulationSkillBinding, MissionError> {
    profile
        .skills
        .iter()
        .find(|b| {
            b.binding_sha256 == command.binding_sha256
                && b.robot_id == command.robot_id
                && b.stage.as_ref().map_or("", |s| s.stage_name.as_str()) == command.stage_name
                && b.request == command.request
        })
        .ok_or(MissionError::InvalidStoredState)
}

pub(super) fn ready(
    stages: &StageState,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
) -> Result<(), MissionError> {
    let stage = binding
        .stage
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    if stages
        .progress(&binding.task_name, &stage.stage_name)?
        .status
        != StageStatus::Ready
        || profile
            .skills
            .iter()
            .filter(|b| b.task_name == binding.task_name)
            .any(|b| {
                b.stage.as_ref().is_some_and(|s| {
                    stages
                        .progress(&binding.task_name, &s.stage_name)
                        .is_ok_and(|p| {
                            matches!(p.status, StageStatus::Running | StageStatus::Unknown)
                        })
                })
            })
        || stage.required_predecessors.iter().any(|p| {
            !stages
                .progress(&binding.task_name, p)
                .is_ok_and(|p| p.status == StageStatus::Verified)
        })
    {
        return Err(MissionError::ResourceBusy);
    }
    Ok(())
}

pub(super) fn participants(
    state: &engram_mission::MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
) -> Result<Vec<demo::SimulationParticipantAuthority>, MissionError> {
    if binding.stage.is_none() {
        return Ok(vec![]);
    }
    if binding.cooperative.is_some() {
        return Err(MissionError::ScopeDenied);
    }
    let robot = super::wire::id(&binding.robot_id)?;
    let worker = profile
        .workers
        .iter()
        .find(|w| w.robot_id == binding.robot_id)
        .ok_or(MissionError::InvalidStoredState)?;
    let resource = state
        .resources
        .get(&format!("robot.{robot}"))
        .ok_or(MissionError::InvalidStoredState)?;
    Ok(vec![demo::SimulationParticipantAuthority {
        robot_id: binding.robot_id.clone(),
        actor_id: worker.actor_id.clone(),
        robot_revision: *state.robots.get(&robot).ok_or(MissionError::ScopeDenied)?,
        resource_fence: resource.fence,
        manifest_activation_generation: binding.manifest_activation_generation,
        manifest_sha256: binding.manifest_sha256.clone(),
        consent_event_id: vec![],
    }])
}

pub(super) fn valid_participants(
    input: &demo::SimulationDecisionSnapshot,
    skill: &demo::SkillIntent,
) -> Result<(), MissionError> {
    if input.stage_name.is_empty() {
        return if input.participants.is_empty() {
            Ok(())
        } else {
            Err(MissionError::InvalidArgument)
        };
    }
    let [primary] = input.participants.as_slice() else {
        return Err(MissionError::InvalidArgument);
    };
    if primary.robot_id != skill.robot_id
        || primary.actor_id != input.authenticated_actor_id
        || primary.robot_revision != input.robot_revision
        || primary.manifest_sha256 != input.manifest_sha256
        || primary.manifest_activation_generation != input.manifest_activation_generation
        || !primary.consent_event_id.is_empty()
        || !input.resource_fences.iter().any(|r| {
            r.resource_name
                == format!(
                    "robot.{}",
                    super::wire::id(&primary.robot_id).unwrap_or_default()
                )
                && r.fence == primary.resource_fence
        })
    {
        return Err(MissionError::InvalidArgument);
    }
    Ok(())
}
