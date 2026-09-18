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
    if ![
        PROFILE,
        super::execution_service::PROFILE,
        super::execution_carrier::PROFILE,
    ]
    .contains(&profile.schema_version.as_str())
    {
        if profile.skills.iter().any(|b| {
            b.stage.is_some()
                || b.cooperative.is_some()
                || b.service.is_some()
                || b.inspection.is_some()
                || b.carrier.is_some()
        }) {
            return Err(MissionError::InvalidArgument);
        }
        return Ok(None);
    }
    let mut parents = BTreeSet::new();
    let mut definitions = Vec::new();
    for binding in &profile.skills {
        if binding.service.is_some()
            || (binding.stage.is_none()
                && matches!(
                    binding.request.as_ref().and_then(|r| r.operation.as_ref()),
                    Some(demo::skill_request::Operation::Navigate(_))
                ))
        {
            if !super::execution_carrier::full_profile(&profile.schema_version)
                || binding.stage.is_some()
            {
                return Err(MissionError::InvalidArgument);
            }
            continue;
        }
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
    if parents.is_empty() {
        return Ok(None);
    }
    StageState::create(&parents.into_iter().collect::<Vec<_>>(), definitions).map(Some)
}

pub(super) fn binding<'a>(
    profile: &'a demo::SimulationExecutionProfile,
    skill: &demo::SkillIntent,
) -> Result<&'a demo::SimulationSkillBinding, MissionError> {
    if (profile.schema_version == PROFILE && skill.stage_name.is_empty())
        || (![
            PROFILE,
            super::execution_service::PROFILE,
            super::execution_carrier::PROFILE,
        ]
        .contains(&profile.schema_version.as_str())
            && !skill.stage_name.is_empty())
    {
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

/// Project only current participant robots into native execution authority.
/// The complete parent reservation and its fences remain in the decision input.
pub(super) fn lease_resources(
    profile: &str,
    held: &[String],
    participants: &[demo::SimulationParticipantAuthority],
) -> Result<Vec<String>, MissionError> {
    if profile != super::execution_carrier::PROFILE {
        return Ok(held.to_vec());
    }
    let robots = participants
        .iter()
        .map(|p| super::wire::id(&p.robot_id).map(|id| format!("robot.{id}")))
        .collect::<Result<BTreeSet<_>, _>>()?;
    Ok(held
        .iter()
        .filter(|name| !name.starts_with("robot.") || robots.contains(*name))
        .cloned()
        .collect())
}

/// Preserve exact historical full-reservation commands. Their original bytes
/// still face native binding equality; this does not authorize rewriting a retry.
pub(super) fn retained_lease_resources(
    profile: &str,
    held: &[String],
    participants: &[demo::SimulationParticipantAuthority],
    actual: &[String],
) -> Result<bool, MissionError> {
    Ok(actual == held || actual == lease_resources(profile, held, participants)?)
}

pub(super) fn participants(
    state: &engram_mission::MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    consents: &super::execution_cooperative::Consents,
    policy_epoch: u64,
) -> Result<Vec<demo::SimulationParticipantAuthority>, MissionError> {
    if binding.stage.is_none() && !super::execution_carrier::full_profile(&profile.schema_version) {
        return Ok(vec![]);
    }
    let one = |robot_bytes: &[u8],
               generation,
               manifest: &[u8],
               consent: Vec<u8>|
     -> Result<demo::SimulationParticipantAuthority, MissionError> {
        let robot = super::wire::id(robot_bytes)?;
        let worker = profile
            .workers
            .iter()
            .find(|w| w.robot_id == robot_bytes)
            .ok_or(MissionError::InvalidStoredState)?;
        let resource = state
            .resources
            .get(&format!("robot.{robot}"))
            .ok_or(MissionError::InvalidStoredState)?;
        Ok(demo::SimulationParticipantAuthority {
            robot_id: robot_bytes.to_vec(),
            actor_id: worker.actor_id.clone(),
            robot_revision: *state.robots.get(&robot).ok_or(MissionError::ScopeDenied)?,
            resource_fence: resource.fence,
            manifest_activation_generation: generation,
            manifest_sha256: manifest.to_vec(),
            consent_event_id: consent,
        })
    };
    let mut result = vec![one(
        &binding.robot_id,
        binding.manifest_activation_generation,
        &binding.manifest_sha256,
        vec![],
    )?];
    if let Some(q) = super::execution_cooperative::partner(binding)? {
        let (event, record) = consents
            .get(&binding.binding_sha256)
            .ok_or(MissionError::ScopeDenied)?;
        let (consent, expected) = super::execution_cooperative::request(
            record
                .intent
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?,
        )?;
        if consent.primary_robot_id != binding.robot_id
            || consent.partner_robot_id != q.robot_id
            || consent.stage_name
                != binding
                    .stage
                    .as_ref()
                    .map_or("", |stage| stage.stage_name.as_str())
            || record.policy_epoch != policy_epoch
            || state.tasks.get(&binding.task_name).is_none_or(|t| {
                t.assignment_fence != record.assignment_fence
                    || Some(t.revision) != expected.expected_task_revision.checked_add(1)
            })
        {
            return Err(MissionError::ScopeDenied);
        }
        let peer = one(
            &q.robot_id,
            q.manifest_activation_generation,
            &q.manifest_sha256,
            event.as_bytes().to_vec(),
        )?;
        if peer.robot_revision != record.partner_robot_revision
            || peer.resource_fence != record.partner_resource_fence
            || state.resources[&format!("robot.{}", super::wire::id(&q.robot_id)?)]
                .owner
                .as_deref()
                != Some(&binding.task_name)
        {
            return Err(MissionError::ScopeDenied);
        }
        result.push(peer);
    }
    Ok(result)
}

pub(super) fn valid_participants(
    input: &demo::SimulationDecisionSnapshot,
    skill: &demo::SkillIntent,
) -> Result<(), MissionError> {
    if input.stage_name.is_empty()
        && input.policy_logic_version != engram_decision::swarm::COMPOSED_LOGIC_VERSION
        && !skill
            .request
            .as_ref()
            .is_some_and(super::execution_service::request)
    {
        return if input.participants.is_empty() {
            Ok(())
        } else {
            Err(MissionError::InvalidArgument)
        };
    }
    let expected_partner = skill
        .request
        .as_ref()
        .and_then(|request| {
            super::execution_manipulation::partner(request)
                .map(|(robot, _)| robot)
                .or(match request.operation.as_ref() {
                    Some(demo::skill_request::Operation::BatteryExchange(b)) => {
                        Some(b.recipient_robot_id.as_slice())
                    }
                    _ => None,
                })
        })
        .or_else(|| {
            (input.execution_profile_version == super::execution_carrier::PROFILE
                && input.participants.len() == 2
                && matches!(
                    skill.request.as_ref().and_then(|r| r.operation.as_ref()),
                    Some(
                        demo::skill_request::Operation::Place(_)
                            | demo::skill_request::Operation::Pickup(_)
                            | demo::skill_request::Operation::LoadedTransport(_)
                    )
                ))
            .then(|| input.participants[1].robot_id.as_slice())
        });
    if input.participants.len() != if expected_partner.is_some() { 2 } else { 1 } {
        return Err(MissionError::InvalidArgument);
    }
    let primary = &input.participants[0];
    for (index, participant) in input.participants.iter().enumerate() {
        let robot = super::wire::id(&participant.robot_id)?;
        super::wire::id(&participant.actor_id)?;
        if participant.robot_revision == 0
            || participant.resource_fence == 0
            || participant.manifest_activation_generation == 0
            || participant.manifest_sha256.len() != 32
            || !input.resource_fences.iter().any(|r| {
                r.resource_name == format!("robot.{robot}") && r.fence == participant.resource_fence
            })
        {
            return Err(MissionError::InvalidArgument);
        }
        if index == 1 {
            super::wire::id(&participant.consent_event_id)?;
            if expected_partner.is_none_or(|robot| robot != participant.robot_id)
                || primary.robot_id == participant.robot_id
                || primary.actor_id == participant.actor_id
            {
                return Err(MissionError::InvalidArgument);
            }
        }
    }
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

#[cfg(test)]
mod resource_tests {
    use super::*;

    #[test]
    fn carrier_joint_solo_joint_keeps_exact_participants_and_legacy_full_reservations() {
        let primary = uuid::Uuid::now_v7();
        let peer = uuid::Uuid::now_v7();
        let mut held = vec![
            "asset.part".into(),
            "mechanism.C2.lift".into(),
            format!("robot.{primary}"),
            format!("robot.{peer}"),
            "task.parent".into(),
        ];
        held.sort();
        let participants = [primary, peer].map(|id| demo::SimulationParticipantAuthority {
            robot_id: id.as_bytes().to_vec(),
            ..Default::default()
        });
        for joint in [true, false, true] {
            let members = &participants[..if joint { 2 } else { 1 }];
            let projected =
                lease_resources(super::super::execution_carrier::PROFILE, &held, members).unwrap();
            assert_eq!(projected.contains(&format!("robot.{peer}")), joint);
            assert!(projected.contains(&format!("robot.{primary}")));
            assert!(projected.contains(&"mechanism.C2.lift".into()));
            assert_eq!(projected.len(), if joint { 5 } else { 4 });
            assert_eq!(
                lease_resources(super::super::execution_service::PROFILE, &held, members).unwrap(),
                held
            );
            assert!(retained_lease_resources(
                super::super::execution_carrier::PROFILE,
                &held,
                members,
                &held
            )
            .unwrap());
            if !joint {
                assert!(!retained_lease_resources(
                    super::super::execution_service::PROFILE,
                    &held,
                    members,
                    &projected
                )
                .unwrap());
            }
        }
    }
}
