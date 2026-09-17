use engram_core::demo::{self, mission_history_event::Operation as Change};
use engram_core::event::{EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError};
use engram_mission::{
    valid_id, valid_name, AssignmentRequest, MissionDefinition, MissionError, MissionSnapshot,
    Scope, TaskDefinition,
};
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const EVENT_TYPE: &str = "engram.swarm.mission.changed";
pub const TYPE_URL: &str = "type.googleapis.com/engram.demo.v1.MissionHistoryEvent";
pub const VERSION: &str = "swarm-mission-history-v1";

/// Exact draft descriptor and bounded validator identity; no global registry widening.
#[must_use]
pub fn mission_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: EVENT_TYPE,
        payload_type_url: TYPE_URL,
        schema_version: VERSION,
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../../proto/compatibility/draft-baselines/0025-swarm-mission-presentation.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!("validator-manifest.json")).into(),
        validator: validate_payload,
    }
}

fn validate_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_mission_history");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 3 {
        return Err(invalid());
    }
    let event =
        demo::MissionHistoryEvent::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    if event.encode_to_vec() != bytes
        || event.schema_version != VERSION
        || event.mission_sequence == 0
        || event.coordinator_generation == 0
        || event.request_sha256.len() != 32
        || !valid_name(&event.idempotency_key)
        || id(&event.actor_id).is_err()
    {
        return Err(invalid());
    }
    let scope =
        scope_from_proto(event.scope.as_ref().ok_or_else(invalid)?).map_err(|_| invalid())?;
    let nodes = match event.operation.as_ref().ok_or_else(invalid)? {
        Change::Created(created) => {
            if event.mission_sequence != 1 || event.coordinator_generation != 1 {
                return Err(invalid());
            }
            let definition = definition_from_proto(&scope, created).map_err(|_| invalid())?;
            if event.actor_id != definition.operator_actor_id.as_bytes() {
                return Err(invalid());
            }
            2 + created.robot_ids.len()
                + created.tasks.len()
                + created
                    .tasks
                    .iter()
                    .map(|task| task.resources.len())
                    .sum::<usize>()
        }
        Change::Assigned(assigned) => {
            if !valid_name(&assigned.task_name)
                || id(&assigned.robot_id).is_err()
                || assigned.previous_task_revision == 0
                || assigned.previous_robot_revision == 0
                || assigned.assignment_fence == 0
                || assigned.resources.is_empty()
                || assigned.resources.len() > 64
                || assigned.resources.iter().any(|name| !valid_resource(name))
                || assigned.resources.windows(2).any(|pair| pair[0] >= pair[1])
            {
                return Err(invalid());
            }
            2 + assigned.resources.len()
        }
        Change::SupervisorReplaced(replaced) => {
            if id(&replaced.supervisor_actor_id).is_err()
                || replaced.previous_generation.checked_add(1) != Some(event.coordinator_generation)
            {
                return Err(invalid());
            }
            2
        }
    };
    if nodes > limits.max_collection_items {
        return Err(invalid());
    }
    Ok(())
}

fn valid_resource(name: &str) -> bool {
    name.strip_prefix("task.")
        .map_or_else(|| valid_name(name), valid_name)
}

pub(super) fn id(bytes: &[u8]) -> Result<Uuid, MissionError> {
    Uuid::from_slice(bytes)
        .ok()
        .filter(|value| valid_id(*value))
        .ok_or(MissionError::InvalidArgument)
}

pub(super) fn scope_from_proto(scope: &demo::Scope) -> Result<Scope, MissionError> {
    if !valid_name(&scope.purpose) {
        return Err(MissionError::InvalidArgument);
    }
    Ok(Scope {
        tenant_id: id(&scope.tenant_id)?,
        site_id: id(&scope.site_id)?,
        mission_id: id(&scope.mission_id)?,
        run_id: id(&scope.run_id)?,
        purpose: scope.purpose.clone(),
    })
}

pub(super) fn scope_proto(scope: &Scope) -> demo::Scope {
    demo::Scope {
        tenant_id: scope.tenant_id.as_bytes().to_vec(),
        site_id: scope.site_id.as_bytes().to_vec(),
        mission_id: scope.mission_id.as_bytes().to_vec(),
        run_id: scope.run_id.as_bytes().to_vec(),
        purpose: scope.purpose.clone(),
    }
}

pub(super) fn created_proto(definition: &MissionDefinition) -> demo::MissionCreated {
    demo::MissionCreated {
        goal_sha256: definition.goal_sha256.to_vec(),
        design_sha256: definition.design_sha256.to_vec(),
        scene_sha256: definition.scene_sha256.to_vec(),
        profile_sha256: definition.profile_sha256.to_vec(),
        operator_actor_id: definition.operator_actor_id.as_bytes().to_vec(),
        supervisor_actor_id: definition.supervisor_actor_id.as_bytes().to_vec(),
        tasks: definition
            .tasks
            .iter()
            .map(|task| demo::MissionTaskDefinition {
                task_name: task.task_name.clone(),
                resources: task.resources.clone(),
            })
            .collect(),
        robot_ids: definition
            .robot_ids
            .iter()
            .map(|id| id.as_bytes().to_vec())
            .collect(),
        evidence_class: "SIMULATED".into(),
    }
}

pub(super) fn definition_from_proto(
    scope: &Scope,
    created: &demo::MissionCreated,
) -> Result<MissionDefinition, MissionError> {
    let hash = |bytes: &[u8]| bytes.try_into().map_err(|_| MissionError::InvalidArgument);
    if created.evidence_class != "SIMULATED" {
        return Err(MissionError::InvalidArgument);
    }
    let definition = MissionDefinition {
        scope: scope.clone(),
        goal_sha256: hash(&created.goal_sha256)?,
        design_sha256: hash(&created.design_sha256)?,
        scene_sha256: hash(&created.scene_sha256)?,
        profile_sha256: hash(&created.profile_sha256)?,
        operator_actor_id: id(&created.operator_actor_id)?,
        supervisor_actor_id: id(&created.supervisor_actor_id)?,
        tasks: created
            .tasks
            .iter()
            .map(|task| TaskDefinition {
                task_name: task.task_name.clone(),
                resources: task.resources.clone(),
            })
            .collect(),
        robot_ids: created
            .robot_ids
            .iter()
            .map(|bytes| id(bytes))
            .collect::<Result<_, _>>()?,
    };
    MissionSnapshot::create(definition.clone())?;
    Ok(definition)
}

pub(super) fn assignment_request(
    intent: &demo::WorkerIntent,
) -> Result<AssignmentRequest, MissionError> {
    let Some(demo::worker_intent::Operation::Assignment(assignment)) = &intent.operation else {
        return Err(MissionError::InvalidArgument);
    };
    let robot_id = id(&assignment.robot_id)?;
    if intent.schema_version != "engram.swarm-demo/intent.v1"
        || id(&intent.mission_id).is_err()
        || !valid_name(&intent.idempotency_key)
        || !valid_name(&assignment.task_name)
        || intent.expected_revisions.len() != 2
    {
        return Err(MissionError::InvalidArgument);
    }
    let expected = |name: &str| {
        let matches: Vec<_> = intent
            .expected_revisions
            .iter()
            .filter(|revision| revision.aggregate == name)
            .collect();
        match matches.as_slice() {
            [revision] if revision.revision > 0 => Ok(revision.revision),
            _ => Err(MissionError::InvalidArgument),
        }
    };
    Ok(AssignmentRequest {
        task_name: assignment.task_name.clone(),
        robot_id,
        expected_task_revision: expected(&format!("task.{}", assignment.task_name))?,
        expected_robot_revision: expected(&format!("robot.{robot_id}"))?,
    })
}

pub(super) fn request_hash(operation: &str, parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0SWARM_MISSION_REQUEST\0V1\0");
    hash.update(operation.as_bytes());
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    hash.finalize().into()
}

pub(super) fn replay_event(
    state: &mut Option<MissionSnapshot>,
    event: &demo::MissionHistoryEvent,
) -> Result<(), MissionError> {
    let scope = scope_from_proto(
        event
            .scope
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?,
    )?;
    let Some(current) = state else {
        let Some(Change::Created(created)) = &event.operation else {
            return Err(MissionError::InvalidStoredState);
        };
        if event.mission_sequence != 1 || event.coordinator_generation != 1 {
            return Err(MissionError::InvalidStoredState);
        }
        *state = Some(MissionSnapshot::create(definition_from_proto(
            &scope, created,
        )?)?);
        return Ok(());
    };
    if scope != current.definition.scope
        || current.mission_sequence.checked_add(1) != Some(event.mission_sequence)
    {
        return Err(MissionError::InvalidStoredState);
    }
    match event
        .operation
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?
    {
        Change::Assigned(assigned) => {
            if id(&event.actor_id)? != current.supervisor_actor_id
                || event.coordinator_generation != current.coordinator_generation
            {
                return Err(MissionError::InvalidStoredState);
            }
            let result = current.assign(&AssignmentRequest {
                task_name: assigned.task_name.clone(),
                robot_id: id(&assigned.robot_id)?,
                expected_task_revision: assigned.previous_task_revision,
                expected_robot_revision: assigned.previous_robot_revision,
            })?;
            if result.assignment_fence != assigned.assignment_fence
                || result.resources != assigned.resources
            {
                return Err(MissionError::InvalidStoredState);
            }
        }
        Change::SupervisorReplaced(replaced) => {
            if id(&event.actor_id)? != current.definition.operator_actor_id {
                return Err(MissionError::InvalidStoredState);
            }
            current.replace_supervisor(
                replaced.previous_generation,
                id(&replaced.supervisor_actor_id)?,
            )?;
            if current.coordinator_generation != event.coordinator_generation {
                return Err(MissionError::InvalidStoredState);
            }
        }
        Change::Created(_) => return Err(MissionError::InvalidStoredState),
    }
    Ok(())
}

pub(super) fn payload(event: &demo::MissionHistoryEvent) -> super::EventPayload {
    super::EventPayload {
        event_type: EVENT_TYPE,
        type_url: TYPE_URL,
        schema_version: VERSION,
        bytes: event.encode_to_vec(),
    }
}
