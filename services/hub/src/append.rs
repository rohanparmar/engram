//! Transport-neutral small-batch Event append.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use engram_core::event::{
    EventSchemaRegistration, EventValidationError, SchemaAdmission, MAX_EVENT_ENVELOPE_BYTES,
};
use engram_core::proto::{ArtifactVersion, Compression, RequestContext};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_ledger::{EdgeLedger, LedgerError, LocalCandidateAppendOutcome};
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant};

/// Maximum number of exact Event wires admitted in one candidate batch.
pub const MAX_BATCH_EVENTS: usize = 64;
/// Maximum aggregate exact Event wire bytes admitted in one candidate batch.
pub const MAX_BATCH_BYTES: usize = 4 * 1024 * 1024;
const DRAFT_BATCH_HASH_DOMAIN: &[u8] = b"engram.append-events.batch-hash/draft-v1\0";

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
    let mut hash = Sha256::new();
    hash.update(DRAFT_BATCH_HASH_DOMAIN);
    hash.update(
        u64::try_from(event_wires.len())
            .unwrap_or(u64::MAX)
            .to_be_bytes(),
    );
    for wire in event_wires {
        hash.update(u64::try_from(wire.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(wire);
    }
    hash.finalize().into()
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
        if wire.len() > MAX_EVENT_ENVELOPE_BYTES {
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
pub struct EdgeEventBatchSink<'registry> {
    state: Arc<Mutex<EdgeEventBatchState<'registry>>>,
}

struct EdgeEventBatchState<'registry> {
    ledger: EdgeLedger,
    registrations: Vec<EventSchemaRegistration<'registry>>,
    policy: SourceAdmissionPolicySnapshot,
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
            })),
        })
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

            match ledger.append_local_candidate(matched) {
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
        let scope = scope.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                Self::append_now(&state, &scope, robot_boot_id, event_wires)
            })
            .await
            .map_err(|_| AppendError::SinkUnavailable)?
        })
    }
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
    use super::{AppendAdmissionScope, AppendReason, AppendStatus};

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
}
