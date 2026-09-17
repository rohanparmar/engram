//! Pure same-goal planning checks. The owner authenticates catalogue/nominal
//! bytes and atomically persists the returned value with its original receipt.
//! Acceptance grants no authority, reserves no resources and proves no Outcome.

use std::collections::{BTreeMap, BTreeSet};

use crate::{valid_id, valid_name, MissionError, MissionSnapshot, Scope};
use uuid::Uuid;

/// Operator-frozen, complete mapping from the admitted goal to stable tasks.
/// The digest is supplied by the owner after authenticating the original bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanCatalogue {
    pub catalogue_sha256: [u8; 32],
    pub goal_sha256: [u8; 32],
    pub design_sha256: [u8; 32],
    pub requirement_names: Vec<String>,
    pub tasks: Vec<PlanTaskDefinition>,
}

/// Requirements and stock allocation never come from a model proposal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanTaskDefinition {
    pub task_name: String,
    pub requirement_names: Vec<String>,
    pub required_predecessors: Vec<String>,
    pub stock_part_name: Option<String>,
}

/// Model-proposed order and worker preferences, with no feasibility assertion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanNode {
    pub task_name: String,
    pub depends_on: Vec<String>,
    pub preferred_worker_names: Vec<String>,
}

/// Zero denotes initial acceptance; revisions name the exact retained plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanProposal {
    pub expected_revision: u64,
    pub nodes: Vec<PlanNode>,
}

/// Current owner-resolved robot and immutable capability manifest identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerBinding {
    pub robot_id: Uuid,
    pub manifest_sha256: [u8; 32],
}

/// Trusted CAD/current-manifest results, never a model-supplied feasible flag.
/// Ordered combinations preserve cooperative grasp-to-worker assignments.
/// Stock names identify individual finite parts, not replenish-able quantities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NominalPlanInputs {
    pub inputs_sha256: [u8; 32],
    pub workers: BTreeMap<String, WorkerBinding>,
    pub stock_part_names: Vec<String>,
    pub qualified_worker_combinations: BTreeMap<String, Vec<Vec<String>>>,
}

/// Retained acceptance value. This is not an Event, lease or mutable state store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptedPlan {
    pub scope: Scope,
    pub catalogue: PlanCatalogue,
    pub revision: u64,
    pub nodes: BTreeMap<String, PlanNode>,
    pub nominal: NominalPlanInputs,
}

/// Validate a same-goal initial plan or revision without mutating the mission.
///
/// # Errors
/// Rejects malformed/incomplete proposals, scope or nominal binding mismatches,
/// stale revisions, or changes to already committed task definitions.
pub fn accept_plan(
    mission: &MissionSnapshot,
    catalogue: &PlanCatalogue,
    current: Option<&AcceptedPlan>,
    proposal: &PlanProposal,
    nominal: &NominalPlanInputs,
) -> Result<AcceptedPlan, MissionError> {
    validate_catalogue(mission, catalogue)?;
    if proposal.nodes.len() != catalogue.tasks.len() {
        return Err(MissionError::InvalidArgument);
    }
    let mut nodes = BTreeMap::new();
    for node in &proposal.nodes {
        let mut node = node.clone();
        node.depends_on.sort();
        if nodes.insert(node.task_name.clone(), node).is_some() {
            return Err(MissionError::InvalidArgument);
        }
    }
    validate_graph(catalogue, &nodes)?;
    validate_nominal(mission, catalogue, &nodes, nominal)?;
    let revision = current.map_or(0, |plan| plan.revision) + 1;
    Ok(AcceptedPlan {
        scope: mission.definition.scope.clone(),
        catalogue: catalogue.clone(),
        revision,
        nodes,
        nominal: nominal.clone(),
    })
}

fn validate_nominal(
    mission: &MissionSnapshot,
    catalogue: &PlanCatalogue,
    nodes: &BTreeMap<String, PlanNode>,
    nominal: &NominalPlanInputs,
) -> Result<(), MissionError> {
    if nominal.inputs_sha256 == [0; 32] || nominal.workers.is_empty() || nominal.workers.len() > 128
        || nominal.workers.iter().any(|(name, worker)| !valid_name(name) || !valid_id(worker.robot_id) || worker.manifest_sha256 == [0; 32])
        || nominal.workers.values().map(|worker| worker.robot_id).collect::<BTreeSet<_>>().len() != nominal.workers.len()
        || !unique_names(&nominal.stock_part_names, 128, valid_name)
        || nominal.qualified_worker_combinations.len() != nodes.len()
        || nominal.qualified_worker_combinations.values().map(Vec::len).sum::<usize>() > 1024
    {
        return Err(MissionError::InvalidArgument);
    }
    if nominal.workers.values().any(|worker| !mission.robots.contains_key(&worker.robot_id)) {
        return Err(MissionError::ScopeDenied);
    }
    let stock: Vec<_> = catalogue.tasks.iter().filter_map(|task| task.stock_part_name.as_ref()).collect();
    let stock_set: BTreeSet<_> = stock.iter().copied().collect();
    if stock_set.len() != stock.len() || stock_set != nominal.stock_part_names.iter().collect() {
        return Err(MissionError::InvalidArgument);
    }
    for (name, node) in nodes {
        let combinations = nominal.qualified_worker_combinations.get(name).ok_or(MissionError::InvalidArgument)?;
        if combinations.is_empty() || combinations.len() > 128
            || combinations.iter().collect::<BTreeSet<_>>().len() != combinations.len()
            || combinations.iter().any(|workers| workers.is_empty()
                || !unique_names(workers, 128, valid_name)
                || workers.iter().any(|worker| !nominal.workers.contains_key(worker)))
        {
            return Err(MissionError::InvalidArgument);
        }
        if !combinations.contains(&node.preferred_worker_names) {
            return Err(MissionError::AdmissionDenied);
        }
    }
    Ok(())
}

fn validate_graph(catalogue: &PlanCatalogue, nodes: &BTreeMap<String, PlanNode>) -> Result<(), MissionError> {
    if nodes.len() != catalogue.tasks.len()
        || catalogue.tasks.iter().any(|task| !nodes.contains_key(&task.task_name))
        || nodes.iter().any(|(name, node)| {
            name != &node.task_name
                || !unique_names(&node.depends_on, 127, valid_name)
                || node.depends_on.iter().any(|dependency| dependency == name || !nodes.contains_key(dependency))
        })
    {
        return Err(MissionError::InvalidArgument);
    }
    let mut ancestors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    while ancestors.len() < nodes.len() {
        let ready: Vec<_> = nodes.values().filter(|node| {
            !ancestors.contains_key(node.task_name.as_str())
                && node.depends_on.iter().all(|name| ancestors.contains_key(name.as_str()))
        }).collect();
        if ready.is_empty() {
            return Err(MissionError::InvalidArgument);
        }
        for node in ready {
            let mut predecessors = BTreeSet::new();
            for dependency in &node.depends_on {
                predecessors.insert(dependency.as_str());
                predecessors.extend(&ancestors[dependency.as_str()]);
            }
            ancestors.insert(&node.task_name, predecessors);
        }
    }
    if catalogue.tasks.iter().any(|task| task.required_predecessors.iter().any(|name| !ancestors[task.task_name.as_str()].contains(name.as_str()))) {
        return Err(MissionError::InvalidArgument);
    }
    Ok(())
}

fn unique_names(values: &[String], maximum: usize, valid: fn(&str) -> bool) -> bool {
    values.len() <= maximum
        && values.iter().all(|value| valid(value))
        && values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

fn valid_requirement(value: &str) -> bool {
    value.len() <= 128
        && (valid_name(value)
            || value.split_once(':').is_some_and(|(kind, name)| valid_name(kind) && valid_name(name)))
}

fn validate_catalogue(mission: &MissionSnapshot, catalogue: &PlanCatalogue) -> Result<(), MissionError> {
    if catalogue.goal_sha256 != mission.definition.goal_sha256
        || catalogue.design_sha256 != mission.definition.design_sha256
    {
        return Err(MissionError::ScopeDenied);
    }
    if catalogue.catalogue_sha256 == [0; 32]
        || catalogue.tasks.is_empty() || catalogue.tasks.len() > 128
        || catalogue.requirement_names.is_empty()
        || !unique_names(&catalogue.requirement_names, 1024, valid_requirement)
    {
        return Err(MissionError::InvalidArgument);
    }
    let task_names: BTreeSet<_> = catalogue.tasks.iter().map(|task| task.task_name.as_str()).collect();
    if task_names.len() != catalogue.tasks.len()
        || task_names != mission.tasks.keys().map(String::as_str).collect()
        || task_names != mission.definition.tasks.iter().map(|task| task.task_name.as_str()).collect()
    {
        return Err(MissionError::InvalidArgument);
    }
    let mut covered = BTreeSet::new();
    for task in &catalogue.tasks {
        if !valid_name(&task.task_name)
            || task.requirement_names.is_empty()
            || !unique_names(&task.requirement_names, 1024, valid_requirement)
            || !unique_names(&task.required_predecessors, 127, valid_name)
            || task.required_predecessors.iter().any(|name| name == &task.task_name || !task_names.contains(name.as_str()))
            || task.requirement_names.iter().any(|name| !covered.insert(name.as_str()))
        {
            return Err(MissionError::InvalidArgument);
        }
    }
    if covered != catalogue.requirement_names.iter().map(String::as_str).collect() {
        return Err(MissionError::InvalidArgument);
    }
    Ok(())
}
