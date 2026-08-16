//! Bounded, redacted Hub synchronization facts for the local Inspector.
//!
//! This module reads durable local-development observations only. A sync head
//! is not a heartbeat, so this projection intentionally does not infer robot
//! connectivity, Edge backlog, disk pressure, degraded mode, or authority.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter};

use chrono::{DateTime, Utc};
use engram_core::proto::{
    ArtifactVersion, EdgeRuntimeArtifactStatus, EdgeRuntimeDegradedMode,
    EdgeRuntimeDegradedReasonCode, EdgeRuntimeDurableCapturePosture, EdgeRuntimeMemoryReadPosture,
    EdgeRuntimeObservationStatus, EdgeRuntimeProtectedActionPosture,
    EdgeRuntimeVerificationPosture, SyncGoodbye, SyncHeartbeat,
};
use engram_core::sync::is_canonical_runtime_text;
use prost::Message as _;
use tokio_postgres::{Row, Transaction};
use uuid::{Uuid, Variant};

use crate::events::EventAppendReason;
use crate::sync::postgres::{
    runtime_observation_from_row, validate_stored_runtime_observation, OperationApplication,
    RuntimeObservationKind, MAX_RUNTIME_OBSERVATIONS_PER_BOOT,
    MAX_RUNTIME_OBSERVATION_TOTAL_BYTES_PER_BOOT,
};
use crate::sync::state::TrustedSyncScope;

const MAX_FLEET_ROBOTS: u64 = 256;
const MAX_SYNC_HEADS: u64 = 256;
const MAX_RESULT_ROWS: usize = 512;
const MAX_SYNC_HISTORY_ROWS_PER_DOMAIN: u64 = 16_384;
/// Maximum number of append-only runtime observations that one Inspector read
/// may inspect before returning a complete-response resource error.
pub const MAX_RUNTIME_OBSERVATIONS: u64 = MAX_RUNTIME_OBSERVATIONS_PER_BOOT;
/// Maximum aggregate canonical-body bytes returned by one runtime observation
/// Inspector read. The row and byte caps are checked before any body bytes are
/// materialized across the `PostgreSQL` client boundary.
pub const MAX_RUNTIME_OBSERVATION_BYTES: u64 = MAX_RUNTIME_OBSERVATION_TOTAL_BYTES_PER_BOOT;
const SYNC_HISTORY_ROW_FETCH_LIMIT: i64 = 16_385;
const MAX_EVENT_ERROR_RESULTS: usize = 64;
const EVENT_ERROR_RESULT_FETCH_LIMIT: usize = MAX_EVENT_ERROR_RESULTS + 1;

/// Stable failures for the bounded synchronization Inspector read model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncInspectorReadError {
    /// `PostgreSQL` failed the read.
    Database,
    /// Durable rows violated the expected local schema invariants.
    InvalidStoredState,
    /// The scoped fleet exceeds the bounded Draft projection.
    ResourceLimit,
}

impl Display for SyncInspectorReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Database => "synchronization Inspector database read failed",
            Self::InvalidStoredState => "synchronization Inspector stored state is invalid",
            Self::ResourceLimit => {
                "synchronization Inspector read exceeded its bounded result limit"
            }
        })
    }
}

impl Error for SyncInspectorReadError {}

impl From<tokio_postgres::Error> for SyncInspectorReadError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

/// Optional active manifest facts joined to one robot without decoding its wire.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncManifestSnapshot {
    pub manifest_version: String,
    pub activation_generation: u64,
    pub registered_at: DateTime<Utc>,
    pub integrity_verified: bool,
}

/// Durable Event result counts for one robot boot.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncEventResultCounts {
    pub accepted: u64,
    pub duplicate: u64,
    pub rejected: u64,
    pub quarantined: u64,
}

/// Status of one rejected or quarantined Event result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncEventErrorStatus {
    Rejected,
    Quarantined,
}

impl SyncEventErrorStatus {
    /// Returns the stable public-contract code for this status.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Rejected => "REJECTED",
            Self::Quarantined => "QUARANTINED",
        }
    }

    /// Returns the stable presentation ordering for status groups.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Rejected => 0,
            Self::Quarantined => 1,
        }
    }
}

/// One bounded reason-code group from the latest Event results.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncEventErrorGroup {
    pub status: SyncEventErrorStatus,
    pub reason_code: EventAppendReason,
    pub recent_occurrence_count: u64,
    pub latest_result_persisted_at: DateTime<Utc>,
}

/// Latest bounded rejected/quarantined Event-result reasons for one exact boot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncEventErrorDrilldown {
    pub robot_id: Uuid,
    pub robot_boot_id: Uuid,
    pub included_error_count: u64,
    pub more_errors_available: bool,
    pub groups: Vec<SyncEventErrorGroup>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SyncEventErrorRow {
    message_id: Vec<u8>,
    input_index: i16,
    persisted_at: DateTime<Utc>,
    status: SyncEventErrorStatus,
    reason_code: EventAppendReason,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ProjectedEventErrors {
    included_error_count: u64,
    more_errors_available: bool,
    groups: Vec<SyncEventErrorGroup>,
}

/// Durable Hub-side Evidence transfer lifecycle counts for one robot boot.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncEvidenceCounts {
    pub tickets: u64,
    pub upload_observations: u64,
    pub durability_receipts: u64,
    pub tickets_without_upload_observation: u64,
    pub uploads_without_durability_receipt: u64,
}

/// The persisted lifecycle fact that establishes a connectivity label.
///
/// A heartbeat is an observation at its source time. A Goodbye is an explicit
/// close fact. No elapsed-time or transport-disconnect fact is represented by
/// this enum.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SyncLifecycleKind {
    Heartbeat,
    Goodbye,
}

impl SyncLifecycleKind {
    /// Stable response code for this lifecycle fact.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Heartbeat => "HEARTBEAT",
            Self::Goodbye => "GOODBYE",
        }
    }

    /// Stable selection ordering when equal producer revisions are observed.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Heartbeat => 0,
            Self::Goodbye => 1,
        }
    }
}

/// Hub-recorded transport and authentication provenance for one observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncTransportProvenance {
    pub profile: String,
    pub authentication: String,
}

/// Exact raw queue facts reported by the Edge. `Some(0)` is an observed empty
/// queue and is intentionally distinct from `None` (not reported).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncQueueObservation {
    pub item_count: Option<u64>,
    pub byte_count: Option<u64>,
    pub status: String,
}

/// Exact raw free-disk fact reported by the Edge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncDiskObservation {
    pub free_bytes: Option<u64>,
    pub status: String,
}

/// One reducer-owned degraded-mode reason, copied without Hub thresholds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncDegradedReason {
    pub code: String,
    pub minimum_mode: String,
    pub guidance: String,
    pub recovery_condition: String,
}

/// Reducer-owned operational envelope. The Hub does not evaluate it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncOperationalEnvelope {
    pub durable_capture: String,
    pub memory_reads: String,
    pub verification: String,
    pub protected_actions: String,
}

/// Exact Edge degraded-mode snapshot carried by a heartbeat.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncDegradedObservation {
    pub mode: String,
    pub generation: u64,
    pub reasons: Vec<SyncDegradedReason>,
    pub envelope: SyncOperationalEnvelope,
}

/// One source-labeled artifact assertion. It is not activation or Authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncArtifactAssertion {
    pub artifact_name: String,
    pub version: String,
    pub content_hash: [u8; 32],
    pub status: String,
    pub source: String,
}

/// Exact runtime facts from one accepted Edge heartbeat.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncHeartbeatObservation {
    pub observation_id: Uuid,
    pub producer_revision: u64,
    pub robot_boot_id: Uuid,
    pub session_id: Uuid,
    pub session_epoch: u64,
    pub observed_at: DateTime<Utc>,
    pub recorded_at: DateTime<Utc>,
    pub transport: SyncTransportProvenance,
    pub observation_provenance: String,
    pub event_queue: SyncQueueObservation,
    pub evidence_queue: SyncQueueObservation,
    pub disk: SyncDiskObservation,
    pub degraded: SyncDegradedObservation,
    pub artifacts: Vec<SyncArtifactAssertion>,
}

/// One append-only lifecycle row and, when available, its source heartbeat.
///
/// A Goodbye may legitimately carry the preceding heartbeat's runtime facts;
/// the two IDs and timestamps remain separate so a close is never disguised
/// as a fresh runtime observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncRuntimeObservationSnapshot {
    pub robot_id: Uuid,
    pub lifecycle_observation_id: Uuid,
    pub lifecycle_producer_revision: u64,
    pub lifecycle_kind: SyncLifecycleKind,
    pub lifecycle_observed_at: DateTime<Utc>,
    pub lifecycle_recorded_at: DateTime<Utc>,
    pub robot_boot_id: Uuid,
    pub session_id: Uuid,
    pub session_epoch: u64,
    pub lifecycle_transport: SyncTransportProvenance,
    pub lifecycle_provenance: String,
    pub heartbeat: Option<SyncHeartbeatObservation>,
}

/// One retained runtime row that could not be projected for its exact boot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncRuntimeObservationFailure {
    pub robot_id: Uuid,
    pub robot_boot_id: Uuid,
    pub error: SyncInspectorReadError,
}

/// Bounded runtime facts plus per-boot source gaps from one Inspector read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncRuntimeObservationRead {
    pub observations: Vec<SyncRuntimeObservationSnapshot>,
    pub failures: Vec<SyncRuntimeObservationFailure>,
}

/// One current Hub synchronization head and its bounded aggregate history.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobotBootSyncSnapshot {
    pub robot_boot_id: Uuid,
    pub active_session_id: Uuid,
    pub active_session_epoch: u64,
    pub session_count: u64,
    pub selected_protocol_version: String,
    pub active_session_opened_at: DateTime<Utc>,
    /// Exact head mutation time; never a heartbeat or last-seen claim.
    pub head_updated_at: DateTime<Utc>,
    pub cursor_receipt_id: Uuid,
    pub resolved_through_source_sequence: Option<u64>,
    pub durable_watermark: Option<u64>,
    pub event_batch_operation_count: u64,
    pub event_results: SyncEventResultCounts,
    pub latest_result_persisted_at: Option<DateTime<Utc>>,
    pub evidence: SyncEvidenceCounts,
    pub latest_ticket_issued_at: Option<DateTime<Utc>>,
    pub latest_upload_verified_at: Option<DateTime<Utc>>,
    pub latest_durability_persisted_at: Option<DateTime<Utc>>,
    /// Selected persisted lifecycle/runtime facts for this exact boot.
    pub runtime_observation: Option<SyncRuntimeObservationSnapshot>,
}

impl RobotBootSyncSnapshot {
    /// Whether the stored watermark is beyond the stored contiguous prefix.
    #[must_use]
    pub const fn durable_beyond_contiguous_prefix(&self) -> bool {
        match (
            self.resolved_through_source_sequence,
            self.durable_watermark,
        ) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(resolved), Some(watermark)) => watermark > resolved,
        }
    }
}

/// One scoped robot, including manifest-only and sync-only fleet members.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobotSyncSnapshot {
    pub robot_id: Uuid,
    pub active_manifest: Option<SyncManifestSnapshot>,
    pub boots: Vec<RobotBootSyncSnapshot>,
}

impl RobotSyncSnapshot {
    /// Returns a robot-level runtime fact only when exactly one current boot
    /// has one. Session epochs are scoped to a boot, so this method never
    /// compares epochs across boot IDs or invents a current-boot pointer.
    #[must_use]
    pub fn sole_runtime_observation(&self) -> Option<&SyncRuntimeObservationSnapshot> {
        if self.boots.len() != 1 {
            return None;
        }
        self.boots[0].runtime_observation.as_ref()
    }
}

/// Merges the append-only runtime source into the already bounded sync read.
///
/// The SQL reader owns RLS and repeatable-read setup; this adapter owns only
/// source validation, deterministic latest-fact selection, and attachment to
/// exact visible boots. It is deliberately public so the writer/Postgres
/// slice can decode `body_wire` and pass redacted facts without coupling the
/// Inspector API to the runtime-observation table.
///
/// # Errors
///
/// Returns [`SyncInspectorReadError::ResourceLimit`] when the source exceeds
/// the complete-response observation bound. Invalid or conflicting facts for
/// an exact visible boot become a runtime source gap; a fact without an exact
/// visible boot remains a complete-read error.
pub fn merge_runtime_observations(
    snapshots: &mut [RobotSyncSnapshot],
    observations: impl IntoIterator<Item = SyncRuntimeObservationSnapshot>,
) -> Result<(), SyncInspectorReadError> {
    merge_runtime_observation_read(
        snapshots,
        SyncRuntimeObservationRead {
            observations: observations.into_iter().collect(),
            failures: Vec::new(),
        },
    )
}

/// Merges valid retained facts while quarantining invalid rows by exact boot.
///
/// # Errors
///
/// Returns a resource-limit error for an oversized observation set and an
/// invalid-state error when a retained fact cannot be bound to one visible
/// robot boot.
pub fn merge_runtime_observation_read(
    snapshots: &mut [RobotSyncSnapshot],
    read: SyncRuntimeObservationRead,
) -> Result<(), SyncInspectorReadError> {
    let observations = read.observations;
    if u64::try_from(observations.len()).map_err(|_| SyncInspectorReadError::ResourceLimit)?
        > MAX_RUNTIME_OBSERVATIONS
    {
        return Err(SyncInspectorReadError::ResourceLimit);
    }

    let active_sessions = snapshots
        .iter()
        .flat_map(|snapshot| {
            snapshot.boots.iter().map(|boot| {
                (
                    (snapshot.robot_id, boot.robot_boot_id),
                    (boot.active_session_id, boot.active_session_epoch),
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    let mut invalid_boots = BTreeMap::<(Uuid, Uuid), SyncInspectorReadError>::new();
    for failure in read.failures {
        let key = (failure.robot_id, failure.robot_boot_id);
        if !active_sessions.contains_key(&key) {
            return Err(failure.error);
        }
        invalid_boots.insert(key, failure.error);
    }
    let mut selected = BTreeMap::<(Uuid, Uuid), SyncRuntimeObservationSnapshot>::new();
    for observation in observations {
        let key = (observation.robot_id, observation.robot_boot_id);
        if invalid_boots.contains_key(&key) {
            continue;
        }
        if let Err(error) = validate_runtime_observation(&observation) {
            invalid_boots.insert(key, error);
            selected.remove(&key);
            continue;
        }
        let Some((active_session_id, active_session_epoch)) = active_sessions.get(&key) else {
            return Err(SyncInspectorReadError::InvalidStoredState);
        };
        // A retained observation from an older session is history, not a
        // current connectivity fact. In particular, it must not make a new
        // active session look ONLINE or OFFLINE before its first observation.
        if observation.session_id != *active_session_id
            || observation.session_epoch != *active_session_epoch
        {
            continue;
        }
        match selected.get(&key) {
            None => {
                selected.insert(key, observation);
            }
            Some(existing) => match compare_runtime_precedence(existing, &observation) {
                std::cmp::Ordering::Less => {
                    selected.insert(key, observation);
                }
                std::cmp::Ordering::Equal if existing == &observation => {}
                std::cmp::Ordering::Equal => {
                    invalid_boots.insert(key, SyncInspectorReadError::InvalidStoredState);
                    selected.remove(&key);
                }
                std::cmp::Ordering::Greater => {}
            },
        }
    }

    for snapshot in snapshots {
        for boot in &mut snapshot.boots {
            let key = (snapshot.robot_id, boot.robot_boot_id);
            boot.runtime_observation = if invalid_boots.contains_key(&key) {
                None
            } else {
                selected.remove(&key)
            };
        }
    }
    if selected.is_empty() {
        Ok(())
    } else {
        // A visible runtime fact without its exact visible Hub boot cannot be
        // represented honestly, so do not silently drop it.
        Err(SyncInspectorReadError::InvalidStoredState)
    }
}

fn compare_runtime_precedence(
    left: &SyncRuntimeObservationSnapshot,
    right: &SyncRuntimeObservationSnapshot,
) -> std::cmp::Ordering {
    left.session_epoch.cmp(&right.session_epoch).then_with(|| {
        left.lifecycle_producer_revision
            .cmp(&right.lifecycle_producer_revision)
    })
}

fn validate_runtime_observation(
    observation: &SyncRuntimeObservationSnapshot,
) -> Result<(), SyncInspectorReadError> {
    checked_uuid(observation.robot_id)?;
    checked_uuid(observation.lifecycle_observation_id)?;
    checked_uuid(observation.robot_boot_id)?;
    checked_uuid(observation.session_id)?;
    validate_transport(&observation.lifecycle_transport)?;
    nonempty_bounded(&observation.lifecycle_provenance)?;
    if observation.lifecycle_kind == SyncLifecycleKind::Heartbeat && observation.heartbeat.is_none()
    {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    if let Some(heartbeat) = &observation.heartbeat {
        checked_uuid(heartbeat.observation_id)?;
        checked_uuid(heartbeat.robot_boot_id)?;
        checked_uuid(heartbeat.session_id)?;
        if heartbeat.robot_boot_id != observation.robot_boot_id
            || heartbeat.session_id != observation.session_id
            || heartbeat.session_epoch != observation.session_epoch
        {
            return Err(SyncInspectorReadError::InvalidStoredState);
        }
        match observation.lifecycle_kind {
            SyncLifecycleKind::Heartbeat => {
                if heartbeat.observation_id != observation.lifecycle_observation_id
                    || heartbeat.producer_revision != observation.lifecycle_producer_revision
                    || heartbeat.observed_at != observation.lifecycle_observed_at
                    || heartbeat.recorded_at != observation.lifecycle_recorded_at
                {
                    return Err(SyncInspectorReadError::InvalidStoredState);
                }
            }
            SyncLifecycleKind::Goodbye => {
                if heartbeat.observation_id == observation.lifecycle_observation_id
                    || heartbeat.producer_revision >= observation.lifecycle_producer_revision
                    || heartbeat.recorded_at > observation.lifecycle_recorded_at
                {
                    return Err(SyncInspectorReadError::InvalidStoredState);
                }
            }
        }
        validate_transport(&heartbeat.transport)?;
        nonempty_bounded(&heartbeat.observation_provenance)?;
        validate_queue_observation(&heartbeat.event_queue)?;
        validate_queue_observation(&heartbeat.evidence_queue)?;
        validate_disk_observation(&heartbeat.disk)?;
        validate_degraded_observation(&heartbeat.degraded)?;
        if heartbeat.artifacts.len() > 256 {
            return Err(SyncInspectorReadError::ResourceLimit);
        }
        for artifact in &heartbeat.artifacts {
            artifact_token(&artifact.artifact_name)?;
            artifact_token(&artifact.version)?;
            if artifact.status != "DECLARED_ASSERTION" || artifact.source != "DECLARED_ASSERTION" {
                return Err(SyncInspectorReadError::InvalidStoredState);
            }
        }
        if heartbeat
            .artifacts
            .windows(2)
            .any(|window| window[0].artifact_name >= window[1].artifact_name)
        {
            return Err(SyncInspectorReadError::InvalidStoredState);
        }
    }
    Ok(())
}

fn validate_transport(transport: &SyncTransportProvenance) -> Result<(), SyncInspectorReadError> {
    match (
        transport.profile.as_str(),
        transport.authentication.as_str(),
    ) {
        ("LOCAL_DEVELOPMENT_ONLY", "LOCAL_DEVELOPMENT_ONLY")
        | ("WORKLOAD_MTLS", "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED") => Ok(()),
        _ => Err(SyncInspectorReadError::InvalidStoredState),
    }
}

fn validate_queue_observation(
    observation: &SyncQueueObservation,
) -> Result<(), SyncInspectorReadError> {
    match observation.status.as_str() {
        "REPORTED" if observation.item_count.is_some() && observation.byte_count.is_some() => {
            Ok(())
        }
        "UNKNOWN" | "NOT_REPORTED"
            if observation.item_count.is_none() && observation.byte_count.is_none() =>
        {
            Ok(())
        }
        _ => Err(SyncInspectorReadError::InvalidStoredState),
    }
}

fn validate_disk_observation(
    observation: &SyncDiskObservation,
) -> Result<(), SyncInspectorReadError> {
    match observation.status.as_str() {
        "REPORTED" if observation.free_bytes.is_some() => Ok(()),
        "UNKNOWN" | "NOT_REPORTED" if observation.free_bytes.is_none() => Ok(()),
        _ => Err(SyncInspectorReadError::InvalidStoredState),
    }
}

fn validate_degraded_observation(
    observation: &SyncDegradedObservation,
) -> Result<(), SyncInspectorReadError> {
    if degraded_mode_rank(&observation.mode) == u8::MAX {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    if observation.reasons.len() > 13 {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    let mut previous_reason_rank = None;
    let mode_rank = degraded_mode_rank(&observation.mode);
    for reason in &observation.reasons {
        let reason_rank = degraded_reason_rank(&reason.code);
        let minimum_mode_rank = degraded_mode_rank(&reason.minimum_mode);
        if reason_rank == u8::MAX
            || minimum_mode_rank == u8::MAX
            || minimum_mode_rank > mode_rank
            || previous_reason_rank.is_some_and(|previous| previous >= reason_rank)
        {
            return Err(SyncInspectorReadError::InvalidStoredState);
        }
        previous_reason_rank = Some(reason_rank);
        bounded_runtime_text(&reason.guidance)?;
        bounded_runtime_text(&reason.recovery_condition)?;
    }
    if !matches!(
        observation.envelope.durable_capture.as_str(),
        "NO_ADDITIONAL_RESTRICTION" | "METADATA_ONLY" | "REFUSE_NEW_CANONICAL_WRITES"
    ) || !matches!(
        observation.envelope.memory_reads.as_str(),
        "NO_ADDITIONAL_RESTRICTION" | "REFUSE_MEMORY_DEPENDENT"
    ) || !matches!(
        observation.envelope.verification.as_str(),
        "NOT_CONFIGURED"
            | "NO_ADDITIONAL_RESTRICTION"
            | "REQUIRED"
            | "UNAVAILABLE"
            | "REFUSE_MEMORY_DEPENDENT"
    ) || !matches!(
        observation.envelope.protected_actions.as_str(),
        "NOT_CONFIGURED"
            | "NO_ADDITIONAL_RESTRICTION"
            | "OFFLINE_CAPABLE_ONLY"
            | "INDEPENDENT_VERIFICATION_REQUIRED"
            | "ABSTAIN_OR_DENY"
            | "REFUSE_MEMORY_DEPENDENT"
    ) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn nonempty_bounded(value: &str) -> Result<(), SyncInspectorReadError> {
    if value.is_empty() || value.trim() != value || value.len() > 256 {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn bounded_runtime_text(value: &str) -> Result<(), SyncInspectorReadError> {
    if is_canonical_runtime_text(value) {
        Ok(())
    } else {
        Err(SyncInspectorReadError::InvalidStoredState)
    }
}

fn artifact_token(value: &str) -> Result<(), SyncInspectorReadError> {
    if value.is_empty()
        || value.len() > 256
        || !value.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

/// Lists a bounded, deterministic synchronization projection in one scoped transaction.
///
/// The caller owns transaction isolation, read-only mode, and RLS context setup.
///
/// # Errors
///
/// Returns [`SyncInspectorReadError`] for database, resource, or stored-state failures.
pub async fn list_sync_inspector_snapshots_in_scoped_transaction(
    transaction: &Transaction<'_>,
) -> Result<Vec<RobotSyncSnapshot>, SyncInspectorReadError> {
    let bounds = transaction
        .query_one(SYNC_INDEX_BOUNDS_QUERY, &[&SYNC_HISTORY_ROW_FETCH_LIMIT])
        .await?;
    let history_counts = [
        exact_u64(bounds.get(2))?,
        exact_u64(bounds.get(3))?,
        exact_u64(bounds.get(4))?,
        exact_u64(bounds.get(5))?,
        exact_u64(bounds.get(6))?,
        exact_u64(bounds.get(7))?,
    ];
    if exact_u64(bounds.get(0))? > MAX_FLEET_ROBOTS
        || exact_u64(bounds.get(1))? > MAX_SYNC_HEADS
        || !sync_history_within_bounds(history_counts)
    {
        return Err(SyncInspectorReadError::ResourceLimit);
    }

    let rows = transaction.query(SYNC_INDEX_QUERY, &[]).await?;
    if rows.len() > MAX_RESULT_ROWS {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    snapshots_from_rows(&rows)
}

/// Reads, decodes, and validates the bounded append-only runtime source for
/// the same repeatable-read/RLS scope as the sync index.
///
/// The query is bounded before body decoding. A Goodbye is projected with the
/// latest preceding heartbeat in its same `(session_id, session_epoch)` only;
/// it never borrows runtime facts from another session.
///
/// # Errors
///
/// Returns [`SyncInspectorReadError::ResourceLimit`] when the bounded query
/// reaches the complete-response cap, or
/// [`SyncInspectorReadError::InvalidStoredState`] when a stored body or its
/// relational facts cannot be decoded and validated.
pub async fn list_sync_runtime_observations_in_scoped_transaction(
    transaction: &Transaction<'_>,
) -> Result<Vec<SyncRuntimeObservationSnapshot>, SyncInspectorReadError> {
    let read = list_sync_runtime_observation_read_in_scoped_transaction(transaction).await?;
    if read.failures.is_empty() {
        Ok(read.observations)
    } else {
        Err(SyncInspectorReadError::InvalidStoredState)
    }
}

/// Reads bounded runtime facts and retains malformed-row identity as a boot
/// source gap so one bad boot cannot abort unrelated valid fleet rows.
///
/// # Errors
///
/// Returns database and resource-limit failures directly, and invalid stored
/// state when a row identity or the retained lifecycle cannot be decoded
/// safely.
pub async fn list_sync_runtime_observation_read_in_scoped_transaction(
    transaction: &Transaction<'_>,
) -> Result<SyncRuntimeObservationRead, SyncInspectorReadError> {
    let bounds = transaction
        .query_one(
            SYNC_RUNTIME_OBSERVATION_BOUNDS_QUERY,
            &[&SYNC_HISTORY_ROW_FETCH_LIMIT],
        )
        .await?;
    let observation_count = exact_u64(bounds.get(0))?;
    let observation_bytes = exact_u64(bounds.get(1))?;
    if observation_count > MAX_RUNTIME_OBSERVATIONS
        || observation_bytes > MAX_RUNTIME_OBSERVATION_BYTES
    {
        return Err(SyncInspectorReadError::ResourceLimit);
    }

    let rows = transaction
        .query(
            SYNC_RUNTIME_OBSERVATION_QUERY,
            &[&SYNC_HISTORY_ROW_FETCH_LIMIT],
        )
        .await?;
    if rows.len() > usize::try_from(MAX_RUNTIME_OBSERVATIONS).unwrap_or(usize::MAX) {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    let mut decoded = Vec::with_capacity(rows.len());
    let mut failures = Vec::new();
    for row in &rows {
        let key = (
            checked_uuid(row.get("robot_id"))?,
            checked_uuid(row.get("robot_boot_id"))?,
        );
        match decode_runtime_observation_row(row) {
            Ok(value) => decoded.push(value),
            Err(error) => failures.push(SyncRuntimeObservationFailure {
                robot_id: key.0,
                robot_boot_id: key.1,
                error,
            }),
        }
    }
    Ok(SyncRuntimeObservationRead {
        observations: decoded_runtime_snapshots(&decoded)?,
        failures,
    })
}

const SYNC_RUNTIME_OBSERVATION_BOUNDS_QUERY: &str = "WITH heads AS MATERIALIZED (
        SELECT DISTINCT head.tenant_id, head.site_id, head.robot_id,
               head.robot_boot_id, head.active_session_id,
               head.active_session_epoch
          FROM engram.hub_sync_heads AS head
         WHERE head.tenant_id = engram.current_tenant_id()
           AND head.site_id = engram.current_site_id()
           AND (
               head.purpose_scope[1] = engram.current_purpose()
               OR (engram.current_purpose() <> '*'
                   AND head.purpose_scope[1] = '*')
           )
     ), candidates AS MATERIALIZED (
         SELECT octet_length(observation.canonical_observation_bytes) AS body_bytes
           FROM engram.hub_sync_runtime_observations AS observation
           JOIN heads AS head
             ON head.tenant_id = observation.tenant_id
            AND head.site_id = observation.site_id
            AND head.robot_id = observation.robot_id
            AND head.robot_boot_id = observation.robot_boot_id
            AND head.active_session_id = observation.session_id
            AND head.active_session_epoch = observation.session_epoch
          WHERE observation.tenant_id = engram.current_tenant_id()
            AND observation.site_id = engram.current_site_id()
            AND observation.purpose_scope[1] IN (engram.current_purpose(), '*')
          ORDER BY observation.robot_id,
                   observation.robot_boot_id,
                   observation.session_epoch DESC,
                   observation.producer_revision DESC,
                   observation.server_observation_id DESC
          LIMIT $1
     )
     SELECT count(*)::text,
            COALESCE(sum(candidates.body_bytes), 0)::text
       FROM candidates";

const SYNC_RUNTIME_OBSERVATION_QUERY: &str = "WITH heads AS MATERIALIZED (
        SELECT DISTINCT head.tenant_id, head.site_id, head.robot_id,
               head.robot_boot_id, head.active_session_id,
               head.active_session_epoch
          FROM engram.hub_sync_heads AS head
         WHERE head.tenant_id = engram.current_tenant_id()
           AND head.site_id = engram.current_site_id()
           AND (
               head.purpose_scope[1] = engram.current_purpose()
               OR (engram.current_purpose() <> '*'
                   AND head.purpose_scope[1] = '*')
           )
     )
     SELECT observation.tenant_id,
            observation.site_id,
            observation.server_observation_id,
            observation.message_id,
            observation.operation_digest,
            observation.robot_id,
            observation.robot_boot_id,
            observation.session_id,
            observation.session_epoch::text,
            observation.producer_revision::text,
            observation.observation_kind,
            observation.transport_profile,
            observation.observed_at_seconds,
            observation.observed_at_nanos,
            observation.last_local_source_sequence::text,
            observation.last_acknowledged_source_sequence::text,
            observation.cursor_token,
            observation.cursor_receipt_id,
            observation.cursor_tenant_id,
            observation.cursor_site_id,
            observation.cursor_robot_id,
            observation.cursor_robot_boot_id,
            observation.cursor_resolved_through_source_sequence::text,
            observation.canonical_observation_bytes,
            observation.recorded_at
       FROM engram.hub_sync_runtime_observations AS observation
       JOIN heads AS head
         ON head.tenant_id = observation.tenant_id
        AND head.site_id = observation.site_id
        AND head.robot_id = observation.robot_id
        AND head.robot_boot_id = observation.robot_boot_id
        AND head.active_session_id = observation.session_id
        AND head.active_session_epoch = observation.session_epoch
      WHERE observation.tenant_id = engram.current_tenant_id()
        AND observation.site_id = engram.current_site_id()
        AND observation.purpose_scope[1] IN (engram.current_purpose(), '*')
      ORDER BY observation.robot_id,
               observation.robot_boot_id,
               observation.session_epoch DESC,
               observation.producer_revision DESC,
               observation.server_observation_id DESC
      LIMIT $1";

#[derive(Clone, Debug)]
struct DecodedRuntimeObservationRow {
    robot_id: Uuid,
    robot_boot_id: Uuid,
    session_id: Uuid,
    session_epoch: u64,
    lifecycle_observation_id: Uuid,
    lifecycle_kind: SyncLifecycleKind,
    lifecycle_producer_revision: u64,
    lifecycle_observed_at: DateTime<Utc>,
    lifecycle_recorded_at: DateTime<Utc>,
    lifecycle_transport: SyncTransportProvenance,
    heartbeat: Option<SyncHeartbeatObservation>,
}

fn decoded_runtime_snapshots(
    rows: &[DecodedRuntimeObservationRow],
) -> Result<Vec<SyncRuntimeObservationSnapshot>, SyncInspectorReadError> {
    rows.iter()
        .map(|row| {
            let heartbeat = match row.lifecycle_kind {
                SyncLifecycleKind::Heartbeat => row.heartbeat.clone(),
                SyncLifecycleKind::Goodbye => rows
                    .iter()
                    .filter(|candidate| {
                        candidate.lifecycle_kind == SyncLifecycleKind::Heartbeat
                            && candidate.robot_id == row.robot_id
                            && candidate.robot_boot_id == row.robot_boot_id
                            && candidate.session_id == row.session_id
                            && candidate.session_epoch == row.session_epoch
                            && candidate.lifecycle_producer_revision
                                < row.lifecycle_producer_revision
                    })
                    .max_by_key(|candidate| candidate.lifecycle_producer_revision)
                    .and_then(|candidate| candidate.heartbeat.clone()),
            };
            Ok(SyncRuntimeObservationSnapshot {
                robot_id: row.robot_id,
                lifecycle_observation_id: row.lifecycle_observation_id,
                lifecycle_producer_revision: row.lifecycle_producer_revision,
                lifecycle_kind: row.lifecycle_kind,
                lifecycle_observed_at: row.lifecycle_observed_at,
                lifecycle_recorded_at: row.lifecycle_recorded_at,
                robot_boot_id: row.robot_boot_id,
                session_id: row.session_id,
                session_epoch: row.session_epoch,
                lifecycle_transport: row.lifecycle_transport.clone(),
                lifecycle_provenance: match row.lifecycle_kind {
                    SyncLifecycleKind::Heartbeat => "PERSISTED_CANONICAL_HEARTBEAT".to_owned(),
                    SyncLifecycleKind::Goodbye => "PERSISTED_CANONICAL_GOODBYE".to_owned(),
                },
                heartbeat,
            })
        })
        .collect()
}

fn decode_runtime_observation_row(
    row: &Row,
) -> Result<DecodedRuntimeObservationRow, SyncInspectorReadError> {
    let tenant_id = checked_uuid(row.get("tenant_id"))?;
    let site_id = checked_uuid(row.get("site_id"))?;
    let robot_id = checked_uuid(row.get("robot_id"))?;
    let robot_boot_id = checked_uuid(row.get("robot_boot_id"))?;
    let trusted_scope = TrustedSyncScope::try_new(tenant_id, site_id, robot_id, robot_boot_id)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let stored = runtime_observation_from_row(row, OperationApplication::Replayed)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    validate_stored_runtime_observation(&trusted_scope, &stored)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let session_id = stored.applied_lease.session_id;
    let session_epoch = stored.applied_lease.session_epoch;
    let producer_revision = stored.producer_revision;
    let lifecycle_observation_id = stored.server_observation_id;
    let lifecycle_kind = match stored.kind {
        RuntimeObservationKind::Heartbeat => SyncLifecycleKind::Heartbeat,
        RuntimeObservationKind::Goodbye => SyncLifecycleKind::Goodbye,
    };
    let lifecycle_transport = transport_from_stored_profile(row.get("transport_profile"))?;
    let seconds = stored.observed_at_seconds;
    let nanos = stored.observed_at_nanos;
    let lifecycle_observed_at = DateTime::<Utc>::from_timestamp(
        seconds,
        u32::try_from(nanos).map_err(|_| SyncInspectorReadError::InvalidStoredState)?,
    )
    .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    let lifecycle_recorded_at = stored.recorded_at;
    let canonical_body = stored.canonical_observation_bytes.clone();
    if canonical_body.is_empty() || canonical_body.len() > 1024 * 1024 {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    let heartbeat = match lifecycle_kind {
        SyncLifecycleKind::Heartbeat => Some(decode_heartbeat_observation(
            &canonical_body,
            lifecycle_observation_id,
            producer_revision,
            robot_boot_id,
            session_id,
            session_epoch,
            lifecycle_observed_at,
            lifecycle_recorded_at,
            &lifecycle_transport,
        )?),
        SyncLifecycleKind::Goodbye => {
            decode_goodbye_observation(&canonical_body, producer_revision, lifecycle_observed_at)?;
            None
        }
    };
    Ok(DecodedRuntimeObservationRow {
        robot_id,
        robot_boot_id,
        session_id,
        session_epoch,
        lifecycle_observation_id,
        lifecycle_kind,
        lifecycle_producer_revision: producer_revision,
        lifecycle_observed_at,
        lifecycle_recorded_at,
        lifecycle_transport,
        heartbeat,
    })
}

fn transport_from_stored_profile(
    profile: String,
) -> Result<SyncTransportProvenance, SyncInspectorReadError> {
    let authentication = match profile.as_str() {
        "LOCAL_DEVELOPMENT_ONLY" => "LOCAL_DEVELOPMENT_ONLY",
        "WORKLOAD_MTLS" => "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
        _ => return Err(SyncInspectorReadError::InvalidStoredState),
    };
    Ok(SyncTransportProvenance {
        profile,
        authentication: authentication.to_owned(),
    })
}

#[allow(
    clippy::too_many_arguments,
    reason = "the decoder binds each persisted lifecycle column to the canonical heartbeat body"
)]
fn decode_heartbeat_observation(
    canonical_body: &[u8],
    observation_id: Uuid,
    producer_revision: u64,
    robot_boot_id: Uuid,
    session_id: Uuid,
    session_epoch: u64,
    stored_observed_at: DateTime<Utc>,
    recorded_at: DateTime<Utc>,
    transport: &SyncTransportProvenance,
) -> Result<SyncHeartbeatObservation, SyncInspectorReadError> {
    let body = SyncHeartbeat::decode(canonical_body)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    if body.encode_to_vec() != canonical_body
        || body.producer_revision != producer_revision
        || body
            .sent_at
            .as_ref()
            .map(timestamp_from_proto)
            .transpose()?
            != Some(stored_observed_at)
    {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    let source_time = body
        .sent_at
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    let runtime = body
        .runtime_observation
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    Ok(SyncHeartbeatObservation {
        observation_id,
        producer_revision,
        robot_boot_id,
        session_id,
        session_epoch,
        observed_at: timestamp_from_proto(&source_time)?,
        recorded_at,
        transport: transport.clone(),
        observation_provenance: "EDGE_HEARTBEAT_RUNTIME_SNAPSHOT".to_owned(),
        event_queue: queue_from_proto(runtime.event_backlog)?,
        evidence_queue: queue_from_proto(runtime.evidence_backlog)?,
        disk: disk_from_proto(runtime.disk)?,
        degraded: degraded_from_proto(runtime.degraded)?,
        artifacts: artifacts_from_proto(runtime.declared_artifacts)?,
    })
}

fn decode_goodbye_observation(
    canonical_body: &[u8],
    producer_revision: u64,
    stored_observed_at: DateTime<Utc>,
) -> Result<(), SyncInspectorReadError> {
    let body = SyncGoodbye::decode(canonical_body)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    if body.encode_to_vec() != canonical_body
        || !body.clean_shutdown
        || bounded_runtime_text(&body.safe_reason).is_err()
        || body.producer_revision != producer_revision
        || body
            .observed_at
            .as_ref()
            .map(timestamp_from_proto)
            .transpose()?
            != Some(stored_observed_at)
    {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn timestamp_from_proto(
    timestamp: &prost_types::Timestamp,
) -> Result<DateTime<Utc>, SyncInspectorReadError> {
    DateTime::<Utc>::from_timestamp(
        timestamp.seconds,
        u32::try_from(timestamp.nanos).map_err(|_| SyncInspectorReadError::InvalidStoredState)?,
    )
    .ok_or(SyncInspectorReadError::InvalidStoredState)
}

fn queue_from_proto(
    queue: Option<engram_core::proto::EdgeRuntimeBacklog>,
) -> Result<SyncQueueObservation, SyncInspectorReadError> {
    let queue = queue.ok_or(SyncInspectorReadError::InvalidStoredState)?;
    let status = observation_status(queue.status)?;
    let reported = status == "REPORTED";
    if !reported && (queue.unresolved_count != 0 || queue.unresolved_bytes != 0) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(SyncQueueObservation {
        item_count: reported.then_some(queue.unresolved_count),
        byte_count: reported.then_some(queue.unresolved_bytes),
        status,
    })
}

fn disk_from_proto(
    disk: Option<engram_core::proto::EdgeRuntimeDisk>,
) -> Result<SyncDiskObservation, SyncInspectorReadError> {
    let disk = disk.ok_or(SyncInspectorReadError::InvalidStoredState)?;
    let status = observation_status(disk.status)?;
    let reported = status == "REPORTED";
    if (reported && disk.available_disk_bytes.is_none())
        || (!reported && disk.available_disk_bytes.is_some())
    {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(SyncDiskObservation {
        free_bytes: disk.available_disk_bytes,
        status,
    })
}

fn observation_status(value: i32) -> Result<String, SyncInspectorReadError> {
    match EdgeRuntimeObservationStatus::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?
    {
        EdgeRuntimeObservationStatus::Reported => Ok("REPORTED".to_owned()),
        EdgeRuntimeObservationStatus::Unknown => Ok("UNKNOWN".to_owned()),
        EdgeRuntimeObservationStatus::NotReported => Ok("NOT_REPORTED".to_owned()),
        EdgeRuntimeObservationStatus::Unspecified => {
            Err(SyncInspectorReadError::InvalidStoredState)
        }
    }
}

fn degraded_from_proto(
    degraded: Option<engram_core::proto::EdgeRuntimeDegradedSnapshot>,
) -> Result<SyncDegradedObservation, SyncInspectorReadError> {
    let degraded = degraded.ok_or(SyncInspectorReadError::InvalidStoredState)?;
    let mode = degraded_mode_code(degraded.mode)?;
    let envelope = degraded
        .envelope
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    let reasons = degraded
        .reasons
        .into_iter()
        .map(|reason| {
            let code = degraded_reason_code(reason.code)?;
            let minimum_mode = degraded_mode_code(reason.minimum_mode)?;
            bounded_runtime_text(&reason.guidance)?;
            bounded_runtime_text(&reason.recovery_condition)?;
            Ok::<SyncDegradedReason, SyncInspectorReadError>(SyncDegradedReason {
                code,
                minimum_mode,
                guidance: reason.guidance,
                recovery_condition: reason.recovery_condition,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if reasons.windows(2).any(|window| {
        window[0].code == window[1].code
            || degraded_reason_rank(&window[0].code) >= degraded_reason_rank(&window[1].code)
    }) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    let mode_rank = degraded_mode_rank(&mode);
    if reasons
        .iter()
        .any(|reason| degraded_mode_rank(&reason.minimum_mode) > mode_rank)
    {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(SyncDegradedObservation {
        mode,
        generation: degraded.generation,
        reasons,
        envelope: SyncOperationalEnvelope {
            durable_capture: durable_capture_code(envelope.durable_capture)?,
            memory_reads: memory_reads_code(envelope.memory_reads)?,
            verification: verification_code(envelope.verification)?,
            protected_actions: protected_actions_code(envelope.protected_actions)?,
        },
    })
}

fn degraded_mode_rank(value: &str) -> u8 {
    match value {
        "NORMAL" => 0,
        "OFFLINE_READY" => 1,
        "VERIFY_ONLY" => 2,
        "ABSTAIN_PROTECTED" => 3,
        "SAFE_STOP_MEMORY" => 4,
        _ => u8::MAX,
    }
}

fn degraded_reason_rank(value: &str) -> u8 {
    match value {
        "HUB_DISCONNECTED" => 0,
        "POLICY_MISSING" => 1,
        "POLICY_STALE" => 2,
        "AUTHORITY_MISSING" => 3,
        "AUTHORITY_STALE" => 4,
        "REQUIRED_MODEL_UNAVAILABLE" => 5,
        "CALIBRATION_STALE" => 6,
        "EVIDENCE_UNAVAILABLE" => 7,
        "CLOCK_UNCERTAIN" => 8,
        "STORAGE_CONSTRAINED" => 9,
        "STORAGE_CRITICAL" => 10,
        "SENSOR_UNAVAILABLE" => 11,
        "STATE_INVARIANT_VIOLATION" => 12,
        _ => u8::MAX,
    }
}

fn degraded_mode_code(value: i32) -> Result<String, SyncInspectorReadError> {
    match EdgeRuntimeDegradedMode::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?
    {
        EdgeRuntimeDegradedMode::Normal => Ok("NORMAL".to_owned()),
        EdgeRuntimeDegradedMode::OfflineReady => Ok("OFFLINE_READY".to_owned()),
        EdgeRuntimeDegradedMode::VerifyOnly => Ok("VERIFY_ONLY".to_owned()),
        EdgeRuntimeDegradedMode::AbstainProtected => Ok("ABSTAIN_PROTECTED".to_owned()),
        EdgeRuntimeDegradedMode::SafeStopMemory => Ok("SAFE_STOP_MEMORY".to_owned()),
        EdgeRuntimeDegradedMode::Unspecified => Err(SyncInspectorReadError::InvalidStoredState),
    }
}

fn degraded_reason_code(value: i32) -> Result<String, SyncInspectorReadError> {
    let value = EdgeRuntimeDegradedReasonCode::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let code = value
        .as_str_name()
        .strip_prefix("EDGE_RUNTIME_DEGRADED_REASON_CODE_")
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    if matches!(value, EdgeRuntimeDegradedReasonCode::Unspecified) {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(code.to_owned())
    }
}

fn durable_capture_code(value: i32) -> Result<String, SyncInspectorReadError> {
    let value = EdgeRuntimeDurableCapturePosture::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let code = value
        .as_str_name()
        .strip_prefix("EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_")
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    if matches!(value, EdgeRuntimeDurableCapturePosture::Unspecified) {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(code.to_owned())
    }
}

fn memory_reads_code(value: i32) -> Result<String, SyncInspectorReadError> {
    let value = EdgeRuntimeMemoryReadPosture::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let code = value
        .as_str_name()
        .strip_prefix("EDGE_RUNTIME_MEMORY_READ_POSTURE_")
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    if matches!(value, EdgeRuntimeMemoryReadPosture::Unspecified) {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(code.to_owned())
    }
}

fn verification_code(value: i32) -> Result<String, SyncInspectorReadError> {
    let value = EdgeRuntimeVerificationPosture::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let code = value
        .as_str_name()
        .strip_prefix("EDGE_RUNTIME_VERIFICATION_POSTURE_")
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    if matches!(value, EdgeRuntimeVerificationPosture::Unspecified) {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(code.to_owned())
    }
}

fn protected_actions_code(value: i32) -> Result<String, SyncInspectorReadError> {
    let value = EdgeRuntimeProtectedActionPosture::try_from(value)
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let code = value
        .as_str_name()
        .strip_prefix("EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_")
        .ok_or(SyncInspectorReadError::InvalidStoredState)?;
    if matches!(value, EdgeRuntimeProtectedActionPosture::Unspecified) {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(code.to_owned())
    }
}

fn artifacts_from_proto(
    artifacts: Vec<engram_core::proto::EdgeRuntimeDeclaredArtifact>,
) -> Result<Vec<SyncArtifactAssertion>, SyncInspectorReadError> {
    if artifacts.len() > 256 {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    let projected = artifacts
        .into_iter()
        .map(|declared| {
            if !matches!(
                EdgeRuntimeArtifactStatus::try_from(declared.status)
                    .map_err(|_| SyncInspectorReadError::InvalidStoredState)?,
                EdgeRuntimeArtifactStatus::DeclaredAssertion
            ) {
                return Err(SyncInspectorReadError::InvalidStoredState);
            }
            let artifact: ArtifactVersion = declared
                .artifact
                .ok_or(SyncInspectorReadError::InvalidStoredState)?;
            if artifact.content_hash.len() != 32
                || artifact_token(&artifact.name).is_err()
                || artifact_token(&artifact.version).is_err()
            {
                return Err(SyncInspectorReadError::InvalidStoredState);
            }
            let content_hash = artifact
                .content_hash
                .try_into()
                .map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
            Ok(SyncArtifactAssertion {
                artifact_name: artifact.name,
                version: artifact.version,
                content_hash,
                status: "DECLARED_ASSERTION".to_owned(),
                source: "DECLARED_ASSERTION".to_owned(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if projected
        .windows(2)
        .any(|window| window[0].artifact_name >= window[1].artifact_name)
    {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(projected)
}

fn sync_history_within_bounds(history_counts: [u64; 6]) -> bool {
    history_counts
        .into_iter()
        .all(|count| count <= MAX_SYNC_HISTORY_ROWS_PER_DOMAIN)
}

/// Reads the bounded rejected/quarantined Event-result reasons for one exact, visible boot.
///
/// The caller owns capability admission, transaction isolation, and RLS context setup. A
/// missing or RLS-hidden head is deliberately indistinguishable from any other missing boot.
///
/// # Errors
///
/// Returns [`SyncInspectorReadError`] for database, resource, or stored-state failures.
pub async fn read_sync_event_errors_in_scoped_transaction(
    transaction: &Transaction<'_>,
    robot_id: Uuid,
    robot_boot_id: Uuid,
) -> Result<Option<SyncEventErrorDrilldown>, SyncInspectorReadError> {
    let robot_id = checked_uuid(robot_id)?;
    let robot_boot_id = checked_uuid(robot_boot_id)?;
    if transaction
        .query_opt(SYNC_EVENT_ERROR_BOOT_QUERY, &[&robot_id, &robot_boot_id])
        .await?
        .is_none()
    {
        return Ok(None);
    }

    let purpose = transaction
        .query_one("SELECT engram.current_purpose()", &[])
        .await?
        .get::<_, Option<String>>(0)
        .ok_or(SyncInspectorReadError::Database)?;
    let rows = transaction
        .query(
            SYNC_EVENT_ERROR_QUERY,
            &[&robot_id, &robot_boot_id, &purpose],
        )
        .await?;
    if rows.len() > EVENT_ERROR_RESULT_FETCH_LIMIT {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    let rows = rows
        .iter()
        .map(event_error_row_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    let projection = project_event_error_rows(rows)?;
    Ok(Some(SyncEventErrorDrilldown {
        robot_id,
        robot_boot_id,
        included_error_count: projection.included_error_count,
        more_errors_available: projection.more_errors_available,
        groups: projection.groups,
    }))
}

const SYNC_EVENT_ERROR_BOOT_QUERY: &str = "SELECT 1
         FROM engram.hub_sync_heads AS head
        WHERE head.tenant_id = engram.current_tenant_id()
          AND head.site_id = engram.current_site_id()
          AND head.robot_id = $1
          AND head.robot_boot_id = $2
        LIMIT 1";

pub const SYNC_EVENT_ERROR_QUERY: &str = "WITH purpose_rows AS (
        (SELECT result.message_id,
                result.input_index,
                result.persisted_at,
                result.result_status,
                result.reason_code
           FROM engram.hub_sync_event_results AS result
          WHERE result.tenant_id = engram.current_tenant_id()
            AND result.site_id = engram.current_site_id()
            AND result.purpose_scope[1] = $3::text
            AND result.robot_id = $1
            AND result.robot_boot_id = $2
            AND result.result_status IN ('REJECTED', 'QUARANTINED')
          ORDER BY result.persisted_at DESC,
                   result.message_id DESC,
                   result.input_index DESC
          LIMIT 65)
        UNION ALL
        (SELECT result.message_id,
                result.input_index,
                result.persisted_at,
                result.result_status,
                result.reason_code
           FROM engram.hub_sync_event_results AS result
          WHERE result.tenant_id = engram.current_tenant_id()
            AND result.site_id = engram.current_site_id()
            AND $3::text <> '*'
            AND result.purpose_scope[1] = '*'
            AND result.robot_id = $1
            AND result.robot_boot_id = $2
            AND result.result_status IN ('REJECTED', 'QUARANTINED')
          ORDER BY result.persisted_at DESC,
                   result.message_id DESC,
                   result.input_index DESC
          LIMIT 65)
     )
      SELECT message_id, input_index, persisted_at, result_status, reason_code
        FROM purpose_rows
       ORDER BY persisted_at DESC, message_id DESC, input_index DESC
       LIMIT 65";

pub const SYNC_INDEX_BOUNDS_QUERY: &str = "WITH heads AS MATERIALIZED (
         SELECT scoped_head.tenant_id, scoped_head.site_id,
                scoped_head.robot_id, scoped_head.robot_boot_id
           FROM (
               (SELECT head.tenant_id, head.site_id, head.robot_id,
                       head.robot_boot_id
                  FROM engram.hub_sync_heads AS head
                 WHERE head.tenant_id = engram.current_tenant_id()
                   AND head.site_id = engram.current_site_id()
                   AND head.purpose_scope[1] = engram.current_purpose()
                 LIMIT 257)
               UNION ALL
               (SELECT head.tenant_id, head.site_id, head.robot_id,
                       head.robot_boot_id
                  FROM engram.hub_sync_heads AS head
                 WHERE head.tenant_id = engram.current_tenant_id()
                   AND head.site_id = engram.current_site_id()
                   AND engram.current_purpose() <> '*'
                   AND head.purpose_scope[1] = '*'
                 LIMIT 257)
           ) AS scoped_head
          ORDER BY scoped_head.robot_id, scoped_head.robot_boot_id
          LIMIT 257
     ), manifest_keys AS MATERIALIZED (
         SELECT scoped_manifest.robot_id
           FROM (
               (SELECT active.robot_id
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND active.purpose_scope[1] = engram.current_purpose()
                 ORDER BY active.robot_id
                 LIMIT 257)
               UNION ALL
               (SELECT active.robot_id
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND engram.current_purpose() <> '*'
                   AND active.purpose_scope[1] = '*'
                 ORDER BY active.robot_id
                 LIMIT 257)
           ) AS scoped_manifest
          ORDER BY scoped_manifest.robot_id
          LIMIT 257
     ), fleet AS (
         SELECT fleet_union.robot_id
           FROM (
               SELECT manifest.robot_id FROM manifest_keys AS manifest
               UNION
               SELECT head.robot_id FROM heads AS head
           ) AS fleet_union
          ORDER BY fleet_union.robot_id
          LIMIT 257
     ), sessions AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_sync_sessions AS session
             ON session.tenant_id = head.tenant_id
            AND session.site_id = head.site_id
            AND session.robot_id = head.robot_id
            AND session.robot_boot_id = head.robot_boot_id
          WHERE session.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), operations AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_sync_operations AS operation
             ON operation.tenant_id = head.tenant_id
            AND operation.site_id = head.site_id
            AND operation.robot_id = head.robot_id
            AND operation.robot_boot_id = head.robot_boot_id
          WHERE operation.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), event_results AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_sync_event_results AS result
             ON result.tenant_id = head.tenant_id
            AND result.site_id = head.site_id
            AND result.robot_id = head.robot_id
            AND result.robot_boot_id = head.robot_boot_id
          WHERE result.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), tickets AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_evidence_upload_tickets AS ticket
             ON ticket.tenant_id = head.tenant_id
            AND ticket.site_id = head.site_id
            AND ticket.robot_id = head.robot_id
            AND ticket.robot_boot_id = head.robot_boot_id
          WHERE ticket.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), observations AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_evidence_upload_observations AS observation
             ON observation.tenant_id = head.tenant_id
            AND observation.site_id = head.site_id
            AND observation.robot_id = head.robot_id
            AND observation.robot_boot_id = head.robot_boot_id
          WHERE observation.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), receipts AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_evidence_durability_receipts AS receipt
             ON receipt.tenant_id = head.tenant_id
            AND receipt.site_id = head.site_id
            AND receipt.robot_id = head.robot_id
            AND receipt.robot_boot_id = head.robot_boot_id
          WHERE receipt.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     )
     SELECT (SELECT count(*)::text FROM fleet),
            (SELECT count(*)::text FROM heads),
            (SELECT count(*)::text FROM sessions),
            (SELECT count(*)::text FROM operations),
            (SELECT count(*)::text FROM event_results),
            (SELECT count(*)::text FROM tickets),
            (SELECT count(*)::text FROM observations),
            (SELECT count(*)::text FROM receipts)";

const SYNC_INDEX_QUERY: &str = "WITH manifest_pointers AS MATERIALIZED (
         SELECT scoped_manifest.tenant_id, scoped_manifest.site_id,
                scoped_manifest.robot_id,
                scoped_manifest.active_manifest_version,
                scoped_manifest.activation_generation
           FROM (
               (SELECT active.tenant_id, active.site_id, active.robot_id,
                       active.active_manifest_version,
                       active.activation_generation
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND active.purpose_scope[1] = engram.current_purpose()
                 ORDER BY active.robot_id
                 LIMIT 257)
               UNION ALL
               (SELECT active.tenant_id, active.site_id, active.robot_id,
                       active.active_manifest_version,
                       active.activation_generation
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND engram.current_purpose() <> '*'
                   AND active.purpose_scope[1] = '*'
                 ORDER BY active.robot_id
                 LIMIT 257)
           ) AS scoped_manifest
          ORDER BY scoped_manifest.robot_id
          LIMIT 257
     ), manifests AS (
         SELECT active.tenant_id, active.site_id, active.robot_id,
                active.active_manifest_version,
                active.activation_generation::text,
                version.registered_at, version.integrity_verified
           FROM manifest_pointers AS active
           JOIN engram.robot_manifest_versions AS version
             ON version.tenant_id = active.tenant_id
            AND version.site_id = active.site_id
            AND version.robot_id = active.robot_id
            AND version.manifest_version = active.active_manifest_version
     ), heads AS MATERIALIZED (
         SELECT scoped_head.tenant_id, scoped_head.site_id,
                scoped_head.robot_id, scoped_head.robot_boot_id,
                scoped_head.active_session_id,
                scoped_head.active_session_epoch,
                scoped_head.cursor_receipt_id,
                scoped_head.resolved_through_source_sequence,
                scoped_head.durable_watermark, scoped_head.updated_at
           FROM (
               SELECT head.tenant_id, head.site_id, head.robot_id,
                      head.robot_boot_id, head.active_session_id,
                      head.active_session_epoch, head.cursor_receipt_id,
                      head.resolved_through_source_sequence,
                      head.durable_watermark, head.updated_at
                 FROM engram.hub_sync_heads AS head
                WHERE head.tenant_id = engram.current_tenant_id()
                  AND head.site_id = engram.current_site_id()
                  AND head.purpose_scope[1] = engram.current_purpose()
               UNION ALL
               SELECT head.tenant_id, head.site_id, head.robot_id,
                      head.robot_boot_id, head.active_session_id,
                      head.active_session_epoch, head.cursor_receipt_id,
                      head.resolved_through_source_sequence,
                      head.durable_watermark, head.updated_at
                 FROM engram.hub_sync_heads AS head
                WHERE head.tenant_id = engram.current_tenant_id()
                  AND head.site_id = engram.current_site_id()
                  AND engram.current_purpose() <> '*'
                  AND head.purpose_scope[1] = '*'
           ) AS scoped_head
     ), sessions AS MATERIALIZED (
         SELECT session.tenant_id, session.site_id, session.robot_id,
                session.robot_boot_id, session.session_id,
                session.session_epoch, session.selected_protocol_version,
                session.opened_at
           FROM heads AS head
           JOIN engram.hub_sync_sessions AS session
             ON session.tenant_id = head.tenant_id
            AND session.site_id = head.site_id
            AND session.robot_id = head.robot_id
            AND session.robot_boot_id = head.robot_boot_id
          WHERE session.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), session_counts AS (
         SELECT session.tenant_id, session.site_id, session.robot_id,
                session.robot_boot_id, count(*)::text AS session_count
           FROM sessions AS session
          GROUP BY session.tenant_id, session.site_id,
                   session.robot_id, session.robot_boot_id
     ), operations AS MATERIALIZED (
         SELECT operation.tenant_id, operation.site_id, operation.robot_id,
                operation.robot_boot_id
           FROM heads AS head
           JOIN engram.hub_sync_operations AS operation
             ON operation.tenant_id = head.tenant_id
            AND operation.site_id = head.site_id
            AND operation.robot_id = head.robot_id
            AND operation.robot_boot_id = head.robot_boot_id
          WHERE operation.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), event_batch_operation_counts AS (
         SELECT operation.tenant_id, operation.site_id, operation.robot_id,
                operation.robot_boot_id,
                count(*)::text AS event_batch_operation_count
           FROM operations AS operation
          GROUP BY operation.tenant_id, operation.site_id,
                   operation.robot_id, operation.robot_boot_id
     ), event_results AS MATERIALIZED (
         SELECT result.tenant_id, result.site_id, result.robot_id,
                result.robot_boot_id, result.result_status,
                result.persisted_at
           FROM heads AS head
           JOIN engram.hub_sync_event_results AS result
             ON result.tenant_id = head.tenant_id
            AND result.site_id = head.site_id
            AND result.robot_id = head.robot_id
            AND result.robot_boot_id = head.robot_boot_id
          WHERE result.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), event_counts AS (
         SELECT result.tenant_id, result.site_id, result.robot_id,
                result.robot_boot_id,
                count(*) FILTER (WHERE result.result_status = 'ACCEPTED')::text
                    AS accepted_count,
                count(*) FILTER (WHERE result.result_status = 'DUPLICATE')::text
                    AS duplicate_count,
                count(*) FILTER (WHERE result.result_status = 'REJECTED')::text
                    AS rejected_count,
                count(*) FILTER (WHERE result.result_status = 'QUARANTINED')::text
                    AS quarantined_count,
                max(result.persisted_at) AS latest_result_persisted_at
           FROM event_results AS result
          GROUP BY result.tenant_id, result.site_id,
                   result.robot_id, result.robot_boot_id
     ), tickets AS MATERIALIZED (
         SELECT ticket.tenant_id, ticket.site_id, ticket.robot_id,
                ticket.robot_boot_id, ticket.ticket_id, ticket.issued_at
           FROM heads AS head
           JOIN engram.hub_evidence_upload_tickets AS ticket
             ON ticket.tenant_id = head.tenant_id
            AND ticket.site_id = head.site_id
            AND ticket.robot_id = head.robot_id
            AND ticket.robot_boot_id = head.robot_boot_id
          WHERE ticket.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), observations AS MATERIALIZED (
         SELECT observation.tenant_id, observation.site_id, observation.robot_id,
                observation.robot_boot_id, observation.ticket_id,
                observation.verified_at
           FROM heads AS head
           JOIN engram.hub_evidence_upload_observations AS observation
             ON observation.tenant_id = head.tenant_id
            AND observation.site_id = head.site_id
            AND observation.robot_id = head.robot_id
            AND observation.robot_boot_id = head.robot_boot_id
          WHERE observation.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), receipts AS MATERIALIZED (
         SELECT receipt.tenant_id, receipt.site_id, receipt.robot_id,
                receipt.robot_boot_id, receipt.ticket_id, receipt.persisted_at
           FROM heads AS head
           JOIN engram.hub_evidence_durability_receipts AS receipt
             ON receipt.tenant_id = head.tenant_id
            AND receipt.site_id = head.site_id
            AND receipt.robot_id = head.robot_id
            AND receipt.robot_boot_id = head.robot_boot_id
          WHERE receipt.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), ticket_counts AS (
         SELECT ticket.tenant_id, ticket.site_id, ticket.robot_id,
                ticket.robot_boot_id, count(*)::text AS ticket_count,
                count(*) FILTER (WHERE observation.ticket_id IS NULL)::text
                    AS tickets_without_observation_count,
                max(ticket.issued_at) AS latest_ticket_issued_at
           FROM tickets AS ticket
           LEFT JOIN observations AS observation
             ON observation.tenant_id = ticket.tenant_id
            AND observation.site_id = ticket.site_id
            AND observation.robot_id = ticket.robot_id
            AND observation.robot_boot_id = ticket.robot_boot_id
            AND observation.ticket_id = ticket.ticket_id
          GROUP BY ticket.tenant_id, ticket.site_id,
                   ticket.robot_id, ticket.robot_boot_id
     ), observation_counts AS (
         SELECT observation.tenant_id, observation.site_id, observation.robot_id,
                observation.robot_boot_id,
                count(*)::text AS observation_count,
                count(*) FILTER (WHERE receipt.ticket_id IS NULL)::text
                    AS observations_without_receipt_count,
                max(observation.verified_at) AS latest_upload_verified_at
           FROM observations AS observation
           LEFT JOIN receipts AS receipt
             ON receipt.tenant_id = observation.tenant_id
            AND receipt.site_id = observation.site_id
            AND receipt.robot_id = observation.robot_id
            AND receipt.robot_boot_id = observation.robot_boot_id
            AND receipt.ticket_id = observation.ticket_id
          GROUP BY observation.tenant_id, observation.site_id,
                   observation.robot_id, observation.robot_boot_id
     ), receipt_counts AS (
         SELECT receipt.tenant_id, receipt.site_id, receipt.robot_id,
                receipt.robot_boot_id, count(*)::text AS receipt_count,
                max(receipt.persisted_at) AS latest_durability_persisted_at
           FROM receipts AS receipt
          GROUP BY receipt.tenant_id, receipt.site_id,
                   receipt.robot_id, receipt.robot_boot_id
     )
     SELECT COALESCE(manifest.robot_id, head.robot_id) AS robot_id,
            manifest.active_manifest_version,
            manifest.activation_generation,
            manifest.registered_at,
            manifest.integrity_verified,
            head.robot_boot_id,
            head.active_session_id,
            head.active_session_epoch::text,
            session_counts.session_count,
            active_session.selected_protocol_version,
            active_session.opened_at AS active_session_opened_at,
            head.updated_at AS head_updated_at,
            head.cursor_receipt_id,
            head.resolved_through_source_sequence::text,
            head.durable_watermark::text,
            COALESCE(event_batch_operation_counts.event_batch_operation_count, '0')
                AS event_batch_operation_count,
            COALESCE(event_counts.accepted_count, '0') AS accepted_count,
            COALESCE(event_counts.duplicate_count, '0') AS duplicate_count,
            COALESCE(event_counts.rejected_count, '0') AS rejected_count,
            COALESCE(event_counts.quarantined_count, '0') AS quarantined_count,
            event_counts.latest_result_persisted_at,
            COALESCE(ticket_counts.ticket_count, '0') AS ticket_count,
            COALESCE(observation_counts.observation_count, '0') AS observation_count,
            COALESCE(receipt_counts.receipt_count, '0') AS receipt_count,
            COALESCE(ticket_counts.tickets_without_observation_count, '0')
                AS tickets_without_observation_count,
            COALESCE(observation_counts.observations_without_receipt_count, '0')
                AS observations_without_receipt_count,
            ticket_counts.latest_ticket_issued_at,
            observation_counts.latest_upload_verified_at,
            receipt_counts.latest_durability_persisted_at
       FROM manifests AS manifest
       FULL OUTER JOIN heads AS head
         ON head.tenant_id = manifest.tenant_id
        AND head.site_id = manifest.site_id
        AND head.robot_id = manifest.robot_id
       LEFT JOIN sessions AS active_session
         ON active_session.tenant_id = head.tenant_id
        AND active_session.site_id = head.site_id
        AND active_session.robot_id = head.robot_id
        AND active_session.robot_boot_id = head.robot_boot_id
        AND active_session.session_id = head.active_session_id
        AND active_session.session_epoch = head.active_session_epoch
       LEFT JOIN session_counts
         ON session_counts.tenant_id = head.tenant_id
        AND session_counts.site_id = head.site_id
        AND session_counts.robot_id = head.robot_id
        AND session_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN event_batch_operation_counts
         ON event_batch_operation_counts.tenant_id = head.tenant_id
        AND event_batch_operation_counts.site_id = head.site_id
        AND event_batch_operation_counts.robot_id = head.robot_id
        AND event_batch_operation_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN event_counts
         ON event_counts.tenant_id = head.tenant_id
        AND event_counts.site_id = head.site_id
        AND event_counts.robot_id = head.robot_id
        AND event_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN ticket_counts
         ON ticket_counts.tenant_id = head.tenant_id
        AND ticket_counts.site_id = head.site_id
        AND ticket_counts.robot_id = head.robot_id
        AND ticket_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN observation_counts
         ON observation_counts.tenant_id = head.tenant_id
        AND observation_counts.site_id = head.site_id
        AND observation_counts.robot_id = head.robot_id
        AND observation_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN receipt_counts
         ON receipt_counts.tenant_id = head.tenant_id
        AND receipt_counts.site_id = head.site_id
        AND receipt_counts.robot_id = head.robot_id
        AND receipt_counts.robot_boot_id = head.robot_boot_id
      ORDER BY COALESCE(manifest.robot_id, head.robot_id),
               head.robot_boot_id NULLS FIRST";

fn event_error_row_from_row(row: &Row) -> Result<SyncEventErrorRow, SyncInspectorReadError> {
    let message_id: Vec<u8> = row.get("message_id");
    let input_index: i16 = row.get("input_index");
    if !(1..=64).contains(&message_id.len()) || !(0..=63).contains(&input_index) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    let status = match row.get::<_, String>("result_status").as_str() {
        "REJECTED" => SyncEventErrorStatus::Rejected,
        "QUARANTINED" => SyncEventErrorStatus::Quarantined,
        _ => return Err(SyncInspectorReadError::InvalidStoredState),
    };
    let reason_code = parse_event_error_reason(
        row.get::<_, Option<String>>("reason_code")
            .as_deref()
            .ok_or(SyncInspectorReadError::InvalidStoredState)?,
    )?;
    Ok(SyncEventErrorRow {
        message_id,
        input_index,
        persisted_at: row.get("persisted_at"),
        status,
        reason_code,
    })
}

fn parse_event_error_reason(value: &str) -> Result<EventAppendReason, SyncInspectorReadError> {
    EventAppendReason::from_code(value).ok_or(SyncInspectorReadError::InvalidStoredState)
}

fn project_event_error_rows(
    mut rows: Vec<SyncEventErrorRow>,
) -> Result<ProjectedEventErrors, SyncInspectorReadError> {
    rows.sort_by(|left, right| {
        right
            .persisted_at
            .cmp(&left.persisted_at)
            .then_with(|| right.message_id.cmp(&left.message_id))
            .then_with(|| right.input_index.cmp(&left.input_index))
    });
    let more_errors_available = rows.len() > MAX_EVENT_ERROR_RESULTS;
    rows.truncate(MAX_EVENT_ERROR_RESULTS);
    let included_error_count =
        u64::try_from(rows.len()).map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let mut groups = Vec::new();
    for row in rows {
        if let Some(group) = groups.iter_mut().find(|group: &&mut SyncEventErrorGroup| {
            group.status == row.status && group.reason_code == row.reason_code
        }) {
            group.recent_occurrence_count = group
                .recent_occurrence_count
                .checked_add(1)
                .ok_or(SyncInspectorReadError::InvalidStoredState)?;
            if row.persisted_at > group.latest_result_persisted_at {
                group.latest_result_persisted_at = row.persisted_at;
            }
        } else {
            groups.push(SyncEventErrorGroup {
                status: row.status,
                reason_code: row.reason_code,
                recent_occurrence_count: 1,
                latest_result_persisted_at: row.persisted_at,
            });
        }
    }
    groups.sort_by(|left, right| {
        right
            .latest_result_persisted_at
            .cmp(&left.latest_result_persisted_at)
            .then_with(|| left.status.rank().cmp(&right.status.rank()))
            .then_with(|| left.reason_code.rank().cmp(&right.reason_code.rank()))
    });
    Ok(ProjectedEventErrors {
        included_error_count,
        more_errors_available,
        groups,
    })
}

fn snapshots_from_rows(rows: &[Row]) -> Result<Vec<RobotSyncSnapshot>, SyncInspectorReadError> {
    let mut robots = BTreeMap::<Uuid, RobotSyncSnapshot>::new();
    for row in rows {
        let robot_id = checked_uuid(row.get("robot_id"))?;
        let manifest = manifest_from_row(row)?;
        let entry = robots.entry(robot_id).or_insert_with(|| RobotSyncSnapshot {
            robot_id,
            active_manifest: manifest.clone(),
            boots: Vec::new(),
        });
        if entry.active_manifest != manifest {
            return Err(SyncInspectorReadError::InvalidStoredState);
        }
        if row.get::<_, Option<Uuid>>("robot_boot_id").is_some() {
            entry.boots.push(boot_from_row(row)?);
        }
    }
    Ok(robots.into_values().collect())
}

fn manifest_from_row(row: &Row) -> Result<Option<SyncManifestSnapshot>, SyncInspectorReadError> {
    let version: Option<String> = row.get("active_manifest_version");
    let generation: Option<String> = row.get("activation_generation");
    let registered_at: Option<DateTime<Utc>> = row.get("registered_at");
    let integrity_verified: Option<bool> = row.get("integrity_verified");
    match (version, generation, registered_at, integrity_verified) {
        (None, None, None, None) => Ok(None),
        (Some(version), Some(generation), Some(registered_at), Some(false)) => {
            Ok(Some(SyncManifestSnapshot {
                manifest_version: nonempty(version)?,
                activation_generation: exact_u64(&generation)?,
                registered_at,
                integrity_verified: false,
            }))
        }
        _ => Err(SyncInspectorReadError::InvalidStoredState),
    }
}

fn boot_from_row(row: &Row) -> Result<RobotBootSyncSnapshot, SyncInspectorReadError> {
    let robot_boot_id = required_uuid(row, "robot_boot_id")?;
    let active_session_id = required_uuid(row, "active_session_id")?;
    let cursor_receipt_id = required_uuid(row, "cursor_receipt_id")?;
    let resolved_text: Option<String> = row.get("resolved_through_source_sequence");
    let watermark_text: Option<String> = row.get("durable_watermark");
    let resolved = optional_u64(resolved_text.as_deref())?;
    let watermark = optional_u64(watermark_text.as_deref())?;
    if resolved.is_some_and(|value| watermark.is_none_or(|durable| durable < value)) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(RobotBootSyncSnapshot {
        robot_boot_id,
        active_session_id,
        active_session_epoch: required_u64(row, "active_session_epoch")?,
        session_count: required_u64(row, "session_count")?,
        selected_protocol_version: nonempty(required(row, "selected_protocol_version")?)?,
        active_session_opened_at: required(row, "active_session_opened_at")?,
        head_updated_at: required(row, "head_updated_at")?,
        cursor_receipt_id,
        resolved_through_source_sequence: resolved,
        durable_watermark: watermark,
        event_batch_operation_count: required_u64(row, "event_batch_operation_count")?,
        event_results: SyncEventResultCounts {
            accepted: required_u64(row, "accepted_count")?,
            duplicate: required_u64(row, "duplicate_count")?,
            rejected: required_u64(row, "rejected_count")?,
            quarantined: required_u64(row, "quarantined_count")?,
        },
        latest_result_persisted_at: row.get("latest_result_persisted_at"),
        evidence: SyncEvidenceCounts {
            tickets: required_u64(row, "ticket_count")?,
            upload_observations: required_u64(row, "observation_count")?,
            durability_receipts: required_u64(row, "receipt_count")?,
            tickets_without_upload_observation: required_u64(
                row,
                "tickets_without_observation_count",
            )?,
            uploads_without_durability_receipt: required_u64(
                row,
                "observations_without_receipt_count",
            )?,
        },
        latest_ticket_issued_at: row.get("latest_ticket_issued_at"),
        latest_upload_verified_at: row.get("latest_upload_verified_at"),
        latest_durability_persisted_at: row.get("latest_durability_persisted_at"),
        runtime_observation: None,
    })
}

fn required<T>(row: &Row, name: &str) -> Result<T, SyncInspectorReadError>
where
    T: tokio_postgres::types::FromSqlOwned,
{
    row.get::<_, Option<T>>(name)
        .ok_or(SyncInspectorReadError::InvalidStoredState)
}

fn required_uuid(row: &Row, name: &str) -> Result<Uuid, SyncInspectorReadError> {
    checked_uuid(required(row, name)?)
}

fn required_u64(row: &Row, name: &str) -> Result<u64, SyncInspectorReadError> {
    exact_u64(&required::<String>(row, name)?)
}

fn optional_u64(value: Option<&str>) -> Result<Option<u64>, SyncInspectorReadError> {
    value.map(exact_u64).transpose()
}

fn checked_uuid(value: Uuid) -> Result<Uuid, SyncInspectorReadError> {
    if value.get_variant() == Variant::RFC4122 && value.get_version_num() == 7 {
        Ok(value)
    } else {
        Err(SyncInspectorReadError::InvalidStoredState)
    }
}

fn exact_u64(value: &str) -> Result<u64, SyncInspectorReadError> {
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    value
        .parse()
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)
}

fn nonempty(value: String) -> Result<String, SyncInspectorReadError> {
    if value.is_empty() || value.trim() != value {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_u64_rejects_noncanonical_or_out_of_range_values() {
        assert_eq!(exact_u64("0").unwrap(), 0);
        assert_eq!(exact_u64("18446744073709551615").unwrap(), u64::MAX);
        for invalid in ["", "00", "01", "-1", "18446744073709551616"] {
            assert_eq!(
                exact_u64(invalid),
                Err(SyncInspectorReadError::InvalidStoredState)
            );
        }
    }

    #[test]
    fn every_sync_history_domain_enforces_the_same_exact_boundary() {
        let at_limit = [MAX_SYNC_HISTORY_ROWS_PER_DOMAIN; 6];
        assert!(sync_history_within_bounds(at_limit));

        for domain in 0..at_limit.len() {
            let mut over_limit = at_limit;
            over_limit[domain] += 1;
            assert!(
                !sync_history_within_bounds(over_limit),
                "history domain {domain} accepted the 16,385th row"
            );
        }
    }

    #[test]
    fn runtime_observation_preflight_bounds_rows_and_bytes_before_body_query() {
        assert_eq!(MAX_RUNTIME_OBSERVATION_BYTES, 16 * 1024 * 1024);
        assert!(SYNC_RUNTIME_OBSERVATION_BOUNDS_QUERY.contains("candidates AS MATERIALIZED"));
        assert!(SYNC_RUNTIME_OBSERVATION_BOUNDS_QUERY.contains("octet_length"));
        assert!(SYNC_RUNTIME_OBSERVATION_BOUNDS_QUERY.contains("LIMIT $1"));
        assert!(SYNC_RUNTIME_OBSERVATION_BOUNDS_QUERY.contains("SELECT count(*)::text"));
        assert!(SYNC_RUNTIME_OBSERVATION_QUERY.contains("LIMIT $1"));
    }

    #[test]
    fn preserved_v1_preflight_does_not_depend_on_additive_runtime_history() {
        assert!(!SYNC_INDEX_BOUNDS_QUERY.contains("hub_sync_runtime_observations"));
    }

    #[test]
    fn fleet_manifest_inputs_are_capped_before_union_and_exact_aggregation() {
        let exact_branch = "active.purpose_scope[1] = engram.current_purpose()";
        let wildcard_branch =
            "engram.current_purpose() <> '*'\n                   AND active.purpose_scope[1] = '*'";
        for query in [SYNC_INDEX_BOUNDS_QUERY, SYNC_INDEX_QUERY] {
            assert!(query.contains(exact_branch));
            assert!(query.contains(wildcard_branch));
            assert!(
                query.contains("FROM engram.robot_manifest_active AS active")
                    && query.contains("LIMIT 257"),
                "manifest inputs must be capped before fleet composition"
            );
        }
    }

    #[test]
    fn durable_gap_is_diagnostic_only() {
        let base = RobotBootSyncSnapshot {
            robot_boot_id: Uuid::now_v7(),
            active_session_id: Uuid::now_v7(),
            active_session_epoch: 1,
            session_count: 1,
            selected_protocol_version: "engram.sync.v1".to_owned(),
            active_session_opened_at: Utc::now(),
            head_updated_at: Utc::now(),
            cursor_receipt_id: Uuid::now_v7(),
            resolved_through_source_sequence: Some(4),
            durable_watermark: Some(7),
            event_batch_operation_count: 1,
            event_results: SyncEventResultCounts::default(),
            latest_result_persisted_at: None,
            evidence: SyncEvidenceCounts::default(),
            latest_ticket_issued_at: None,
            latest_upload_verified_at: None,
            latest_durability_persisted_at: None,
            runtime_observation: None,
        };
        assert!(base.durable_beyond_contiguous_prefix());
        let contiguous = RobotBootSyncSnapshot {
            durable_watermark: Some(4),
            ..base
        };
        assert!(!contiguous.durable_beyond_contiguous_prefix());
    }

    fn test_boot(
        robot_boot_id: Uuid,
        active_session_id: Uuid,
        active_session_epoch: u64,
        runtime_observation: Option<SyncRuntimeObservationSnapshot>,
    ) -> RobotBootSyncSnapshot {
        RobotBootSyncSnapshot {
            robot_boot_id,
            active_session_id,
            active_session_epoch,
            session_count: 1,
            selected_protocol_version: "engram.sync.v1".to_owned(),
            active_session_opened_at: Utc::now(),
            head_updated_at: Utc::now(),
            cursor_receipt_id: Uuid::now_v7(),
            resolved_through_source_sequence: None,
            durable_watermark: None,
            event_batch_operation_count: 0,
            event_results: SyncEventResultCounts::default(),
            latest_result_persisted_at: None,
            evidence: SyncEvidenceCounts::default(),
            latest_ticket_issued_at: None,
            latest_upload_verified_at: None,
            latest_durability_persisted_at: None,
            runtime_observation,
        }
    }

    fn test_goodbye(
        robot_id: Uuid,
        robot_boot_id: Uuid,
        session_id: Uuid,
        session_epoch: u64,
        revision: u64,
    ) -> SyncRuntimeObservationSnapshot {
        SyncRuntimeObservationSnapshot {
            robot_id,
            lifecycle_observation_id: Uuid::now_v7(),
            lifecycle_producer_revision: revision,
            lifecycle_kind: SyncLifecycleKind::Goodbye,
            lifecycle_observed_at: Utc::now(),
            lifecycle_recorded_at: Utc::now(),
            robot_boot_id,
            session_id,
            session_epoch,
            lifecycle_transport: SyncTransportProvenance {
                profile: "WORKLOAD_MTLS".to_owned(),
                authentication: "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED".to_owned(),
            },
            lifecycle_provenance: "PERSISTED_CANONICAL_GOODBYE".to_owned(),
            heartbeat: None,
        }
    }

    #[test]
    fn robot_level_runtime_requires_one_visible_boot() {
        let robot_id = Uuid::now_v7();
        let first_boot = Uuid::now_v7();
        let second_boot = Uuid::now_v7();
        let first_session = Uuid::now_v7();
        let second_session = Uuid::now_v7();
        let first_runtime = test_goodbye(robot_id, first_boot, first_session, 1, 1);
        let one_boot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![test_boot(
                first_boot,
                first_session,
                1,
                Some(first_runtime.clone()),
            )],
        };
        assert!(one_boot.sole_runtime_observation().is_some());
        let two_boots = RobotSyncSnapshot {
            boots: vec![
                test_boot(first_boot, first_session, 1, Some(first_runtime)),
                test_boot(second_boot, second_session, 1, None),
            ],
            ..one_boot
        };
        assert!(two_boots.sole_runtime_observation().is_none());
    }

    #[test]
    fn runtime_merge_ignores_prior_session_and_rejects_equal_revision_conflicts() {
        let robot_id = Uuid::now_v7();
        let boot_id = Uuid::now_v7();
        let active_session = Uuid::now_v7();
        let old_session = Uuid::now_v7();
        let mut snapshot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![test_boot(boot_id, active_session, 2, None)],
        };
        let old = test_goodbye(robot_id, boot_id, old_session, 1, 9);
        merge_runtime_observations(std::slice::from_mut(&mut snapshot), [old]).unwrap();
        assert!(snapshot.boots[0].runtime_observation.is_none());

        let first = test_goodbye(robot_id, boot_id, active_session, 2, 10);
        let mut conflicting = first.clone();
        conflicting.lifecycle_observation_id = Uuid::now_v7();
        merge_runtime_observations(std::slice::from_mut(&mut snapshot), [first, conflicting])
            .unwrap();
        assert!(snapshot.boots[0].runtime_observation.is_none());
    }

    #[test]
    fn runtime_merge_quarantines_only_the_failed_boot() {
        let robot_id = Uuid::now_v7();
        let valid_boot_id = Uuid::now_v7();
        let invalid_boot_id = Uuid::now_v7();
        let session_id = Uuid::now_v7();
        let mut snapshot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![
                test_boot(valid_boot_id, session_id, 1, None),
                test_boot(invalid_boot_id, session_id, 1, None),
            ],
        };
        let read = SyncRuntimeObservationRead {
            observations: vec![test_goodbye(robot_id, valid_boot_id, session_id, 1, 1)],
            failures: vec![SyncRuntimeObservationFailure {
                robot_id,
                robot_boot_id: invalid_boot_id,
                error: SyncInspectorReadError::InvalidStoredState,
            }],
        };

        merge_runtime_observation_read(std::slice::from_mut(&mut snapshot), read).unwrap();
        assert!(snapshot.boots[0].runtime_observation.is_some());
        assert!(snapshot.boots[1].runtime_observation.is_none());
    }

    #[test]
    fn runtime_projection_rejects_unattested_workload_authentication() {
        let robot_id = Uuid::now_v7();
        let boot_id = Uuid::now_v7();
        let session_id = Uuid::now_v7();
        let mut observation = test_goodbye(robot_id, boot_id, session_id, 1, 1);
        observation.lifecycle_transport.authentication = "WORKLOAD_MTLS_AUTHENTICATED".to_owned();
        let mut snapshot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![test_boot(boot_id, session_id, 1, None)],
        };

        merge_runtime_observations(std::slice::from_mut(&mut snapshot), [observation]).unwrap();
        assert!(snapshot.boots[0].runtime_observation.is_none());
    }

    #[test]
    fn runtime_source_time_does_not_establish_hub_recorded_order() {
        let robot_id = Uuid::now_v7();
        let boot_id = Uuid::now_v7();
        let session_id = Uuid::now_v7();
        let mut observation = test_goodbye(robot_id, boot_id, session_id, 1, 1);
        observation.lifecycle_observed_at =
            observation.lifecycle_recorded_at + chrono::Duration::hours(1);
        let mut snapshot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![test_boot(boot_id, session_id, 1, None)],
        };
        merge_runtime_observations(std::slice::from_mut(&mut snapshot), [observation]).unwrap();
        assert!(snapshot.boots[0].runtime_observation.is_some());
    }

    #[test]
    fn goodbye_reader_requires_clean_shutdown_and_bounded_safe_reason() {
        let timestamp = prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 123,
        };
        for goodbye in [
            SyncGoodbye {
                safe_reason: "fixture shutdown".to_owned(),
                clean_shutdown: false,
                producer_revision: 1,
                observed_at: Some(timestamp),
            },
            SyncGoodbye {
                safe_reason: "x".repeat(1_025),
                clean_shutdown: true,
                producer_revision: 1,
                observed_at: Some(timestamp),
            },
            SyncGoodbye {
                safe_reason: "tab\tvalue".to_owned(),
                clean_shutdown: true,
                producer_revision: 1,
                observed_at: Some(timestamp),
            },
            SyncGoodbye {
                safe_reason: "delete\u{7f}".to_owned(),
                clean_shutdown: true,
                producer_revision: 1,
                observed_at: Some(timestamp),
            },
        ] {
            assert_eq!(
                decode_goodbye_observation(
                    &goodbye.encode_to_vec(),
                    1,
                    DateTime::<Utc>::from_timestamp(1_700_000_000, 123).unwrap(),
                ),
                Err(SyncInspectorReadError::InvalidStoredState)
            );
        }
    }

    #[test]
    fn event_error_projection_keeps_latest_64_and_groups_only_safe_reasons() {
        let persisted_at = Utc::now();
        let mut rows = Vec::new();
        for message_byte in 0..65 {
            rows.push(SyncEventErrorRow {
                message_id: vec![u8::try_from(message_byte).unwrap()],
                input_index: 0,
                persisted_at,
                status: SyncEventErrorStatus::Rejected,
                reason_code: EventAppendReason::InvalidEnvelope,
            });
        }
        rows.reverse();
        rows[0].reason_code = EventAppendReason::UnknownSchema;
        rows[1].status = SyncEventErrorStatus::Quarantined;

        let projection = project_event_error_rows(rows).unwrap();

        assert_eq!(projection.included_error_count, 64);
        assert!(projection.more_errors_available);
        assert_eq!(projection.groups.len(), 3);
        assert_eq!(
            projection.groups[0].reason_code,
            EventAppendReason::InvalidEnvelope
        );
        assert_eq!(projection.groups[0].recent_occurrence_count, 62);
        assert_eq!(
            projection.groups[1].reason_code,
            EventAppendReason::UnknownSchema
        );
        assert_eq!(projection.groups[1].recent_occurrence_count, 1);
        assert_eq!(
            projection.groups[2].status,
            SyncEventErrorStatus::Quarantined
        );
        assert_eq!(projection.groups[2].recent_occurrence_count, 1);
    }

    #[test]
    fn event_error_groups_sort_by_latest_then_status_then_reason() {
        let persisted_at = Utc::now();
        let rows = vec![
            SyncEventErrorRow {
                message_id: vec![3],
                input_index: 0,
                persisted_at,
                status: SyncEventErrorStatus::Quarantined,
                reason_code: EventAppendReason::UnknownSchema,
            },
            SyncEventErrorRow {
                message_id: vec![2],
                input_index: 0,
                persisted_at,
                status: SyncEventErrorStatus::Rejected,
                reason_code: EventAppendReason::IdentityConflict,
            },
            SyncEventErrorRow {
                message_id: vec![1],
                input_index: 0,
                persisted_at: persisted_at - chrono::Duration::seconds(1),
                status: SyncEventErrorStatus::Rejected,
                reason_code: EventAppendReason::InvalidEnvelope,
            },
        ];

        let projection = project_event_error_rows(rows).unwrap();

        assert_eq!(
            projection
                .groups
                .iter()
                .map(|group| (group.status, group.reason_code))
                .collect::<Vec<_>>(),
            vec![
                (
                    SyncEventErrorStatus::Rejected,
                    EventAppendReason::IdentityConflict
                ),
                (
                    SyncEventErrorStatus::Quarantined,
                    EventAppendReason::UnknownSchema
                ),
                (
                    SyncEventErrorStatus::Rejected,
                    EventAppendReason::InvalidEnvelope
                ),
            ]
        );
    }

    #[test]
    fn event_error_reason_parser_accepts_only_append_reasons() {
        for (code, reason) in [
            ("INVALID_ENVELOPE", EventAppendReason::InvalidEnvelope),
            ("UNKNOWN_SCHEMA", EventAppendReason::UnknownSchema),
            (
                "INTEGRITY_OR_SOURCE_REJECTED",
                EventAppendReason::IntegrityOrSourceRejected,
            ),
            ("SCOPE_MISMATCH", EventAppendReason::ScopeMismatch),
            ("STALE_POLICY_MATCH", EventAppendReason::StalePolicyMatch),
            ("IDENTITY_CONFLICT", EventAppendReason::IdentityConflict),
        ] {
            assert_eq!(parse_event_error_reason(code), Ok(reason));
        }
        for code in ["", "SECRET_DIGEST", "PRIVATE_MESSAGE", "INVALID_ENVELOPE "] {
            assert_eq!(
                parse_event_error_reason(code),
                Err(SyncInspectorReadError::InvalidStoredState)
            );
        }
    }
}
