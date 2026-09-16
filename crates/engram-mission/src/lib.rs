//! Deterministic SIMULATED mission responsibility and reservation reduction.
//!
//! This module grants no actuator permission and asserts no custody or Outcome.
//! Authentication, source admission and atomic persistence belong to the Hub.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter};
use uuid::Uuid;

/// Immutable tenant/site/purpose and simulation run identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub tenant_id: Uuid,
    pub site_id: Uuid,
    pub mission_id: Uuid,
    pub run_id: Uuid,
    pub purpose: String,
}

/// Operator-frozen task definition. Capability qualification is a later slice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskDefinition {
    pub task_name: String,
    pub resources: Vec<String>,
}

/// Operator-frozen goal and initial task/robot roster, never model input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionDefinition {
    pub scope: Scope,
    pub goal_sha256: [u8; 32],
    pub design_sha256: [u8; 32],
    pub scene_sha256: [u8; 32],
    pub profile_sha256: [u8; 32],
    pub operator_actor_id: Uuid,
    pub supervisor_actor_id: Uuid,
    pub tasks: Vec<TaskDefinition>,
    pub robot_ids: Vec<Uuid>,
}

/// Narrow proposal with exact affected revisions; no actor, grant or verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssignmentRequest {
    pub task_name: String,
    pub robot_id: Uuid,
    pub expected_task_revision: u64,
    pub expected_robot_revision: u64,
}

/// Retained responsibility receipt. It is not an execution lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub task_name: String,
    pub robot_id: Uuid,
    pub task_revision: u64,
    pub robot_revision: u64,
    pub assignment_fence: u64,
    pub resources: Vec<String>,
}

/// Current task projection; absence of assignment is READY, presence RESERVED.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub revision: u64,
    pub assignment_fence: u64,
    pub robot_id: Option<Uuid>,
}

/// Resource fence and current task responsibility; no physical custody claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub fence: u64,
    pub owner: Option<String>,
}

/// Rebuildable current state. Its definition is an immutable admitted goal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshot {
    pub definition: MissionDefinition,
    pub coordinator_generation: u64,
    pub mission_sequence: u64,
    pub supervisor_actor_id: Uuid,
    pub tasks: BTreeMap<String, Task>,
    pub robots: BTreeMap<Uuid, u64>,
    pub resources: BTreeMap<String, Resource>,
}

/// Stable errors do not contain private request or database details.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionError {
    InvalidArgument,
    ScopeDenied,
    StaleGeneration,
    StaleRevision,
    ResourceBusy,
    IdempotencyConflict,
    AdmissionDenied,
    InvalidStoredState,
    Database,
}

impl Display for MissionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}
impl std::error::Error for MissionError {}

/// Bounded local name shared by task, resource and idempotency identifiers.
#[must_use]
pub fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// Public durable identifiers use raw RFC `UUIDv7` values.
#[must_use]
pub fn valid_id(value: Uuid) -> bool {
    value.get_version_num() == 7 && value.get_variant() == uuid::Variant::RFC4122
}

impl MissionSnapshot {
    /// Validate and reduce the immutable initial operator declaration.
    ///
    /// # Errors
    /// Rejects unsupported IDs, names, empty/oversized or ambiguous rosters.
    pub fn create(definition: MissionDefinition) -> Result<Self, MissionError> {
        let scope = &definition.scope;
        if ![
            scope.tenant_id,
            scope.site_id,
            scope.mission_id,
            scope.run_id,
            definition.operator_actor_id,
            definition.supervisor_actor_id,
        ]
        .into_iter()
        .all(valid_id)
            || !valid_name(&scope.purpose)
            || definition.tasks.is_empty()
            || definition.tasks.len() > 128
            || definition.robot_ids.is_empty()
            || definition.robot_ids.len() > 128
            || definition.operator_actor_id == definition.supervisor_actor_id
            || [
                definition.goal_sha256,
                definition.design_sha256,
                definition.scene_sha256,
                definition.profile_sha256,
            ]
            .contains(&[0; 32])
        {
            return Err(MissionError::InvalidArgument);
        }
        let mut tasks = BTreeMap::new();
        let mut resources = BTreeMap::new();
        let mut robots = BTreeMap::new();
        for task in &definition.tasks {
            if !valid_name(&task.task_name)
                || task.resources.len() > 62
                || task.resources.iter().any(|name| {
                    !valid_name(name) || name.starts_with("robot.") || name.starts_with("task.")
                })
                || task.resources.iter().collect::<BTreeSet<_>>().len() != task.resources.len()
                || tasks
                    .insert(
                        task.task_name.clone(),
                        Task {
                            revision: 1,
                            assignment_fence: 0,
                            robot_id: None,
                        },
                    )
                    .is_some()
            {
                return Err(MissionError::InvalidArgument);
            }
            for resource in task
                .resources
                .iter()
                .cloned()
                .chain([format!("task.{}", task.task_name)])
            {
                resources.insert(
                    resource,
                    Resource {
                        fence: 0,
                        owner: None,
                    },
                );
            }
        }
        for robot in &definition.robot_ids {
            if !valid_id(*robot) || robots.insert(*robot, 1).is_some() {
                return Err(MissionError::InvalidArgument);
            }
            resources.insert(
                format!("robot.{robot}"),
                Resource {
                    fence: 0,
                    owner: None,
                },
            );
        }
        if resources.len() > 1024 {
            return Err(MissionError::InvalidArgument);
        }
        Ok(Self {
            supervisor_actor_id: definition.supervisor_actor_id,
            definition,
            coordinator_generation: 1,
            mission_sequence: 1,
            tasks,
            robots,
            resources,
        })
    }

    /// Exact sorted lock set, computed solely from accepted task/robot setup.
    ///
    /// # Errors
    /// Unknown tasks or robots are denied without disclosing other scope.
    pub fn assignment_resources(
        &self,
        request: &AssignmentRequest,
    ) -> Result<Vec<String>, MissionError> {
        let task = self
            .definition
            .tasks
            .iter()
            .find(|task| task.task_name == request.task_name)
            .ok_or(MissionError::ScopeDenied)?;
        if !self.robots.contains_key(&request.robot_id) {
            return Err(MissionError::ScopeDenied);
        }
        let mut resources = task.resources.clone();
        resources.extend([
            format!("task.{}", task.task_name),
            format!("robot.{}", request.robot_id),
        ]);
        resources.sort();
        Ok(resources)
    }

    /// Reserve the whole lock set or leave the entire state unchanged.
    ///
    /// # Errors
    /// Rejects stale revisions, current owners and exhausted revision counters.
    pub fn assign(&mut self, request: &AssignmentRequest) -> Result<Assignment, MissionError> {
        let resources = self.assignment_resources(request)?;
        let task = self
            .tasks
            .get(&request.task_name)
            .ok_or(MissionError::InvalidStoredState)?;
        let robot_revision = self
            .robots
            .get(&request.robot_id)
            .ok_or(MissionError::InvalidStoredState)?;
        if task.revision != request.expected_task_revision
            || *robot_revision != request.expected_robot_revision
        {
            return Err(MissionError::StaleRevision);
        }
        if task.robot_id.is_some()
            || resources.iter().any(|name| {
                self.resources
                    .get(name)
                    .is_none_or(|resource| resource.owner.is_some())
            })
        {
            return Err(MissionError::ResourceBusy);
        }
        let next = |value: u64| value.checked_add(1).ok_or(MissionError::InvalidStoredState);
        let assignment = Assignment {
            task_name: request.task_name.clone(),
            robot_id: request.robot_id,
            task_revision: next(task.revision)?,
            robot_revision: next(*robot_revision)?,
            assignment_fence: next(task.assignment_fence)?,
            resources,
        };
        if assignment
            .resources
            .iter()
            .any(|name| self.resources[name].fence == u64::MAX)
        {
            return Err(MissionError::InvalidStoredState);
        }
        let sequence = next(self.mission_sequence)?;
        self.tasks.insert(
            request.task_name.clone(),
            Task {
                revision: assignment.task_revision,
                assignment_fence: assignment.assignment_fence,
                robot_id: Some(request.robot_id),
            },
        );
        self.robots
            .insert(request.robot_id, assignment.robot_revision);
        for name in &assignment.resources {
            let resource = self
                .resources
                .get_mut(name)
                .ok_or(MissionError::InvalidStoredState)?;
            resource.fence += 1;
            resource.owner = Some(request.task_name.clone());
        }
        self.mission_sequence = sequence;
        Ok(assignment)
    }

    /// Fence all earlier coordinator sessions without changing task effects.
    ///
    /// # Errors
    /// Rejects stale generations or invalid replacement actor identity.
    pub fn replace_supervisor(&mut self, expected: u64, actor: Uuid) -> Result<(), MissionError> {
        if expected != self.coordinator_generation {
            return Err(MissionError::StaleGeneration);
        }
        if !valid_id(actor) || actor == self.definition.operator_actor_id {
            return Err(MissionError::InvalidArgument);
        }
        let sequence = self
            .mission_sequence
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?;
        self.coordinator_generation = expected
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?;
        self.supervisor_actor_id = actor;
        self.mission_sequence = sequence;
        Ok(())
    }
}
