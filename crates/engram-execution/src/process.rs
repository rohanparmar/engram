use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::time;

use super::{
    is_exact_text, record_checkpoints, record_effect, recovery_retries, ExecuteAuthorized,
    ExecutionError, ProcedureEffectVerdict, ProcedureRunConclusion, ProcedureRunEvent,
    ProcedureRunReceipt, ProcedureRunStatus, ProcedureRunTermination, RunEvidence, RunInput,
};

pub const PROCESS_PROTOCOL_VERSION: &str = "engram.execution.process.v4";
const PROCESS_REQUEST_DIGEST_DOMAIN: &[u8] = b"engram.execution.process.request.v4\0";
const PROCESS_JOURNAL_PATH_ENV: &str = "ENGRAM_PROCESS_ADAPTER_JOURNAL_PATH";
const PROCESS_RECONCILE_ONLY_ENV: &str = "ENGRAM_PROCESS_ADAPTER_RECONCILE_ONLY";

const MAX_COMMAND_BYTES: usize = 1_048_576;
const MAX_REPORT_BYTES: usize = 1_048_576;
const MAX_REPORT_EVENTS: usize = 256;
const MAX_OBSERVATIONS_PER_STEP: usize = 64;
const MAX_TEXT_BYTES: usize = 4_096;
const MAX_TIMEOUT_MILLIS: u128 = 300_000;

#[derive(Clone, Copy)]
pub enum ProcessRunCommand<'a> {
    /// Starts work only when the caller has just accepted the corresponding central reservation.
    Start {
        request: ExecuteAuthorized<'a>,
        after_sequence: u64,
    },
    Observe {
        request: ExecuteAuthorized<'a>,
        after_sequence: u64,
    },
    RequestCancel {
        request: ExecuteAuthorized<'a>,
        cancellation_id: &'a str,
        reason: &'a str,
        after_sequence: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessRunPhase {
    StartUnconfirmed,
    Running,
    StopRequested,
    Terminal(ProcedureRunStatus),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcedureRunProgress {
    version: u64,
    trace: Vec<ProcedureRunEvent>,
}

impl ProcedureRunProgress {
    #[must_use]
    pub const fn version(&self) -> u64 {
        self.version
    }

    #[must_use]
    pub fn trace(&self) -> &[ProcedureRunEvent] {
        &self.trace
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessRunSnapshot {
    phase: ProcessRunPhase,
    cursor: u64,
    events: Vec<ProcessLifecycleEvent>,
    lifecycle_history: Vec<ProcessLifecycleEvent>,
    progress: Option<ProcedureRunProgress>,
    receipt: Option<ProcedureRunReceipt>,
}

impl ProcessRunSnapshot {
    #[must_use]
    pub const fn phase(&self) -> ProcessRunPhase {
        self.phase
    }

    #[must_use]
    pub const fn cursor(&self) -> u64 {
        self.cursor
    }

    #[must_use]
    pub fn events(&self) -> &[ProcessLifecycleEvent] {
        &self.events
    }

    #[must_use]
    pub fn lifecycle_history(&self) -> &[ProcessLifecycleEvent] {
        &self.lifecycle_history
    }

    #[must_use]
    pub const fn progress(&self) -> Option<&ProcedureRunProgress> {
        self.progress.as_ref()
    }

    #[must_use]
    pub const fn receipt(&self) -> Option<&ProcedureRunReceipt> {
        self.receipt.as_ref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum ProcessRuntimeCommand {
    Start,
    Observe,
    RequestCancel {
        cancellation_id: String,
        reason: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum ProcessLifecycleEvent {
    Started {
        sequence: u64,
        timestamp_unix_millis: u64,
    },
    StopRequested {
        sequence: u64,
        timestamp_unix_millis: u64,
        cancellation_id: String,
        reason: String,
    },
    Completed {
        sequence: u64,
        timestamp_unix_millis: u64,
    },
    SafeStopped {
        sequence: u64,
        timestamp_unix_millis: u64,
        cancellation_id: String,
        evidence_ref: String,
    },
}

impl ProcessLifecycleEvent {
    const fn sequence(&self) -> u64 {
        match self {
            Self::Started { sequence, .. }
            | Self::StopRequested { sequence, .. }
            | Self::Completed { sequence, .. }
            | Self::SafeStopped { sequence, .. } => *sequence,
        }
    }

    const fn timestamp_unix_millis(&self) -> u64 {
        match self {
            Self::Started {
                timestamp_unix_millis,
                ..
            }
            | Self::StopRequested {
                timestamp_unix_millis,
                ..
            }
            | Self::Completed {
                timestamp_unix_millis,
                ..
            }
            | Self::SafeStopped {
                timestamp_unix_millis,
                ..
            } => *timestamp_unix_millis,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum ProcessRunTerminal {
    Completed,
    Cancelled {
        cancellation_id: String,
        safe_stop_evidence_ref: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessStepCommand {
    pub slot: String,
    pub skill_id: String,
    pub skill_version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RobotObservation {
    pub schema: String,
    pub value: String,
    pub evidence_ref: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessRunRequest {
    pub protocol_version: String,
    pub request_digest: String,
    pub idempotency_key: String,
    pub decision_execution_id: String,
    pub decision_snapshot_hash: String,
    pub procedure_id: String,
    pub procedure_version: String,
    pub source_procedure_hash: String,
    pub target_binding_hash: String,
    pub robot_id: String,
    pub robot_manifest_version: String,
    pub adapter_id: String,
    pub adapter_version: String,
    pub target_document: String,
    pub steps: Vec<ProcessStepCommand>,
    pub failure_recovery: BTreeMap<String, Vec<String>>,
    pub command: ProcessRuntimeCommand,
    pub after_sequence: u64,
}

impl ProcessRunRequest {
    /// Seals this private process request with its canonical domain-separated digest.
    ///
    /// # Errors
    ///
    /// Returns a serialization error if the request cannot be encoded.
    pub fn seal_request_digest(&mut self) -> Result<(), serde_json::Error> {
        self.request_digest = self.canonical_request_digest()?;
        Ok(())
    }

    #[must_use]
    pub fn request_digest_is_valid(&self) -> bool {
        self.canonical_request_digest()
            .is_ok_and(|expected| expected == self.request_digest)
    }

    fn canonical_request_digest(&self) -> Result<String, serde_json::Error> {
        let mut canonical = self.clone();
        canonical.request_digest.clear();
        canonical.command = ProcessRuntimeCommand::Start;
        canonical.after_sequence = 0;
        let wire = serde_json::to_vec(&canonical)?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(PROCESS_REQUEST_DIGEST_DOMAIN);
        hasher.update(&wire);
        Ok(hasher.finalize().to_hex().to_string())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessRunReport {
    pub protocol_version: String,
    pub idempotency_key: String,
    pub decision_execution_id: String,
    pub decision_snapshot_hash: String,
    pub procedure_id: String,
    pub procedure_version: String,
    pub source_procedure_hash: String,
    pub target_binding_hash: String,
    pub robot_id: String,
    pub robot_manifest_version: String,
    pub adapter_id: String,
    pub adapter_version: String,
    pub terminal: ProcessRunTerminal,
    pub events: Vec<RobotRunEvent>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum ProcessRunReply {
    Terminal {
        report: Box<ProcessRunReport>,
        replayed: bool,
        started_at_unix_millis: u64,
        ended_at_unix_millis: u64,
        cursor: u64,
        lifecycle_events: Vec<ProcessLifecycleEvent>,
        lifecycle_history: Vec<ProcessLifecycleEvent>,
    },
    Active {
        execution_id: String,
        stop_requested: bool,
        progress_version: u64,
        progress_events: Vec<RobotRunEvent>,
        cursor: u64,
        lifecycle_events: Vec<ProcessLifecycleEvent>,
        lifecycle_history: Vec<ProcessLifecycleEvent>,
    },
    Absent {
        execution_id: String,
        cursor: u64,
        lifecycle_events: Vec<ProcessLifecycleEvent>,
        lifecycle_history: Vec<ProcessLifecycleEvent>,
    },
    Conflict {
        idempotency_key: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum RobotRunEvent {
    Step {
        slot: String,
        skill_id: String,
        skill_version: String,
        attempt: u32,
        observations: Vec<RobotObservation>,
        failure_code: Option<String>,
    },
    Recovery {
        failure_code: String,
        actions: Vec<String>,
    },
}

#[derive(Debug)]
pub struct ProcessRobot {
    robot_id: String,
    manifest_version: String,
    adapter_id: String,
    adapter_version: String,
    program: PathBuf,
    journal_path: Option<PathBuf>,
    timeout: Duration,
    timeout_millis: u64,
    runs: BTreeMap<String, ProcessCachedRun>,
    observed_progress: BTreeMap<String, ObservedProgress>,
}

struct ProcessCompletion {
    report: ProcessRunReport,
    replayed: bool,
    started_at_unix_millis: u64,
    ended_at_unix_millis: u64,
    cursor: u64,
    lifecycle_events: Vec<ProcessLifecycleEvent>,
    lifecycle_history: Vec<ProcessLifecycleEvent>,
}

#[derive(Debug)]
struct ProcessCachedRun {
    input: RunInput,
    receipt: ProcedureRunReceipt,
    cursor: u64,
    lifecycle_events: Vec<ProcessLifecycleEvent>,
}

#[derive(Debug)]
struct ObservedProgress {
    raw_events: Vec<RobotRunEvent>,
    progress: ProcedureRunProgress,
}

enum ProcessReplyState {
    Terminal(Box<ProcessCompletion>),
    Active {
        stop_requested: bool,
        raw_progress_events: Vec<RobotRunEvent>,
        progress: ProcedureRunProgress,
        cursor: u64,
        lifecycle_events: Vec<ProcessLifecycleEvent>,
        lifecycle_history: Vec<ProcessLifecycleEvent>,
    },
    Absent,
}

struct PreparedRun<'a> {
    request: ExecuteAuthorized<'a>,
    command: ProcessRunRequest,
    input: RunInput,
}

impl ProcessRobot {
    /// Configures one trusted robot-local executable without invoking a shell.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::InvalidConfiguration`] unless all identities are exact,
    /// the executable path is absolute, and the deadline is between 1 ms and 5 minutes.
    pub fn new(
        robot_id: impl Into<String>,
        manifest_version: impl Into<String>,
        adapter_id: impl Into<String>,
        adapter_version: impl Into<String>,
        program: impl AsRef<Path>,
        timeout: Duration,
    ) -> Result<Self, ExecutionError> {
        let robot_id = robot_id.into();
        let manifest_version = manifest_version.into();
        let adapter_id = adapter_id.into();
        let adapter_version = adapter_version.into();
        let timeout_millis = timeout.as_millis();
        if !valid_identity(&robot_id)
            || !valid_identity(&manifest_version)
            || !valid_identity(&adapter_id)
            || !valid_identity(&adapter_version)
            || !program.as_ref().is_absolute()
            || timeout_millis == 0
            || timeout_millis > MAX_TIMEOUT_MILLIS
        {
            return Err(ExecutionError::InvalidConfiguration);
        }
        Ok(Self {
            robot_id,
            manifest_version,
            adapter_id,
            adapter_version,
            program: program.as_ref().to_path_buf(),
            journal_path: None,
            timeout,
            timeout_millis: u64::try_from(timeout_millis)
                .map_err(|_| ExecutionError::InvalidConfiguration)?,
            runs: BTreeMap::new(),
            observed_progress: BTreeMap::new(),
        })
    }

    /// Configures the absolute robot-local `SQLite` journal passed only to the child process.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::InvalidConfiguration`] unless `journal_path` is absolute.
    pub fn with_journal_path(
        mut self,
        journal_path: impl AsRef<Path>,
    ) -> Result<Self, ExecutionError> {
        if !journal_path.as_ref().is_absolute() {
            return Err(ExecutionError::InvalidConfiguration);
        }
        self.journal_path = Some(journal_path.as_ref().to_path_buf());
        Ok(self)
    }

    #[must_use]
    pub fn adapter_id(&self) -> &str {
        &self.adapter_id
    }

    #[must_use]
    pub fn adapter_version(&self) -> &str {
        &self.adapter_version
    }

    /// Dispatches one already-authorized bound procedure to the configured process.
    ///
    /// The process can report robot-local attempts, recovery actions, and raw observations. Engram
    /// applies the closed software-fixture mapping and alone constructs checkpoints, status, and
    /// the canonical run receipt.
    ///
    /// # Errors
    ///
    /// Returns an [`ExecutionError`] before launch for target or idempotency conflicts, or after
    /// launch when the process fails, times out, or returns an invalid report.
    pub async fn execute_authorized(
        &mut self,
        request: ExecuteAuthorized<'_>,
    ) -> Result<ProcedureRunReceipt, ExecutionError> {
        let execution_id = request.execution.execution_id().as_str().to_owned();
        self.apply_authorized(ProcessRunCommand::Start {
            request,
            after_sequence: 0,
        })
        .await?
        .receipt
        .ok_or(ExecutionError::ExecutionPending { execution_id })
    }

    /// Retrieves an already-reserved robot-local run without permitting a new start.
    ///
    /// # Errors
    ///
    /// Returns [`ExecutionError::ExecutionPending`] when no matching robot-local reservation or
    /// terminal report exists. Target, identity, and report failures remain fail-closed.
    pub async fn reconcile_authorized(
        &mut self,
        request: ExecuteAuthorized<'_>,
    ) -> Result<ProcedureRunReceipt, ExecutionError> {
        let execution_id = request.execution.execution_id().as_str().to_owned();
        self.apply_authorized(ProcessRunCommand::Observe {
            request,
            after_sequence: 0,
        })
        .await?
        .receipt
        .ok_or(ExecutionError::ExecutionPending { execution_id })
    }

    /// Applies one authorized private-fixture lifecycle command.
    ///
    /// Only [`ProcessRunCommand::Start`] permits the robot-local fixture to create work.
    /// Observe and cancellation are get-only with respect to the run reservation.
    ///
    /// # Errors
    ///
    /// Returns an [`ExecutionError`] when the command, target, cursor suffix, runtime identity,
    /// or terminal evidence fails closed validation.
    pub async fn apply_authorized(
        &mut self,
        operation: ProcessRunCommand<'_>,
    ) -> Result<ProcessRunSnapshot, ExecutionError> {
        let prepared = self.prepare_run(operation)?;
        if let Some(snapshot) = self.in_memory_snapshot(&prepared)? {
            return Ok(snapshot);
        }
        let wire = serde_json::to_vec(&prepared.command)
            .map_err(|_| ExecutionError::InvalidConfiguration)?;
        if wire.len() > MAX_COMMAND_BYTES {
            return Err(ExecutionError::InvalidConfiguration);
        }
        let reply = self.run_process(&wire, &prepared.command.command).await?;
        match Self::interpret_reply(&prepared.command, prepared.request.procedure, reply)? {
            ProcessReplyState::Terminal(completion) => {
                self.terminal_snapshot(prepared, *completion)
            }
            ProcessReplyState::Active { .. } if self.journal_path.is_none() => {
                Err(ExecutionError::InvalidConfiguration)
            }
            state => self.nonterminal_snapshot(&prepared, state),
        }
    }

    fn prepare_run<'a>(
        &self,
        operation: ProcessRunCommand<'a>,
    ) -> Result<PreparedRun<'a>, ExecutionError> {
        let (request, runtime_command, after_sequence) = match operation {
            ProcessRunCommand::Start {
                request,
                after_sequence,
            } => (request, ProcessRuntimeCommand::Start, after_sequence),
            ProcessRunCommand::Observe {
                request,
                after_sequence,
            } => (request, ProcessRuntimeCommand::Observe, after_sequence),
            ProcessRunCommand::RequestCancel {
                request,
                cancellation_id,
                reason,
                after_sequence,
            } => {
                if !valid_cancellation_id(cancellation_id) || !valid_identity(reason) {
                    return Err(ExecutionError::InvalidConfiguration);
                }
                (
                    request,
                    ProcessRuntimeCommand::RequestCancel {
                        cancellation_id: cancellation_id.to_owned(),
                        reason: reason.to_owned(),
                    },
                    after_sequence,
                )
            }
        };
        if !valid_idempotency_key(request.idempotency_key) {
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
        if !self.target_matches(request) {
            return Err(ExecutionError::ExecutionTargetMismatch);
        }

        let mut command = self.command(request)?;
        command.command = runtime_command;
        command.after_sequence = after_sequence;
        let input = RunInput {
            decision_execution_id: request.execution.execution_id().as_str().to_owned(),
            decision_snapshot_hash: request.execution.input_snapshot_hash().to_owned(),
            target_binding_hash: request.procedure.binding_hash().to_owned(),
            request_digest: Some(command.request_digest.clone()),
        };
        Ok(PreparedRun {
            request,
            command,
            input,
        })
    }

    fn in_memory_snapshot(
        &self,
        prepared: &PreparedRun<'_>,
    ) -> Result<Option<ProcessRunSnapshot>, ExecutionError> {
        if self.journal_path.is_some() {
            return Ok(None);
        }
        if let Some(cached) = self.runs.get(prepared.request.idempotency_key) {
            if cached.input != prepared.input {
                return Err(ExecutionError::IdempotencyConflict {
                    idempotency_key: prepared.request.idempotency_key.to_owned(),
                });
            }
            if prepared.command.after_sequence > cached.cursor {
                return Err(ExecutionError::InvalidAdapterTrace);
            }
            return Ok(Some(ProcessRunSnapshot {
                phase: ProcessRunPhase::Terminal(cached.receipt.status()),
                cursor: cached.cursor,
                events: cached
                    .lifecycle_events
                    .iter()
                    .filter(|event| event.sequence() > prepared.command.after_sequence)
                    .cloned()
                    .collect(),
                lifecycle_history: cached.lifecycle_events.clone(),
                progress: None,
                receipt: Some(cached.receipt.clone()),
            }));
        }
        if matches!(prepared.command.command, ProcessRuntimeCommand::Start) {
            return Ok(None);
        }
        if prepared.command.after_sequence != 0 {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        Ok(Some(ProcessRunSnapshot {
            phase: ProcessRunPhase::StartUnconfirmed,
            cursor: 0,
            events: Vec::new(),
            lifecycle_history: Vec::new(),
            progress: None,
            receipt: None,
        }))
    }

    fn terminal_snapshot(
        &mut self,
        prepared: PreparedRun<'_>,
        completion: ProcessCompletion,
    ) -> Result<ProcessRunSnapshot, ExecutionError> {
        let ProcessCompletion {
            report,
            replayed: runtime_replayed,
            started_at_unix_millis,
            ended_at_unix_millis,
            cursor,
            lifecycle_events,
            lifecycle_history,
        } = completion;
        Self::validate_report_header(&prepared.command, &report)?;
        self.validate_terminal_progress(prepared.request.idempotency_key, &report.events)?;
        let evidence = match &report.terminal {
            ProcessRunTerminal::Completed => {
                validate_report_trace(prepared.request.procedure, &report)?
            }
            ProcessRunTerminal::Cancelled {
                cancellation_id,
                safe_stop_evidence_ref,
            } => validate_cancelled_report(
                prepared.request.procedure,
                &prepared.command,
                &report,
                cancellation_id,
                safe_stop_evidence_ref,
            )?,
        };
        let status = evidence.conclusion.status();
        let receipt = ProcedureRunReceipt {
            decision_execution_id: prepared.input.decision_execution_id.clone(),
            procedure_id: prepared.request.procedure.procedure_id().to_owned(),
            procedure_version: prepared.request.procedure.procedure_version().to_owned(),
            source_procedure_hash: prepared
                .request
                .procedure
                .source_procedure_hash()
                .to_owned(),
            target_binding_hash: prepared.request.procedure.binding_hash().to_owned(),
            robot_id: self.robot_id.clone(),
            robot_manifest_version: self.manifest_version.clone(),
            adapter_id: self.adapter_id.clone(),
            adapter_version: self.adapter_version.clone(),
            runtime_replayed,
            runtime_started_at_unix_millis: Some(started_at_unix_millis),
            runtime_ended_at_unix_millis: Some(ended_at_unix_millis),
            runtime_cursor: cursor,
            trace: evidence.trace,
            status,
            conclusion: evidence.conclusion,
            observed_effects: evidence.observed_effects,
            evidence_refs: evidence.evidence_refs,
        };
        if self.journal_path.is_none() {
            if prepared.command.after_sequence != 0 {
                return Err(ExecutionError::InvalidAdapterTrace);
            }
            self.runs.insert(
                prepared.request.idempotency_key.to_owned(),
                ProcessCachedRun {
                    input: prepared.input,
                    receipt: receipt.clone(),
                    cursor,
                    lifecycle_events: lifecycle_history.clone(),
                },
            );
        }
        Ok(ProcessRunSnapshot {
            phase: ProcessRunPhase::Terminal(receipt.status()),
            cursor,
            events: lifecycle_events,
            lifecycle_history,
            progress: None,
            receipt: Some(receipt),
        })
    }

    fn nonterminal_snapshot(
        &mut self,
        prepared: &PreparedRun<'_>,
        state: ProcessReplyState,
    ) -> Result<ProcessRunSnapshot, ExecutionError> {
        match state {
            ProcessReplyState::Active {
                stop_requested,
                raw_progress_events,
                progress,
                cursor,
                lifecycle_events,
                lifecycle_history,
            } => {
                self.record_observed_progress(
                    prepared.request.idempotency_key,
                    raw_progress_events,
                    progress.clone(),
                )?;
                Ok(ProcessRunSnapshot {
                    phase: if stop_requested {
                        ProcessRunPhase::StopRequested
                    } else {
                        ProcessRunPhase::Running
                    },
                    cursor,
                    events: lifecycle_events,
                    lifecycle_history,
                    progress: Some(progress),
                    receipt: None,
                })
            }
            ProcessReplyState::Absent => Ok(ProcessRunSnapshot {
                phase: ProcessRunPhase::StartUnconfirmed,
                cursor: 0,
                events: Vec::new(),
                lifecycle_history: Vec::new(),
                progress: None,
                receipt: None,
            }),
            ProcessReplyState::Terminal(_) => unreachable!("caller handles terminal state"),
        }
    }

    fn interpret_reply(
        command: &ProcessRunRequest,
        procedure: &engram_skill::BoundProcedure,
        reply: ProcessRunReply,
    ) -> Result<ProcessReplyState, ExecutionError> {
        match reply {
            ProcessRunReply::Terminal {
                report,
                replayed,
                started_at_unix_millis,
                ended_at_unix_millis,
                cursor,
                lifecycle_events,
                lifecycle_history,
            } if started_at_unix_millis > 0 && started_at_unix_millis <= ended_at_unix_millis => {
                validate_lifecycle_reply(
                    command.after_sequence,
                    cursor,
                    &lifecycle_events,
                    &lifecycle_history,
                    Some((started_at_unix_millis, ended_at_unix_millis)),
                )?;
                validate_terminal_lifecycle(
                    command,
                    &report.terminal,
                    cursor,
                    &lifecycle_history,
                    started_at_unix_millis,
                    ended_at_unix_millis,
                )?;
                Ok(ProcessReplyState::Terminal(Box::new(ProcessCompletion {
                    report: *report,
                    replayed,
                    started_at_unix_millis,
                    ended_at_unix_millis,
                    cursor,
                    lifecycle_events,
                    lifecycle_history,
                })))
            }
            ProcessRunReply::Active {
                execution_id,
                stop_requested,
                progress_version,
                progress_events,
                cursor,
                lifecycle_events,
                lifecycle_history,
            } if execution_id == command.decision_execution_id => {
                validate_lifecycle_reply(
                    command.after_sequence,
                    cursor,
                    &lifecycle_events,
                    &lifecycle_history,
                    None,
                )?;
                validate_active_reply(command, stop_requested, cursor, &lifecycle_history)?;
                let progress = validate_progress_trace(
                    procedure,
                    command,
                    progress_version,
                    &progress_events,
                )?;
                Ok(ProcessReplyState::Active {
                    stop_requested,
                    raw_progress_events: progress_events,
                    progress,
                    cursor,
                    lifecycle_events,
                    lifecycle_history,
                })
            }
            ProcessRunReply::Absent {
                execution_id,
                cursor,
                lifecycle_events,
                lifecycle_history,
            } if execution_id == command.decision_execution_id
                && cursor == 0
                && lifecycle_events.is_empty()
                && lifecycle_history.is_empty() =>
            {
                Ok(ProcessReplyState::Absent)
            }
            ProcessRunReply::Conflict { idempotency_key }
                if idempotency_key == command.idempotency_key =>
            {
                Err(ExecutionError::IdempotencyConflict { idempotency_key })
            }
            ProcessRunReply::Terminal { .. }
            | ProcessRunReply::Active { .. }
            | ProcessRunReply::Absent { .. }
            | ProcessRunReply::Conflict { .. } => Err(ExecutionError::AdapterReportMismatch),
        }
    }

    fn record_observed_progress(
        &mut self,
        idempotency_key: &str,
        raw_events: Vec<RobotRunEvent>,
        progress: ProcedureRunProgress,
    ) -> Result<(), ExecutionError> {
        if self
            .observed_progress
            .get(idempotency_key)
            .is_some_and(|previous| {
                progress.version < previous.progress.version
                    || !raw_events.starts_with(&previous.raw_events)
                    || !progress.trace.starts_with(&previous.progress.trace)
            })
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        self.observed_progress.insert(
            idempotency_key.to_owned(),
            ObservedProgress {
                raw_events,
                progress,
            },
        );
        Ok(())
    }

    fn validate_terminal_progress(
        &self,
        idempotency_key: &str,
        terminal_events: &[RobotRunEvent],
    ) -> Result<(), ExecutionError> {
        if self
            .observed_progress
            .get(idempotency_key)
            .is_some_and(|progress| !terminal_events.starts_with(&progress.raw_events))
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        Ok(())
    }

    fn target_matches(&self, request: ExecuteAuthorized<'_>) -> bool {
        request.execution.execution_target().is_some_and(|target| {
            target.procedure_id() == request.procedure.procedure_id()
                && target.procedure_version() == request.procedure.procedure_version()
                && target.source_procedure_hash() == request.procedure.source_procedure_hash()
                && target.binding_hash() == request.procedure.binding_hash()
                && target.robot_id() == request.procedure.robot_id()
                && target.robot_manifest_version() == request.procedure.robot_manifest_version()
                && target.adapter_id() == self.adapter_id
                && target.adapter_version() == self.adapter_version
        })
    }

    fn command(&self, request: ExecuteAuthorized<'_>) -> Result<ProcessRunRequest, ExecutionError> {
        let mut command = ProcessRunRequest {
            protocol_version: PROCESS_PROTOCOL_VERSION.to_owned(),
            request_digest: String::new(),
            idempotency_key: request.idempotency_key.to_owned(),
            decision_execution_id: request.execution.execution_id().as_str().to_owned(),
            decision_snapshot_hash: request.execution.input_snapshot_hash().to_owned(),
            procedure_id: request.procedure.procedure_id().to_owned(),
            procedure_version: request.procedure.procedure_version().to_owned(),
            source_procedure_hash: request.procedure.source_procedure_hash().to_owned(),
            target_binding_hash: request.procedure.binding_hash().to_owned(),
            robot_id: request.procedure.robot_id().to_owned(),
            robot_manifest_version: request.procedure.robot_manifest_version().to_owned(),
            adapter_id: self.adapter_id.clone(),
            adapter_version: self.adapter_version.clone(),
            target_document: request.procedure.target_document().to_owned(),
            steps: request
                .procedure
                .bindings()
                .iter()
                .map(|binding| ProcessStepCommand {
                    slot: binding.slot().to_owned(),
                    skill_id: binding.skill_id().to_owned(),
                    skill_version: binding.skill_version().to_owned(),
                })
                .collect(),
            failure_recovery: request.procedure.failure_recovery().clone(),
            command: ProcessRuntimeCommand::Start,
            after_sequence: 0,
        };
        command
            .seal_request_digest()
            .map_err(|_| ExecutionError::InvalidConfiguration)?;
        Ok(command)
    }

    async fn run_process(
        &self,
        wire: &[u8],
        runtime_command: &ProcessRuntimeCommand,
    ) -> Result<ProcessRunReply, ExecutionError> {
        let mut command = Command::new(&self.program);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(path) = &self.journal_path {
            command.env(PROCESS_JOURNAL_PATH_ENV, path);
        } else {
            command.env_remove(PROCESS_JOURNAL_PATH_ENV);
        }
        if matches!(runtime_command, ProcessRuntimeCommand::Start) {
            command.env_remove(PROCESS_RECONCILE_ONLY_ENV);
        } else {
            command.env(PROCESS_RECONCILE_ONLY_ENV, "1");
        }
        let mut child = command
            .spawn()
            .map_err(|_| ExecutionError::AdapterLaunchFailed)?;
        let mut stdin = child.stdin.take().ok_or(ExecutionError::AdapterIoFailed)?;
        let mut stdout = child.stdout.take().ok_or(ExecutionError::AdapterIoFailed)?;

        let operation = async {
            stdin
                .write_all(wire)
                .await
                .map_err(|_| ExecutionError::AdapterIoFailed)?;
            stdin
                .shutdown()
                .await
                .map_err(|_| ExecutionError::AdapterIoFailed)?;
            drop(stdin);

            let (output, too_large) = read_bounded(&mut stdout).await?;
            let status = child
                .wait()
                .await
                .map_err(|_| ExecutionError::AdapterIoFailed)?;
            if too_large {
                return Err(ExecutionError::AdapterOutputTooLarge);
            }
            if !status.success() {
                return Err(ExecutionError::AdapterExited);
            }
            serde_json::from_slice::<ProcessRunReply>(&output)
                .map_err(|_| ExecutionError::MalformedAdapterReport)
        };

        let Ok(result) = time::timeout(self.timeout, operation).await else {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(ExecutionError::AdapterTimedOut {
                timeout_millis: self.timeout_millis,
            });
        };
        result
    }

    fn validate_report_header(
        command: &ProcessRunRequest,
        report: &ProcessRunReport,
    ) -> Result<(), ExecutionError> {
        let matches = report.protocol_version == PROCESS_PROTOCOL_VERSION
            && report.idempotency_key == command.idempotency_key
            && report.decision_execution_id == command.decision_execution_id
            && report.decision_snapshot_hash == command.decision_snapshot_hash
            && report.procedure_id == command.procedure_id
            && report.procedure_version == command.procedure_version
            && report.source_procedure_hash == command.source_procedure_hash
            && report.target_binding_hash == command.target_binding_hash
            && report.robot_id == command.robot_id
            && report.robot_manifest_version == command.robot_manifest_version
            && report.adapter_id == command.adapter_id
            && report.adapter_version == command.adapter_version;
        matches
            .then_some(())
            .ok_or(ExecutionError::AdapterReportMismatch)
    }
}

#[derive(Debug)]
enum TraceState {
    Ready,
    AwaitingRecovery {
        failure_code: String,
        actions: Vec<String>,
    },
    ReadyRetry,
    Terminal,
}

struct TraceValidation<'a> {
    procedure: &'a engram_skill::BoundProcedure,
    decision_execution_id: String,
    robot_id: String,
    robot_manifest_version: String,
    trace: Vec<ProcedureRunEvent>,
    observed_effects: Vec<String>,
    observed_set: BTreeSet<String>,
    evidence_refs: Vec<String>,
    evidence_set: BTreeSet<String>,
    outcome_unknown: bool,
    all_checkpoints_passed: bool,
    binding_index: usize,
    sequence: u32,
    state: TraceState,
}

impl<'a> TraceValidation<'a> {
    fn new(procedure: &'a engram_skill::BoundProcedure, report: &ProcessRunReport) -> Self {
        Self::new_with_identity(
            procedure,
            &report.decision_execution_id,
            &report.robot_id,
            &report.robot_manifest_version,
        )
    }

    fn new_for_command(
        procedure: &'a engram_skill::BoundProcedure,
        command: &ProcessRunRequest,
    ) -> Self {
        Self::new_with_identity(
            procedure,
            &command.decision_execution_id,
            &command.robot_id,
            &command.robot_manifest_version,
        )
    }

    fn new_with_identity(
        procedure: &'a engram_skill::BoundProcedure,
        decision_execution_id: &str,
        robot_id: &str,
        robot_manifest_version: &str,
    ) -> Self {
        Self {
            procedure,
            decision_execution_id: decision_execution_id.to_owned(),
            robot_id: robot_id.to_owned(),
            robot_manifest_version: robot_manifest_version.to_owned(),
            trace: Vec::new(),
            observed_effects: Vec::new(),
            observed_set: BTreeSet::new(),
            evidence_refs: Vec::new(),
            evidence_set: BTreeSet::new(),
            outcome_unknown: false,
            all_checkpoints_passed: true,
            binding_index: 0,
            sequence: 0,
            state: TraceState::Ready,
        }
    }

    fn apply(&mut self, event: &RobotRunEvent) -> Result<(), ExecutionError> {
        match event {
            RobotRunEvent::Step { .. } => self.apply_step(event),
            RobotRunEvent::Recovery { .. } => self.apply_recovery(event),
        }
    }

    fn apply_step(&mut self, event: &RobotRunEvent) -> Result<(), ExecutionError> {
        let RobotRunEvent::Step {
            slot,
            skill_id,
            skill_version,
            attempt,
            observations,
            failure_code,
        } = event
        else {
            unreachable!("caller selects step events");
        };
        let expected_attempt = match &self.state {
            TraceState::Ready => 1,
            TraceState::ReadyRetry => 2,
            TraceState::AwaitingRecovery { .. } | TraceState::Terminal => {
                return Err(ExecutionError::InvalidAdapterTrace);
            }
        };
        let binding = self
            .procedure
            .bindings()
            .get(self.binding_index)
            .ok_or(ExecutionError::InvalidAdapterTrace)?;
        if *attempt != expected_attempt
            || slot != binding.slot()
            || skill_id != binding.skill_id()
            || skill_version != binding.skill_version()
            || !valid_observations(observations)
            || failure_code
                .as_deref()
                .is_some_and(|code| !valid_identity(code))
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }

        let (local_effects, local_evidence_refs, has_unmapped_observation) =
            self.verify_observations(slot, skill_id, *attempt, observations)?;
        for effect in &local_effects {
            record_effect(&mut self.observed_effects, effect);
            self.observed_set.insert(effect.clone());
        }
        let expected_effect_observed = local_effects
            .iter()
            .any(|effect| effect == binding.required_effect());
        let evidence_conflicts_with_report = failure_code.is_some() && expected_effect_observed;
        let succeeded = failure_code.is_none() && expected_effect_observed;
        self.outcome_unknown |= has_unmapped_observation
            || evidence_conflicts_with_report
            || (failure_code.is_none() && !expected_effect_observed);
        let canonical_failure = (!succeeded).then(|| {
            failure_code
                .clone()
                .unwrap_or_else(|| "expected_effect_not_observed".to_owned())
        });
        self.sequence += 1;
        self.trace.push(ProcedureRunEvent::Step {
            sequence: self.sequence,
            slot: slot.clone(),
            skill_id: skill_id.clone(),
            skill_version: skill_version.clone(),
            attempt: *attempt,
            succeeded,
            observed_effects: local_effects,
            evidence_refs: local_evidence_refs,
            failure_code: canonical_failure.clone(),
        });
        if succeeded {
            self.binding_index += 1;
            self.state = TraceState::Ready;
            self.all_checkpoints_passed &= record_checkpoints(
                self.procedure,
                binding.slot(),
                &self.observed_set,
                &mut self.trace,
                &mut self.sequence,
            );
        } else if expected_attempt == 2 {
            self.state = TraceState::Terminal;
        } else if let Some(actions) = canonical_failure
            .as_ref()
            .and_then(|code| self.procedure.failure_recovery().get(code))
        {
            self.state = TraceState::AwaitingRecovery {
                failure_code: canonical_failure
                    .expect("failure code exists for failed observation"),
                actions: actions.clone(),
            };
        } else {
            self.state = TraceState::Terminal;
        }
        Ok(())
    }

    fn verify_observations(
        &mut self,
        slot: &str,
        skill_id: &str,
        attempt: u32,
        observations: &[RobotObservation],
    ) -> Result<(Vec<String>, Vec<String>, bool), ExecutionError> {
        let expected_evidence_ref = format!(
            "fixture://{}/{}/{slot}/{attempt}",
            self.decision_execution_id, self.robot_id
        );
        if observations
            .iter()
            .any(|observation| observation.evidence_ref != expected_evidence_ref)
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }

        let mut local_effects = Vec::new();
        let mut local_evidence_refs = Vec::new();
        let mut has_unmapped_observation = false;
        for observation in observations {
            record_effect(&mut local_evidence_refs, &observation.evidence_ref);
            if self.evidence_set.insert(observation.evidence_ref.clone()) {
                self.evidence_refs.push(observation.evidence_ref.clone());
            }
            if let Some(effect) = verify_fixture_observation(
                &self.robot_id,
                &self.robot_manifest_version,
                skill_id,
                observation,
            ) {
                record_effect(&mut local_effects, effect);
            } else {
                has_unmapped_observation = true;
            }
        }
        Ok((local_effects, local_evidence_refs, has_unmapped_observation))
    }

    fn apply_recovery(&mut self, event: &RobotRunEvent) -> Result<(), ExecutionError> {
        let RobotRunEvent::Recovery {
            failure_code,
            actions,
        } = event
        else {
            unreachable!("caller selects recovery events");
        };
        let TraceState::AwaitingRecovery {
            failure_code: expected_code,
            actions: expected_actions,
        } = &self.state
        else {
            return Err(ExecutionError::InvalidAdapterTrace);
        };
        if failure_code != expected_code || actions != expected_actions || !valid_actions(actions) {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        self.sequence += 1;
        self.trace.push(ProcedureRunEvent::Recovery {
            sequence: self.sequence,
            failure_code: failure_code.clone(),
            actions: actions.clone(),
        });
        self.state = if recovery_retries(actions) {
            TraceState::ReadyRetry
        } else {
            TraceState::Terminal
        };
        Ok(())
    }

    fn finish_completed(mut self) -> Result<RunEvidence, ExecutionError> {
        if matches!(self.state, TraceState::Ready)
            && self.binding_index != self.procedure.bindings().len()
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        let goal = self.procedure.goal_expression();
        let postcondition_passed = self.observed_set.contains(&goal);
        self.sequence += 1;
        self.trace.push(ProcedureRunEvent::Postcondition {
            sequence: self.sequence,
            expected_effect: goal,
            passed: postcondition_passed,
        });
        Ok(RunEvidence {
            trace: self.trace,
            conclusion: ProcedureRunConclusion::completed(
                self.outcome_unknown,
                self.binding_index == self.procedure.bindings().len()
                    && matches!(self.state, TraceState::Ready)
                    && self.all_checkpoints_passed
                    && postcondition_passed,
            ),
            observed_effects: self.observed_effects,
            evidence_refs: self.evidence_refs,
        })
    }

    fn finish_progress(self, version: u64) -> Result<ProcedureRunProgress, ExecutionError> {
        if self.outcome_unknown {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        Ok(ProcedureRunProgress {
            version,
            trace: self.trace,
        })
    }

    fn finish_cancelled(
        mut self,
        cancellation_id: &str,
        safe_stop_evidence_ref: &str,
    ) -> RunEvidence {
        let effect_achieved = self.binding_index == self.procedure.bindings().len()
            && matches!(self.state, TraceState::Ready)
            && self.all_checkpoints_passed
            && self
                .observed_set
                .contains(&self.procedure.goal_expression());
        let effect_verdict_at_termination = if !self.outcome_unknown && effect_achieved {
            ProcedureEffectVerdict::Achieved
        } else {
            // Safe stop has no Engram-owned negative postcondition. Missing or
            // conflicting evidence therefore cannot prove non-achievement.
            ProcedureEffectVerdict::Unknown
        };
        self.sequence += 1;
        self.trace.push(ProcedureRunEvent::SafeStop {
            sequence: self.sequence,
            cancellation_id: cancellation_id.to_owned(),
            evidence_ref: safe_stop_evidence_ref.to_owned(),
        });
        if self.evidence_set.insert(safe_stop_evidence_ref.to_owned()) {
            self.evidence_refs.push(safe_stop_evidence_ref.to_owned());
        }
        RunEvidence {
            trace: self.trace,
            conclusion: ProcedureRunConclusion {
                termination: ProcedureRunTermination::SafeStopped {
                    cancellation_id: cancellation_id.to_owned(),
                    evidence_ref: safe_stop_evidence_ref.to_owned(),
                },
                effect_verdict_at_termination,
            },
            observed_effects: self.observed_effects,
            evidence_refs: self.evidence_refs,
        }
    }
}

fn validate_progress_trace(
    procedure: &engram_skill::BoundProcedure,
    command: &ProcessRunRequest,
    progress_version: u64,
    events: &[RobotRunEvent],
) -> Result<ProcedureRunProgress, ExecutionError> {
    if events.len() > MAX_REPORT_EVENTS
        || u64::try_from(events.len()).ok() != Some(progress_version)
    {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    let mut validation = TraceValidation::new_for_command(procedure, command);
    for event in events {
        validation.apply(event)?;
    }
    validation.finish_progress(progress_version)
}

fn validate_report_trace(
    procedure: &engram_skill::BoundProcedure,
    report: &ProcessRunReport,
) -> Result<RunEvidence, ExecutionError> {
    if report.events.len() > MAX_REPORT_EVENTS {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    let mut validation = TraceValidation::new(procedure, report);
    for event in &report.events {
        validation.apply(event)?;
    }
    validation.finish_completed()
}

fn validate_cancelled_report(
    procedure: &engram_skill::BoundProcedure,
    command: &ProcessRunRequest,
    report: &ProcessRunReport,
    cancellation_id: &str,
    safe_stop_evidence_ref: &str,
) -> Result<RunEvidence, ExecutionError> {
    let expected_evidence_ref = format!(
        "fixture://{}/{}/safe-stop/{cancellation_id}",
        command.decision_execution_id, command.robot_id
    );
    if report.events.len() > MAX_REPORT_EVENTS
        || !valid_cancellation_id(cancellation_id)
        || !valid_identity(safe_stop_evidence_ref)
        || safe_stop_evidence_ref != expected_evidence_ref
    {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    if let ProcessRuntimeCommand::RequestCancel {
        cancellation_id: requested_id,
        ..
    } = &command.command
    {
        if requested_id != cancellation_id {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
    }
    let mut validation = TraceValidation::new(procedure, report);
    for event in &report.events {
        validation.apply(event)?;
    }
    Ok(validation.finish_cancelled(cancellation_id, safe_stop_evidence_ref))
}

fn validate_active_reply(
    command: &ProcessRunRequest,
    stop_requested: bool,
    cursor: u64,
    history: &[ProcessLifecycleEvent],
) -> Result<(), ExecutionError> {
    let expected_cursor = if stop_requested { 2 } else { 1 };
    if cursor != expected_cursor
        || history.iter().any(|event| {
            !matches!(
                (event.sequence(), stop_requested, event),
                (1, _, ProcessLifecycleEvent::Started { .. })
                    | (2, true, ProcessLifecycleEvent::StopRequested { .. })
            )
        })
    {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    if let ProcessRuntimeCommand::RequestCancel {
        cancellation_id,
        reason,
    } = &command.command
    {
        if !stop_requested
            || !matches!(
                history.last(),
                Some(ProcessLifecycleEvent::StopRequested {
                    cancellation_id: observed_id,
                    reason: observed_reason,
                    ..
                }) if observed_id == cancellation_id && observed_reason == reason
            )
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
    }
    Ok(())
}

fn validate_terminal_lifecycle(
    command: &ProcessRunRequest,
    terminal: &ProcessRunTerminal,
    cursor: u64,
    events: &[ProcessLifecycleEvent],
    started_at_unix_millis: u64,
    ended_at_unix_millis: u64,
) -> Result<(), ExecutionError> {
    let expected_cursor = match terminal {
        ProcessRunTerminal::Completed => 2,
        ProcessRunTerminal::Cancelled { .. } => 3,
    };
    if cursor != expected_cursor {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    for event in events {
        let valid = match (terminal, event) {
            (
                _,
                ProcessLifecycleEvent::Started {
                    sequence: 1,
                    timestamp_unix_millis,
                },
            ) => *timestamp_unix_millis == started_at_unix_millis,
            (
                ProcessRunTerminal::Completed,
                ProcessLifecycleEvent::Completed {
                    sequence: 2,
                    timestamp_unix_millis,
                },
            ) => *timestamp_unix_millis == ended_at_unix_millis,
            (
                ProcessRunTerminal::Cancelled {
                    cancellation_id, ..
                },
                ProcessLifecycleEvent::StopRequested {
                    sequence: 2,
                    cancellation_id: event_cancellation_id,
                    reason,
                    ..
                },
            ) => {
                event_cancellation_id == cancellation_id
                    && cancellation_request_matches(&command.command, event_cancellation_id, reason)
            }
            (
                ProcessRunTerminal::Cancelled {
                    cancellation_id,
                    safe_stop_evidence_ref,
                },
                ProcessLifecycleEvent::SafeStopped {
                    sequence: 3,
                    timestamp_unix_millis,
                    cancellation_id: event_cancellation_id,
                    evidence_ref,
                },
            ) => {
                *timestamp_unix_millis == ended_at_unix_millis
                    && event_cancellation_id == cancellation_id
                    && evidence_ref == safe_stop_evidence_ref
            }
            _ => false,
        };
        if !valid {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
    }
    Ok(())
}

fn cancellation_request_matches(
    command: &ProcessRuntimeCommand,
    cancellation_id: &str,
    reason: &str,
) -> bool {
    match command {
        ProcessRuntimeCommand::RequestCancel {
            cancellation_id: requested_id,
            reason: requested_reason,
        } => requested_id == cancellation_id && requested_reason == reason,
        ProcessRuntimeCommand::Start | ProcessRuntimeCommand::Observe => true,
    }
}

fn validate_lifecycle_reply(
    after_sequence: u64,
    cursor: u64,
    events: &[ProcessLifecycleEvent],
    history: &[ProcessLifecycleEvent],
    terminal_window: Option<(u64, u64)>,
) -> Result<(), ExecutionError> {
    validate_lifecycle_suffix(0, cursor, history, terminal_window)?;
    validate_lifecycle_suffix(after_sequence, cursor, events, terminal_window)?;
    if history
        .iter()
        .filter(|event| event.sequence() > after_sequence)
        .ne(events.iter())
    {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    Ok(())
}

fn validate_lifecycle_suffix(
    after_sequence: u64,
    cursor: u64,
    events: &[ProcessLifecycleEvent],
    terminal_window: Option<(u64, u64)>,
) -> Result<(), ExecutionError> {
    if events.len() > MAX_REPORT_EVENTS || cursor < after_sequence {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    let mut expected_sequence = after_sequence;
    let mut previous_timestamp = None;
    for event in events {
        expected_sequence = expected_sequence
            .checked_add(1)
            .ok_or(ExecutionError::InvalidAdapterTrace)?;
        let timestamp = event.timestamp_unix_millis();
        if event.sequence() != expected_sequence
            || timestamp == 0
            || previous_timestamp.is_some_and(|previous| timestamp < previous)
            || terminal_window
                .is_some_and(|(started, ended)| timestamp < started || timestamp > ended)
        {
            return Err(ExecutionError::InvalidAdapterTrace);
        }
        match event {
            ProcessLifecycleEvent::StopRequested {
                cancellation_id,
                reason,
                ..
            } if !valid_cancellation_id(cancellation_id) || !valid_identity(reason) => {
                return Err(ExecutionError::InvalidAdapterTrace);
            }
            ProcessLifecycleEvent::SafeStopped {
                cancellation_id,
                evidence_ref,
                ..
            } if !valid_cancellation_id(cancellation_id) || !valid_identity(evidence_ref) => {
                return Err(ExecutionError::InvalidAdapterTrace);
            }
            _ => {}
        }
        previous_timestamp = Some(timestamp);
    }
    if expected_sequence != cursor {
        return Err(ExecutionError::InvalidAdapterTrace);
    }
    Ok(())
}

async fn read_bounded(
    reader: &mut (impl AsyncReadExt + Unpin),
) -> Result<(Vec<u8>, bool), ExecutionError> {
    let mut output = Vec::new();
    let mut too_large = false;
    let mut buffer = [0_u8; 8_192];
    loop {
        let read = reader
            .read(&mut buffer)
            .await
            .map_err(|_| ExecutionError::AdapterIoFailed)?;
        if read == 0 {
            break;
        }
        let remaining = MAX_REPORT_BYTES.saturating_sub(output.len());
        output.extend_from_slice(&buffer[..read.min(remaining)]);
        too_large |= read > remaining;
    }
    Ok((output, too_large))
}

fn valid_identity(value: &str) -> bool {
    is_exact_text(value) && value.len() <= MAX_TEXT_BYTES && !value.contains('\0')
}

fn valid_idempotency_key(value: &str) -> bool {
    valid_identity(value) && value.len() <= 128
}

fn valid_cancellation_id(value: &str) -> bool {
    valid_identity(value) && value.len() <= 128
}

fn valid_observations(observations: &[RobotObservation]) -> bool {
    observations.len() <= MAX_OBSERVATIONS_PER_STEP
        && observations.iter().all(|observation| {
            valid_identity(&observation.schema)
                && valid_identity(&observation.value)
                && valid_identity(&observation.evidence_ref)
        })
}

fn valid_actions(values: &[String]) -> bool {
    !values.is_empty()
        && values.len() <= MAX_OBSERVATIONS_PER_STEP
        && values.iter().all(|value| valid_identity(value))
}

fn verify_fixture_observation(
    robot_id: &str,
    robot_manifest_version: &str,
    skill_id: &str,
    observation: &RobotObservation,
) -> Option<&'static str> {
    match (
        robot_id,
        robot_manifest_version,
        skill_id,
        observation.schema.as_str(),
        observation.value.as_str(),
    ) {
        ("robot_a", "manifest-a3", "rgb_inspect", "engram.sim.identity.v0", "verified")
        | ("robot_b", "manifest-b9", "depth_inspect", "engram.sim.identity.v0", "verified") => {
            Some("identity_verified($item)")
        }
        ("robot_a", "manifest-a3", "parallel_jaw_grasp", "engram.sim.gripper-state.v0", "held")
        | ("robot_b", "manifest-b9", "vacuum_pick", "engram.sim.gripper-state.v0", "held") => {
            Some("held($item)")
        }
        (
            "robot_a",
            "manifest-a3",
            "differential_drive_nav",
            "engram.sim.base-location.v0",
            "destination",
        )
        | ("robot_b", "manifest-b9", "omni_nav", "engram.sim.base-location.v0", "destination") => {
            Some("robot_at($destination)")
        }
        (
            "robot_a",
            "manifest-a3",
            "parallel_jaw_place",
            "engram.sim.object-location.v0",
            "destination",
        )
        | (
            "robot_b",
            "manifest-b9",
            "vacuum_release",
            "engram.sim.object-location.v0",
            "destination",
        ) => Some("located_in($item,$destination)"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cancellation_request_matches, validate_lifecycle_suffix, ProcessLifecycleEvent,
        ProcessRuntimeCommand,
    };

    #[test]
    fn completed_lifecycle_cannot_skip_its_started_prefix() {
        let events = [ProcessLifecycleEvent::Completed {
            sequence: 2,
            timestamp_unix_millis: 2,
        }];

        assert!(validate_lifecycle_suffix(0, 2, &events, Some((1, 2))).is_err());
    }

    #[test]
    fn terminal_stop_request_must_echo_the_requested_reason() {
        let command = ProcessRuntimeCommand::RequestCancel {
            cancellation_id: "cancel-1".to_owned(),
            reason: "operator_requested".to_owned(),
        };

        assert!(cancellation_request_matches(
            &command,
            "cancel-1",
            "operator_requested"
        ));
        assert!(!cancellation_request_matches(
            &command,
            "cancel-1",
            "mutated_reason"
        ));
    }
}
