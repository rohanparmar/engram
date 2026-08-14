//! Crash-safe local-development-only persistence for the Event sync lane.
//!
//! This store deliberately has no network operations and grants no production
//! durability authority. Selection, immutable operation persistence, local
//! acknowledgement facts, cursor advancement, and pending-head transitions
//! each happen inside one bounded `SQLite` transaction.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::path::Path;
use std::time::Duration;

use engram_core::proto::{Compression, EventEnvelope, SyncCursor, SyncEventBatch};
use engram_core::sync::{
    operation_digest, ordered_event_batch_hash, MAX_EVENT_BATCH_BYTES, MAX_EVENT_BATCH_COUNT,
    MAX_EVENT_WIRE_BYTES,
};
use engram_ledger::validate_existing_offline_queue_schema;
use prost::Message;
use rusqlite::ffi::ErrorCode;
use rusqlite::{
    params, Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior,
};
use sha2::{Digest as _, Sha256};
use uuid::{Uuid, Variant};

use super::protocol::{
    validate_sync_cursor, LocalEventResultStatus, LocalSyncScope, ValidatedHelloAck,
    ValidatedLocalEventAck, ValidatedLocalEventResult,
};

const EVENT_BATCH_FIELD: u32 = 5;
const EVENT_ACK_FIELD: u32 = 6;
const LOCAL_AUTHORITY: &str = "LOCAL_DEVELOPMENT_ONLY";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CANONICAL_CURSOR_BYTES: usize = 512;
const MAX_CANONICAL_BATCH_BODY_BYTES: usize = 4_200_000;
const MAX_CANONICAL_ACK_BYTES: usize = 1_048_576;
const MAX_CANONICAL_RECEIPT_BYTES: usize = 4_096;

/// Stable, value-free sync-store failure classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncStoreError {
    InvalidPeer,
    InvalidIdentity,
    InvalidCursor,
    InvalidBound,
    MissingHead,
    CursorConflict,
    UnexpectedAcknowledgement,
    Busy,
    SchemaUnavailable,
    StorageCorrupt,
    StorageUnavailable,
}

impl SyncStoreError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidPeer => "INVALID_SYNC_PEER",
            Self::InvalidIdentity => "INVALID_SYNC_IDENTITY",
            Self::InvalidCursor => "INVALID_SYNC_CURSOR",
            Self::InvalidBound => "INVALID_SYNC_BOUND",
            Self::MissingHead => "SYNC_HEAD_MISSING",
            Self::CursorConflict => "SYNC_CURSOR_CONFLICT",
            Self::UnexpectedAcknowledgement => "UNEXPECTED_SYNC_ACKNOWLEDGEMENT",
            Self::Busy => "SYNC_STORE_BUSY",
            Self::SchemaUnavailable => "SYNC_SCHEMA_UNAVAILABLE",
            Self::StorageCorrupt => "SYNC_STORE_CORRUPT",
            Self::StorageUnavailable => "SYNC_STORE_UNAVAILABLE",
        }
    }
}

impl Display for SyncStoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl Error for SyncStoreError {}

/// Configured local peer assertion. It is not authenticated server identity.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct LocalSyncPeerId([u8; 16]);

impl Debug for LocalSyncPeerId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LocalSyncPeerId(<redacted>)")
    }
}

impl LocalSyncPeerId {
    /// Constructs a local peer assertion from `UUIDv7` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`SyncStoreError::InvalidPeer`] for any non-UUIDv7 value.
    pub fn try_new(value: [u8; 16]) -> Result<Self, SyncStoreError> {
        is_uuid_v7(value)
            .then_some(Self(value))
            .ok_or(SyncStoreError::InvalidPeer)
    }

    const fn bytes(self) -> [u8; 16] {
        self.0
    }
}

/// Durable identities for one newly staged Event operation.
#[derive(Clone, Copy, Eq, PartialEq)]
#[allow(
    clippy::struct_field_names,
    reason = "the fields intentionally retain the exact protocol identity names"
)]
pub struct BatchIdentity {
    message_id: [u8; 16],
    trace_id: [u8; 16],
    batch_id: [u8; 16],
}

impl Debug for BatchIdentity {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BatchIdentity")
            .field("message_id", &"<redacted>")
            .field("trace_id", &"<redacted>")
            .field("batch_id", &"<redacted>")
            .finish()
    }
}

impl BatchIdentity {
    /// Constructs three `UUIDv7` operation identities.
    ///
    /// # Errors
    ///
    /// Returns [`SyncStoreError::InvalidIdentity`] for a non-UUIDv7 value.
    pub fn try_new(
        message_id: [u8; 16],
        trace_id: [u8; 16],
        batch_id: [u8; 16],
    ) -> Result<Self, SyncStoreError> {
        [message_id, trace_id, batch_id]
            .into_iter()
            .all(is_uuid_v7)
            .then_some(Self {
                message_id,
                trace_id,
                batch_id,
            })
            .ok_or(SyncStoreError::InvalidIdentity)
    }
}

/// One canonical cursor retained as part of a local-only sync head.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredSyncCursor {
    proto: SyncCursor,
    canonical_bytes: Vec<u8>,
}

impl StoredSyncCursor {
    /// Returns the validated typed cursor.
    #[must_use]
    pub const fn proto(&self) -> &SyncCursor {
        &self.proto
    }

    fn from_proto(scope: &LocalSyncScope, proto: SyncCursor) -> Result<Self, SyncStoreError> {
        validate_sync_cursor(scope, &proto).map_err(|_| SyncStoreError::InvalidCursor)?;
        let canonical_bytes = proto.encode_to_vec();
        if canonical_bytes.is_empty() || canonical_bytes.len() > MAX_CANONICAL_CURSOR_BYTES {
            return Err(SyncStoreError::InvalidCursor);
        }
        Ok(Self {
            proto,
            canonical_bytes,
        })
    }

    fn from_storage(
        scope: &LocalSyncScope,
        token: &[u8],
        receipt_id: &[u8],
        resolved: Option<String>,
        canonical_bytes: Vec<u8>,
    ) -> Result<Self, SyncStoreError> {
        if canonical_bytes.is_empty() || canonical_bytes.len() > MAX_CANONICAL_CURSOR_BYTES {
            return Err(SyncStoreError::StorageCorrupt);
        }
        let proto = SyncCursor::decode(canonical_bytes.as_slice())
            .map_err(|_| SyncStoreError::StorageCorrupt)?;
        if proto.encode_to_vec() != canonical_bytes
            || proto.opaque_token.as_slice() != token
            || proto.checkpoint_receipt_id.as_slice() != receipt_id
            || proto.durably_resolved_through_source_sequence != parse_optional_u64(resolved)?
            || validate_sync_cursor(scope, &proto).is_err()
        {
            return Err(SyncStoreError::StorageCorrupt);
        }
        Ok(Self {
            proto,
            canonical_bytes,
        })
    }

    fn resolved_text(&self) -> Option<String> {
        self.proto
            .durably_resolved_through_source_sequence
            .map(|value| format!("{value:020}"))
    }
}

/// An immutable exact `EventBatch` operation ready to wrap in the current session.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingEventBatch {
    operation_order: i64,
    message_id: [u8; 16],
    trace_id: [u8; 16],
    operation_digest: [u8; 32],
    batch_id: [u8; 16],
    batch_hash: [u8; 32],
    body: SyncEventBatch,
    canonical_body_bytes: Vec<u8>,
}

impl PendingEventBatch {
    #[must_use]
    pub const fn message_id(&self) -> [u8; 16] {
        self.message_id
    }

    #[must_use]
    pub const fn trace_id(&self) -> [u8; 16] {
        self.trace_id
    }

    #[must_use]
    pub const fn operation_digest(&self) -> [u8; 32] {
        self.operation_digest
    }

    #[must_use]
    pub const fn batch_id(&self) -> [u8; 16] {
        self.batch_id
    }

    #[must_use]
    pub const fn batch_hash(&self) -> [u8; 32] {
        self.batch_hash
    }

    #[must_use]
    pub const fn body(&self) -> &SyncEventBatch {
        &self.body
    }

    #[must_use]
    pub fn canonical_body_bytes(&self) -> &[u8] {
        &self.canonical_body_bytes
    }
}

/// One local peer+Scope head and its optional exact pending operation.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncResumeState {
    cursor: StoredSyncCursor,
    pending: Option<PendingEventBatch>,
}

impl SyncResumeState {
    #[must_use]
    pub const fn cursor(&self) -> &StoredSyncCursor {
        &self.cursor
    }

    #[must_use]
    pub const fn pending(&self) -> Option<&PendingEventBatch> {
        self.pending.as_ref()
    }
}

/// Outcome of atomically applying one already-validated local Ack.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AckApplication {
    Applied,
    Replayed,
}

/// Concrete `SQLite` sync store. Its transactions and locks never cross a network await.
pub struct EdgeSyncStore {
    connection: Connection,
    peer_id: LocalSyncPeerId,
}

impl EdgeSyncStore {
    /// Opens a validate-only handle to an already-migrated Edge ledger.
    ///
    /// # Errors
    ///
    /// Returns a stable schema or storage error if the exact v3 schema cannot
    /// be validated and opened read-write in WAL mode.
    pub fn open(path: impl AsRef<Path>, peer_id: LocalSyncPeerId) -> Result<Self, SyncStoreError> {
        let path = path.as_ref();
        validate_existing_offline_queue_schema(path)
            .map_err(|_| SyncStoreError::SchemaUnavailable)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags).map_err(map_sqlite)?;
        connection.busy_timeout(BUSY_TIMEOUT).map_err(map_sqlite)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(map_sqlite)?;
        let journal_mode: String = connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(map_sqlite)?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(SyncStoreError::SchemaUnavailable);
        }
        Ok(Self {
            connection,
            peer_id,
        })
    }

    /// Reads one exact local peer+Scope head and pending operation, if installed.
    ///
    /// # Errors
    ///
    /// Fails closed for malformed durable state or unavailable storage.
    pub fn resume_state(
        &self,
        scope: &LocalSyncScope,
    ) -> Result<Option<SyncResumeState>, SyncStoreError> {
        load_resume_state(&self.connection, self.peer_id, scope)
    }

    /// Probes for pending or eligible Event work without staging an operation.
    ///
    /// # Errors
    ///
    /// Fails closed for a missing head, malformed Event facts, or unavailable
    /// storage. The read transaction commits before this method returns.
    pub fn has_eligible_event(&mut self, scope: &LocalSyncScope) -> Result<bool, SyncStoreError> {
        let peer_id = self.peer_id;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(map_sqlite)?;
        let state =
            load_resume_state(&transaction, peer_id, scope)?.ok_or(SyncStoreError::MissingHead)?;
        let eligible = if state.pending.is_some() {
            true
        } else {
            !select_events(&transaction, peer_id, scope, 1)?.is_empty()
        };
        transaction.commit().map_err(map_sqlite)?;
        Ok(eligible)
    }

    /// Reads durable item sequences retained beyond the current cursor.
    ///
    /// This evidence lets the protocol validator check a cursor that catches
    /// up across a previously accepted item after a partial retry. The apply
    /// transaction independently recomputes the same evidence before writing.
    pub(crate) fn durable_source_sequences_after_cursor(
        &self,
        scope: &LocalSyncScope,
    ) -> Result<Vec<u64>, SyncStoreError> {
        let state = load_resume_state(&self.connection, self.peer_id, scope)?
            .ok_or(SyncStoreError::MissingHead)?;
        load_durable_sequences(
            &self.connection,
            self.peer_id,
            scope,
            state.cursor.proto.durably_resolved_through_source_sequence,
        )
    }

    /// Installs the first validator-produced Hub cursor without overwriting a head.
    ///
    /// # Errors
    ///
    /// Returns a cursor conflict if an unequal head already exists.
    pub fn install_initial_cursor(
        &mut self,
        scope: &LocalSyncScope,
        hello: &ValidatedHelloAck,
    ) -> Result<StoredSyncCursor, SyncStoreError> {
        let cursor = StoredSyncCursor::from_proto(scope, hello.cursor().clone())?;
        let peer_id = self.peer_id;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_sqlite)?;
        if let Some(existing) = load_resume_state(&transaction, peer_id, scope)? {
            return if existing.cursor == cursor {
                Ok(existing.cursor)
            } else {
                Err(SyncStoreError::CursorConflict)
            };
        }
        transaction
            .execute(
                "INSERT INTO edge_sync_heads_v1 (
                    peer_id, tenant_id, site_id, robot_id, robot_boot_id,
                    cursor_token, cursor_receipt_id, resolved_source_sequence,
                    canonical_cursor_bytes, authority_scope
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    peer_id.bytes(),
                    scope.tenant_id(),
                    scope.site_id(),
                    scope.robot_id(),
                    scope.robot_boot_id(),
                    cursor.proto.opaque_token,
                    cursor.proto.checkpoint_receipt_id,
                    cursor.resolved_text(),
                    cursor.canonical_bytes,
                    LOCAL_AUTHORITY,
                ],
            )
            .map_err(map_sqlite)?;
        transaction.commit().map_err(map_sqlite)?;
        Ok(cursor)
    }

    /// Selects and persists one bounded exact `EventBatch`, or reopens the pending one.
    ///
    /// # Errors
    ///
    /// Rejects invalid bounds, a missing head, malformed Event facts, or a
    /// failed atomic write. The transaction is complete before this returns.
    pub fn stage_next_event_batch(
        &mut self,
        scope: &LocalSyncScope,
        identity: BatchIdentity,
        maximum_events: usize,
    ) -> Result<Option<PendingEventBatch>, SyncStoreError> {
        validate_maximum_events(maximum_events)?;
        let peer_id = self.peer_id;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_sqlite)?;
        let state =
            load_resume_state(&transaction, peer_id, scope)?.ok_or(SyncStoreError::MissingHead)?;
        if let Some(pending) = state.pending {
            return bounded_pending_replay(pending, maximum_events).map(Some);
        }
        let events = select_events(&transaction, peer_id, scope, maximum_events)?;
        if events.is_empty() {
            transaction.commit().map_err(map_sqlite)?;
            return Ok(None);
        }
        let wires = events
            .iter()
            .map(|event| event.wire.as_slice())
            .collect::<Vec<_>>();
        let batch_hash = ordered_event_batch_hash(&wires);
        let total_bytes = wires
            .iter()
            .try_fold(0_u64, |total, wire| {
                total.checked_add(u64::try_from(wire.len()).ok()?)
            })
            .ok_or(SyncStoreError::InvalidBound)?;
        let body = SyncEventBatch {
            batch_id: identity.batch_id.to_vec(),
            compression: Compression::None as i32,
            batch_hash: batch_hash.to_vec(),
            event_wires: events.iter().map(|event| event.wire.clone()).collect(),
            prior_cursor: Some(state.cursor.proto.clone()),
            uncompressed_event_bytes: total_bytes,
            ..SyncEventBatch::default()
        };
        let canonical_body_bytes = body.encode_to_vec();
        if canonical_body_bytes.is_empty()
            || canonical_body_bytes.len() > MAX_CANONICAL_BATCH_BODY_BYTES
        {
            return Err(SyncStoreError::InvalidBound);
        }
        let digest = operation_digest(EVENT_BATCH_FIELD, &canonical_body_bytes);
        transaction
            .execute(
                "INSERT INTO edge_sync_event_operations_v1 (
                    peer_id, tenant_id, site_id, robot_id, robot_boot_id,
                    message_id, trace_id, operation_digest, batch_id, batch_hash,
                    prior_cursor_token, prior_cursor_receipt_id,
                    prior_resolved_source_sequence, event_count,
                    uncompressed_event_bytes, canonical_event_batch_body,
                    authority_scope
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                    ?11, ?12, ?13, ?14, ?15, ?16, ?17
                 )",
                params![
                    peer_id.bytes(),
                    scope.tenant_id(),
                    scope.site_id(),
                    scope.robot_id(),
                    scope.robot_boot_id(),
                    identity.message_id,
                    identity.trace_id,
                    digest,
                    identity.batch_id,
                    batch_hash,
                    state.cursor.proto.opaque_token,
                    state.cursor.proto.checkpoint_receipt_id,
                    state.cursor.resolved_text(),
                    i64::try_from(events.len()).map_err(|_| SyncStoreError::InvalidBound)?,
                    i64::try_from(total_bytes).map_err(|_| SyncStoreError::InvalidBound)?,
                    canonical_body_bytes,
                    LOCAL_AUTHORITY,
                ],
            )
            .map_err(map_sqlite)?;
        let operation_order = transaction.last_insert_rowid();
        for (input_index, event) in events.iter().enumerate() {
            let event_wire_sha256: [u8; 32] = Sha256::digest(&event.wire).into();
            transaction
                .execute(
                    "INSERT INTO edge_sync_operation_events_v1 (
                        operation_order, input_index, event_id, source_sequence,
                        event_wire_sha256
                     ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        operation_order,
                        i64::try_from(input_index).map_err(|_| SyncStoreError::InvalidBound)?,
                        event.event_id,
                        event.source_sequence,
                        event_wire_sha256,
                    ],
                )
                .map_err(map_sqlite)?;
        }
        update_head_pending(&transaction, peer_id, scope, operation_order)?;
        transaction.commit().map_err(map_sqlite)?;
        load_pending(&self.connection, peer_id, scope, operation_order).map(Some)
    }

    /// Applies one prevalidated local Ack as append-only facts and advances its head.
    ///
    /// # Errors
    ///
    /// Rejects any mismatch against the exact pending operation. Accepted and
    /// duplicate results only mark the legacy outbox with local-only scope.
    pub fn apply_local_event_ack(
        &mut self,
        scope: &LocalSyncScope,
        acknowledgement: &ValidatedLocalEventAck,
    ) -> Result<AckApplication, SyncStoreError> {
        let peer_id = self.peer_id;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_sqlite)?;
        let state =
            load_resume_state(&transaction, peer_id, scope)?.ok_or(SyncStoreError::MissingHead)?;
        let Some(pending) = state.pending else {
            return replayed_ack(&transaction, peer_id, scope, acknowledgement)
                .then_some(AckApplication::Replayed)
                .ok_or(SyncStoreError::UnexpectedAcknowledgement);
        };
        validate_ack(scope, &state.cursor, &pending, acknowledgement)?;
        let committed =
            StoredSyncCursor::from_proto(scope, acknowledgement.committed_cursor.clone())?;
        let bindings = load_bindings(&transaction, pending.operation_order)?;
        validate_results(&bindings, acknowledgement)?;
        validate_committed_resolution(
            &transaction,
            peer_id,
            scope,
            &state.cursor,
            &bindings,
            acknowledgement,
        )?;
        transaction
            .execute(
                "INSERT INTO edge_sync_event_acks_v1 (
                    operation_order, response_message_id,
                    response_operation_digest, batch_id, batch_hash,
                    committed_cursor_token, committed_cursor_receipt_id,
                    committed_resolved_source_sequence, canonical_cursor_bytes,
                    canonical_ack_body_bytes, authority_scope
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11
                 )",
                params![
                    pending.operation_order,
                    acknowledgement.response_message_id,
                    acknowledgement.response_operation_digest,
                    acknowledgement.batch_id,
                    acknowledgement.batch_hash,
                    committed.proto.opaque_token,
                    committed.proto.checkpoint_receipt_id,
                    committed.resolved_text(),
                    committed.canonical_bytes,
                    acknowledgement.canonical_ack_body_bytes,
                    LOCAL_AUTHORITY,
                ],
            )
            .map_err(map_sqlite)?;
        let ack_order = transaction.last_insert_rowid();
        for result in &acknowledgement.results {
            insert_result(&transaction, ack_order, result)?;
            if matches!(
                result.status,
                LocalEventResultStatus::Accepted | LocalEventResultStatus::Duplicate
            ) {
                mark_local_outbox_ack(&transaction, result)?;
            }
        }
        transaction
            .execute(
                "UPDATE edge_sync_heads_v1
                 SET cursor_token = ?1,
                     cursor_receipt_id = ?2,
                     resolved_source_sequence = ?3,
                     canonical_cursor_bytes = ?4,
                     pending_operation_order = NULL
                 WHERE peer_id = ?5 AND tenant_id = ?6 AND site_id = ?7
                   AND robot_id = ?8 AND robot_boot_id = ?9
                   AND pending_operation_order = ?10",
                params![
                    committed.proto.opaque_token,
                    committed.proto.checkpoint_receipt_id,
                    committed.resolved_text(),
                    committed.canonical_bytes,
                    peer_id.bytes(),
                    scope.tenant_id(),
                    scope.site_id(),
                    scope.robot_id(),
                    scope.robot_boot_id(),
                    pending.operation_order,
                ],
            )
            .map_err(map_sqlite)
            .and_then(|updated| {
                (updated == 1)
                    .then_some(())
                    .ok_or(SyncStoreError::StorageCorrupt)
            })?;
        transaction.commit().map_err(map_sqlite)?;
        Ok(AckApplication::Applied)
    }
}

struct SelectedEvent {
    event_id: [u8; 16],
    source_sequence: String,
    wire: Vec<u8>,
}

struct StoredBinding {
    input_index: u32,
    event_id: [u8; 16],
    source_sequence: u64,
    wire_sha256: [u8; 32],
}

fn bounded_pending_replay(
    pending: PendingEventBatch,
    maximum_events: usize,
) -> Result<PendingEventBatch, SyncStoreError> {
    (pending.body.event_wires.len() <= maximum_events)
        .then_some(pending)
        .ok_or(SyncStoreError::InvalidBound)
}

fn load_resume_state(
    connection: &Connection,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
) -> Result<Option<SyncResumeState>, SyncStoreError> {
    let row = connection
        .query_row(
            "SELECT cursor_token, cursor_receipt_id, resolved_source_sequence,
                    canonical_cursor_bytes, pending_operation_order
             FROM edge_sync_heads_v1
             WHERE peer_id = ?1 AND tenant_id = ?2 AND site_id = ?3
               AND robot_id = ?4 AND robot_boot_id = ?5
               AND authority_scope = ?6",
            params![
                peer_id.bytes(),
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
                LOCAL_AUTHORITY,
            ],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                ))
            },
        )
        .optional()
        .map_err(map_sqlite)?;
    let Some((token, receipt_id, resolved, canonical, pending_order)) = row else {
        return Ok(None);
    };
    let cursor = StoredSyncCursor::from_storage(scope, &token, &receipt_id, resolved, canonical)?;
    let pending = pending_order
        .map(|order| load_pending(connection, peer_id, scope, order))
        .transpose()?;
    if pending
        .as_ref()
        .is_some_and(|operation| operation.body.prior_cursor.as_ref() != Some(&cursor.proto))
    {
        return Err(SyncStoreError::StorageCorrupt);
    }
    Ok(Some(SyncResumeState { cursor, pending }))
}

fn load_pending(
    connection: &Connection,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
    operation_order: i64,
) -> Result<PendingEventBatch, SyncStoreError> {
    let row = connection
        .query_row(
            "SELECT message_id, trace_id, operation_digest, batch_id,
                    batch_hash, event_count, uncompressed_event_bytes,
                    canonical_event_batch_body
             FROM edge_sync_event_operations_v1
             WHERE operation_order = ?1 AND peer_id = ?2 AND tenant_id = ?3
               AND site_id = ?4 AND robot_id = ?5 AND robot_boot_id = ?6
               AND authority_scope = ?7",
            params![
                operation_order,
                peer_id.bytes(),
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
                LOCAL_AUTHORITY,
            ],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, Vec<u8>>(7)?,
                ))
            },
        )
        .optional()
        .map_err(map_sqlite)?
        .ok_or(SyncStoreError::StorageCorrupt)?;
    let (message_id, trace_id, digest, batch_id, batch_hash, event_count, bytes, canonical) = row;
    let message_id = fixed_uuid_v7(&message_id).ok_or(SyncStoreError::StorageCorrupt)?;
    let trace_id = fixed_uuid_v7(&trace_id).ok_or(SyncStoreError::StorageCorrupt)?;
    let batch_id = fixed_uuid_v7(&batch_id).ok_or(SyncStoreError::StorageCorrupt)?;
    let digest: [u8; 32] = digest
        .try_into()
        .map_err(|_| SyncStoreError::StorageCorrupt)?;
    let batch_hash: [u8; 32] = batch_hash
        .try_into()
        .map_err(|_| SyncStoreError::StorageCorrupt)?;
    if canonical.is_empty() || canonical.len() > MAX_CANONICAL_BATCH_BODY_BYTES {
        return Err(SyncStoreError::StorageCorrupt);
    }
    let body =
        SyncEventBatch::decode(canonical.as_slice()).map_err(|_| SyncStoreError::StorageCorrupt)?;
    let counted_bytes = body
        .event_wires
        .iter()
        .try_fold(0_usize, |total, wire| total.checked_add(wire.len()))
        .ok_or(SyncStoreError::StorageCorrupt)?;
    if body.encode_to_vec() != canonical
        || operation_digest(EVENT_BATCH_FIELD, &canonical) != digest
        || body.batch_id.as_slice() != batch_id
        || body.batch_hash.as_slice() != batch_hash
        || body.event_wires.is_empty()
        || body.event_wires.len() > MAX_EVENT_BATCH_COUNT
        || i64::try_from(body.event_wires.len()).ok() != Some(event_count)
        || usize::try_from(bytes).ok() != Some(counted_bytes)
        || body.uncompressed_event_bytes != u64::try_from(counted_bytes).unwrap_or(u64::MAX)
        || counted_bytes > MAX_EVENT_BATCH_BYTES
        || body
            .event_wires
            .iter()
            .any(|wire| wire.is_empty() || wire.len() > MAX_EVENT_WIRE_BYTES)
        || body.batch_hash.as_slice() != ordered_event_batch_hash(&body.event_wires)
    {
        return Err(SyncStoreError::StorageCorrupt);
    }
    Ok(PendingEventBatch {
        operation_order,
        message_id,
        trace_id,
        operation_digest: digest,
        batch_id,
        batch_hash,
        body,
        canonical_body_bytes: canonical,
    })
}

fn select_events(
    transaction: &Transaction<'_>,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
    maximum_events: usize,
) -> Result<Vec<SelectedEvent>, SyncStoreError> {
    let mut statement = transaction
        .prepare(
            "SELECT event.event_id, event.source_sequence, event.protobuf
             FROM edge_event_outbox_v1 AS queued
             JOIN edge_events_v1 AS event ON event.event_id = queued.event_id
             WHERE queued.ack_receipt_id IS NULL
               AND event.tenant_id = ?1 AND event.site_id = ?2
               AND event.robot_id = ?3 AND event.robot_boot_id = ?4
               AND NOT EXISTS (
                   SELECT 1
                   FROM edge_sync_event_results_v1 AS result
                   JOIN edge_sync_event_acks_v1 AS acknowledgement
                     ON acknowledgement.ack_order = result.ack_order
                   JOIN edge_sync_event_operations_v1 AS operation
                     ON operation.operation_order = acknowledgement.operation_order
                   WHERE result.event_id = event.event_id
                     AND result.result_status IN (
                         'ACCEPTED', 'DUPLICATE', 'REJECTED', 'QUARANTINED'
                     )
                     AND operation.peer_id = ?5
                     AND operation.tenant_id = ?1 AND operation.site_id = ?2
                     AND operation.robot_id = ?3 AND operation.robot_boot_id = ?4
               )
             ORDER BY event.source_sequence, queued.queue_order, event.event_id
             LIMIT ?6",
        )
        .map_err(map_sqlite)?;
    let rows = statement
        .query_map(
            params![
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
                peer_id.bytes(),
                i64::try_from(maximum_events).map_err(|_| SyncStoreError::InvalidBound)?,
            ],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            },
        )
        .map_err(map_sqlite)?;
    let mut selected = Vec::with_capacity(maximum_events);
    let mut total = 0_usize;
    for row in rows {
        let (event_id, source_sequence, wire) = row.map_err(map_sqlite)?;
        let event_id = fixed_uuid_v7(&event_id).ok_or(SyncStoreError::StorageCorrupt)?;
        if wire.is_empty() || wire.len() > MAX_EVENT_WIRE_BYTES {
            return Err(SyncStoreError::StorageCorrupt);
        }
        let decoded =
            EventEnvelope::decode(wire.as_slice()).map_err(|_| SyncStoreError::StorageCorrupt)?;
        if decoded.event_id.as_slice() != event_id {
            return Err(SyncStoreError::StorageCorrupt);
        }
        let next_total = total
            .checked_add(wire.len())
            .ok_or(SyncStoreError::InvalidBound)?;
        if next_total > MAX_EVENT_BATCH_BYTES {
            break;
        }
        parse_u64(&source_sequence).map_err(|()| SyncStoreError::StorageCorrupt)?;
        selected.push(SelectedEvent {
            event_id,
            source_sequence,
            wire,
        });
        total = next_total;
    }
    Ok(selected)
}

fn update_head_pending(
    transaction: &Transaction<'_>,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
    operation_order: i64,
) -> Result<(), SyncStoreError> {
    let updated = transaction
        .execute(
            "UPDATE edge_sync_heads_v1 SET pending_operation_order = ?1
             WHERE peer_id = ?2 AND tenant_id = ?3 AND site_id = ?4
               AND robot_id = ?5 AND robot_boot_id = ?6
               AND pending_operation_order IS NULL",
            params![
                operation_order,
                peer_id.bytes(),
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
            ],
        )
        .map_err(map_sqlite)?;
    if updated != 1 {
        return Err(SyncStoreError::StorageCorrupt);
    }
    Ok(())
}

fn load_bindings(
    transaction: &Transaction<'_>,
    operation_order: i64,
) -> Result<Vec<StoredBinding>, SyncStoreError> {
    let mut statement = transaction
        .prepare(
            "SELECT input_index, event_id, source_sequence, event_wire_sha256
             FROM edge_sync_operation_events_v1
             WHERE operation_order = ?1 ORDER BY input_index",
        )
        .map_err(map_sqlite)?;
    let bindings = statement
        .query_map([operation_order], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Vec<u8>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Vec<u8>>(3)?,
            ))
        })
        .map_err(map_sqlite)?
        .map(|row| {
            let (index, event_id, source_sequence, digest) = row.map_err(map_sqlite)?;
            Ok(StoredBinding {
                input_index: u32::try_from(index).map_err(|_| SyncStoreError::StorageCorrupt)?,
                event_id: event_id
                    .try_into()
                    .map_err(|_| SyncStoreError::StorageCorrupt)?,
                source_sequence: parse_u64(&source_sequence)
                    .map_err(|()| SyncStoreError::StorageCorrupt)?,
                wire_sha256: digest
                    .try_into()
                    .map_err(|_| SyncStoreError::StorageCorrupt)?,
            })
        })
        .collect();
    bindings
}

fn load_durable_sequences(
    connection: &Connection,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
    resolved: Option<u64>,
) -> Result<Vec<u64>, SyncStoreError> {
    let mut statement = connection
        .prepare(
            "SELECT binding.source_sequence
             FROM edge_sync_event_results_v1 AS result
             JOIN edge_sync_event_acks_v1 AS acknowledgement
               ON acknowledgement.ack_order = result.ack_order
             JOIN edge_sync_event_operations_v1 AS operation
               ON operation.operation_order = acknowledgement.operation_order
             JOIN edge_sync_operation_events_v1 AS binding
               ON binding.operation_order = operation.operation_order
              AND binding.input_index = result.input_index
              AND binding.event_id = result.event_id
              AND binding.event_wire_sha256 = result.event_wire_sha256
             WHERE result.result_status IN ('ACCEPTED', 'DUPLICATE')
               AND operation.peer_id = ?1 AND operation.tenant_id = ?2
               AND operation.site_id = ?3 AND operation.robot_id = ?4
               AND operation.robot_boot_id = ?5
             ORDER BY binding.source_sequence",
        )
        .map_err(map_sqlite)?;
    let rows = statement
        .query_map(
            params![
                peer_id.bytes(),
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
            ],
            |row| row.get::<_, String>(0),
        )
        .map_err(map_sqlite)?;
    let mut sequences = Vec::new();
    for row in rows {
        let sequence =
            parse_u64(&row.map_err(map_sqlite)?).map_err(|()| SyncStoreError::StorageCorrupt)?;
        if resolved.is_none_or(|current| sequence > current) {
            sequences.push(sequence);
        }
    }
    Ok(sequences)
}

fn validate_committed_resolution(
    transaction: &Transaction<'_>,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
    prior: &StoredSyncCursor,
    bindings: &[StoredBinding],
    acknowledgement: &ValidatedLocalEventAck,
) -> Result<(), SyncStoreError> {
    let mut resolved = prior.proto.durably_resolved_through_source_sequence;
    let mut durable = load_durable_sequences(transaction, peer_id, scope, resolved)?
        .into_iter()
        .collect::<BTreeSet<_>>();
    for (binding, result) in bindings.iter().zip(&acknowledgement.results) {
        if matches!(
            result.status,
            LocalEventResultStatus::Accepted | LocalEventResultStatus::Duplicate
        ) {
            durable.insert(binding.source_sequence);
        }
    }
    while let Some(next) = resolved.map_or(Some(0), |current| current.checked_add(1)) {
        if !durable.contains(&next) {
            break;
        }
        resolved = Some(next);
    }
    if acknowledgement
        .committed_cursor
        .durably_resolved_through_source_sequence
        != resolved
    {
        return Err(SyncStoreError::UnexpectedAcknowledgement);
    }
    Ok(())
}

fn validate_ack(
    scope: &LocalSyncScope,
    prior: &StoredSyncCursor,
    pending: &PendingEventBatch,
    acknowledgement: &ValidatedLocalEventAck,
) -> Result<(), SyncStoreError> {
    if !is_uuid_v7(acknowledgement.response_message_id)
        || acknowledgement.response_operation_digest
            != operation_digest(EVENT_ACK_FIELD, &acknowledgement.canonical_ack_body_bytes)
        || acknowledgement.batch_id.as_slice() != pending.batch_id
        || acknowledgement.batch_hash != pending.batch_hash
        || acknowledgement.canonical_ack_body_bytes.is_empty()
        || acknowledgement.canonical_ack_body_bytes.len() > MAX_CANONICAL_ACK_BYTES
        || validate_sync_cursor(scope, &acknowledgement.committed_cursor).is_err()
        || prior
            .proto
            .durably_resolved_through_source_sequence
            .zip(
                acknowledgement
                    .committed_cursor
                    .durably_resolved_through_source_sequence,
            )
            .is_some_and(|(old, new)| new < old)
        || (prior
            .proto
            .durably_resolved_through_source_sequence
            .is_some()
            && acknowledgement
                .committed_cursor
                .durably_resolved_through_source_sequence
                .is_none())
    {
        return Err(SyncStoreError::UnexpectedAcknowledgement);
    }
    Ok(())
}

fn validate_results(
    bindings: &[StoredBinding],
    acknowledgement: &ValidatedLocalEventAck,
) -> Result<(), SyncStoreError> {
    if bindings.len() != acknowledgement.results.len() {
        return Err(SyncStoreError::UnexpectedAcknowledgement);
    }
    for (binding, result) in bindings.iter().zip(&acknowledgement.results) {
        let valid_status_shape = match result.status {
            LocalEventResultStatus::Accepted | LocalEventResultStatus::Duplicate => {
                result.reason_code == 0 && result.error.is_none() && result.receipt.is_some()
            }
            LocalEventResultStatus::Retryable => {
                result.reason_code == 10
                    && result
                        .error
                        .is_some_and(|error| error.code != 0 && error.retryable)
                    && result.receipt.is_none()
            }
            LocalEventResultStatus::Rejected | LocalEventResultStatus::Quarantined => {
                (1..10).contains(&result.reason_code)
                    && result
                        .error
                        .is_some_and(|error| error.code != 0 && !error.retryable)
                    && result.receipt.is_none()
            }
        };
        if result.input_index != binding.input_index
            || result.event_id != binding.event_id
            || result.event_wire_sha256 != binding.wire_sha256
            || !valid_status_shape
            || result.receipt.as_ref().is_some_and(|receipt| {
                !is_uuid_v7(receipt.receipt_id)
                    || !is_uuid_v7(receipt.original_session_id)
                    || receipt.canonical_receipt_bytes.is_empty()
                    || receipt.canonical_receipt_bytes.len() > MAX_CANONICAL_RECEIPT_BYTES
            })
        {
            return Err(SyncStoreError::UnexpectedAcknowledgement);
        }
    }
    Ok(())
}

fn insert_result(
    transaction: &Transaction<'_>,
    ack_order: i64,
    result: &ValidatedLocalEventResult,
) -> Result<(), SyncStoreError> {
    let status = match result.status {
        LocalEventResultStatus::Accepted => "ACCEPTED",
        LocalEventResultStatus::Duplicate => "DUPLICATE",
        LocalEventResultStatus::Retryable => "RETRYABLE",
        LocalEventResultStatus::Rejected => "REJECTED",
        LocalEventResultStatus::Quarantined => "QUARANTINED",
    };
    transaction
        .execute(
            "INSERT INTO edge_sync_event_results_v1 (
                ack_order, input_index, event_id, event_wire_sha256,
                result_status, reason_code, error_code, error_retryable,
                receipt_id, original_session_id, canonical_receipt_bytes,
                authority_scope
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                ack_order,
                result.input_index,
                result.event_id,
                result.event_wire_sha256,
                status,
                result.reason_code,
                result.error.map(|error| error.code),
                result.error.map(|error| error.retryable),
                result.receipt.as_ref().map(|receipt| receipt.receipt_id),
                result
                    .receipt
                    .as_ref()
                    .map(|receipt| receipt.original_session_id),
                result
                    .receipt
                    .as_ref()
                    .map(|receipt| receipt.canonical_receipt_bytes.as_slice()),
                LOCAL_AUTHORITY,
            ],
        )
        .map_err(map_sqlite)?;
    Ok(())
}

fn mark_local_outbox_ack(
    transaction: &Transaction<'_>,
    result: &ValidatedLocalEventResult,
) -> Result<(), SyncStoreError> {
    let receipt_id = result
        .receipt
        .as_ref()
        .ok_or(SyncStoreError::UnexpectedAcknowledgement)?
        .receipt_id;
    let updated = transaction
        .execute(
            "UPDATE edge_event_outbox_v1
             SET ack_receipt_id = ?1, ack_scope = ?2
             WHERE event_id = ?3
               AND (
                   ack_receipt_id IS NULL
                   OR (ack_receipt_id = ?1 AND ack_scope = ?2)
               )",
            params![receipt_id, LOCAL_AUTHORITY, result.event_id],
        )
        .map_err(map_sqlite)?;
    if updated != 1 {
        return Err(SyncStoreError::UnexpectedAcknowledgement);
    }
    Ok(())
}

fn replayed_ack(
    transaction: &Transaction<'_>,
    peer_id: LocalSyncPeerId,
    scope: &LocalSyncScope,
    acknowledgement: &ValidatedLocalEventAck,
) -> bool {
    transaction
        .query_row(
            "SELECT count(*)
             FROM edge_sync_event_acks_v1 AS acknowledgement
             JOIN edge_sync_event_operations_v1 AS operation
               ON operation.operation_order = acknowledgement.operation_order
             JOIN edge_sync_heads_v1 AS head
               ON head.peer_id = operation.peer_id
              AND head.tenant_id = operation.tenant_id
              AND head.site_id = operation.site_id
              AND head.robot_id = operation.robot_id
              AND head.robot_boot_id = operation.robot_boot_id
             WHERE operation.peer_id = ?1 AND operation.tenant_id = ?2
               AND operation.site_id = ?3 AND operation.robot_id = ?4
               AND operation.robot_boot_id = ?5
               AND acknowledgement.response_message_id = ?6
               AND acknowledgement.response_operation_digest = ?7
               AND acknowledgement.batch_id = ?8
               AND acknowledgement.batch_hash = ?9
               AND acknowledgement.canonical_ack_body_bytes = ?10
               AND head.pending_operation_order IS NULL
               AND head.canonical_cursor_bytes = acknowledgement.canonical_cursor_bytes",
            params![
                peer_id.bytes(),
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
                acknowledgement.response_message_id,
                acknowledgement.response_operation_digest,
                acknowledgement.batch_id,
                acknowledgement.batch_hash,
                acknowledgement.canonical_ack_body_bytes,
            ],
            |row| row.get::<_, i64>(0),
        )
        .is_ok_and(|count| count == 1)
}

fn parse_optional_u64(value: Option<String>) -> Result<Option<u64>, SyncStoreError> {
    value
        .map(|value| parse_u64(&value))
        .transpose()
        .map_err(|()| SyncStoreError::StorageCorrupt)
}

fn validate_maximum_events(maximum_events: usize) -> Result<(), SyncStoreError> {
    if maximum_events == 0 || maximum_events > MAX_EVENT_BATCH_COUNT {
        return Err(SyncStoreError::InvalidBound);
    }
    Ok(())
}

fn parse_u64(value: &str) -> Result<u64, ()> {
    if value.len() != 20 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(());
    }
    value.parse().map_err(|_| ())
}

fn fixed_uuid_v7(value: &[u8]) -> Option<[u8; 16]> {
    value
        .try_into()
        .ok()
        .filter(|identity| is_uuid_v7(*identity))
}

fn is_uuid_v7(value: [u8; 16]) -> bool {
    let uuid = Uuid::from_bytes(value);
    uuid.get_version_num() == 7 && uuid.get_variant() == Variant::RFC4122
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "rusqlite Result::map_err consumes its error and accepts this function directly"
)]
fn map_sqlite(error: rusqlite::Error) -> SyncStoreError {
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => SyncStoreError::Busy,
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
            SyncStoreError::StorageCorrupt
        }
        _ => SyncStoreError::StorageUnavailable,
    }
}
