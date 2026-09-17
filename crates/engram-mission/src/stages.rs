//! Deterministic stage progress rebuilt from admitted execution history.
//!
//! Frozen stage definitions are trusted operator input. This reducer authenticates
//! nothing, grants no dispatch authority, and never changes parent task status.
//! The owner must validate current scope/fences and signed evidence before use.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::{valid_id, valid_name, MissionError};

/// One immutable node in a parent's bounded construction procedure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageDefinition {
    pub task_name: String,
    pub stage_name: String,
    pub required_predecessors: Vec<String>,
    pub expected_predicate: String,
    pub completes_task: bool,
}

/// Ready means not yet begun; predecessor admission is checked separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageStatus {
    Ready,
    Running,
    Unknown,
    Verified,
}

/// Rebuildable progress, separate from parent task verification and custody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageProgress {
    pub execution_id: Option<Uuid>,
    pub status: StageStatus,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stage {
    definition: StageDefinition,
    progress: StageProgress,
}

/// Immutable definitions plus admitted history projection; no second authority store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageState {
    tasks: BTreeMap<String, BTreeMap<String, Stage>>,
}

fn terminal_predicate(predicate: &str) -> bool {
    matches!(
        predicate,
        "simulation.part-supported-released"
            | "simulation.part-cooperatively-supported-released"
            | "simulation.assembly-inspected"
    )
}

fn supported_predicate(predicate: &str) -> bool {
    terminal_predicate(predicate)
        || matches!(
            predicate,
            "simulation.at-zone-stopped"
                | "simulation.lift-at-detent-stopped"
                | "simulation.part-held-stopped"
                | "simulation.part-cooperatively-held-stopped"
                | "simulation.part-carried-stopped"
                | "simulation.part-cooperatively-carried-stopped"
        )
}

impl StageState {
    /// Freeze graphs for exactly the named staged parents (at most 32 nodes each).
    /// Every node must lead to its parent's unique supported terminal stage.
    ///
    /// # Errors
    /// Rejects invalid names, duplicates, unknown edges, cycles, unsupported
    /// predicates, incomplete parent coverage and nonterminal/disconnected graphs.
    pub fn create(
        parent_tasks: &[String],
        definitions: Vec<StageDefinition>,
    ) -> Result<Self, MissionError> {
        if parent_tasks.is_empty()
            || parent_tasks.len() > 128
            || parent_tasks.iter().any(|name| !valid_name(name))
            || parent_tasks.iter().collect::<BTreeSet<_>>().len() != parent_tasks.len()
            || definitions.is_empty()
            || definitions.len() > parent_tasks.len() * 32
        {
            return Err(MissionError::InvalidArgument);
        }
        let mut tasks: BTreeMap<String, BTreeMap<String, Stage>> = parent_tasks
            .iter()
            .map(|name| (name.clone(), BTreeMap::new()))
            .collect();
        for definition in definitions {
            let nodes = tasks
                .get_mut(&definition.task_name)
                .ok_or(MissionError::InvalidArgument)?;
            if !valid_name(&definition.stage_name)
                || !supported_predicate(&definition.expected_predicate)
                || (definition.completes_task
                    && !terminal_predicate(&definition.expected_predicate))
                || definition.required_predecessors.len() > 31
                || definition
                    .required_predecessors
                    .iter()
                    .any(|name| !valid_name(name) || name == &definition.stage_name)
                || definition
                    .required_predecessors
                    .iter()
                    .collect::<BTreeSet<_>>()
                    .len()
                    != definition.required_predecessors.len()
                || nodes.contains_key(&definition.stage_name)
                || nodes.len() >= 32
            {
                return Err(MissionError::InvalidArgument);
            }
            nodes.insert(
                definition.stage_name.clone(),
                Stage {
                    definition,
                    progress: StageProgress {
                        execution_id: None,
                        status: StageStatus::Ready,
                        revision: 1,
                    },
                },
            );
        }
        for nodes in tasks.values() {
            Self::validate_graph(nodes)?;
        }
        Ok(Self { tasks })
    }

    fn validate_graph(nodes: &BTreeMap<String, Stage>) -> Result<(), MissionError> {
        let terminals: Vec<_> = nodes
            .values()
            .filter(|s| s.definition.completes_task)
            .collect();
        if terminals.len() != 1
            || nodes.values().any(|s| {
                s.definition
                    .required_predecessors
                    .iter()
                    .any(|name| !nodes.contains_key(name))
            })
        {
            return Err(MissionError::InvalidArgument);
        }
        let mut ordered = BTreeSet::new();
        loop {
            let before = ordered.len();
            for (name, stage) in nodes {
                if stage
                    .definition
                    .required_predecessors
                    .iter()
                    .all(|p| ordered.contains(p))
                {
                    ordered.insert(name.clone());
                }
            }
            if ordered.len() == before {
                break;
            }
        }
        if ordered.len() != nodes.len() {
            return Err(MissionError::InvalidArgument);
        }
        let mut required = BTreeSet::new();
        let mut pending = vec![terminals[0].definition.stage_name.clone()];
        while let Some(name) = pending.pop() {
            if required.insert(name.clone()) {
                pending.extend(
                    nodes[&name]
                        .definition
                        .required_predecessors
                        .iter()
                        .cloned(),
                );
            }
        }
        if required.len() != nodes.len() {
            return Err(MissionError::InvalidArgument);
        }
        Ok(())
    }

    fn stage(&self, task: &str, stage: &str) -> Result<&Stage, MissionError> {
        self.tasks
            .get(task)
            .and_then(|nodes| nodes.get(stage))
            .ok_or(MissionError::ScopeDenied)
    }

    /// Read the frozen node; callers cannot mutate the admitted definition.
    /// # Errors
    /// Unknown parent or stage refuses.
    pub fn definition(&self, task: &str, stage: &str) -> Result<&StageDefinition, MissionError> {
        Ok(&self.stage(task, stage)?.definition)
    }

    /// Read projected progress without exposing mutation authority.
    /// # Errors
    /// Unknown parent or stage refuses.
    pub fn progress(&self, task: &str, stage: &str) -> Result<&StageProgress, MissionError> {
        Ok(&self.stage(task, stage)?.progress)
    }

    /// Admit one original execution only after every predecessor is verified.
    /// Exact original retries return retained progress without reopening a stage.
    /// # Errors
    /// Invalid/reused identity, unknown stage or unmet predecessor refuses.
    pub fn begin(
        &mut self,
        task: &str,
        stage: &str,
        execution: Uuid,
    ) -> Result<StageProgress, MissionError> {
        if !valid_id(execution) {
            return Err(MissionError::InvalidArgument);
        }
        let node = self.stage(task, stage)?;
        if let Some(original) = node.progress.execution_id {
            return if original == execution {
                Ok(node.progress.clone())
            } else {
                Err(MissionError::IdempotencyConflict)
            };
        }
        if self
            .tasks
            .values()
            .flat_map(BTreeMap::values)
            .any(|s| s.progress.execution_id == Some(execution))
        {
            return Err(MissionError::IdempotencyConflict);
        }
        if node
            .definition
            .required_predecessors
            .iter()
            .any(|name| self.tasks[task][name].progress.status != StageStatus::Verified)
        {
            return Err(MissionError::ResourceBusy);
        }
        let next = StageProgress {
            execution_id: Some(execution),
            status: StageStatus::Running,
            revision: node
                .progress
                .revision
                .checked_add(1)
                .ok_or(MissionError::InvalidStoredState)?,
        };
        self.tasks
            .get_mut(task)
            .and_then(|nodes| nodes.get_mut(stage))
            .ok_or(MissionError::InvalidStoredState)?
            .progress = next.clone();
        Ok(next)
    }

    /// Reduce an admitted result bound to the frozen expected predicate.
    /// UNKNOWN preserves identity and blocks successors; later evidence for the
    /// same execution may reconcile it. Verified results cannot be downgraded.
    /// The boolean return is parent completion, never dispatch authorization.
    /// # Errors
    /// Wrong execution/predicate, unbegun stage or a verified downgrade refuses.
    pub fn conclude(
        &mut self,
        task: &str,
        stage: &str,
        execution: Uuid,
        verified: bool,
        predicate: &str,
    ) -> Result<bool, MissionError> {
        let node = self.stage(task, stage)?;
        if node.progress.execution_id != Some(execution)
            || node.definition.expected_predicate != predicate
        {
            return Err(MissionError::AdmissionDenied);
        }
        let status = if verified {
            StageStatus::Verified
        } else {
            StageStatus::Unknown
        };
        if node.progress.status == StageStatus::Verified && !verified {
            return Err(MissionError::IdempotencyConflict);
        }
        if node.progress.status != status {
            let revision = node
                .progress
                .revision
                .checked_add(1)
                .ok_or(MissionError::InvalidStoredState)?;
            let progress = &mut self
                .tasks
                .get_mut(task)
                .and_then(|nodes| nodes.get_mut(stage))
                .ok_or(MissionError::InvalidStoredState)?
                .progress;
            progress.status = status;
            progress.revision = revision;
        }
        self.parent_complete(task)
    }

    /// Parent closure requires every frozen stage, including the final predicate.
    /// # Errors
    /// Unknown parent refuses rather than treating an empty graph as complete.
    pub fn parent_complete(&self, task: &str) -> Result<bool, MissionError> {
        let nodes = self.tasks.get(task).ok_or(MissionError::ScopeDenied)?;
        Ok(nodes
            .values()
            .all(|stage| stage.progress.status == StageStatus::Verified))
    }
}
