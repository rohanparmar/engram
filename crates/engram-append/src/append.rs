//! Transport-neutral small-batch Event append.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use engram_core::event::{EventSchemaRegistration, EventValidationError, SchemaAdmission};
use engram_core::proto::{ArtifactVersion, Compression, RequestContext};
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_core::sync::{
    ordered_event_batch_hash, MAX_EVENT_BATCH_BYTES, MAX_EVENT_BATCH_COUNT, MAX_EVENT_WIRE_BYTES,
};
use engram_ledger::{EdgeLedger, LedgerError, LocalCandidateAppendOutcome};
use tokio::sync::Semaphore;
use uuid::{Uuid, Variant};

/// Maximum number of exact Event wires admitted in one candidate batch.
pub const MAX_BATCH_EVENTS: usize = MAX_EVENT_BATCH_COUNT;
/// Maximum aggregate exact Event wire bytes admitted in one candidate batch.
pub const MAX_BATCH_BYTES: usize = MAX_EVENT_BATCH_BYTES;
/// Maximum concurrent blocking Edge writes, including canceled request work.
pub const MAX_CONCURRENT_EDGE_WRITES: usize = 8;

/// Server-owned Scope. Request fields are assertions checked against this value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedEventScope {
    tenant_id: Uuid,
    site_id: Uuid,
    principal_id: Uuid,
    robot_id: Uuid,
    purpose: String,
}

impl TrustedEventScope {
    /// Constructs trusted scope after transport authentication and authorization.
    ///
    /// # Errors
    ///
    /// Returns [`AppendError::InvalidTrustedScope`] when `purpose` is empty or
    /// has surrounding whitespace.
    pub fn new(
        tenant_id: Uuid,
        site_id: Uuid,
        principal_id: Uuid,
        robot_id: Uuid,
        purpose: impl Into<String>,
    ) -> Result<Self, AppendError> {
        let purpose = purpose.into();
        if purpose.is_empty()
            || purpose.trim() != purpose
            || [tenant_id, site_id, principal_id, robot_id]
                .iter()
                .any(|value| !valid_uuid_v7(*value))
        {
            return Err(AppendError::InvalidTrustedScope);
        }
        Ok(Self {
            tenant_id,
            site_id,
            principal_id,
            robot_id,
            purpose,
        })
    }

    #[must_use]
    pub const fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(&self) -> Uuid {
        self.site_id
    }

    #[must_use]
    pub const fn principal_id(&self) -> Uuid {
        self.principal_id
    }

    #[must_use]
    pub const fn robot_id(&self) -> Uuid {
        self.robot_id
    }

    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.purpose
    }
}

/// One transport-decoded append call. Event bytes remain exact and ordered.
pub struct AppendCall {
    pub request_context: Option<RequestContext>,
    pub robot_boot_id: Vec<u8>,
    pub event_wires: Vec<Vec<u8>>,
    pub compression: i32,
    pub batch_hash: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendStatus {
    Accepted,
    Duplicate,
    Rejected,
    Quarantined,
    RetryableError,
}

impl AppendStatus {
    /// Stable uppercase spelling for CLI and transport projections.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "ACCEPTED",
            Self::Duplicate => "DUPLICATE",
            Self::Rejected => "REJECTED",
            Self::Quarantined => "QUARANTINED",
            Self::RetryableError => "RETRYABLE_ERROR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendReason {
    InvalidEnvelope,
    UnknownSchema,
    IntegrityOrSourceRejected,
    ScopeMismatch,
    StalePolicyMatch,
    IdentityConflict,
    StorageUnavailable,
}

impl AppendReason {
    /// Stable uppercase spelling for CLI and transport projections.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidEnvelope => "INVALID_ENVELOPE",
            Self::UnknownSchema => "UNKNOWN_SCHEMA",
            Self::IntegrityOrSourceRejected => "INTEGRITY_OR_SOURCE_REJECTED",
            Self::ScopeMismatch => "SCOPE_MISMATCH",
            Self::StalePolicyMatch => "STALE_POLICY_MATCH",
            Self::IdentityConflict => "IDENTITY_CONFLICT",
            Self::StorageUnavailable => "STORAGE_UNAVAILABLE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendAdmissionScope {
    LocalDevelopmentOnly,
}

impl AppendAdmissionScope {
    /// Stable uppercase spelling for CLI and transport projections.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalDevelopmentOnly => "LOCAL_DEVELOPMENT_ONLY",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppendEventResult {
    pub event_id: Option<Uuid>,
    pub status: AppendStatus,
    pub reason: Option<AppendReason>,
    pub admission_scope: AppendAdmissionScope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppendReply {
    pub results: Vec<AppendEventResult>,
    /// Greatest source sequence durably accepted or identified as a duplicate.
    /// This is not a contiguous synchronization cursor.
    pub highest_durable_source_sequence: Option<u64>,
    /// Policy, model, schema, or projection versions the caller should refresh.
    pub update_hints: Vec<ArtifactVersion>,
    pub server_time: Option<SystemTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendError {
    InvalidTrustedScope,
    MissingRequestContext,
    ContextMismatch,
    InvalidRobotBootId,
    EmptyBatch,
    TooManyEvents,
    BatchTooLarge,
    EventTooLarge,
    UnsupportedCompression,
    BatchHashMismatch,
    InvalidSchemaRegistry,
    SinkUnavailable,
}

impl Display for AppendError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidTrustedScope => "trusted Event scope is invalid",
            Self::MissingRequestContext => "request context assertion is missing",
            Self::ContextMismatch => "request context assertion does not match trusted scope",
            Self::InvalidRobotBootId => "robot boot ID is invalid",
            Self::EmptyBatch => "Event batch is empty",
            Self::TooManyEvents => "Event batch exceeds 64 Events",
            Self::BatchTooLarge => "Event batch exceeds 4 MiB",
            Self::EventTooLarge => "Event exceeds 1 MiB",
            Self::UnsupportedCompression => "only COMPRESSION_NONE is supported",
            Self::BatchHashMismatch => "Event batch hash does not match exact wires",
            Self::InvalidSchemaRegistry => "Event schema registry is invalid",
            Self::SinkUnavailable => "Event batch sink is unavailable",
        })
    }
}

impl Error for AppendError {}

pub type AppendFuture<'a> =
    Pin<Box<dyn Future<Output = Result<AppendReply, AppendError>> + Send + 'a>>;

/// Storage seam shared by Edge and Hub adapters.
pub trait EventBatchSink: Send + Sync {
    fn append<'a>(
        &'a self,
        scope: &'a TrustedEventScope,
        robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a>;
}

/// One canonical Edge write operation held behind an external admission gate.
pub type CanonicalWriteOperation =
    Box<dyn FnOnce() -> Result<AppendReply, AppendError> + Send + 'static>;

/// Linearization seam for an external runtime to fence canonical Edge writes.
pub trait CanonicalWriteGate: Send + Sync {
    /// Runs one operation only while its admission decision remains valid.
    ///
    /// # Errors
    ///
    /// Returns a stable append error when the gate rejects or the operation
    /// fails.
    fn run(&self, operation: CanonicalWriteOperation) -> Result<AppendReply, AppendError>;
}

/// Edge-owned local append policy invoked after schema, integrity, source, and
/// trusted-Scope admission.
///
/// The default implementation appends only the Event. An Edge runtime may
/// install a deeper implementation that verifies server-owned local capture
/// state and commits additional projections through the ledger's atomic append
/// seam. Transport callers never supply that private state.
pub trait LocalEdgeEventAppender: Send + Sync {
    /// Commits one already-admitted local candidate.
    ///
    /// # Errors
    ///
    /// Returns a ledger error when the Event or an owned local projection
    /// cannot be committed as one durable operation.
    fn append(
        &self,
        ledger: &mut EdgeLedger,
        matched: SourcePolicyMatchedEventEnvelope,
    ) -> Result<LocalCandidateAppendOutcome, LedgerError>;
}

struct EventOnlyLocalAppender;

impl LocalEdgeEventAppender for EventOnlyLocalAppender {
    fn append(
        &self,
        ledger: &mut EdgeLedger,
        matched: SourcePolicyMatchedEventEnvelope,
    ) -> Result<LocalCandidateAppendOutcome, LedgerError> {
        ledger.append_local_candidate(matched)
    }
}

struct UnrestrictedCanonicalWriteGate;

impl CanonicalWriteGate for UnrestrictedCanonicalWriteGate {
    fn run(&self, operation: CanonicalWriteOperation) -> Result<AppendReply, AppendError> {
        operation()
    }
}

/// Deep append module used by gRPC and HTTP adapters.
pub struct AppendEvents<B> {
    sink: B,
}

impl<B: EventBatchSink> AppendEvents<B> {
    pub const fn new(sink: B) -> Self {
        Self { sink }
    }

    /// Validates the transport assertion and delegates exact wires to the sink.
    ///
    /// # Errors
    ///
    /// Returns [`AppendError`] when the call is invalid or the sink cannot
    /// complete it.
    pub async fn append(
        &self,
        scope: &TrustedEventScope,
        call: AppendCall,
    ) -> Result<AppendReply, AppendError> {
        let robot_boot_id = validate_append_call(scope, &call)?;

        let mut reply = self
            .sink
            .append(scope, robot_boot_id, call.event_wires)
            .await?;
        reply.server_time.get_or_insert_with(SystemTime::now);
        Ok(reply)
    }
}

/// Validates one transport-decoded append call without invoking storage.
///
/// Returns the validated robot boot ID so the caller can pass it to an
/// [`EventBatchSink`] without decoding it again.
///
/// # Errors
///
/// Returns [`AppendError`] when the batch shape, trusted Scope assertion,
/// robot boot ID, compression, or exact-wire batch hash is invalid.
pub fn validate_append_call(
    scope: &TrustedEventScope,
    call: &AppendCall,
) -> Result<Uuid, AppendError> {
    validate_batch_shape(call)?;
    validate_context(scope, call.request_context.as_ref())?;
    let robot_boot_id =
        Uuid::from_slice(&call.robot_boot_id).map_err(|_| AppendError::InvalidRobotBootId)?;
    if !valid_uuid_v7(robot_boot_id) {
        return Err(AppendError::InvalidRobotBootId);
    }
    if draft_batch_hash(&call.event_wires).as_slice() != call.batch_hash {
        return Err(AppendError::BatchHashMismatch);
    }
    Ok(robot_boot_id)
}

/// Draft SHA-256 profile over ordered exact Event wires.
#[must_use]
pub fn draft_batch_hash(event_wires: &[Vec<u8>]) -> [u8; 32] {
    ordered_event_batch_hash(event_wires)
}

fn validate_batch_shape(call: &AppendCall) -> Result<(), AppendError> {
    if call.event_wires.is_empty() {
        return Err(AppendError::EmptyBatch);
    }
    if call.event_wires.len() > MAX_BATCH_EVENTS {
        return Err(AppendError::TooManyEvents);
    }
    if call.compression != Compression::None as i32 {
        return Err(AppendError::UnsupportedCompression);
    }
    let mut total = 0_usize;
    for wire in &call.event_wires {
        if wire.len() > MAX_EVENT_WIRE_BYTES {
            return Err(AppendError::EventTooLarge);
        }
        total = total
            .checked_add(wire.len())
            .ok_or(AppendError::BatchTooLarge)?;
    }
    if total > MAX_BATCH_BYTES {
        return Err(AppendError::BatchTooLarge);
    }
    Ok(())
}

fn validate_context(
    scope: &TrustedEventScope,
    context: Option<&RequestContext>,
) -> Result<(), AppendError> {
    let context = context.ok_or(AppendError::MissingRequestContext)?;
    if context.tenant_id.as_slice() != scope.tenant_id.as_bytes()
        || context.site_id.as_slice() != scope.site_id.as_bytes()
        || context.principal_id.as_slice() != scope.principal_id.as_bytes()
        || !context.on_behalf_of_id.is_empty()
        || context.robot_id.as_slice() != scope.robot_id.as_bytes()
        || context.purpose != scope.purpose
    {
        return Err(AppendError::ContextMismatch);
    }
    Ok(())
}

/// `SQLite` Edge adapter for the explicit local-development candidate.
#[derive(Clone)]
pub struct EdgeEventBatchSink<'registry> {
    state: Arc<Mutex<EdgeEventBatchState<'registry>>>,
    write_admission: Arc<Semaphore>,
    canonical_write_gate: Arc<dyn CanonicalWriteGate>,
}

struct EdgeEventBatchState<'registry> {
    ledger: EdgeLedger,
    registrations: Vec<EventSchemaRegistration<'registry>>,
    policy: SourceAdmissionPolicySnapshot,
    local_appender: Arc<dyn LocalEdgeEventAppender>,
}

impl<'registry> EdgeEventBatchSink<'registry> {
    /// Constructs an Edge sink over a validated schema registry.
    ///
    /// # Errors
    ///
    /// Returns [`AppendError::InvalidSchemaRegistry`] when registrations are
    /// invalid or ambiguous.
    pub fn new(
        ledger: EdgeLedger,
        registrations: Vec<EventSchemaRegistration<'registry>>,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, AppendError> {
        SchemaAdmission::new(&registrations).map_err(|_| AppendError::InvalidSchemaRegistry)?;
        Ok(Self {
            state: Arc::new(Mutex::new(EdgeEventBatchState {
                ledger,
                registrations,
                policy,
                local_appender: Arc::new(EventOnlyLocalAppender),
            })),
            write_admission: Arc::new(Semaphore::new(MAX_CONCURRENT_EDGE_WRITES)),
            canonical_write_gate: Arc::new(UnrestrictedCanonicalWriteGate),
        })
    }

    /// Installs a runtime gate that remains held through canonical persistence.
    #[must_use]
    pub fn with_canonical_write_gate(mut self, gate: Arc<dyn CanonicalWriteGate>) -> Self {
        self.canonical_write_gate = gate;
        self
    }

    /// Installs the Edge runtime's server-owned local projection appender.
    ///
    /// # Errors
    ///
    /// Returns [`AppendError::SinkUnavailable`] when this sink was already
    /// cloned or its internal state lock was poisoned.
    pub fn with_local_event_appender(
        mut self,
        appender: Arc<dyn LocalEdgeEventAppender>,
    ) -> Result<Self, AppendError> {
        let state = Arc::get_mut(&mut self.state).ok_or(AppendError::SinkUnavailable)?;
        state
            .get_mut()
            .map_err(|_| AppendError::SinkUnavailable)?
            .local_appender = appender;
        Ok(self)
    }

    /// Waits until every admitted blocking write, including work detached by
    /// request cancellation, has finished.
    ///
    /// # Errors
    ///
    /// Returns [`AppendError::SinkUnavailable`] only if the internal writer
    /// admission fence was closed unexpectedly.
    pub async fn wait_idle(&self) -> Result<(), AppendError> {
        let permit_count =
            u32::try_from(MAX_CONCURRENT_EDGE_WRITES).map_err(|_| AppendError::SinkUnavailable)?;
        let permits = Arc::clone(&self.write_admission)
            .acquire_many_owned(permit_count)
            .await
            .map_err(|_| AppendError::SinkUnavailable)?;
        drop(permits);
        Ok(())
    }

    fn append_now(
        state: &Mutex<EdgeEventBatchState<'registry>>,
        scope: &TrustedEventScope,
        robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> Result<AppendReply, AppendError> {
        let mut state = state.lock().map_err(|_| AppendError::SinkUnavailable)?;
        let EdgeEventBatchState {
            ledger,
            registrations,
            policy,
            local_appender,
        } = &mut *state;
        let admission =
            SchemaAdmission::new(registrations).map_err(|_| AppendError::InvalidSchemaRegistry)?;
        let mut results = Vec::with_capacity(event_wires.len());
        let mut highest_durable_source_sequence = None;

        for wire in event_wires {
            let validated = match admission.decode(&wire) {
                Ok(event) => event,
                Err(EventValidationError::UnregisteredSchema(_)) => {
                    results.push(result(
                        None,
                        AppendStatus::Rejected,
                        Some(AppendReason::UnknownSchema),
                    ));
                    continue;
                }
                Err(_) => {
                    results.push(result(
                        None,
                        AppendStatus::Rejected,
                        Some(AppendReason::InvalidEnvelope),
                    ));
                    continue;
                }
            };
            let event_id = Uuid::from_slice(&validated.event().event_id).ok();
            let Ok(matched) = policy.evaluate(validated) else {
                results.push(result(
                    event_id,
                    AppendStatus::Rejected,
                    Some(AppendReason::IntegrityOrSourceRejected),
                ));
                continue;
            };
            let event = matched.event();
            if event.tenant_id.as_slice() != scope.tenant_id.as_bytes()
                || event.site_id.as_slice() != scope.site_id.as_bytes()
                || event.robot_id.as_slice() != scope.robot_id.as_bytes()
                || event.robot_boot_id.as_slice() != robot_boot_id.as_bytes()
            {
                results.push(result(
                    event_id,
                    AppendStatus::Rejected,
                    Some(AppendReason::ScopeMismatch),
                ));
                continue;
            }

            match local_appender.append(ledger, matched) {
                Ok(LocalCandidateAppendOutcome::Accepted(acknowledgement)) => {
                    highest_durable_source_sequence = Some(max_sequence(
                        highest_durable_source_sequence,
                        acknowledgement.source_sequence,
                    ));
                    results.push(result(
                        Some(Uuid::from_bytes(acknowledgement.event_id)),
                        AppendStatus::Accepted,
                        None,
                    ));
                }
                Ok(LocalCandidateAppendOutcome::Duplicate(acknowledgement)) => {
                    highest_durable_source_sequence = Some(max_sequence(
                        highest_durable_source_sequence,
                        acknowledgement.source_sequence,
                    ));
                    results.push(result(
                        Some(Uuid::from_bytes(acknowledgement.event_id)),
                        AppendStatus::Duplicate,
                        None,
                    ));
                }
                Err(error) => results.push(ledger_error_result(event_id, &error)),
            }
        }

        Ok(AppendReply {
            results,
            highest_durable_source_sequence,
            update_hints: Vec::new(),
            server_time: None,
        })
    }
}

impl EventBatchSink for EdgeEventBatchSink<'static> {
    fn append<'a>(
        &'a self,
        scope: &'a TrustedEventScope,
        robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        let state = Arc::clone(&self.state);
        let write_admission = Arc::clone(&self.write_admission);
        let canonical_write_gate = Arc::clone(&self.canonical_write_gate);
        let scope = scope.clone();
        Box::pin(run_tracked_blocking_append(write_admission, move || {
            canonical_write_gate.run(Box::new(move || {
                Self::append_now(&state, &scope, robot_boot_id, event_wires)
            }))
        }))
    }
}

async fn run_tracked_blocking_append<F>(
    admission: Arc<Semaphore>,
    operation: F,
) -> Result<AppendReply, AppendError>
where
    F: FnOnce() -> Result<AppendReply, AppendError> + Send + 'static,
{
    let permit = admission
        .acquire_owned()
        .await
        .map_err(|_| AppendError::SinkUnavailable)?;
    tokio::task::spawn_blocking(move || {
        // The blocking worker, rather than its cancelable waiter, owns this
        // permit until SQLite work has actually stopped.
        let _permit = permit;
        operation()
    })
    .await
    .map_err(|_| AppendError::SinkUnavailable)?
}

const fn valid_uuid_v7(value: Uuid) -> bool {
    value.get_version_num() == 7 && matches!(value.get_variant(), Variant::RFC4122)
}

const fn max_sequence(current: Option<u64>, candidate: u64) -> u64 {
    match current {
        Some(value) if value > candidate => value,
        _ => candidate,
    }
}

const fn result(
    event_id: Option<Uuid>,
    status: AppendStatus,
    reason: Option<AppendReason>,
) -> AppendEventResult {
    AppendEventResult {
        event_id,
        status,
        reason,
        admission_scope: AppendAdmissionScope::LocalDevelopmentOnly,
    }
}

fn ledger_error_result(event_id: Option<Uuid>, error: &LedgerError) -> AppendEventResult {
    match error {
        LedgerError::DuplicateIdentityConflict => result(
            event_id,
            AppendStatus::Rejected,
            Some(AppendReason::IdentityConflict),
        ),
        LedgerError::InvalidIndexedEvent => result(
            event_id,
            AppendStatus::Rejected,
            Some(AppendReason::InvalidEnvelope),
        ),
        LedgerError::PolicyAuthorityUnavailable
        | LedgerError::StalePolicyMatch
        | LedgerError::LocalCandidatePolicyRegression
        | LedgerError::LocalCandidatePolicyEpochCollision => result(
            event_id,
            AppendStatus::Rejected,
            Some(AppendReason::StalePolicyMatch),
        ),
        LedgerError::LegacySchemaDetected
        | LedgerError::LegacyMigrationLimitExceeded
        | LedgerError::SchemaVersionMismatch
        | LedgerError::ReplayLimitExceeded
        | LedgerError::Busy
        | LedgerError::DiskFull
        | LedgerError::StorageCorrupt
        | LedgerError::StorageFailure => result(
            event_id,
            AppendStatus::RetryableError,
            Some(AppendReason::StorageUnavailable),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    use tokio::sync::{oneshot, Semaphore};

    use super::{
        run_tracked_blocking_append, AppendAdmissionScope, AppendReason, AppendReply, AppendStatus,
    };

    #[test]
    fn append_result_vocabulary_has_stable_uppercase_spellings() {
        assert_eq!(AppendStatus::Accepted.as_str(), "ACCEPTED");
        assert_eq!(AppendStatus::Duplicate.as_str(), "DUPLICATE");
        assert_eq!(AppendStatus::Rejected.as_str(), "REJECTED");
        assert_eq!(AppendStatus::Quarantined.as_str(), "QUARANTINED");
        assert_eq!(AppendStatus::RetryableError.as_str(), "RETRYABLE_ERROR");

        assert_eq!(AppendReason::InvalidEnvelope.as_str(), "INVALID_ENVELOPE");
        assert_eq!(AppendReason::UnknownSchema.as_str(), "UNKNOWN_SCHEMA");
        assert_eq!(
            AppendReason::IntegrityOrSourceRejected.as_str(),
            "INTEGRITY_OR_SOURCE_REJECTED"
        );
        assert_eq!(AppendReason::ScopeMismatch.as_str(), "SCOPE_MISMATCH");
        assert_eq!(
            AppendReason::StalePolicyMatch.as_str(),
            "STALE_POLICY_MATCH"
        );
        assert_eq!(AppendReason::IdentityConflict.as_str(), "IDENTITY_CONFLICT");
        assert_eq!(
            AppendReason::StorageUnavailable.as_str(),
            "STORAGE_UNAVAILABLE"
        );

        assert_eq!(
            AppendAdmissionScope::LocalDevelopmentOnly.as_str(),
            "LOCAL_DEVELOPMENT_ONLY"
        );
    }

    #[test]
    fn canceled_waiter_keeps_blocking_work_inside_the_writer_fence() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("test runtime builds");
        runtime.block_on(async {
            let admission = Arc::new(Semaphore::new(1));
            let (entered_sender, entered_receiver) = oneshot::channel();
            let (release_sender, release_receiver) = mpsc::channel();
            let task_admission = Arc::clone(&admission);
            let waiter = tokio::spawn(async move {
                run_tracked_blocking_append(task_admission, move || {
                    entered_sender.send(()).expect("entry is observed");
                    release_receiver.recv().expect("worker is released");
                    Ok(AppendReply {
                        results: Vec::new(),
                        highest_durable_source_sequence: None,
                        update_hints: Vec::new(),
                        server_time: None,
                    })
                })
                .await
            });

            tokio::time::timeout(Duration::from_secs(1), entered_receiver)
                .await
                .expect("blocking work starts before the deadline")
                .expect("blocking work reports entry");
            waiter.abort();
            assert!(waiter.await.expect_err("waiter is canceled").is_cancelled());
            assert_eq!(admission.available_permits(), 0);

            release_sender.send(()).expect("blocking work is released");
            let permit = tokio::time::timeout(
                Duration::from_secs(1),
                Arc::clone(&admission).acquire_owned(),
            )
            .await
            .expect("writer fence becomes idle")
            .expect("writer fence remains open");
            drop(permit);
        });
    }
}
