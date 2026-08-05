#![forbid(unsafe_code)]

//! Prototype `SQLite` edge event ledger.
//!
//! This module is deliberately only a storage seam. [`LedgerEvent`] must be
//! populated from an already validated `EventEnvelope`; hash, signature, and
//! durable-admission verification remain the caller's responsibility.
//! [`AppendOutcome::Accepted`] means only that the local transaction committed.
//! Crash injection, concurrent writers, disk-full behavior, encryption,
//! migrations, and release compatibility remain deferred; M1-003 stays TODO.
//! Causal/world-time ordering and durable checkpoints remain deferred; M1-008
//! stays TODO.

use std::path::Path;

use rusqlite::types::Type;
use rusqlite::{params, Connection, TransactionBehavior};

const SCHEMA: &str = r"
CREATE TABLE IF NOT EXISTS edge_events (
    event_id BLOB PRIMARY KEY CHECK (length(event_id) = 16),
    robot_id BLOB NOT NULL CHECK (length(robot_id) = 16),
    robot_boot_id BLOB NOT NULL CHECK (length(robot_boot_id) = 16),
    source_sequence TEXT NOT NULL CHECK (
        length(source_sequence) = 20
        AND source_sequence NOT GLOB '*[^0-9]*'
    ),
    protobuf BLOB NOT NULL CHECK (length(protobuf) > 0),
    UNIQUE (robot_id, robot_boot_id, source_sequence)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER IF NOT EXISTS edge_events_reject_update
BEFORE UPDATE ON edge_events
BEGIN
    SELECT RAISE(ABORT, 'edge_events is append-only');
END;

CREATE TRIGGER IF NOT EXISTS edge_events_reject_delete
BEFORE DELETE ON edge_events
BEGIN
    SELECT RAISE(ABORT, 'edge_events is append-only');
END;
";

/// Indexed identity and exact Protobuf bytes supplied by the admission caller.
#[derive(Clone, Copy, Debug)]
pub struct LedgerEvent<'a> {
    /// Globally unique event UUID bytes.
    pub event_id: &'a [u8],
    /// Robot UUID bytes.
    pub robot_id: &'a [u8],
    /// Robot boot/session UUID bytes.
    pub robot_boot_id: &'a [u8],
    /// Monotonic sequence within the robot boot/session.
    pub source_sequence: u64,
    /// Exact validated `EventEnvelope` wire bytes.
    pub protobuf: &'a [u8],
}

/// One event read from the local ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredEvent {
    /// Globally unique event UUID bytes.
    pub event_id: Vec<u8>,
    /// Robot UUID bytes.
    pub robot_id: Vec<u8>,
    /// Robot boot/session UUID bytes.
    pub robot_boot_id: Vec<u8>,
    /// Monotonic sequence within the robot boot/session.
    pub source_sequence: u64,
    /// Exact validated `EventEnvelope` wire bytes.
    pub protobuf: Vec<u8>,
}

/// One deterministic source-sequence replay and its resumable receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    /// Stored events, including their exact validated envelope bytes.
    pub events: Vec<StoredEvent>,
    /// Last emitted source sequence, or the supplied checkpoint when empty.
    pub checkpoint: Option<u64>,
}

/// Result of one committed append attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendOutcome {
    /// A new row was committed.
    Accepted,
    /// The event ID or robot/boot/source-sequence identity already existed.
    Duplicate,
}

/// A local `SQLite` event ledger.
pub struct EdgeLedger {
    connection: Connection,
}

impl EdgeLedger {
    /// Opens or creates a `SQLite` ledger in WAL mode.
    ///
    /// # Errors
    ///
    /// Returns the underlying `SQLite` error when the database cannot be opened
    /// or initialized.
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self { connection })
    }

    /// Commits an event and reports either a new append or an idempotent duplicate.
    ///
    /// # Errors
    ///
    /// Returns the underlying `SQLite` error when validation by the table or the
    /// explicit transaction fails.
    pub fn append(&mut self, event: LedgerEvent<'_>) -> rusqlite::Result<AppendOutcome> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let inserted = transaction.execute(
            "INSERT INTO edge_events (
                event_id, robot_id, robot_boot_id, source_sequence, protobuf
             ) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO NOTHING",
            params![
                event.event_id,
                event.robot_id,
                event.robot_boot_id,
                encode_sequence(event.source_sequence),
                event.protobuf,
            ],
        )?;
        transaction.commit()?;

        Ok(if inserted == 1 {
            AppendOutcome::Accepted
        } else {
            AppendOutcome::Duplicate
        })
    }

    /// Replays one boot session after an exclusive source-sequence checkpoint.
    ///
    /// # Errors
    ///
    /// Returns the underlying `SQLite` error when the query fails or a stored
    /// source sequence is malformed.
    pub fn read_boot(
        &self,
        robot_id: &[u8],
        robot_boot_id: &[u8],
        resume_after: Option<u64>,
    ) -> rusqlite::Result<Replay> {
        let mut statement = self.connection.prepare(
            "SELECT event_id, robot_id, robot_boot_id, source_sequence, protobuf
             FROM edge_events
             WHERE robot_id = ?1 AND robot_boot_id = ?2
               AND (?3 IS NULL OR source_sequence > ?3)
             ORDER BY source_sequence ASC",
        )?;

        let events: Vec<StoredEvent> = statement
            .query_map(
                params![robot_id, robot_boot_id, resume_after.map(encode_sequence)],
                |row| {
                    let encoded_sequence: String = row.get(3)?;
                    let source_sequence = encoded_sequence.parse().map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(3, Type::Text, Box::new(error))
                    })?;
                    Ok(StoredEvent {
                        event_id: row.get(0)?,
                        robot_id: row.get(1)?,
                        robot_boot_id: row.get(2)?,
                        source_sequence,
                        protobuf: row.get(4)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?;
        let checkpoint = events
            .last()
            .map_or(resume_after, |event| Some(event.source_sequence));
        Ok(Replay { events, checkpoint })
    }
}

fn encode_sequence(source_sequence: u64) -> String {
    format!("{source_sequence:020}")
}
