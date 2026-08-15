//! One local-development sync session over the generated Tonic client.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::future::Future;
use std::num::NonZeroU64;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{sync_message, SyncMessage};
use engram_identity::read_bounded_pem_file;
use engram_version::BuildInfo;
use tokio::sync::{mpsc, watch, Semaphore};
use tokio::time::{sleep, timeout};
use tokio_stream::wrappers::ReceiverStream;
use tonic::transport::{Certificate, ClientTlsConfig, Endpoint, Identity};
use uuid::Uuid;

use crate::degraded::{
    DegradedMode, DegradedModes, DurableMemoryHealth, HealthFact, HealthUpdate, HubSyncHealth,
    StateMachineHealth,
};

use super::protocol::{
    build_goodbye, build_hello, validate_event_ack_with_durable_sequences, validate_goodbye,
    validate_hello_ack, LocalEventResultStatus, ValidatedLocalEventResult,
};
use super::store::{BatchIdentity, EdgeSyncStore, LocalSyncPeerId, PendingEventBatch};
use super::LocalSyncConfig;

const OUTBOUND_CAPACITY: usize = 1;
const CLEAN_CLOSE_TIMEOUT: Duration = Duration::from_secs(1);
const CONNECTION_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(10);
const CREDENTIAL_READ_TIMEOUT: Duration = Duration::from_secs(2);
const MAXIMUM_OUTSTANDING_CREDENTIAL_READS: usize = 3;
const PROTOCOL_RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
const IDLE_RECONNECT_DELAY: Duration = Duration::from_secs(5);
const INITIAL_FAILURE_BACKOFF: Duration = Duration::from_millis(250);
const MAXIMUM_FAILURE_BACKOFF: Duration = Duration::from_secs(5);
static CREDENTIAL_READ_PERMITS: Semaphore =
    Semaphore::const_new(MAXIMUM_OUTSTANDING_CREDENTIAL_READS);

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
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LocalSyncRunSummary {
    /// Event batches transactionally resolved during this connection.
    pub batches_applied: u64,
    /// Ordered Event results transactionally recorded during this connection.
    pub events_resolved: u64,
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
    let mut store = open_sync_store(ledger_path.as_ref(), &config, None)?;
    synchronize_store_until_idle(&mut store, &config, None).await
}

/// Reconnects the bounded local Event session until daemon shutdown.
pub(crate) async fn run_reconnecting_local_event_sync(
    ledger_path: PathBuf,
    config: LocalSyncConfig,
    mut shutdown: watch::Receiver<bool>,
    degraded_modes: DegradedModes,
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
        let has_work = match local_work_requires_connection(&mut store, &config, Some(&health)) {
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
                synchronize_store_until_idle(&mut store, &config, Some(&mut health)),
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

fn local_work_requires_connection(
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
    guarded_store_operation(health, || store.has_eligible_event(&scope))
}

async fn synchronize_store_until_idle(
    store: &mut EdgeSyncStore,
    config: &LocalSyncConfig,
    mut health: Option<&mut SyncHealthReporter>,
) -> Result<LocalSyncRunSummary, LocalSyncError> {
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
    let hello = build_hello(
        &scope,
        &offered_versions,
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

    let maximum_events = usize::try_from(session.maximum_event_batch_size())
        .map_err(|_| LocalSyncError::Protocol)?;
    let mut summary = LocalSyncRunSummary::default();
    loop {
        let identity = BatchIdentity::try_new(new_id(), new_id(), new_id())
            .map_err(|_| LocalSyncError::LocalInvariant)?;
        let Some(pending) = guarded_store_operation(health.as_deref(), || {
            store.stage_next_event_batch(&scope, identity, maximum_events)
        })?
        else {
            close_cleanly(&outbound, &mut inbound, session.session_id()).await?;
            return Ok(summary);
        };
        let request = pending_message(&pending, session.session_id());
        within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(request.clone()))
            .await?;
        let response = next_message(&mut inbound).await?;
        let previously_durable = guarded_store_operation(health.as_deref(), || {
            store.durable_source_sequences_after_cursor(&scope)
        })?;
        let acknowledgement = validate_event_ack_with_durable_sequences(
            &scope,
            &request,
            &response,
            &previously_durable,
        )
        .map_err(|_| LocalSyncError::Protocol)?;
        let result_count = u64::try_from(acknowledgement.results.len())
            .map_err(|_| LocalSyncError::LocalInvariant)?;
        guarded_store_operation(health.as_deref(), || {
            store.apply_local_event_ack(&scope, &acknowledgement)
        })?;
        summary.batches_applied = summary
            .batches_applied
            .checked_add(1)
            .ok_or(LocalSyncError::LocalInvariant)?;
        summary.events_resolved = summary
            .events_resolved
            .checked_add(result_count)
            .ok_or(LocalSyncError::LocalInvariant)?;
        if retryable_results_require_reconnect(&acknowledgement.results) {
            close_cleanly(&outbound, &mut inbound, session.session_id()).await?;
            return Err(LocalSyncError::RemoteRetryable);
        }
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

async fn within_transport_deadline<T, E>(
    deadline: Duration,
    future: impl Future<Output = Result<T, E>>,
) -> Result<T, LocalSyncError> {
    timeout(deadline, future)
        .await
        .map_err(|_| LocalSyncError::Transport)?
        .map_err(|_| LocalSyncError::Transport)
}

async fn close_cleanly(
    outbound: &mpsc::Sender<SyncMessage>,
    inbound: &mut tonic::Streaming<SyncMessage>,
    session_id: [u8; 16],
) -> Result<(), LocalSyncError> {
    let goodbye = build_goodbye(session_id, new_id(), new_id());
    within_transport_deadline(PROTOCOL_RESPONSE_TIMEOUT, outbound.send(goodbye.clone())).await?;
    let response = timeout(CLEAN_CLOSE_TIMEOUT, next_message(inbound))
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
}
