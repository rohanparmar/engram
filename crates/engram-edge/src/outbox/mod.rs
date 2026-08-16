//! Durable event upload scheduling over the robot-local edge ledger.
//!
//! The ledger's version-2 migration owns the queue, initial backfill, and
//! monotonic triggers. [`EventOutbox::open`] only validates that contract.
//! Upload attempts remain retryable facts in memory, not durable milestones.
//! Until M3-001 accepts an exact Hub receipt, production acknowledgement stays
//! fail closed. The append-only event ledger also makes physical reclaim
//! unavailable in this task.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::path::Path;
use std::time::Duration;

use rusqlite::ffi::ErrorCode;
use rusqlite::params;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};

use crate::sync::protocol::LocalSyncScope;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const LOCAL_DEVELOPMENT_SCOPE: &str = "LOCAL_DEVELOPMENT_ONLY";
const V1_MIGRATION_ID: &str = "engram.edge-event-ledger/0001-local-candidate";
const V2_MIGRATION_ID: &str = "engram.edge-offline-queues/0002-local-candidate";
#[cfg(test)]
const V3_MIGRATION_ID: &str = "engram.edge-sync-durability/0003-local-candidate";
#[cfg(test)]
const V4_MIGRATION_ID: &str = "engram.edge-evidence-sync-descriptor/0004-local-candidate";
#[cfg(test)]
const V5_MIGRATION_ID: &str = "engram.edge-evidence-upload-attempts/0005-local-candidate";
const OUTBOX_TABLE: &str = "edge_event_outbox_v1";
const REQUIRED_TRIGGERS: [&str; 4] = [
    "edge_event_outbox_enqueue_v1",
    "edge_event_outbox_no_delete_v1",
    "edge_event_outbox_identity_immutable_v1",
    "edge_event_outbox_ack_monotonic_v1",
];

/// Maximum number of event envelopes returned or reconciled in one operation.
pub const MAX_EVENT_BATCH: usize = 64;
/// Maximum number of unresolved events reported in one runtime observation.
pub const MAX_RUNTIME_OBSERVATION_EVENTS: usize = 16_384;

/// Explicit retained-event thresholds supplied by daemon configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutboxLimits {
    max_retained_events: u64,
    max_retained_bytes: u64,
}

impl OutboxLimits {
    /// Constructs non-zero thresholds representable by `SQLite` counters.
    ///
    /// # Errors
    ///
    /// Returns [`OutboxError::InvalidLimit`] for zero or oversized values.
    pub fn new(max_retained_events: u64, max_retained_bytes: u64) -> Result<Self, OutboxError> {
        if max_retained_events == 0
            || max_retained_bytes == 0
            || max_retained_events > i64::MAX as u64
            || max_retained_bytes > i64::MAX as u64
        {
            return Err(OutboxError::InvalidLimit);
        }
        Ok(Self {
            max_retained_events,
            max_retained_bytes,
        })
    }
}

/// Durable acknowledgement authority for one immutable local event.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventAcknowledgement {
    /// No accepted Hub receipt exists, so the event remains retryable.
    AwaitingAcceptedHubReceipt,
    /// Test mechanics recorded a receipt that carries no production authority.
    LocalDevelopmentOnly,
}

/// Durable facts for one immutable local event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EventMilestones {
    /// The immutable event and outbox row are locally durable.
    pub locally_durable: bool,
    /// The exact authority, if any, behind the durable acknowledgement fact.
    pub acknowledgement: EventAcknowledgement,
    /// Physical reclaim is unavailable while the event ledger is append-only.
    pub reclaimable: bool,
}

/// One exact event envelope from the scheduler's highest-priority event lane.
#[derive(Clone, Eq, PartialEq)]
pub struct QueuedEvent {
    /// Stable local queue order.
    pub queue_order: i64,
    /// Exact event identifier bytes.
    pub event_id: [u8; 16],
    /// Numeric retention class stored on the immutable ledger event.
    pub retention_class: i32,
    /// Exact validated `EventEnvelope` wire bytes stored by the ledger.
    pub protobuf: Vec<u8>,
}

impl std::fmt::Debug for QueuedEvent {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QueuedEvent")
            .field("queue_order", &self.queue_order)
            .field("event_id", &"<redacted>")
            .field("retention_class", &self.retention_class)
            .field("protobuf_bytes", &self.protobuf.len())
            .finish_non_exhaustive()
    }
}

/// Exact current storage usage contributing to disk pressure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutboxUsage {
    /// Number of locally retained event envelopes.
    pub retained_events: u64,
    /// Aggregate exact envelope bytes present in the append-only ledger.
    pub retained_bytes: u64,
}

/// Configured disk-pressure classification. Degradation never deletes events.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutboxPressure {
    /// Both configured thresholds have remaining headroom.
    Normal(OutboxUsage),
    /// At least one configured threshold has been reached.
    Degraded(OutboxUsage),
}

/// Result of one bounded repair of ledger rows missing from the outbox.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reconciliation {
    /// Number of missing rows inserted by this operation.
    pub enqueued: usize,
    /// Whether another bounded reconciliation pass is required.
    pub remaining: bool,
}

/// Stable, redacted event-outbox failure classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutboxError {
    /// A configured threshold or bounded operation size is invalid.
    InvalidLimit,
    /// The shared ledger is not at the required version-2 migration.
    MigrationUnavailable,
    /// The shared migration or queue structure conflicts with this implementation.
    SchemaMismatch,
    /// The requested event is not represented in the durable outbox.
    MissingEvent,
    /// M3-001 has not supplied an accepted exact Hub durability receipt.
    HubDurabilityAuthorityUnavailable,
    /// An exact acknowledgement conflicts with the already-recorded receipt.
    HubReceiptConflict,
    /// Another `SQLite` writer held the queue beyond the bounded timeout.
    Busy,
    /// The scoped runtime-observation backlog exceeded its bounded report size.
    UsageLimitExceeded,
    /// The filesystem could not durably extend the queue.
    DiskFull,
    /// `SQLite` reported corrupt or non-database storage.
    StorageCorrupt,
    /// Another durable storage operation failed.
    StorageFailure,
}

impl OutboxError {
    /// Stable machine-readable failure code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidLimit => "INVALID_LIMIT",
            Self::MigrationUnavailable => "MIGRATION_UNAVAILABLE",
            Self::SchemaMismatch => "SCHEMA_MISMATCH",
            Self::MissingEvent => "MISSING_EVENT",
            Self::HubDurabilityAuthorityUnavailable => "HUB_DURABILITY_AUTHORITY_UNAVAILABLE",
            Self::HubReceiptConflict => "HUB_RECEIPT_CONFLICT",
            Self::Busy => "BUSY",
            Self::UsageLimitExceeded => "USAGE_LIMIT_EXCEEDED",
            Self::DiskFull => "DISK_FULL",
            Self::StorageCorrupt => "STORAGE_CORRUPT",
            Self::StorageFailure => "STORAGE_FAILURE",
        }
    }
}

impl Display for OutboxError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl Error for OutboxError {}

impl From<rusqlite::Error> for OutboxError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::DiskFull) => Self::DiskFull,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::StorageCorrupt,
            _ => Self::StorageFailure,
        }
    }
}

/// A validate-only handle over the ledger-owned durable event outbox.
pub struct EventOutbox {
    connection: Connection,
}

impl EventOutbox {
    /// Opens an already-migrated edge ledger without creating or changing schema.
    ///
    /// Callers first open the same path through `engram_ledger::EdgeLedger` so
    /// its real version-2 migration has committed.
    ///
    /// # Errors
    ///
    /// Returns [`OutboxError::MigrationUnavailable`] when version 2 is absent,
    /// [`OutboxError::SchemaMismatch`] for an incompatible queue contract, or a
    /// stable storage failure for an inaccessible database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, OutboxError> {
        let path = path.as_ref();
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.pragma_update(None, "foreign_keys", true)?;

        let journal_mode: String =
            connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(OutboxError::SchemaMismatch);
        }
        validate_schema(&connection)?;
        engram_ledger::validate_existing_offline_queue_schema(path)
            .map_err(|error| map_ledger_validation_error(&error))?;
        Ok(Self { connection })
    }

    /// Counts exact production-eligible Event envelopes for one local Sync
    /// Scope without classifying pressure.
    ///
    /// A local-development-only acknowledgement is not Hub durability
    /// authority, so the scheduler and this backlog both retain that Event
    /// until an accepted production receipt exists.
    ///
    /// # Errors
    ///
    /// Returns `UsageLimitExceeded` above 16,384 scoped rows, the underlying
    /// storage error, or `StorageCorrupt` when a count or byte total cannot be
    /// represented safely.
    pub fn usage(&self, scope: &LocalSyncScope) -> Result<OutboxUsage, OutboxError> {
        let tenant_id = scope.tenant_id();
        let site_id = scope.site_id();
        let robot_id = scope.robot_id();
        let robot_boot_id = scope.robot_boot_id();
        let mut statement = self.connection.prepare(
            "SELECT length(event.protobuf)
             FROM edge_event_outbox_v1 AS queued
             JOIN edge_events_v1 AS event ON event.event_id = queued.event_id
             WHERE (queued.ack_receipt_id IS NULL
                    OR queued.ack_scope = 'LOCAL_DEVELOPMENT_ONLY')
               AND event.tenant_id = ?1
               AND event.site_id = ?2
               AND event.robot_id = ?3
               AND event.robot_boot_id = ?4
             ORDER BY queued.queue_order
             LIMIT ?5",
        )?;
        let mut rows = statement.query(params![
            tenant_id.as_slice(),
            site_id.as_slice(),
            robot_id.as_slice(),
            robot_boot_id.as_slice(),
            i64::try_from(MAX_RUNTIME_OBSERVATION_EVENTS + 1)
                .map_err(|_| OutboxError::InvalidLimit)?,
        ])?;
        let mut retained_events = 0_usize;
        let mut retained_bytes = 0_u64;
        while let Some(row) = rows.next()? {
            retained_events = retained_events
                .checked_add(1)
                .ok_or(OutboxError::StorageCorrupt)?;
            if retained_events > MAX_RUNTIME_OBSERVATION_EVENTS {
                return Err(OutboxError::UsageLimitExceeded);
            }
            let event_bytes: i64 = row.get(0)?;
            let event_bytes: u64 = event_bytes
                .try_into()
                .map_err(|_| OutboxError::StorageCorrupt)?;
            retained_bytes = retained_bytes
                .checked_add(event_bytes)
                .ok_or(OutboxError::StorageCorrupt)?;
        }
        Ok(OutboxUsage {
            retained_events: retained_events
                .try_into()
                .map_err(|_| OutboxError::StorageCorrupt)?,
            retained_bytes,
        })
    }

    /// Repairs at most `max_events` pre-trigger or crash-gap ledger rows.
    ///
    /// Normal appends are enqueued atomically by the migration-owned trigger.
    /// This bounded deterministic pass never removes or rewrites queue facts.
    ///
    /// # Errors
    ///
    /// Returns [`OutboxError::InvalidLimit`] outside `1..=64`, or a stable
    /// storage failure if the transaction cannot commit.
    pub fn reconcile_durable_events(
        &mut self,
        max_events: usize,
    ) -> Result<Reconciliation, OutboxError> {
        let limit = bounded_limit(max_events)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let enqueued = transaction.execute(
            "INSERT OR IGNORE INTO edge_event_outbox_v1 (event_id)
             SELECT event_id
             FROM edge_events_v1 AS event
             WHERE NOT EXISTS (
                 SELECT 1
                 FROM edge_event_outbox_v1 AS queued
                 WHERE queued.event_id = event.event_id
             )
             ORDER BY recorded_at_seconds,
                      recorded_at_nanos,
                      robot_id,
                      robot_boot_id,
                      source_sequence,
                      event_id
             LIMIT ?1",
            [limit],
        )?;
        let remaining = transaction.query_row(
            "SELECT EXISTS (
                 SELECT 1
                 FROM edge_events_v1 AS event
                 WHERE NOT EXISTS (
                     SELECT 1
                     FROM edge_event_outbox_v1 AS queued
                     WHERE queued.event_id = event.event_id
                 )
             )",
            [],
            |row| row.get::<_, bool>(0),
        )?;
        transaction.commit()?;
        Ok(Reconciliation {
            enqueued,
            remaining,
        })
    }

    /// Returns the bounded, stable-order event lane that precedes evidence.
    ///
    /// An event remains eligible after every upload attempt until an accepted
    /// exact per-item Hub receipt is durable locally. A scheduler must exhaust a
    /// non-empty result before selecting evidence.
    ///
    /// # Errors
    ///
    /// Returns [`OutboxError::InvalidLimit`] outside `1..=64`, corrupt storage
    /// for malformed identifiers, or a stable `SQLite` failure.
    pub fn next_eligible_events(&self, max_events: usize) -> Result<Vec<QueuedEvent>, OutboxError> {
        let limit = bounded_limit(max_events)?;
        let mut statement = self.connection.prepare(
            "SELECT queued.queue_order,
                    queued.event_id,
                    event.retention_class,
                    event.protobuf
             FROM edge_event_outbox_v1 AS queued
             JOIN edge_events_v1 AS event ON event.event_id = queued.event_id
             WHERE queued.ack_receipt_id IS NULL
                OR queued.ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
             ORDER BY queued.queue_order
             LIMIT ?1",
        )?;
        let mut rows = statement.query([limit])?;
        let mut events = Vec::new();
        while let Some(row) = rows.next()? {
            let event_id: Vec<u8> = row.get(1)?;
            events.push(QueuedEvent {
                queue_order: row.get(0)?,
                event_id: event_id
                    .try_into()
                    .map_err(|_| OutboxError::StorageCorrupt)?,
                retention_class: row.get(2)?,
                protobuf: row.get(3)?,
            });
        }
        Ok(events)
    }

    /// Rejects production acknowledgement until M3-001 accepts an exact,
    /// item-bound Hub durability receipt contract.
    ///
    /// The opaque identifier is deliberately not interpreted as authority. No
    /// database read or mutation occurs.
    ///
    /// # Errors
    ///
    /// Always returns [`OutboxError::HubDurabilityAuthorityUnavailable`].
    pub fn record_hub_durability_receipt(
        &mut self,
        _event_id: [u8; 16],
        _unverified_receipt_id: [u8; 16],
    ) -> Result<(), OutboxError> {
        Err(OutboxError::HubDurabilityAuthorityUnavailable)
    }

    /// Reads the current durable facts for one queued event.
    ///
    /// # Errors
    ///
    /// Returns [`OutboxError::MissingEvent`] or a stable `SQLite` failure.
    pub fn milestones(&self, event_id: [u8; 16]) -> Result<EventMilestones, OutboxError> {
        let (acknowledged, scope): (bool, Option<String>) = self
            .connection
            .query_row(
                "SELECT ack_receipt_id IS NOT NULL, ack_scope
                 FROM edge_event_outbox_v1
                 WHERE event_id = ?1",
                [event_id.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(OutboxError::MissingEvent)?;
        let acknowledgement = match (acknowledged, scope.as_deref()) {
            (false, None) => EventAcknowledgement::AwaitingAcceptedHubReceipt,
            (true, Some(LOCAL_DEVELOPMENT_SCOPE)) => EventAcknowledgement::LocalDevelopmentOnly,
            _ => return Err(OutboxError::StorageCorrupt),
        };
        Ok(EventMilestones {
            locally_durable: true,
            acknowledgement,
            reclaimable: false,
        })
    }

    /// Classifies configured disk pressure without deleting or rewriting data.
    ///
    /// # Errors
    ///
    /// Returns a stable `SQLite` failure if exact usage cannot be counted.
    pub fn pressure(&self, limits: OutboxLimits) -> Result<OutboxPressure, OutboxError> {
        let (retained_events, retained_bytes): (i64, i64) = self.connection.query_row(
            "SELECT count(*), coalesce(sum(length(event.protobuf)), 0)
             FROM edge_event_outbox_v1 AS queued
             JOIN edge_events_v1 AS event ON event.event_id = queued.event_id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let usage = OutboxUsage {
            retained_events: retained_events
                .try_into()
                .map_err(|_| OutboxError::StorageCorrupt)?,
            retained_bytes: retained_bytes
                .try_into()
                .map_err(|_| OutboxError::StorageCorrupt)?,
        };
        if usage.retained_events >= limits.max_retained_events
            || usage.retained_bytes >= limits.max_retained_bytes
        {
            Ok(OutboxPressure::Degraded(usage))
        } else {
            Ok(OutboxPressure::Normal(usage))
        }
    }

    #[cfg(test)]
    fn record_hub_durability_local_development_only(
        &mut self,
        proof: &LocalDevelopmentOnlyHubDurabilityProof,
    ) -> Result<(), OutboxError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<(Option<Vec<u8>>, Option<String>)> = transaction
            .query_row(
                "SELECT ack_receipt_id, ack_scope
                 FROM edge_event_outbox_v1
                 WHERE event_id = ?1",
                [proof.event_id.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match existing {
            None => Err(OutboxError::MissingEvent),
            Some((Some(receipt), Some(scope)))
                if receipt == proof.receipt_id
                    && scope == LocalDevelopmentOnlyHubDurabilityProof::SCOPE =>
            {
                transaction.commit()?;
                Ok(())
            }
            Some((Some(_), Some(_))) => Err(OutboxError::HubReceiptConflict),
            Some((None, None)) => {
                transaction.execute(
                    "UPDATE edge_event_outbox_v1
                     SET ack_receipt_id = ?2, ack_scope = ?3
                     WHERE event_id = ?1 AND ack_receipt_id IS NULL",
                    params![
                        proof.event_id.as_slice(),
                        proof.receipt_id.as_slice(),
                        LocalDevelopmentOnlyHubDurabilityProof::SCOPE
                    ],
                )?;
                transaction.commit()?;
                Ok(())
            }
            Some(_) => Err(OutboxError::StorageCorrupt),
        }
    }
}

fn bounded_limit(max_events: usize) -> Result<i64, OutboxError> {
    if max_events == 0 || max_events > MAX_EVENT_BATCH {
        return Err(OutboxError::InvalidLimit);
    }
    i64::try_from(max_events).map_err(|_| OutboxError::InvalidLimit)
}

fn map_ledger_validation_error(error: &engram_ledger::LedgerError) -> OutboxError {
    match error {
        engram_ledger::LedgerError::Busy => OutboxError::Busy,
        engram_ledger::LedgerError::DiskFull => OutboxError::DiskFull,
        engram_ledger::LedgerError::StorageCorrupt => OutboxError::StorageCorrupt,
        engram_ledger::LedgerError::LegacySchemaDetected
        | engram_ledger::LedgerError::LegacyMigrationLimitExceeded
        | engram_ledger::LedgerError::SchemaVersionMismatch => OutboxError::SchemaMismatch,
        engram_ledger::LedgerError::PolicyAuthorityUnavailable
        | engram_ledger::LedgerError::StalePolicyMatch
        | engram_ledger::LedgerError::LocalCandidatePolicyRegression
        | engram_ledger::LedgerError::LocalCandidatePolicyEpochCollision
        | engram_ledger::LedgerError::InvalidIndexedEvent
        | engram_ledger::LedgerError::DuplicateIdentityConflict
        | engram_ledger::LedgerError::ReplayLimitExceeded
        | engram_ledger::LedgerError::StorageFailure => OutboxError::StorageFailure,
    }
}

fn validate_schema(connection: &Connection) -> Result<(), OutboxError> {
    let marker_table_exists = connection.query_row(
        "SELECT EXISTS (
             SELECT 1
             FROM sqlite_schema
             WHERE type = 'table' AND name = 'edge_schema_migrations'
         )",
        [],
        |row| row.get::<_, bool>(0),
    )?;
    if !marker_table_exists {
        return Err(OutboxError::MigrationUnavailable);
    }

    let v1_marker: Option<String> = connection
        .query_row(
            "SELECT migration_id FROM edge_schema_migrations WHERE version = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| match error {
            rusqlite::Error::SqliteFailure(_, _) => OutboxError::from(error),
            _ => OutboxError::MigrationUnavailable,
        })?;
    if v1_marker.as_deref() != Some(V1_MIGRATION_ID) {
        return Err(OutboxError::SchemaMismatch);
    }

    let v2_marker: Option<String> = connection
        .query_row(
            "SELECT migration_id FROM edge_schema_migrations WHERE version = 2",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match v2_marker.as_deref() {
        None => return Err(OutboxError::MigrationUnavailable),
        Some(V2_MIGRATION_ID) => {}
        Some(_) => return Err(OutboxError::SchemaMismatch),
    }

    connection
        .prepare(
            "SELECT queue_order, event_id, ack_receipt_id, ack_scope
             FROM edge_event_outbox_v1
             WHERE false",
        )
        .map_err(|_| OutboxError::SchemaMismatch)?;

    for trigger in REQUIRED_TRIGGERS {
        let trigger_table: Option<String> = connection
            .query_row(
                "SELECT tbl_name
                 FROM sqlite_schema
                 WHERE type = 'trigger' AND name = ?1",
                [trigger],
                |row| row.get(0),
            )
            .optional()?;
        let expected_table = if trigger == "edge_event_outbox_enqueue_v1" {
            "edge_events_v1"
        } else {
            OUTBOX_TABLE
        };
        if trigger_table.as_deref() != Some(expected_table) {
            return Err(OutboxError::SchemaMismatch);
        }
    }

    let foreign_key_target: Option<String> = connection
        .query_row(
            "SELECT \"table\"
             FROM pragma_foreign_key_list(?1)
             WHERE \"from\" = 'event_id'",
            [OUTBOX_TABLE],
            |row| row.get(0),
        )
        .optional()?;
    if foreign_key_target.as_deref() != Some("edge_events_v1") {
        return Err(OutboxError::SchemaMismatch);
    }
    Ok(())
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
struct LocalDevelopmentOnlyHubDurabilityProof {
    event_id: [u8; 16],
    receipt_id: [u8; 16],
}

#[cfg(test)]
impl LocalDevelopmentOnlyHubDurabilityProof {
    const SCOPE: &'static str = LOCAL_DEVELOPMENT_SCOPE;

    fn for_tests(event_id: [u8; 16], receipt_id: [u8; 16]) -> Self {
        Self {
            event_id,
            receipt_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use engram_ledger::EdgeLedger;
    use rusqlite::{params, Connection};

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let unique = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "engram-edge-outbox-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir(&path).expect("unique temporary directory is created");
            Self(path)
        }

        fn ledger_path(&self) -> PathBuf {
            self.0.join("edge.sqlite")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn limits(events: u64, bytes: u64) -> OutboxLimits {
        OutboxLimits::new(events, bytes).expect("test limits are valid")
    }

    fn open_shared_outbox() -> (TempDir, PathBuf, EventOutbox) {
        let temporary = TempDir::new();
        let path = temporary.ledger_path();
        drop(EdgeLedger::open(&path).expect("ledger migration succeeds"));
        let outbox = EventOutbox::open(&path).expect("outbox validates ledger-owned v2 schema");
        (temporary, path, outbox)
    }

    fn v7(seed: u8) -> [u8; 16] {
        let mut value = [seed; 16];
        value[6] = 0x70 | (seed & 0x0f);
        value[8] = 0x80 | (seed & 0x3f);
        value
    }

    fn test_scope(seed: u8) -> LocalSyncScope {
        LocalSyncScope::try_new(
            v7(seed),
            v7(seed.wrapping_add(1)),
            v7(seed.wrapping_add(2)),
            v7(seed.wrapping_add(3)),
        )
        .expect("test Scope uses UUIDv7 identities")
    }

    fn insert_event(path: &Path, id: u8, retention_class: i32, protobuf: &[u8]) {
        insert_event_for_scope(path, id, retention_class, protobuf, &test_scope(1));
    }

    fn insert_event_for_scope(
        path: &Path,
        id: u8,
        retention_class: i32,
        protobuf: &[u8],
        scope: &LocalSyncScope,
    ) {
        let connection = Connection::open(path).expect("test database opens");
        insert_event_row(
            &connection,
            [id; 16],
            u64::from(id),
            retention_class,
            protobuf,
            scope,
        );
    }

    fn insert_event_row(
        connection: &Connection,
        event_id: [u8; 16],
        source_sequence: u64,
        retention_class: i32,
        protobuf: &[u8],
        scope: &LocalSyncScope,
    ) {
        let tenant_id = scope.tenant_id();
        let site_id = scope.site_id();
        let source_actor_id = [3_u8; 16];
        let robot_id = scope.robot_id();
        let robot_boot_id = scope.robot_boot_id();
        let trace_id = [6_u8; 16];
        let content_hash = [7_u8; 32];
        let schema_receipt = [8_u8; 161];
        let integrity_receipt = [9_u8; 125];
        let source_policy_receipt = [10_u8; 42];
        let policy_snapshot = [11_u8; 32];
        connection
            .execute(
                "INSERT INTO edge_events_v1 (
                     event_id, tenant_id, site_id, source_actor_id, robot_id,
                     robot_boot_id, source_sequence, observed_at_seconds,
                     observed_at_nanos, recorded_at_seconds, recorded_at_nanos,
                     clock_uncertainty_ms, hlc_physical_time_ms,
                     hlc_logical_counter, hlc_node_id,
                     hlc_source_clock_uncertainty_ms, event_type, schema_version,
                     payload_type_url, trace_id, content_hash, privacy_class,
                     retention_class, protobuf, schema_receipt, integrity_profile,
                     integrity_receipt, source_policy_profile,
                     source_policy_receipt, admission_scope,
                     policy_snapshot_sha256, policy_epoch
                 ) VALUES (
                     ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?8, 0, 0, ?8, 0,
                     X'01', 0, 'engram.test.event', '1.0.0',
                     'type.engram.test/Event', ?9, ?10, 1, ?11, ?12, ?13,
                     'engram.schema-admission-receipt/1', ?14,
                     'engram.integrity-receipt/1', ?15,
                     'local-development-only', ?16, '00000000000000000001'
                 )",
                params![
                    event_id.as_slice(),
                    tenant_id.as_slice(),
                    site_id.as_slice(),
                    source_actor_id.as_slice(),
                    robot_id.as_slice(),
                    robot_boot_id.as_slice(),
                    format!("{source_sequence:020}"),
                    i64::try_from(source_sequence).expect("test sequence fits SQLite"),
                    trace_id.as_slice(),
                    content_hash.as_slice(),
                    retention_class,
                    protobuf,
                    schema_receipt.as_slice(),
                    integrity_receipt.as_slice(),
                    source_policy_receipt.as_slice(),
                    policy_snapshot.as_slice(),
                ],
            )
            .expect("valid test event inserts");
    }

    fn insert_many_events_for_scope(
        path: &Path,
        first_sequence: u64,
        count: usize,
        scope: &LocalSyncScope,
    ) {
        let connection = Connection::open(path).expect("test database opens");
        connection
            .execute_batch("BEGIN IMMEDIATE")
            .expect("test transaction starts");
        for sequence in first_sequence
            ..=first_sequence
                .checked_add(u64::try_from(count).expect("test count fits u64") - 1)
                .expect("test sequence range fits u64")
        {
            let mut event_id = [0_u8; 16];
            event_id[..8].copy_from_slice(&sequence.to_be_bytes());
            event_id[8..].copy_from_slice(&sequence.to_le_bytes());
            insert_event_row(&connection, event_id, sequence, 2, &[0x42], scope);
        }
        connection
            .execute_batch("COMMIT")
            .expect("test transaction commits");
    }

    #[test]
    fn offline_events_are_triggered_durable_and_survive_reopen() {
        let (_temporary, path, outbox) = open_shared_outbox();
        insert_event(&path, 1, 2, &[0x01, 0x02]);

        let queued = outbox
            .next_eligible_events(1)
            .expect("event lane is readable");
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].event_id, [1; 16]);
        assert_eq!(queued[0].protobuf, [0x01, 0x02]);
        drop(outbox);

        let reopened = EventOutbox::open(&path).expect("durable outbox reopens");
        assert_eq!(
            reopened.milestones([1; 16]).expect("milestones exist"),
            EventMilestones {
                locally_durable: true,
                acknowledgement: EventAcknowledgement::AwaitingAcceptedHubReceipt,
                reclaimable: false,
            }
        );
    }

    #[test]
    fn production_acknowledgement_fails_closed_and_event_remains_retryable() {
        let (_temporary, path, mut outbox) = open_shared_outbox();
        insert_event(&path, 2, 2, &[0x02]);

        assert_eq!(
            outbox.record_hub_durability_receipt([2; 16], [0x42; 16]),
            Err(OutboxError::HubDurabilityAuthorityUnavailable)
        );
        assert_eq!(
            outbox
                .next_eligible_events(1)
                .expect("retry remains eligible")[0]
                .event_id,
            [2; 16]
        );
        assert_eq!(
            outbox
                .milestones([2; 16])
                .expect("milestones remain")
                .acknowledgement,
            EventAcknowledgement::AwaitingAcceptedHubReceipt
        );
    }

    #[test]
    fn local_development_only_ack_is_exact_item_bound_and_monotonic() {
        let (_temporary, path, mut outbox) = open_shared_outbox();
        insert_event(&path, 3, 5, &[0x03]);
        let exact = LocalDevelopmentOnlyHubDurabilityProof::for_tests([3; 16], [0x53; 16]);
        let conflicting = LocalDevelopmentOnlyHubDurabilityProof::for_tests([3; 16], [0x54; 16]);

        assert_eq!(
            outbox
                .usage(&test_scope(1))
                .expect("unresolved usage is readable"),
            OutboxUsage {
                retained_events: 1,
                retained_bytes: 1,
            }
        );

        outbox
            .record_hub_durability_local_development_only(&exact)
            .expect("test-only exact acknowledgement commits");
        outbox
            .record_hub_durability_local_development_only(&exact)
            .expect("same acknowledgement is idempotent");
        assert_eq!(
            outbox.record_hub_durability_local_development_only(&conflicting),
            Err(OutboxError::HubReceiptConflict)
        );
        assert_eq!(
            outbox.milestones([3; 16]).expect("milestones exist"),
            EventMilestones {
                locally_durable: true,
                acknowledgement: EventAcknowledgement::LocalDevelopmentOnly,
                reclaimable: false,
            }
        );
        assert_eq!(
            outbox
                .usage(&test_scope(1))
                .expect("production-retry usage is readable"),
            OutboxUsage {
                retained_events: 1,
                retained_bytes: 1,
            }
        );
        assert_eq!(
            outbox
                .next_eligible_events(1)
                .expect("local-only acknowledgement stays retryable")[0]
                .event_id,
            [3; 16]
        );
    }

    #[test]
    fn queued_event_debug_redacts_identity_and_wire_bytes() {
        let event = QueuedEvent {
            queue_order: 7,
            event_id: [0xAA; 16],
            retention_class: 2,
            protobuf: b"private-event-wire".to_vec(),
        };

        let diagnostic = format!("{event:?}");
        assert!(diagnostic.contains("protobuf_bytes: 18"));
        assert!(diagnostic.contains("<redacted>"));
        assert!(!diagnostic.contains("private-event-wire"));
        assert!(!diagnostic.contains("170, 170"));
    }

    #[test]
    fn event_lane_is_bounded_and_stable_before_evidence() {
        let (_temporary, path, outbox) = open_shared_outbox();
        insert_event(&path, 4, 2, &[0x04]);
        insert_event(&path, 5, 2, &[0x05]);

        let first = outbox.next_eligible_events(1).expect("bounded lane reads");
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].event_id, [4; 16]);
        let both = outbox.next_eligible_events(2).expect("stable lane reads");
        assert_eq!(
            both.iter().map(|event| event.event_id).collect::<Vec<_>>(),
            vec![[4; 16], [5; 16]]
        );
        assert_eq!(
            outbox.next_eligible_events(0),
            Err(OutboxError::InvalidLimit)
        );
        assert_eq!(
            outbox.next_eligible_events(MAX_EVENT_BATCH + 1),
            Err(OutboxError::InvalidLimit)
        );
    }

    #[test]
    fn disk_pressure_degrades_without_silent_loss() {
        let (_temporary, path, outbox) = open_shared_outbox();
        insert_event(&path, 6, 2, &[0x06]);
        insert_event(&path, 7, 2, &[0x07]);

        assert_eq!(
            outbox
                .pressure(limits(2, 1_000_000))
                .expect("usage is readable"),
            OutboxPressure::Degraded(OutboxUsage {
                retained_events: 2,
                retained_bytes: 2,
            })
        );
        assert_eq!(
            outbox
                .next_eligible_events(2)
                .expect("all events remain queued")
                .len(),
            2
        );
    }

    #[test]
    fn reconciliation_is_bounded_idempotent_defense() {
        let (_temporary, path, mut outbox) = open_shared_outbox();
        insert_event(&path, 8, 2, &[0x08]);

        assert_eq!(
            outbox
                .reconcile_durable_events(1)
                .expect("idempotent reconciliation commits"),
            Reconciliation {
                enqueued: 0,
                remaining: false,
            }
        );
        assert_eq!(
            outbox.reconcile_durable_events(0),
            Err(OutboxError::InvalidLimit)
        );
    }

    #[test]
    fn usage_is_scoped_to_the_exact_local_sync_scope() {
        let (_temporary, path, mut outbox) = open_shared_outbox();
        let first = test_scope(1);
        let second = test_scope(20);
        insert_event_for_scope(&path, 9, 2, &[0x09], &first);
        insert_event_for_scope(&path, 10, 2, &[0x0a, 0x0b], &second);
        outbox
            .record_hub_durability_local_development_only(
                &LocalDevelopmentOnlyHubDurabilityProof::for_tests([10; 16], [0x5a; 16]),
            )
            .expect("other-Scope local acknowledgement commits");

        assert_eq!(
            outbox.usage(&first).expect("first Scope usage is readable"),
            OutboxUsage {
                retained_events: 1,
                retained_bytes: 1,
            }
        );
        assert_eq!(
            outbox
                .usage(&second)
                .expect("second Scope usage is readable"),
            OutboxUsage {
                retained_events: 1,
                retained_bytes: 2,
            }
        );
    }

    #[test]
    fn usage_fails_closed_at_the_bounded_runtime_observation_sentinel() {
        let (_temporary, path, outbox) = open_shared_outbox();
        let scope = test_scope(40);
        insert_many_events_for_scope(&path, 1, MAX_RUNTIME_OBSERVATION_EVENTS, &scope);
        assert_eq!(
            outbox.usage(&scope).expect("the exact bound is reportable"),
            OutboxUsage {
                retained_events: MAX_RUNTIME_OBSERVATION_EVENTS as u64,
                retained_bytes: MAX_RUNTIME_OBSERVATION_EVENTS as u64,
            }
        );

        insert_many_events_for_scope(
            &path,
            (MAX_RUNTIME_OBSERVATION_EVENTS + 1) as u64,
            1,
            &scope,
        );
        assert_eq!(outbox.usage(&scope), Err(OutboxError::UsageLimitExceeded));
    }

    #[test]
    fn open_preserves_shared_migration_history() {
        let (_temporary, path, outbox) = open_shared_outbox();
        drop(outbox);
        let connection = Connection::open(path).expect("test database opens");
        let markers = connection
            .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
            .expect("marker query prepares")
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .expect("markers query")
            .collect::<Result<Vec<_>, _>>()
            .expect("markers decode");
        assert_eq!(
            markers,
            vec![
                (1, V1_MIGRATION_ID.to_owned()),
                (2, V2_MIGRATION_ID.to_owned()),
                (3, V3_MIGRATION_ID.to_owned()),
                (4, V4_MIGRATION_ID.to_owned()),
                (5, V5_MIGRATION_ID.to_owned())
            ]
        );
    }

    #[test]
    fn open_is_validate_only_and_fails_closed_without_v2() {
        let temporary = TempDir::new();
        let path = temporary.ledger_path();
        let connection = Connection::open(&path).expect("test database opens");
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .expect("test database uses WAL");
        connection
            .execute_batch(
                "CREATE TABLE edge_schema_migrations (
                     version INTEGER PRIMARY KEY,
                     migration_id TEXT NOT NULL
                 ) STRICT;
                 INSERT INTO edge_schema_migrations (version, migration_id)
                 VALUES (1, 'engram.edge-event-ledger/0001-local-candidate');",
            )
            .expect("v1-only marker is installed");
        drop(connection);

        assert!(matches!(
            EventOutbox::open(&path),
            Err(OutboxError::MigrationUnavailable)
        ));
        let connection = Connection::open(path).expect("test database reopens");
        let outbox_table_exists: bool = connection
            .query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM sqlite_schema
                     WHERE type = 'table' AND name = 'edge_event_outbox_v1'
                 )",
                [],
                |row| row.get(0),
            )
            .expect("schema remains readable");
        assert!(!outbox_table_exists);
    }

    #[test]
    fn open_rejects_same_name_no_op_triggers() {
        let (_temporary, path, outbox) = open_shared_outbox();
        drop(outbox);
        let connection = Connection::open(&path).expect("test database opens");
        connection
            .execute_batch(
                "DROP TRIGGER edge_event_outbox_no_delete_v1;
                 CREATE TRIGGER edge_event_outbox_no_delete_v1
                 BEFORE DELETE ON edge_event_outbox_v1
                 BEGIN
                     SELECT 1;
                 END;",
            )
            .expect("same-name no-op trigger replaces the real guard");
        drop(connection);

        assert!(matches!(
            EventOutbox::open(path),
            Err(OutboxError::SchemaMismatch)
        ));
    }
}
