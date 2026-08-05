//! Procedure execution adapters and canonical, Engram-owned run receipts.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use engram_decision::ExecutionReceipt;
use engram_skill::BoundProcedure;
use serde::{Deserialize, Serialize};

mod process;

pub use process::{
    ProcedureRunProgress, ProcessLifecycleEvent, ProcessRobot, ProcessRunCommand, ProcessRunPhase,
    ProcessRunReply, ProcessRunReport, ProcessRunRequest, ProcessRunSnapshot, ProcessRunTerminal,
    ProcessRuntimeCommand, ProcessStepCommand, RobotObservation, RobotRunEvent,
    PROCESS_PROTOCOL_VERSION,
};

pub const ADAPTER_ID: &str = "engram-sim/in-process";
pub const ADAPTER_VERSION: &str = "v0";

/// Compatibility status retained for accepted outcome consumers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProcedureRunStatus {
    Succeeded,
    Failed,
    Cancelled,
    OutcomeUnknown,
}

/// How an Engram-owned procedure run reached its terminal boundary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProcedureRunTermination {
    Completed,
    SafeStopped {
        cancellation_id: String,
        evidence_ref: String,
    },
}

/// What verified evidence establishes about the intended effect at termination.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProcedureEffectVerdict {
    Achieved,
    NotAchieved,
    Unknown,
}

/// Independent terminal facts for one immutable procedure run receipt.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProcedureRunConclusion {
    termination: ProcedureRunTermination,
    effect_verdict_at_termination: ProcedureEffectVerdict,
}

impl ProcedureRunConclusion {
    const fn completed(outcome_unknown: bool, effect_achieved: bool) -> Self {
        Self {
            termination: ProcedureRunTermination::Completed,
            effect_verdict_at_termination: classify_effect_verdict(
                outcome_unknown,
                effect_achieved,
            ),
        }
    }

    #[must_use]
    pub const fn termination(&self) -> &ProcedureRunTermination {
        &self.termination
    }

    #[must_use]
    pub const fn effect_verdict_at_termination(&self) -> ProcedureEffectVerdict {
        self.effect_verdict_at_termination
    }

    const fn status(&self) -> ProcedureRunStatus {
        match self.termination {
            ProcedureRunTermination::SafeStopped { .. } => ProcedureRunStatus::Cancelled,
            ProcedureRunTermination::Completed => match self.effect_verdict_at_termination {
                ProcedureEffectVerdict::Achieved => ProcedureRunStatus::Succeeded,
                ProcedureEffectVerdict::NotAchieved => ProcedureRunStatus::Failed,
                ProcedureEffectVerdict::Unknown => ProcedureRunStatus::OutcomeUnknown,
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProcedureRunEvent {
    Step {
        sequence: u32,
        slot: String,
        skill_id: String,
        skill_version: String,
        attempt: u32,
        succeeded: bool,
        observed_effects: Vec<String>,
        evidence_refs: Vec<String>,
        failure_code: Option<String>,
    },
    Recovery {
        sequence: u32,
        failure_code: String,
        actions: Vec<String>,
    },
    Checkpoint {
        sequence: u32,
        after_slot: String,
        expected_effect: String,
        passed: bool,
    },
    Postcondition {
        sequence: u32,
        expected_effect: String,
        passed: bool,
    },
    SafeStop {
        sequence: u32,
        cancellation_id: String,
        evidence_ref: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProcedureRunReceipt {
    decision_execution_id: String,
    procedure_id: String,
    procedure_version: String,
    source_procedure_hash: String,
    target_binding_hash: String,
    robot_id: String,
    robot_manifest_version: String,
    adapter_id: String,
    adapter_version: String,
    runtime_replayed: bool,
    runtime_started_at_unix_millis: Option<u64>,
    runtime_ended_at_unix_millis: Option<u64>,
    runtime_cursor: u64,
    trace: Vec<ProcedureRunEvent>,
    status: ProcedureRunStatus,
    conclusion: ProcedureRunConclusion,
    observed_effects: Vec<String>,
    evidence_refs: Vec<String>,
}

impl ProcedureRunReceipt {
    #[must_use]
    pub fn decision_execution_id(&self) -> &str {
        &self.decision_execution_id
    }

    #[must_use]
    pub fn procedure_id(&self) -> &str {
        &self.procedure_id
    }

    #[must_use]
    pub fn procedure_version(&self) -> &str {
        &self.procedure_version
    }

    #[must_use]
    pub fn source_procedure_hash(&self) -> &str {
        &self.source_procedure_hash
    }

    #[must_use]
    pub fn target_binding_hash(&self) -> &str {
        &self.target_binding_hash
    }

    #[must_use]
    pub fn robot_id(&self) -> &str {
        &self.robot_id
    }

    #[must_use]
    pub fn robot_manifest_version(&self) -> &str {
        &self.robot_manifest_version
    }

    #[must_use]
    pub fn adapter_id(&self) -> &str {
        &self.adapter_id
    }

    #[must_use]
    pub fn adapter_version(&self) -> &str {
        &self.adapter_version
    }

    #[must_use]
    pub const fn runtime_replayed(&self) -> bool {
        self.runtime_replayed
    }

    #[must_use]
    pub const fn runtime_started_at_unix_millis(&self) -> Option<u64> {
        self.runtime_started_at_unix_millis
    }

    #[must_use]
    pub const fn runtime_ended_at_unix_millis(&self) -> Option<u64> {
        self.runtime_ended_at_unix_millis
    }

    #[must_use]
    pub const fn runtime_cursor(&self) -> u64 {
        self.runtime_cursor
    }

    #[must_use]
    pub fn trace(&self) -> &[ProcedureRunEvent] {
        &self.trace
    }

    /// Returns the compatibility status derived from the terminal conclusion.
    #[must_use]
    pub const fn status(&self) -> ProcedureRunStatus {
        self.status
    }

    /// Returns the independently recorded termination and effect verdict.
    #[must_use]
    pub const fn conclusion(&self) -> &ProcedureRunConclusion {
        &self.conclusion
    }

    #[must_use]
    pub fn observed_effects(&self) -> &[String] {
        &self.observed_effects
    }

    #[must_use]
    pub fn evidence_refs(&self) -> &[String] {
        &self.evidence_refs
    }
}

#[derive(Clone, Copy)]
pub struct ExecuteAuthorized<'a> {
    pub idempotency_key: &'a str,
    pub execution: &'a ExecutionReceipt,
    pub procedure: &'a BoundProcedure,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExecutionError {
    InvalidConfiguration,
    RobotBindingMismatch {
        adapter_robot_id: String,
        adapter_manifest_version: String,
        bound_robot_id: String,
        bound_manifest_version: String,
    },
    ExecutionTargetMismatch,
    IdempotencyConflict {
        idempotency_key: String,
    },
    ExecutionPending {
        execution_id: String,
    },
    AdapterLaunchFailed,
    AdapterIoFailed,
    AdapterTimedOut {
        timeout_millis: u64,
    },
    AdapterExited,
    AdapterOutputTooLarge,
    MalformedAdapterReport,
    AdapterReportMismatch,
    InvalidAdapterTrace,
}

impl fmt::Display for ExecutionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration => {
                formatter.write_str("execution adapter configuration is invalid")
            }
            Self::RobotBindingMismatch { .. } => {
                formatter.write_str("bound procedure does not match simulator robot manifest")
            }
            Self::ExecutionTargetMismatch => formatter.write_str(
                "authorized execution target does not match bound procedure and adapter",
            ),
            Self::IdempotencyConflict { .. } => {
                formatter.write_str("idempotency key was reused for different execution input")
            }
            Self::ExecutionPending { .. } => {
                formatter.write_str("authorized execution is already pending robot-local outcome")
            }
            Self::AdapterLaunchFailed => {
                formatter.write_str("robot-local adapter failed to launch")
            }
            Self::AdapterIoFailed => formatter.write_str("robot-local adapter I/O failed"),
            Self::AdapterTimedOut { .. } => formatter.write_str("robot-local adapter timed out"),
            Self::AdapterExited => formatter.write_str("robot-local adapter exited unsuccessfully"),
            Self::AdapterOutputTooLarge => {
                formatter.write_str("robot-local adapter report exceeded its byte limit")
            }
            Self::MalformedAdapterReport => {
                formatter.write_str("robot-local adapter report is malformed")
            }
            Self::AdapterReportMismatch => {
                formatter.write_str("robot-local adapter report does not match the authorized run")
            }
            Self::InvalidAdapterTrace => {
                formatter.write_str("robot-local adapter trace is invalid")
            }
        }
    }
}

impl Error for ExecutionError {}

#[derive(Debug)]
pub struct SimRobot {
    robot_id: String,
    manifest_version: String,
    world_effects: Vec<String>,
    runs: BTreeMap<String, CachedRun>,
    fail_once: Option<FailOnce>,
}

#[derive(Debug)]
struct FailOnce {
    slot: String,
    failure_code: String,
    consumed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RunInput {
    decision_execution_id: String,
    decision_snapshot_hash: String,
    target_binding_hash: String,
    request_digest: Option<String>,
}

#[derive(Clone, Debug)]
struct CachedRun {
    input: RunInput,
    receipt: ProcedureRunReceipt,
}

#[derive(Debug)]
struct RunEvidence {
    trace: Vec<ProcedureRunEvent>,
    conclusion: ProcedureRunConclusion,
    observed_effects: Vec<String>,
    evidence_refs: Vec<String>,
}

const fn classify_effect_verdict(
    outcome_unknown: bool,
    effect_achieved: bool,
) -> ProcedureEffectVerdict {
    if outcome_unknown {
        ProcedureEffectVerdict::Unknown
    } else if effect_achieved {
        ProcedureEffectVerdict::Achieved
    } else {
        ProcedureEffectVerdict::NotAchieved
    }
}

impl SimRobot {
    /// Creates one deterministic simulator adapter instance for one manifest.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::InvalidConfiguration`] for empty or padded identity text.
    pub fn new(
        robot_id: impl Into<String>,
        manifest_version: impl Into<String>,
    ) -> Result<Self, ExecutionError> {
        let robot_id = robot_id.into();
        let manifest_version = manifest_version.into();
        if !is_exact_text(&robot_id) || !is_exact_text(&manifest_version) {
            return Err(ExecutionError::InvalidConfiguration);
        }
        Ok(Self {
            robot_id,
            manifest_version,
            world_effects: Vec::new(),
            runs: BTreeMap::new(),
            fail_once: None,
        })
    }

    /// Configures one deterministic injected failure for the first matching slot attempt.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::InvalidConfiguration`] for empty or padded text.
    pub fn with_fail_once(
        mut self,
        slot: impl Into<String>,
        failure_code: impl Into<String>,
    ) -> Result<Self, ExecutionError> {
        let slot = slot.into();
        let failure_code = failure_code.into();
        if !is_exact_text(&slot) || !is_exact_text(&failure_code) {
            return Err(ExecutionError::InvalidConfiguration);
        }
        self.fail_once = Some(FailOnce {
            slot,
            failure_code,
            consumed: false,
        });
        Ok(self)
    }

    #[must_use]
    pub fn world_effects(&self) -> &[String] {
        &self.world_effects
    }

    /// Executes an already-authorized bound procedure in deterministic binding order.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::InvalidConfiguration`] for an invalid idempotency key or
    /// [`ExecutionError::RobotBindingMismatch`] before mutation when the binding targets a
    /// different robot or manifest.
    pub fn execute_authorized(
        &mut self,
        request: ExecuteAuthorized<'_>,
    ) -> Result<ProcedureRunReceipt, ExecutionError> {
        if !is_exact_text(request.idempotency_key) {
            return Err(ExecutionError::InvalidConfiguration);
        }
        if request.procedure.robot_id() != self.robot_id
            || request.procedure.robot_manifest_version() != self.manifest_version
        {
            return Err(ExecutionError::RobotBindingMismatch {
                adapter_robot_id: self.robot_id.clone(),
                adapter_manifest_version: self.manifest_version.clone(),
                bound_robot_id: request.procedure.robot_id().to_owned(),
                bound_manifest_version: request.procedure.robot_manifest_version().to_owned(),
            });
        }
        let target_matches = request.execution.execution_target().is_some_and(|target| {
            target.procedure_id() == request.procedure.procedure_id()
                && target.procedure_version() == request.procedure.procedure_version()
                && target.source_procedure_hash() == request.procedure.source_procedure_hash()
                && target.binding_hash() == request.procedure.binding_hash()
                && target.robot_id() == request.procedure.robot_id()
                && target.robot_manifest_version() == request.procedure.robot_manifest_version()
                && target.adapter_id() == ADAPTER_ID
                && target.adapter_version() == ADAPTER_VERSION
        });
        if !target_matches {
            return Err(ExecutionError::ExecutionTargetMismatch);
        }

        let input = RunInput {
            decision_execution_id: request.execution.execution_id().as_str().to_owned(),
            decision_snapshot_hash: request.execution.input_snapshot_hash().to_owned(),
            target_binding_hash: request.procedure.binding_hash().to_owned(),
            request_digest: None,
        };
        if let Some(cached) = self.runs.get(request.idempotency_key) {
            return if cached.input == input {
                Ok(cached.receipt.clone())
            } else {
                Err(ExecutionError::IdempotencyConflict {
                    idempotency_key: request.idempotency_key.to_owned(),
                })
            };
        }

        let evidence = self.run_procedure(request.procedure);
        let status = evidence.conclusion.status();
        let receipt = ProcedureRunReceipt {
            decision_execution_id: request.execution.execution_id().as_str().to_owned(),
            procedure_id: request.procedure.procedure_id().to_owned(),
            procedure_version: request.procedure.procedure_version().to_owned(),
            source_procedure_hash: request.procedure.source_procedure_hash().to_owned(),
            target_binding_hash: request.procedure.binding_hash().to_owned(),
            robot_id: self.robot_id.clone(),
            robot_manifest_version: self.manifest_version.clone(),
            adapter_id: ADAPTER_ID.to_owned(),
            adapter_version: ADAPTER_VERSION.to_owned(),
            runtime_replayed: false,
            runtime_started_at_unix_millis: None,
            runtime_ended_at_unix_millis: None,
            runtime_cursor: 0,
            trace: evidence.trace,
            status,
            conclusion: evidence.conclusion,
            observed_effects: evidence.observed_effects,
            evidence_refs: evidence.evidence_refs,
        };
        self.runs.insert(
            request.idempotency_key.to_owned(),
            CachedRun {
                input,
                receipt: receipt.clone(),
            },
        );
        Ok(receipt)
    }

    fn run_procedure(&mut self, procedure: &BoundProcedure) -> RunEvidence {
        let mut trace = Vec::new();
        let mut observed_effects = Vec::new();
        let mut observed_set = BTreeSet::new();
        let mut all_checkpoints_passed = true;
        let mut run_completed = true;
        let mut sequence = 0_u32;
        for binding in procedure.bindings() {
            let injected_failure = self.fail_once.as_mut().and_then(|failure| {
                if !failure.consumed && failure.slot == binding.slot() {
                    failure.consumed = true;
                    Some(failure.failure_code.clone())
                } else {
                    None
                }
            });
            let attempt = if let Some(failure_code) = injected_failure {
                sequence += 1;
                trace.push(ProcedureRunEvent::Step {
                    sequence,
                    slot: binding.slot().to_owned(),
                    skill_id: binding.skill_id().to_owned(),
                    skill_version: binding.skill_version().to_owned(),
                    attempt: 1,
                    succeeded: false,
                    observed_effects: Vec::new(),
                    evidence_refs: Vec::new(),
                    failure_code: Some(failure_code.clone()),
                });
                let Some(actions) = procedure.failure_recovery().get(&failure_code) else {
                    run_completed = false;
                    break;
                };
                sequence += 1;
                trace.push(ProcedureRunEvent::Recovery {
                    sequence,
                    failure_code,
                    actions: actions.clone(),
                });
                if !recovery_retries(actions) {
                    run_completed = false;
                    break;
                }
                2
            } else {
                1
            };
            sequence += 1;
            let local_observations = self.observe_local_skill(binding.skill_id());
            for effect in &local_observations {
                record_effect(&mut self.world_effects, effect);
                if observed_set.insert(effect.clone()) {
                    observed_effects.push(effect.clone());
                }
            }
            let expected_effect_observed = local_observations
                .iter()
                .any(|effect| effect == binding.required_effect());
            trace.push(ProcedureRunEvent::Step {
                sequence,
                slot: binding.slot().to_owned(),
                skill_id: binding.skill_id().to_owned(),
                skill_version: binding.skill_version().to_owned(),
                attempt,
                succeeded: expected_effect_observed,
                observed_effects: local_observations,
                evidence_refs: Vec::new(),
                failure_code: (!expected_effect_observed)
                    .then(|| "expected_effect_not_observed".to_owned()),
            });
            if !expected_effect_observed {
                run_completed = false;
                break;
            }
            all_checkpoints_passed &= record_checkpoints(
                procedure,
                binding.slot(),
                &observed_set,
                &mut trace,
                &mut sequence,
            );
        }

        let goal = procedure.goal_expression();
        let postcondition_passed = observed_set.contains(&goal);
        sequence += 1;
        trace.push(ProcedureRunEvent::Postcondition {
            sequence,
            expected_effect: goal,
            passed: postcondition_passed,
        });
        RunEvidence {
            trace,
            conclusion: ProcedureRunConclusion::completed(
                false,
                run_completed && all_checkpoints_passed && postcondition_passed,
            ),
            observed_effects,
            evidence_refs: Vec::new(),
        }
    }

    fn observe_local_skill(&self, skill_id: &str) -> Vec<String> {
        let effect = match (
            self.robot_id.as_str(),
            self.manifest_version.as_str(),
            skill_id,
        ) {
            ("robot_a", "manifest-a3", "rgb_inspect")
            | ("robot_b", "manifest-b9", "depth_inspect") => "identity_verified($item)",
            ("robot_a", "manifest-a3", "parallel_jaw_grasp")
            | ("robot_b", "manifest-b9", "vacuum_pick") => "held($item)",
            ("robot_a", "manifest-a3", "differential_drive_nav")
            | ("robot_b", "manifest-b9", "omni_nav") => "robot_at($destination)",
            ("robot_a", "manifest-a3", "parallel_jaw_place")
            | ("robot_b", "manifest-b9", "vacuum_release") => "located_in($item,$destination)",
            _ => return Vec::new(),
        };
        vec![effect.to_owned()]
    }
}

fn is_exact_text(value: &str) -> bool {
    !value.is_empty() && value.trim() == value
}

fn recovery_retries(actions: &[String]) -> bool {
    matches!(
        actions.last().map(String::as_str),
        Some("alternative_grasp" | "choose_alternative_grasp")
    )
}

fn record_checkpoints(
    procedure: &BoundProcedure,
    after_slot: &str,
    observed_effects: &BTreeSet<String>,
    trace: &mut Vec<ProcedureRunEvent>,
    sequence: &mut u32,
) -> bool {
    let mut all_passed = true;
    for checkpoint in procedure
        .checkpoints()
        .iter()
        .filter(|checkpoint| checkpoint.after_slot == after_slot)
    {
        let passed = observed_effects.contains(&checkpoint.verify);
        all_passed &= passed;
        *sequence += 1;
        trace.push(ProcedureRunEvent::Checkpoint {
            sequence: *sequence,
            after_slot: checkpoint.after_slot.clone(),
            expected_effect: checkpoint.verify.clone(),
            passed,
        });
    }
    all_passed
}

fn record_effect(effects: &mut Vec<String>, effect: &str) {
    if !effects.iter().any(|candidate| candidate == effect) {
        effects.push(effect.to_owned());
    }
}
