//! One local-development sync session over the generated Tonic client.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::future::Future;
use std::num::NonZeroU64;
use std::path::Path;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{header, HeaderValue, Method, Request, StatusCode};
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    sync_message, EdgeRuntimeArtifactStatus, EdgeRuntimeBacklog, EdgeRuntimeDeclaredArtifact,
    EdgeRuntimeDegradedMode, EdgeRuntimeDegradedReason, EdgeRuntimeDegradedReasonCode,
    EdgeRuntimeDegradedSnapshot, EdgeRuntimeDisk, EdgeRuntimeDurableCapturePosture,
    EdgeRuntimeMemoryReadPosture, EdgeRuntimeObservation, EdgeRuntimeObservationStatus,
    EdgeRuntimeOperationalEnvelope, EdgeRuntimeProtectedActionPosture,
    EdgeRuntimeVerificationPosture, SyncMessage,
};
use engram_identity::read_bounded_pem_file;
use engram_mcap_adapter::{read_indexed_file, AdapterByteSha256, IndexLimits, IndexedMcapFile};
use engram_version::BuildInfo;
use http_body_util::BodyExt as _;
use hyper_util::client::legacy::Client as HttpClient;
use hyper_util::rt::TokioExecutor;
use tokio::sync::{mpsc, watch, Semaphore};
use tokio::time::{sleep, timeout};
use tokio_stream::wrappers::ReceiverStream;
use tonic::transport::{Certificate, ClientTlsConfig, Endpoint, Identity};
use uuid::Uuid;

use crate::degraded::{
    ActiveReason, DegradedConfig, DegradedMode, DegradedModes, DegradedReason, DegradedSnapshot,
    DurableCapturePosture, DurableMemoryHealth, HealthFact, HealthUpdate, HubSyncHealth,
    MemoryReadPosture, ProtectedActionPosture, StateMachineHealth, VerificationPosture,
};
use crate::evidence_queue::{
    EvidenceIdentity, EvidenceQueue, HubDurableEvidenceReceipt, UploadAttempt, UploadCandidate,
    UploadReceipt,
};
use crate::outbox::{EventOutbox, OutboxError, OutboxUsage};

use super::protocol::LocalSyncScope;
use super::protocol::{
    build_evidence_manifest, build_evidence_upload_complete, build_goodbye_with_observation,
    build_heartbeat_with_runtime_observation, build_hello_with_artifact_versions,
    build_legacy_goodbye, build_legacy_heartbeat, replay_evidence_upload_complete,
    restore_evidence_upload_ticket, validate_event_ack_with_durable_sequences,
    validate_evidence_durability_ack, validate_evidence_manifest_ack,
    validate_evidence_upload_ticket, validate_goodbye, validate_hello_ack, BackpressureController,
    LocalEventResultStatus, LocalEvidenceManifestDisposition, ProtocolError,
    ValidatedEvidenceUploadTicket, ValidatedHelloAck, ValidatedLocalEventResult,
};
use super::store::{BatchIdentity, EdgeSyncStore, LocalSyncPeerId, PendingEventBatch};
use super::{ArtifactHintState, EvidenceUploadConfig, LocalSyncConfig};

const OUTBOUND_CAPACITY: usize = 1;
const CLEAN_CLOSE_TIMEOUT: Duration = Duration::from_secs(1);
const CONNECTION_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(10);
const CREDENTIAL_READ_TIMEOUT: Duration = Duration::from_secs(2);
const MAXIMUM_OUTSTANDING_CREDENTIAL_READS: usize = 3;
const PROTOCOL_RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
const EVIDENCE_UPLOAD_TIMEOUT: Duration = Duration::from_secs(30);
const MAXIMUM_EVIDENCE_UPLOAD_BYTES: u64 = 64 * 1_024 * 1_024;
const EVIDENCE_UPLOAD_CAPABILITY_HEADER: &str = "x-engram-evidence-upload-capability";
const EVIDENCE_OBJECT_VERSION_HEADER: &str = "x-engram-evidence-object-version";
const IDLE_RECONNECT_DELAY: Duration = Duration::from_secs(5);
const INITIAL_FAILURE_BACKOFF: Duration = Duration::from_millis(250);
const MAXIMUM_FAILURE_BACKOFF: Duration = Duration::from_secs(5);
static CREDENTIAL_READ_PERMITS: Semaphore =
    Semaphore::const_new(MAXIMUM_OUTSTANDING_CREDENTIAL_READS);
#[cfg(test)]
static CUT_AFTER_PUT_BEFORE_UPLOAD_RECEIPT: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashSet<[u8; 16]>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashSet::new()));

/// Stable, value-free failure classes for the local sync candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalSyncError {
    /// The exact-version Edge sync journal could not open or transition.
    Storage,
    /// The loopback Tonic stream could not connect, send, receive, or close.
    Transport,
    /// A remote Draft message failed the strict protocol projection.
    Protocol,
    /// A local sync state-machine or arithmetic invariant failed.
    LocalInvariant,
    /// The Hub durably requested a later attempt for at least one Event.
    RemoteRetryable,
    /// Degraded mode stopped memory-dependent synchronization.
    MemoryStopped,
}

impl LocalSyncError {
    /// Stable machine-readable failure code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Storage => "SYNC_STORAGE_UNAVAILABLE",
            Self::Transport => "SYNC_TRANSPORT_UNAVAILABLE",
            Self::Protocol => "SYNC_PROTOCOL_REJECTED",
            Self::LocalInvariant => "SYNC_LOCAL_INVARIANT_VIOLATION",
            Self::RemoteRetryable => "SYNC_REMOTE_RETRYABLE",
            Self::MemoryStopped => "SYNC_MEMORY_STOPPED",
        }
    }
}

impl Display for LocalSyncError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl Error for LocalSyncError {}

/// Bounded receipt for one clean local session.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocalSyncRunSummary {
    /// Event batches transactionally resolved during this connection.
    pub batches_applied: u64,
    /// Ordered Event results transactionally recorded during this connection.
    pub events_resolved: u64,
    /// MCAP payloads successfully written through a validated loopback ticket.
    pub evidence_uploaded: u64,
    /// Exact Evidence items acknowledged durable by the local Hub candidate.
    pub evidence_durable: u64,
    /// Authenticated local-development backpressure directives applied and
    /// acknowledged during this connection.
    pub backpressure_directives_applied: u64,
    /// Complete validated Hub site artifact snapshot, for comparison only.
    pub artifact_update_hints: Vec<engram_core::proto::ArtifactVersion>,
}

/// Opens one stream, uploads all currently eligible local Events, and closes.
///
/// Existing pending work is replayed with the same message, batch, digest, and
/// canonical body identity. Only the current session envelope changes. This
/// function is public so the local Hub acceptance harness exercises the same
/// generated client and journal used by `engramd`.
///
/// # Errors
///
/// Fails closed on storage, transport, generated-message, Scope, cursor,
/// receipt, or acknowledgement mismatches. A lost response leaves the staged
/// operation pending for the next call.
pub async fn synchronize_local_events_until_idle(
    ledger_path: impl AsRef<Path>,
    config: LocalSyncConfig,
) -> Result<LocalSyncRunSummary, LocalSyncError> {
    let ledger_path = ledger_path.as_ref();
    let modes = capture_only_degraded_modes()?;
    let mut health = SyncHealthReporter::new(modes);
    let mut store = open_sync_store(ledger_path, &config, Some(&health))?;
    synchronize_store_until_idle(ledger_path, &mut store, &config, Some(&mut health), None).await
}

/// Reconnects the bounded local Event session until daemon shutdown.
pub(crate) async fn run_reconnecting_local_event_sync(
    ledger_path: PathBuf,
    config: LocalSyncConfig,
    mut shutdown: watch::Receiver<bool>,
    degraded_modes: DegradedModes,
    artifact_hints: ArtifactHintState,
) {
    let mut failure_backoff = INITIAL_FAILURE_BACKOFF;
    let mut health = SyncHealthReporter::new(degraded_modes);
    loop {
        if *shutdown.borrow() {
            return;
        }
        if health.memory_stopped() {
            if wait_for_shutdown_or_delay(&mut shutdown, IDLE_RECONNECT_DELAY).await {
                return;
            }
            continue;
        }

        let mut store = match open_sync_store(&ledger_path, &config, Some(&health)) {
            Ok(store) => store,
            Err(LocalSyncError::MemoryStopped) => {
                if wait_for_shutdown_or_delay(&mut shutdown, IDLE_RECONNECT_DELAY).await {
                    return;
                }
                continue;
            }
            Err(error) => {
                health.report_failure(error);
                if wait_for_shutdown_or_delay(&mut shutdown, IDLE_RECONNECT_DELAY).await {
                    return;
                }
                continue;
            }
        };
        let has_work = match local_work_requires_connection(
            &ledger_path,
            &mut store,
            &config,
            Some(&health),
        ) {
            Ok(has_work) => has_work,
            Err(LocalSyncError::MemoryStopped) => false,
            Err(error) => {
                health.report_failure(error);
                false
            }
        };
        if health.memory_stopped() || !has_work {
            if wait_for_shutdown_or_delay(&mut shutdown, IDLE_RECONNECT_DELAY).await {
                return;
            }
            continue;
        }
        let session_modes = health.degraded_modes.clone();
        let result = tokio::select! {
            changed = shutdown.changed() => {
                let _ = changed;
                return;
            }
            result = run_while_memory_reads_allowed(
                &session_modes,
                synchronize_store_until_idle(
                    &ledger_path,
                    &mut store,
                    &config,
                    Some(&mut health),
                    Some(&artifact_hints),
                ),
            ) => result,
        };
        health.report_disconnected();
        let delay = match result {
            Ok(_) => {
                failure_backoff = INITIAL_FAILURE_BACKOFF;
                IDLE_RECONNECT_DELAY
            }
            Err(LocalSyncError::MemoryStopped) => IDLE_RECONNECT_DELAY,
            Err(error) => {
                health.report_failure(error);
                let current = failure_backoff;
                failure_backoff = failure_backoff
                    .checked_mul(2)
                    .unwrap_or(MAXIMUM_FAILURE_BACKOFF)
                    .min(MAXIMUM_FAILURE_BACKOFF);
                current
            }
        };
        if wait_for_shutdown_or_delay(&mut shutdown, delay).await {
            return;
        }
    }
}

async fn wait_for_shutdown_or_delay(shutdown: &mut watch::Receiver<bool>, delay: Duration) -> bool {
    tokio::select! {
        changed = shutdown.changed() => {
            let _ = changed;
            true
        }
        () = sleep(delay) => false,
    }
}

async fn run_while_memory_reads_allowed<T>(
    degraded_modes: &DegradedModes,
    operation: impl Future<Output = Result<T, LocalSyncError>>,
) -> Result<T, LocalSyncError> {
    let mut signal = degraded_modes.subscribe_memory_read_signal();
    let initial = *signal.borrow();
    if !initial.allowed() {
        return Err(LocalSyncError::MemoryStopped);
    }
    tokio::select! {
        result = operation => result,
        changed = signal.wait_for(|current| {
            !current.allowed() || current.stop_generation() != initial.stop_generation()
        }) => {
            let _ = changed;
            Err(LocalSyncError::MemoryStopped)
        }
    }
}

struct SyncHealthReporter {
    degraded_modes: DegradedModes,
    hub_revision: u64,
    durable_memory_revision: u64,
    state_machine_revision: u64,
    hub_connected: bool,
}

impl SyncHealthReporter {
    fn new(degraded_modes: DegradedModes) -> Self {
        Self {
            degraded_modes,
            hub_revision: 1,
            durable_memory_revision: 1,
            state_machine_revision: 1,
            hub_connected: false,
        }
    }

    fn report_failure(&mut self, error: LocalSyncError) {
        let update = match error {
            LocalSyncError::Transport
            | LocalSyncError::Protocol
            | LocalSyncError::RemoteRetryable
            | LocalSyncError::MemoryStopped => {
                self.report_disconnected();
                return;
            }
            LocalSyncError::Storage => HealthUpdate::DurableMemory(HealthFact {
                revision: next_revision(&mut self.durable_memory_revision),
                state: DurableMemoryHealth::Critical,
            }),
            LocalSyncError::LocalInvariant => HealthUpdate::StateMachine(HealthFact {
                revision: next_revision(&mut self.state_machine_revision),
                state: StateMachineHealth::InvariantViolation,
            }),
        };
        let _ = self.degraded_modes.update(update);
    }

    fn report_connected(&mut self) {
        if self.hub_connected {
            return;
        }
        self.hub_connected = true;
        let _ = self
            .degraded_modes
            .update(HealthUpdate::HubSync(HealthFact {
                revision: next_revision(&mut self.hub_revision),
                state: HubSyncHealth::AuthenticatedReachable,
            }));
    }

    fn report_disconnected(&mut self) {
        if !self.hub_connected {
            return;
        }
        self.hub_connected = false;
        let _ = self
            .degraded_modes
            .update(HealthUpdate::HubSync(HealthFact {
                revision: next_revision(&mut self.hub_revision),
                state: HubSyncHealth::Disconnected,
            }));
    }

    fn memory_stopped(&self) -> bool {
        self.degraded_modes.snapshot().mode == DegradedMode::SafeStopMemory
    }
}

fn next_revision(revision: &mut u64) -> NonZeroU64 {
    *revision = revision.checked_add(1).unwrap_or(u64::MAX);
    NonZeroU64::new(*revision).expect("health revision starts non-zero")
}

fn open_sync_store(
    ledger_path: &Path,
    config: &LocalSyncConfig,
    health: Option<&SyncHealthReporter>,
) -> Result<EdgeSyncStore, LocalSyncError> {
    let peer_id =
        LocalSyncPeerId::try_new(config.peer_id()).map_err(|_| LocalSyncError::LocalInvariant)?;
    guarded_store_operation(health, || EdgeSyncStore::open(ledger_path, peer_id))
}

fn guarded_store_operation<T, E>(
    health: Option<&SyncHealthReporter>,
    operation: impl FnOnce() -> Result<T, E>,
) -> Result<T, LocalSyncError> {
    let result = match health {
        Some(health) => health
            .degraded_modes
            .with_memory_read_admission(operation)
            .ok_or(LocalSyncError::MemoryStopped)?,
        None => operation(),
    };
    result.map_err(|_| LocalSyncError::Storage)
}

fn with_runtime_capture_admission<T>(
    health: Option<&SyncHealthReporter>,
    operation: impl FnOnce() -> Result<T, LocalSyncError>,
) -> Result<T, LocalSyncError> {
    match health {
        Some(health) => health
            .degraded_modes
            .with_memory_read_admission(operation)
            .ok_or(LocalSyncError::MemoryStopped)?,
        None => operation(),
    }
}

fn local_work_requires_connection(
    ledger_path: &Path,
    store: &mut EdgeSyncStore,
    config: &LocalSyncConfig,
    health: Option<&SyncHealthReporter>,
) -> Result<bool, LocalSyncError> {
    let scope = config.scope();
    let Some(resume) = guarded_store_operation(health, || store.resume_state(&scope))? else {
        return Ok(true);
    };
    if resume.pending().is_some() {
        return Ok(true);
    }
    if guarded_store_operation(health, || store.has_eligible_event(&scope))? {
        return Ok(true);
    }
    if config.evidence_upload().is_none() {
        return Ok(false);
    }
    let queue = guarded_store_operation(health, || EvidenceQueue::open(ledger_path))?;
    guarded_store_operation(health, || {
        queue.next_eligible(MAXIMUM_EVIDENCE_UPLOAD_BYTES)
    })
    .map(|candidate| candidate.is_some())
}

async fn synchronize_store_until_idle(
    ledger_path: &Path,
    store: &mut EdgeSyncStore,
    config: &LocalSyncConfig,
    mut health: Option<&mut SyncHealthReporter>,
    artifact_hints: Option<&ArtifactHintState>,
) -> Result<LocalSyncRunSummary, LocalSyncError> {
    let scope = config.scope();
    let mut evidence_queue = config
        .evidence_upload()
        .map(|_| guarded_store_operation(health.as_deref(), || EvidenceQueue::open(ledger_path)))
        .transpose()?;
    let mut sync = establish_local_sync(store, config, &mut health, artifact_hints).await?;
    let heartbeat_permit =
        within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, sync.outbound.reserve()).await?;
    enqueue_initial_heartbeat(
        ledger_path,
        config,
        health.as_deref(),
        evidence_queue.as_ref(),
        &sync,
        heartbeat_permit,
    )?;
    let mut summary = LocalSyncRunSummary {
        artifact_update_hints: sync.session.artifact_update_hints().to_vec(),
        ..LocalSyncRunSummary::default()
    };
    loop {
        let maximum_events = usize::try_from(
            sync.backpressure
                .maximum_event_batch_size(SystemTime::now()),
        )
        .map_err(|_| LocalSyncError::Protocol)?;
        let identity = BatchIdentity::try_new(new_id(), new_id(), new_id())
            .map_err(|_| LocalSyncError::LocalInvariant)?;
        let pending = guarded_store_operation(health.as_deref(), || {
            store.stage_next_event_batch(&scope, identity, maximum_events)
        })?;
        let Some(pending) = pending else {
            let (Some(_), Some(queue)) = (config.evidence_upload(), evidence_queue.as_mut()) else {
                close_established_sync(&mut sync, &mut summary).await?;
                return Ok(summary);
            };
            if let Some(resume_at) = sync.backpressure.evidence_resume_at(SystemTime::now()) {
                let delay = resume_at
                    .duration_since(SystemTime::now())
                    .unwrap_or_default()
                    .min(Duration::from_millis(100));
                sleep(delay).await;
                continue;
            }
            let candidate = guarded_store_operation(health.as_deref(), || {
                queue.next_eligible(sync.session.maximum_evidence_batch_bytes())
            })?;
            let Some(candidate) = candidate else {
                if sync.session.maximum_evidence_batch_bytes() == 0
                    && guarded_store_operation(health.as_deref(), || {
                        queue.next_eligible(MAXIMUM_EVIDENCE_UPLOAD_BYTES)
                    })?
                    .is_some()
                {
                    return Err(LocalSyncError::Protocol);
                }
                close_established_sync(&mut sync, &mut summary).await?;
                return Ok(summary);
            };

            // `stage_next_event_batch` completes a BEGIN IMMEDIATE transaction
            // before the lower-priority read. M3-005 has one local sync client;
            // a later Event is observed at the top of the next iteration.
            synchronize_one_local_evidence(
                &scope,
                &sync.session,
                config,
                queue,
                candidate,
                &sync.outbound,
                &mut sync.inbound,
                &mut sync.backpressure,
                health.as_deref(),
                &mut summary,
            )
            .await?;
            continue;
        };
        let retryable = synchronize_one_local_event(
            &scope,
            sync.session.session_id(),
            pending,
            store,
            &sync.outbound,
            &mut sync.inbound,
            &mut sync.backpressure,
            health.as_deref(),
            &mut summary,
        )
        .await?;
        if retryable {
            close_established_sync(&mut sync, &mut summary).await?;
            return Err(LocalSyncError::RemoteRetryable);
        }
    }
}

struct EstablishedLocalSync {
    outbound: mpsc::Sender<SyncMessage>,
    inbound: tonic::Streaming<SyncMessage>,
    session: ValidatedHelloAck,
    backpressure: BackpressureController,
    last_local_source_sequence: u64,
}

fn enqueue_initial_heartbeat(
    ledger_path: &Path,
    config: &LocalSyncConfig,
    health: Option<&SyncHealthReporter>,
    evidence_queue: Option<&EvidenceQueue>,
    sync: &EstablishedLocalSync,
    permit: mpsc::Permit<'_, SyncMessage>,
) -> Result<(), LocalSyncError> {
    with_runtime_capture_admission(health, || {
        let scope = config.scope();
        let heartbeat = if sync.session.runtime_observations_enabled() {
            let evidence_usage = evidence_queue.and_then(|queue| queue.usage().ok());
            build_heartbeat_with_runtime_observation(
                &scope,
                sync.session.session_id(),
                sync.session.cursor().clone(),
                sync.last_local_source_sequence,
                1,
                observed_at_now()?,
                runtime_observation(ledger_path, config, health, evidence_usage),
                new_id(),
                new_id(),
            )
        } else {
            build_legacy_heartbeat(
                &scope,
                sync.session.session_id(),
                sync.session.cursor().clone(),
                sync.last_local_source_sequence,
                new_id(),
                new_id(),
            )
        }
        .map_err(|_| LocalSyncError::LocalInvariant)?;
        permit.send(heartbeat);
        Ok(())
    })
}

async fn close_established_sync(
    sync: &mut EstablishedLocalSync,
    summary: &mut LocalSyncRunSummary,
) -> Result<(), LocalSyncError> {
    close_cleanly(
        &sync.outbound,
        &mut sync.inbound,
        sync.session.session_id(),
        2,
        sync.session.runtime_observations_enabled(),
        &mut sync.backpressure,
        &mut summary.backpressure_directives_applied,
    )
    .await
}

async fn establish_local_sync(
    store: &mut EdgeSyncStore,
    config: &LocalSyncConfig,
    health: &mut Option<&mut SyncHealthReporter>,
    artifact_hints: Option<&ArtifactHintState>,
) -> Result<EstablishedLocalSync, LocalSyncError> {
    let scope = config.scope();
    let offered_versions = BuildInfo::current()
        .emp_supported_versions
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let resume_state = guarded_store_operation(health.as_deref(), || store.resume_state(&scope))?;
    let resume_cursor = resume_state
        .as_ref()
        .map(|state| state.cursor().proto().clone());
    let hello = build_hello_with_artifact_versions(
        &scope,
        &offered_versions,
        config.local_artifact_versions(),
        resume_cursor.clone(),
        new_id(),
        new_id(),
    )
    .map_err(|_| LocalSyncError::LocalInvariant)?;

    let mut client = connect_client(config).await?;
    let (outbound, receiver) = mpsc::channel(OUTBOUND_CAPACITY);
    within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(hello.clone())).await?;
    let mut inbound = within_transport_deadline(
        PROTOCOL_RESPONSE_TIMEOUT,
        client.synchronize(ReceiverStream::new(receiver)),
    )
    .await?
    .into_inner();
    let hello_response = next_message(&mut inbound).await?;
    let session = validate_hello_ack(
        &scope,
        &offered_versions,
        resume_cursor.as_ref(),
        resume_state
            .as_ref()
            .is_some_and(|state| state.pending().is_some()),
        &hello,
        &hello_response,
    )
    .map_err(|_| LocalSyncError::Protocol)?;
    let backpressure = BackpressureController::new(
        &session,
        config.tls().is_some(),
        config.evidence_upload().is_some(),
    );
    if config.tls().is_some() {
        if let Some(health) = health.as_deref_mut() {
            health.report_connected();
        }
    }
    if resume_state.is_none() {
        guarded_store_operation(health.as_deref(), || {
            store.install_initial_cursor(&scope, &session)
        })?;
    }
    if let Some(artifact_hints) = artifact_hints {
        artifact_hints.observe(session.artifact_update_hints());
    }
    let last_local_source_sequence = resume_state
        .as_ref()
        .and_then(|state| {
            state
                .cursor()
                .proto()
                .durably_resolved_through_source_sequence
        })
        .unwrap_or_default();
    Ok(EstablishedLocalSync {
        outbound,
        inbound,
        session,
        backpressure,
        last_local_source_sequence,
    })
}

#[allow(clippy::too_many_arguments)]
async fn synchronize_one_local_event(
    scope: &LocalSyncScope,
    session_id: [u8; 16],
    pending: PendingEventBatch,
    store: &mut EdgeSyncStore,
    outbound: &mpsc::Sender<SyncMessage>,
    inbound: &mut tonic::Streaming<SyncMessage>,
    backpressure: &mut BackpressureController,
    health: Option<&SyncHealthReporter>,
    summary: &mut LocalSyncRunSummary,
) -> Result<bool, LocalSyncError> {
    let request = pending_message(&pending, session_id);
    within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(request.clone())).await?;
    let response = await_expected(
        outbound,
        inbound,
        backpressure,
        &mut summary.backpressure_directives_applied,
    )
    .await?;
    let previously_durable = guarded_store_operation(health, || {
        store.durable_source_sequences_after_cursor(scope)
    })?;
    let acknowledgement =
        validate_event_ack_with_durable_sequences(scope, &request, &response, &previously_durable)
            .map_err(|_| LocalSyncError::Protocol)?;
    let result_count =
        u64::try_from(acknowledgement.results.len()).map_err(|_| LocalSyncError::LocalInvariant)?;
    guarded_store_operation(health, || {
        store.apply_local_event_ack(scope, &acknowledgement)
    })?;
    summary.batches_applied = checked_increment(summary.batches_applied)?;
    summary.events_resolved = summary
        .events_resolved
        .checked_add(result_count)
        .ok_or(LocalSyncError::LocalInvariant)?;
    Ok(retryable_results_require_reconnect(
        &acknowledgement.results,
    ))
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "the bounded Evidence state machine keeps its ordered durable and network transitions together"
)]
async fn synchronize_one_local_evidence(
    scope: &LocalSyncScope,
    session: &ValidatedHelloAck,
    config: &LocalSyncConfig,
    queue: &mut EvidenceQueue,
    candidate: UploadCandidate,
    outbound: &mpsc::Sender<SyncMessage>,
    inbound: &mut tonic::Streaming<SyncMessage>,
    backpressure: &mut BackpressureController,
    health: Option<&SyncHealthReporter>,
    summary: &mut LocalSyncRunSummary,
) -> Result<(), LocalSyncError> {
    let upload_config = config
        .evidence_upload()
        .ok_or(LocalSyncError::LocalInvariant)?;
    let identity = candidate.identity();
    let entry = candidate.descriptor().manifest_entry();
    let complete = if candidate.uploaded() {
        let pending = candidate
            .pending_completion()
            .ok_or(LocalSyncError::LocalInvariant)?;
        let attempt = candidate
            .pending_attempt()
            .ok_or(LocalSyncError::LocalInvariant)?;
        if !attempt.matches_binding(
            scope.tenant_id(),
            scope.site_id(),
            scope.robot_id(),
            scope.robot_boot_id(),
            config.peer_id(),
            upload_config.capability_sha256(),
            upload_config.upload_origin(),
        ) {
            return Err(LocalSyncError::LocalInvariant);
        }
        replay_evidence_upload_complete(
            session,
            &entry,
            pending.ticket_id(),
            pending.message_id(),
            pending.trace_id(),
        )
        .map_err(map_evidence_protocol_error)?
    } else {
        let opened = read_exact_local_mcap(
            upload_config,
            candidate.descriptor().local_locator(),
            identity,
        )
        .await?;
        let (attempt, ticket) = if let Some(pending) = candidate
            .pending_attempt()
            .filter(|attempt| !attempt.expired_at(SystemTime::now()))
        {
            if !pending.matches_binding(
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
                config.peer_id(),
                upload_config.capability_sha256(),
                upload_config.upload_origin(),
            ) {
                return Err(LocalSyncError::LocalInvariant);
            }
            let ticket = restore_evidence_upload_ticket(
                &entry,
                pending.ticket_id(),
                pending.upload_uri(),
                upload_config.upload_origin(),
                pending.expires_at_seconds(),
                pending.expires_at_nanos(),
                SystemTime::now(),
            )
            .map_err(map_evidence_protocol_error)?;
            (
                UploadAttempt::new(
                    identity,
                    scope.tenant_id(),
                    scope.site_id(),
                    scope.robot_id(),
                    scope.robot_boot_id(),
                    config.peer_id(),
                    upload_config.capability_sha256(),
                    upload_config.upload_origin().to_owned(),
                    pending.ticket_id(),
                    pending.upload_uri().to_owned(),
                    pending.expires_at_seconds(),
                    pending.expires_at_nanos(),
                    pending.message_id(),
                    pending.trace_id(),
                ),
                ticket,
            )
        } else {
            let manifest = build_evidence_manifest(
                scope,
                session,
                entry.clone(),
                new_id(),
                new_id(),
                new_id(),
            )
            .map_err(map_evidence_protocol_error)?;
            within_transport_deadline(
                PROTOCOL_RESPONSE_TIMEOUT,
                outbound.send(manifest.message.clone()),
            )
            .await?;
            let manifest_response = await_expected(
                outbound,
                inbound,
                backpressure,
                &mut summary.backpressure_directives_applied,
            )
            .await?;
            match validate_evidence_manifest_ack(&manifest.message, &manifest_response)
                .map_err(map_evidence_protocol_error)?
            {
                LocalEvidenceManifestDisposition::AlreadyDurable(receipt) => {
                    guarded_store_operation(health, || {
                        queue.record_local_development_hub_durability(
                            HubDurableEvidenceReceipt::local_development_only(
                                receipt.receipt_id(),
                                identity,
                            ),
                        )
                    })?;
                    summary.evidence_durable = checked_increment(summary.evidence_durable)?;
                    return Ok(());
                }
                LocalEvidenceManifestDisposition::UploadRequired => {}
            }
            let ticket_response = await_expected(
                outbound,
                inbound,
                backpressure,
                &mut summary.backpressure_directives_applied,
            )
            .await?;
            let ticket = validate_evidence_upload_ticket(
                &manifest.message,
                &ticket_response,
                manifest.entry(),
                upload_config.upload_origin(),
                SystemTime::now(),
            )
            .map_err(map_evidence_protocol_error)?;
            let attempt = UploadAttempt::new(
                identity,
                scope.tenant_id(),
                scope.site_id(),
                scope.robot_id(),
                scope.robot_boot_id(),
                config.peer_id(),
                upload_config.capability_sha256(),
                upload_config.upload_origin().to_owned(),
                ticket.ticket_id(),
                ticket.upload_uri().to_string(),
                ticket.expires_at_seconds(),
                ticket.expires_at_nanos(),
                new_id(),
                new_id(),
            );
            guarded_store_operation(health, || {
                queue.record_local_development_upload_attempt(attempt.clone())
            })?;
            (attempt, ticket)
        };
        let object_version =
            upload_exact_local_mcap(upload_config, identity, &ticket, opened).await?;
        #[cfg(test)]
        {
            let mut cut = CUT_AFTER_PUT_BEFORE_UPLOAD_RECEIPT.lock().unwrap();
            if cut.remove(&identity.evidence_id()) {
                return Err(LocalSyncError::Transport);
            }
        }
        let complete = build_evidence_upload_complete(
            session,
            &ticket,
            &object_version,
            attempt.pending().message_id(),
            attempt.pending().trace_id(),
        )
        .map_err(map_evidence_protocol_error)?;
        guarded_store_operation(health, || {
            queue.record_local_development_upload_completion(UploadReceipt::from_attempt(
                identity.evidence_id(),
                &attempt,
            ))
        })?;
        summary.evidence_uploaded = checked_increment(summary.evidence_uploaded)?;
        complete
    };
    within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(complete.clone())).await?;
    let durability_response = await_expected(
        outbound,
        inbound,
        backpressure,
        &mut summary.backpressure_directives_applied,
    )
    .await?;
    let receipt = validate_evidence_durability_ack(&complete, &durability_response)
        .map_err(map_evidence_protocol_error)?;
    guarded_store_operation(health, || {
        queue.record_local_development_hub_durability(
            HubDurableEvidenceReceipt::local_development_only(receipt.receipt_id(), identity),
        )
    })?;
    summary.evidence_durable = checked_increment(summary.evidence_durable)?;
    Ok(())
}

async fn upload_exact_local_mcap(
    config: &EvidenceUploadConfig,
    identity: EvidenceIdentity,
    ticket: &ValidatedEvidenceUploadTicket,
    opened: IndexedMcapFile,
) -> Result<String, LocalSyncError> {
    if ticket.evidence_id() != identity.evidence_id()
        || ticket.evidence_sha256() != identity.sha256()
        || ticket.evidence_byte_size() != identity.byte_size()
    {
        return Err(LocalSyncError::Protocol);
    }
    let object_version = upload_mcap_bytes(config, ticket, opened).await?;
    if object_version != lowercase_hex(identity.sha256()) {
        return Err(LocalSyncError::Protocol);
    }
    Ok(object_version)
}

async fn read_exact_local_mcap(
    config: &EvidenceUploadConfig,
    local_locator: &str,
    identity: EvidenceIdentity,
) -> Result<IndexedMcapFile, LocalSyncError> {
    let root = config.evidence_root().to_path_buf();
    let relative_path = PathBuf::from(local_locator);
    let digest = AdapterByteSha256::from_bytes(identity.sha256());
    let limits = evidence_index_limits(identity.byte_size());
    let opened = tokio::task::spawn_blocking(move || {
        read_indexed_file(&root, &relative_path, Some(digest), &limits)
    })
    .await
    .map_err(|_| LocalSyncError::LocalInvariant)?
    .map_err(|_| LocalSyncError::LocalInvariant)?;
    if opened.index().file_bytes != identity.byte_size() {
        return Err(LocalSyncError::LocalInvariant);
    }
    Ok(opened)
}

async fn upload_mcap_bytes(
    config: &EvidenceUploadConfig,
    ticket: &ValidatedEvidenceUploadTicket,
    opened: IndexedMcapFile,
) -> Result<String, LocalSyncError> {
    put_evidence_bytes(
        config.capability(),
        ticket.upload_uri().clone(),
        ticket.evidence_byte_size(),
        opened.bytes().to_vec(),
    )
    .await
}

async fn put_evidence_bytes(
    capability: &str,
    upload_uri: axum::http::Uri,
    expected_bytes: u64,
    bytes: Vec<u8>,
) -> Result<String, LocalSyncError> {
    if u64::try_from(bytes.len()).ok() != Some(expected_bytes) {
        return Err(LocalSyncError::LocalInvariant);
    }
    let capability =
        HeaderValue::try_from(capability).map_err(|_| LocalSyncError::LocalInvariant)?;
    let request = Request::builder()
        .method(Method::PUT)
        .uri(upload_uri)
        .header(header::CONTENT_LENGTH, expected_bytes)
        .header(EVIDENCE_UPLOAD_CAPABILITY_HEADER, capability)
        .body(Body::from(bytes))
        .map_err(|_| LocalSyncError::LocalInvariant)?;
    let client = HttpClient::builder(TokioExecutor::new()).build_http();
    timeout(EVIDENCE_UPLOAD_TIMEOUT, async move {
        let response = client
            .request(request)
            .await
            .map_err(|_| LocalSyncError::Transport)?;
        if response.status() != StatusCode::OK && response.status() != StatusCode::CREATED {
            return Err(LocalSyncError::Protocol);
        }
        let mut object_versions = response
            .headers()
            .get_all(EVIDENCE_OBJECT_VERSION_HEADER)
            .iter();
        let object_version = object_versions
            .next()
            .and_then(|value| value.to_str().ok())
            .ok_or(LocalSyncError::Protocol)?
            .to_owned();
        if object_versions.next().is_some() {
            return Err(LocalSyncError::Protocol);
        }
        let mut body = response.into_body();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| LocalSyncError::Transport)?;
            if frame.data_ref().is_some_and(|data| !data.is_empty())
                || frame.trailers_ref().is_some()
            {
                return Err(LocalSyncError::Protocol);
            }
        }
        Ok(object_version)
    })
    .await
    .map_err(|_| LocalSyncError::Transport)?
}

const fn evidence_index_limits(maximum_file_bytes: u64) -> IndexLimits {
    IndexLimits {
        max_file_bytes: maximum_file_bytes,
        max_record_bytes: 16 * 1_024 * 1_024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1_024 * 1_024,
        max_total_decoded_chunk_bytes: 256 * 1_024 * 1_024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1_024 * 1_024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1_024 * 1_024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1_024 * 1_024,
        max_string_bytes: 64 * 1_024,
        max_attachment_records: 1_024,
    }
}

fn checked_increment(value: u64) -> Result<u64, LocalSyncError> {
    value.checked_add(1).ok_or(LocalSyncError::LocalInvariant)
}

fn lowercase_hex(value: [u8; 32]) -> String {
    use std::fmt::Write as _;

    let mut output = String::with_capacity(64);
    for byte in value {
        write!(&mut output, "{byte:02x}").expect("writing to a String cannot fail");
    }
    output
}

const fn map_evidence_protocol_error(error: ProtocolError) -> LocalSyncError {
    if matches!(error, ProtocolError::RemoteRetryable) {
        LocalSyncError::RemoteRetryable
    } else {
        LocalSyncError::Protocol
    }
}

#[cfg(test)]
mod evidence_upload_tests {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    use axum::extract::State;
    use axum::http::HeaderMap;
    use axum::response::IntoResponse;
    use axum::routing::put;
    use axum::Router;

    use super::*;

    const TEST_CAPABILITY: &str = "local-test-upload-capability-0001";
    const TEST_VERSION: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[tokio::test]
    async fn evidence_put_is_exact_and_never_follows_redirects() {
        let accepted = Arc::new(AtomicU64::new(0));
        let application = Router::new()
            .route("/upload", put(accept_upload))
            .route("/redirect", put(redirect_upload))
            .route("/non-empty", put(non_empty_upload))
            .with_state(accepted.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("loopback listener binds");
        let address = listener.local_addr().expect("listener has address");
        let server = tokio::spawn(async move { axum::serve(listener, application).await });

        let version = put_evidence_bytes(
            TEST_CAPABILITY,
            format!("http://{address}/upload").parse().unwrap(),
            3,
            vec![1, 2, 3],
        )
        .await
        .expect("exact empty-body upload succeeds");
        assert_eq!(version, TEST_VERSION);
        assert_eq!(accepted.load(Ordering::SeqCst), 1);

        assert_eq!(
            put_evidence_bytes(
                TEST_CAPABILITY,
                format!("http://{address}/redirect").parse().unwrap(),
                3,
                vec![1, 2, 3],
            )
            .await,
            Err(LocalSyncError::Protocol),
        );
        assert_eq!(accepted.load(Ordering::SeqCst), 1);

        assert_eq!(
            put_evidence_bytes(
                TEST_CAPABILITY,
                format!("http://{address}/non-empty").parse().unwrap(),
                3,
                vec![1, 2, 3],
            )
            .await,
            Err(LocalSyncError::Protocol),
        );
        server.abort();
    }

    async fn accept_upload(
        State(accepted): State<Arc<AtomicU64>>,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> impl IntoResponse {
        assert_eq!(
            headers
                .get(EVIDENCE_UPLOAD_CAPABILITY_HEADER)
                .and_then(|value| value.to_str().ok()),
            Some(TEST_CAPABILITY),
        );
        assert_eq!(body.as_ref(), [1, 2, 3]);
        accepted.fetch_add(1, Ordering::SeqCst);
        (
            StatusCode::CREATED,
            [(EVIDENCE_OBJECT_VERSION_HEADER, TEST_VERSION)],
        )
    }

    async fn redirect_upload() -> impl IntoResponse {
        (
            StatusCode::TEMPORARY_REDIRECT,
            [(header::LOCATION, "/upload")],
        )
    }

    async fn non_empty_upload() -> impl IntoResponse {
        (
            StatusCode::OK,
            [(EVIDENCE_OBJECT_VERSION_HEADER, TEST_VERSION)],
            "unexpected",
        )
    }
}

async fn connect_client(
    config: &LocalSyncConfig,
) -> Result<EngramMemoryServiceClient<tonic::transport::Channel>, LocalSyncError> {
    let mut endpoint = Endpoint::from_shared(config.endpoint().to_owned())
        .map_err(|_| LocalSyncError::Transport)?
        .connect_timeout(CONNECTION_ATTEMPT_TIMEOUT);
    if let Some(tls) = config.tls() {
        let (certificate, private_key, ca_certificate) = tokio::try_join!(
            read_credential_file(tls.certificate_path()),
            read_credential_file(tls.private_key_path()),
            read_credential_file(tls.ca_certificate_path()),
        )?;
        let tls = ClientTlsConfig::new()
            .identity(Identity::from_pem(certificate, private_key))
            .ca_certificate(Certificate::from_pem(ca_certificate))
            .domain_name(tls.server_name())
            .timeout(CONNECTION_ATTEMPT_TIMEOUT);
        endpoint = endpoint
            .tls_config(tls)
            .map_err(|_| LocalSyncError::Transport)?;
    }
    let channel = within_transport_deadline(CONNECTION_ATTEMPT_TIMEOUT, endpoint.connect()).await?;
    Ok(EngramMemoryServiceClient::new(channel))
}

async fn read_credential_file(path: &Path) -> Result<Vec<u8>, LocalSyncError> {
    let path = path.to_path_buf();
    let read = async move {
        let permit = CREDENTIAL_READ_PERMITS
            .acquire()
            .await
            .map_err(|_| LocalSyncError::Transport)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            read_bounded_pem_file(&path)
        })
        .await
        .map_err(|_| LocalSyncError::Transport)
    };
    within_transport_deadline(CREDENTIAL_READ_TIMEOUT, read)
        .await?
        .map_err(|_| LocalSyncError::Transport)
}

fn retryable_results_require_reconnect(results: &[ValidatedLocalEventResult]) -> bool {
    results
        .iter()
        .any(|result| result.status == LocalEventResultStatus::Retryable)
}

fn pending_message(pending: &PendingEventBatch, session_id: [u8; 16]) -> SyncMessage {
    SyncMessage {
        message_id: pending.message_id().to_vec(),
        trace_id: pending.trace_id().to_vec(),
        session_id: session_id.to_vec(),
        in_reply_to_message_id: Vec::new(),
        operation_digest: pending.operation_digest().to_vec(),
        body: Some(sync_message::Body::EventBatch(pending.body().clone())),
    }
}

async fn next_message(
    inbound: &mut tonic::Streaming<SyncMessage>,
) -> Result<SyncMessage, LocalSyncError> {
    within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, inbound.message())
        .await?
        .ok_or(LocalSyncError::Transport)
}

async fn await_expected(
    outbound: &mpsc::Sender<SyncMessage>,
    inbound: &mut tonic::Streaming<SyncMessage>,
    backpressure: &mut BackpressureController,
    applied_directives: &mut u64,
) -> Result<SyncMessage, LocalSyncError> {
    loop {
        let response = next_message(inbound).await?;
        if matches!(response.body, Some(sync_message::Body::Backpressure(_))) {
            let acknowledgement = backpressure
                .apply(&response, SystemTime::now(), new_id())
                .map_err(|_| LocalSyncError::Protocol)?;
            let Some(sync_message::Body::BackpressureAck(_)) = acknowledgement.body.as_ref() else {
                return Err(LocalSyncError::LocalInvariant);
            };
            *applied_directives = backpressure.applied_directives();
            within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(acknowledgement))
                .await?;
            continue;
        }
        return Ok(response);
    }
}

async fn within_transport_deadline<T, E>(
    deadline: Duration,
    future: impl Future<Output = Result<T, E>>,
) -> Result<T, LocalSyncError> {
    timeout(deadline, future)
        .await
        .map_err(|_| LocalSyncError::Transport)?
        .map_err(|_| LocalSyncError::Transport)
}

fn runtime_observation(
    ledger_path: &Path,
    config: &LocalSyncConfig,
    health: Option<&SyncHealthReporter>,
    evidence_usage: Option<crate::evidence_queue::EvidenceQueueUsage>,
) -> EdgeRuntimeObservation {
    let event_backlog = runtime_event_backlog(
        EventOutbox::open(ledger_path).and_then(|outbox| outbox.usage(&config.scope())),
    );
    let evidence_backlog = match (config.evidence_upload(), evidence_usage) {
        (None, _) => EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::NotReported as i32,
            unresolved_count: 0,
            unresolved_bytes: 0,
        },
        (Some(_), Some(usage)) => EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Reported as i32,
            unresolved_count: usage.unresolved_evidence,
            unresolved_bytes: usage.unresolved_bytes,
        },
        (Some(_), None) => EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Unknown as i32,
            unresolved_count: 0,
            unresolved_bytes: 0,
        },
    };
    let snapshot = health.map_or_else(default_degraded_snapshot, |health| {
        health.degraded_modes.snapshot()
    });
    EdgeRuntimeObservation {
        event_backlog: Some(event_backlog),
        evidence_backlog: Some(evidence_backlog),
        disk: Some(runtime_disk_observation(ledger_path)),
        degraded: Some(runtime_degraded_snapshot(&snapshot)),
        declared_artifacts: config
            .local_artifact_versions()
            .iter()
            .cloned()
            .map(|artifact| EdgeRuntimeDeclaredArtifact {
                artifact: Some(artifact),
                status: EdgeRuntimeArtifactStatus::DeclaredAssertion as i32,
            })
            .collect(),
    }
}

fn runtime_event_backlog(usage: Result<OutboxUsage, OutboxError>) -> EdgeRuntimeBacklog {
    usage.map_or_else(
        |_| EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Unknown as i32,
            unresolved_count: 0,
            unresolved_bytes: 0,
        },
        |usage| EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Reported as i32,
            unresolved_count: usage.retained_events,
            unresolved_bytes: usage.retained_bytes,
        },
    )
}

fn default_degraded_snapshot() -> DegradedSnapshot {
    capture_only_degraded_modes()
        .expect("capture-only degraded configuration is fixed and valid")
        .snapshot()
}

fn runtime_disk_observation(ledger_path: &Path) -> EdgeRuntimeDisk {
    let available_disk_bytes = rustix::fs::statvfs(ledger_path)
        .ok()
        .and_then(|stats| stats.f_frsize.checked_mul(stats.f_bavail));
    EdgeRuntimeDisk {
        status: if available_disk_bytes.is_some() {
            EdgeRuntimeObservationStatus::Reported as i32
        } else {
            EdgeRuntimeObservationStatus::Unknown as i32
        },
        available_disk_bytes,
    }
}

fn capture_only_degraded_modes() -> Result<DegradedModes, LocalSyncError> {
    let modes = DegradedModes::start(DegradedConfig::capture_only())
        .map_err(|_| LocalSyncError::LocalInvariant)?;
    let _ = modes.update(HealthUpdate::DurableMemory(HealthFact {
        revision: NonZeroU64::MIN,
        state: DurableMemoryHealth::Healthy,
    }));
    let _ = modes.update(HealthUpdate::StateMachine(HealthFact {
        revision: NonZeroU64::MIN,
        state: StateMachineHealth::Healthy,
    }));
    Ok(modes)
}

fn runtime_degraded_snapshot(snapshot: &DegradedSnapshot) -> EdgeRuntimeDegradedSnapshot {
    EdgeRuntimeDegradedSnapshot {
        mode: runtime_degraded_mode(snapshot.mode) as i32,
        generation: snapshot.generation,
        reasons: snapshot
            .reasons
            .iter()
            .copied()
            .map(runtime_degraded_reason)
            .collect(),
        envelope: Some(EdgeRuntimeOperationalEnvelope {
            durable_capture: runtime_durable_capture_posture(snapshot.envelope.durable_capture)
                as i32,
            memory_reads: runtime_memory_read_posture(snapshot.envelope.memory_reads) as i32,
            verification: runtime_verification_posture(snapshot.envelope.verification) as i32,
            protected_actions: runtime_protected_action_posture(snapshot.envelope.protected_actions)
                as i32,
        }),
    }
}

fn runtime_degraded_reason(active: ActiveReason) -> EdgeRuntimeDegradedReason {
    EdgeRuntimeDegradedReason {
        code: runtime_degraded_reason_code(active.reason) as i32,
        minimum_mode: runtime_degraded_mode(active.minimum_mode) as i32,
        guidance: active.reason.operator_guidance().to_owned(),
        recovery_condition: active.reason.recovery_condition().to_owned(),
    }
}

const fn runtime_degraded_mode(mode: DegradedMode) -> EdgeRuntimeDegradedMode {
    match mode {
        DegradedMode::Normal => EdgeRuntimeDegradedMode::Normal,
        DegradedMode::OfflineReady => EdgeRuntimeDegradedMode::OfflineReady,
        DegradedMode::VerifyOnly => EdgeRuntimeDegradedMode::VerifyOnly,
        DegradedMode::AbstainProtected => EdgeRuntimeDegradedMode::AbstainProtected,
        DegradedMode::SafeStopMemory => EdgeRuntimeDegradedMode::SafeStopMemory,
    }
}

const fn runtime_degraded_reason_code(reason: DegradedReason) -> EdgeRuntimeDegradedReasonCode {
    match reason {
        DegradedReason::HubDisconnected => EdgeRuntimeDegradedReasonCode::HubDisconnected,
        DegradedReason::PolicyMissing => EdgeRuntimeDegradedReasonCode::PolicyMissing,
        DegradedReason::PolicyStale => EdgeRuntimeDegradedReasonCode::PolicyStale,
        DegradedReason::AuthorityMissing => EdgeRuntimeDegradedReasonCode::AuthorityMissing,
        DegradedReason::AuthorityStale => EdgeRuntimeDegradedReasonCode::AuthorityStale,
        DegradedReason::RequiredModelUnavailable => {
            EdgeRuntimeDegradedReasonCode::RequiredModelUnavailable
        }
        DegradedReason::CalibrationStale => EdgeRuntimeDegradedReasonCode::CalibrationStale,
        DegradedReason::EvidenceUnavailable => EdgeRuntimeDegradedReasonCode::EvidenceUnavailable,
        DegradedReason::ClockUncertain => EdgeRuntimeDegradedReasonCode::ClockUncertain,
        DegradedReason::StorageConstrained => EdgeRuntimeDegradedReasonCode::StorageConstrained,
        DegradedReason::StorageCritical => EdgeRuntimeDegradedReasonCode::StorageCritical,
        DegradedReason::SensorUnavailable => EdgeRuntimeDegradedReasonCode::SensorUnavailable,
        DegradedReason::StateInvariantViolation => {
            EdgeRuntimeDegradedReasonCode::StateInvariantViolation
        }
    }
}

const fn runtime_durable_capture_posture(
    posture: DurableCapturePosture,
) -> EdgeRuntimeDurableCapturePosture {
    match posture {
        DurableCapturePosture::NoAdditionalRestriction => {
            EdgeRuntimeDurableCapturePosture::NoAdditionalRestriction
        }
        DurableCapturePosture::MetadataOnly => EdgeRuntimeDurableCapturePosture::MetadataOnly,
        DurableCapturePosture::RefuseNewCanonicalWrites => {
            EdgeRuntimeDurableCapturePosture::RefuseNewCanonicalWrites
        }
    }
}

const fn runtime_memory_read_posture(posture: MemoryReadPosture) -> EdgeRuntimeMemoryReadPosture {
    match posture {
        MemoryReadPosture::NoAdditionalRestriction => {
            EdgeRuntimeMemoryReadPosture::NoAdditionalRestriction
        }
        MemoryReadPosture::RefuseMemoryDependent => {
            EdgeRuntimeMemoryReadPosture::RefuseMemoryDependent
        }
    }
}

const fn runtime_verification_posture(
    posture: VerificationPosture,
) -> EdgeRuntimeVerificationPosture {
    match posture {
        VerificationPosture::NotConfigured => EdgeRuntimeVerificationPosture::NotConfigured,
        VerificationPosture::NoAdditionalRestriction => {
            EdgeRuntimeVerificationPosture::NoAdditionalRestriction
        }
        VerificationPosture::Required => EdgeRuntimeVerificationPosture::Required,
        VerificationPosture::Unavailable => EdgeRuntimeVerificationPosture::Unavailable,
        VerificationPosture::RefuseMemoryDependent => {
            EdgeRuntimeVerificationPosture::RefuseMemoryDependent
        }
    }
}

const fn runtime_protected_action_posture(
    posture: ProtectedActionPosture,
) -> EdgeRuntimeProtectedActionPosture {
    match posture {
        ProtectedActionPosture::NotConfigured => EdgeRuntimeProtectedActionPosture::NotConfigured,
        ProtectedActionPosture::NoAdditionalRestriction => {
            EdgeRuntimeProtectedActionPosture::NoAdditionalRestriction
        }
        ProtectedActionPosture::OfflineCapableOnly => {
            EdgeRuntimeProtectedActionPosture::OfflineCapableOnly
        }
        ProtectedActionPosture::IndependentVerificationRequired => {
            EdgeRuntimeProtectedActionPosture::IndependentVerificationRequired
        }
        ProtectedActionPosture::AbstainOrDeny => EdgeRuntimeProtectedActionPosture::AbstainOrDeny,
        ProtectedActionPosture::RefuseMemoryDependent => {
            EdgeRuntimeProtectedActionPosture::RefuseMemoryDependent
        }
    }
}

fn observed_at_now() -> Result<prost_types::Timestamp, LocalSyncError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| LocalSyncError::LocalInvariant)?;
    Ok(prost_types::Timestamp {
        seconds: i64::try_from(elapsed.as_secs()).map_err(|_| LocalSyncError::LocalInvariant)?,
        nanos: i32::try_from(elapsed.subsec_nanos()).map_err(|_| LocalSyncError::LocalInvariant)?,
    })
}

async fn close_cleanly(
    outbound: &mpsc::Sender<SyncMessage>,
    inbound: &mut tonic::Streaming<SyncMessage>,
    session_id: [u8; 16],
    producer_revision: u64,
    runtime_observations_enabled: bool,
    backpressure: &mut BackpressureController,
    applied_directives: &mut u64,
) -> Result<(), LocalSyncError> {
    let goodbye = if runtime_observations_enabled {
        build_goodbye_with_observation(
            session_id,
            producer_revision,
            observed_at_now()?,
            new_id(),
            new_id(),
        )
        .map_err(|_| LocalSyncError::LocalInvariant)?
    } else {
        build_legacy_goodbye(session_id, new_id(), new_id())
    };
    within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(goodbye.clone())).await?;
    let response = timeout(
        CLEAN_CLOSE_TIMEOUT,
        await_expected(outbound, inbound, backpressure, applied_directives),
    )
    .await
    .map_err(|_| LocalSyncError::Transport)??;
    validate_goodbye(&goodbye, &response).map_err(|_| LocalSyncError::Protocol)
}

fn new_id() -> [u8; 16] {
    Uuid::now_v7().into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::degraded::{
        DegradedConfig, DegradedMode, DegradedModes, DegradedReason, DurableMemoryHealth,
        HealthFact, HealthUpdate, HubSyncHealth, StateMachineHealth,
    };
    use crate::sync::protocol::LocalSyncScope;

    fn healthy_capture_modes() -> DegradedModes {
        let modes = DegradedModes::start(DegradedConfig::capture_only()).expect("valid config");
        let _ = modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: std::num::NonZeroU64::MIN,
            state: DurableMemoryHealth::Healthy,
        }));
        let _ = modes.update(HealthUpdate::StateMachine(HealthFact {
            revision: std::num::NonZeroU64::MIN,
            state: StateMachineHealth::Healthy,
        }));
        let _ = modes.update(HealthUpdate::HubSync(HealthFact {
            revision: std::num::NonZeroU64::MIN,
            state: HubSyncHealth::Disconnected,
        }));
        modes
    }

    fn result(status: LocalEventResultStatus) -> ValidatedLocalEventResult {
        ValidatedLocalEventResult {
            input_index: 0,
            event_id: [0; 16],
            event_wire_sha256: [0; 32],
            status,
            reason_code: 0,
            error: None,
            receipt: None,
        }
    }

    #[tokio::test]
    async fn stalled_transport_future_hits_the_explicit_deadline() {
        let result = within_transport_deadline(
            Duration::from_millis(5),
            std::future::pending::<Result<(), ()>>(),
        )
        .await;
        assert_eq!(result, Err(LocalSyncError::Transport));
    }

    #[tokio::test]
    async fn safe_stop_skips_sync_store_probes_until_shutdown() {
        let modes = healthy_capture_modes();
        let _ = modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: NonZeroU64::new(10).expect("non-zero revision"),
            state: DurableMemoryHealth::Critical,
        }));
        let before = modes.snapshot();
        let id = || Uuid::now_v7().into_bytes();
        let config = LocalSyncConfig::try_new(
            "http://127.0.0.1:50051".to_owned(),
            id(),
            LocalSyncScope::try_new(id(), id(), id(), id()).expect("valid local Scope"),
        )
        .expect("valid local sync config");
        let absent_parent =
            std::env::temp_dir().join(format!("engram-safe-stop-no-probe-{}", Uuid::now_v7()));
        assert!(!absent_parent.exists());
        let ledger_path = absent_parent.join("edge.sqlite3");
        let (shutdown_send, shutdown_receive) = watch::channel(false);
        let sync = tokio::spawn(run_reconnecting_local_event_sync(
            ledger_path,
            config,
            shutdown_receive,
            modes.clone(),
            ArtifactHintState::default(),
        ));
        sleep(Duration::from_millis(25)).await;
        shutdown_send.send(true).expect("signal shutdown");
        timeout(Duration::from_millis(250), sync)
            .await
            .expect("safe-stopped sync exits promptly")
            .expect("sync task does not panic");
        assert_eq!(modes.snapshot(), before);
        assert!(!absent_parent.exists());
    }

    #[tokio::test]
    async fn transient_memory_stop_cancels_an_active_async_sync_session() {
        let modes = healthy_capture_modes();
        let session_modes = modes.clone();
        let session = tokio::spawn(async move {
            run_while_memory_reads_allowed(
                &session_modes,
                std::future::pending::<Result<(), LocalSyncError>>(),
            )
            .await
        });
        tokio::task::yield_now().await;
        let transition = modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: NonZeroU64::new(2).expect("non-zero revision"),
            state: DurableMemoryHealth::Critical,
        }));
        assert_eq!(transition.current.mode, DegradedMode::SafeStopMemory);
        let recovered = modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: NonZeroU64::new(3).expect("non-zero revision"),
            state: DurableMemoryHealth::Healthy,
        }));
        assert_eq!(recovered.current.mode, DegradedMode::OfflineReady);
        assert_eq!(
            timeout(Duration::from_millis(250), session)
                .await
                .expect("safe-stop cancels the active session promptly")
                .expect("session task does not panic"),
            Err(LocalSyncError::MemoryStopped)
        );
    }

    #[test]
    fn safe_stop_fences_runtime_capture_and_heartbeat_enqueue() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::sync::{mpsc, Arc};

        let modes = healthy_capture_modes();
        let reporter = SyncHealthReporter::new(modes.clone());
        let reads = Arc::new(AtomicU64::new(0));
        let sends = Arc::new(AtomicU64::new(0));
        let (capture_started_send, capture_started_receive) = mpsc::channel();
        let (release_capture_send, release_capture_receive) = mpsc::channel();
        let (stop_started_send, stop_started_receive) = mpsc::channel();
        let (stop_complete_send, stop_complete_receive) = mpsc::channel();

        std::thread::scope(|scope| {
            let reads = Arc::clone(&reads);
            let sends = Arc::clone(&sends);
            let capture_reporter = &reporter;
            let capture = scope.spawn(move || {
                with_runtime_capture_admission(Some(capture_reporter), || {
                    reads.fetch_add(1, Ordering::SeqCst);
                    capture_started_send.send(()).expect("capture starts");
                    release_capture_receive
                        .recv()
                        .expect("capture may complete");
                    sends.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
            });
            capture_started_receive
                .recv()
                .expect("admitted capture begins");

            let stop_modes = modes.clone();
            scope.spawn(move || {
                stop_started_send.send(()).expect("stop starts");
                let transition = stop_modes.update(HealthUpdate::DurableMemory(HealthFact {
                    revision: NonZeroU64::new(2).expect("non-zero revision"),
                    state: DurableMemoryHealth::Critical,
                }));
                stop_complete_send
                    .send(transition)
                    .expect("stop result remains observable");
            });
            stop_started_receive.recv().expect("stop update started");
            assert!(stop_complete_receive
                .recv_timeout(Duration::from_millis(20))
                .is_err());

            release_capture_send.send(()).expect("release capture");
            assert_eq!(
                capture.join().expect("capture thread does not panic"),
                Ok(())
            );
            let transition = stop_complete_receive
                .recv_timeout(Duration::from_millis(250))
                .expect("Safe Stop becomes visible after admitted capture");
            assert_eq!(transition.current.mode, DegradedMode::SafeStopMemory);
        });

        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(sends.load(Ordering::SeqCst), 1);
        assert_eq!(
            with_runtime_capture_admission(Some(&reporter), || {
                reads.fetch_add(1, Ordering::SeqCst);
                sends.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }),
            Err(LocalSyncError::MemoryStopped)
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(sends.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn retryable_item_result_ends_the_session_before_restaging() {
        assert!(retryable_results_require_reconnect(&[result(
            LocalEventResultStatus::Retryable
        )]));
        assert!(!retryable_results_require_reconnect(&[result(
            LocalEventResultStatus::Accepted
        )]));
    }

    #[test]
    fn stable_sync_failure_classes_update_only_their_owned_health_slot() {
        let transport_modes = healthy_capture_modes();
        let mut transport = SyncHealthReporter::new(transport_modes.clone());
        transport.report_failure(LocalSyncError::Transport);
        let snapshot = transport_modes.snapshot();
        assert_eq!(snapshot.mode, DegradedMode::OfflineReady);
        assert_eq!(snapshot.reasons.len(), 1);
        assert_eq!(snapshot.reasons[0].reason, DegradedReason::HubDisconnected);

        let storage_modes = healthy_capture_modes();
        let mut storage = SyncHealthReporter::new(storage_modes.clone());
        storage.report_failure(LocalSyncError::Storage);
        let snapshot = storage_modes.snapshot();
        assert_eq!(snapshot.mode, DegradedMode::SafeStopMemory);
        assert!(snapshot
            .reasons
            .iter()
            .any(|reason| reason.reason == DegradedReason::StorageCritical));

        let protocol_modes = healthy_capture_modes();
        let mut protocol = SyncHealthReporter::new(protocol_modes.clone());
        protocol.report_failure(LocalSyncError::Protocol);
        let snapshot = protocol_modes.snapshot();
        assert_eq!(snapshot.mode, DegradedMode::OfflineReady);
        assert_eq!(snapshot.reasons.len(), 1);
        assert_eq!(snapshot.reasons[0].reason, DegradedReason::HubDisconnected);

        let invariant_modes = healthy_capture_modes();
        let mut invariant = SyncHealthReporter::new(invariant_modes.clone());
        invariant.report_failure(LocalSyncError::LocalInvariant);
        let snapshot = invariant_modes.snapshot();
        assert_eq!(snapshot.mode, DegradedMode::SafeStopMemory);
        assert!(snapshot
            .reasons
            .iter()
            .any(|reason| reason.reason == DegradedReason::StateInvariantViolation));

        let connection_modes = healthy_capture_modes();
        let mut connection = SyncHealthReporter::new(connection_modes.clone());
        connection.report_connected();
        assert_eq!(connection_modes.snapshot().mode, DegradedMode::Normal);
        connection.report_disconnected();
        assert_eq!(connection_modes.snapshot().mode, DegradedMode::OfflineReady);
    }

    #[test]
    fn disk_observer_reports_filesystem_bytes_or_explicit_unknown() {
        let reported = runtime_disk_observation(std::env::temp_dir().as_path());
        assert_eq!(
            reported.status,
            engram_core::proto::EdgeRuntimeObservationStatus::Reported as i32
        );
        assert!(reported.available_disk_bytes.is_some());

        let missing = runtime_disk_observation(
            &std::env::temp_dir().join(format!("engram-missing-{}", Uuid::now_v7())),
        );
        assert_eq!(
            missing.status,
            engram_core::proto::EdgeRuntimeObservationStatus::Unknown as i32
        );
        assert_eq!(missing.available_disk_bytes, None);
    }

    #[test]
    fn runtime_observation_marks_configured_evidence_unknown_when_usage_fails() {
        let id = || Uuid::now_v7().into_bytes();
        let scope = LocalSyncScope::try_new(id(), id(), id(), id()).expect("valid local Scope");
        let ledger_path = std::env::temp_dir().join(format!(
            "engram-runtime-observation-missing-{}",
            Uuid::now_v7()
        ));
        let config = LocalSyncConfig::try_new("http://127.0.0.1:50051".to_owned(), id(), scope)
            .expect("valid local sync config")
            .with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    ledger_path.with_extension("evidence"),
                    "x".repeat(32),
                    "http://127.0.0.1:4000",
                )
                .expect("valid local evidence config"),
            );

        // A configured queue that could not be opened is an explicit unknown,
        // never a reported zero.
        let observation = runtime_observation(&ledger_path, &config, None, None);
        let evidence = observation.evidence_backlog.expect("evidence backlog");
        assert_eq!(
            evidence.status,
            EdgeRuntimeObservationStatus::Unknown as i32
        );
        assert_eq!(evidence.unresolved_count, 0);
        assert_eq!(evidence.unresolved_bytes, 0);
    }

    #[test]
    fn runtime_event_backlog_maps_usage_limit_to_unknown() {
        let backlog = runtime_event_backlog(Err(OutboxError::UsageLimitExceeded));
        assert_eq!(backlog.status, EdgeRuntimeObservationStatus::Unknown as i32);
        assert_eq!(backlog.unresolved_count, 0);
        assert_eq!(backlog.unresolved_bytes, 0);
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use std::collections::HashSet;
    use std::fs;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use axum::extract::State;
    use axum::http::{HeaderMap, HeaderValue};
    use axum::response::IntoResponse;
    use axum::routing::put;
    use axum::Router;
    use engram_core::proto::engram_memory_service_server::{
        EngramMemoryService, EngramMemoryServiceServer,
    };
    use engram_core::proto::{
        sync_message, ArtifactVersion, EdgeRuntimeObservationStatus, EventAppendReasonCode,
        EventAppendStatus, EventEnvelope, EvidenceDurabilityAck, EvidenceKind,
        EvidenceManifestEntry, EvidenceManifestResult, EvidenceManifestStatus,
        EvidenceUploadTicket, HubDurabilityAuthority, HubDurabilityReceipt, PrivacyClass,
        RetentionClass, SyncCursor, SyncEventAck, SyncEventResult, SyncGoodbye, SyncHelloAck,
        SyncMessage, SyncSession,
    };
    use engram_core::sync::{operation_digest, ordered_event_batch_hash};
    use engram_ledger::EdgeLedger;
    use prost::Message as _;
    use prost_types::Timestamp;
    use rusqlite::{params, Connection};
    use sha2::{Digest as _, Sha256};
    use tokio::sync::{mpsc, oneshot};
    use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
    use tonic::transport::Server;
    use tonic::{Request as TonicRequest, Response, Status};

    use super::*;
    use crate::evidence_queue::{EvidenceDescriptor, EvidenceIdentity};

    const MCAP: &[u8] =
        include_bytes!("../../../../adapters/mcap/fixtures/synthetic-two-channel.mcap");
    const TEST_CAPABILITY: &str = "local-evidence-upload-capability-0001";

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn event_precedes_evidence_and_lost_ack_replays_completion_without_another_put() {
        let temporary = TestDirectory::new();
        let ledger_path = temporary.path().join("edge.sqlite3");
        let evidence_root = temporary.path().join("evidence");
        fs::create_dir(&evidence_root).unwrap();
        drop(EdgeLedger::open(&ledger_path).unwrap());
        let scope = local_scope();
        insert_event(&ledger_path, scope);
        let first = enqueue_evidence(&ledger_path, &evidence_root, scope, 40);

        let upload_count = Arc::new(AtomicU64::new(0));
        let (upload_origin, upload_stop, upload_server) =
            start_upload_server(upload_count.clone()).await;
        let scripted = Arc::new(Mutex::new(ScriptState::new(scope, upload_origin.clone())));
        let (endpoint, sync_stop, sync_server) = start_sync_server(scripted.clone()).await;
        let config = LocalSyncConfig::try_new(endpoint, uuid_v7(9), scope)
            .unwrap()
            .with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    evidence_root.clone(),
                    TEST_CAPABILITY.to_owned(),
                    &upload_origin,
                )
                .unwrap(),
            );

        let artifact_hints = ArtifactHintState::default();
        let mut store = open_sync_store(&ledger_path, &config, None).unwrap();
        let summary = synchronize_store_until_idle(
            &ledger_path,
            &mut store,
            &config,
            None,
            Some(&artifact_hints),
        )
        .await
        .unwrap();
        assert_eq!(summary.batches_applied, 1);
        assert_eq!(summary.events_resolved, 1);
        assert_eq!(summary.evidence_uploaded, 1);
        assert_eq!(summary.evidence_durable, 1);
        let expected_hint = ArtifactVersion {
            name: "model/alpha".to_owned(),
            version: "1".to_owned(),
            content_hash: vec![0x51; 32],
        };
        assert_eq!(
            summary.artifact_update_hints.as_slice(),
            std::slice::from_ref(&expected_hint)
        );
        assert_eq!(
            artifact_hints.latest().as_deref(),
            Some(&[expected_hint][..])
        );
        assert_eq!(
            artifact_hints.observation(),
            super::super::ArtifactHintObservation {
                observed: true,
                generation: 1,
                count: 1,
            }
        );
        assert_eq!(upload_count.load(Ordering::SeqCst), 1);
        assert!(EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(first)
            .unwrap()
            .acknowledged());

        let second = enqueue_evidence(&ledger_path, &evidence_root, scope, 50);
        scripted.lock().unwrap().drop_next_durability_ack = true;
        assert_eq!(
            synchronize_local_events_until_idle(&ledger_path, config.clone()).await,
            Err(LocalSyncError::Transport),
        );
        let after_loss = EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(second)
            .unwrap();
        assert!(after_loss.uploaded());
        assert!(!after_loss.acknowledged());
        assert_eq!(upload_count.load(Ordering::SeqCst), 2);

        let recovered = synchronize_local_events_until_idle(&ledger_path, config)
            .await
            .unwrap();
        assert_eq!(recovered.evidence_uploaded, 0);
        assert_eq!(recovered.evidence_durable, 1);
        assert_eq!(upload_count.load(Ordering::SeqCst), 2);
        assert!(EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(second)
            .unwrap()
            .acknowledged());
        assert_eq!(
            scripted.lock().unwrap().order,
            [
                "hello",
                "heartbeat",
                "event",
                "manifest",
                "complete",
                "goodbye",
                "hello",
                "heartbeat",
                "manifest",
                "complete",
                "hello",
                "heartbeat",
                "complete",
                "goodbye",
            ]
        );

        sync_stop.send(()).unwrap();
        upload_stop.send(()).unwrap();
        sync_server.await.unwrap();
        upload_server.await.unwrap();
    }

    #[tokio::test]
    async fn public_one_shot_orders_hello_heartbeat_and_goodbye_when_idle() {
        let temporary = TestDirectory::new();
        let ledger_path = temporary.path().join("edge.sqlite3");
        drop(EdgeLedger::open(&ledger_path).unwrap());
        let scope = local_scope();
        let scripted = Arc::new(Mutex::new(ScriptState::new(
            scope,
            "http://127.0.0.1:1".to_owned(),
        )));
        let (endpoint, sync_stop, sync_server) = start_sync_server(scripted.clone()).await;
        let config = LocalSyncConfig::try_new(endpoint, uuid_v7(9), scope).unwrap();

        let summary = synchronize_local_events_until_idle(&ledger_path, config)
            .await
            .expect("idle public one-shot closes cleanly");
        assert_eq!(summary.batches_applied, 0);
        assert_eq!(summary.events_resolved, 0);
        assert_eq!(summary.evidence_uploaded, 0);
        assert_eq!(summary.evidence_durable, 0);
        assert_eq!(
            scripted.lock().unwrap().order,
            ["hello", "heartbeat", "goodbye"]
        );

        sync_stop.send(()).unwrap();
        sync_server.await.unwrap();
    }

    #[tokio::test]
    async fn public_one_shot_uses_legacy_shapes_when_hub_selects_draft_one() {
        let temporary = TestDirectory::new();
        let ledger_path = temporary.path().join("edge.sqlite3");
        drop(EdgeLedger::open(&ledger_path).unwrap());
        let scope = local_scope();
        let scripted = Arc::new(Mutex::new(ScriptState::new(
            scope,
            "http://127.0.0.1:1".to_owned(),
        )));
        scripted.lock().unwrap().selected_version_override = Some("1.0.0-draft.1".to_owned());
        let (endpoint, sync_stop, sync_server) = start_sync_server(scripted.clone()).await;
        let config = LocalSyncConfig::try_new(endpoint, uuid_v7(9), scope).unwrap();

        synchronize_local_events_until_idle(&ledger_path, config)
            .await
            .expect("new Edge interoperates with legacy-selected Hub");
        assert_eq!(
            scripted.lock().unwrap().order,
            ["hello", "heartbeat", "goodbye"]
        );

        sync_stop.send(()).unwrap();
        sync_server.await.unwrap();
    }

    #[tokio::test]
    async fn cut_after_upload_receipt_replays_exact_completion_without_another_put() {
        let temporary = TestDirectory::new();
        let ledger_path = temporary.path().join("edge.sqlite3");
        let evidence_root = temporary.path().join("evidence");
        fs::create_dir(&evidence_root).unwrap();
        drop(EdgeLedger::open(&ledger_path).unwrap());
        let scope = local_scope();
        let evidence = enqueue_evidence(&ledger_path, &evidence_root, scope, 60);

        let upload_count = Arc::new(AtomicU64::new(0));
        let (upload_origin, upload_stop, upload_server) =
            start_upload_server(upload_count.clone()).await;
        let scripted = Arc::new(Mutex::new(ScriptState::new(scope, upload_origin.clone())));
        scripted.lock().unwrap().drop_next_completion_before_durable = true;
        let (endpoint, sync_stop, sync_server) = start_sync_server(scripted.clone()).await;
        let config = LocalSyncConfig::try_new(endpoint.clone(), uuid_v7(9), scope)
            .unwrap()
            .with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    evidence_root.clone(),
                    TEST_CAPABILITY.to_owned(),
                    &upload_origin,
                )
                .unwrap(),
            );

        assert_eq!(
            synchronize_local_events_until_idle(&ledger_path, config.clone()).await,
            Err(LocalSyncError::Transport),
        );
        let after_cut = EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(evidence)
            .unwrap();
        assert!(after_cut.uploaded());
        assert!(!after_cut.acknowledged());
        assert_eq!(upload_count.load(Ordering::SeqCst), 1);
        assert_eq!(scripted.lock().unwrap().ticket_count, 1);

        let recovered = synchronize_local_events_until_idle(&ledger_path, config)
            .await
            .unwrap();
        assert_eq!(recovered.evidence_uploaded, 0);
        assert_eq!(recovered.evidence_durable, 1);
        assert_eq!(upload_count.load(Ordering::SeqCst), 1);
        {
            let state = scripted.lock().unwrap();
            assert_eq!(state.ticket_count, 1);
            assert!(state.replayed_exact_completion);
            assert_eq!(
                state.order,
                [
                    "hello",
                    "heartbeat",
                    "manifest",
                    "complete",
                    "hello",
                    "heartbeat",
                    "complete",
                    "goodbye",
                ]
            );
        }

        assert!(EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(evidence)
            .unwrap()
            .acknowledged());
        sync_stop.send(()).unwrap();
        upload_stop.send(()).unwrap();
        sync_server.await.unwrap();
        upload_server.await.unwrap();
    }

    #[tokio::test]
    #[allow(
        clippy::too_many_lines,
        reason = "one crash recovery regression keeps all peer, credential, and origin fail-closed assertions visible"
    )]
    async fn cut_after_put_retries_same_durable_ticket_without_another_manifest() {
        let temporary = TestDirectory::new();
        let ledger_path = temporary.path().join("edge.sqlite3");
        let evidence_root = temporary.path().join("evidence");
        fs::create_dir(&evidence_root).unwrap();
        drop(EdgeLedger::open(&ledger_path).unwrap());
        let scope = local_scope();
        let evidence = enqueue_evidence(&ledger_path, &evidence_root, scope, 70);

        let upload_count = Arc::new(AtomicU64::new(0));
        let (upload_origin, upload_stop, upload_server) =
            start_upload_server(upload_count.clone()).await;
        let scripted = Arc::new(Mutex::new(ScriptState::new(scope, upload_origin.clone())));
        let (endpoint, sync_stop, sync_server) = start_sync_server(scripted.clone()).await;
        let config = LocalSyncConfig::try_new(endpoint.clone(), uuid_v7(9), scope)
            .unwrap()
            .with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    evidence_root.clone(),
                    TEST_CAPABILITY.to_owned(),
                    &upload_origin,
                )
                .unwrap(),
            );

        CUT_AFTER_PUT_BEFORE_UPLOAD_RECEIPT
            .lock()
            .unwrap()
            .insert(evidence.evidence_id());
        let completion = scripted.lock().unwrap().observe_next_stream();
        assert_eq!(
            synchronize_local_events_until_idle(&ledger_path, config.clone()).await,
            Err(LocalSyncError::Transport),
        );
        within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, completion)
            .await
            .unwrap();
        assert_eq!(upload_count.load(Ordering::SeqCst), 1);
        {
            let state = scripted.lock().unwrap();
            assert_eq!(state.ticket_count, 1);
            assert_eq!(state.order, ["hello", "heartbeat", "manifest"]);
        }
        let queue = EvidenceQueue::open(&ledger_path).unwrap();
        let after_cut = queue.state(evidence).unwrap();
        assert!(!after_cut.uploaded());
        assert!(!after_cut.acknowledged());
        let candidate = queue.next_eligible(MCAP.len() as u64).unwrap().unwrap();
        assert!(candidate.pending_attempt().is_some());
        assert!(candidate.pending_completion().is_none());
        let mismatched_bindings = [
            LocalSyncConfig::try_new(endpoint.clone(), uuid_v7(10), scope)
                .unwrap()
                .with_evidence_upload(
                    EvidenceUploadConfig::try_new(
                        evidence_root.clone(),
                        TEST_CAPABILITY.to_owned(),
                        &upload_origin,
                    )
                    .unwrap(),
                ),
            config.clone().with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    evidence_root.clone(),
                    "rotated-local-evidence-capability-0002".to_owned(),
                    &upload_origin,
                )
                .unwrap(),
            ),
            config.clone().with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    evidence_root,
                    TEST_CAPABILITY.to_owned(),
                    "http://127.0.0.1:9",
                )
                .unwrap(),
            ),
        ];
        for mismatched in mismatched_bindings {
            let (start, completion) = {
                let mut state = scripted.lock().unwrap();
                (state.order.len(), state.observe_next_stream())
            };
            assert_eq!(
                synchronize_local_events_until_idle(&ledger_path, mismatched).await,
                Err(LocalSyncError::LocalInvariant),
            );
            within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, completion)
                .await
                .unwrap();
            {
                let state = scripted.lock().unwrap();
                // Refusal may drop a queued heartbeat before the peer receives it.
                let rejected_trace = &state.order[start..];
                assert!(
                    matches!(rejected_trace, ["hello"] | ["hello", "heartbeat"]),
                    "unexpected rejected-session trace: {rejected_trace:?}"
                );
            }
            assert_eq!(upload_count.load(Ordering::SeqCst), 1);
            assert_eq!(scripted.lock().unwrap().ticket_count, 1);
        }
        let (attempt_ticket, attempt_message, attempt_trace): (Vec<u8>, Vec<u8>, Vec<u8>) =
            Connection::open(&ledger_path)
                .unwrap()
                .query_row(
                    "SELECT ticket_id, completion_message_id, completion_trace_id
                     FROM edge_evidence_upload_attempts_v1
                     WHERE evidence_id = ?1",
                    [evidence.evidence_id()],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();

        let (recovery_start, completion) = {
            let mut state = scripted.lock().unwrap();
            (state.order.len(), state.observe_next_stream())
        };
        let recovered = synchronize_local_events_until_idle(&ledger_path, config)
            .await
            .unwrap();
        within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, completion)
            .await
            .unwrap();
        assert_eq!(recovered.evidence_uploaded, 1);
        assert_eq!(recovered.evidence_durable, 1);
        assert_eq!(upload_count.load(Ordering::SeqCst), 2);
        {
            let state = scripted.lock().unwrap();
            assert_eq!(state.ticket_count, 1);
            assert_eq!(
                &state.order[recovery_start..],
                &["hello", "heartbeat", "complete", "goodbye"]
            );
        }
        let (receipt_ticket, receipt_message, receipt_trace): (Vec<u8>, Vec<u8>, Vec<u8>) =
            Connection::open(&ledger_path)
                .unwrap()
                .query_row(
                    "SELECT upload_ticket_id, completion_message_id, completion_trace_id
                     FROM edge_evidence_queue_items_v1
                     WHERE evidence_id = ?1",
                    [evidence.evidence_id()],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
        assert_eq!(receipt_ticket, attempt_ticket);
        assert_eq!(receipt_message, attempt_message);
        assert_eq!(receipt_trace, attempt_trace);
        assert!(EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(evidence)
            .unwrap()
            .acknowledged());

        sync_stop.send(()).unwrap();
        upload_stop.send(()).unwrap();
        sync_server.await.unwrap();
        upload_server.await.unwrap();
    }

    #[tokio::test]
    async fn expired_unconfirmed_attempt_is_superseded_under_the_current_peer_binding() {
        let temporary = TestDirectory::new();
        let ledger_path = temporary.path().join("edge.sqlite3");
        let evidence_root = temporary.path().join("evidence");
        fs::create_dir(&evidence_root).unwrap();
        drop(EdgeLedger::open(&ledger_path).unwrap());
        let scope = local_scope();
        let evidence = enqueue_evidence(&ledger_path, &evidence_root, scope, 80);

        let upload_count = Arc::new(AtomicU64::new(0));
        let (upload_origin, upload_stop, upload_server) =
            start_upload_server(upload_count.clone()).await;
        let scripted = Arc::new(Mutex::new(ScriptState::new(scope, upload_origin.clone())));
        let (endpoint, sync_stop, sync_server) = start_sync_server(scripted.clone()).await;
        let previous_upload = EvidenceUploadConfig::try_new(
            evidence_root.clone(),
            TEST_CAPABILITY.to_owned(),
            &upload_origin,
        )
        .unwrap();
        let expired_ticket = uuid_v7(90);
        Connection::open(&ledger_path)
            .unwrap()
            .execute(
                "INSERT INTO edge_evidence_upload_attempts_v1 (
                    evidence_id, tenant_id, site_id, robot_id, robot_boot_id,
                    peer_id, capability_sha256, upload_origin, ticket_id,
                    upload_uri, expires_at_seconds, expires_at_nanos,
                    completion_message_id, completion_trace_id, scope
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, 0,
                    ?11, ?12, 'LOCAL_DEVELOPMENT_ONLY'
                 )",
                params![
                    evidence.evidence_id(),
                    scope.tenant_id(),
                    scope.site_id(),
                    scope.robot_id(),
                    scope.robot_boot_id(),
                    uuid_v7(9),
                    previous_upload.capability_sha256(),
                    &upload_origin,
                    expired_ticket,
                    format!(
                        "{upload_origin}/v1/sync/evidence-uploads/{}",
                        Uuid::from_bytes(expired_ticket)
                    ),
                    uuid_v7(91),
                    uuid_v7(92),
                ],
            )
            .unwrap();

        let current = LocalSyncConfig::try_new(endpoint, uuid_v7(10), scope)
            .unwrap()
            .with_evidence_upload(
                EvidenceUploadConfig::try_new(
                    evidence_root,
                    TEST_CAPABILITY.to_owned(),
                    &upload_origin,
                )
                .unwrap(),
            );
        let recovered = synchronize_local_events_until_idle(&ledger_path, current)
            .await
            .unwrap();
        assert_eq!(recovered.evidence_uploaded, 1);
        assert_eq!(recovered.evidence_durable, 1);
        assert_eq!(upload_count.load(Ordering::SeqCst), 1);
        {
            let state = scripted.lock().unwrap();
            assert_eq!(state.ticket_count, 1);
            assert_eq!(
                state.order,
                ["hello", "heartbeat", "manifest", "complete", "goodbye"]
            );
        }
        assert_eq!(
            Connection::open(&ledger_path)
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM edge_evidence_upload_attempts_v1
                     WHERE evidence_id = ?1",
                    [evidence.evidence_id()],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
            2,
        );
        assert!(EvidenceQueue::open(&ledger_path)
            .unwrap()
            .state(evidence)
            .unwrap()
            .acknowledged());

        sync_stop.send(()).unwrap();
        upload_stop.send(()).unwrap();
        sync_server.await.unwrap();
        upload_server.await.unwrap();
    }

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("engram-evidence-sync-{}", Uuid::now_v7()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn local_scope() -> LocalSyncScope {
        LocalSyncScope::try_new(uuid_v7(1), uuid_v7(2), uuid_v7(3), uuid_v7(4)).unwrap()
    }

    fn uuid_v7(seed: u8) -> [u8; 16] {
        let mut value = [seed; 16];
        value[6] = 0x70 | (seed & 0x0f);
        value[8] = 0x80 | (seed & 0x3f);
        value
    }

    fn insert_event(path: &Path, scope: LocalSyncScope) {
        let event_id = uuid_v7(20);
        let wire = EventEnvelope {
            event_id: event_id.to_vec(),
            tenant_id: scope.tenant_id().to_vec(),
            site_id: scope.site_id().to_vec(),
            robot_id: scope.robot_id().to_vec(),
            robot_boot_id: scope.robot_boot_id().to_vec(),
            source_sequence: Some(0),
            ..EventEnvelope::default()
        }
        .encode_to_vec();
        Connection::open(path)
            .unwrap()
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
                    integrity_receipt, source_policy_profile, source_policy_receipt,
                    admission_scope, policy_snapshot_sha256, policy_epoch
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, '00000000000000000000', 1, 0,
                    2, 0, 0, 1, 0, X'01', 0, 'engram.test.v1', '1',
                    'type.googleapis.com/engram.test.v1', ?7, ?8, 1, 1, ?9,
                    ?10, 'test-integrity', ?11, 'test-source-policy', ?12,
                    'local-development-only', ?13, '00000000000000000001'
                 )",
                params![
                    event_id,
                    scope.tenant_id(),
                    scope.site_id(),
                    uuid_v7(21),
                    scope.robot_id(),
                    scope.robot_boot_id(),
                    uuid_v7(22),
                    [23_u8; 32],
                    wire,
                    [24_u8; 161],
                    [25_u8; 125],
                    [26_u8; 42],
                    [27_u8; 32],
                ],
            )
            .unwrap();
    }

    fn enqueue_evidence(
        ledger_path: &Path,
        evidence_root: &Path,
        scope: LocalSyncScope,
        seed: u8,
    ) -> EvidenceIdentity {
        let relative = format!("capture-{seed}.mcap");
        fs::write(evidence_root.join(&relative), MCAP).unwrap();
        let sha256: [u8; 32] = Sha256::digest(MCAP).into();
        let entry = EvidenceManifestEntry {
            evidence_id: uuid_v7(seed).to_vec(),
            site_id: scope.site_id().to_vec(),
            kind: EvidenceKind::Mcap as i32,
            mime_type: "application/mcap".to_owned(),
            byte_size: MCAP.len() as u64,
            sha256: sha256.to_vec(),
            created_at: Some(Timestamp {
                seconds: 1_700_000_000,
                nanos: 123,
            }),
            encrypted: false,
            key_reference: Vec::new(),
            retention_class: RetentionClass::AuditRequired as i32,
            privacy_class: PrivacyClass::SensitivePersonal as i32,
            source_actor_id: uuid_v7(seed.wrapping_add(1)).to_vec(),
        };
        let descriptor = EvidenceDescriptor::try_from_local_manifest(entry, relative).unwrap();
        let identity = descriptor.identity();
        EvidenceQueue::open(ledger_path)
            .unwrap()
            .enqueue_local_candidate(descriptor)
            .unwrap();
        identity
    }

    async fn start_upload_server(
        upload_count: Arc<AtomicU64>,
    ) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let application = Router::new()
            .route(
                "/v1/sync/evidence-uploads/{ticket_id}",
                put(accept_evidence),
            )
            .with_state(upload_count);
        let (stop_send, stop_receive) = oneshot::channel();
        let server = tokio::spawn(async move {
            axum::serve(listener, application)
                .with_graceful_shutdown(async {
                    let _ = stop_receive.await;
                })
                .await
                .unwrap();
        });
        (format!("http://{address}"), stop_send, server)
    }

    async fn accept_evidence(
        State(upload_count): State<Arc<AtomicU64>>,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> impl IntoResponse {
        assert_eq!(
            headers
                .get(EVIDENCE_UPLOAD_CAPABILITY_HEADER)
                .and_then(|value| value.to_str().ok()),
            Some(TEST_CAPABILITY)
        );
        assert_eq!(body.as_ref(), MCAP);
        upload_count.fetch_add(1, Ordering::SeqCst);
        let digest: [u8; 32] = Sha256::digest(&body).into();
        let mut response = StatusCode::CREATED.into_response();
        response.headers_mut().insert(
            EVIDENCE_OBJECT_VERSION_HEADER,
            HeaderValue::from_str(&lowercase_hex(digest)).unwrap(),
        );
        response
    }

    #[derive(Clone)]
    struct ScriptedSyncService {
        state: Arc<Mutex<ScriptState>>,
    }

    struct ScriptState {
        scope: LocalSyncScope,
        upload_origin: String,
        order: Vec<&'static str>,
        durable: HashSet<[u8; 16]>,
        drop_next_durability_ack: bool,
        drop_next_completion_before_durable: bool,
        dropped_completion: Option<SyncMessage>,
        replayed_exact_completion: bool,
        ticket_count: u64,
        next_session: u8,
        next_response: u8,
        selected_version_override: Option<String>,
        negotiated_version: Option<String>,
        next_stream_completion: Option<oneshot::Sender<()>>,
    }

    impl ScriptState {
        fn observe_next_stream(&mut self) -> oneshot::Receiver<()> {
            let (send, receive) = oneshot::channel();
            assert!(self.next_stream_completion.replace(send).is_none());
            receive
        }

        fn new(scope: LocalSyncScope, upload_origin: String) -> Self {
            Self {
                scope,
                upload_origin,
                order: Vec::new(),
                durable: HashSet::new(),
                drop_next_durability_ack: false,
                drop_next_completion_before_durable: false,
                dropped_completion: None,
                replayed_exact_completion: false,
                ticket_count: 0,
                next_session: 100,
                next_response: 150,
                selected_version_override: None,
                negotiated_version: None,
                next_stream_completion: None,
            }
        }
    }

    async fn start_sync_server(
        state: Arc<Mutex<ScriptState>>,
    ) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop_send, stop_receive) = oneshot::channel();
        let server = tokio::spawn(async move {
            Server::builder()
                .add_service(EngramMemoryServiceServer::new(ScriptedSyncService {
                    state,
                }))
                .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                    let _ = stop_receive.await;
                })
                .await
                .unwrap();
        });
        (format!("http://{address}"), stop_send, server)
    }

    #[tonic::async_trait]
    impl EngramMemoryService for ScriptedSyncService {
        async fn register_robot(
            &self,
            _: TonicRequest<engram_core::proto::RegisterRobotRequest>,
        ) -> Result<Response<engram_core::proto::RegisterRobotResponse>, Status> {
            Err(Status::unimplemented("test"))
        }

        async fn append_events(
            &self,
            _: TonicRequest<engram_core::proto::AppendEventsRequest>,
        ) -> Result<Response<engram_core::proto::AppendEventsResponse>, Status> {
            Err(Status::unimplemented("test"))
        }

        type SynchronizeStream =
            Pin<Box<dyn tokio_stream::Stream<Item = Result<SyncMessage, Status>> + Send>>;

        async fn synchronize(
            &self,
            request: TonicRequest<tonic::Streaming<SyncMessage>>,
        ) -> Result<Response<Self::SynchronizeStream>, Status> {
            let mut inbound = request.into_inner();
            let state = self.state.clone();
            let completion = state.lock().unwrap().next_stream_completion.take();
            let (outbound, receiver) = mpsc::channel(4);
            tokio::spawn(async move {
                let mut session_id = None;
                'reader: while let Ok(Some(request)) = inbound.message().await {
                    let (responses, close) = scripted_responses(&state, &request, &mut session_id);
                    for response in responses {
                        if outbound.send(Ok(response)).await.is_err() {
                            break 'reader;
                        }
                    }
                    if close {
                        break;
                    }
                }
                if let Some(completion) = completion {
                    let _ = completion.send(());
                }
            });
            Ok(Response::new(Box::pin(ReceiverStream::new(receiver))))
        }

        async fn query_memory(
            &self,
            _: TonicRequest<engram_core::proto::QueryMemoryRequest>,
        ) -> Result<Response<engram_core::proto::MemoryBundle>, Status> {
            Err(Status::unimplemented("test"))
        }

        async fn authorize_action(
            &self,
            _: TonicRequest<engram_core::proto::AuthorizeActionRequest>,
        ) -> Result<Response<engram_core::proto::AuthorizationDecision>, Status> {
            Err(Status::unimplemented("test"))
        }

        async fn commit_outcome(
            &self,
            _: TonicRequest<engram_core::proto::CommitOutcomeRequest>,
        ) -> Result<Response<engram_core::proto::CommitOutcomeResponse>, Status> {
            Err(Status::unimplemented("test"))
        }

        async fn correct_memory(
            &self,
            _: TonicRequest<engram_core::proto::CorrectMemoryRequest>,
        ) -> Result<Response<engram_core::proto::CorrectMemoryResponse>, Status> {
            Err(Status::unimplemented("test"))
        }

        async fn forget(
            &self,
            _: TonicRequest<engram_core::proto::ForgetRequest>,
        ) -> Result<Response<engram_core::proto::ForgetResponse>, Status> {
            Err(Status::unimplemented("test"))
        }
    }

    #[allow(clippy::too_many_lines)]
    fn scripted_responses(
        shared: &Arc<Mutex<ScriptState>>,
        request: &SyncMessage,
        session_id: &mut Option<[u8; 16]>,
    ) -> (Vec<SyncMessage>, bool) {
        let mut state = shared.lock().unwrap();
        match request.body.as_ref().unwrap() {
            sync_message::Body::Hello(hello) => {
                state.order.push("hello");
                let current_session = uuid_v7(state.next_session);
                state.next_session = state.next_session.wrapping_add(1);
                *session_id = Some(current_session);
                let cursor = hello
                    .resume_cursor
                    .clone()
                    .unwrap_or_else(|| initial_cursor(state.scope));
                let selected_version = state.selected_version_override.as_ref().map_or_else(
                    || hello.protocol_versions.first().cloned().unwrap(),
                    |value| engram_core::proto::ProtocolVersion {
                        canonical_semver: value.clone(),
                    },
                );
                state.negotiated_version = Some(selected_version.canonical_semver.clone());
                let body = SyncHelloAck {
                    selected_version: Some(selected_version),
                    session: Some(SyncSession {
                        session_id: current_session.to_vec(),
                        session_epoch: u64::from(state.next_session),
                        tenant_id: state.scope.tenant_id().to_vec(),
                        site_id: state.scope.site_id().to_vec(),
                        robot_id: state.scope.robot_id().to_vec(),
                        robot_boot_id: state.scope.robot_boot_id().to_vec(),
                    }),
                    resume_cursor: Some(cursor),
                    maximum_event_batch_size: 64,
                    maximum_evidence_batch_bytes: MAXIMUM_EVIDENCE_UPLOAD_BYTES,
                    site_artifact_versions: vec![ArtifactVersion {
                        name: "model/alpha".to_owned(),
                        version: "1".to_owned(),
                        content_hash: vec![0x51; 32],
                    }],
                    ..SyncHelloAck::default()
                };
                (
                    vec![reply(
                        &mut state,
                        request,
                        current_session,
                        sync_message::Body::HelloAck(body),
                    )],
                    false,
                )
            }
            sync_message::Body::Heartbeat(heartbeat) => {
                state.order.push("heartbeat");
                if !engram_version::sync_runtime_observations_enabled(
                    state.negotiated_version.as_deref().unwrap(),
                ) {
                    assert_eq!(heartbeat.producer_revision, 0);
                    assert!(heartbeat.sent_at.is_none());
                    assert!(heartbeat.runtime_observation.is_none());
                    return (Vec::new(), false);
                }
                assert_eq!(heartbeat.producer_revision, 1);
                assert!(heartbeat.sent_at.is_some());
                let observation = heartbeat
                    .runtime_observation
                    .as_ref()
                    .expect("runtime observation is emitted on the public path");
                assert_eq!(
                    observation.event_backlog.as_ref().unwrap().status,
                    EdgeRuntimeObservationStatus::Reported as i32
                );
                assert_eq!(
                    observation.disk.as_ref().unwrap().status,
                    EdgeRuntimeObservationStatus::Reported as i32
                );
                assert!(observation
                    .disk
                    .as_ref()
                    .unwrap()
                    .available_disk_bytes
                    .is_some());
                (Vec::new(), false)
            }
            sync_message::Body::EventBatch(batch) => {
                state.order.push("event");
                let current_session = session_id.unwrap();
                let wire = batch.event_wires.first().unwrap();
                let event = EventEnvelope::decode(wire.as_slice()).unwrap();
                let wire_sha256: [u8; 32] = Sha256::digest(wire).into();
                let mut cursor = batch.prior_cursor.clone().unwrap();
                cursor.opaque_token = vec![31; 32];
                cursor.checkpoint_receipt_id = uuid_v7(32).to_vec();
                cursor.durably_resolved_through_source_sequence = event.source_sequence;
                let result = SyncEventResult {
                    input_index: 0,
                    event_id: event.event_id.clone(),
                    event_wire_sha256: wire_sha256.to_vec(),
                    status: EventAppendStatus::Accepted as i32,
                    reason_code: EventAppendReasonCode::Unspecified as i32,
                    durability_receipt: Some(local_receipt(
                        uuid_v7(33),
                        batch.batch_id.clone(),
                        wire_sha256,
                        event.event_id.clone(),
                        current_session,
                    )),
                    ..SyncEventResult::default()
                };
                let body = SyncEventAck {
                    batch_id: batch.batch_id.clone(),
                    committed_cursor: Some(cursor),
                    batch_hash: ordered_event_batch_hash(&[wire.as_slice()]).to_vec(),
                    sync_results: vec![result],
                    ..SyncEventAck::default()
                };
                (
                    vec![reply(
                        &mut state,
                        request,
                        current_session,
                        sync_message::Body::EventAck(body),
                    )],
                    false,
                )
            }
            sync_message::Body::EvidenceManifest(manifest) => {
                state.order.push("manifest");
                let current_session = session_id.unwrap();
                let entry = manifest.descriptors.first().unwrap();
                let evidence_id: [u8; 16] = entry.evidence_id.as_slice().try_into().unwrap();
                let sha256: [u8; 32] = entry.sha256.as_slice().try_into().unwrap();
                let already_durable = state.durable.contains(&evidence_id);
                let result = EvidenceManifestResult {
                    evidence_id: entry.evidence_id.clone(),
                    evidence_sha256: entry.sha256.clone(),
                    status: if already_durable {
                        EvidenceManifestStatus::AlreadyDurable as i32
                    } else {
                        EvidenceManifestStatus::UploadRequired as i32
                    },
                    durability_receipt: already_durable.then(|| {
                        local_receipt(
                            uuid_v7(34),
                            manifest.manifest_id.clone(),
                            sha256,
                            entry.evidence_id.clone(),
                            current_session,
                        )
                    }),
                    ..EvidenceManifestResult::default()
                };
                let ack = engram_core::proto::EvidenceManifestAck {
                    manifest_id: manifest.manifest_id.clone(),
                    manifest_hash: manifest.manifest_hash.clone(),
                    results: vec![result],
                };
                let mut responses = vec![reply(
                    &mut state,
                    request,
                    current_session,
                    sync_message::Body::EvidenceManifestAck(ack),
                )];
                if !already_durable {
                    state.ticket_count += 1;
                    let ticket_id = uuid_v7(35);
                    let now = SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs();
                    let ticket = EvidenceUploadTicket {
                        evidence_id: entry.evidence_id.clone(),
                        upload_uri: format!(
                            "{}/v1/sync/evidence-uploads/{}",
                            state.upload_origin,
                            Uuid::from_bytes(ticket_id)
                        ),
                        expires_at: Some(Timestamp {
                            seconds: i64::try_from(now + 60).unwrap(),
                            nanos: 0,
                        }),
                        maximum_bytes: entry.byte_size,
                        required_headers: vec![EVIDENCE_UPLOAD_CAPABILITY_HEADER.to_owned()],
                        ticket_id: ticket_id.to_vec(),
                        evidence_sha256: entry.sha256.clone(),
                        evidence_byte_size: entry.byte_size,
                        method: "PUT".to_owned(),
                        issued_at: Some(Timestamp {
                            seconds: i64::try_from(now.saturating_sub(1)).unwrap(),
                            nanos: 0,
                        }),
                    };
                    responses.push(reply(
                        &mut state,
                        request,
                        current_session,
                        sync_message::Body::EvidenceUploadTicket(ticket),
                    ));
                }
                (responses, false)
            }
            sync_message::Body::EvidenceUploadComplete(complete) => {
                state.order.push("complete");
                let current_session = session_id.unwrap();
                let evidence_id: [u8; 16] = complete.evidence_id.as_slice().try_into().unwrap();
                if state.drop_next_completion_before_durable {
                    state.drop_next_completion_before_durable = false;
                    state.dropped_completion = Some(request.clone());
                    return (Vec::new(), true);
                }
                if let Some(dropped) = state.dropped_completion.take() {
                    assert_eq!(request.message_id, dropped.message_id);
                    assert_eq!(request.trace_id, dropped.trace_id);
                    assert_eq!(request.operation_digest, dropped.operation_digest);
                    assert_eq!(request.body, dropped.body);
                    assert_ne!(request.session_id, dropped.session_id);
                    state.replayed_exact_completion = true;
                }
                state.durable.insert(evidence_id);
                if state.drop_next_durability_ack {
                    state.drop_next_durability_ack = false;
                    return (Vec::new(), true);
                }
                let sha256: [u8; 32] = complete.evidence_sha256.as_slice().try_into().unwrap();
                let body = EvidenceDurabilityAck {
                    ticket_id: complete.ticket_id.clone(),
                    evidence_id: complete.evidence_id.clone(),
                    evidence_sha256: complete.evidence_sha256.clone(),
                    durable_bytes: complete.uploaded_bytes,
                    durability_receipt: Some(local_receipt(
                        uuid_v7(36),
                        complete.ticket_id.clone(),
                        sha256,
                        complete.evidence_id.clone(),
                        current_session,
                    )),
                };
                (
                    vec![reply(
                        &mut state,
                        request,
                        current_session,
                        sync_message::Body::EvidenceDurabilityAck(body),
                    )],
                    false,
                )
            }
            sync_message::Body::Goodbye(goodbye) => {
                state.order.push("goodbye");
                if engram_version::sync_runtime_observations_enabled(
                    state.negotiated_version.as_deref().unwrap(),
                ) {
                    assert_eq!(goodbye.producer_revision, 2);
                    assert!(goodbye.observed_at.is_some());
                } else {
                    assert_eq!(goodbye.producer_revision, 0);
                    assert!(goodbye.observed_at.is_none());
                }
                let body = SyncGoodbye {
                    safe_reason: "test complete".to_owned(),
                    clean_shutdown: true,
                    producer_revision: 0,
                    observed_at: None,
                };
                (
                    vec![reply(
                        &mut state,
                        request,
                        session_id.unwrap(),
                        sync_message::Body::Goodbye(body),
                    )],
                    true,
                )
            }
            _ => panic!("unexpected local sync request"),
        }
    }

    fn initial_cursor(scope: LocalSyncScope) -> SyncCursor {
        SyncCursor {
            opaque_token: vec![30; 32],
            durably_resolved_through_source_sequence: None,
            tenant_id: scope.tenant_id().to_vec(),
            site_id: scope.site_id().to_vec(),
            robot_id: scope.robot_id().to_vec(),
            robot_boot_id: scope.robot_boot_id().to_vec(),
            checkpoint_receipt_id: uuid_v7(30).to_vec(),
        }
    }

    fn local_receipt(
        receipt_id: [u8; 16],
        operation_id: Vec<u8>,
        digest: [u8; 32],
        object_id: Vec<u8>,
        session_id: [u8; 16],
    ) -> HubDurabilityReceipt {
        HubDurabilityReceipt {
            receipt_id: receipt_id.to_vec(),
            operation_id,
            object_digest: digest.to_vec(),
            durable_object_ids: vec![object_id],
            session_id: session_id.to_vec(),
            authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
            ..HubDurabilityReceipt::default()
        }
    }

    fn reply(
        state: &mut ScriptState,
        request: &SyncMessage,
        session_id: [u8; 16],
        body: sync_message::Body,
    ) -> SyncMessage {
        let (field, body_wire) = match &body {
            sync_message::Body::HelloAck(value) => (4, value.encode_to_vec()),
            sync_message::Body::EventAck(value) => (6, value.encode_to_vec()),
            sync_message::Body::EvidenceUploadTicket(value) => (8, value.encode_to_vec()),
            sync_message::Body::Goodbye(value) => (19, value.encode_to_vec()),
            sync_message::Body::EvidenceManifestAck(value) => (20, value.encode_to_vec()),
            sync_message::Body::EvidenceDurabilityAck(value) => (22, value.encode_to_vec()),
            _ => unreachable!(),
        };
        let message_id = uuid_v7(state.next_response);
        state.next_response = state.next_response.wrapping_add(1);
        SyncMessage {
            message_id: message_id.to_vec(),
            trace_id: request.trace_id.clone(),
            session_id: session_id.to_vec(),
            in_reply_to_message_id: request.message_id.clone(),
            operation_digest: operation_digest(field, &body_wire).to_vec(),
            body: Some(body),
        }
    }
}
