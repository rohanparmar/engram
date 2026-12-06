#![forbid(unsafe_code)]

//! Crash-safe local `SQLite` storage for source-policy-matched robot events.
//!
//! [`EdgeLedger::open`] is the production-shaped entry point and deliberately
//! fails closed without an explicitly installed, signed local grant.
//! [`EdgeLedger::open_local_candidate`] and
//! [`EdgeLedger::append_local_candidate`] form an explicitly local-development
//! seam for the repository's unapproved Draft fixture. They prove storage
//! mechanics, not policy authentication, approval, activation, or completion.

use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::path::Path;
use std::time::Duration;

use engram_core::event::{
    SchemaAdmissionReceipt, EVIDENCE_OBJECT_EVENT_TYPE, EVIDENCE_OBJECT_SCHEMA_VERSION,
    EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::proto::{EvidenceKind, EvidenceObject};
use engram_core::signature::IntegrityReceipt;
use engram_core::source_admission::{
    KeyLifecycle, SourceAdmissionPolicySnapshot, SourcePolicyMatchReceipt,
    SourcePolicyMatchedEventEnvelope,
};
use prost::Message;
use rusqlite::ffi::ErrorCode;
use rusqlite::types::Type;
use rusqlite::{
    params, Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior,
};

const MIGRATION_V1: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../db/edge/0001_event_ledger.sql"
));
const MIGRATION_V2: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../db/edge/0002_sync_queue.sql"
));
const MIGRATION_V3: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../db/edge/0003_sync_durability.sql"
));
const MIGRATION_V4: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../db/edge/0004_evidence_sync_descriptor.sql"
));
const MIGRATION_V5: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../db/edge/0005_evidence_upload_attempts.sql"
));
const MIGRATION_V1_ID: &str = "engram.edge-event-ledger/0001-local-candidate";
const MIGRATION_V2_ID: &str = "engram.edge-offline-queues/0002-local-candidate";
const MIGRATION_V3_ID: &str = "engram.edge-sync-durability/0003-local-candidate";
const MIGRATION_V4_ID: &str = "engram.edge-evidence-sync-descriptor/0004-local-candidate";
const MIGRATION_V5_ID: &str = "engram.edge-evidence-upload-attempts/0005-local-candidate";
const LOCAL_SCOPE: &str = "local-development-only";
const LOCAL_EVIDENCE_SCOPE: &str = "LOCAL_DEVELOPMENT_ONLY";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_LOCAL_EVIDENCE_LOCATOR_BYTES: usize = 1_024;
const TIMESTAMP_MIN_SECONDS: i64 = -62_135_596_800;
const TIMESTAMP_MAX_SECONDS: i64 = 253_402_300_799;
/// Maximum number of events returned by one bounded replay.
pub const MAX_BOUNDED_REPLAY_EVENTS: usize = 64;
/// Maximum aggregate exact protobuf bytes returned by one scoped boot read.
pub const MAX_BOUNDED_REPLAY_PROTOBUF_BYTES: usize = 4 * 1024 * 1024;
/// Largest legacy candidate ledger supported by the one-transaction v2 migration.
///
/// Larger ledgers fail closed until a future version provides a resumable
/// bounded migration rather than extending the startup write transaction.
pub const MAX_ATOMIC_V1_QUEUE_MIGRATION_EVENTS: u64 = 4_096;

#[derive(Clone, Copy)]
struct PolicyIdentity {
    digest: [u8; 32],
    epoch: u64,
}

struct PreparedCandidateEvent<'a> {
    event_id: [u8; 16],
    tenant_id: [u8; 16],
    site_id: [u8; 16],
    source_actor_id: [u8; 16],
    robot_id: [u8; 16],
    robot_boot_id: [u8; 16],
    source_sequence: u64,
    source_sequence_text: String,
    observed_at_seconds: i64,
    observed_at_nanos: u32,
    recorded_at_seconds: i64,
    recorded_at_nanos: u32,
    clock_uncertainty_ms: u32,
    hlc_physical_time_ms: i64,
    hlc_logical_counter: u32,
    hlc_node_id: &'a [u8],
    hlc_source_clock_uncertainty_ms: u32,
    event_type: &'a str,
    schema_version: &'a str,
    payload_type_url: &'a str,
    trace_id: &'a [u8],
    content_hash: &'a [u8],
    privacy_class: i32,
    retention_class: i32,
    wire: &'a [u8],
    schema_receipt: Vec<u8>,
    integrity_profile: &'static str,
    integrity_receipt: Vec<u8>,
    source_policy_profile: &'static str,
    source_policy_receipt: Vec<u8>,
}

#[derive(Eq, PartialEq)]
struct PreparedLocalEvidence {
    evidence_id: [u8; 16],
    site_id: [u8; 16],
    kind: i32,
    local_locator: String,
    mime_type: String,
    sha256: [u8; 32],
    byte_size: u64,
    created_at_seconds: i64,
    created_at_nanos: i32,
    encrypted: bool,
    key_reference: Vec<u8>,
    privacy_class: i32,
    retention_class: i32,
    source_actor_id: [u8; 16],
}

/// Exact admission provenance stored beside one immutable event.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredAdmissionReceipts {
    /// Fixed, versioned schema-admission receipt bytes.
    pub schema: Vec<u8>,
    /// Integrity profile identifier attached to the fixed receipt encoding.
    pub integrity_profile: String,
    /// Fixed, versioned integrity receipt bytes.
    pub integrity: Vec<u8>,
    /// Source-policy profile identifier attached to the fixed receipt encoding.
    pub source_policy_profile: String,
    /// Fixed, versioned source-policy match receipt bytes.
    pub source_policy: Vec<u8>,
}

/// Durable admission scope attached to a stored event row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionScope {
    /// The event was stored only through the unapproved localhost candidate.
    LocalDevelopmentOnly,
}

impl AdmissionScope {
    /// Stable external spelling for the scope.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalDevelopmentOnly => "LOCAL_DEVELOPMENT_ONLY",
        }
    }
}

impl Debug for StoredAdmissionReceipts {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredAdmissionReceipts")
            .field("schema_bytes", &self.schema.len())
            .field("integrity_profile", &"<redacted>")
            .field("integrity_bytes", &self.integrity.len())
            .field("source_policy_profile", &"<redacted>")
            .field("source_policy_bytes", &self.source_policy.len())
            .finish()
    }
}

/// One event read from the local ledger.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredEvent {
    /// Globally unique event UUID bytes.
    pub event_id: Vec<u8>,
    /// Tenant UUID bytes.
    pub tenant_id: Vec<u8>,
    /// Site UUID bytes.
    pub site_id: Vec<u8>,
    /// Source actor UUID bytes.
    pub source_actor_id: Vec<u8>,
    /// Robot UUID bytes.
    pub robot_id: Vec<u8>,
    /// Robot boot/session UUID bytes.
    pub robot_boot_id: Vec<u8>,
    /// Monotonic sequence within the robot boot/session.
    pub source_sequence: u64,
    /// Producer observation timestamp seconds.
    pub observed_at_seconds: i64,
    /// Producer observation timestamp nanoseconds.
    pub observed_at_nanos: u32,
    /// First durable-record timestamp seconds carried by the envelope.
    pub recorded_at_seconds: i64,
    /// First durable-record timestamp nanoseconds carried by the envelope.
    pub recorded_at_nanos: u32,
    /// Producer-declared clock uncertainty in milliseconds.
    pub clock_uncertainty_ms: u32,
    /// Hybrid logical clock physical component.
    pub hlc_physical_time_ms: i64,
    /// Hybrid logical clock logical component.
    pub hlc_logical_counter: u32,
    /// Hybrid logical clock node identifier.
    pub hlc_node_id: Vec<u8>,
    /// Hybrid logical clock source uncertainty in milliseconds.
    pub hlc_source_clock_uncertainty_ms: u32,
    /// Exact event type used for indexed reads.
    pub event_type: String,
    /// Exact schema version used for indexed reads.
    pub schema_version: String,
    /// Exact payload type URL used for indexed reads.
    pub payload_type_url: String,
    /// Distributed trace identifier bytes.
    pub trace_id: Vec<u8>,
    /// Verified immutable-content digest.
    pub content_hash: Vec<u8>,
    /// Numeric privacy classification from the admitted envelope.
    pub privacy_class: i32,
    /// Numeric retention classification from the admitted envelope.
    pub retention_class: i32,
    /// Exact validated and signed `EventEnvelope` wire bytes.
    pub protobuf: Vec<u8>,
    /// All three admission-stage receipts.
    pub receipts: StoredAdmissionReceipts,
    /// Explicit scope under which this immutable row was stored.
    pub admission_scope: AdmissionScope,
    /// Exact policy digest that was locally current when the transaction committed.
    pub policy_snapshot_sha256: [u8; 32],
    /// Policy epoch that was locally current when the transaction committed.
    pub policy_epoch: u64,
}

impl Debug for StoredEvent {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredEvent")
            .field("event_id", &"<redacted>")
            .field("robot_id", &"<redacted>")
            .field("robot_boot_id", &"<redacted>")
            .field("source_sequence", &self.source_sequence)
            .field("event_type_bytes", &self.event_type.len())
            .field("schema_version_bytes", &self.schema_version.len())
            .field("protobuf_bytes", &self.protobuf.len())
            .field("receipts", &self.receipts)
            .field("admission_scope", &self.admission_scope)
            .field("policy_snapshot_sha256", &"<redacted>")
            .field("policy_epoch", &"<redacted>")
            .finish_non_exhaustive()
    }
}

/// One deterministic source-sequence replay and its resumable read cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    /// Stored events, including their exact validated envelope and receipt bytes.
    pub events: Vec<StoredEvent>,
    /// Last emitted source sequence, or the supplied cursor when empty.
    pub checkpoint: Option<u64>,
}

/// Durable acknowledgement produced only after the append transaction commits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DurableAcknowledgement {
    /// Globally unique event UUID bytes for the durable row.
    pub event_id: [u8; 16],
    /// Robot UUID bytes for the durable row.
    pub robot_id: [u8; 16],
    /// Boot/session UUID bytes for the durable row.
    pub robot_boot_id: [u8; 16],
    /// Source sequence of the durable row.
    pub source_sequence: u64,
}

/// Future-safe outcome for production-shaped append.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendOutcome {
    /// A new row committed under the installed append authority.
    Accepted(DurableAcknowledgement),
    /// The exact authorized event was already durable.
    Duplicate(DurableAcknowledgement),
}

impl Debug for DurableAcknowledgement {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DurableAcknowledgement")
            .field("event_id", &"<redacted>")
            .field("robot_id", &"<redacted>")
            .field("robot_boot_id", &"<redacted>")
            .field("source_sequence", &self.source_sequence)
            .finish()
    }
}

/// Result of one committed append attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCandidateAppendOutcome {
    /// A new immutable row committed before this acknowledgement was returned.
    Accepted(DurableAcknowledgement),
    /// An identity was already durable; the acknowledgement describes that row.
    Duplicate(DurableAcknowledgement),
}

/// Result counters from one explicit passive WAL checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalCheckpointStatus {
    /// Whether another connection prevented the passive checkpoint from finishing.
    pub busy: bool,
    /// Number of frames present in the WAL at the checkpoint attempt.
    pub log_frames: u64,
    /// Number of frames checkpointed into the main database.
    pub checkpointed_frames: u64,
}

/// Stable failures at the ledger boundary.
#[derive(Debug)]
pub enum LedgerError {
    /// The caller used the production-shaped ledger before an authority exists.
    PolicyAuthorityUnavailable,
    /// The matched snapshot is no longer the locally selected candidate.
    StalePolicyMatch,
    /// A local candidate attempted to move to a lower epoch.
    LocalCandidatePolicyRegression,
    /// Different local candidate bytes claimed the same epoch.
    LocalCandidatePolicyEpochCollision,
    /// A pre-M1-003 prototype table exists and cannot be upgraded losslessly.
    LegacySchemaDetected,
    /// A legacy candidate ledger requires a future resumable queue migration.
    LegacyMigrationLimitExceeded,
    /// The namespaced edge-ledger schema version is absent or unsupported.
    SchemaVersionMismatch,
    /// A stored row or admitted event violated the indexed storage contract.
    InvalidIndexedEvent,
    /// An existing Event or Evidence identity was reused with different immutable material.
    DuplicateIdentityConflict,
    /// A bounded replay exceeded its event-count or aggregate-protobuf resource limit.
    ReplayLimitExceeded,
    /// The database remained busy beyond the bounded wait.
    Busy,
    /// The append could not allocate durable database space.
    DiskFull,
    /// The database file failed an integrity or format check.
    StorageCorrupt,
    /// Another bounded storage operation failed.
    StorageFailure,
}

impl Display for LedgerError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::PolicyAuthorityUnavailable => "authenticated active-policy authority unavailable",
            Self::StalePolicyMatch => "event does not match the selected local policy candidate",
            Self::LocalCandidatePolicyRegression => "local policy candidate epoch regressed",
            Self::LocalCandidatePolicyEpochCollision => {
                "different local policy candidates claimed one epoch"
            }
            Self::LegacySchemaDetected => "legacy edge ledger requires an explicit migration",
            Self::LegacyMigrationLimitExceeded => {
                "legacy edge ledger exceeds the bounded queue migration limit"
            }
            Self::SchemaVersionMismatch => "edge ledger schema version is unsupported",
            Self::InvalidIndexedEvent => "event or stored index is invalid",
            Self::DuplicateIdentityConflict => {
                "event or Evidence identity is already bound to different immutable material"
            }
            Self::ReplayLimitExceeded => "bounded replay exceeds its resource limit",
            Self::Busy => "edge ledger remained busy beyond its bounded wait",
            Self::DiskFull => "edge ledger has no durable storage space available",
            Self::StorageCorrupt => "edge ledger storage is corrupt or not a database",
            Self::StorageFailure => "edge ledger storage operation failed",
        })
    }
}

impl Error for LedgerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        None
    }
}

impl From<rusqlite::Error> for LedgerError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::DiskFull) => Self::DiskFull,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::StorageCorrupt,
            _ => Self::StorageFailure,
        }
    }
}

/// Validates an existing version-5 edge ledger without creating or migrating it.
///
/// Queue consumers use this owner-provided check so the exact tables, indexes,
/// triggers, constraints, migration markers, and foreign keys are validated by
/// the same crate that installs them. The validation transaction performs no
/// durable writes.
///
/// # Errors
///
/// Returns [`LedgerError::SchemaVersionMismatch`] when the exact version-5
/// schema is absent or incompatible, or a stable storage error when validation
/// cannot safely complete.
pub fn validate_existing_offline_queue_schema(path: impl AsRef<Path>) -> Result<(), LedgerError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut connection = Connection::open_with_flags(path, flags)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "recursive_triggers", true)?;
    let journal_mode: String =
        connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(LedgerError::SchemaVersionMismatch);
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if migration_markers(&transaction)?
        != [
            (1, MIGRATION_V1_ID.to_owned()),
            (2, MIGRATION_V2_ID.to_owned()),
            (3, MIGRATION_V3_ID.to_owned()),
            (4, MIGRATION_V4_ID.to_owned()),
            (5, MIGRATION_V5_ID.to_owned()),
        ]
    {
        return Err(LedgerError::SchemaVersionMismatch);
    }
    validate_schema(&transaction, 5)?;
    validate_foreign_keys(&transaction)?;
    let quick_check: String =
        transaction.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if quick_check != "ok" {
        return Err(LedgerError::StorageCorrupt);
    }
    transaction.commit()?;
    Ok(())
}

/// An offline signature delegates local append for exactly one policy snapshot
/// and half-open UTC validity window. The anchor is supplied by the installer.
#[derive(Clone, Copy)]
pub struct LocalAuthorityGrant {
    digest: [u8; 32],
    epoch: u64,
    not_before: i64,
    expires: i64,
}

impl LocalAuthorityGrant {
    #[must_use]
    pub fn new(policy: &SourceAdmissionPolicySnapshot, not_before: i64, expires: i64) -> Self {
        Self {
            digest: *policy.sha256(),
            epoch: policy.policy_epoch(),
            not_before,
            expires,
        }
    }
    #[must_use]
    pub fn signing_bytes(&self) -> Vec<u8> {
        [
            b"engram.local-append-grant/v1\0".as_slice(),
            &self.digest,
            &self.epoch.to_be_bytes(),
            &self.not_before.to_be_bytes(),
            &self.expires.to_be_bytes(),
        ]
        .concat()
    }
    fn check_current(self) -> Result<(), LedgerError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_secs()).ok())
            .ok_or(LedgerError::PolicyAuthorityUnavailable)?;
        if (self.not_before..self.expires).contains(&now) {
            Ok(())
        } else {
            Err(LedgerError::PolicyAuthorityUnavailable)
        }
    }
}

/// A local `SQLite` event ledger.
pub struct EdgeLedger {
    connection: Connection,
    local_candidate: Option<PolicyIdentity>,
    local_grant: Option<LocalAuthorityGrant>,
}

impl EdgeLedger {
    /// Opens or creates a `SQLite` ledger in WAL mode.
    ///
    /// This production-shaped mode can read events, but append fails closed
    /// until an installer supplies a verified local grant via [`Self::open_with_local_grant`].
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when the database cannot be opened or initialized,
    /// or when the unsafe prototype schema is already present.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, LedgerError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mut connection = Connection::open_with_flags(path, flags)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "recursive_triggers", true)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        let journal_mode: String =
            connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(LedgerError::StorageFailure);
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        initialize_schema(&mut connection)?;
        validate_foreign_keys(&connection)?;
        let quick_check: String =
            connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if quick_check != "ok" {
            return Err(LedgerError::StorageCorrupt);
        }
        Ok(Self {
            connection,
            local_candidate: None,
            local_grant: None,
        })
    }

    /// Opens a ledger in an explicit local-development Draft-candidate mode.
    ///
    /// This function does not authenticate, approve, or activate `candidate`.
    /// It exists only to exercise storage mechanics while the authority contract
    /// remains an unresolved prerequisite. Production code must use [`Self::open`].
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when open fails, an existing local candidate has a
    /// newer epoch, or different candidate bytes claim the same epoch.
    pub fn open_local_candidate(
        path: impl AsRef<Path>,
        candidate: &SourceAdmissionPolicySnapshot,
    ) -> Result<Self, LedgerError> {
        let mut ledger = Self::open(path)?;
        let identity = PolicyIdentity {
            digest: *candidate.sha256(),
            epoch: candidate.policy_epoch(),
        };
        ledger.record_local_candidate(candidate, identity)?;
        ledger.local_candidate = Some(identity);
        Ok(ledger)
    }

    /// Opens a locally authorized ledger. Stored events retain their local admission scope.
    /// # Errors
    /// Rejects mismatched policies, invalid signatures and expired grants.
    pub fn open_with_local_grant(
        path: impl AsRef<Path>,
        policy: &SourceAdmissionPolicySnapshot,
        grant: LocalAuthorityGrant,
        signature: &ed25519_dalek::Signature,
        trusted_key: &ed25519_dalek::VerifyingKey,
    ) -> Result<Self, LedgerError> {
        trusted_key
            .verify_strict(&grant.signing_bytes(), signature)
            .map_err(|_| LedgerError::PolicyAuthorityUnavailable)?;
        if grant.digest != *policy.sha256() || grant.epoch != policy.policy_epoch() {
            return Err(LedgerError::StalePolicyMatch);
        }
        grant.check_current()?;
        let mut ledger = Self::open_local_candidate(path, policy)?;
        ledger.local_grant = Some(grant);
        Ok(ledger)
    }

    /// Atomically appends a source-policy-matched robot event.
    ///
    /// Freshness is checked inside the same `BEGIN IMMEDIATE` transaction as
    /// duplicate classification and insertion. An acknowledgement is constructed
    /// only after `COMMIT` returns successfully.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when no authority/candidate is selected, the match
    /// is stale, the event is not robot-scoped, storage is corrupt, or `SQLite`
    /// cannot commit the transaction.
    pub fn append(
        &mut self,
        matched: SourcePolicyMatchedEventEnvelope,
    ) -> Result<AppendOutcome, LedgerError> {
        self.local_grant
            .ok_or(LedgerError::PolicyAuthorityUnavailable)?
            .check_current()?;
        match self.append_local_candidate(matched)? {
            LocalCandidateAppendOutcome::Accepted(ack) => Ok(AppendOutcome::Accepted(ack)),
            LocalCandidateAppendOutcome::Duplicate(ack) => Ok(AppendOutcome::Duplicate(ack)),
        }
    }

    /// Exercises append mechanics under the explicit local Draft candidate.
    ///
    /// This must not be mapped to a production acceptance claim. It exists so
    /// local demos can verify durability while policy authority is unresolved.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when this ledger was not opened in local-candidate
    /// mode, the match is stale, storage is invalid, or `SQLite` cannot commit.
    pub fn append_local_candidate(
        &mut self,
        matched: SourcePolicyMatchedEventEnvelope,
    ) -> Result<LocalCandidateAppendOutcome, LedgerError> {
        self.append_local_candidate_with_evidence(matched, None)
    }

    /// Atomically appends one admitted local MCAP Event and its private Edge descriptor.
    ///
    /// `local_locator` is supplied by the local capture owner. It is deliberately
    /// independent of `EvidenceObject.uri`, which remains durable Event content
    /// and is never interpreted as an Edge filesystem path by this method.
    ///
    /// This local-development seam commits the Event, its trigger-owned outbox
    /// row, and the complete version-4 Evidence descriptor in one
    /// `BEGIN IMMEDIATE` transaction. Exact replay is idempotent. Reuse of an
    /// Event or Evidence identity with different immutable material fails closed
    /// without committing any part of the attempted append.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError::InvalidIndexedEvent`] unless the matched payload is
    /// one coherent, unencrypted `application/mcap` `EvidenceObject` and the
    /// locator is a traversal-safe relative path. Other failures have the same
    /// meaning as [`Self::append_local_candidate`].
    pub fn append_local_evidence_candidate(
        &mut self,
        matched: SourcePolicyMatchedEventEnvelope,
        local_locator: &str,
    ) -> Result<LocalCandidateAppendOutcome, LedgerError> {
        self.append_local_candidate_with_evidence(matched, Some(local_locator))
    }

    /// Reads an exact already-durable local Evidence replay.
    ///
    /// A returned acknowledgement proves that the current local candidate,
    /// exact Event, and exact immutable Evidence descriptor matched in one
    /// `SQLite` snapshot. `None` means at least one durable fact is missing, so
    /// the caller must continue through local-object verification and the
    /// atomic append/repair path. This read does not assert that local object
    /// bytes still exist or remain unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when the policy match is stale, either durable
    /// identity conflicts, the descriptor is invalid, or storage cannot be
    /// read safely.
    pub fn read_exact_local_evidence_replay(
        &mut self,
        matched: &SourcePolicyMatchedEventEnvelope,
        local_locator: &str,
    ) -> Result<Option<DurableAcknowledgement>, LedgerError> {
        if let Some(grant) = self.local_grant {
            grant.check_current()?;
        }
        let selected = self.current_local_candidate_for(matched)?;
        let event = prepare_candidate_event(matched)?;
        let evidence = prepare_local_evidence(matched, &event, local_locator)?;
        let transaction = self.connection.transaction()?;
        ensure_local_candidate_current(&transaction, selected)?;
        let duplicate = classify_duplicate(&transaction, &event)?;
        let evidence_is_exact = classify_local_evidence(&transaction, &evidence)?;
        transaction.commit()?;
        Ok(duplicate.filter(|_| evidence_is_exact))
    }

    fn append_local_candidate_with_evidence(
        &mut self,
        matched: SourcePolicyMatchedEventEnvelope,
        local_locator: Option<&str>,
    ) -> Result<LocalCandidateAppendOutcome, LedgerError> {
        let selected = self.current_local_candidate_for(&matched)?;
        let event = prepare_candidate_event(&matched)?;
        let evidence = local_locator
            .map(|locator| prepare_local_evidence(&matched, &event, locator))
            .transpose()?;

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(grant) = self.local_grant {
            grant.check_current()?;
        }
        ensure_local_candidate_current(&transaction, selected)?;
        let duplicate = classify_duplicate(&transaction, &event)?;
        if duplicate.is_none() {
            insert_prepared_event(&transaction, &event, selected)?;
        }
        if let Some(evidence) = evidence.as_ref() {
            insert_or_match_local_evidence(&transaction, evidence)?;
        }
        transaction.commit()?;

        let acknowledgement = duplicate.unwrap_or(DurableAcknowledgement {
            event_id: event.event_id,
            robot_id: event.robot_id,
            robot_boot_id: event.robot_boot_id,
            source_sequence: event.source_sequence,
        });
        drop(event);
        drop(matched);
        Ok(if duplicate.is_some() {
            LocalCandidateAppendOutcome::Duplicate(acknowledgement)
        } else {
            LocalCandidateAppendOutcome::Accepted(acknowledgement)
        })
    }

    fn current_local_candidate_for(
        &self,
        matched: &SourcePolicyMatchedEventEnvelope,
    ) -> Result<PolicyIdentity, LedgerError> {
        let selected = self
            .local_candidate
            .ok_or(LedgerError::PolicyAuthorityUnavailable)?;
        let match_receipt = matched.source_policy_match_receipt();
        if match_receipt.policy_snapshot_sha256() != &selected.digest
            || match_receipt.policy_epoch() != selected.epoch
        {
            return Err(LedgerError::StalePolicyMatch);
        }
        Ok(selected)
    }

    /// Replays one boot session after an exclusive source-sequence cursor.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when the query fails or a stored field is invalid.
    pub fn read_boot(
        &self,
        robot_id: &[u8],
        robot_boot_id: &[u8],
        resume_after: Option<u64>,
    ) -> Result<Replay, LedgerError> {
        self.read_boot_query(robot_id, robot_boot_id, resume_after, None, None, None)
    }

    /// Replays one boot session within optional inclusive sequence and recorded-time bounds.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError::ReplayLimitExceeded`] rather than silently truncating
    /// when more than [`MAX_BOUNDED_REPLAY_EVENTS`] events match. Other
    /// [`LedgerError`] variants report query or stored-field failures.
    pub fn read_boot_bounded(
        &self,
        robot_id: &[u8],
        robot_boot_id: &[u8],
        resume_after: Option<u64>,
        through_sequence: Option<u64>,
        recorded_through: Option<(i64, u32)>,
    ) -> Result<Replay, LedgerError> {
        let replay = self.read_boot_query(
            robot_id,
            robot_boot_id,
            resume_after,
            through_sequence,
            recorded_through,
            Some(MAX_BOUNDED_REPLAY_EVENTS + 1),
        )?;
        if replay.events.len() > MAX_BOUNDED_REPLAY_EVENTS {
            return Err(LedgerError::ReplayLimitExceeded);
        }
        Ok(replay)
    }

    /// Reads one complete boot within an exact tenant, site, robot, and boot scope.
    ///
    /// The event-count and aggregate-protobuf preflight and the exact row read use
    /// one `SQLite` snapshot. This method returns [`LedgerError::ReplayLimitExceeded`]
    /// before materializing event blobs when the scope contains more than
    /// [`MAX_BOUNDED_REPLAY_EVENTS`] rows or more than
    /// [`MAX_BOUNDED_REPLAY_PROTOBUF_BYTES`] exact protobuf bytes.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError::ReplayLimitExceeded`] for either resource bound.
    /// Other [`LedgerError`] variants report query or stored-field failures.
    pub fn read_scoped_boot_bounded(
        &self,
        tenant_id: &[u8],
        site_id: &[u8],
        robot_id: &[u8],
        robot_boot_id: &[u8],
    ) -> Result<Vec<StoredEvent>, LedgerError> {
        let transaction = self.connection.unchecked_transaction()?;
        let row_limit = i64::try_from(MAX_BOUNDED_REPLAY_EVENTS + 1)
            .map_err(|_| LedgerError::StorageFailure)?;
        let (event_count, protobuf_bytes): (i64, i64) = transaction.query_row(
            "SELECT COUNT(*), COALESCE(SUM(protobuf_bytes), 0)
             FROM (
                SELECT length(protobuf) AS protobuf_bytes
                FROM edge_events_v1
                WHERE tenant_id = ?1 AND site_id = ?2
                  AND robot_id = ?3 AND robot_boot_id = ?4
                ORDER BY source_sequence ASC
                LIMIT ?5
             )",
            params![tenant_id, site_id, robot_id, robot_boot_id, row_limit],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let maximum_event_count =
            i64::try_from(MAX_BOUNDED_REPLAY_EVENTS).map_err(|_| LedgerError::StorageFailure)?;
        let maximum_protobuf_bytes = i64::try_from(MAX_BOUNDED_REPLAY_PROTOBUF_BYTES)
            .map_err(|_| LedgerError::StorageFailure)?;
        if event_count > maximum_event_count || protobuf_bytes > maximum_protobuf_bytes {
            return Err(LedgerError::ReplayLimitExceeded);
        }

        let events = {
            let mut statement = transaction.prepare(
                "SELECT event_id, tenant_id, site_id, source_actor_id, robot_id,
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
                 FROM edge_events_v1
                 WHERE tenant_id = ?1 AND site_id = ?2
                   AND robot_id = ?3 AND robot_boot_id = ?4
                 ORDER BY source_sequence ASC
                 LIMIT ?5",
            )?;
            let events = statement
                .query_map(
                    params![tenant_id, site_id, robot_id, robot_boot_id, row_limit],
                    stored_event_from_row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            events
        };
        transaction.commit()?;
        Ok(events)
    }

    fn read_boot_query(
        &self,
        robot_id: &[u8],
        robot_boot_id: &[u8],
        resume_after: Option<u64>,
        through_sequence: Option<u64>,
        recorded_through: Option<(i64, u32)>,
        row_limit: Option<usize>,
    ) -> Result<Replay, LedgerError> {
        let through_sequence = through_sequence.map(encode_u64);
        let (recorded_through_seconds, recorded_through_nanos) = recorded_through
            .map_or((None, None), |(seconds, nanos)| {
                (Some(seconds), Some(nanos))
            });
        let row_limit = row_limit.map_or(-1, |limit| {
            i64::try_from(limit).expect("bounded replay limit fits i64")
        });
        let mut statement = self.connection.prepare(
            "SELECT event_id, tenant_id, site_id, source_actor_id, robot_id,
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
             FROM edge_events_v1
             WHERE robot_id = ?1 AND robot_boot_id = ?2
               AND (?3 IS NULL OR source_sequence > ?3)
               AND (?4 IS NULL OR source_sequence <= ?4)
               AND (
                    ?5 IS NULL
                    OR recorded_at_seconds < ?5
                    OR (recorded_at_seconds = ?5 AND recorded_at_nanos <= ?6)
               )
             ORDER BY source_sequence ASC
             LIMIT ?7",
        )?;

        let events: Vec<StoredEvent> = statement
            .query_map(
                params![
                    robot_id,
                    robot_boot_id,
                    resume_after.map(encode_u64),
                    through_sequence,
                    recorded_through_seconds,
                    recorded_through_nanos,
                    row_limit,
                ],
                stored_event_from_row,
            )?
            .collect::<rusqlite::Result<_>>()?;
        let checkpoint = events
            .last()
            .map_or(resume_after, |event| Some(event.source_sequence));
        Ok(Replay { events, checkpoint })
    }

    /// Reads one immutable event by its globally unique identity.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when the query fails or a stored field is invalid.
    pub fn read_event(&self, event_id: &[u8; 16]) -> Result<Option<StoredEvent>, LedgerError> {
        self.connection
            .query_row(
                "SELECT event_id, tenant_id, site_id, source_actor_id, robot_id,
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
                 FROM edge_events_v1
                 WHERE event_id = ?1",
                [event_id.as_slice()],
                stored_event_from_row,
            )
            .optional()
            .map_err(Into::into)
    }

    /// Runs a non-blocking passive WAL checkpoint and returns its frame counts.
    ///
    /// # Errors
    ///
    /// Returns [`LedgerError`] when `SQLite` cannot execute or decode the status.
    pub fn checkpoint_passive(&self) -> Result<WalCheckpointStatus, LedgerError> {
        let (busy, log_frames, checkpointed_frames): (i64, i64, i64) =
            self.connection
                .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?;
        Ok(WalCheckpointStatus {
            busy: busy != 0,
            log_frames: u64::try_from(log_frames).map_err(|_| LedgerError::StorageCorrupt)?,
            checkpointed_frames: u64::try_from(checkpointed_frames)
                .map_err(|_| LedgerError::StorageCorrupt)?,
        })
    }

    fn record_local_candidate(
        &mut self,
        candidate: &SourceAdmissionPolicySnapshot,
        identity: PolicyIdentity,
    ) -> Result<(), LedgerError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing = transaction
            .query_row(
                "SELECT policy_snapshot_sha256, policy_epoch, exact_policy
                 FROM edge_local_candidate_policy
                 WHERE singleton = 1 AND scope = ?1",
                [LOCAL_SCOPE],
                |row| {
                    let digest: Vec<u8> = row.get(0)?;
                    let epoch: String = row.get(1)?;
                    let exact: Vec<u8> = row.get(2)?;
                    Ok((digest, parse_u64_column(&epoch, 1)?, exact))
                },
            )
            .optional()?;
        match existing {
            None => {
                transaction.execute(
                    "INSERT INTO edge_local_candidate_policy (
                        singleton, scope, policy_snapshot_sha256, policy_epoch, exact_policy
                     ) VALUES (1, ?1, ?2, ?3, ?4)",
                    params![
                        LOCAL_SCOPE,
                        identity.digest,
                        encode_u64(identity.epoch),
                        candidate.exact_bytes(),
                    ],
                )?;
            }
            Some((digest, epoch, exact))
                if digest.as_slice() == identity.digest
                    && epoch == identity.epoch
                    && exact == candidate.exact_bytes() => {}
            Some((_, epoch, _)) if epoch > identity.epoch => {
                return Err(LedgerError::LocalCandidatePolicyRegression);
            }
            Some((_, epoch, _)) if epoch == identity.epoch => {
                return Err(LedgerError::LocalCandidatePolicyEpochCollision);
            }
            Some(_) => {
                transaction.execute(
                    "UPDATE edge_local_candidate_policy
                     SET policy_snapshot_sha256 = ?1, policy_epoch = ?2, exact_policy = ?3
                     WHERE singleton = 1 AND scope = ?4",
                    params![
                        identity.digest,
                        encode_u64(identity.epoch),
                        candidate.exact_bytes(),
                        LOCAL_SCOPE,
                    ],
                )?;
            }
        }
        transaction.commit()?;
        Ok(())
    }
}

fn prepare_candidate_event(
    matched: &SourcePolicyMatchedEventEnvelope,
) -> Result<PreparedCandidateEvent<'_>, LedgerError> {
    let event = matched.event();
    let observed_at = event
        .observed_at
        .as_ref()
        .ok_or(LedgerError::InvalidIndexedEvent)?;
    let recorded_at = event
        .recorded_at
        .as_ref()
        .ok_or(LedgerError::InvalidIndexedEvent)?;
    let hlc = event.hlc.as_ref().ok_or(LedgerError::InvalidIndexedEvent)?;
    let payload = event
        .payload
        .as_ref()
        .ok_or(LedgerError::InvalidIndexedEvent)?;
    let source_sequence = event
        .source_sequence
        .ok_or(LedgerError::InvalidIndexedEvent)?;
    let match_receipt = matched.source_policy_match_receipt();
    Ok(PreparedCandidateEvent {
        event_id: uuid(&event.event_id)?,
        tenant_id: uuid(&event.tenant_id)?,
        site_id: uuid(&event.site_id)?,
        source_actor_id: uuid(&event.source_actor_id)?,
        robot_id: uuid(&event.robot_id)?,
        robot_boot_id: uuid(&event.robot_boot_id)?,
        source_sequence,
        source_sequence_text: encode_u64(source_sequence),
        observed_at_seconds: observed_at.seconds,
        observed_at_nanos: u32::try_from(observed_at.nanos)
            .map_err(|_| LedgerError::InvalidIndexedEvent)?,
        recorded_at_seconds: recorded_at.seconds,
        recorded_at_nanos: u32::try_from(recorded_at.nanos)
            .map_err(|_| LedgerError::InvalidIndexedEvent)?,
        clock_uncertainty_ms: event.clock_uncertainty_ms,
        hlc_physical_time_ms: hlc.physical_time_ms,
        hlc_logical_counter: hlc.logical_counter,
        hlc_node_id: &hlc.node_id,
        hlc_source_clock_uncertainty_ms: hlc.source_clock_uncertainty_ms,
        event_type: &event.event_type,
        schema_version: &event.schema_version,
        payload_type_url: &payload.type_url,
        trace_id: &event.trace_id,
        content_hash: &event.content_hash,
        privacy_class: event.privacy_class,
        retention_class: event.retention_class,
        wire: matched.original_wire(),
        schema_receipt: encode_schema_receipt(matched.schema_receipt()),
        integrity_profile: matched.integrity_receipt().profile(),
        integrity_receipt: encode_integrity_receipt(matched.integrity_receipt()),
        source_policy_profile: match_receipt.profile(),
        source_policy_receipt: encode_source_policy_receipt(match_receipt),
    })
}

fn prepare_local_evidence(
    matched: &SourcePolicyMatchedEventEnvelope,
    event: &PreparedCandidateEvent<'_>,
    local_locator: &str,
) -> Result<PreparedLocalEvidence, LedgerError> {
    let envelope = matched.event();
    let payload = envelope
        .payload
        .as_ref()
        .ok_or(LedgerError::InvalidIndexedEvent)?;
    if envelope.event_type != EVIDENCE_OBJECT_EVENT_TYPE
        || envelope.schema_version != EVIDENCE_OBJECT_SCHEMA_VERSION
        || payload.type_url != EVIDENCE_OBJECT_TYPE_URL
        || !valid_local_evidence_locator(local_locator)
    {
        return Err(LedgerError::InvalidIndexedEvent);
    }
    let evidence = EvidenceObject::decode(payload.value.as_slice())
        .map_err(|_| LedgerError::InvalidIndexedEvent)?;
    let created_at = evidence
        .created_at
        .as_ref()
        .ok_or(LedgerError::InvalidIndexedEvent)?;
    let evidence_id = uuid(&evidence.evidence_id)?;
    let site_id = uuid(&evidence.site_id)?;
    let source_actor_id = uuid(&evidence.source_actor_id)?;
    let sha256 = evidence
        .sha256
        .as_slice()
        .try_into()
        .map_err(|_| LedgerError::InvalidIndexedEvent)?;
    if !valid_uuid_v7(evidence_id)
        || !valid_uuid_v7(site_id)
        || !valid_uuid_v7(source_actor_id)
        || site_id != event.site_id
        || source_actor_id != event.source_actor_id
        || evidence.kind != EvidenceKind::Mcap as i32
        || evidence.mime_type != "application/mcap"
        || evidence.uri.is_empty()
        || evidence.byte_size == 0
        || !(TIMESTAMP_MIN_SECONDS..=TIMESTAMP_MAX_SECONDS).contains(&created_at.seconds)
        || !(0..=999_999_999).contains(&created_at.nanos)
        || evidence.encrypted
        || !evidence.key_reference.is_empty()
        || evidence.privacy_class != event.privacy_class
        || evidence.retention_class != event.retention_class
        || !(1..=6).contains(&evidence.privacy_class)
        || !(1..=7).contains(&evidence.retention_class)
    {
        return Err(LedgerError::InvalidIndexedEvent);
    }
    Ok(PreparedLocalEvidence {
        evidence_id,
        site_id,
        kind: evidence.kind,
        local_locator: local_locator.to_owned(),
        mime_type: evidence.mime_type,
        sha256,
        byte_size: evidence.byte_size,
        created_at_seconds: created_at.seconds,
        created_at_nanos: created_at.nanos,
        encrypted: evidence.encrypted,
        key_reference: evidence.key_reference,
        privacy_class: evidence.privacy_class,
        retention_class: evidence.retention_class,
        source_actor_id,
    })
}

fn valid_local_evidence_locator(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_LOCAL_EVIDENCE_LOCATOR_BYTES
        && !value.starts_with('/')
        && !value.ends_with('/')
        && !value.contains("//")
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
        && value
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

const fn valid_uuid_v7(value: [u8; 16]) -> bool {
    value[6] >> 4 == 7 && value[8] & 0b1100_0000 == 0b1000_0000
}

fn ensure_local_candidate_current(
    transaction: &Transaction<'_>,
    selected: PolicyIdentity,
) -> Result<(), LedgerError> {
    let persisted_policy = transaction
        .query_row(
            "SELECT policy_snapshot_sha256, policy_epoch
             FROM edge_local_candidate_policy
             WHERE singleton = 1 AND scope = ?1",
            [LOCAL_SCOPE],
            |row| {
                let digest: Vec<u8> = row.get(0)?;
                let epoch: String = row.get(1)?;
                Ok((digest, parse_u64_column(&epoch, 1)?))
            },
        )
        .optional()?;
    if persisted_policy.as_ref().is_none_or(|(digest, epoch)| {
        digest.as_slice() != selected.digest || *epoch != selected.epoch
    }) {
        return Err(LedgerError::StalePolicyMatch);
    }
    Ok(())
}

fn classify_duplicate(
    transaction: &Transaction<'_>,
    event: &PreparedCandidateEvent<'_>,
) -> Result<Option<DurableAcknowledgement>, LedgerError> {
    let duplicate = transaction
        .query_row(
            "SELECT event_id, robot_id, robot_boot_id, source_sequence, protobuf
             FROM edge_events_v1
             WHERE event_id = ?1
                OR (robot_id = ?2 AND robot_boot_id = ?3 AND source_sequence = ?4)
             LIMIT 1",
            params![
                event.event_id,
                event.robot_id,
                event.robot_boot_id,
                event.source_sequence_text,
            ],
            |row| {
                Ok((
                    acknowledgement_from_row(row, 0, 1, 2, 3)?,
                    row.get::<_, Vec<u8>>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((acknowledgement, stored_wire)) = duplicate else {
        return Ok(None);
    };
    if acknowledgement.event_id != event.event_id
        || acknowledgement.robot_id != event.robot_id
        || acknowledgement.robot_boot_id != event.robot_boot_id
        || acknowledgement.source_sequence != event.source_sequence
        || stored_wire != event.wire
    {
        return Err(LedgerError::DuplicateIdentityConflict);
    }
    Ok(Some(acknowledgement))
}

fn insert_prepared_event(
    transaction: &Transaction<'_>,
    event: &PreparedCandidateEvent<'_>,
    selected: PolicyIdentity,
) -> Result<(), LedgerError> {
    transaction.execute(
        "INSERT INTO edge_events_v1 (
            event_id, tenant_id, site_id, source_actor_id, robot_id,
            robot_boot_id, source_sequence, observed_at_seconds,
            observed_at_nanos, recorded_at_seconds, recorded_at_nanos,
            clock_uncertainty_ms, hlc_physical_time_ms,
            hlc_logical_counter, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload_type_url, trace_id, content_hash, privacy_class,
            retention_class, protobuf, schema_receipt, integrity_profile,
            integrity_receipt, source_policy_profile, source_policy_receipt,
            admission_scope, policy_snapshot_sha256, policy_epoch
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23,
            ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32
         )",
        params![
            event.event_id,
            event.tenant_id,
            event.site_id,
            event.source_actor_id,
            event.robot_id,
            event.robot_boot_id,
            event.source_sequence_text,
            event.observed_at_seconds,
            event.observed_at_nanos,
            event.recorded_at_seconds,
            event.recorded_at_nanos,
            event.clock_uncertainty_ms,
            event.hlc_physical_time_ms,
            event.hlc_logical_counter,
            event.hlc_node_id,
            event.hlc_source_clock_uncertainty_ms,
            event.event_type,
            event.schema_version,
            event.payload_type_url,
            event.trace_id,
            event.content_hash,
            event.privacy_class,
            event.retention_class,
            event.wire,
            event.schema_receipt,
            event.integrity_profile,
            event.integrity_receipt,
            event.source_policy_profile,
            event.source_policy_receipt,
            LOCAL_SCOPE,
            selected.digest,
            encode_u64(selected.epoch),
        ],
    )?;
    Ok(())
}

fn insert_or_match_local_evidence(
    transaction: &Transaction<'_>,
    evidence: &PreparedLocalEvidence,
) -> Result<(), LedgerError> {
    if classify_local_evidence(transaction, evidence)? {
        return Ok(());
    }

    transaction.execute(
        "INSERT INTO edge_evidence_queue_items_v1 (
             evidence_id, site_id, kind, local_locator, mime_type, sha256,
             byte_size, created_at_seconds, created_at_nanos, encrypted,
             key_reference, privacy_class, retention_class, source_actor_id, scope
         ) VALUES (
             ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
             ?15
         )",
        params![
            evidence.evidence_id,
            evidence.site_id,
            evidence.kind,
            evidence.local_locator,
            evidence.mime_type,
            evidence.sha256,
            encode_u64(evidence.byte_size),
            evidence.created_at_seconds,
            evidence.created_at_nanos,
            evidence.encrypted,
            evidence.key_reference,
            evidence.privacy_class,
            evidence.retention_class,
            evidence.source_actor_id,
            LOCAL_EVIDENCE_SCOPE,
        ],
    )?;
    Ok(())
}

fn classify_local_evidence(
    transaction: &Transaction<'_>,
    evidence: &PreparedLocalEvidence,
) -> Result<bool, LedgerError> {
    let existing = transaction
        .query_row(
            "SELECT evidence_id, site_id, kind, local_locator, mime_type, sha256,
                    byte_size, created_at_seconds, created_at_nanos, encrypted,
                    key_reference, privacy_class, retention_class, source_actor_id,
                    scope
             FROM edge_evidence_queue_items_v1
             WHERE evidence_id = ?1",
            [evidence.evidence_id.as_slice()],
            |row| {
                let byte_size: String = row.get(6)?;
                Ok((
                    PreparedLocalEvidence {
                        evidence_id: fixed_blob(row.get(0)?, 0)?,
                        site_id: fixed_blob(row.get(1)?, 1)?,
                        kind: row.get(2)?,
                        local_locator: row.get(3)?,
                        mime_type: row.get(4)?,
                        sha256: fixed_blob(row.get(5)?, 5)?,
                        byte_size: parse_u64_column(&byte_size, 6)?,
                        created_at_seconds: row.get(7)?,
                        created_at_nanos: row.get(8)?,
                        encrypted: row.get(9)?,
                        key_reference: row.get(10)?,
                        privacy_class: row.get(11)?,
                        retention_class: row.get(12)?,
                        source_actor_id: fixed_blob(row.get(13)?, 13)?,
                    },
                    row.get::<_, String>(14)?,
                ))
            },
        )
        .optional()?;
    if let Some((existing, scope)) = existing {
        return if existing == *evidence && scope == LOCAL_EVIDENCE_SCOPE {
            Ok(true)
        } else {
            Err(LedgerError::DuplicateIdentityConflict)
        };
    }
    Ok(false)
}

fn initialize_schema(connection: &mut Connection) -> Result<(), LedgerError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if table_exists(&transaction, "edge_events")? {
        return Err(LedgerError::LegacySchemaDetected);
    }
    let events_exist = table_exists(&transaction, "edge_events_v1")?;
    let markers_exist = table_exists(&transaction, "edge_schema_migrations")?;
    if !events_exist && !markers_exist {
        transaction.execute_batch(MIGRATION_V1)?;
    } else if events_exist != markers_exist {
        return Err(LedgerError::SchemaVersionMismatch);
    }

    match migration_markers(&transaction)?.as_slice() {
        [(1, migration_id)] if migration_id == MIGRATION_V1_ID => {
            validate_schema(&transaction, 1)?;
            validate_v1_migration_bound(&transaction)?;
            transaction.execute_batch(MIGRATION_V2)?;
            transaction.execute_batch(MIGRATION_V3)?;
            migrate_v4_evidence_descriptor(&transaction)?;
            migrate_v5_upload_attempts(&transaction)?;
        }
        [(1, migration_v1), (2, migration_v2)]
            if migration_v1 == MIGRATION_V1_ID && migration_v2 == MIGRATION_V2_ID =>
        {
            validate_schema(&transaction, 2)?;
            transaction.execute_batch(MIGRATION_V3)?;
            migrate_v4_evidence_descriptor(&transaction)?;
            migrate_v5_upload_attempts(&transaction)?;
        }
        [(1, migration_v1), (2, migration_v2), (3, migration_v3)]
            if migration_v1 == MIGRATION_V1_ID
                && migration_v2 == MIGRATION_V2_ID
                && migration_v3 == MIGRATION_V3_ID =>
        {
            validate_schema(&transaction, 3)?;
            migrate_v4_evidence_descriptor(&transaction)?;
            migrate_v5_upload_attempts(&transaction)?;
        }
        [(1, migration_v1), (2, migration_v2), (3, migration_v3), (4, migration_v4)]
            if migration_v1 == MIGRATION_V1_ID
                && migration_v2 == MIGRATION_V2_ID
                && migration_v3 == MIGRATION_V3_ID
                && migration_v4 == MIGRATION_V4_ID =>
        {
            validate_schema(&transaction, 4)?;
            migrate_v5_upload_attempts(&transaction)?;
        }
        [(1, migration_v1), (2, migration_v2), (3, migration_v3), (4, migration_v4), (5, migration_v5)]
            if migration_v1 == MIGRATION_V1_ID
                && migration_v2 == MIGRATION_V2_ID
                && migration_v3 == MIGRATION_V3_ID
                && migration_v4 == MIGRATION_V4_ID
                && migration_v5 == MIGRATION_V5_ID => {}
        _ => return Err(LedgerError::SchemaVersionMismatch),
    }
    if migration_markers(&transaction)?
        != [
            (1, MIGRATION_V1_ID.to_owned()),
            (2, MIGRATION_V2_ID.to_owned()),
            (3, MIGRATION_V3_ID.to_owned()),
            (4, MIGRATION_V4_ID.to_owned()),
            (5, MIGRATION_V5_ID.to_owned()),
        ]
    {
        return Err(LedgerError::SchemaVersionMismatch);
    }
    validate_schema(&transaction, 5)?;
    transaction.commit()?;
    Ok(())
}

fn validate_foreign_keys(connection: &Connection) -> Result<(), LedgerError> {
    let mut statement = connection.prepare("PRAGMA foreign_key_check")?;
    if statement.query([])?.next()?.is_some() {
        return Err(LedgerError::StorageCorrupt);
    }
    Ok(())
}

fn validate_v1_migration_bound(connection: &Connection) -> Result<(), LedgerError> {
    let offset = i64::try_from(MAX_ATOMIC_V1_QUEUE_MIGRATION_EVENTS)
        .map_err(|_| LedgerError::StorageFailure)?;
    let exceeds_bound: bool = connection.query_row(
        "SELECT EXISTS (
             SELECT 1 FROM edge_events_v1 LIMIT 1 OFFSET ?1
         )",
        [offset],
        |row| row.get(0),
    )?;
    if exceeds_bound {
        return Err(LedgerError::LegacyMigrationLimitExceeded);
    }
    Ok(())
}

fn migrate_v4_evidence_descriptor(connection: &Connection) -> Result<(), LedgerError> {
    let has_legacy_evidence_state: bool = connection.query_row(
        "SELECT
            EXISTS (SELECT 1 FROM edge_evidence_queue_items_v1)
            OR EXISTS (SELECT 1 FROM edge_evidence_retention_decisions_v1)",
        [],
        |row| row.get(0),
    )?;
    if has_legacy_evidence_state {
        return Err(LedgerError::SchemaVersionMismatch);
    }
    connection.execute_batch(MIGRATION_V4)?;
    Ok(())
}

fn migrate_v5_upload_attempts(connection: &Connection) -> Result<(), LedgerError> {
    let has_unmigratable_upload_state: bool = connection.query_row(
        "SELECT EXISTS (
             SELECT 1
             FROM edge_evidence_queue_items_v1
             WHERE upload_receipt_id IS NOT NULL
                OR upload_ticket_id IS NOT NULL
                OR completion_message_id IS NOT NULL
                OR completion_trace_id IS NOT NULL
         )",
        [],
        |row| row.get(0),
    )?;
    if has_unmigratable_upload_state {
        return Err(LedgerError::SchemaVersionMismatch);
    }
    connection.execute_batch(MIGRATION_V5)?;
    Ok(())
}

fn migration_markers(connection: &Connection) -> Result<Vec<(i64, String)>, LedgerError> {
    let mut statement = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .map_err(|_| LedgerError::SchemaVersionMismatch)?;
    let markers = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|_| LedgerError::SchemaVersionMismatch)?
        .collect::<Result<_, _>>()
        .map_err(|_| LedgerError::SchemaVersionMismatch)?;
    Ok(markers)
}

fn validate_schema(connection: &Connection, version: u8) -> Result<(), LedgerError> {
    let reference = Connection::open_in_memory().map_err(|_| LedgerError::StorageFailure)?;
    reference
        .execute_batch(MIGRATION_V1)
        .map_err(|_| LedgerError::StorageFailure)?;
    if version == 2 {
        reference
            .execute_batch(MIGRATION_V2)
            .map_err(|_| LedgerError::StorageFailure)?;
    } else if version == 3 {
        reference
            .execute_batch(MIGRATION_V2)
            .and_then(|()| reference.execute_batch(MIGRATION_V3))
            .map_err(|_| LedgerError::StorageFailure)?;
    } else if version == 4 {
        reference
            .execute_batch(MIGRATION_V2)
            .and_then(|()| reference.execute_batch(MIGRATION_V3))
            .and_then(|()| reference.execute_batch(MIGRATION_V4))
            .map_err(|_| LedgerError::StorageFailure)?;
    } else if version == 5 {
        reference
            .execute_batch(MIGRATION_V2)
            .and_then(|()| reference.execute_batch(MIGRATION_V3))
            .and_then(|()| reference.execute_batch(MIGRATION_V4))
            .and_then(|()| reference.execute_batch(MIGRATION_V5))
            .map_err(|_| LedgerError::StorageFailure)?;
    }
    if schema_snapshot(connection)? != schema_snapshot(&reference)? {
        return Err(LedgerError::SchemaVersionMismatch);
    }
    Ok(())
}

fn schema_snapshot(
    connection: &Connection,
) -> Result<Vec<(String, String, String, String)>, LedgerError> {
    let mut statement = connection
        .prepare(
            "SELECT type, name, tbl_name, coalesce(sql, '')
             FROM sqlite_schema
             WHERE name NOT LIKE 'sqlite_%'
             ORDER BY type, name",
        )
        .map_err(|_| LedgerError::SchemaVersionMismatch)?;
    let snapshot = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .map_err(|_| LedgerError::SchemaVersionMismatch)?
        .collect::<Result<_, _>>()
        .map_err(|_| LedgerError::SchemaVersionMismatch)?;
    Ok(snapshot)
}

fn table_exists(connection: &Connection, name: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1
         )",
        [name],
        |row| row.get(0),
    )
}

fn acknowledgement_from_row(
    row: &rusqlite::Row<'_>,
    event_id_column: usize,
    robot_id_column: usize,
    robot_boot_id_column: usize,
    source_sequence_column: usize,
) -> rusqlite::Result<DurableAcknowledgement> {
    let event_id: Vec<u8> = row.get(event_id_column)?;
    let robot_id: Vec<u8> = row.get(robot_id_column)?;
    let robot_boot_id: Vec<u8> = row.get(robot_boot_id_column)?;
    let source_sequence: String = row.get(source_sequence_column)?;
    Ok(DurableAcknowledgement {
        event_id: fixed_blob(event_id, event_id_column)?,
        robot_id: fixed_blob(robot_id, robot_id_column)?,
        robot_boot_id: fixed_blob(robot_boot_id, robot_boot_id_column)?,
        source_sequence: parse_u64_column(&source_sequence, source_sequence_column)?,
    })
}

fn stored_event_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredEvent> {
    let source_sequence: String = row.get(6)?;
    let observed_at_nanos: i64 = row.get(8)?;
    let recorded_at_nanos: i64 = row.get(10)?;
    let admission_scope: String = row.get(29)?;
    let policy_digest: Vec<u8> = row.get(30)?;
    let policy_epoch: String = row.get(31)?;
    Ok(StoredEvent {
        event_id: row.get(0)?,
        tenant_id: row.get(1)?,
        site_id: row.get(2)?,
        source_actor_id: row.get(3)?,
        robot_id: row.get(4)?,
        robot_boot_id: row.get(5)?,
        source_sequence: parse_u64_column(&source_sequence, 6)?,
        observed_at_seconds: row.get(7)?,
        observed_at_nanos: u32::try_from(observed_at_nanos).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(8, Type::Integer, Box::new(error))
        })?,
        recorded_at_seconds: row.get(9)?,
        recorded_at_nanos: u32::try_from(recorded_at_nanos).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(10, Type::Integer, Box::new(error))
        })?,
        clock_uncertainty_ms: row.get(11)?,
        hlc_physical_time_ms: row.get(12)?,
        hlc_logical_counter: row.get(13)?,
        hlc_node_id: row.get(14)?,
        hlc_source_clock_uncertainty_ms: row.get(15)?,
        event_type: row.get(16)?,
        schema_version: row.get(17)?,
        payload_type_url: row.get(18)?,
        trace_id: row.get(19)?,
        content_hash: row.get(20)?,
        privacy_class: row.get(21)?,
        retention_class: row.get(22)?,
        protobuf: row.get(23)?,
        receipts: StoredAdmissionReceipts {
            schema: row.get(24)?,
            integrity_profile: row.get(25)?,
            integrity: row.get(26)?,
            source_policy_profile: row.get(27)?,
            source_policy: row.get(28)?,
        },
        admission_scope: parse_admission_scope(&admission_scope, 29)?,
        policy_snapshot_sha256: fixed_blob(policy_digest, 30)?,
        policy_epoch: parse_u64_column(&policy_epoch, 31)?,
    })
}

fn uuid(value: &[u8]) -> Result<[u8; 16], LedgerError> {
    value
        .try_into()
        .map_err(|_| LedgerError::InvalidIndexedEvent)
}

fn fixed_blob<const N: usize>(value: Vec<u8>, column: usize) -> rusqlite::Result<[u8; N]> {
    value.try_into().map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            Type::Blob,
            "stored blob has an invalid length".into(),
        )
    })
}

fn parse_u64_column(value: &str, column: usize) -> rusqlite::Result<u64> {
    value.parse().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
    })
}

fn parse_admission_scope(value: &str, column: usize) -> rusqlite::Result<AdmissionScope> {
    match value {
        LOCAL_SCOPE => Ok(AdmissionScope::LocalDevelopmentOnly),
        _ => Err(rusqlite::Error::FromSqlConversionFailure(
            column,
            Type::Text,
            "stored admission scope is unsupported".into(),
        )),
    }
}

fn encode_u64(value: u64) -> String {
    format!("{value:020}")
}

fn encode_schema_receipt(receipt: &SchemaAdmissionReceipt) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(161);
    encoded.push(receipt.format_version());
    encoded.extend_from_slice(receipt.admission_profile_sha256());
    encoded.extend_from_slice(receipt.registry_snapshot_sha256());
    encoded.extend_from_slice(receipt.schema_entry_sha256());
    encoded.extend_from_slice(receipt.descriptor_sha256());
    encoded.extend_from_slice(receipt.validator_manifest_sha256());
    encoded
}

fn encode_integrity_receipt(receipt: &IntegrityReceipt) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(125);
    encoded.push(receipt.format_version());
    encoded.extend_from_slice(receipt.integrity_profile_sha256());
    encoded.extend_from_slice(receipt.exact_wire_sha256());
    encoded.extend_from_slice(receipt.content_hash());
    encoded.extend_from_slice(receipt.key_id());
    encoded.extend_from_slice(&receipt.signed_at_seconds().to_be_bytes());
    encoded.extend_from_slice(&receipt.signed_at_nanos().to_be_bytes());
    encoded
}

fn encode_source_policy_receipt(receipt: &SourcePolicyMatchReceipt) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(42);
    encoded.push(receipt.format_version());
    encoded.extend_from_slice(receipt.policy_snapshot_sha256());
    encoded.extend_from_slice(&receipt.policy_epoch().to_be_bytes());
    encoded.push(match receipt.key_lifecycle() {
        KeyLifecycle::Active => 1,
        KeyLifecycle::Retired => 2,
        KeyLifecycle::Revoked => 3,
        KeyLifecycle::Compromised => 4,
    });
    encoded
}

pub mod embedded;
