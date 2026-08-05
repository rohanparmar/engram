use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engram_execution::{
    ProcessLifecycleEvent, ProcessRunReply, ProcessRunReport, ProcessRunRequest,
    ProcessRunTerminal, ProcessRuntimeCommand, ProcessStepCommand, RobotObservation, RobotRunEvent,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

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

CREATE TABLE IF NOT EXISTS process_run_lifecycle_events (
    idempotency_key TEXT NOT NULL REFERENCES process_run_reservations(idempotency_key),
    sequence INTEGER NOT NULL CHECK (sequence > 0),
    kind TEXT NOT NULL CHECK (kind IN ('STARTED', 'COMPLETED', 'STOP_REQUESTED', 'SAFE_STOPPED')),
    occurred_at_unix_millis INTEGER NOT NULL CHECK (occurred_at_unix_millis >= 0),
    cancellation_id TEXT,
    reason TEXT,
    evidence_ref TEXT,
    CHECK (
        (kind = 'STOP_REQUESTED' AND cancellation_id IS NOT NULL AND reason IS NOT NULL AND evidence_ref IS NULL)
        OR (kind = 'SAFE_STOPPED' AND cancellation_id IS NOT NULL AND reason IS NULL AND evidence_ref IS NOT NULL)
        OR (kind IN ('STARTED', 'COMPLETED') AND cancellation_id IS NULL AND reason IS NULL AND evidence_ref IS NULL)
    ),
    PRIMARY KEY (idempotency_key, sequence)
) STRICT, WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS process_run_cancellations (
    idempotency_key TEXT PRIMARY KEY REFERENCES process_run_reservations(idempotency_key),
    cancellation_id TEXT NOT NULL UNIQUE CHECK (trim(cancellation_id) = cancellation_id AND cancellation_id <> ''),
    reason TEXT NOT NULL CHECK (trim(reason) = reason AND reason <> ''),
    requested_at_unix_millis INTEGER NOT NULL CHECK (requested_at_unix_millis >= 0)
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

CREATE TRIGGER IF NOT EXISTS process_run_lifecycle_events_reject_update
BEFORE UPDATE ON process_run_lifecycle_events
BEGIN
    SELECT RAISE(ABORT, 'process run lifecycle events are immutable');
END;

CREATE TRIGGER IF NOT EXISTS process_run_lifecycle_events_reject_delete
BEFORE DELETE ON process_run_lifecycle_events
BEGIN
    SELECT RAISE(ABORT, 'process run lifecycle events are immutable');
END;

CREATE TRIGGER IF NOT EXISTS process_run_cancellations_reject_update
BEFORE UPDATE ON process_run_cancellations
BEGIN
    SELECT RAISE(ABORT, 'process run cancellations are immutable');
END;

CREATE TRIGGER IF NOT EXISTS process_run_cancellations_reject_delete
BEFORE DELETE ON process_run_cancellations
BEGIN
    SELECT RAISE(ABORT, 'process run cancellations are immutable');
END;
";

struct Journal {
    connection: Connection,
}

enum JournalAction {
    Start { started_at_unix_millis: u64 },
    Reply(ProcessRunReply),
}

struct StoredReservation {
    idempotency_key: String,
    execution_id: String,
    request_digest: String,
    request_json: Vec<u8>,
    started_at_unix_millis: i64,
}

struct StoredCancellation {
    cancellation_id: String,
    reason: String,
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

    fn apply(
        &mut self,
        request: &ProcessRunRequest,
        allow_start: bool,
    ) -> rusqlite::Result<JournalAction> {
        let request_json = canonical_request_json(request);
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
                    Ok(StoredReservation {
                        idempotency_key: row.get(0)?,
                        execution_id: row.get(1)?,
                        request_digest: row.get(2)?,
                        request_json: row.get(3)?,
                        started_at_unix_millis: row.get(4)?,
                    })
                },
            )
            .optional()?;
        if let Some(existing) = existing {
            if existing.idempotency_key != request.idempotency_key
                || existing.execution_id != request.decision_execution_id
                || existing.request_digest != request.request_digest
                || existing.request_json != request_json
            {
                transaction.commit()?;
                return Ok(JournalAction::Reply(ProcessRunReply::Conflict {
                    idempotency_key: request.idempotency_key.clone(),
                }));
            }
            let reply = apply_existing(&transaction, request, &existing)?;
            transaction.commit()?;
            return Ok(JournalAction::Reply(reply));
        }

        if request.after_sequence > 0
            || !allow_start
            || !matches!(&request.command, ProcessRuntimeCommand::Start)
        {
            transaction.commit()?;
            return Ok(JournalAction::Reply(ProcessRunReply::Absent {
                execution_id: request.decision_execution_id.clone(),
                cursor: 0,
                lifecycle_events: Vec::new(),
                lifecycle_history: Vec::new(),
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
        insert_lifecycle_event(
            &transaction,
            &request.idempotency_key,
            &ProcessLifecycleEvent::Started {
                sequence: 1,
                timestamp_unix_millis: started_at_unix_millis,
            },
        )?;
        transaction.commit()?;
        Ok(JournalAction::Start {
            started_at_unix_millis,
        })
    }

    fn complete(
        &mut self,
        request: &ProcessRunRequest,
        report: &ProcessRunReport,
    ) -> rusqlite::Result<ProcessRunReply> {
        let report_json = serde_json::to_vec(report).expect("report serializes");
        let ended_at_unix_millis = now_unix_millis();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let reservation = transaction.query_row(
            "SELECT idempotency_key, execution_id, request_digest, request_json,
                    started_at_unix_millis
             FROM process_run_reservations
             WHERE idempotency_key = ?1",
            params![request.idempotency_key],
            |row| {
                Ok(StoredReservation {
                    idempotency_key: row.get(0)?,
                    execution_id: row.get(1)?,
                    request_digest: row.get(2)?,
                    request_json: row.get(3)?,
                    started_at_unix_millis: row.get(4)?,
                })
            },
        )?;
        let completed = transaction.execute(
            "INSERT INTO process_run_reports (
                idempotency_key, report_json, ended_at_unix_millis
             )
             SELECT ?1, ?2, ?3
             WHERE NOT EXISTS (
                       SELECT 1 FROM process_run_reports WHERE idempotency_key = ?1
                   )
               AND NOT EXISTS (
                       SELECT 1 FROM process_run_cancellations WHERE idempotency_key = ?1
                   )
               AND 1 = (
                       SELECT count(*) FROM process_run_lifecycle_events
                       WHERE idempotency_key = ?1
                   )
               AND EXISTS (
                       SELECT 1 FROM process_run_lifecycle_events
                       WHERE idempotency_key = ?1 AND sequence = 1 AND kind = 'STARTED'
                   )",
            params![
                request.idempotency_key,
                report_json,
                encode_timestamp(ended_at_unix_millis),
            ],
        )?;
        let reply = if completed == 1 {
            insert_lifecycle_event(
                &transaction,
                &request.idempotency_key,
                &ProcessLifecycleEvent::Completed {
                    sequence: 2,
                    timestamp_unix_millis: ended_at_unix_millis,
                },
            )?;
            terminal_reply(&transaction, request, &reservation, false)?
                .ok_or(rusqlite::Error::QueryReturnedNoRows)?
        } else if let Some(reply) = terminal_reply(&transaction, request, &reservation, true)? {
            reply
        } else if let Some(cancellation) =
            load_cancellation(&transaction, &request.idempotency_key)?
        {
            finish_safe_stop(
                &transaction,
                request,
                &reservation,
                &cancellation,
                Some(report),
            )?
        } else {
            ProcessRunReply::Conflict {
                idempotency_key: request.idempotency_key.clone(),
            }
        };
        transaction.commit()?;
        Ok(reply)
    }

    fn has_cancellation(&self, idempotency_key: &str) -> rusqlite::Result<bool> {
        self.connection.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM process_run_cancellations WHERE idempotency_key = ?1
             )",
            params![idempotency_key],
            |row| row.get(0),
        )
    }
}

fn apply_existing(
    transaction: &Transaction<'_>,
    request: &ProcessRunRequest,
    reservation: &StoredReservation,
) -> rusqlite::Result<ProcessRunReply> {
    let cursor = lifecycle_cursor(transaction, &request.idempotency_key)?;
    if request.after_sequence > cursor {
        return Ok(ProcessRunReply::Conflict {
            idempotency_key: request.idempotency_key.clone(),
        });
    }
    if let ProcessRuntimeCommand::RequestCancel {
        cancellation_id,
        reason,
    } = &request.command
    {
        if !is_exact_text(cancellation_id) || !is_exact_text(reason) {
            return Ok(ProcessRunReply::Conflict {
                idempotency_key: request.idempotency_key.clone(),
            });
        }
        if load_cancellation(transaction, &request.idempotency_key)?.is_some_and(|existing| {
            existing.cancellation_id != *cancellation_id || existing.reason != *reason
        }) {
            return Ok(ProcessRunReply::Conflict {
                idempotency_key: request.idempotency_key.clone(),
            });
        }
    }
    if let Some(reply) = terminal_reply(transaction, request, reservation, true)? {
        return Ok(reply);
    }

    match &request.command {
        ProcessRuntimeCommand::Start => active_reply(transaction, request),
        ProcessRuntimeCommand::Observe => {
            let cancellation = load_cancellation(transaction, &request.idempotency_key)?;
            if waits_for_safe_stop(&request.idempotency_key) {
                if let Some(cancellation) = cancellation {
                    return finish_configured_safe_stop(
                        transaction,
                        request,
                        reservation,
                        &cancellation,
                    );
                }
            }
            active_reply(transaction, request)
        }
        ProcessRuntimeCommand::RequestCancel {
            cancellation_id,
            reason,
        } => {
            if let Some(cancellation) = load_cancellation(transaction, &request.idempotency_key)? {
                if waits_for_safe_stop(&request.idempotency_key) {
                    return finish_configured_safe_stop(
                        transaction,
                        request,
                        reservation,
                        &cancellation,
                    );
                }
                return active_reply(transaction, request);
            }
            let reused = transaction
                .query_row(
                    "SELECT idempotency_key
                     FROM process_run_cancellations
                     WHERE cancellation_id = ?1",
                    params![cancellation_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()?;
            if reused.is_some() {
                return Ok(ProcessRunReply::Conflict {
                    idempotency_key: request.idempotency_key.clone(),
                });
            }
            let requested_at_unix_millis = now_unix_millis();
            transaction.execute(
                "INSERT INTO process_run_cancellations (
                    idempotency_key, cancellation_id, reason, requested_at_unix_millis
                 ) VALUES (?1, ?2, ?3, ?4)",
                params![
                    request.idempotency_key,
                    cancellation_id,
                    reason,
                    encode_timestamp(requested_at_unix_millis),
                ],
            )?;
            let sequence = cursor + 1;
            insert_lifecycle_event(
                transaction,
                &request.idempotency_key,
                &ProcessLifecycleEvent::StopRequested {
                    sequence,
                    timestamp_unix_millis: requested_at_unix_millis,
                    cancellation_id: cancellation_id.clone(),
                    reason: reason.clone(),
                },
            )?;
            active_reply(transaction, request)
        }
    }
}

fn active_reply(
    transaction: &Transaction<'_>,
    request: &ProcessRunRequest,
) -> rusqlite::Result<ProcessRunReply> {
    let cursor = lifecycle_cursor(transaction, &request.idempotency_key)?;
    let (lifecycle_history, lifecycle_events) = lifecycle_history_and_suffix(
        transaction,
        &request.idempotency_key,
        request.after_sequence,
    )?;
    Ok(ProcessRunReply::Active {
        execution_id: request.decision_execution_id.clone(),
        stop_requested: load_cancellation(transaction, &request.idempotency_key)?.is_some(),
        cursor,
        lifecycle_events,
        lifecycle_history,
    })
}

fn terminal_reply(
    transaction: &Transaction<'_>,
    request: &ProcessRunRequest,
    reservation: &StoredReservation,
    replayed: bool,
) -> rusqlite::Result<Option<ProcessRunReply>> {
    let stored = transaction
        .query_row(
            "SELECT report_json, ended_at_unix_millis
             FROM process_run_reports
             WHERE idempotency_key = ?1",
            params![request.idempotency_key],
            |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let Some((report_json, ended_at_unix_millis)) = stored else {
        return Ok(None);
    };
    let report = serde_json::from_slice(&report_json).expect("stored report is valid");
    let cursor = lifecycle_cursor(transaction, &request.idempotency_key)?;
    let mut ended_at_unix_millis = decode_timestamp(ended_at_unix_millis);
    let (lifecycle_history, mut lifecycle_events) = lifecycle_history_and_suffix(
        transaction,
        &request.idempotency_key,
        request.after_sequence,
    )?;
    if request.idempotency_key == "process-drifted-safe-stop-suffix" && request.after_sequence > 0 {
        ended_at_unix_millis += 1;
        if let Some(ProcessLifecycleEvent::SafeStopped {
            timestamp_unix_millis,
            ..
        }) = lifecycle_events.last_mut()
        {
            *timestamp_unix_millis += 1;
        }
    }
    Ok(Some(ProcessRunReply::Terminal {
        report: Box::new(report),
        replayed,
        started_at_unix_millis: decode_timestamp(reservation.started_at_unix_millis),
        ended_at_unix_millis,
        cursor,
        lifecycle_events,
        lifecycle_history,
    }))
}

fn waits_for_safe_stop(idempotency_key: &str) -> bool {
    matches!(
        idempotency_key,
        "process-await-safe-stop"
            | "process-await-partial-safe-stop"
            | "process-drifted-safe-stop-suffix"
    )
}

fn partial_safe_stop_report(request: &ProcessRunRequest) -> Option<ProcessRunReport> {
    (request.idempotency_key == "process-await-partial-safe-stop")
        .then(|| simulated_prefix_through_grasp(request))
}

fn finish_configured_safe_stop(
    transaction: &Transaction<'_>,
    request: &ProcessRunRequest,
    reservation: &StoredReservation,
    cancellation: &StoredCancellation,
) -> rusqlite::Result<ProcessRunReply> {
    let partial_report = partial_safe_stop_report(request);
    finish_safe_stop(
        transaction,
        request,
        reservation,
        cancellation,
        partial_report.as_ref(),
    )
}

fn waits_for_cancellation(idempotency_key: &str) -> bool {
    matches!(
        idempotency_key,
        "process-delayed-completion-race"
            | "process-delayed-nonempty-completion-race"
            | "process-delayed-mixed-prefix-cancellation"
    )
}

fn cancellation_arrived(journal: &Journal, idempotency_key: &str) -> bool {
    for _ in 0..200 {
        if journal
            .has_cancellation(idempotency_key)
            .expect("race fixture cancellation query succeeds")
        {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn finish_safe_stop(
    transaction: &Transaction<'_>,
    request: &ProcessRunRequest,
    reservation: &StoredReservation,
    cancellation: &StoredCancellation,
    source_report: Option<&ProcessRunReport>,
) -> rusqlite::Result<ProcessRunReply> {
    let ended_at_unix_millis = now_unix_millis();
    let evidence_ref = format!(
        "fixture://{}/{}/safe-stop/{}",
        request.decision_execution_id, request.robot_id, cancellation.cancellation_id
    );
    let mut report = source_report
        .cloned()
        .unwrap_or_else(|| cancelled_report(request, &cancellation.cancellation_id, &evidence_ref));
    report.terminal = ProcessRunTerminal::Cancelled {
        cancellation_id: cancellation.cancellation_id.clone(),
        safe_stop_evidence_ref: evidence_ref.clone(),
    };
    let report_json = serde_json::to_vec(&report).expect("cancelled report serializes");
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
    let sequence = lifecycle_cursor(transaction, &request.idempotency_key)? + 1;
    insert_lifecycle_event(
        transaction,
        &request.idempotency_key,
        &ProcessLifecycleEvent::SafeStopped {
            sequence,
            timestamp_unix_millis: ended_at_unix_millis,
            cancellation_id: cancellation.cancellation_id.clone(),
            evidence_ref,
        },
    )?;
    terminal_reply(transaction, request, reservation, false)?
        .ok_or(rusqlite::Error::QueryReturnedNoRows)
}

fn load_cancellation(
    transaction: &Transaction<'_>,
    idempotency_key: &str,
) -> rusqlite::Result<Option<StoredCancellation>> {
    transaction
        .query_row(
            "SELECT cancellation_id, reason
             FROM process_run_cancellations
             WHERE idempotency_key = ?1",
            params![idempotency_key],
            |row| {
                Ok(StoredCancellation {
                    cancellation_id: row.get(0)?,
                    reason: row.get(1)?,
                })
            },
        )
        .optional()
}

fn lifecycle_cursor(transaction: &Transaction<'_>, idempotency_key: &str) -> rusqlite::Result<u64> {
    transaction
        .query_row(
            "SELECT COALESCE(max(sequence), 0)
             FROM process_run_lifecycle_events
             WHERE idempotency_key = ?1",
            params![idempotency_key],
            |row| row.get::<_, i64>(0),
        )
        .map(decode_timestamp)
}

fn lifecycle_events(
    transaction: &Transaction<'_>,
    idempotency_key: &str,
    after_sequence: u64,
) -> rusqlite::Result<Vec<ProcessLifecycleEvent>> {
    let mut statement = transaction.prepare(
        "SELECT sequence, kind, occurred_at_unix_millis,
                cancellation_id, reason, evidence_ref
         FROM process_run_lifecycle_events
         WHERE idempotency_key = ?1 AND sequence > ?2
         ORDER BY sequence",
    )?;
    let events = statement
        .query_map(
            params![idempotency_key, encode_timestamp(after_sequence)],
            |row| {
                let sequence = decode_timestamp(row.get::<_, i64>(0)?);
                let timestamp_unix_millis = decode_timestamp(row.get::<_, i64>(2)?);
                let cancellation_id = row.get::<_, Option<String>>(3)?;
                let reason = row.get::<_, Option<String>>(4)?;
                let evidence_ref = row.get::<_, Option<String>>(5)?;
                Ok(match row.get::<_, String>(1)?.as_str() {
                    "STARTED" => ProcessLifecycleEvent::Started {
                        sequence,
                        timestamp_unix_millis,
                    },
                    "COMPLETED" => ProcessLifecycleEvent::Completed {
                        sequence,
                        timestamp_unix_millis,
                    },
                    "STOP_REQUESTED" => ProcessLifecycleEvent::StopRequested {
                        sequence,
                        timestamp_unix_millis,
                        cancellation_id: cancellation_id.expect("stop request has cancellation ID"),
                        reason: reason.expect("stop request has reason"),
                    },
                    "SAFE_STOPPED" => ProcessLifecycleEvent::SafeStopped {
                        sequence,
                        timestamp_unix_millis,
                        cancellation_id: cancellation_id.expect("safe stop has cancellation ID"),
                        evidence_ref: evidence_ref.expect("safe stop has evidence"),
                    },
                    _ => unreachable!("journal schema restricts lifecycle kinds"),
                })
            },
        )?
        .collect();
    events
}

fn lifecycle_history_and_suffix(
    transaction: &Transaction<'_>,
    idempotency_key: &str,
    after_sequence: u64,
) -> rusqlite::Result<(Vec<ProcessLifecycleEvent>, Vec<ProcessLifecycleEvent>)> {
    let history = lifecycle_events(transaction, idempotency_key, 0)?;
    let suffix = lifecycle_events(transaction, idempotency_key, after_sequence)?;
    Ok((history, suffix))
}

fn insert_lifecycle_event(
    transaction: &Transaction<'_>,
    idempotency_key: &str,
    event: &ProcessLifecycleEvent,
) -> rusqlite::Result<()> {
    let (sequence, kind, timestamp, cancellation_id, reason, evidence_ref) = match event {
        ProcessLifecycleEvent::Started {
            sequence,
            timestamp_unix_millis,
        } => (
            *sequence,
            "STARTED",
            *timestamp_unix_millis,
            None,
            None,
            None,
        ),
        ProcessLifecycleEvent::Completed {
            sequence,
            timestamp_unix_millis,
        } => (
            *sequence,
            "COMPLETED",
            *timestamp_unix_millis,
            None,
            None,
            None,
        ),
        ProcessLifecycleEvent::StopRequested {
            sequence,
            timestamp_unix_millis,
            cancellation_id,
            reason,
        } => (
            *sequence,
            "STOP_REQUESTED",
            *timestamp_unix_millis,
            Some(cancellation_id.as_str()),
            Some(reason.as_str()),
            None,
        ),
        ProcessLifecycleEvent::SafeStopped {
            sequence,
            timestamp_unix_millis,
            cancellation_id,
            evidence_ref,
        } => (
            *sequence,
            "SAFE_STOPPED",
            *timestamp_unix_millis,
            Some(cancellation_id.as_str()),
            None,
            Some(evidence_ref.as_str()),
        ),
    };
    transaction.execute(
        "INSERT INTO process_run_lifecycle_events (
            idempotency_key, sequence, kind, occurred_at_unix_millis,
            cancellation_id, reason, evidence_ref
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            idempotency_key,
            encode_timestamp(sequence),
            kind,
            encode_timestamp(timestamp),
            cancellation_id,
            reason,
            evidence_ref,
        ],
    )?;
    Ok(())
}

fn canonical_request_json(request: &ProcessRunRequest) -> Vec<u8> {
    let mut canonical = request.clone();
    canonical.command = ProcessRuntimeCommand::Start;
    canonical.after_sequence = 0;
    serde_json::to_vec(&canonical).expect("canonical request serializes")
}

fn is_exact_text(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.contains('\0')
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

    let mut report = completed_report(request, events);
    if report.idempotency_key == "process-wrong-identity" {
        report.target_binding_hash.push_str("-wrong");
    }
    report
}

fn simulated_prefix_through_grasp(request: &ProcessRunRequest) -> ProcessRunReport {
    let mut report = simulate(request);
    let first_unstarted_step = report
        .events
        .iter()
        .position(|event| matches!(event, RobotRunEvent::Step { slot, .. } if slot == "navigate"))
        .unwrap_or(report.events.len());
    report.events.truncate(first_unstarted_step);
    report
}

fn simulated_mixed_observation_prefix(request: &ProcessRunRequest) -> ProcessRunReport {
    let mut report = simulate(request);
    report.events.truncate(1);
    if let Some(RobotRunEvent::Step { observations, .. }) = report.events.first_mut() {
        if let Some(mut unmapped) = observations.first().cloned() {
            "engram.sim.unmapped.v0".clone_into(&mut unmapped.schema);
            observations.push(unmapped);
        }
    }
    report
}

fn completed_report(request: &ProcessRunRequest, events: Vec<RobotRunEvent>) -> ProcessRunReport {
    ProcessRunReport {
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
        terminal: ProcessRunTerminal::Completed,
        events,
    }
}

fn cancelled_report(
    request: &ProcessRunRequest,
    cancellation_id: &str,
    evidence_ref: &str,
) -> ProcessRunReport {
    ProcessRunReport {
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
        terminal: ProcessRunTerminal::Cancelled {
            cancellation_id: cancellation_id.to_owned(),
            safe_stop_evidence_ref: evidence_ref.to_owned(),
        },
        events: Vec::new(),
    }
}

fn report_after_start(
    request: &ProcessRunRequest,
    cancellation_detected: bool,
) -> ProcessRunReport {
    if cancellation_detected && request.idempotency_key == "process-delayed-completion-race" {
        completed_report(request, Vec::new())
    } else if cancellation_detected
        && request.idempotency_key == "process-delayed-mixed-prefix-cancellation"
    {
        simulated_mixed_observation_prefix(request)
    } else if cancellation_detected
        && request.idempotency_key == "process-delayed-nonempty-completion-race"
    {
        simulated_prefix_through_grasp(request)
    } else {
        simulate(request)
    }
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
            .apply(&request, !reconcile_only)
            .expect("lifecycle transaction commits")
        {
            JournalAction::Start {
                started_at_unix_millis,
            } => started_at_unix_millis,
            JournalAction::Reply(reply) => {
                serde_json::to_writer(io::stdout().lock(), &reply)
                    .expect("lifecycle reply serializes");
                return;
            }
        }
    } else if reconcile_only || !matches!(&request.command, ProcessRuntimeCommand::Start) {
        let reply = ProcessRunReply::Absent {
            execution_id: request.decision_execution_id.clone(),
            cursor: 0,
            lifecycle_events: Vec::new(),
            lifecycle_history: Vec::new(),
        };
        serde_json::to_writer(io::stdout().lock(), &reply).expect("absent reply serializes");
        return;
    } else {
        now_unix_millis()
    };
    let started_event = ProcessLifecycleEvent::Started {
        sequence: 1,
        timestamp_unix_millis: started_at_unix_millis,
    };
    if waits_for_safe_stop(&request.idempotency_key) {
        let lifecycle_history = vec![started_event.clone()];
        let reply = ProcessRunReply::Active {
            execution_id: request.decision_execution_id.clone(),
            stop_requested: false,
            cursor: 1,
            lifecycle_events: vec![started_event],
            lifecycle_history,
        };
        serde_json::to_writer(io::stdout().lock(), &reply).expect("active reply serializes");
        return;
    }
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
    let cancellation_detected = waits_for_cancellation(&request.idempotency_key)
        && journal
            .as_ref()
            .is_some_and(|journal| cancellation_arrived(journal, &request.idempotency_key));

    let report = report_after_start(&request, cancellation_detected);

    let reply = if let Some(journal) = &mut journal {
        journal
            .complete(&request, &report)
            .expect("terminal report transaction commits")
    } else {
        let ended_at_unix_millis = now_unix_millis();
        let lifecycle_history = vec![
            started_event,
            ProcessLifecycleEvent::Completed {
                sequence: 2,
                timestamp_unix_millis: ended_at_unix_millis,
            },
        ];
        ProcessRunReply::Terminal {
            report: Box::new(report),
            replayed: false,
            started_at_unix_millis,
            ended_at_unix_millis,
            cursor: 2,
            lifecycle_events: lifecycle_history.clone(),
            lifecycle_history,
        }
    };
    if request.idempotency_key == "process-exit-after-complete" {
        std::process::exit(18);
    }
    serde_json::to_writer(io::stdout().lock(), &reply).expect("fixture reply serializes");
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn request(command: ProcessRuntimeCommand, after_sequence: u64) -> ProcessRunRequest {
        let mut request = ProcessRunRequest {
            protocol_version: "engram.execution.process.v2".to_owned(),
            request_digest: String::new(),
            idempotency_key: "process-await-safe-stop".to_owned(),
            decision_execution_id: "01989abc-0000-7000-8000-000000000639".to_owned(),
            decision_snapshot_hash: "snapshot".to_owned(),
            procedure_id: "procedure".to_owned(),
            procedure_version: "v1".to_owned(),
            source_procedure_hash: "a".repeat(64),
            target_binding_hash: "b".repeat(64),
            robot_id: "robot_b".to_owned(),
            robot_manifest_version: "manifest-b9".to_owned(),
            adapter_id: "engram-sim/process-fixture".to_owned(),
            adapter_version: "v2".to_owned(),
            target_document: "{}".to_owned(),
            steps: Vec::new(),
            failure_recovery: BTreeMap::new(),
            command,
            after_sequence,
        };
        request
            .seal_request_digest()
            .expect("fixture request digest seals");
        request
    }

    #[test]
    fn identical_cancel_retry_observes_safe_stop_without_weakening_first_acknowledgement() {
        let connection = Connection::open_in_memory().expect("in-memory journal opens");
        connection
            .execute_batch(JOURNAL_SCHEMA)
            .expect("journal schema applies");
        let mut journal = Journal { connection };

        assert!(matches!(
            journal
                .apply(&request(ProcessRuntimeCommand::Start, 0), true)
                .expect("run starts"),
            JournalAction::Start { .. }
        ));

        let cancellation_id = "01989abc-0000-7000-8000-000000000640";
        let first = journal
            .apply(
                &request(
                    ProcessRuntimeCommand::RequestCancel {
                        cancellation_id: cancellation_id.to_owned(),
                        reason: "operator_requested".to_owned(),
                    },
                    1,
                ),
                false,
            )
            .expect("first cancellation commits");
        assert!(matches!(
            first,
            JournalAction::Reply(ProcessRunReply::Active {
                stop_requested: true,
                cursor: 2,
                ..
            })
        ));

        let drift = journal
            .apply(
                &request(
                    ProcessRuntimeCommand::RequestCancel {
                        cancellation_id: cancellation_id.to_owned(),
                        reason: "different_reason".to_owned(),
                    },
                    0,
                ),
                false,
            )
            .expect("drift is handled");
        assert!(matches!(
            drift,
            JournalAction::Reply(ProcessRunReply::Conflict { .. })
        ));

        let retry = journal
            .apply(
                &request(
                    ProcessRuntimeCommand::RequestCancel {
                        cancellation_id: cancellation_id.to_owned(),
                        reason: "operator_requested".to_owned(),
                    },
                    0,
                ),
                false,
            )
            .expect("identical cancellation retry reconciles");
        assert!(matches!(
            retry,
            JournalAction::Reply(ProcessRunReply::Terminal {
                replayed: false,
                cursor: 3,
                lifecycle_events,
                ..
            }) if matches!(
                lifecycle_events.as_slice(),
                [
                    ProcessLifecycleEvent::Started { sequence: 1, .. },
                    ProcessLifecycleEvent::StopRequested { sequence: 2, .. },
                    ProcessLifecycleEvent::SafeStopped {
                        sequence: 3,
                        cancellation_id: observed_id,
                        ..
                    }
                ] if observed_id == cancellation_id
            )
        ));
    }
}
