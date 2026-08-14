//! Atomic local-development `PostgreSQL` persistence for Hub synchronization.
//!
//! This module intentionally issues only `LOCAL_DEVELOPMENT_ONLY` receipts.
//! It does not implement authenticated Hub authority, Evidence reclaim, or
//! artifact activation.

use std::error::Error;
use std::fmt::{Display, Formatter};

use engram_core::event::EventSchemaRegistration;
use engram_core::proto::{sync_message, Compression, SyncCursor};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use sha2::{Digest, Sha256};
use tokio_postgres::{Row, Transaction};
use uuid::{Uuid, Variant};

use crate::events::{
    append_local_candidate_robot_event_in_transaction, scope_transaction, DurableSiteEvent,
    EventAppendDisposition, EventAppendReason, EventAppendResult, SiteEventContext,
    SiteEventLedger, SiteEventLedgerError,
};
use crate::sync::state::{
    AuthoritativeLease, BodyKind, RawSyncMessage, SessionLease, TrustedSyncScope, ValidatedHello,
};

const LOCAL_AUTHORITY: &str = "local-development-only";
const MAX_EVENT_COUNT: usize = 64;
const MAX_EVENT_BYTES: usize = 1_048_576;
const MAX_BATCH_BYTES: usize = 4_194_304;
const MAX_PURPOSE_BYTES: usize = 256;
const BATCH_HASH_DOMAIN: &[u8] = b"engram.append-events.batch-hash/draft-v1\0";
const CURSOR_HASH_DOMAIN: &[u8] = b"ENGRAM\0LOCAL_SYNC_CURSOR\0DRAFT1\0";

/// Trusted Scope projected from authenticated transport identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSyncScope {
    trusted: TrustedSyncScope,
    actor_id: Uuid,
    purpose: String,
}

impl LocalSyncScope {
    /// Validates the authenticated Scope and audit context before it can reach
    /// the `PostgreSQL` synchronization boundary.
    ///
    /// # Errors
    ///
    /// Rejects an invalid trusted Scope, non-UUIDv7 actor, or an empty,
    /// untrimmed, non-graphic, or oversized purpose.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "the owned transport Scope is revalidated before storage"
    )]
    pub fn try_new(
        trusted: TrustedSyncScope,
        actor_id: Uuid,
        purpose: impl Into<String>,
    ) -> Result<Self, PostgresSyncError> {
        let trusted = TrustedSyncScope::try_new(
            trusted.tenant_id(),
            trusted.site_id(),
            trusted.robot_id(),
            trusted.robot_boot_id(),
        )
        .map_err(|_| PostgresSyncError::InvalidScope)?;
        let purpose = purpose.into();
        if !is_uuid_v7(actor_id)
            || purpose.is_empty()
            || purpose.len() > MAX_PURPOSE_BYTES
            || purpose.trim() != purpose
            || !purpose.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(PostgresSyncError::InvalidScope);
        }
        Ok(Self {
            trusted,
            actor_id,
            purpose,
        })
    }

    #[must_use]
    pub const fn trusted(&self) -> &TrustedSyncScope {
        &self.trusted
    }

    #[must_use]
    pub const fn actor_id(&self) -> Uuid {
        self.actor_id
    }

    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.purpose
    }
}

/// Opaque local cursor plus inspectable non-authoritative checkpoint fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSyncCursor {
    pub opaque_token: [u8; 32],
    pub checkpoint_receipt_id: Uuid,
    pub resolved_through_source_sequence: Option<u64>,
    pub durable_watermark: Option<u64>,
}

impl LocalSyncCursor {
    /// Projects the local checkpoint into the Draft cursor shape without
    /// changing its explicitly local-only authority.
    #[must_use]
    pub fn to_proto(&self, scope: &TrustedSyncScope) -> SyncCursor {
        SyncCursor {
            opaque_token: self.opaque_token.to_vec(),
            durably_resolved_through_source_sequence: self.resolved_through_source_sequence,
            tenant_id: scope.tenant_id().as_bytes().to_vec(),
            site_id: scope.site_id().as_bytes().to_vec(),
            robot_id: scope.robot_id().as_bytes().to_vec(),
            robot_boot_id: scope.robot_boot_id().as_bytes().to_vec(),
            checkpoint_receipt_id: self.checkpoint_receipt_id.as_bytes().to_vec(),
        }
    }
}

/// Session creation result after the arbitration transaction commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DurableSession {
    pub lease: SessionLease,
    pub cursor: LocalSyncCursor,
}

/// Exact validated Event-batch data. `event_wires` must be the original nested
/// Event bytes from the raw Sync body; callers must not decode and re-encode.
pub struct ValidatedEventBatch<'wire> {
    pub message_id: &'wire [u8],
    pub operation_digest: [u8; 32],
    pub batch_id: &'wire [u8],
    pub batch_sha256: [u8; 32],
    pub prior_cursor_token: [u8; 32],
    pub prior_cursor_receipt_id: Uuid,
    pub prior_cursor_resolved_through_source_sequence: Option<u64>,
    pub prior_cursor_scope: TrustedSyncScope,
    pub event_wires: &'wire [Vec<u8>],
}

impl<'wire> ValidatedEventBatch<'wire> {
    /// Extracts the already decoded Event-batch fields while retaining borrows
    /// of the exact Event wires captured by [`RawSyncMessage::parse_exact`].
    ///
    /// # Errors
    ///
    /// Rejects a non-Event body or a malformed candidate batch profile.
    #[allow(
        deprecated,
        reason = "the local candidate rejects the allocated typed Event field"
    )]
    pub fn from_raw(raw: &'wire RawSyncMessage) -> Result<Self, PostgresSyncError> {
        if raw.body_kind() != BodyKind::EventBatch {
            return Err(PostgresSyncError::InvalidBatch);
        }
        let sync_message::Body::EventBatch(batch) = raw
            .message()
            .body
            .as_ref()
            .ok_or(PostgresSyncError::InvalidBatch)?
        else {
            return Err(PostgresSyncError::InvalidBatch);
        };
        let operation_digest = raw
            .operation_digest()
            .try_into()
            .map_err(|_| PostgresSyncError::InvalidBatch)?;
        let batch_sha256 = batch
            .batch_hash
            .as_slice()
            .try_into()
            .map_err(|_| PostgresSyncError::InvalidBatch)?;
        let prior_cursor = batch
            .prior_cursor
            .as_ref()
            .ok_or(PostgresSyncError::InvalidCursor)?;
        let prior_cursor_token = prior_cursor
            .opaque_token
            .as_slice()
            .try_into()
            .map_err(|_| PostgresSyncError::InvalidCursor)?;
        let prior_cursor_receipt_id = uuid_from_wire(&prior_cursor.checkpoint_receipt_id)?;
        let prior_cursor_scope = TrustedSyncScope::try_new(
            uuid_from_wire(&prior_cursor.tenant_id)?,
            uuid_from_wire(&prior_cursor.site_id)?,
            uuid_from_wire(&prior_cursor.robot_id)?,
            uuid_from_wire(&prior_cursor.robot_boot_id)?,
        )
        .map_err(|_| PostgresSyncError::InvalidCursor)?;
        let validated = Self {
            message_id: &raw.message().message_id,
            operation_digest,
            batch_id: &batch.batch_id,
            batch_sha256,
            prior_cursor_token,
            prior_cursor_receipt_id,
            prior_cursor_resolved_through_source_sequence: prior_cursor
                .durably_resolved_through_source_sequence,
            prior_cursor_scope,
            event_wires: &batch.event_wires,
        };
        validate_batch_shape(
            &validated,
            batch.compression,
            batch.uncompressed_event_bytes,
        )?;
        if !batch.events.is_empty() {
            return Err(PostgresSyncError::InvalidBatch);
        }
        Ok(validated)
    }
}

/// Whether the operation was freshly applied or loaded from the exact replay
/// journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationApplication {
    Applied,
    Replayed,
}

/// Stable persisted result status for one input Event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalEventStatus {
    Accepted,
    Duplicate,
    Rejected,
    Quarantined,
}

/// A receipt can prove only a local atomic commit. It must never be promoted to
/// the protocol's `AUTHENTICATED_HUB` receipt authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDurabilityReceipt {
    pub receipt_id: Uuid,
    pub authority: &'static str,
    pub durable_event_id: Uuid,
}

/// One journaled Event result in exact input order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredEventResult {
    pub input_index: u32,
    pub exact_wire_sha256: [u8; 32],
    pub event_id: Option<Uuid>,
    pub source_sequence: Option<u64>,
    pub status: LocalEventStatus,
    pub reason: Option<EventAppendReason>,
    pub receipt: Option<LocalDurabilityReceipt>,
}

/// Atomic Event batch outcome returned only after commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredEventBatch {
    pub application: OperationApplication,
    pub message_id: Vec<u8>,
    pub batch_id: Vec<u8>,
    pub batch_sha256: [u8; 32],
    pub applied_lease: SessionLease,
    pub results: Vec<StoredEventResult>,
    pub committed_cursor: LocalSyncCursor,
}

/// Stable local store failures without attacker-controlled input data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostgresSyncError {
    InvalidScope,
    InvalidProtocolVersion,
    InvalidSession,
    InvalidCursor,
    InvalidBatch,
    SessionNotCurrent,
    SessionSuperseded,
    IdempotencyConflict,
    EventAdmission,
    Database,
    InvalidStoredState,
}

impl Display for PostgresSyncError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidScope => "sync Scope is invalid",
            Self::InvalidProtocolVersion => "selected sync protocol version is invalid",
            Self::InvalidSession => "sync session identifier is invalid",
            Self::InvalidCursor => "sync cursor is invalid for this Scope",
            Self::InvalidBatch => "sync Event batch is invalid",
            Self::SessionNotCurrent => "sync session is not current",
            Self::SessionSuperseded => "sync session was superseded",
            Self::IdempotencyConflict => "sync operation identity conflicts with durable state",
            Self::EventAdmission => "Event admission failed",
            Self::Database => "sync database operation failed",
            Self::InvalidStoredState => "sync durable state is invalid",
        })
    }
}

impl Error for PostgresSyncError {}

impl From<tokio_postgres::Error> for PostgresSyncError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

impl From<SiteEventLedgerError> for PostgresSyncError {
    fn from(error: SiteEventLedgerError) -> Self {
        match error {
            SiteEventLedgerError::InvalidContext | SiteEventLedgerError::LocalDatabaseRequired => {
                Self::InvalidScope
            }
            SiteEventLedgerError::InvalidStoredState => Self::InvalidStoredState,
            SiteEventLedgerError::Database => Self::Database,
            SiteEventLedgerError::InvalidSchemaRegistry
            | SiteEventLedgerError::PolicyAuthorityUnavailable => Self::EventAdmission,
        }
    }
}

/// Deep local store that owns session arbitration, replay, Event admission,
/// ordered local receipts, and cursor advancement in `PostgreSQL`.
pub struct PostgresSyncStore<'registry> {
    scope: LocalSyncScope,
    event_ledger: SiteEventLedger<'registry>,
}

impl<'registry> PostgresSyncStore<'registry> {
    /// Opens the store only against a loopback/Unix-socket `PostgreSQL` endpoint
    /// and records the explicit local source-policy candidate.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid Scope, non-local `PostgreSQL`, invalid schema
    /// registry, or a mismatched durable local policy candidate.
    pub async fn open_local_candidate(
        database_url: &str,
        scope: LocalSyncScope,
        registry: &'registry [EventSchemaRegistration<'registry>],
        candidate: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, PostgresSyncError> {
        if scope.trusted.robot_id() == Uuid::nil()
            || scope.trusted.robot_boot_id().get_version_num() != 7
            || scope.trusted.robot_boot_id().get_variant() != Variant::RFC4122
        {
            return Err(PostgresSyncError::InvalidScope);
        }
        let context = SiteEventContext::new(
            scope.trusted.tenant_id(),
            scope.trusted.site_id(),
            scope.actor_id,
            scope.purpose.clone(),
        )?;
        let event_ledger =
            SiteEventLedger::open_local_candidate(database_url, context, registry, candidate)
                .await?;
        Ok(Self {
            scope,
            event_ledger,
        })
    }

    /// Atomically creates the next session epoch and supersedes any earlier
    /// stream for the same tenant/site/robot/boot Scope.
    ///
    /// A reconnect must present any previously issued token for the same Scope;
    /// the returned cursor is always the exact current durable checkpoint.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid version/cursor or database state.
    pub async fn begin_session(
        &mut self,
        session_id: Uuid,
        selected_protocol_version: &str,
        presented_cursor: Option<&SyncCursor>,
    ) -> Result<DurableSession, PostgresSyncError> {
        validate_protocol_version(selected_protocol_version)?;
        if !is_uuid_v7(session_id) {
            return Err(PostgresSyncError::InvalidSession);
        }
        let presented_cursor = presented_cursor
            .map(|cursor| PresentedCursor::parse(cursor, &self.scope.trusted))
            .transpose()?;

        let scope = self.scope.clone();
        let transaction = self.event_ledger.client.transaction().await?;
        scope_transaction(&transaction, &self.event_ledger.context).await?;
        lock_scope(&transaction, &scope).await?;

        let head = load_head_for_update(&transaction, &scope).await?;
        let (session_epoch, cursor) = if let Some(head) = head {
            let presented_token = if let Some(presented) = presented_cursor {
                let durable = load_cursor(&transaction, &scope, &presented.opaque_token)
                    .await?
                    .ok_or(PostgresSyncError::InvalidCursor)?;
                if !presented.matches(&durable) {
                    return Err(PostgresSyncError::InvalidCursor);
                }
                Some(presented.opaque_token)
            } else if initial_cursor_recovery_allowed(&transaction, &scope, &head).await? {
                None
            } else {
                return Err(PostgresSyncError::InvalidCursor);
            };
            let next_epoch = head
                .lease
                .session_epoch
                .checked_add(1)
                .ok_or(PostgresSyncError::InvalidStoredState)?;
            insert_session(
                &transaction,
                &scope,
                session_id,
                next_epoch,
                selected_protocol_version,
                presented_token.as_ref().map(<[u8; 32]>::as_slice),
            )
            .await?;
            update_active_session(&transaction, &scope, session_id, next_epoch).await?;
            (next_epoch, head.cursor)
        } else {
            if presented_cursor.is_some() {
                return Err(PostgresSyncError::InvalidCursor);
            }
            let session_epoch = 1;
            let initial_token = initial_cursor_token(&scope);
            let initial_receipt_id = allocate_uuidv7(&transaction).await?;
            insert_initial_head(
                &transaction,
                &scope,
                session_id,
                session_epoch,
                &initial_token,
                initial_receipt_id,
            )
            .await?;
            insert_session(
                &transaction,
                &scope,
                session_id,
                session_epoch,
                selected_protocol_version,
                None,
            )
            .await?;
            let cursor = insert_checkpoint(
                &transaction,
                &scope,
                CheckpointInsert {
                    session_id,
                    session_epoch,
                    operation_message_id: None,
                    cursor_token: initial_token,
                    cursor_receipt_id: initial_receipt_id,
                    resolved_through: None,
                    durable_watermark: None,
                },
            )
            .await?;
            update_head_cursor(&transaction, &scope, &cursor).await?;
            (session_epoch, cursor)
        };

        transaction.commit().await?;
        Ok(DurableSession {
            lease: SessionLease {
                session_id,
                session_epoch,
            },
            cursor,
        })
    }

    /// Creates a session directly from the pure state's validated Hello.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::begin_session`].
    pub async fn begin_validated_session(
        &mut self,
        session_id: Uuid,
        hello: &ValidatedHello,
    ) -> Result<DurableSession, PostgresSyncError> {
        self.begin_session(session_id, hello.selected_version(), hello.resume_cursor())
            .await
    }

    /// Loads the current durable lease for the pure state machine. The later
    /// effect transaction still rechecks it under row lock, closing the race
    /// between stream validation and persistence.
    ///
    /// # Errors
    ///
    /// Returns an error when the Scope has no current session or stored state
    /// is invalid.
    pub async fn authoritative_lease(&mut self) -> Result<AuthoritativeLease, PostgresSyncError> {
        let scope = self.scope.clone();
        let transaction = self.event_ledger.client.transaction().await?;
        scope_transaction(&transaction, &self.event_ledger.context).await?;
        let lease = load_head_for_update(&transaction, &scope)
            .await?
            .ok_or(PostgresSyncError::SessionNotCurrent)?
            .lease;
        transaction.commit().await?;
        Ok(lease)
    }

    /// Applies a validated exact-wire Event batch and its sync bookkeeping in
    /// one transaction. The current lease is checked before any durable effect.
    ///
    /// # Errors
    ///
    /// Returns an error for stale/superseded leases, malformed batches,
    /// identity conflicts, Event-admission failures, or invalid stored state.
    pub async fn append_event_batch(
        &mut self,
        lease: SessionLease,
        batch: ValidatedEventBatch<'_>,
    ) -> Result<StoredEventBatch, PostgresSyncError> {
        validate_batch(&batch)?;

        let scope = self.scope.clone();
        let SiteEventLedger {
            client,
            context,
            schema_admission,
            local_candidate,
        } = &mut self.event_ledger;
        let candidate = local_candidate
            .as_ref()
            .ok_or(PostgresSyncError::EventAdmission)?;
        let transaction = client.transaction().await?;
        scope_transaction(&transaction, context).await?;

        let head = require_current_lease(&transaction, &scope, &lease).await?;
        require_known_batch_cursor(&transaction, &scope, &batch).await?;
        if let Some(stored) = load_operation(&transaction, &scope, batch.message_id).await? {
            if stored.operation_digest != batch.operation_digest
                || stored.batch_id != batch.batch_id
                || stored.batch_sha256 != batch.batch_sha256
            {
                return Err(PostgresSyncError::IdempotencyConflict);
            }
            let replay =
                load_stored_batch(&transaction, &scope, stored, OperationApplication::Replayed)
                    .await?;
            transaction.commit().await?;
            return Ok(replay);
        }
        if !batch_cursor_matches(&batch, &head.cursor) {
            return Err(PostgresSyncError::InvalidCursor);
        }
        if batch_identity_exists(&transaction, &scope, batch.batch_id).await? {
            return Err(PostgresSyncError::IdempotencyConflict);
        }

        let mut results = Vec::with_capacity(batch.event_wires.len());
        for (input_index, wire) in batch.event_wires.iter().enumerate() {
            let append = append_local_candidate_robot_event_in_transaction(
                &transaction,
                schema_admission,
                candidate,
                context,
                wire,
                scope.trusted.robot_id(),
                scope.trusted.robot_boot_id(),
            )
            .await?;
            results.push(stored_result(input_index, wire, append)?);
        }

        insert_event_results(&transaction, &scope, batch.message_id, &mut results).await?;
        let durable_watermark = load_durable_watermark(&transaction, &scope).await?;
        let resolved_through = load_contiguous_checkpoint(
            &transaction,
            &scope,
            head.cursor.resolved_through_source_sequence,
        )
        .await?;
        let cursor = if resolved_through == head.cursor.resolved_through_source_sequence {
            LocalSyncCursor {
                durable_watermark,
                ..head.cursor
            }
        } else {
            let token = next_cursor_token(
                &scope,
                &head.cursor.opaque_token,
                resolved_through,
                &batch.operation_digest,
            );
            let cursor_receipt_id = allocate_uuidv7(&transaction).await?;
            insert_checkpoint(
                &transaction,
                &scope,
                CheckpointInsert {
                    session_id: lease.session_id,
                    session_epoch: lease.session_epoch,
                    operation_message_id: Some(batch.message_id),
                    cursor_token: token,
                    cursor_receipt_id,
                    resolved_through,
                    durable_watermark,
                },
            )
            .await?
        };

        insert_operation(&transaction, &scope, &lease, &batch, &cursor).await?;
        update_head_cursor(&transaction, &scope, &cursor).await?;
        transaction.commit().await?;

        Ok(StoredEventBatch {
            application: OperationApplication::Applied,
            message_id: batch.message_id.to_vec(),
            batch_id: batch.batch_id.to_vec(),
            batch_sha256: batch.batch_sha256,
            applied_lease: lease,
            results,
            committed_cursor: cursor,
        })
    }

    /// Extracts and atomically applies a raw-validated Event batch without
    /// re-encoding any nested Event bytes.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`ValidatedEventBatch::from_raw`] and
    /// [`Self::append_event_batch`].
    pub async fn append_raw_event_batch(
        &mut self,
        lease: SessionLease,
        raw: &RawSyncMessage,
    ) -> Result<StoredEventBatch, PostgresSyncError> {
        let batch = ValidatedEventBatch::from_raw(raw)?;
        self.append_event_batch(lease, batch).await
    }
}

#[derive(Clone)]
struct StoredHead {
    lease: SessionLease,
    cursor: LocalSyncCursor,
}

#[derive(Clone)]
struct StoredOperation {
    message_id: Vec<u8>,
    operation_digest: [u8; 32],
    batch_id: Vec<u8>,
    batch_sha256: [u8; 32],
    applied_lease: SessionLease,
    cursor: LocalSyncCursor,
}

#[derive(Clone, Copy)]
struct PresentedCursor {
    opaque_token: [u8; 32],
    checkpoint_receipt_id: Uuid,
    resolved_through_source_sequence: Option<u64>,
}

impl PresentedCursor {
    fn parse(cursor: &SyncCursor, scope: &TrustedSyncScope) -> Result<Self, PostgresSyncError> {
        if cursor.tenant_id.as_slice() != scope.tenant_id().as_bytes()
            || cursor.site_id.as_slice() != scope.site_id().as_bytes()
            || cursor.robot_id.as_slice() != scope.robot_id().as_bytes()
            || cursor.robot_boot_id.as_slice() != scope.robot_boot_id().as_bytes()
        {
            return Err(PostgresSyncError::InvalidCursor);
        }
        Ok(Self {
            opaque_token: cursor
                .opaque_token
                .as_slice()
                .try_into()
                .map_err(|_| PostgresSyncError::InvalidCursor)?,
            checkpoint_receipt_id: uuid_from_wire(&cursor.checkpoint_receipt_id)?,
            resolved_through_source_sequence: cursor.durably_resolved_through_source_sequence,
        })
    }

    fn matches(self, cursor: &LocalSyncCursor) -> bool {
        self.opaque_token == cursor.opaque_token
            && self.checkpoint_receipt_id == cursor.checkpoint_receipt_id
            && self.resolved_through_source_sequence == cursor.resolved_through_source_sequence
    }
}

fn batch_cursor_matches(batch: &ValidatedEventBatch<'_>, cursor: &LocalSyncCursor) -> bool {
    batch.prior_cursor_token == cursor.opaque_token
        && batch.prior_cursor_receipt_id == cursor.checkpoint_receipt_id
        && batch.prior_cursor_resolved_through_source_sequence
            == cursor.resolved_through_source_sequence
}

async fn require_known_batch_cursor(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    batch: &ValidatedEventBatch<'_>,
) -> Result<(), PostgresSyncError> {
    if batch.prior_cursor_scope != scope.trusted {
        return Err(PostgresSyncError::InvalidCursor);
    }
    let durable = load_cursor(transaction, scope, &batch.prior_cursor_token)
        .await?
        .ok_or(PostgresSyncError::InvalidCursor)?;
    if batch_cursor_matches(batch, &durable) {
        Ok(())
    } else {
        Err(PostgresSyncError::InvalidCursor)
    }
}

fn validate_protocol_version(version: &str) -> Result<(), PostgresSyncError> {
    if version.is_empty()
        || version.len() > 128
        || !version.is_ascii()
        || version.trim() != version
        || version.contains('+')
    {
        return Err(PostgresSyncError::InvalidProtocolVersion);
    }
    Ok(())
}

fn is_uuid_v7(value: Uuid) -> bool {
    value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122
}

fn validate_batch(batch: &ValidatedEventBatch<'_>) -> Result<(), PostgresSyncError> {
    if batch.message_id.is_empty()
        || batch.message_id.len() > 64
        || batch.batch_id.is_empty()
        || batch.batch_id.len() > 64
        || batch.event_wires.is_empty()
        || batch.event_wires.len() > MAX_EVENT_COUNT
        || batch
            .event_wires
            .iter()
            .any(|wire| wire.len() > MAX_EVENT_BYTES)
        || batch
            .event_wires
            .iter()
            .try_fold(0_usize, |total, wire| total.checked_add(wire.len()))
            .is_none_or(|total| total > MAX_BATCH_BYTES)
        || ordered_batch_hash(batch.event_wires) != batch.batch_sha256
    {
        return Err(PostgresSyncError::InvalidBatch);
    }
    Ok(())
}

fn validate_batch_shape(
    batch: &ValidatedEventBatch<'_>,
    compression: i32,
    declared_bytes: u64,
) -> Result<(), PostgresSyncError> {
    validate_batch(batch)?;
    let exact_bytes = batch
        .event_wires
        .iter()
        .try_fold(0_u64, |total, wire| {
            total.checked_add(u64::try_from(wire.len()).ok()?)
        })
        .ok_or(PostgresSyncError::InvalidBatch)?;
    if compression != Compression::None as i32 || declared_bytes != exact_bytes {
        return Err(PostgresSyncError::InvalidBatch);
    }
    Ok(())
}

async fn allocate_uuidv7(transaction: &Transaction<'_>) -> Result<Uuid, PostgresSyncError> {
    Ok(transaction.query_one("SELECT uuidv7()", &[]).await?.get(0))
}

async fn lock_scope(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
) -> Result<(), PostgresSyncError> {
    let lock_identity = format!(
        "{}:{}:{}:{}",
        scope.trusted.tenant_id(),
        scope.trusted.site_id(),
        scope.trusted.robot_id(),
        scope.trusted.robot_boot_id()
    );
    transaction
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))",
            &[&lock_identity],
        )
        .await?;
    Ok(())
}

async fn load_head_for_update(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
) -> Result<Option<StoredHead>, PostgresSyncError> {
    transaction
        .query_opt(
            "SELECT active_session_id, active_session_epoch::text,
                    current_cursor_token, cursor_receipt_id,
                    resolved_through_source_sequence::text,
                    durable_watermark::text
             FROM engram.hub_sync_heads
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
             FOR UPDATE",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
            ],
        )
        .await?
        .map(|row| stored_head(&row))
        .transpose()
}

fn stored_head(row: &Row) -> Result<StoredHead, PostgresSyncError> {
    Ok(StoredHead {
        lease: SessionLease {
            session_id: row.get(0),
            session_epoch: parse_u64(&row.get::<_, String>(1))?,
        },
        cursor: LocalSyncCursor {
            opaque_token: exact_digest(row.get(2))?,
            checkpoint_receipt_id: row
                .get::<_, Option<Uuid>>(3)
                .ok_or(PostgresSyncError::InvalidStoredState)?,
            resolved_through_source_sequence: parse_optional_u64(
                row.get::<_, Option<String>>(4).as_deref(),
            )?,
            durable_watermark: parse_optional_u64(row.get::<_, Option<String>>(5).as_deref())?,
        },
    })
}

async fn load_cursor(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    token: &[u8],
) -> Result<Option<LocalSyncCursor>, PostgresSyncError> {
    transaction
        .query_opt(
            "SELECT cursor_receipt_id, resolved_through_source_sequence::text,
                    durable_watermark::text
             FROM engram.hub_sync_checkpoints
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND cursor_token = $5",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &token,
            ],
        )
        .await?
        .map(|row| {
            Ok(LocalSyncCursor {
                opaque_token: token
                    .try_into()
                    .map_err(|_| PostgresSyncError::InvalidStoredState)?,
                checkpoint_receipt_id: row.get(0),
                resolved_through_source_sequence: parse_optional_u64(
                    row.get::<_, Option<String>>(1).as_deref(),
                )?,
                durable_watermark: parse_optional_u64(row.get::<_, Option<String>>(2).as_deref())?,
            })
        })
        .transpose()
}

async fn initial_cursor_recovery_allowed(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    head: &StoredHead,
) -> Result<bool, PostgresSyncError> {
    if head.cursor.opaque_token != initial_cursor_token(scope)
        || head.cursor.resolved_through_source_sequence.is_some()
        || head.cursor.durable_watermark.is_some()
    {
        return Ok(false);
    }
    Ok(transaction
        .query_one(
            "SELECT EXISTS (
                 SELECT 1
                 FROM engram.hub_sync_checkpoints AS checkpoint
                 WHERE checkpoint.tenant_id = $1
                   AND checkpoint.site_id = $2
                   AND checkpoint.robot_id = $3
                   AND checkpoint.robot_boot_id = $4
                   AND checkpoint.cursor_token = $5
                   AND checkpoint.cursor_receipt_id = $6
                   AND checkpoint.operation_message_id IS NULL
                   AND checkpoint.resolved_through_source_sequence IS NULL
                   AND checkpoint.durable_watermark IS NULL
             )
             AND NOT EXISTS (
                 SELECT 1
                 FROM engram.hub_sync_operations AS operation
                 WHERE operation.tenant_id = $1
                   AND operation.site_id = $2
                   AND operation.robot_id = $3
                   AND operation.robot_boot_id = $4
             )
             AND NOT EXISTS (
                 SELECT 1
                 FROM engram.hub_sync_event_results AS result
                 WHERE result.tenant_id = $1
                   AND result.site_id = $2
                   AND result.robot_id = $3
                   AND result.robot_boot_id = $4
             )",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &head.cursor.opaque_token.as_slice(),
                &head.cursor.checkpoint_receipt_id,
            ],
        )
        .await?
        .get(0))
}

async fn insert_initial_head(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    session_id: Uuid,
    session_epoch: u64,
    cursor_token: &[u8; 32],
    cursor_receipt_id: Uuid,
) -> Result<(), PostgresSyncError> {
    let epoch = session_epoch.to_string();
    transaction
        .execute(
            "INSERT INTO engram.hub_sync_heads (
                tenant_id, site_id, robot_id, robot_boot_id,
                active_session_id, active_session_epoch, current_cursor_token,
                cursor_receipt_id, admission_scope, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6::text::numeric, $7, $8, $9,
                       ARRAY[$10::text]::text[])",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &session_id,
                &epoch,
                &cursor_token.as_slice(),
                &cursor_receipt_id,
                &LOCAL_AUTHORITY,
                &scope.purpose,
            ],
        )
        .await?;
    Ok(())
}

async fn insert_session(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    session_id: Uuid,
    session_epoch: u64,
    version: &str,
    presented_cursor: Option<&[u8]>,
) -> Result<(), PostgresSyncError> {
    let epoch = session_epoch.to_string();
    transaction
        .execute(
            "INSERT INTO engram.hub_sync_sessions (
                tenant_id, site_id, robot_id, robot_boot_id, session_id,
                session_epoch, selected_protocol_version,
                presented_cursor_token, admission_scope, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6::text::numeric, $7, $8, $9,
                       ARRAY[$10::text]::text[])",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &session_id,
                &epoch,
                &version,
                &presented_cursor,
                &LOCAL_AUTHORITY,
                &scope.purpose,
            ],
        )
        .await?;
    Ok(())
}

async fn update_active_session(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    session_id: Uuid,
    session_epoch: u64,
) -> Result<(), PostgresSyncError> {
    let epoch = session_epoch.to_string();
    let updated = transaction
        .execute(
            "UPDATE engram.hub_sync_heads
             SET active_session_id = $5,
                 active_session_epoch = $6::text::numeric,
                 updated_at = clock_timestamp()
            WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &session_id,
                &epoch,
            ],
        )
        .await?;
    if updated != 1 {
        return Err(PostgresSyncError::InvalidStoredState);
    }
    Ok(())
}

struct CheckpointInsert<'message> {
    session_id: Uuid,
    session_epoch: u64,
    operation_message_id: Option<&'message [u8]>,
    cursor_token: [u8; 32],
    cursor_receipt_id: Uuid,
    resolved_through: Option<u64>,
    durable_watermark: Option<u64>,
}

async fn insert_checkpoint(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    checkpoint: CheckpointInsert<'_>,
) -> Result<LocalSyncCursor, PostgresSyncError> {
    let epoch = checkpoint.session_epoch.to_string();
    let resolved = checkpoint.resolved_through.map(|value| value.to_string());
    let watermark = checkpoint.durable_watermark.map(|value| value.to_string());
    let row = transaction
        .query_one(
            "INSERT INTO engram.hub_sync_checkpoints (
                tenant_id, site_id, robot_id, robot_boot_id, cursor_token,
                cursor_receipt_id,
                created_by_session_id, created_by_session_epoch,
                operation_message_id, resolved_through_source_sequence,
                durable_watermark, receipt_authority, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::numeric, $9,
                       $10::text::numeric, $11::text::numeric, $12,
                       ARRAY[$13::text]::text[])
             RETURNING cursor_receipt_id",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &checkpoint.cursor_token.as_slice(),
                &checkpoint.cursor_receipt_id,
                &checkpoint.session_id,
                &epoch,
                &checkpoint.operation_message_id,
                &resolved,
                &watermark,
                &LOCAL_AUTHORITY,
                &scope.purpose,
            ],
        )
        .await?;
    Ok(LocalSyncCursor {
        opaque_token: checkpoint.cursor_token,
        checkpoint_receipt_id: row.get(0),
        resolved_through_source_sequence: checkpoint.resolved_through,
        durable_watermark: checkpoint.durable_watermark,
    })
}

async fn update_head_cursor(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    cursor: &LocalSyncCursor,
) -> Result<(), PostgresSyncError> {
    let resolved = cursor
        .resolved_through_source_sequence
        .map(|value| value.to_string());
    let watermark = cursor.durable_watermark.map(|value| value.to_string());
    let updated = transaction
        .execute(
            "UPDATE engram.hub_sync_heads
             SET current_cursor_token = $5,
                 cursor_receipt_id = $6,
                 resolved_through_source_sequence = $7::text::numeric,
                 durable_watermark = $8::text::numeric,
                 updated_at = clock_timestamp()
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &cursor.opaque_token.as_slice(),
                &cursor.checkpoint_receipt_id,
                &resolved,
                &watermark,
            ],
        )
        .await?;
    if updated != 1 {
        return Err(PostgresSyncError::InvalidStoredState);
    }
    Ok(())
}

async fn require_current_lease(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    lease: &SessionLease,
) -> Result<StoredHead, PostgresSyncError> {
    let head = load_head_for_update(transaction, scope)
        .await?
        .ok_or(PostgresSyncError::SessionNotCurrent)?;
    if &head.lease == lease {
        return Ok(head);
    }
    if head.lease.session_epoch > lease.session_epoch {
        return Err(PostgresSyncError::SessionSuperseded);
    }
    Err(PostgresSyncError::SessionNotCurrent)
}

async fn load_operation(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    message_id: &[u8],
) -> Result<Option<StoredOperation>, PostgresSyncError> {
    transaction
        .query_opt(
            "SELECT operation_digest, batch_id, batch_sha256,
                    applied_session_id, applied_session_epoch::text,
                    committed_cursor_token,
                    resolved_through_source_sequence::text,
                    durable_watermark::text
             FROM engram.hub_sync_operations
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND message_id = $5",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &message_id,
            ],
        )
        .await?
        .map(|row| {
            Ok(StoredOperation {
                message_id: message_id.to_vec(),
                operation_digest: exact_digest(row.get(0))?,
                batch_id: row.get(1),
                batch_sha256: exact_digest(row.get(2))?,
                applied_lease: SessionLease {
                    session_id: row.get(3),
                    session_epoch: parse_u64(&row.get::<_, String>(4))?,
                },
                cursor: LocalSyncCursor {
                    opaque_token: exact_digest(row.get(5))?,
                    checkpoint_receipt_id: Uuid::nil(),
                    resolved_through_source_sequence: parse_optional_u64(
                        row.get::<_, Option<String>>(6).as_deref(),
                    )?,
                    durable_watermark: parse_optional_u64(
                        row.get::<_, Option<String>>(7).as_deref(),
                    )?,
                },
            })
        })
        .transpose()
}

async fn batch_identity_exists(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    batch_id: &[u8],
) -> Result<bool, PostgresSyncError> {
    Ok(transaction
        .query_opt(
            "SELECT 1 FROM engram.hub_sync_operations
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND batch_id = $5",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &batch_id,
            ],
        )
        .await?
        .is_some())
}

fn stored_result(
    input_index: usize,
    wire: &[u8],
    append: EventAppendResult,
) -> Result<StoredEventResult, PostgresSyncError> {
    let exact_wire_sha256 = Sha256::digest(wire).into();
    let result = match append.disposition {
        EventAppendDisposition::Accepted(durable) => durable_result(
            input_index,
            exact_wire_sha256,
            LocalEventStatus::Accepted,
            durable,
        )?,
        EventAppendDisposition::Duplicate(durable) => durable_result(
            input_index,
            exact_wire_sha256,
            LocalEventStatus::Duplicate,
            durable,
        )?,
        EventAppendDisposition::Rejected(reason) => StoredEventResult {
            input_index: u32::try_from(input_index).map_err(|_| PostgresSyncError::InvalidBatch)?,
            exact_wire_sha256,
            event_id: append.event_id,
            source_sequence: None,
            status: LocalEventStatus::Rejected,
            reason: Some(reason),
            receipt: None,
        },
        EventAppendDisposition::Quarantined(reason) => StoredEventResult {
            input_index: u32::try_from(input_index).map_err(|_| PostgresSyncError::InvalidBatch)?,
            exact_wire_sha256,
            event_id: append.event_id,
            source_sequence: None,
            status: LocalEventStatus::Quarantined,
            reason: Some(reason),
            receipt: None,
        },
    };
    Ok(result)
}

fn durable_result(
    input_index: usize,
    exact_wire_sha256: [u8; 32],
    status: LocalEventStatus,
    durable: DurableSiteEvent,
) -> Result<StoredEventResult, PostgresSyncError> {
    let source_sequence = durable
        .source_sequence
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    Ok(StoredEventResult {
        input_index: u32::try_from(input_index).map_err(|_| PostgresSyncError::InvalidBatch)?,
        exact_wire_sha256,
        event_id: Some(durable.event_id),
        source_sequence: Some(source_sequence),
        status,
        reason: None,
        receipt: Some(LocalDurabilityReceipt {
            receipt_id: Uuid::nil(),
            authority: LOCAL_AUTHORITY,
            durable_event_id: durable.event_id,
        }),
    })
}

async fn insert_event_results(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    message_id: &[u8],
    results: &mut [StoredEventResult],
) -> Result<(), PostgresSyncError> {
    for result in results {
        let input_index =
            i16::try_from(result.input_index).map_err(|_| PostgresSyncError::InvalidStoredState)?;
        let sequence = result.source_sequence.map(|value| value.to_string());
        let status = status_code(result.status);
        let reason = result.reason.map(reason_code);
        let durable_event_id = result.receipt.map(|receipt| receipt.durable_event_id);
        let row = transaction
            .query_one(
                "INSERT INTO engram.hub_sync_event_results (
                    tenant_id, site_id, robot_id, robot_boot_id, message_id,
                    input_index, exact_wire_sha256, claimed_event_id,
                    durable_event_id, source_sequence, result_status, reason_code,
                    receipt_id, receipt_authority, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8, $9,
                    $10::text::numeric, $11, $12,
                    CASE WHEN $9::uuid IS NULL THEN NULL ELSE uuidv7() END,
                    CASE WHEN $9::uuid IS NULL THEN NULL ELSE $13::text END,
                    ARRAY[$14::text]::text[]
                 ) RETURNING receipt_id",
                &[
                    &scope.trusted.tenant_id(),
                    &scope.trusted.site_id(),
                    &scope.trusted.robot_id(),
                    &scope.trusted.robot_boot_id(),
                    &message_id,
                    &input_index,
                    &result.exact_wire_sha256.as_slice(),
                    &result.event_id,
                    &durable_event_id,
                    &sequence,
                    &status,
                    &reason,
                    &LOCAL_AUTHORITY,
                    &scope.purpose,
                ],
            )
            .await?;
        let receipt_id = row.get::<_, Option<Uuid>>(0);
        match (result.receipt.as_mut(), receipt_id) {
            (Some(receipt), Some(receipt_id)) => receipt.receipt_id = receipt_id,
            (None, None) => {}
            _ => return Err(PostgresSyncError::InvalidStoredState),
        }
    }
    Ok(())
}

async fn load_durable_watermark(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
) -> Result<Option<u64>, PostgresSyncError> {
    let row = transaction
        .query_one(
            "SELECT max(source_sequence)::text
             FROM engram.hub_sync_event_results
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND receipt_id IS NOT NULL",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
            ],
        )
        .await?;
    parse_optional_u64(row.get::<_, Option<String>>(0).as_deref())
}

async fn load_contiguous_checkpoint(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    current: Option<u64>,
) -> Result<Option<u64>, PostgresSyncError> {
    if current == Some(u64::MAX) {
        return Ok(current);
    }
    let next = current.map_or(0, |value| value + 1).to_string();
    let row = transaction
        .query_one(
            "WITH RECURSIVE contiguous(source_sequence) AS (
                 SELECT $5::text::numeric
                 WHERE EXISTS (
                     SELECT 1 FROM engram.hub_sync_event_results
                     WHERE tenant_id = $1 AND site_id = $2
                       AND robot_id = $3 AND robot_boot_id = $4
                       AND source_sequence = $5::text::numeric
                       AND receipt_id IS NOT NULL
                 )
                 UNION ALL
                 SELECT contiguous.source_sequence + 1
                 FROM contiguous
                 WHERE contiguous.source_sequence < 18446744073709551615
                   AND EXISTS (
                       SELECT 1 FROM engram.hub_sync_event_results
                       WHERE tenant_id = $1 AND site_id = $2
                         AND robot_id = $3 AND robot_boot_id = $4
                         AND source_sequence = contiguous.source_sequence + 1
                         AND receipt_id IS NOT NULL
                   )
             )
             SELECT max(source_sequence)::text FROM contiguous",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &next,
            ],
        )
        .await?;
    Ok(parse_optional_u64(row.get::<_, Option<String>>(0).as_deref())?.or(current))
}

async fn insert_operation(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    lease: &SessionLease,
    batch: &ValidatedEventBatch<'_>,
    cursor: &LocalSyncCursor,
) -> Result<(), PostgresSyncError> {
    let epoch = lease.session_epoch.to_string();
    let resolved = cursor
        .resolved_through_source_sequence
        .map(|value| value.to_string());
    let watermark = cursor.durable_watermark.map(|value| value.to_string());
    transaction
        .execute(
            "INSERT INTO engram.hub_sync_operations (
                tenant_id, site_id, robot_id, robot_boot_id, message_id,
                operation_digest, batch_id, batch_sha256, applied_session_id,
                applied_session_epoch, committed_cursor_token,
                resolved_through_source_sequence, durable_watermark,
                admission_scope, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9,
                       $10::text::numeric, $11, $12::text::numeric,
                       $13::text::numeric, $14, ARRAY[$15::text]::text[])",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &batch.message_id,
                &batch.operation_digest.as_slice(),
                &batch.batch_id,
                &batch.batch_sha256.as_slice(),
                &lease.session_id,
                &epoch,
                &cursor.opaque_token.as_slice(),
                &resolved,
                &watermark,
                &LOCAL_AUTHORITY,
                &scope.purpose,
            ],
        )
        .await?;
    Ok(())
}

async fn load_stored_batch(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    mut operation: StoredOperation,
    application: OperationApplication,
) -> Result<StoredEventBatch, PostgresSyncError> {
    let checkpoint = transaction
        .query_opt(
            "SELECT cursor_receipt_id
             FROM engram.hub_sync_checkpoints
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND cursor_token = $5",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &operation.cursor.opaque_token.as_slice(),
            ],
        )
        .await?
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    operation.cursor.checkpoint_receipt_id = checkpoint.get(0);

    let rows = transaction
        .query(
            "SELECT input_index, exact_wire_sha256, claimed_event_id,
                    source_sequence::text, result_status, reason_code,
                    receipt_id, durable_event_id
             FROM engram.hub_sync_event_results
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND message_id = $5
             ORDER BY input_index",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &operation.message_id,
            ],
        )
        .await?;
    let results = rows
        .iter()
        .map(stored_result_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    if results.is_empty()
        || results
            .iter()
            .enumerate()
            .any(|(index, result)| usize::try_from(result.input_index) != Ok(index))
    {
        return Err(PostgresSyncError::InvalidStoredState);
    }

    Ok(StoredEventBatch {
        application,
        message_id: operation.message_id,
        batch_id: operation.batch_id,
        batch_sha256: operation.batch_sha256,
        applied_lease: operation.applied_lease,
        results,
        committed_cursor: operation.cursor,
    })
}

fn stored_result_from_row(row: &Row) -> Result<StoredEventResult, PostgresSyncError> {
    let status = parse_status(row.get::<_, String>(4).as_str())?;
    let reason = row
        .get::<_, Option<String>>(5)
        .map(|code| parse_reason(&code))
        .transpose()?;
    let receipt_id: Option<Uuid> = row.get(6);
    let durable_event_id: Option<Uuid> = row.get(7);
    let receipt = match (receipt_id, durable_event_id) {
        (Some(receipt_id), Some(durable_event_id)) => Some(LocalDurabilityReceipt {
            receipt_id,
            authority: LOCAL_AUTHORITY,
            durable_event_id,
        }),
        (None, None) => None,
        _ => return Err(PostgresSyncError::InvalidStoredState),
    };
    Ok(StoredEventResult {
        input_index: u32::try_from(row.get::<_, i16>(0))
            .map_err(|_| PostgresSyncError::InvalidStoredState)?,
        exact_wire_sha256: exact_digest(row.get(1))?,
        event_id: row.get(2),
        source_sequence: parse_optional_u64(row.get::<_, Option<String>>(3).as_deref())?,
        status,
        reason,
        receipt,
    })
}

fn ordered_batch_hash<T: AsRef<[u8]>>(wires: &[T]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(BATCH_HASH_DOMAIN);
    hasher.update(u64::try_from(wires.len()).unwrap_or(u64::MAX).to_be_bytes());
    for wire in wires {
        let wire = wire.as_ref();
        hasher.update(u64::try_from(wire.len()).unwrap_or(u64::MAX).to_be_bytes());
        hasher.update(wire);
    }
    hasher.finalize().into()
}

fn initial_cursor_token(scope: &LocalSyncScope) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(CURSOR_HASH_DOMAIN);
    hasher.update(scope.trusted.tenant_id().as_bytes());
    hasher.update(scope.trusted.site_id().as_bytes());
    hasher.update(scope.trusted.robot_id().as_bytes());
    hasher.update(scope.trusted.robot_boot_id().as_bytes());
    hasher.update([0]);
    hasher.finalize().into()
}

fn next_cursor_token(
    scope: &LocalSyncScope,
    previous: &[u8; 32],
    resolved_through: Option<u64>,
    operation_digest: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(CURSOR_HASH_DOMAIN);
    hasher.update(scope.trusted.tenant_id().as_bytes());
    hasher.update(scope.trusted.site_id().as_bytes());
    hasher.update(scope.trusted.robot_id().as_bytes());
    hasher.update(scope.trusted.robot_boot_id().as_bytes());
    hasher.update(previous);
    if let Some(sequence) = resolved_through {
        hasher.update([1]);
        hasher.update(sequence.to_be_bytes());
    } else {
        hasher.update([0]);
    }
    hasher.update(operation_digest);
    hasher.finalize().into()
}

fn exact_digest(bytes: Vec<u8>) -> Result<[u8; 32], PostgresSyncError> {
    bytes
        .try_into()
        .map_err(|_| PostgresSyncError::InvalidStoredState)
}

fn parse_u64(value: &str) -> Result<u64, PostgresSyncError> {
    value
        .parse()
        .map_err(|_| PostgresSyncError::InvalidStoredState)
}

fn parse_optional_u64(value: Option<&str>) -> Result<Option<u64>, PostgresSyncError> {
    value.map(parse_u64).transpose()
}

fn uuid_from_wire(value: &[u8]) -> Result<Uuid, PostgresSyncError> {
    Uuid::from_slice(value).map_err(|_| PostgresSyncError::InvalidCursor)
}

const fn status_code(status: LocalEventStatus) -> &'static str {
    match status {
        LocalEventStatus::Accepted => "ACCEPTED",
        LocalEventStatus::Duplicate => "DUPLICATE",
        LocalEventStatus::Rejected => "REJECTED",
        LocalEventStatus::Quarantined => "QUARANTINED",
    }
}

fn parse_status(code: &str) -> Result<LocalEventStatus, PostgresSyncError> {
    match code {
        "ACCEPTED" => Ok(LocalEventStatus::Accepted),
        "DUPLICATE" => Ok(LocalEventStatus::Duplicate),
        "REJECTED" => Ok(LocalEventStatus::Rejected),
        "QUARANTINED" => Ok(LocalEventStatus::Quarantined),
        _ => Err(PostgresSyncError::InvalidStoredState),
    }
}

const fn reason_code(reason: EventAppendReason) -> &'static str {
    match reason {
        EventAppendReason::InvalidEnvelope => "INVALID_ENVELOPE",
        EventAppendReason::UnknownSchema => "UNKNOWN_SCHEMA",
        EventAppendReason::IntegrityOrSourceRejected => "INTEGRITY_OR_SOURCE_REJECTED",
        EventAppendReason::ScopeMismatch => "SCOPE_MISMATCH",
        EventAppendReason::StalePolicyMatch => "STALE_POLICY_MATCH",
        EventAppendReason::IdentityConflict => "IDENTITY_CONFLICT",
    }
}

fn parse_reason(code: &str) -> Result<EventAppendReason, PostgresSyncError> {
    match code {
        "INVALID_ENVELOPE" => Ok(EventAppendReason::InvalidEnvelope),
        "UNKNOWN_SCHEMA" => Ok(EventAppendReason::UnknownSchema),
        "INTEGRITY_OR_SOURCE_REJECTED" => Ok(EventAppendReason::IntegrityOrSourceRejected),
        "SCOPE_MISMATCH" => Ok(EventAppendReason::ScopeMismatch),
        "STALE_POLICY_MATCH" => Ok(EventAppendReason::StalePolicyMatch),
        "IDENTITY_CONFLICT" => Ok(EventAppendReason::IdentityConflict),
        _ => Err(PostgresSyncError::InvalidStoredState),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_hash_binds_order_and_lengths() {
        let first = ordered_batch_hash(&[&b"a"[..], &b"bc"[..]]);
        assert_ne!(first, ordered_batch_hash(&[&b"ab"[..], &b"c"[..]]));
        assert_ne!(first, ordered_batch_hash(&[&b"bc"[..], &b"a"[..]]));
    }

    #[test]
    fn cursor_token_binds_scope_and_checkpoint() {
        let uuid = |suffix: u8| {
            Uuid::parse_str(&format!("01989abc-0000-7000-8000-0000000000{suffix:02x}"))
                .expect("fixed UUIDv7")
        };
        let scope = LocalSyncScope::try_new(
            TrustedSyncScope::try_new(uuid(1), uuid(2), uuid(4), uuid(5)).expect("trusted fixture"),
            uuid(3),
            "fixture",
        )
        .expect("local fixture");
        let initial = initial_cursor_token(&scope);
        assert_ne!(
            initial,
            next_cursor_token(&scope, &initial, Some(0), &[7; 32])
        );
        assert_ne!(
            next_cursor_token(&scope, &initial, Some(0), &[7; 32]),
            next_cursor_token(&scope, &initial, Some(1), &[7; 32])
        );
    }
}
