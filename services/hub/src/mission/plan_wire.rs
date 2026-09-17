//! Separately pinned plan history admission; never widens mission-history v1.
use std::collections::BTreeSet;

use engram_core::demo::{self, mission_plan_history_event::Operation};
use engram_core::event::{EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError};
use engram_mission::valid_name;
use prost::Message;
use sha2::{Digest, Sha256};

pub(super) const EVENT_TYPE: &str = "engram.swarm.plan.changed";
pub(super) const TYPE_URL: &str = "type.googleapis.com/engram.demo.v1.MissionPlanHistoryEvent";
pub(super) const ANCILLARY_VERSION: &str = "swarm-plan-history-v2";
pub(super) const VERSION: &str = "swarm-plan-history-v1";

/// Bounded structural admission. Owner validation additionally binds the frozen
/// goal, current mission, trusted qualification and retained plan revisions.
#[must_use]
pub fn plan_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: EVENT_TYPE,
        payload_type_url: TYPE_URL,
        schema_version: VERSION,
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../../proto/compatibility/draft-baselines/0032-swarm-construction-plan.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!("plan-validator-manifest.json"))
            .into(),
        validator: validate_payload,
    }
}

/// Explicit ancillary-task catalogue registration; frozen v1 stays exact.
#[must_use]
pub fn ancillary_plan_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: EVENT_TYPE,
        payload_type_url: TYPE_URL,
        schema_version: ANCILLARY_VERSION,
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../../proto/compatibility/draft-baselines/0042-swarm-peer-context.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!(
            "plan-ancillary-validator-manifest.json"
        ))
        .into(),
        validator: |bytes, limits| validate_version(bytes, limits, ANCILLARY_VERSION),
    }
}

fn hash(value: &[u8]) -> bool {
    value.len() == 32 && value.iter().any(|byte| *byte != 0)
}

fn names(values: &[String], maximum: usize, requirements: bool) -> bool {
    values.len() <= maximum
        && values.iter().all(|value| {
            valid_name(value)
                || (requirements
                    && value.len() <= 128
                    && value
                        .split_once(':')
                        .is_some_and(|(a, b)| valid_name(a) && valid_name(b)))
        })
        && values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

fn catalogue_valid(value: &demo::ConstructionPlanCatalogue) -> bool {
    let mut preimage = value.clone();
    preimage.catalogue_sha256.clear();
    if !hash(&value.catalogue_sha256)
        || value.catalogue_sha256 != Sha256::digest(preimage.encode_to_vec()).as_slice()
        || !hash(&value.goal_sha256)
        || !hash(&value.design_sha256)
        || value.tasks.is_empty()
        || value.tasks.len() + value.ancillary_task_names.len() > 128
        || !names(&value.ancillary_task_names, 64, false)
        || value.requirement_names.is_empty()
        || !names(&value.requirement_names, 1024, true)
    {
        return false;
    }
    let tasks: BTreeSet<_> = value
        .tasks
        .iter()
        .map(|task| task.task_name.as_str())
        .collect();
    let all_tasks: BTreeSet<_> = tasks
        .iter()
        .copied()
        .chain(value.ancillary_task_names.iter().map(String::as_str))
        .collect();
    if value.ancillary_tasks.len() != value.ancillary_task_names.len()
        || value
            .ancillary_tasks
            .iter()
            .map(|t| t.task_name.as_str())
            .collect::<BTreeSet<_>>()
            != value
                .ancillary_task_names
                .iter()
                .map(String::as_str)
                .collect()
        || value.ancillary_tasks.iter().any(|t| {
            !names(&t.required_predecessors, 127, false)
                || t.required_predecessors
                    .iter()
                    .any(|n| n == &t.task_name || !all_tasks.contains(n.as_str()))
        })
    {
        return false;
    }
    let mut requirements = BTreeSet::new();
    let mut stock = BTreeSet::new();
    if tasks.len() != value.tasks.len()
        || value
            .ancillary_task_names
            .iter()
            .any(|name| tasks.contains(name.as_str()))
    {
        return false;
    }
    for task in &value.tasks {
        if !valid_name(&task.task_name)
            || task.requirement_names.is_empty()
            || !names(&task.requirement_names, 1024, true)
            || !names(&task.required_predecessors, 127, false)
            || task
                .required_predecessors
                .iter()
                .any(|name| name == &task.task_name || !all_tasks.contains(name.as_str()))
            || task
                .requirement_names
                .iter()
                .any(|name| !requirements.insert(name.as_str()))
            || (!task.stock_part_name.is_empty()
                && (!valid_name(&task.stock_part_name)
                    || !stock.insert(task.stock_part_name.as_str())))
        {
            return false;
        }
    }
    requirements == value.requirement_names.iter().map(String::as_str).collect()
        && acyclic(
            value
                .tasks
                .iter()
                .map(|task| {
                    (
                        task.task_name.as_str(),
                        task.required_predecessors.as_slice(),
                    )
                })
                .chain(value.ancillary_tasks.iter().map(|task| {
                    (
                        task.task_name.as_str(),
                        task.required_predecessors.as_slice(),
                    )
                })),
        )
}

fn nodes_valid(nodes: &[demo::ConstructionPlanNode]) -> bool {
    let tasks: BTreeSet<_> = nodes.iter().map(|node| node.task_name.as_str()).collect();
    if nodes.is_empty()
        || nodes.len() > 128
        || tasks.len() != nodes.len()
        || !nodes
            .windows(2)
            .all(|pair| pair[0].task_name < pair[1].task_name)
        || nodes.iter().any(|node| {
            !valid_name(&node.task_name)
                || !names(&node.depends_on, 127, false)
                || !node.depends_on.windows(2).all(|pair| pair[0] < pair[1])
                || node.preferred_worker_names.is_empty()
                || !names(&node.preferred_worker_names, 128, false)
                || node
                    .depends_on
                    .iter()
                    .any(|name| name == &node.task_name || !tasks.contains(name.as_str()))
        })
    {
        return false;
    }
    acyclic(
        nodes
            .iter()
            .map(|node| (node.task_name.as_str(), node.depends_on.as_slice())),
    )
}

fn acyclic<'a>(nodes: impl Iterator<Item = (&'a str, &'a [String])>) -> bool {
    let nodes: Vec<_> = nodes.collect();
    let mut visited = BTreeSet::new();
    while visited.len() < nodes.len() {
        let before = visited.len();
        for (name, dependencies) in &nodes {
            if dependencies
                .iter()
                .all(|name| visited.contains(name.as_str()))
            {
                visited.insert(*name);
            }
        }
        if before == visited.len() {
            return false;
        }
    }
    true
}

fn accepted_valid(value: &demo::ConstructionPlanAccepted) -> bool {
    let Some(nominal) = &value.nominal_inputs else {
        return false;
    };
    let mut preimage = nominal.clone();
    preimage.inputs_sha256.clear();
    let workers: BTreeSet<_> = nominal
        .workers
        .iter()
        .map(|worker| worker.worker_name.as_str())
        .collect();
    if !hash(&value.catalogue_sha256)
        || value.previous_revision.checked_add(1) != Some(value.revision)
        || !nodes_valid(&value.nodes)
        || !hash(&nominal.inputs_sha256)
        || nominal.inputs_sha256 != Sha256::digest(preimage.encode_to_vec()).as_slice()
        || nominal.workers.is_empty()
        || nominal.workers.len() > 128
        || !nominal
            .workers
            .windows(2)
            .all(|pair| pair[0].worker_name < pair[1].worker_name)
        || !nominal
            .task_qualifications
            .windows(2)
            .all(|pair| pair[0].task_name < pair[1].task_name)
        || workers.len() != nominal.workers.len()
        || nominal
            .workers
            .iter()
            .map(|worker| &worker.robot_id)
            .collect::<BTreeSet<_>>()
            .len()
            != workers.len()
        || nominal.workers.iter().any(|worker| {
            !valid_name(&worker.worker_name)
                || super::wire::id(&worker.robot_id).is_err()
                || !hash(&worker.manifest_sha256)
        })
        || !names(&nominal.stock_part_names, 128, false)
        || nominal.task_qualifications.len() != value.nodes.len()
        || nominal
            .task_qualifications
            .iter()
            .map(|task| &task.task_name)
            .collect::<BTreeSet<_>>()
            .len()
            != value.nodes.len()
        || nominal
            .task_qualifications
            .iter()
            .map(|task| task.allowed_combinations.len())
            .sum::<usize>()
            > 1024
    {
        return false;
    }
    for node in &value.nodes {
        let Some(task) = nominal
            .task_qualifications
            .iter()
            .find(|task| task.task_name == node.task_name)
        else {
            return false;
        };
        if task.allowed_combinations.is_empty()
            || task.allowed_combinations.len() > 128
            || task
                .allowed_combinations
                .iter()
                .map(|combination| &combination.worker_names)
                .collect::<BTreeSet<_>>()
                .len()
                != task.allowed_combinations.len()
            || task.allowed_combinations.iter().any(|combination| {
                combination.worker_names.is_empty()
                    || !names(&combination.worker_names, 128, false)
                    || combination
                        .worker_names
                        .iter()
                        .any(|name| !workers.contains(name.as_str()))
            })
            || !task
                .allowed_combinations
                .iter()
                .any(|combination| combination.worker_names == node.preferred_worker_names)
        {
            return false;
        }
    }
    true
}

fn validate_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_version(bytes, limits, VERSION)
}
fn validate_version(
    bytes: &[u8],
    limits: PayloadResourceLimits,
    version: &str,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_plan_history");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 5 {
        return Err(invalid());
    }
    let event = demo::MissionPlanHistoryEvent::decode(bytes)
        .map_err(|_| PayloadValidationError::Malformed)?;
    if event.encode_to_vec() != bytes
        || event.schema_version != version
        || (version == VERSION
            && matches!(&event.operation,Some(Operation::CatalogueFrozen(c)) if !c.ancillary_task_names.is_empty() || !c.ancillary_tasks.is_empty()))
        || (version == ANCILLARY_VERSION
            && !matches!(&event.operation,Some(Operation::CatalogueFrozen(c)) if !c.ancillary_task_names.is_empty()))
        || event.mission_sequence < 2
        || event.coordinator_generation == 0
        || !hash(&event.request_sha256)
        || !valid_name(&event.idempotency_key)
        || super::wire::id(&event.actor_id).is_err()
        || event
            .scope
            .as_ref()
            .is_none_or(|scope| super::wire::scope_from_proto(scope).is_err())
    {
        return Err(invalid());
    }
    let count = match event.operation.as_ref().ok_or_else(invalid)? {
        Operation::CatalogueFrozen(value) if catalogue_valid(value) => {
            2 + value.ancillary_task_names.len()
                + value.ancillary_tasks.len()
                + value
                    .ancillary_tasks
                    .iter()
                    .map(|t| t.required_predecessors.len())
                    .sum::<usize>()
                + value.requirement_names.len()
                + value.tasks.len()
                + value
                    .tasks
                    .iter()
                    .map(|task| task.requirement_names.len() + task.required_predecessors.len())
                    .sum::<usize>()
        }
        Operation::PlanAccepted(value) if accepted_valid(value) => {
            let nominal = value.nominal_inputs.as_ref().ok_or_else(invalid)?;
            3 + value.nodes.len()
                + value
                    .nodes
                    .iter()
                    .map(|node| node.depends_on.len() + node.preferred_worker_names.len())
                    .sum::<usize>()
                + nominal.workers.len()
                + nominal.stock_part_names.len()
                + nominal.task_qualifications.len()
                + nominal
                    .task_qualifications
                    .iter()
                    .map(|task| {
                        task.allowed_combinations.len()
                            + task
                                .allowed_combinations
                                .iter()
                                .map(|combination| combination.worker_names.len())
                                .sum::<usize>()
                    })
                    .sum::<usize>()
        }
        _ => return Err(invalid()),
    };
    if count > limits.max_collection_items {
        return Err(invalid());
    }
    Ok(())
}
