//! Atomic local-development `PostgreSQL` persistence for Hub synchronization.
//!
//! This module intentionally issues only `LOCAL_DEVELOPMENT_ONLY` receipts.
//! It does not implement authenticated Hub authority, Evidence reclaim, or
//! artifact activation.

use std::error::Error;
use std::fmt::{Display, Formatter};

use chrono::{DateTime, Utc};
use engram_core::artifact::{canonicalize_artifact_versions, validate_artifact_versions};
use engram_core::event::EventSchemaRegistration;
use engram_core::proto::{sync_message, Compression, SyncCursor, SyncDirectiveStatus};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_core::sync::{
    is_canonical_runtime_text, ordered_event_batch_hash, MAX_EVENT_BATCH_BYTES,
    MAX_EVENT_BATCH_COUNT, MAX_EVENT_WIRE_BYTES,
};
use prost::Message as _;
use sha2::{Digest, Sha256};
use tokio_postgres::{Row, Transaction};
use uuid::{Uuid, Variant};

use crate::events::{
    append_local_candidate_robot_event_in_transaction, scope_transaction, DurableSiteEvent,
    EventAppendDisposition, EventAppendReason, EventAppendResult, SiteEventContext,
    SiteEventLedger, SiteEventLedgerError,
};
use crate::sync::state::{
    operation_digest, AuthoritativeLease, BodyKind, RawSyncMessage, SessionLease, TrustedSyncScope,
    ValidatedHello,
};

const LOCAL_AUTHORITY: &str = "local-development-only";
const MAX_PURPOSE_BYTES: usize = 256;
/// Runtime observation bodies are complete snapshots, but remain bounded at
/// the persistence seam so a liveness message cannot become an unbounded blob.
pub const MAX_RUNTIME_OBSERVATION_BYTES: usize = 1024 * 1024;
/// Maximum append-only runtime facts retained for one robot boot and visible
/// purpose before a new observation is rejected under the Scope lock.
pub const MAX_RUNTIME_OBSERVATIONS_PER_BOOT: u64 = 16_384;
/// Maximum aggregate canonical runtime-body bytes retained for one robot boot
/// and visible purpose before a new observation is rejected.
pub const MAX_RUNTIME_OBSERVATION_TOTAL_BYTES_PER_BOOT: u64 = 16 * 1024 * 1024;
const CURSOR_HASH_DOMAIN: &[u8] = b"ENGRAM\0LOCAL_SYNC_CURSOR\0DRAFT1\0";

/// The two runtime observation bodies persisted by the local sync candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeObservationKind {
    Heartbeat,
    Goodbye,
}

impl RuntimeObservationKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Heartbeat => "HEARTBEAT",
            Self::Goodbye => "GOODBYE",
        }
    }

    fn from_str(value: &str) -> Result<Self, PostgresSyncError> {
        match value {
            "HEARTBEAT" => Ok(Self::Heartbeat),
            "GOODBYE" => Ok(Self::Goodbye),
            _ => Err(PostgresSyncError::InvalidStoredState),
        }
    }
}

/// Transport evidence is derived at the raw stream seam, never from client
/// fields.  The mTLS label does not promote the existing local DB receipts to
/// authenticated Hub durability authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeTransportProfile {
    LocalDevelopmentOnly,
    WorkloadMtls,
}

impl RuntimeTransportProfile {
    #[must_use]
    pub const fn from_workload_authenticated(authenticated: bool) -> Self {
        if authenticated {
            Self::WorkloadMtls
        } else {
            Self::LocalDevelopmentOnly
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::LocalDevelopmentOnly => "LOCAL_DEVELOPMENT_ONLY",
            Self::WorkloadMtls => "WORKLOAD_MTLS",
        }
    }

    fn from_str(value: &str) -> Result<Self, PostgresSyncError> {
        match value {
            "LOCAL_DEVELOPMENT_ONLY" => Ok(Self::LocalDevelopmentOnly),
            "WORKLOAD_MTLS" => Ok(Self::WorkloadMtls),
            _ => Err(PostgresSyncError::InvalidStoredState),
        }
    }
}

/// Exact cursor diagnostics attached to a runtime observation.  The complete
/// cursor is optional, but when present every scope field is retained and must
/// match the trusted stream Scope before this type reaches `PostgreSQL`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeCursorDiagnostics {
    pub token: Option<[u8; 32]>,
    pub receipt_id: Option<Uuid>,
    pub tenant_id: Option<Uuid>,
    pub site_id: Option<Uuid>,
    pub robot_id: Option<Uuid>,
    pub robot_boot_id: Option<Uuid>,
    pub resolved_through_source_sequence: Option<u64>,
}

impl RuntimeCursorDiagnostics {
    fn is_empty(&self) -> bool {
        self.token.is_none()
            && self.receipt_id.is_none()
            && self.tenant_id.is_none()
            && self.site_id.is_none()
            && self.robot_id.is_none()
            && self.robot_boot_id.is_none()
            && self.resolved_through_source_sequence.is_none()
    }
}

/// Validated, bounded runtime facts extracted from one exact heartbeat or
/// Goodbye body.  The body bytes are retained rather than reconstructed from
/// nullable columns so replay can decode the same canonical snapshot later.
pub struct ValidatedRuntimeObservation<'wire> {
    kind: RuntimeObservationKind,
    message_id: &'wire [u8],
    operation_digest: [u8; 32],
    producer_revision: u64,
    observed_at_seconds: i64,
    observed_at_nanos: i32,
    last_local_source_sequence: Option<u64>,
    last_acknowledged_source_sequence: Option<u64>,
    cursor: RuntimeCursorDiagnostics,
    canonical_observation_bytes: &'wire [u8],
}

impl<'wire> ValidatedRuntimeObservation<'wire> {
    /// Extracts one already exact-wire-validated heartbeat or Goodbye without
    /// re-encoding its body.  The raw body is bounded by the transport gate and
    /// is retained as the replay diagnostic after typed field validation.
    ///
    /// # Errors
    ///
    /// Returns [`PostgresSyncError::InvalidRuntimeObservation`] when the raw
    /// body, digest, timestamp, or runtime facts are malformed or unbounded.
    #[allow(deprecated)]
    pub fn from_raw(raw: &'wire RawSyncMessage) -> Result<Self, PostgresSyncError> {
        let operation_digest = raw
            .operation_digest()
            .try_into()
            .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
        let (kind, producer_revision, observed_at, last_local, cursor) =
            match (raw.body_kind(), raw.message().body.as_ref()) {
                (BodyKind::Heartbeat, Some(sync_message::Body::Heartbeat(heartbeat))) => (
                    RuntimeObservationKind::Heartbeat,
                    heartbeat.producer_revision,
                    heartbeat.sent_at.as_ref(),
                    Some(heartbeat.last_local_source_sequence),
                    heartbeat.cursor.as_ref(),
                ),
                (BodyKind::Goodbye, Some(sync_message::Body::Goodbye(goodbye))) => {
                    if !goodbye.clean_shutdown || !is_canonical_runtime_text(&goodbye.safe_reason) {
                        return Err(PostgresSyncError::InvalidRuntimeObservation);
                    }
                    (
                        RuntimeObservationKind::Goodbye,
                        goodbye.producer_revision,
                        goodbye.observed_at.as_ref(),
                        None,
                        None,
                    )
                }
                _ => return Err(PostgresSyncError::InvalidRuntimeObservation),
            };
        if let (BodyKind::Heartbeat, Some(sync_message::Body::Heartbeat(heartbeat))) =
            (raw.body_kind(), raw.message().body.as_ref())
        {
            let runtime = heartbeat
                .runtime_observation
                .as_ref()
                .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
            validate_runtime_observation_body(runtime)?;
        }
        let observed_at = observed_at.ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
        let (observed_at_seconds, observed_at_nanos) = timestamp_parts(observed_at)?;
        let cursor = cursor
            .map(runtime_cursor)
            .transpose()?
            .unwrap_or_else(empty_runtime_cursor);
        let observation = Self {
            kind,
            message_id: &raw.message().message_id,
            operation_digest,
            producer_revision,
            observed_at_seconds,
            observed_at_nanos,
            last_local_source_sequence: last_local,
            // The deprecated proto3 acknowledgement scalar has no presence
            // bit. Its zero default is not an observed acknowledgement fact.
            last_acknowledged_source_sequence: None,
            cursor,
            canonical_observation_bytes: raw.body_wire(),
        };
        validate_runtime_observation_wire(&observation)?;
        Ok(observation)
    }
}

/// Durable result for one runtime observation. `Replayed` means the exact
/// scoped message/digest, authoritative session lease, and server-derived
/// transport profile were already committed; no second source row was created.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredRuntimeObservation {
    pub application: OperationApplication,
    pub server_observation_id: Uuid,
    pub message_id: Vec<u8>,
    pub operation_digest: [u8; 32],
    pub applied_lease: SessionLease,
    pub kind: RuntimeObservationKind,
    pub transport_profile: RuntimeTransportProfile,
    pub producer_revision: u64,
    pub observed_at_seconds: i64,
    pub observed_at_nanos: i32,
    pub last_local_source_sequence: Option<u64>,
    pub last_acknowledged_source_sequence: Option<u64>,
    pub cursor: RuntimeCursorDiagnostics,
    pub canonical_observation_bytes: Vec<u8>,
    pub recorded_at: DateTime<Utc>,
}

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

/// One delivery-free or committed result from polling the audited Pause
/// Evidence control ledger for the exact active stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PauseDispatchOpportunity {
    /// No committed pending request exists for this exact Scope.
    NoRequest,
    /// A request was observed, but the writer returned no wire authority.
    NoDelivery,
    /// The post-commit exact replay returned the complete wire authority.
    Deliver(StoredPauseDispatch),
}

/// Complete committed identity for one exact Pause Evidence directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPauseDispatch {
    pub control_request_id: Uuid,
    pub trace_id: [u8; 16],
    pub safe_reason: String,
    pub expires_at: DateTime<Utc>,
    pub lease: SessionLease,
    pub directive_id: Uuid,
    pub directive_revision: u64,
    pub selected_protocol_version: String,
}

/// Durable application result for an exact Edge directive acknowledgement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPauseAcknowledgement {
    pub application: OperationApplication,
    pub outcome_id: Uuid,
    pub control_request_id: Uuid,
    pub status: SyncDirectiveStatus,
}

#[derive(Debug)]
struct PauseDispatchWriterResult {
    writer_result: String,
    outcome_id: Option<Uuid>,
    control_request_id: Option<Uuid>,
    status: Option<String>,
    trace_id: Option<Vec<u8>>,
    reason: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    session_id: Option<Uuid>,
    session_epoch: Option<String>,
    directive_id: Option<Uuid>,
    directive_revision: Option<String>,
    selected_protocol_version: Option<String>,
}

/// Stable local store failures without attacker-controlled input data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostgresSyncError {
    InvalidScope,
    InvalidProtocolVersion,
    InvalidSession,
    InvalidCursor,
    InvalidBatch,
    InvalidRuntimeObservation,
    RuntimeObservationLimit,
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
            Self::InvalidRuntimeObservation => "runtime observation is invalid",
            Self::RuntimeObservationLimit => "runtime observation retention limit is exhausted",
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

    /// Polls the append-only control ledger for the oldest committed Pause
    /// Evidence request in this exact Scope and asks the narrow database
    /// writer to bind it to the active lease.
    ///
    /// The creating writer transaction is committed before a second writer
    /// call may return any directive identity. Only that post-commit exact
    /// replay can produce [`PauseDispatchOpportunity::Deliver`].
    ///
    /// # Errors
    ///
    /// Returns an error for wildcard Scope, malformed version, database
    /// failure, or a malformed writer result.
    pub async fn dispatch_pending_pause(
        &mut self,
        lease: SessionLease,
        selected_protocol_version: &str,
    ) -> Result<PauseDispatchOpportunity, PostgresSyncError> {
        if self.scope.purpose == "*" {
            return Err(PostgresSyncError::InvalidScope);
        }
        validate_protocol_version(selected_protocol_version)?;

        let scope = self.scope.clone();
        let transaction = self.event_ledger.client.transaction().await?;
        scope_transaction(&transaction, &self.event_ledger.context).await?;
        let request = transaction
            .query_opt(
                "SELECT request.control_request_id
                   FROM engram.sync_control_requests AS request
                   JOIN engram.sync_control_audit_events AS audit
                     ON audit.tenant_id = request.tenant_id
                    AND audit.site_id = request.site_id
                    AND audit.robot_id = request.robot_id
                    AND audit.robot_boot_id = request.robot_boot_id
                    AND audit.control_request_id = request.control_request_id
                    AND audit.audit_event_id = request.audit_event_id
                    AND audit.trace_id = request.trace_id
                    AND audit.authorization_result = 'AUTHORIZED'
                  WHERE request.tenant_id = $1
                    AND request.site_id = $2
                    AND request.robot_id = $3
                    AND request.robot_boot_id = $4
                    AND request.purpose = $5
                    AND request.purpose_scope = ARRAY[$5::text]
                    AND request.lane = 'EVIDENCE'
                    AND request.command_type = 'PAUSE_EVIDENCE_UPLOAD'
                    AND NOT EXISTS (
                        SELECT 1
                          FROM engram.sync_control_outcomes AS outcome
                         WHERE outcome.tenant_id = request.tenant_id
                           AND outcome.site_id = request.site_id
                           AND outcome.robot_id = request.robot_id
                           AND outcome.robot_boot_id = request.robot_boot_id
                           AND outcome.control_request_id = request.control_request_id
                           AND outcome.status <> 'CONFLICT'
                    )
                  ORDER BY request.expires_at, request.requested_at,
                           request.control_request_id
                  LIMIT 1",
                &[
                    &scope.trusted.tenant_id(),
                    &scope.trusted.site_id(),
                    &scope.trusted.robot_id(),
                    &scope.trusted.robot_boot_id(),
                    &scope.purpose,
                ],
            )
            .await?
            .map(|row| row.get::<_, Uuid>(0));
        transaction.commit().await?;
        let Some(control_request_id) = request else {
            return Ok(PauseDispatchOpportunity::NoRequest);
        };

        let first = self
            .call_pause_dispatch_writer(control_request_id, lease, selected_protocol_version)
            .await?;
        if first.writer_result == "EXACT_REPLAY" {
            return parse_pause_dispatch(first, lease, selected_protocol_version)
                .map(PauseDispatchOpportunity::Deliver);
        }
        if first.writer_result != "CREATED" || first.status.as_deref() != Some("DISPATCHED") {
            return Ok(PauseDispatchOpportunity::NoDelivery);
        }

        let committed = self
            .call_pause_dispatch_writer(control_request_id, lease, selected_protocol_version)
            .await?;
        if committed.writer_result != "EXACT_REPLAY" {
            return Ok(PauseDispatchOpportunity::NoDelivery);
        }
        parse_pause_dispatch(committed, lease, selected_protocol_version)
            .map(PauseDispatchOpportunity::Deliver)
    }

    /// Appends the exact validated Edge acknowledgement for one committed
    /// durable Pause directive and returns only after commit.
    ///
    /// # Errors
    ///
    /// Returns an error for malformed identities/status, changed replay,
    /// missing dispatch authority, invalid stored state, or database failure.
    pub async fn record_pause_acknowledgement(
        &mut self,
        dispatch: &StoredPauseDispatch,
        acknowledgement_message_id: Uuid,
        acknowledgement_digest: [u8; 32],
        status: SyncDirectiveStatus,
    ) -> Result<StoredPauseAcknowledgement, PostgresSyncError> {
        if self.scope.purpose == "*"
            || !is_uuid_v7(acknowledgement_message_id)
            || dispatch.directive_revision == 0
        {
            return Err(PostgresSyncError::InvalidStoredState);
        }
        let status_text = match status {
            SyncDirectiveStatus::Applied => "APPLIED",
            SyncDirectiveStatus::Rejected => "REJECTED",
            SyncDirectiveStatus::Superseded => "SUPERSEDED",
            SyncDirectiveStatus::Expired => "EXPIRED",
            SyncDirectiveStatus::Unspecified => {
                return Err(PostgresSyncError::InvalidStoredState);
            }
        };
        let epoch = dispatch.lease.session_epoch.to_string();
        let revision = dispatch.directive_revision.to_string();
        let transaction = self.event_ledger.client.transaction().await?;
        scope_transaction(&transaction, &self.event_ledger.context).await?;
        let row = transaction
            .query_one(
                "SELECT writer_result, outcome_id, control_request_id, status
                   FROM engram.record_sync_pause_ack(
                       $1, $2, $3::text::numeric, $4, $5::text::numeric,
                       $6, $7, $8
                   )",
                &[
                    &dispatch.control_request_id,
                    &dispatch.lease.session_id,
                    &epoch,
                    &dispatch.directive_id,
                    &revision,
                    &acknowledgement_message_id,
                    &&acknowledgement_digest[..],
                    &status_text,
                ],
            )
            .await?;
        let writer_result: String = row.get("writer_result");
        let outcome_id: Option<Uuid> = row.get("outcome_id");
        let control_request_id: Option<Uuid> = row.get("control_request_id");
        let stored_status: Option<String> = row.get("status");
        let application =
            parse_pause_ack_application(&writer_result, stored_status.as_deref(), status_text)?;
        let outcome_id = outcome_id.ok_or(PostgresSyncError::InvalidStoredState)?;
        let control_request_id = control_request_id.ok_or(PostgresSyncError::InvalidStoredState)?;
        if !is_uuid_v7(outcome_id) || control_request_id != dispatch.control_request_id {
            return Err(PostgresSyncError::InvalidStoredState);
        }
        transaction.commit().await?;
        Ok(StoredPauseAcknowledgement {
            application,
            outcome_id,
            control_request_id,
            status,
        })
    }

    async fn call_pause_dispatch_writer(
        &mut self,
        control_request_id: Uuid,
        lease: SessionLease,
        selected_protocol_version: &str,
    ) -> Result<PauseDispatchWriterResult, PostgresSyncError> {
        let epoch = lease.session_epoch.to_string();
        let transaction = self.event_ledger.client.transaction().await?;
        scope_transaction(&transaction, &self.event_ledger.context).await?;
        let row = transaction
            .query_one(
                "SELECT writer_result, outcome_id, control_request_id, status,
                        trace_id, reason, expires_at, session_id,
                        session_epoch::text AS session_epoch, directive_id,
                        directive_revision::text AS directive_revision,
                        selected_protocol_version
                   FROM engram.dispatch_sync_pause(
                       $1, $2, $3::text::numeric, $4
                   )",
                &[
                    &control_request_id,
                    &lease.session_id,
                    &epoch,
                    &selected_protocol_version,
                ],
            )
            .await?;
        let result = PauseDispatchWriterResult {
            writer_result: row.get("writer_result"),
            outcome_id: row.get("outcome_id"),
            control_request_id: row.get("control_request_id"),
            status: row.get("status"),
            trace_id: row.get("trace_id"),
            reason: row.get("reason"),
            expires_at: row.get("expires_at"),
            session_id: row.get("session_id"),
            session_epoch: row.get("session_epoch"),
            directive_id: row.get("directive_id"),
            directive_revision: row.get("directive_revision"),
            selected_protocol_version: row.get("selected_protocol_version"),
        };
        transaction.commit().await?;
        Ok(result)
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

    /// Persists one state-validated heartbeat or explicit Goodbye before the
    /// caller emits a response or closes the stream.  The current lease is
    /// rechecked under the same transaction that performs idempotency lookup
    /// and insertion, so a superseded stream cannot append a liveness fact.
    ///
    /// # Errors
    ///
    /// Returns an error for malformed bounded facts, a stale lease, a message
    /// or producer-revision conflict, a replay from another lifecycle/profile,
    /// invalid stored state, or database failure. Transport loss never calls
    /// this method and therefore never creates an inferred close row.
    #[allow(
        clippy::too_many_lines,
        reason = "one transaction binds every canonical runtime observation field atomically"
    )]
    pub async fn append_runtime_observation(
        &mut self,
        lease: SessionLease,
        transport_profile: RuntimeTransportProfile,
        observation: ValidatedRuntimeObservation<'_>,
    ) -> Result<StoredRuntimeObservation, PostgresSyncError> {
        if self.scope.purpose == "*" {
            return Err(PostgresSyncError::InvalidScope);
        }
        validate_runtime_observation(&self.scope.trusted, &observation)?;
        validate_runtime_observation_wire(&observation)?;

        let scope = self.scope.clone();
        let transaction = self.event_ledger.client.transaction().await?;
        scope_transaction(&transaction, &self.event_ledger.context).await?;
        lock_scope(&transaction, &scope).await?;
        let _head = require_current_lease(&transaction, &scope, &lease).await?;

        if let Some(stored) =
            load_runtime_observation_by_message(&transaction, &scope, observation.message_id)
                .await?
        {
            validate_stored_runtime_observation(&scope.trusted, &stored)?;
            if !stored_runtime_observation_matches(&stored, lease, transport_profile, &observation)
            {
                return Err(PostgresSyncError::IdempotencyConflict);
            }
            transaction.commit().await?;
            return Ok(StoredRuntimeObservation {
                application: OperationApplication::Replayed,
                ..stored
            });
        }

        if load_runtime_observation_by_revision(
            &transaction,
            &scope,
            lease,
            observation.producer_revision,
        )
        .await?
        .is_some()
        {
            return Err(PostgresSyncError::IdempotencyConflict);
        }
        if load_runtime_observation_closed(&transaction, &scope, lease).await? {
            return Err(PostgresSyncError::IdempotencyConflict);
        }

        let maximum = load_runtime_observation_max_revision(&transaction, &scope, lease).await?;
        validate_runtime_observation_revision(
            maximum,
            observation.kind,
            observation.producer_revision,
        )?;
        enforce_runtime_observation_capacity(
            &transaction,
            &scope,
            observation.canonical_observation_bytes.len(),
        )
        .await?;

        let server_observation_id = allocate_uuidv7(&transaction).await?;
        let session_epoch = lease.session_epoch.to_string();
        let producer_revision = observation.producer_revision.to_string();
        let local_sequence = observation
            .last_local_source_sequence
            .map(|value| value.to_string());
        let acknowledged_sequence = observation
            .last_acknowledged_source_sequence
            .map(|value| value.to_string());
        let cursor_sequence = observation
            .cursor
            .resolved_through_source_sequence
            .map(|value| value.to_string());
        let cursor_token = observation.cursor.token.map(|value| value.to_vec());
        let row = transaction
            .query_one(
                "INSERT INTO engram.hub_sync_runtime_observations (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    session_id, session_epoch, server_observation_id,
                    message_id, operation_digest, producer_revision,
                    observation_kind, transport_profile,
                    observed_at_seconds, observed_at_nanos,
                    last_local_source_sequence,
                    last_acknowledged_source_sequence,
                    cursor_token, cursor_receipt_id,
                    cursor_tenant_id, cursor_site_id,
                    cursor_robot_id, cursor_robot_boot_id,
                    cursor_resolved_through_source_sequence,
                    canonical_observation_bytes, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6::text::numeric, $7,
                    $8, $9, $10::text::numeric, $11, $12,
                    $13, $14, $15::text::numeric, $16::text::numeric,
                    $17, $18, $19, $20, $21, $22,
                    $23::text::numeric, $24, ARRAY[$25::text]::text[]
                 )
                 RETURNING recorded_at",
                &[
                    &scope.trusted.tenant_id(),
                    &scope.trusted.site_id(),
                    &scope.trusted.robot_id(),
                    &scope.trusted.robot_boot_id(),
                    &lease.session_id,
                    &session_epoch,
                    &server_observation_id,
                    &observation.message_id,
                    &observation.operation_digest.as_slice(),
                    &producer_revision,
                    &observation.kind.as_str(),
                    &transport_profile.as_str(),
                    &observation.observed_at_seconds,
                    &observation.observed_at_nanos,
                    &local_sequence,
                    &acknowledged_sequence,
                    &cursor_token,
                    &observation.cursor.receipt_id,
                    &observation.cursor.tenant_id,
                    &observation.cursor.site_id,
                    &observation.cursor.robot_id,
                    &observation.cursor.robot_boot_id,
                    &cursor_sequence,
                    &observation.canonical_observation_bytes,
                    &scope.purpose,
                ],
            )
            .await?;
        let recorded_at = row.get(0);
        transaction.commit().await?;

        Ok(StoredRuntimeObservation {
            application: OperationApplication::Applied,
            server_observation_id,
            message_id: observation.message_id.to_vec(),
            operation_digest: observation.operation_digest,
            applied_lease: lease,
            kind: observation.kind,
            transport_profile,
            producer_revision: observation.producer_revision,
            observed_at_seconds: observation.observed_at_seconds,
            observed_at_nanos: observation.observed_at_nanos,
            last_local_source_sequence: observation.last_local_source_sequence,
            last_acknowledged_source_sequence: observation.last_acknowledged_source_sequence,
            cursor: observation.cursor,
            canonical_observation_bytes: observation.canonical_observation_bytes.to_vec(),
            recorded_at,
        })
    }
}

fn validate_runtime_observation(
    scope: &TrustedSyncScope,
    observation: &ValidatedRuntimeObservation<'_>,
) -> Result<(), PostgresSyncError> {
    if observation.message_id.is_empty()
        || observation.message_id.len() > 64
        || observation.producer_revision == 0
        || !(..=253_402_300_799).contains(&observation.observed_at_seconds)
        || observation.observed_at_seconds < -62_135_596_800
        || !(0..=999_999_999).contains(&observation.observed_at_nanos)
        || observation.canonical_observation_bytes.is_empty()
        || observation.canonical_observation_bytes.len() > MAX_RUNTIME_OBSERVATION_BYTES
    {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }

    let cursor = &observation.cursor;
    let required_cursor_values = [
        cursor.token.is_some(),
        cursor.receipt_id.is_some(),
        cursor.tenant_id.is_some(),
        cursor.site_id.is_some(),
        cursor.robot_id.is_some(),
        cursor.robot_boot_id.is_some(),
    ];
    let any_required = required_cursor_values.iter().any(|present| *present);
    let all_required = required_cursor_values.iter().all(|present| *present);
    if any_required != all_required
        || (!all_required && cursor.resolved_through_source_sequence.is_some())
    {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    if cursor.token.is_some() {
        if cursor.receipt_id.is_none()
            || cursor.tenant_id != Some(scope.tenant_id())
            || cursor.site_id != Some(scope.site_id())
            || cursor.robot_id != Some(scope.robot_id())
            || cursor.robot_boot_id != Some(scope.robot_boot_id())
        {
            return Err(PostgresSyncError::InvalidRuntimeObservation);
        }
    } else if !cursor.is_empty() {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    Ok(())
}

/// Re-decodes the retained nested body at the persistence boundary. This
/// keeps the public persistence seam fail-closed even if a future in-crate
/// caller constructs the validated carrier incorrectly. The exact prost wire
/// must round-trip, and every indexed field must agree with that wire.
fn validate_runtime_observation_wire(
    observation: &ValidatedRuntimeObservation<'_>,
) -> Result<(), PostgresSyncError> {
    let (body_kind, expected_digest) = match observation.kind {
        RuntimeObservationKind::Heartbeat => (
            BodyKind::Heartbeat,
            operation_digest(BodyKind::Heartbeat, observation.canonical_observation_bytes),
        ),
        RuntimeObservationKind::Goodbye => (
            BodyKind::Goodbye,
            operation_digest(BodyKind::Goodbye, observation.canonical_observation_bytes),
        ),
    };
    if observation.operation_digest != expected_digest {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    match body_kind {
        BodyKind::Heartbeat => {
            let heartbeat =
                engram_core::proto::SyncHeartbeat::decode(observation.canonical_observation_bytes)
                    .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
            if heartbeat.encode_to_vec() != observation.canonical_observation_bytes
                || heartbeat.producer_revision != observation.producer_revision
                || observation.last_local_source_sequence
                    != Some(heartbeat.last_local_source_sequence)
                || observation.last_acknowledged_source_sequence.is_some()
            {
                return Err(PostgresSyncError::InvalidRuntimeObservation);
            }
            let observed_at = heartbeat
                .sent_at
                .as_ref()
                .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
            if timestamp_parts(observed_at)?
                != (
                    observation.observed_at_seconds,
                    observation.observed_at_nanos,
                )
            {
                return Err(PostgresSyncError::InvalidRuntimeObservation);
            }
            let cursor = heartbeat
                .cursor
                .as_ref()
                .map(runtime_cursor)
                .transpose()?
                .unwrap_or_else(empty_runtime_cursor);
            if cursor != observation.cursor {
                return Err(PostgresSyncError::InvalidRuntimeObservation);
            }
            validate_runtime_observation_body(
                heartbeat
                    .runtime_observation
                    .as_ref()
                    .ok_or(PostgresSyncError::InvalidRuntimeObservation)?,
            )?;
        }
        BodyKind::Goodbye => {
            let goodbye =
                engram_core::proto::SyncGoodbye::decode(observation.canonical_observation_bytes)
                    .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
            if goodbye.encode_to_vec() != observation.canonical_observation_bytes
                || !goodbye.clean_shutdown
                || !is_canonical_runtime_text(&goodbye.safe_reason)
                || goodbye.producer_revision != observation.producer_revision
                || observation.last_local_source_sequence.is_some()
                || observation.last_acknowledged_source_sequence.is_some()
                || !observation.cursor.is_empty()
            {
                return Err(PostgresSyncError::InvalidRuntimeObservation);
            }
            let observed_at = goodbye
                .observed_at
                .as_ref()
                .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
            if timestamp_parts(observed_at)?
                != (
                    observation.observed_at_seconds,
                    observation.observed_at_nanos,
                )
            {
                return Err(PostgresSyncError::InvalidRuntimeObservation);
            }
        }
        _ => return Err(PostgresSyncError::InvalidRuntimeObservation),
    }
    Ok(())
}

fn timestamp_parts(timestamp: &prost_types::Timestamp) -> Result<(i64, i32), PostgresSyncError> {
    if !(..=253_402_300_799).contains(&timestamp.seconds)
        || timestamp.seconds < -62_135_596_800
        || !(0..=999_999_999).contains(&timestamp.nanos)
    {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    Ok((timestamp.seconds, timestamp.nanos))
}

#[allow(
    clippy::too_many_lines,
    reason = "validation keeps every bounded runtime snapshot fact fail-closed together"
)]
fn validate_runtime_observation_body(
    observation: &engram_core::proto::EdgeRuntimeObservation,
) -> Result<(), PostgresSyncError> {
    let event_backlog = observation
        .event_backlog
        .as_ref()
        .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
    let evidence_backlog = observation
        .evidence_backlog
        .as_ref()
        .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
    validate_runtime_backlog(event_backlog)?;
    validate_runtime_backlog(evidence_backlog)?;

    let disk = observation
        .disk
        .as_ref()
        .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
    let disk_status = engram_core::proto::EdgeRuntimeObservationStatus::try_from(disk.status)
        .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    match disk_status {
        engram_core::proto::EdgeRuntimeObservationStatus::Reported
            if disk.available_disk_bytes.is_some() => {}
        engram_core::proto::EdgeRuntimeObservationStatus::Unknown
        | engram_core::proto::EdgeRuntimeObservationStatus::NotReported
            if disk.available_disk_bytes.is_none() => {}
        _ => return Err(PostgresSyncError::InvalidRuntimeObservation),
    }

    let degraded = observation
        .degraded
        .as_ref()
        .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
    let mode = engram_core::proto::EdgeRuntimeDegradedMode::try_from(degraded.mode)
        .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    if mode == engram_core::proto::EdgeRuntimeDegradedMode::Unspecified
        || degraded.reasons.len() > 13
    {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    let envelope = degraded
        .envelope
        .as_ref()
        .ok_or(PostgresSyncError::InvalidRuntimeObservation)?;
    if engram_core::proto::EdgeRuntimeDurableCapturePosture::try_from(envelope.durable_capture)
        .map_or(true, |posture| {
            posture == engram_core::proto::EdgeRuntimeDurableCapturePosture::Unspecified
        })
        || engram_core::proto::EdgeRuntimeMemoryReadPosture::try_from(envelope.memory_reads)
            .map_or(true, |posture| {
                posture == engram_core::proto::EdgeRuntimeMemoryReadPosture::Unspecified
            })
        || engram_core::proto::EdgeRuntimeVerificationPosture::try_from(envelope.verification)
            .map_or(true, |posture| {
                posture == engram_core::proto::EdgeRuntimeVerificationPosture::Unspecified
            })
        || engram_core::proto::EdgeRuntimeProtectedActionPosture::try_from(
            envelope.protected_actions,
        )
        .map_or(true, |posture| {
            posture == engram_core::proto::EdgeRuntimeProtectedActionPosture::Unspecified
        })
    {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    let mut previous_code = 0;
    for reason in &degraded.reasons {
        let code = engram_core::proto::EdgeRuntimeDegradedReasonCode::try_from(reason.code)
            .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
        let minimum_mode =
            engram_core::proto::EdgeRuntimeDegradedMode::try_from(reason.minimum_mode)
                .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
        if code == engram_core::proto::EdgeRuntimeDegradedReasonCode::Unspecified
            || minimum_mode == engram_core::proto::EdgeRuntimeDegradedMode::Unspecified
            || reason.code <= previous_code
            || reason.minimum_mode > degraded.mode
            || !is_canonical_runtime_text(&reason.guidance)
            || !is_canonical_runtime_text(&reason.recovery_condition)
        {
            return Err(PostgresSyncError::InvalidRuntimeObservation);
        }
        previous_code = reason.code;
    }

    if observation.declared_artifacts.len() > 256 {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    let mut artifacts = Vec::with_capacity(observation.declared_artifacts.len());
    for declared in &observation.declared_artifacts {
        if engram_core::proto::EdgeRuntimeArtifactStatus::try_from(declared.status)
            != Ok(engram_core::proto::EdgeRuntimeArtifactStatus::DeclaredAssertion)
        {
            return Err(PostgresSyncError::InvalidRuntimeObservation);
        }
        artifacts.push(
            declared
                .artifact
                .clone()
                .ok_or(PostgresSyncError::InvalidRuntimeObservation)?,
        );
    }
    let canonical = canonicalize_artifact_versions(artifacts.clone())
        .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    if canonical != artifacts {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    validate_artifact_versions(&artifacts)
        .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    Ok(())
}

fn validate_runtime_backlog(
    backlog: &engram_core::proto::EdgeRuntimeBacklog,
) -> Result<(), PostgresSyncError> {
    let status = engram_core::proto::EdgeRuntimeObservationStatus::try_from(backlog.status)
        .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    match status {
        engram_core::proto::EdgeRuntimeObservationStatus::Reported => Ok(()),
        engram_core::proto::EdgeRuntimeObservationStatus::Unknown
        | engram_core::proto::EdgeRuntimeObservationStatus::NotReported
            if backlog.unresolved_count == 0 && backlog.unresolved_bytes == 0 =>
        {
            Ok(())
        }
        _ => Err(PostgresSyncError::InvalidRuntimeObservation),
    }
}

fn empty_runtime_cursor() -> RuntimeCursorDiagnostics {
    RuntimeCursorDiagnostics {
        token: None,
        receipt_id: None,
        tenant_id: None,
        site_id: None,
        robot_id: None,
        robot_boot_id: None,
        resolved_through_source_sequence: None,
    }
}

fn runtime_cursor(
    cursor: &engram_core::proto::SyncCursor,
) -> Result<RuntimeCursorDiagnostics, PostgresSyncError> {
    let token = cursor
        .opaque_token
        .as_slice()
        .try_into()
        .map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    let receipt_id = runtime_uuid_from_wire(&cursor.checkpoint_receipt_id)?;
    let tenant_id = runtime_uuid_from_wire(&cursor.tenant_id)?;
    let site_id = runtime_uuid_from_wire(&cursor.site_id)?;
    let robot_id = runtime_uuid_from_wire(&cursor.robot_id)?;
    let robot_boot_id = runtime_uuid_from_wire(&cursor.robot_boot_id)?;
    Ok(RuntimeCursorDiagnostics {
        token: Some(token),
        receipt_id: Some(receipt_id),
        tenant_id: Some(tenant_id),
        site_id: Some(site_id),
        robot_id: Some(robot_id),
        robot_boot_id: Some(robot_boot_id),
        resolved_through_source_sequence: cursor.durably_resolved_through_source_sequence,
    })
}

fn runtime_uuid_from_wire(value: &[u8]) -> Result<Uuid, PostgresSyncError> {
    let uuid = Uuid::from_slice(value).map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    if !is_uuid_v7(uuid) {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    Ok(uuid)
}

async fn load_runtime_observation_by_message(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    message_id: &[u8],
) -> Result<Option<StoredRuntimeObservation>, PostgresSyncError> {
    transaction
        .query_opt(
            RUNTIME_OBSERVATION_SELECT,
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &message_id,
            ],
        )
        .await?
        .map(|row| runtime_observation_from_row(&row, OperationApplication::Replayed))
        .transpose()
}

async fn load_runtime_observation_by_revision(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    lease: SessionLease,
    producer_revision: u64,
) -> Result<Option<StoredRuntimeObservation>, PostgresSyncError> {
    let epoch = lease.session_epoch.to_string();
    let revision = producer_revision.to_string();
    transaction
        .query_opt(
            RUNTIME_OBSERVATION_SELECT_REVISION,
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &lease.session_id,
                &epoch,
                &revision,
            ],
        )
        .await?
        .map(|row| runtime_observation_from_row(&row, OperationApplication::Replayed))
        .transpose()
}

async fn load_runtime_observation_max_revision(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    lease: SessionLease,
) -> Result<Option<u64>, PostgresSyncError> {
    let epoch = lease.session_epoch.to_string();
    let row = transaction
        .query_one(
            "SELECT max(producer_revision)::text
             FROM engram.hub_sync_runtime_observations
             WHERE tenant_id = $1 AND site_id = $2 AND robot_id = $3
               AND robot_boot_id = $4 AND session_id = $5
               AND session_epoch = $6::text::numeric",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &lease.session_id,
                &epoch,
            ],
        )
        .await?;
    parse_optional_u64(row.get::<_, Option<String>>(0).as_deref())
}

async fn enforce_runtime_observation_capacity(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    new_body_bytes: usize,
) -> Result<(), PostgresSyncError> {
    let fetch_limit = i64::try_from(MAX_RUNTIME_OBSERVATIONS_PER_BOOT + 1)
        .map_err(|_| PostgresSyncError::InvalidStoredState)?;
    let row = transaction
        .query_one(
            "WITH candidates AS MATERIALIZED (
                 SELECT octet_length(observation.canonical_observation_bytes) AS body_bytes
                   FROM engram.hub_sync_runtime_observations AS observation
                  WHERE observation.tenant_id = $1
                    AND observation.site_id = $2
                    AND observation.robot_id = $3
                    AND observation.robot_boot_id = $4
                    AND observation.purpose_scope[1] IN ($5::text, '*')
                  ORDER BY observation.session_epoch,
                           observation.producer_revision,
                           observation.server_observation_id
                  LIMIT $6::bigint
             )
             SELECT count(*)::text,
                    COALESCE(sum(candidates.body_bytes), 0)::text
               FROM candidates",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &scope.purpose,
                &fetch_limit,
            ],
        )
        .await?;
    let retained_rows = parse_u64(row.get::<_, String>(0).as_str())?;
    let retained_bytes = parse_u64(row.get::<_, String>(1).as_str())?;
    let new_body_bytes =
        u64::try_from(new_body_bytes).map_err(|_| PostgresSyncError::InvalidRuntimeObservation)?;
    if retained_rows >= MAX_RUNTIME_OBSERVATIONS_PER_BOOT
        || retained_bytes
            .checked_add(new_body_bytes)
            .is_none_or(|bytes| bytes > MAX_RUNTIME_OBSERVATION_TOTAL_BYTES_PER_BOOT)
    {
        return Err(PostgresSyncError::RuntimeObservationLimit);
    }
    Ok(())
}

fn next_runtime_observation_revision(maximum: Option<u64>) -> Result<u64, PostgresSyncError> {
    maximum.map_or(Ok(1), |value| {
        value
            .checked_add(1)
            .ok_or(PostgresSyncError::InvalidRuntimeObservation)
    })
}

fn validate_runtime_observation_revision(
    maximum: Option<u64>,
    kind: RuntimeObservationKind,
    revision: u64,
) -> Result<(), PostgresSyncError> {
    if maximum.is_none() && kind != RuntimeObservationKind::Heartbeat {
        return Err(PostgresSyncError::InvalidRuntimeObservation);
    }
    if revision == next_runtime_observation_revision(maximum)? {
        Ok(())
    } else {
        Err(PostgresSyncError::IdempotencyConflict)
    }
}

async fn load_runtime_observation_closed(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    lease: SessionLease,
) -> Result<bool, PostgresSyncError> {
    let epoch = lease.session_epoch.to_string();
    Ok(transaction
        .query_one(
            "SELECT EXISTS (
                 SELECT 1
                 FROM engram.hub_sync_runtime_observations
                 WHERE tenant_id = $1 AND site_id = $2 AND robot_id = $3
                   AND robot_boot_id = $4 AND session_id = $5
                   AND session_epoch = $6::text::numeric
                   AND observation_kind = 'GOODBYE'
             )",
            &[
                &scope.trusted.tenant_id(),
                &scope.trusted.site_id(),
                &scope.trusted.robot_id(),
                &scope.trusted.robot_boot_id(),
                &lease.session_id,
                &epoch,
            ],
        )
        .await?
        .get(0))
}

const RUNTIME_OBSERVATION_SELECT: &str = concat!(
    "SELECT server_observation_id, message_id, operation_digest, session_id, ",
    "session_epoch::text, producer_revision::text, observation_kind, ",
    "transport_profile, observed_at_seconds, observed_at_nanos, ",
    "last_local_source_sequence::text, last_acknowledged_source_sequence::text, ",
    "cursor_token, cursor_receipt_id, cursor_tenant_id, cursor_site_id, ",
    "cursor_robot_id, cursor_robot_boot_id, ",
    "cursor_resolved_through_source_sequence::text, ",
    "canonical_observation_bytes, recorded_at ",
    "FROM engram.hub_sync_runtime_observations ",
    "WHERE tenant_id = $1 AND site_id = $2 AND robot_id = $3 ",
    "AND robot_boot_id = $4 AND message_id = $5"
);

const RUNTIME_OBSERVATION_SELECT_REVISION: &str = concat!(
    "SELECT server_observation_id, message_id, operation_digest, session_id, ",
    "session_epoch::text, producer_revision::text, observation_kind, ",
    "transport_profile, observed_at_seconds, observed_at_nanos, ",
    "last_local_source_sequence::text, last_acknowledged_source_sequence::text, ",
    "cursor_token, cursor_receipt_id, cursor_tenant_id, cursor_site_id, ",
    "cursor_robot_id, cursor_robot_boot_id, ",
    "cursor_resolved_through_source_sequence::text, ",
    "canonical_observation_bytes, recorded_at ",
    "FROM engram.hub_sync_runtime_observations ",
    "WHERE tenant_id = $1 AND site_id = $2 AND robot_id = $3 ",
    "AND robot_boot_id = $4 AND session_id = $5 ",
    "AND session_epoch = $6::text::numeric ",
    "AND producer_revision = $7::text::numeric"
);

pub(crate) fn runtime_observation_from_row(
    row: &Row,
    application: OperationApplication,
) -> Result<StoredRuntimeObservation, PostgresSyncError> {
    let token = row.get::<_, Option<Vec<u8>>>("cursor_token");
    let cursor = RuntimeCursorDiagnostics {
        token: token
            .map(|value| {
                value
                    .try_into()
                    .map_err(|_| PostgresSyncError::InvalidStoredState)
            })
            .transpose()?,
        receipt_id: row.get("cursor_receipt_id"),
        tenant_id: row.get("cursor_tenant_id"),
        site_id: row.get("cursor_site_id"),
        robot_id: row.get("cursor_robot_id"),
        robot_boot_id: row.get("cursor_robot_boot_id"),
        resolved_through_source_sequence: parse_optional_u64(
            row.get::<_, Option<String>>("cursor_resolved_through_source_sequence")
                .as_deref(),
        )?,
    };
    let required_cursor_fields_present = [
        cursor.token.is_some(),
        cursor.receipt_id.is_some(),
        cursor.tenant_id.is_some(),
        cursor.site_id.is_some(),
        cursor.robot_id.is_some(),
        cursor.robot_boot_id.is_some(),
    ];
    let any_required = required_cursor_fields_present
        .iter()
        .any(|present| *present);
    let all_required = required_cursor_fields_present
        .iter()
        .all(|present| *present);
    if any_required != all_required
        || (!all_required && cursor.resolved_through_source_sequence.is_some())
    {
        return Err(PostgresSyncError::InvalidStoredState);
    }
    Ok(StoredRuntimeObservation {
        application,
        server_observation_id: row.get("server_observation_id"),
        message_id: row.get("message_id"),
        operation_digest: exact_digest(row.get("operation_digest"))?,
        applied_lease: SessionLease {
            session_id: row.get("session_id"),
            session_epoch: parse_u64(&row.get::<_, String>("session_epoch"))?,
        },
        kind: RuntimeObservationKind::from_str(row.get::<_, String>("observation_kind").as_str())?,
        transport_profile: RuntimeTransportProfile::from_str(
            row.get::<_, String>("transport_profile").as_str(),
        )?,
        producer_revision: parse_u64(&row.get::<_, String>("producer_revision"))?,
        observed_at_seconds: row.get("observed_at_seconds"),
        observed_at_nanos: row.get("observed_at_nanos"),
        last_local_source_sequence: parse_optional_u64(
            row.get::<_, Option<String>>("last_local_source_sequence")
                .as_deref(),
        )?,
        last_acknowledged_source_sequence: parse_optional_u64(
            row.get::<_, Option<String>>("last_acknowledged_source_sequence")
                .as_deref(),
        )?,
        cursor,
        canonical_observation_bytes: row.get("canonical_observation_bytes"),
        recorded_at: row.get("recorded_at"),
    })
}

pub(crate) fn validate_stored_runtime_observation(
    scope: &TrustedSyncScope,
    stored: &StoredRuntimeObservation,
) -> Result<(), PostgresSyncError> {
    if !is_uuid_v7(stored.server_observation_id)
        || !is_uuid_v7(stored.applied_lease.session_id)
        || stored.applied_lease.session_epoch == 0
    {
        return Err(PostgresSyncError::InvalidStoredState);
    }
    let observation = ValidatedRuntimeObservation {
        kind: stored.kind,
        message_id: &stored.message_id,
        operation_digest: stored.operation_digest,
        producer_revision: stored.producer_revision,
        observed_at_seconds: stored.observed_at_seconds,
        observed_at_nanos: stored.observed_at_nanos,
        last_local_source_sequence: stored.last_local_source_sequence,
        last_acknowledged_source_sequence: stored.last_acknowledged_source_sequence,
        cursor: stored.cursor.clone(),
        canonical_observation_bytes: &stored.canonical_observation_bytes,
    };
    validate_runtime_observation(scope, &observation)
        .map_err(|_| PostgresSyncError::InvalidStoredState)?;
    validate_runtime_observation_wire(&observation)
        .map_err(|_| PostgresSyncError::InvalidStoredState)
}

fn stored_runtime_observation_matches(
    stored: &StoredRuntimeObservation,
    lease: SessionLease,
    transport_profile: RuntimeTransportProfile,
    observation: &ValidatedRuntimeObservation<'_>,
) -> bool {
    stored.applied_lease == lease
        && stored.transport_profile == transport_profile
        && stored.kind == observation.kind
        && stored.message_id == observation.message_id
        && stored.operation_digest == observation.operation_digest
        && stored.producer_revision == observation.producer_revision
        && stored.observed_at_seconds == observation.observed_at_seconds
        && stored.observed_at_nanos == observation.observed_at_nanos
        && stored.last_local_source_sequence == observation.last_local_source_sequence
        && stored.last_acknowledged_source_sequence == observation.last_acknowledged_source_sequence
        && stored.cursor == observation.cursor
        && stored.canonical_observation_bytes == observation.canonical_observation_bytes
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
        || batch.event_wires.len() > MAX_EVENT_BATCH_COUNT
        || batch
            .event_wires
            .iter()
            .any(|wire| wire.len() > MAX_EVENT_WIRE_BYTES)
        || batch
            .event_wires
            .iter()
            .try_fold(0_usize, |total, wire| total.checked_add(wire.len()))
            .is_none_or(|total| total > MAX_EVENT_BATCH_BYTES)
        || ordered_event_batch_hash(batch.event_wires) != batch.batch_sha256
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
        let reason = result.reason.map(EventAppendReason::code);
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

fn parse_pause_ack_application(
    writer_result: &str,
    stored_status: Option<&str>,
    expected_status: &str,
) -> Result<OperationApplication, PostgresSyncError> {
    match writer_result {
        "IDEMPOTENCY_CONFLICT" => Err(PostgresSyncError::IdempotencyConflict),
        "PENDING_COMMIT" => Err(PostgresSyncError::Database),
        "CREATED" if stored_status == Some(expected_status) => Ok(OperationApplication::Applied),
        "EXACT_REPLAY" if stored_status == Some(expected_status) => {
            Ok(OperationApplication::Replayed)
        }
        _ => Err(PostgresSyncError::InvalidStoredState),
    }
}

fn parse_pause_dispatch(
    row: PauseDispatchWriterResult,
    expected_lease: SessionLease,
    expected_version: &str,
) -> Result<StoredPauseDispatch, PostgresSyncError> {
    let _outcome_id = row
        .outcome_id
        .filter(|value| is_uuid_v7(*value))
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    let control_request_id = row
        .control_request_id
        .filter(|value| is_uuid_v7(*value))
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    let trace_id: [u8; 16] = row
        .trace_id
        .ok_or(PostgresSyncError::InvalidStoredState)?
        .try_into()
        .map_err(|_| PostgresSyncError::InvalidStoredState)?;
    let safe_reason = row.reason.ok_or(PostgresSyncError::InvalidStoredState)?;
    let expires_at = row
        .expires_at
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    let session_id = row
        .session_id
        .filter(|value| is_uuid_v7(*value))
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    let session_epoch = parse_u64(
        row.session_epoch
            .as_deref()
            .ok_or(PostgresSyncError::InvalidStoredState)?,
    )?;
    let directive_id = row
        .directive_id
        .filter(|value| is_uuid_v7(*value))
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    let directive_revision = parse_u64(
        row.directive_revision
            .as_deref()
            .ok_or(PostgresSyncError::InvalidStoredState)?,
    )?;
    let selected_protocol_version = row
        .selected_protocol_version
        .ok_or(PostgresSyncError::InvalidStoredState)?;
    if row.writer_result != "EXACT_REPLAY"
        || row.status.as_deref() != Some("DISPATCHED")
        || session_id != expected_lease.session_id
        || session_epoch != expected_lease.session_epoch
        || directive_revision != 1
        || selected_protocol_version != expected_version
        || safe_reason.is_empty()
        || safe_reason.len() > 1_024
        || safe_reason.contains(['\0', '\r', '\n'])
        || expires_at.timestamp_subsec_nanos() % 1_000_000 != 0
    {
        return Err(PostgresSyncError::InvalidStoredState);
    }
    Ok(StoredPauseDispatch {
        control_request_id,
        trace_id,
        safe_reason,
        expires_at,
        lease: expected_lease,
        directive_id,
        directive_revision,
        selected_protocol_version,
    })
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

fn parse_reason(code: &str) -> Result<EventAppendReason, PostgresSyncError> {
    EventAppendReason::from_code(code).ok_or(PostgresSyncError::InvalidStoredState)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::state::operation_digest;

    fn runtime_snapshot_fixture() -> engram_core::proto::EdgeRuntimeObservation {
        use engram_core::proto::{
            EdgeRuntimeBacklog, EdgeRuntimeDegradedMode, EdgeRuntimeDegradedSnapshot,
            EdgeRuntimeDisk, EdgeRuntimeDurableCapturePosture, EdgeRuntimeMemoryReadPosture,
            EdgeRuntimeObservation, EdgeRuntimeObservationStatus, EdgeRuntimeOperationalEnvelope,
            EdgeRuntimeProtectedActionPosture, EdgeRuntimeVerificationPosture,
        };

        EdgeRuntimeObservation {
            event_backlog: Some(EdgeRuntimeBacklog {
                status: EdgeRuntimeObservationStatus::Reported as i32,
                unresolved_count: 2,
                unresolved_bytes: 64,
            }),
            evidence_backlog: Some(EdgeRuntimeBacklog {
                status: EdgeRuntimeObservationStatus::Reported as i32,
                unresolved_count: 1,
                unresolved_bytes: 32,
            }),
            disk: Some(EdgeRuntimeDisk {
                status: EdgeRuntimeObservationStatus::Reported as i32,
                available_disk_bytes: Some(4096),
            }),
            degraded: Some(EdgeRuntimeDegradedSnapshot {
                mode: EdgeRuntimeDegradedMode::Normal as i32,
                generation: 1,
                reasons: Vec::new(),
                envelope: Some(EdgeRuntimeOperationalEnvelope {
                    durable_capture: EdgeRuntimeDurableCapturePosture::NoAdditionalRestriction
                        as i32,
                    memory_reads: EdgeRuntimeMemoryReadPosture::NoAdditionalRestriction as i32,
                    verification: EdgeRuntimeVerificationPosture::NoAdditionalRestriction as i32,
                    protected_actions: EdgeRuntimeProtectedActionPosture::NoAdditionalRestriction
                        as i32,
                }),
            }),
            declared_artifacts: Vec::new(),
        }
    }

    fn raw_heartbeat(
        runtime_observation: engram_core::proto::EdgeRuntimeObservation,
        cursor: Option<SyncCursor>,
        last_acknowledged_source_sequence: u64,
    ) -> RawSyncMessage {
        let heartbeat = engram_core::proto::SyncHeartbeat {
            sent_at: Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: 1,
            }),
            last_local_source_sequence: 7,
            #[allow(deprecated)]
            last_acknowledged_source_sequence,
            cursor,
            producer_revision: 1,
            runtime_observation: Some(runtime_observation),
            ..engram_core::proto::SyncHeartbeat::default()
        };
        let body_wire = heartbeat.encode_to_vec();
        let message = engram_core::proto::SyncMessage {
            message_id: b"runtime-wire-message".to_vec(),
            trace_id: vec![0; 16],
            session_id: vec![1; 16],
            operation_digest: operation_digest(BodyKind::Heartbeat, &body_wire).to_vec(),
            body: Some(sync_message::Body::Heartbeat(heartbeat)),
            ..engram_core::proto::SyncMessage::default()
        };
        RawSyncMessage::parse_exact(
            &message.encode_to_vec(),
            crate::sync::state::Direction::EdgeToHub,
        )
        .expect("heartbeat fixture passes exact wire gate")
    }

    fn raw_goodbye(clean_shutdown: bool) -> RawSyncMessage {
        let goodbye = engram_core::proto::SyncGoodbye {
            safe_reason: "fixture shutdown".to_owned(),
            clean_shutdown,
            producer_revision: 2,
            observed_at: Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: 1,
            }),
        };
        let body_wire = goodbye.encode_to_vec();
        let message = engram_core::proto::SyncMessage {
            message_id: b"runtime-goodbye-message".to_vec(),
            trace_id: vec![0; 16],
            session_id: vec![1; 16],
            operation_digest: operation_digest(BodyKind::Goodbye, &body_wire).to_vec(),
            body: Some(sync_message::Body::Goodbye(goodbye)),
            ..engram_core::proto::SyncMessage::default()
        };
        RawSyncMessage::parse_exact(
            &message.encode_to_vec(),
            crate::sync::state::Direction::EdgeToHub,
        )
        .expect("Goodbye fixture passes exact wire gate")
    }

    #[test]
    fn batch_hash_binds_order_and_lengths() {
        let first = ordered_event_batch_hash(&[&b"a"[..], &b"bc"[..]]);
        assert_ne!(first, ordered_event_batch_hash(&[&b"ab"[..], &b"c"[..]]));
        assert_ne!(first, ordered_event_batch_hash(&[&b"bc"[..], &b"a"[..]]));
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

    #[test]
    fn runtime_transport_profile_is_derived_from_authenticated_stream_only() {
        assert_eq!(
            RuntimeTransportProfile::from_workload_authenticated(false),
            RuntimeTransportProfile::LocalDevelopmentOnly
        );
        assert_eq!(
            RuntimeTransportProfile::from_workload_authenticated(true),
            RuntimeTransportProfile::WorkloadMtls
        );
    }

    #[test]
    fn runtime_observation_revision_requires_first_one_and_checked_contiguity() {
        assert_eq!(next_runtime_observation_revision(None), Ok(1));
        assert_eq!(next_runtime_observation_revision(Some(1)), Ok(2));
        assert_eq!(
            validate_runtime_observation_revision(None, RuntimeObservationKind::Goodbye, 1),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        );
        assert_eq!(
            validate_runtime_observation_revision(None, RuntimeObservationKind::Heartbeat, 2),
            Err(PostgresSyncError::IdempotencyConflict)
        );
        assert_eq!(
            next_runtime_observation_revision(Some(u64::MAX)),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        );
    }

    #[test]
    fn runtime_observation_validation_requires_exact_trusted_cursor_scope() {
        let id = |suffix: u8| {
            Uuid::parse_str(&format!("01989abc-0000-7000-8000-0000000000{suffix:02x}"))
                .expect("fixed UUIDv7")
        };
        let scope = TrustedSyncScope::try_new(id(1), id(2), id(3), id(4)).expect("trusted fixture");
        let mut observation = ValidatedRuntimeObservation {
            kind: RuntimeObservationKind::Heartbeat,
            message_id: b"heartbeat",
            operation_digest: [7; 32],
            producer_revision: 1,
            observed_at_seconds: 1_700_000_000,
            observed_at_nanos: 1,
            last_local_source_sequence: Some(4),
            last_acknowledged_source_sequence: Some(3),
            cursor: RuntimeCursorDiagnostics {
                token: Some([8; 32]),
                receipt_id: Some(id(5)),
                tenant_id: Some(id(1)),
                site_id: Some(id(2)),
                robot_id: Some(id(3)),
                robot_boot_id: Some(id(4)),
                resolved_through_source_sequence: Some(3),
            },
            canonical_observation_bytes: b"heartbeat-body",
        };
        assert!(validate_runtime_observation(&scope, &observation).is_ok());
        observation.cursor.robot_id = Some(id(6));
        assert_eq!(
            validate_runtime_observation(&scope, &observation),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        );
    }

    #[test]
    fn runtime_observation_validation_enforces_bounded_body_and_revision() {
        let id = |suffix: u8| {
            Uuid::parse_str(&format!("01989abc-0000-7000-8000-0000000000{suffix:02x}"))
                .expect("fixed UUIDv7")
        };
        let scope = TrustedSyncScope::try_new(id(1), id(2), id(3), id(4)).expect("trusted fixture");
        let oversized = vec![0; MAX_RUNTIME_OBSERVATION_BYTES + 1];
        let observation = ValidatedRuntimeObservation {
            kind: RuntimeObservationKind::Goodbye,
            message_id: b"goodbye",
            operation_digest: [7; 32],
            producer_revision: 0,
            observed_at_seconds: 1_700_000_000,
            observed_at_nanos: 0,
            last_local_source_sequence: None,
            last_acknowledged_source_sequence: None,
            cursor: RuntimeCursorDiagnostics {
                token: None,
                receipt_id: None,
                tenant_id: None,
                site_id: None,
                robot_id: None,
                robot_boot_id: None,
                resolved_through_source_sequence: None,
            },
            canonical_observation_bytes: &oversized,
        };
        assert_eq!(
            validate_runtime_observation(&scope, &observation),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        );
    }

    #[test]
    fn runtime_observation_accepts_zero_digests_max_sequences_and_initial_cursor() {
        let id = |suffix: u8| {
            Uuid::parse_str(&format!("01989abc-0000-7000-8000-0000000000{suffix:02x}"))
                .expect("fixed UUIDv7")
        };
        let scope = TrustedSyncScope::try_new(id(1), id(2), id(3), id(4)).expect("trusted fixture");
        let observation = ValidatedRuntimeObservation {
            kind: RuntimeObservationKind::Heartbeat,
            message_id: b"heartbeat-boundary",
            operation_digest: [0; 32],
            producer_revision: u64::MAX,
            observed_at_seconds: 1_700_000_000,
            observed_at_nanos: 0,
            last_local_source_sequence: Some(u64::MAX),
            last_acknowledged_source_sequence: Some(u64::MAX),
            cursor: RuntimeCursorDiagnostics {
                token: Some([0; 32]),
                receipt_id: Some(id(5)),
                tenant_id: Some(id(1)),
                site_id: Some(id(2)),
                robot_id: Some(id(3)),
                robot_boot_id: Some(id(4)),
                resolved_through_source_sequence: None,
            },
            canonical_observation_bytes: b"initial-cursor",
        };
        assert!(validate_runtime_observation(&scope, &observation).is_ok());
    }

    #[test]
    fn raw_runtime_observation_does_not_invent_deprecated_acknowledgement() {
        let raw = raw_heartbeat(runtime_snapshot_fixture(), None, u64::MAX);
        let observation =
            ValidatedRuntimeObservation::from_raw(&raw).expect("valid snapshot is accepted");
        assert_eq!(observation.last_acknowledged_source_sequence, None);
    }

    #[test]
    fn raw_runtime_observation_accepts_initial_cursor_without_resolved_sequence() {
        let id = |suffix: u8| {
            Uuid::parse_str(&format!("01989abc-0000-7000-8000-0000000000{suffix:02x}"))
                .expect("fixed UUIDv7")
        };
        let scope = TrustedSyncScope::try_new(id(1), id(2), id(3), id(4)).expect("trusted fixture");
        let cursor = SyncCursor {
            opaque_token: vec![0; 32],
            checkpoint_receipt_id: id(5).as_bytes().to_vec(),
            tenant_id: id(1).as_bytes().to_vec(),
            site_id: id(2).as_bytes().to_vec(),
            robot_id: id(3).as_bytes().to_vec(),
            robot_boot_id: id(4).as_bytes().to_vec(),
            durably_resolved_through_source_sequence: None,
        };
        let raw = raw_heartbeat(runtime_snapshot_fixture(), Some(cursor), 0);
        let observation =
            ValidatedRuntimeObservation::from_raw(&raw).expect("initial cursor is accepted");
        assert_eq!(observation.cursor.resolved_through_source_sequence, None);
        assert!(validate_runtime_observation(&scope, &observation).is_ok());
    }

    #[test]
    fn raw_runtime_observation_rejects_unspecified_envelope_and_noncanonical_artifacts() {
        let mut unspecified = runtime_snapshot_fixture();
        unspecified
            .degraded
            .as_mut()
            .expect("degraded fixture")
            .envelope
            .as_mut()
            .expect("envelope fixture")
            .memory_reads = 0;
        let raw = raw_heartbeat(unspecified, None, 0);
        assert!(matches!(
            ValidatedRuntimeObservation::from_raw(&raw),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));

        let mut unsorted = runtime_snapshot_fixture();
        unsorted.declared_artifacts = vec![
            engram_core::proto::EdgeRuntimeDeclaredArtifact {
                artifact: Some(engram_core::proto::ArtifactVersion {
                    name: "schema/zeta".to_owned(),
                    version: "1.0.0-draft.1".to_owned(),
                    content_hash: vec![2; 32],
                }),
                status: engram_core::proto::EdgeRuntimeArtifactStatus::DeclaredAssertion as i32,
            },
            engram_core::proto::EdgeRuntimeDeclaredArtifact {
                artifact: Some(engram_core::proto::ArtifactVersion {
                    name: "model/alpha".to_owned(),
                    version: "1.0.0-draft.1".to_owned(),
                    content_hash: vec![1; 32],
                }),
                status: engram_core::proto::EdgeRuntimeArtifactStatus::DeclaredAssertion as i32,
            },
        ];
        let raw = raw_heartbeat(unsorted, None, 0);
        assert!(matches!(
            ValidatedRuntimeObservation::from_raw(&raw),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));
    }

    #[test]
    fn raw_runtime_observation_rejects_reason_order_and_minimum_mode_inference() {
        let mut reasons = runtime_snapshot_fixture();
        reasons.degraded.as_mut().expect("degraded fixture").reasons = vec![
            engram_core::proto::EdgeRuntimeDegradedReason {
                code: engram_core::proto::EdgeRuntimeDegradedReasonCode::HubDisconnected as i32,
                minimum_mode: engram_core::proto::EdgeRuntimeDegradedMode::Normal as i32,
                guidance: "restore".to_owned(),
                recovery_condition: "restored".to_owned(),
            },
            engram_core::proto::EdgeRuntimeDegradedReason {
                code: engram_core::proto::EdgeRuntimeDegradedReasonCode::HubDisconnected as i32,
                minimum_mode: engram_core::proto::EdgeRuntimeDegradedMode::Normal as i32,
                guidance: "restore".to_owned(),
                recovery_condition: "restored".to_owned(),
            },
        ];
        let raw = raw_heartbeat(reasons, None, 0);
        assert!(matches!(
            ValidatedRuntimeObservation::from_raw(&raw),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));

        let mut excessive_mode = runtime_snapshot_fixture();
        excessive_mode
            .degraded
            .as_mut()
            .expect("degraded fixture")
            .reasons = vec![engram_core::proto::EdgeRuntimeDegradedReason {
            code: engram_core::proto::EdgeRuntimeDegradedReasonCode::HubDisconnected as i32,
            minimum_mode: engram_core::proto::EdgeRuntimeDegradedMode::SafeStopMemory as i32,
            guidance: "restore".to_owned(),
            recovery_condition: "restored".to_owned(),
        }];
        let raw = raw_heartbeat(excessive_mode, None, 0);
        assert!(matches!(
            ValidatedRuntimeObservation::from_raw(&raw),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));
    }

    #[test]
    fn raw_runtime_observation_rejects_non_printable_runtime_text() {
        for text in ["tab\tvalue", "delete\u{7f}"] {
            let mut observation = runtime_snapshot_fixture();
            observation
                .degraded
                .as_mut()
                .expect("degraded fixture")
                .reasons = vec![engram_core::proto::EdgeRuntimeDegradedReason {
                code: engram_core::proto::EdgeRuntimeDegradedReasonCode::HubDisconnected as i32,
                minimum_mode: engram_core::proto::EdgeRuntimeDegradedMode::Normal as i32,
                guidance: text.to_owned(),
                recovery_condition: "restored".to_owned(),
            }];
            let raw = raw_heartbeat(observation, None, 0);
            assert!(matches!(
                ValidatedRuntimeObservation::from_raw(&raw),
                Err(PostgresSyncError::InvalidRuntimeObservation)
            ));
        }
    }

    #[test]
    fn raw_runtime_observation_rejects_unclean_goodbye() {
        let raw = raw_goodbye(false);
        assert!(matches!(
            ValidatedRuntimeObservation::from_raw(&raw),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));
    }

    #[test]
    fn nullable_pause_ack_conflicts_map_without_reading_a_status() {
        assert_eq!(
            parse_pause_ack_application("IDEMPOTENCY_CONFLICT", None, "APPLIED"),
            Err(PostgresSyncError::IdempotencyConflict)
        );
        assert_eq!(
            parse_pause_ack_application("PENDING_COMMIT", None, "APPLIED"),
            Err(PostgresSyncError::Database)
        );
    }
}
