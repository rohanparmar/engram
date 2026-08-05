use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engram_execution::{
    ProcessRunReply, ProcessRunReport, ProcessRunRequest, ProcessStepCommand, RobotObservation,
    RobotRunEvent,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

const JOURNAL_PATH_ENV: &str = "ENGRAM_PROCESS_ADAPTER_JOURNAL_PATH";
const RECONCILE_ONLY_ENV: &str = "ENGRAM_PROCESS_ADAPTER_RECONCILE_ONLY";

const JOURNAL_SCHEMA: &str = r"
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS process_run_reservations (
    idempotency_key TEXT PRIMARY KEY,
    execution_id TEXT NOT NULL UNIQUE,
    request_digest TEXT NOT NULL,
    request_json BLOB NOT NULL,
    started_at_unix_millis INTEGER NOT NULL CHECK (started_at_unix_millis >= 0)
) STRICT, WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS process_run_reports (
    idempotency_key TEXT PRIMARY KEY REFERENCES process_run_reservations(idempotency_key),
    report_json BLOB NOT NULL,
    ended_at_unix_millis INTEGER NOT NULL CHECK (ended_at_unix_millis >= 0)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER IF NOT EXISTS process_run_reservations_reject_update
BEFORE UPDATE ON process_run_reservations
BEGIN
    SELECT RAISE(ABORT, 'process run reservations are immutable');
END;

CREATE TRIGGER IF NOT EXISTS process_run_reservations_reject_delete
BEFORE DELETE ON process_run_reservations
BEGIN
    SELECT RAISE(ABORT, 'process run reservations are immutable');
END;

CREATE TRIGGER IF NOT EXISTS process_run_reports_reject_update
BEFORE UPDATE ON process_run_reports
BEGIN
    SELECT RAISE(ABORT, 'process run reports are immutable');
END;

CREATE TRIGGER IF NOT EXISTS process_run_reports_reject_delete
BEFORE DELETE ON process_run_reports
BEGIN
    SELECT RAISE(ABORT, 'process run reports are immutable');
END;
";

struct Journal {
    connection: Connection,
}

enum StartOrGet {
    Start { started_at_unix_millis: u64 },
    Reply(ProcessRunReply),
}

impl Journal {
    fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(JOURNAL_SCHEMA)?;
        Ok(Self { connection })
    }

    fn start_or_get(
        &mut self,
        request: &ProcessRunRequest,
        allow_start: bool,
    ) -> rusqlite::Result<StartOrGet> {
        let request_json = serde_json::to_vec(request).expect("request serializes");
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing = transaction
            .query_row(
                "SELECT idempotency_key, execution_id, request_digest, request_json,
                        started_at_unix_millis
                 FROM process_run_reservations
                 WHERE idempotency_key = ?1 OR execution_id = ?2
                 LIMIT 1",
                params![request.idempotency_key, request.decision_execution_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Vec<u8>>(3)?,
                        row.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()?;
        if let Some((key, execution_id, digest, stored_request_json, started_at)) = existing {
            if key != request.idempotency_key
                || execution_id != request.decision_execution_id
                || digest != request.request_digest
                || stored_request_json != request_json
            {
                transaction.commit()?;
                return Ok(StartOrGet::Reply(ProcessRunReply::Conflict {
                    idempotency_key: request.idempotency_key.clone(),
                }));
            }
            let report = transaction
                .query_row(
                    "SELECT report_json, ended_at_unix_millis
                     FROM process_run_reports
                     WHERE idempotency_key = ?1",
                    params![request.idempotency_key],
                    |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, i64>(1)?)),
                )
                .optional()?;
            transaction.commit()?;
            if let Some((report_json, ended_at)) = report {
                let report = serde_json::from_slice(&report_json).expect("stored report is valid");
                return Ok(StartOrGet::Reply(ProcessRunReply::Completed {
                    report: Box::new(report),
                    replayed: true,
                    started_at_unix_millis: decode_timestamp(started_at),
                    ended_at_unix_millis: decode_timestamp(ended_at),
                }));
            }
            return Ok(StartOrGet::Reply(ProcessRunReply::Pending { execution_id }));
        }

        if !allow_start {
            transaction.commit()?;
            return Ok(StartOrGet::Reply(ProcessRunReply::Pending {
                execution_id: request.decision_execution_id.clone(),
            }));
        }

        let started_at_unix_millis = now_unix_millis();
        transaction.execute(
            "INSERT INTO process_run_reservations (
                idempotency_key, execution_id, request_digest, request_json,
                started_at_unix_millis
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                request.idempotency_key,
                request.decision_execution_id,
                request.request_digest,
                request_json,
                encode_timestamp(started_at_unix_millis),
            ],
        )?;
        transaction.commit()?;
        Ok(StartOrGet::Start {
            started_at_unix_millis,
        })
    }

    fn complete(
        &mut self,
        request: &ProcessRunRequest,
        report: &ProcessRunReport,
    ) -> rusqlite::Result<u64> {
        let report_json = serde_json::to_vec(report).expect("report serializes");
        let ended_at_unix_millis = now_unix_millis();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO process_run_reports (
                idempotency_key, report_json, ended_at_unix_millis
             ) VALUES (?1, ?2, ?3)",
            params![
                request.idempotency_key,
                report_json,
                encode_timestamp(ended_at_unix_millis),
            ],
        )?;
        transaction.commit()?;
        Ok(ended_at_unix_millis)
    }
}

fn now_unix_millis() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time is after the Unix epoch")
            .as_millis(),
    )
    .expect("current Unix time fits u64 milliseconds")
}

fn encode_timestamp(timestamp: u64) -> i64 {
    i64::try_from(timestamp).expect("current Unix time fits SQLite integer")
}

fn decode_timestamp(timestamp: i64) -> u64 {
    u64::try_from(timestamp).expect("journal timestamp is non-negative")
}

fn observation(
    request: &ProcessRunRequest,
    step: &ProcessStepCommand,
    attempt: u32,
) -> Option<RobotObservation> {
    let (schema, value) = match (
        request.robot_id.as_str(),
        request.robot_manifest_version.as_str(),
        step.skill_id.as_str(),
    ) {
        ("robot_a", "manifest-a3", "rgb_inspect") | ("robot_b", "manifest-b9", "depth_inspect") => {
            ("engram.sim.identity.v0", "verified")
        }
        ("robot_a", "manifest-a3", "parallel_jaw_grasp")
        | ("robot_b", "manifest-b9", "vacuum_pick") => ("engram.sim.gripper-state.v0", "held"),
        ("robot_a", "manifest-a3", "differential_drive_nav")
        | ("robot_b", "manifest-b9", "omni_nav") => ("engram.sim.base-location.v0", "destination"),
        ("robot_a", "manifest-a3", "parallel_jaw_place")
        | ("robot_b", "manifest-b9", "vacuum_release") => {
            ("engram.sim.object-location.v0", "destination")
        }
        _ => return None,
    };
    Some(RobotObservation {
        schema: schema.to_owned(),
        value: value.to_owned(),
        evidence_ref: format!(
            "fixture://{}/{}/{}/{}",
            request.decision_execution_id, request.robot_id, step.slot, attempt
        ),
    })
}

fn simulate(request: &ProcessRunRequest) -> ProcessRunReport {
    let mut events = Vec::new();
    for step in &request.steps {
        let failed_grasp = request.robot_id == "robot_b" && step.slot == "grasp";
        if failed_grasp {
            let failure_code = "grasp_failed".to_owned();
            events.push(RobotRunEvent::Step {
                slot: step.slot.clone(),
                skill_id: step.skill_id.clone(),
                skill_version: step.skill_version.clone(),
                attempt: 1,
                observations: Vec::new(),
                failure_code: Some(failure_code.clone()),
            });
            events.push(RobotRunEvent::Recovery {
                actions: request
                    .failure_recovery
                    .get(&failure_code)
                    .cloned()
                    .unwrap_or_default(),
                failure_code,
            });
        }
        let attempt = u32::from(failed_grasp) + 1;
        let mut observations = observation(request, step, attempt)
            .into_iter()
            .collect::<Vec<_>>();
        if request.idempotency_key == "process-unverified-observation" && step.slot == "place" {
            if let Some(observation) = observations.first_mut() {
                "unverified".clone_into(&mut observation.value);
            }
        }
        if request.idempotency_key == "process-wrong-evidence" && step.slot == "place" {
            if let Some(observation) = observations.first_mut() {
                observation.evidence_ref.push_str("-wrong");
            }
        }
        if request.idempotency_key == "process-mixed-observation" && step.slot == "place" {
            if let Some(mut observation) = observations.first().cloned() {
                "engram.sim.unmapped.v0".clone_into(&mut observation.schema);
                observations.push(observation);
            }
        }
        events.push(RobotRunEvent::Step {
            slot: step.slot.clone(),
            skill_id: step.skill_id.clone(),
            skill_version: step.skill_version.clone(),
            attempt,
            observations,
            failure_code: None,
        });
    }

    let mut report = ProcessRunReport {
        protocol_version: request.protocol_version.clone(),
        idempotency_key: request.idempotency_key.clone(),
        decision_execution_id: request.decision_execution_id.clone(),
        decision_snapshot_hash: request.decision_snapshot_hash.clone(),
        procedure_id: request.procedure_id.clone(),
        procedure_version: request.procedure_version.clone(),
        source_procedure_hash: request.source_procedure_hash.clone(),
        target_binding_hash: request.target_binding_hash.clone(),
        robot_id: request.robot_id.clone(),
        robot_manifest_version: request.robot_manifest_version.clone(),
        adapter_id: request.adapter_id.clone(),
        adapter_version: request.adapter_version.clone(),
        events,
    };
    if report.idempotency_key == "process-wrong-identity" {
        report.target_binding_hash.push_str("-wrong");
    }
    report
}

fn main() {
    let request: ProcessRunRequest =
        serde_json::from_reader(io::stdin().lock()).expect("request is valid JSON");
    assert!(request.request_digest_is_valid(), "request digest is exact");

    let reconcile_only = std::env::var_os(RECONCILE_ONLY_ENV).is_some();
    let mut journal = std::env::var_os(JOURNAL_PATH_ENV)
        .map(|path| Journal::open(Path::new(&path)).expect("robot-local process journal opens"));
    let started_at_unix_millis = if let Some(journal) = &mut journal {
        match journal
            .start_or_get(&request, !reconcile_only)
            .expect("start-or-get transaction commits")
        {
            StartOrGet::Start {
                started_at_unix_millis,
            } => started_at_unix_millis,
            StartOrGet::Reply(reply) => {
                serde_json::to_writer(io::stdout().lock(), &reply)
                    .expect("start-or-get reply serializes");
                return;
            }
        }
    } else if reconcile_only {
        let reply = ProcessRunReply::Pending {
            execution_id: request.decision_execution_id.clone(),
        };
        serde_json::to_writer(io::stdout().lock(), &reply)
            .expect("reconcile-only reply serializes");
        return;
    } else {
        now_unix_millis()
    };
    if request.idempotency_key == "process-malformed" {
        io::stdout()
            .lock()
            .write_all(b"{")
            .expect("fixture writes malformed report");
        return;
    }
    if request.idempotency_key == "process-exit-after-reserve" {
        std::process::exit(17);
    }
    if request.idempotency_key == "process-timeout" {
        thread::sleep(Duration::from_millis(250));
    }

    let report = simulate(&request);

    let ended_at_unix_millis = if let Some(journal) = &mut journal {
        journal
            .complete(&request, &report)
            .expect("terminal report transaction commits")
    } else {
        now_unix_millis()
    };
    if request.idempotency_key == "process-exit-after-complete" {
        std::process::exit(18);
    }
    let reply = ProcessRunReply::Completed {
        report: Box::new(report),
        replayed: false,
        started_at_unix_millis,
        ended_at_unix_millis,
    };
    serde_json::to_writer(io::stdout().lock(), &reply).expect("fixture reply serializes");
}
