//! Pure same-goal planning checks. The owner authenticates catalogue/nominal
//! bytes and atomically persists the returned value with its original receipt.
//! Acceptance grants no authority, reserves no resources and proves no Outcome.

use std::collections::{BTreeMap, BTreeSet};

use crate::{valid_id, valid_name, MissionError, MissionSnapshot, Scope, TaskStatus};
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
    pub ancillary_task_names: Vec<String>,
    pub ancillary_tasks: Vec<PlanAncillaryTaskDefinition>,
}

/// Operator-frozen support work has prerequisites but earns no goal credit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanAncillaryTaskDefinition {
    pub task_name: String,
    pub required_predecessors: Vec<String>,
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
    if let Some(plan) = current {
        plan.validate_retained(mission)?;
        if &plan.catalogue != catalogue {
            return Err(MissionError::ScopeDenied);
        }
    }
    validate_catalogue(mission, catalogue)?;
    if proposal.nodes.len() != catalogue.tasks.len() + catalogue.ancillary_task_names.len() {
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
    for (name, task) in &mission.tasks {
        if task.status == TaskStatus::Ready && task.robot_id.is_none() {
            continue;
        }
        let plan = current.ok_or(MissionError::ResourceBusy)?;
        let previous = &plan.nodes[name];
        if previous != &nodes[name]
            || previous
                .preferred_worker_names
                .iter()
                .any(|worker| plan.nominal.workers.get(worker) != nominal.workers.get(worker))
        {
            return Err(MissionError::ResourceBusy);
        }
    }
    let retained_revision = current.map_or(0, |plan| plan.revision);
    if proposal.expected_revision != retained_revision {
        return Err(MissionError::StaleRevision);
    }
    let revision = retained_revision
        .checked_add(1)
        .ok_or(MissionError::InvalidStoredState)?;
    Ok(AcceptedPlan {
        scope: mission.definition.scope.clone(),
        catalogue: catalogue.clone(),
        revision,
        nodes,
        nominal: nominal.clone(),
    })
}

impl AcceptedPlan {
    /// Only observed Verified ancestors satisfy prerequisites; acceptance itself
    /// never advances task state or proves completion.
    /// # Errors
    /// Rejects invalid retained state and unknown task names.
    pub fn prerequisites_satisfied(
        &self,
        mission: &MissionSnapshot,
        task_name: &str,
    ) -> Result<bool, MissionError> {
        self.validate_retained(mission)?;
        let node = self
            .nodes
            .get(task_name)
            .ok_or(MissionError::InvalidArgument)?;
        let mut pending: Vec<_> = node.depends_on.iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !seen.insert(name) {
                continue;
            }
            if mission.tasks[name].status != TaskStatus::Verified {
                return Ok(false);
            }
            pending.extend(&self.nodes[name].depends_on);
        }
        Ok(true)
    }

    /// Check a retained acceptance before replay or use with the current mission.
    /// # Errors
    /// Returns `InvalidStoredState` for scope, structure or binding corruption.
    pub fn validate_retained(&self, mission: &MissionSnapshot) -> Result<(), MissionError> {
        if self.scope != mission.definition.scope
            || self.revision == 0
            || self
                .nodes
                .values()
                .any(|node| !node.depends_on.windows(2).all(|pair| pair[0] < pair[1]))
        {
            return Err(MissionError::InvalidStoredState);
        }
        validate_catalogue(mission, &self.catalogue)
            .and_then(|()| validate_graph(&self.catalogue, &self.nodes))
            .and_then(|()| validate_nominal(mission, &self.catalogue, &self.nodes, &self.nominal))
            .map_err(|_| MissionError::InvalidStoredState)
    }
}

fn validate_nominal(
    mission: &MissionSnapshot,
    catalogue: &PlanCatalogue,
    nodes: &BTreeMap<String, PlanNode>,
    nominal: &NominalPlanInputs,
) -> Result<(), MissionError> {
    if nominal.inputs_sha256 == [0; 32]
        || nominal.workers.is_empty()
        || nominal.workers.len() > 128
        || nominal.workers.iter().any(|(name, worker)| {
            !valid_name(name) || !valid_id(worker.robot_id) || worker.manifest_sha256 == [0; 32]
        })
        || nominal
            .workers
            .values()
            .map(|worker| worker.robot_id)
            .collect::<BTreeSet<_>>()
            .len()
            != nominal.workers.len()
        || !unique_names(&nominal.stock_part_names, 128, valid_name)
        || nominal.qualified_worker_combinations.len() != nodes.len()
        || nominal
            .qualified_worker_combinations
            .values()
            .map(Vec::len)
            .sum::<usize>()
            > 1024
    {
        return Err(MissionError::InvalidArgument);
    }
    if nominal
        .workers
        .values()
        .any(|worker| !mission.robots.contains_key(&worker.robot_id))
    {
        return Err(MissionError::ScopeDenied);
    }
    let stock: Vec<_> = catalogue
        .tasks
        .iter()
        .filter_map(|task| task.stock_part_name.as_ref())
        .collect();
    let stock_set: BTreeSet<_> = stock.iter().copied().collect();
    if stock_set.len() != stock.len() || stock_set != nominal.stock_part_names.iter().collect() {
        return Err(MissionError::InvalidArgument);
    }
    for (name, node) in nodes {
        let combinations = nominal
            .qualified_worker_combinations
            .get(name)
            .ok_or(MissionError::InvalidArgument)?;
        if combinations.is_empty()
            || combinations.len() > 128
            || combinations.iter().collect::<BTreeSet<_>>().len() != combinations.len()
            || combinations.iter().any(|workers| {
                workers.is_empty()
                    || !unique_names(workers, 128, valid_name)
                    || workers
                        .iter()
                        .any(|worker| !nominal.workers.contains_key(worker))
            })
        {
            return Err(MissionError::InvalidArgument);
        }
        if !combinations.contains(&node.preferred_worker_names) {
            return Err(MissionError::AdmissionDenied);
        }
    }
    Ok(())
}

fn validate_graph(
    catalogue: &PlanCatalogue,
    nodes: &BTreeMap<String, PlanNode>,
) -> Result<(), MissionError> {
    if nodes.len() != catalogue.tasks.len() + catalogue.ancillary_task_names.len()
        || catalogue
            .tasks
            .iter()
            .any(|task| !nodes.contains_key(&task.task_name))
        || catalogue
            .ancillary_task_names
            .iter()
            .any(|name| !nodes.contains_key(name))
        || nodes.iter().any(|(name, node)| {
            name != &node.task_name
                || !unique_names(&node.depends_on, 127, valid_name)
                || node
                    .depends_on
                    .iter()
                    .any(|dependency| dependency == name || !nodes.contains_key(dependency))
        })
    {
        return Err(MissionError::InvalidArgument);
    }
    let mut ancestors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    while ancestors.len() < nodes.len() {
        let ready: Vec<_> = nodes
            .values()
            .filter(|node| {
                !ancestors.contains_key(node.task_name.as_str())
                    && node
                        .depends_on
                        .iter()
                        .all(|name| ancestors.contains_key(name.as_str()))
            })
            .collect();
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
    if catalogue.tasks.iter().any(|task| {
        task.required_predecessors
            .iter()
            .any(|name| !ancestors[task.task_name.as_str()].contains(name.as_str()))
    }) || catalogue.ancillary_tasks.iter().any(|task| {
        task.required_predecessors
            .iter()
            .any(|name| !ancestors[task.task_name.as_str()].contains(name.as_str()))
    }) {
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
            || value
                .split_once(':')
                .is_some_and(|(kind, name)| valid_name(kind) && valid_name(name)))
}

/// Validate the owner-authenticated immutable goal-to-task catalogue.
/// # Errors
/// Rejects mismatched goal/design scope and malformed or incomplete mappings.
pub fn validate_catalogue(
    mission: &MissionSnapshot,
    catalogue: &PlanCatalogue,
) -> Result<(), MissionError> {
    if catalogue.goal_sha256 != mission.definition.goal_sha256
        || catalogue.design_sha256 != mission.definition.design_sha256
    {
        return Err(MissionError::ScopeDenied);
    }
    if catalogue.catalogue_sha256 == [0; 32]
        || catalogue.tasks.is_empty()
        || catalogue.tasks.len() > 128
        || catalogue.tasks.len() + catalogue.ancillary_task_names.len() > 128
        || !unique_names(&catalogue.ancillary_task_names, 64, valid_name)
        || catalogue.ancillary_tasks.len() != catalogue.ancillary_task_names.len()
        || catalogue
            .ancillary_tasks
            .iter()
            .map(|task| &task.task_name)
            .collect::<BTreeSet<_>>()
            != catalogue
                .ancillary_task_names
                .iter()
                .collect::<BTreeSet<_>>()
        || catalogue.requirement_names.is_empty()
        || !unique_names(&catalogue.requirement_names, 1024, valid_requirement)
    {
        return Err(MissionError::InvalidArgument);
    }
    let task_names: BTreeSet<_> = catalogue
        .tasks
        .iter()
        .map(|task| task.task_name.as_str())
        .collect();
    let mut all_names = task_names.clone();
    if catalogue
        .ancillary_task_names
        .iter()
        .any(|name| !all_names.insert(name.as_str()))
    {
        return Err(MissionError::InvalidArgument);
    }
    if task_names.len() != catalogue.tasks.len()
        || all_names != mission.tasks.keys().map(String::as_str).collect()
        || all_names
            != mission
                .definition
                .tasks
                .iter()
                .map(|task| task.task_name.as_str())
                .collect()
    {
        return Err(MissionError::InvalidArgument);
    }
    let mut covered = BTreeSet::new();
    for task in &catalogue.tasks {
        if !valid_name(&task.task_name)
            || task.requirement_names.is_empty()
            || !unique_names(&task.requirement_names, 1024, valid_requirement)
            || !unique_names(&task.required_predecessors, 127, valid_name)
            || task
                .required_predecessors
                .iter()
                .any(|name| name == &task.task_name || !all_names.contains(name.as_str()))
            || task
                .requirement_names
                .iter()
                .any(|name| !covered.insert(name.as_str()))
        {
            return Err(MissionError::InvalidArgument);
        }
    }
    if covered
        != catalogue
            .requirement_names
            .iter()
            .map(String::as_str)
            .collect()
    {
        return Err(MissionError::InvalidArgument);
    }
    // The immutable minimum graph must itself admit a topological order.
    let mut required_nodes: BTreeMap<String, PlanNode> = catalogue
        .tasks
        .iter()
        .map(|task| {
            (
                task.task_name.clone(),
                PlanNode {
                    task_name: task.task_name.clone(),
                    depends_on: task.required_predecessors.clone(),
                    preferred_worker_names: Vec::new(),
                },
            )
        })
        .collect();
    required_nodes.extend(ancillary_nodes(catalogue, &all_names)?);
    validate_graph(catalogue, &required_nodes)
}

fn ancillary_nodes(
    catalogue: &PlanCatalogue,
    all_names: &BTreeSet<&str>,
) -> Result<BTreeMap<String, PlanNode>, MissionError> {
    let mut nodes = BTreeMap::new();
    for task in &catalogue.ancillary_tasks {
        if !unique_names(&task.required_predecessors, 127, valid_name)
            || task
                .required_predecessors
                .iter()
                .any(|name| name == &task.task_name || !all_names.contains(name.as_str()))
        {
            return Err(MissionError::InvalidArgument);
        }
        nodes.insert(
            task.task_name.clone(),
            PlanNode {
                task_name: task.task_name.clone(),
                depends_on: task.required_predecessors.clone(),
                preferred_worker_names: vec![],
            },
        );
    }
    Ok(nodes)
}
