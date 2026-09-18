//! Full-profile current actions and their exact verified predecessor witnesses.
//! Historical execution results remain available through the paginated result API.
use super::{demo, MissionError, PublicScope};
use engram_mission::stages::StageStatus;
use std::collections::BTreeSet;

pub(super) struct Selection {
    pub current: BTreeSet<String>,
    pub contexts: BTreeSet<String>,
}

pub(super) fn selection(
    view: &PublicScope,
    task: &str,
    profile: &demo::SimulationExecutionProfile,
) -> Result<Option<Selection>, MissionError> {
    if !super::super::execution_carrier::full_profile(&profile.schema_version) {
        return Ok(None);
    }
    let mut selected = Selection {
        current: BTreeSet::new(),
        contexts: BTreeSet::new(),
    };
    for binding in profile.skills.iter().filter(|b| b.task_name == task) {
        let Some(definition) = &binding.stage else {
            continue;
        };
        if view.worker_robot.is_some_and(|own| {
            binding.robot_id != own.as_bytes()
                && super::super::execution_cooperative::partner_robot(binding)
                    != Some(own.as_bytes().as_slice())
        }) {
            continue;
        }
        let stages = view
            .execution
            .stages
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let progress = stages.progress(task, &definition.stage_name)?;
        let predecessors_verified =
            definition
                .required_predecessors
                .iter()
                .try_fold(true, |ready, name| {
                    Ok::<_, MissionError>(
                        ready && stages.progress(task, name)?.status == StageStatus::Verified,
                    )
                })?;
        match progress.status {
            StageStatus::Running | StageStatus::Unknown => {
                if !predecessors_verified {
                    return Err(MissionError::InvalidStoredState);
                }
            }
            StageStatus::Ready if predecessors_verified => {}
            StageStatus::Verified if definition.completes_task => {
                selected.contexts.insert(definition.stage_name.clone());
                continue;
            }
            _ => continue,
        }
        selected.current.insert(definition.stage_name.clone());
        selected.contexts.insert(definition.stage_name.clone());
        selected
            .contexts
            .extend(definition.required_predecessors.iter().cloned());
    }
    Ok(Some(selected))
}
