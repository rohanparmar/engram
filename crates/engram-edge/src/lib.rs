#![forbid(unsafe_code)]

//! Minimal robot-local daemon lifecycle for the Engram Edge.
//!
//! The daemon owns one production-shaped [`engram_ledger::EdgeLedger`], serves
//! loopback-only read health endpoints, and checkpoints the ledger before a
//! graceful signal-driven exit. Later sync, query-cache, and policy-runtime
//! tasks remain explicitly unavailable rather than being simulated here.

/// Conservative Edge degraded-mode reducer.
pub mod degraded;
/// Durable robot-local Evidence upload queue.
pub mod evidence_queue;
/// Durable robot-local event upload outbox.
pub mod outbox;
/// Local-development-only reconnecting Event synchronization.
pub mod sync;

use std::ffi::OsString;
use std::future::Future;
use std::future::IntoFuture;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use engram_append::grpc::{AppendIngressFence, AppendPersistTarget, GrpcAppendEvents};
use engram_append::{
    AppendError, AppendEvents, CanonicalWriteGate, CanonicalWriteOperation, EdgeEventBatchSink,
    LocalEdgeEventAppender, TrustedEventScope,
};
use engram_core::event::{
    action_outcome_schema_registration, evidence_object_schema_registration,
    robot_observation_schema_registration, EVIDENCE_OBJECT_EVENT_TYPE,
    EVIDENCE_OBJECT_SCHEMA_VERSION, EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::proto::{EvidenceKind, EvidenceObject};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_core::source_admission::SourcePolicyMatchedEventEnvelope;
use engram_ledger::{EdgeLedger, LedgerError, LocalCandidateAppendOutcome, WalCheckpointStatus};
use engram_mcap_adapter::{
    read_indexed_file, AdapterByteSha256, IndexError, IndexLimits, PathErrorKind,
};
use engram_version::BuildInfo;
use prost::Message;
use rusqlite::ffi::ErrorCode;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};
use tokio::time::timeout;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::Server;
use uuid::Uuid;

use crate::degraded::{
    ActiveReason, ComponentHealth, DegradedConfig, DegradedMode, DegradedModes, DegradedReason,
    DegradedSnapshot, DurableMemoryHealth, HealthFact, HealthUpdate, HubSyncHealth,
    StateMachineHealth,
};
use crate::sync::protocol::LocalSyncScope;
use crate::sync::{EvidenceUploadConfig, LocalSyncConfig, WorkloadTlsClientConfig};

const RECEIPT_SCHEMA_VERSION: u8 = 1;
const HEALTH_SCHEMA_VERSION: u8 = 3;
const SCHEDULER_BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const HEALTH_DRAIN_TIMEOUT: Duration = Duration::from_millis(500);
const ADAPTER_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);
const SYNC_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);
const SYNC_ABORT_JOIN_TIMEOUT: Duration = Duration::from_millis(250);
const READINESS_PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_READINESS_RESPONSE_BYTES: usize = 8 * 1024;
const MAX_LOCAL_MCAP_BYTES: u64 = 64 * 1_024 * 1_024;
const LOCAL_CANDIDATE_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m3-009-adapter-source-profile.json"
));

/// One bounded upload selection from the robot-local scheduler.
#[derive(Debug, Eq, PartialEq)]
pub enum ScheduledUpload {
    /// Highest-priority immutable event envelopes.
    Events(Vec<outbox::QueuedEvent>),
    /// One lower-priority Evidence object that fits the supplied byte budget.
    Evidence(evidence_queue::UploadCandidate),
    /// Neither lane currently has eligible work.
    Idle,
}

/// Stable, redacted queue-composition failure classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueError {
    /// The event outbox could not open or select work.
    EventOutbox,
    /// The Evidence queue could not open or select work.
    EvidenceQueue,
    /// Another writer held scheduler arbitration beyond the bounded timeout.
    SchedulerBusy,
    /// Scheduler arbitration storage could not open, validate, or commit.
    SchedulerStorage,
}

impl QueueError {
    /// Stable machine-readable failure code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::EventOutbox => "EVENT_OUTBOX_UNAVAILABLE",
            Self::EvidenceQueue => "EVIDENCE_QUEUE_UNAVAILABLE",
            Self::SchedulerBusy => "SCHEDULER_BUSY",
            Self::SchedulerStorage => "SCHEDULER_STORAGE_UNAVAILABLE",
        }
    }
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for QueueError {}

/// Durable event and Evidence queues sharing the exact Edge ledger file.
pub struct EdgeUploadQueues {
    event_outbox: outbox::EventOutbox,
    evidence_queue: evidence_queue::EvidenceQueue,
    scheduler: Connection,
}

impl EdgeUploadQueues {
    /// Opens the validate-only queue handles after the ledger migration commits.
    ///
    /// # Errors
    ///
    /// Returns a stable queue error when a migrated queue or scheduler
    /// arbitration connection cannot open.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, QueueError> {
        let path = path.as_ref();
        let event_outbox = outbox::EventOutbox::open(path).map_err(|_| QueueError::EventOutbox)?;
        let evidence_queue =
            evidence_queue::EvidenceQueue::open(path).map_err(|_| QueueError::EvidenceQueue)?;
        let scheduler = open_scheduler_connection(path)?;
        Ok(Self {
            event_outbox,
            evidence_queue,
            scheduler,
        })
    }

    /// Selects bounded event work before considering one Evidence upload.
    ///
    /// # Errors
    ///
    /// Returns a stable queue error if arbitration cannot commit or either
    /// durable lane cannot be read.
    pub fn next_upload(
        &mut self,
        maximum_events: usize,
        maximum_evidence_bytes: u64,
    ) -> Result<ScheduledUpload, QueueError> {
        self.next_upload_after_event_read(maximum_events, maximum_evidence_bytes, || {})
    }

    fn next_upload_after_event_read(
        &mut self,
        maximum_events: usize,
        maximum_evidence_bytes: u64,
        after_event_read: impl FnOnce(),
    ) -> Result<ScheduledUpload, QueueError> {
        let arbitration = self
            .scheduler
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| map_scheduler_error(&error))?;
        let events = self
            .event_outbox
            .next_eligible_events(maximum_events)
            .map_err(|_| QueueError::EventOutbox)?;
        after_event_read();
        let selected = if events.is_empty() {
            self.evidence_queue
                .next_eligible(maximum_evidence_bytes)
                .map(|candidate| match candidate {
                    Some(candidate) => ScheduledUpload::Evidence(candidate),
                    None => ScheduledUpload::Idle,
                })
                .map_err(|_| QueueError::EvidenceQueue)?
        } else {
            ScheduledUpload::Events(events)
        };
        arbitration
            .commit()
            .map_err(|error| map_scheduler_error(&error))?;
        Ok(selected)
    }

    /// Read-only access to the event outbox for sync and pressure orchestration.
    #[must_use]
    pub const fn event_outbox(&self) -> &outbox::EventOutbox {
        &self.event_outbox
    }

    /// Read-only access to the Evidence queue for sync and pressure orchestration.
    #[must_use]
    pub const fn evidence_queue(&self) -> &evidence_queue::EvidenceQueue {
        &self.evidence_queue
    }
}

fn open_scheduler_connection(path: &std::path::Path) -> Result<Connection, QueueError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection =
        Connection::open_with_flags(path, flags).map_err(|error| map_scheduler_error(&error))?;
    connection
        .busy_timeout(SCHEDULER_BUSY_TIMEOUT)
        .map_err(|error| map_scheduler_error(&error))?;
    let journal_mode: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .map_err(|error| map_scheduler_error(&error))?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(QueueError::SchedulerStorage);
    }
    Ok(connection)
}

fn map_scheduler_error(error: &rusqlite::Error) -> QueueError {
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => QueueError::SchedulerBusy,
        _ => QueueError::SchedulerStorage,
    }
}

/// Fully validated daemon configuration.
pub struct Config {
    mode: Mode,
    json: bool,
}

enum Mode {
    Serve {
        ledger_path: PathBuf,
        health_bind: SocketAddr,
        sync: Option<Box<LocalSyncConfig>>,
        adapter: Option<Box<AdapterIngressConfig>>,
    },
    CheckReady(SocketAddr),
}

struct AdapterIngressConfig {
    bind: SocketAddr,
    scope: TrustedEventScope,
}

impl Config {
    /// Parses the strict `engramd` command-line contract.
    ///
    /// # Errors
    ///
    /// Returns [`DaemonError::InvalidConfig`] for invalid daemon-server inputs
    /// and [`DaemonError::ReadinessCheckFailed`] for an invalid probe command.
    #[allow(
        clippy::too_many_lines,
        reason = "one strict all-or-none CLI contract keeps option interactions visible"
    )]
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, DaemonError> {
        let arguments: Vec<OsString> = arguments.into_iter().collect();
        if arguments
            .first()
            .is_some_and(|value| value == "--check-ready")
        {
            return Self::parse_readiness_probe(&arguments);
        }

        let mut arguments = arguments.into_iter();
        let mut ledger_path = None;
        let mut health_bind = None;
        let mut hub_endpoint = None;
        let mut sync_peer_id = None;
        let mut sync_tenant_id = None;
        let mut sync_site_id = None;
        let mut sync_robot_id = None;
        let mut sync_robot_boot_id = None;
        let mut sync_certificate = None;
        let mut sync_private_key = None;
        let mut sync_ca_certificate = None;
        let mut sync_server_name = None;
        let mut sync_evidence_root = None;
        let mut sync_evidence_upload_capability = None;
        let mut sync_evidence_upload_origin = None;
        let mut adapter_grpc_bind = None;
        let mut adapter_tenant_id = None;
        let mut adapter_site_id = None;
        let mut adapter_principal_id = None;
        let mut adapter_robot_id = None;
        let mut adapter_purpose = None;
        let mut adapter_local_candidate = false;
        let mut json = false;

        while let Some(argument) = arguments.next() {
            if argument == "--ledger-path" {
                if ledger_path.is_some() {
                    return Err(DaemonError::InvalidConfig);
                }
                ledger_path = Some(PathBuf::from(
                    arguments.next().ok_or(DaemonError::InvalidConfig)?,
                ));
            } else if argument == "--health-bind" {
                if health_bind.is_some() {
                    return Err(DaemonError::InvalidConfig);
                }
                let value = arguments.next().ok_or(DaemonError::InvalidConfig)?;
                let value = value.to_str().ok_or(DaemonError::InvalidConfig)?;
                let address = value
                    .parse::<SocketAddr>()
                    .map_err(|_| DaemonError::InvalidConfig)?;
                if !address.ip().is_loopback() {
                    return Err(DaemonError::InvalidConfig);
                }
                health_bind = Some(address);
            } else if argument == "--hub-endpoint" {
                hub_endpoint = parse_unique_utf8(&mut arguments, hub_endpoint.as_ref())?;
            } else if argument == "--sync-peer-id" {
                sync_peer_id = parse_unique_utf8(&mut arguments, sync_peer_id.as_ref())?;
            } else if argument == "--sync-tenant-id" {
                sync_tenant_id = parse_unique_utf8(&mut arguments, sync_tenant_id.as_ref())?;
            } else if argument == "--sync-site-id" {
                sync_site_id = parse_unique_utf8(&mut arguments, sync_site_id.as_ref())?;
            } else if argument == "--sync-robot-id" {
                sync_robot_id = parse_unique_utf8(&mut arguments, sync_robot_id.as_ref())?;
            } else if argument == "--sync-robot-boot-id" {
                sync_robot_boot_id =
                    parse_unique_utf8(&mut arguments, sync_robot_boot_id.as_ref())?;
            } else if argument == "--sync-certificate" {
                sync_certificate = parse_unique_utf8(&mut arguments, sync_certificate.as_ref())?;
            } else if argument == "--sync-private-key" {
                sync_private_key = parse_unique_utf8(&mut arguments, sync_private_key.as_ref())?;
            } else if argument == "--sync-ca-certificate" {
                sync_ca_certificate =
                    parse_unique_utf8(&mut arguments, sync_ca_certificate.as_ref())?;
            } else if argument == "--sync-server-name" {
                sync_server_name = parse_unique_utf8(&mut arguments, sync_server_name.as_ref())?;
            } else if argument == "--sync-evidence-root" {
                sync_evidence_root =
                    parse_unique_utf8(&mut arguments, sync_evidence_root.as_ref())?;
            } else if argument == "--sync-evidence-upload-capability" {
                sync_evidence_upload_capability =
                    parse_unique_utf8(&mut arguments, sync_evidence_upload_capability.as_ref())?;
            } else if argument == "--sync-evidence-upload-origin" {
                sync_evidence_upload_origin =
                    parse_unique_utf8(&mut arguments, sync_evidence_upload_origin.as_ref())?;
            } else if argument == "--adapter-grpc-bind" {
                if adapter_grpc_bind.is_some() {
                    return Err(DaemonError::InvalidConfig);
                }
                let value = arguments.next().ok_or(DaemonError::InvalidConfig)?;
                let value = value.to_str().ok_or(DaemonError::InvalidConfig)?;
                let address = value
                    .parse::<SocketAddr>()
                    .map_err(|_| DaemonError::InvalidConfig)?;
                if !address.ip().is_loopback() {
                    return Err(DaemonError::InvalidConfig);
                }
                adapter_grpc_bind = Some(address);
            } else if argument == "--adapter-tenant-id" {
                adapter_tenant_id = parse_unique_utf8(&mut arguments, adapter_tenant_id.as_ref())?;
            } else if argument == "--adapter-site-id" {
                adapter_site_id = parse_unique_utf8(&mut arguments, adapter_site_id.as_ref())?;
            } else if argument == "--adapter-principal-id" {
                adapter_principal_id =
                    parse_unique_utf8(&mut arguments, adapter_principal_id.as_ref())?;
            } else if argument == "--adapter-robot-id" {
                adapter_robot_id = parse_unique_utf8(&mut arguments, adapter_robot_id.as_ref())?;
            } else if argument == "--adapter-purpose" {
                adapter_purpose = parse_unique_utf8(&mut arguments, adapter_purpose.as_ref())?;
            } else if argument == "--adapter-local-candidate" {
                if adapter_local_candidate {
                    return Err(DaemonError::InvalidConfig);
                }
                adapter_local_candidate = true;
            } else if argument == "--json" {
                if json {
                    return Err(DaemonError::InvalidConfig);
                }
                json = true;
            } else {
                return Err(DaemonError::InvalidConfig);
            }
        }

        let ledger_path = ledger_path.ok_or(DaemonError::InvalidConfig)?;
        if !ledger_path.is_absolute() || ledger_path.file_name().is_none() {
            return Err(DaemonError::InvalidConfig);
        }
        let sync = parse_local_sync_config(SyncArguments {
            endpoint: hub_endpoint,
            peer_id: sync_peer_id,
            tenant_id: sync_tenant_id,
            site_id: sync_site_id,
            robot_id: sync_robot_id,
            robot_boot_id: sync_robot_boot_id,
            certificate: sync_certificate,
            private_key: sync_private_key,
            ca_certificate: sync_ca_certificate,
            server_name: sync_server_name,
            evidence_root: sync_evidence_root,
            evidence_upload_capability: sync_evidence_upload_capability,
            evidence_upload_origin: sync_evidence_upload_origin,
        })?
        .map(Box::new);
        let adapter = parse_adapter_ingress_config(AdapterArguments {
            bind: adapter_grpc_bind,
            tenant_id: adapter_tenant_id,
            site_id: adapter_site_id,
            principal_id: adapter_principal_id,
            robot_id: adapter_robot_id,
            purpose: adapter_purpose,
            local_candidate: adapter_local_candidate,
        })?
        .map(Box::new);
        if let (Some(sync), Some(adapter)) = (sync.as_ref(), adapter.as_ref()) {
            let scope = sync.scope();
            if sync.evidence_upload().is_some()
                && (adapter.scope.tenant_id().as_bytes() != &scope.tenant_id()
                    || adapter.scope.site_id().as_bytes() != &scope.site_id()
                    || adapter.scope.robot_id().as_bytes() != &scope.robot_id())
            {
                return Err(DaemonError::InvalidConfig);
            }
        }

        Ok(Self {
            mode: Mode::Serve {
                ledger_path,
                health_bind: health_bind.ok_or(DaemonError::InvalidConfig)?,
                sync,
                adapter,
            },
            json,
        })
    }

    fn parse_readiness_probe(arguments: &[OsString]) -> Result<Self, DaemonError> {
        let json = match arguments {
            [_, _] => false,
            [_, _, flag] if flag == "--json" => true,
            _ => return Err(DaemonError::ReadinessCheckFailed),
        };
        let value = arguments
            .get(1)
            .and_then(|value| value.to_str())
            .ok_or(DaemonError::ReadinessCheckFailed)?;
        let address = value
            .parse::<SocketAddr>()
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        if !address.ip().is_loopback() {
            return Err(DaemonError::ReadinessCheckFailed);
        }
        Ok(Self {
            mode: Mode::CheckReady(address),
            json,
        })
    }
}

struct AdapterArguments {
    bind: Option<SocketAddr>,
    tenant_id: Option<String>,
    site_id: Option<String>,
    principal_id: Option<String>,
    robot_id: Option<String>,
    purpose: Option<String>,
    local_candidate: bool,
}

fn parse_adapter_ingress_config(
    arguments: AdapterArguments,
) -> Result<Option<AdapterIngressConfig>, DaemonError> {
    let AdapterArguments {
        bind,
        tenant_id,
        site_id,
        principal_id,
        robot_id,
        purpose,
        local_candidate,
    } = arguments;
    let (bind, tenant_id, site_id, principal_id, robot_id, purpose) = match (
        bind,
        tenant_id,
        site_id,
        principal_id,
        robot_id,
        purpose,
        local_candidate,
    ) {
        (None, None, None, None, None, None, false) => return Ok(None),
        (
            Some(bind),
            Some(tenant_id),
            Some(site_id),
            Some(principal_id),
            Some(robot_id),
            Some(purpose),
            true,
        ) => (bind, tenant_id, site_id, principal_id, robot_id, purpose),
        _ => return Err(DaemonError::InvalidConfig),
    };
    let scope = TrustedEventScope::new(
        parse_uuid_value(&tenant_id)?,
        parse_uuid_value(&site_id)?,
        parse_uuid_value(&principal_id)?,
        parse_uuid_value(&robot_id)?,
        purpose,
    )
    .map_err(|_| DaemonError::InvalidConfig)?;
    Ok(Some(AdapterIngressConfig { bind, scope }))
}

fn parse_unique_utf8(
    arguments: &mut impl Iterator<Item = OsString>,
    existing: Option<&String>,
) -> Result<Option<String>, DaemonError> {
    if existing.is_some() {
        return Err(DaemonError::InvalidConfig);
    }
    arguments
        .next()
        .and_then(|value| value.into_string().ok())
        .map(Some)
        .ok_or(DaemonError::InvalidConfig)
}

struct SyncArguments {
    endpoint: Option<String>,
    peer_id: Option<String>,
    tenant_id: Option<String>,
    site_id: Option<String>,
    robot_id: Option<String>,
    robot_boot_id: Option<String>,
    certificate: Option<String>,
    private_key: Option<String>,
    ca_certificate: Option<String>,
    server_name: Option<String>,
    evidence_root: Option<String>,
    evidence_upload_capability: Option<String>,
    evidence_upload_origin: Option<String>,
}

fn parse_local_sync_config(
    arguments: SyncArguments,
) -> Result<Option<LocalSyncConfig>, DaemonError> {
    let SyncArguments {
        endpoint,
        peer_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        certificate,
        private_key,
        ca_certificate,
        server_name,
        evidence_root,
        evidence_upload_capability,
        evidence_upload_origin,
    } = arguments;
    let (endpoint, peer_id, tenant_id, site_id, robot_id, robot_boot_id) = match (
        endpoint,
        peer_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
    ) {
        (None, None, None, None, None, None) => {
            if [
                certificate,
                private_key,
                ca_certificate,
                server_name,
                evidence_root,
                evidence_upload_capability,
                evidence_upload_origin,
            ]
            .into_iter()
            .any(|value| value.is_some())
            {
                return Err(DaemonError::InvalidConfig);
            }
            return Ok(None);
        }
        (
            Some(endpoint),
            Some(peer_id),
            Some(tenant_id),
            Some(site_id),
            Some(robot_id),
            Some(boot),
        ) => (endpoint, peer_id, tenant_id, site_id, robot_id, boot),
        _ => return Err(DaemonError::InvalidConfig),
    };
    let scope = LocalSyncScope::try_new(
        parse_uuid(&tenant_id)?,
        parse_uuid(&site_id)?,
        parse_uuid(&robot_id)?,
        parse_uuid(&robot_boot_id)?,
    )
    .map_err(|_| DaemonError::InvalidConfig)?;
    let tls = match (certificate, private_key, ca_certificate, server_name) {
        (None, None, None, None) => None,
        (Some(certificate), Some(private_key), Some(ca_certificate), Some(server_name)) => Some(
            WorkloadTlsClientConfig::try_new(
                PathBuf::from(certificate),
                PathBuf::from(private_key),
                PathBuf::from(ca_certificate),
                server_name,
            )
            .map_err(|_| DaemonError::InvalidConfig)?,
        ),
        _ => return Err(DaemonError::InvalidConfig),
    };
    let evidence_upload = match (
        evidence_root,
        evidence_upload_capability,
        evidence_upload_origin,
    ) {
        (None, None, None) => None,
        (Some(root), Some(capability), Some(upload_origin)) => Some(
            EvidenceUploadConfig::try_new(PathBuf::from(root), capability, &upload_origin)
                .map_err(|_| DaemonError::InvalidConfig)?,
        ),
        _ => return Err(DaemonError::InvalidConfig),
    };
    let config = match tls {
        Some(tls) => LocalSyncConfig::try_new_mtls(endpoint, parse_uuid(&peer_id)?, scope, tls),
        None => LocalSyncConfig::try_new(endpoint, parse_uuid(&peer_id)?, scope),
    }
    .map_err(|_| DaemonError::InvalidConfig)?;
    Ok(Some(match evidence_upload {
        Some(evidence_upload) => config.with_evidence_upload(evidence_upload),
        None => config,
    }))
}

fn parse_uuid(value: &str) -> Result<[u8; 16], DaemonError> {
    parse_uuid_value(value).map(Uuid::into_bytes)
}

fn parse_uuid_value(value: &str) -> Result<Uuid, DaemonError> {
    Uuid::parse_str(value).map_err(|_| DaemonError::InvalidConfig)
}

/// Stable, redacted daemon failure classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DaemonError {
    /// Strict command-line validation failed.
    InvalidConfig,
    /// The loopback health listener could not bind.
    HealthBindFailed,
    /// The explicitly local adapter gRPC listener could not bind.
    AdapterBindFailed,
    /// The explicitly local adapter admission candidate could not open.
    AdapterOpenFailed,
    /// The explicitly local adapter gRPC listener failed after startup.
    AdapterServerFailed,
    /// The adapter listener did not release its Edge ledger handle in time.
    AdapterDrainTimedOut,
    /// The production-shaped local ledger could not open.
    LedgerOpenFailed,
    /// The migrated durable queue handles could not open.
    QueueOpenFailed,
    /// The local sync task panicked or was cancelled unexpectedly.
    SyncTaskFailed,
    /// The local sync task did not release its stream and `SQLite` handle in time.
    SyncDrainTimedOut,
    /// Installing or waiting on a shutdown signal failed.
    SignalFailed,
    /// The read-only HTTP listener failed after startup.
    HttpServerFailed,
    /// The passive checkpoint was blocked by another connection.
    CheckpointBusy,
    /// The passive checkpoint itself failed.
    CheckpointFailed,
    /// A stable receipt could not be written.
    OutputFailed,
    /// A readiness probe was invalid, unavailable, malformed, or not ready.
    ReadinessCheckFailed,
}

impl DaemonError {
    /// Stable machine-readable failure code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidConfig => "INVALID_CONFIG",
            Self::HealthBindFailed => "HEALTH_BIND_FAILED",
            Self::AdapterBindFailed => "ADAPTER_BIND_FAILED",
            Self::AdapterOpenFailed => "ADAPTER_OPEN_FAILED",
            Self::AdapterServerFailed => "ADAPTER_SERVER_FAILED",
            Self::AdapterDrainTimedOut => "ADAPTER_DRAIN_TIMED_OUT",
            Self::LedgerOpenFailed => "LEDGER_OPEN_FAILED",
            Self::QueueOpenFailed => "QUEUE_OPEN_FAILED",
            Self::SyncTaskFailed => "SYNC_TASK_FAILED",
            Self::SyncDrainTimedOut => "SYNC_DRAIN_TIMED_OUT",
            Self::SignalFailed => "SIGNAL_FAILED",
            Self::HttpServerFailed => "HTTP_SERVER_FAILED",
            Self::CheckpointBusy => "CHECKPOINT_BUSY",
            Self::CheckpointFailed => "CHECKPOINT_FAILED",
            Self::OutputFailed => "OUTPUT_FAILED",
            Self::ReadinessCheckFailed => "READINESS_CHECK_FAILED",
        }
    }
}

/// Runs the daemon until SIGINT or SIGTERM, then checkpoints the WAL.
///
/// # Errors
///
/// Returns a stable, redacted [`DaemonError`] when configuration, binding,
/// ledger open, serving, signal handling, checkpointing, or receipt output
/// fails.
pub async fn run(config: Config) -> Result<(), DaemonError> {
    match config.mode {
        Mode::Serve {
            ledger_path,
            health_bind,
            sync,
            adapter,
        } => serve(ledger_path, health_bind, sync, adapter, config.json).await,
        Mode::CheckReady(address) => check_ready(address, config.json).await,
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one lifecycle function keeps adapter and sync startup/drain ordering auditable"
)]
async fn serve(
    ledger_path: PathBuf,
    health_bind: SocketAddr,
    sync: Option<Box<LocalSyncConfig>>,
    adapter_config: Option<Box<AdapterIngressConfig>>,
    json: bool,
) -> Result<(), DaemonError> {
    let listener = TcpListener::bind(health_bind)
        .await
        .map_err(|_| DaemonError::HealthBindFailed)?;
    let actual_bind = listener
        .local_addr()
        .map_err(|_| DaemonError::HealthBindFailed)?;
    let ledger = EdgeLedger::open(&ledger_path).map_err(|_| DaemonError::LedgerOpenFailed)?;
    let queues = EdgeUploadQueues::open(&ledger_path).map_err(|_| DaemonError::QueueOpenFailed)?;
    let degraded_modes = capture_only_degraded_modes()?;
    let local_mcap_root = sync
        .as_deref()
        .and_then(LocalSyncConfig::evidence_upload)
        .map(|config| config.evidence_root().to_path_buf());
    let local_mcap_sync_scope = sync.as_deref().map(LocalSyncConfig::scope);

    let mut adapter = prepare_optional_adapter(
        &ledger_path,
        adapter_config,
        degraded_modes.clone(),
        local_mcap_root,
        local_mcap_sync_scope,
    )
    .await?;
    let adapter_bind = adapter.as_ref().map(|runtime| runtime.bind);
    let mut adapter_shutdown = adapter.as_mut().and_then(|runtime| runtime.shutdown.take());
    let sync_configured = sync.is_some();
    let artifact_hints = crate::sync::ArtifactHintState::default();
    let (sync_shutdown, sync_task) = if let Some(sync) = sync {
        let (shutdown, receiver) = watch::channel(false);
        let path = ledger_path.clone();
        let sync_health = degraded_modes.clone();
        let task = spawn_local_sync(path, *sync, receiver, sync_health, artifact_hints.clone());
        (Some(shutdown), Some(task))
    } else {
        (None, None)
    };

    let signal = shutdown_signal()?;
    let (begin_drain, drain_started) = oneshot::channel();
    let health_state = HealthState {
        degraded_modes: degraded_modes.clone(),
        sync_configured,
        artifact_hints,
    };
    let server = axum::serve(listener, health_router(health_state))
        .with_graceful_shutdown(async {
            let _ = drain_started.await;
        })
        .into_future();
    let mut server = Box::pin(server);
    let mut signal = Box::pin(signal);
    write_startup_receipt(actual_bind, adapter_bind, &degraded_modes.snapshot(), json)?;

    let mut adapter_finished = false;
    let drain = {
        let adapter_server = async {
            match adapter.as_mut() {
                Some(runtime) => runtime.server.as_mut().await,
                None => std::future::pending::<Result<(), DaemonError>>().await,
            }
        };
        tokio::pin!(adapter_server);

        tokio::select! {
            result = server.as_mut() => {
                let _ = result;
                Err(DaemonError::HttpServerFailed)
            }
            result = signal.as_mut() => {
                if let Err(error) = result {
                    Err(error)
                } else {
                    let _ = begin_drain.send(());
                    if let Some(shutdown) = adapter_shutdown.take() {
                        let _ = shutdown.send(());
                    }
                    match timeout(HEALTH_DRAIN_TIMEOUT, server.as_mut()).await {
                        Ok(Ok(())) => Ok(HealthDrain::Complete),
                        Ok(Err(_)) => Err(DaemonError::HttpServerFailed),
                        Err(_) => Ok(HealthDrain::TimedOut),
                    }
                }
            }
            result = adapter_server.as_mut() => {
                adapter_finished = true;
                match result {
                    Ok(()) => Err(DaemonError::AdapterServerFailed),
                    Err(error) => Err(error),
                }
            }
        }
    };
    if let Some(shutdown) = adapter_shutdown.take() {
        let _ = shutdown.send(());
    }
    if let Some(shutdown) = sync_shutdown {
        let _ = shutdown.send(true);
    }
    drop(server);
    let sync_drain = drain_sync_task(sync_task).await;
    let adapter_drain = drain_adapter_ingress(adapter.as_mut(), adapter_finished).await;
    drop(adapter);
    drop(queues);
    // A timed-out adapter server may still own a blocking append. Never emit a
    // checkpoint or clean-shutdown receipt until every admitted adapter write
    // has been fenced by graceful server termination.
    adapter_drain?;
    let checkpoint = ledger
        .checkpoint_passive()
        .map_err(|_| DaemonError::CheckpointFailed)
        .and_then(ensure_checkpoint_complete)?;
    sync_drain?;
    write_shutdown_receipt(checkpoint, drain?, json)
}

fn capture_only_degraded_modes() -> Result<DegradedModes, DaemonError> {
    let degraded_modes = DegradedModes::start(DegradedConfig::capture_only())
        .map_err(|_| DaemonError::InvalidConfig)?;
    let _ = degraded_modes.update(HealthUpdate::DurableMemory(HealthFact {
        revision: NonZeroU64::MIN,
        state: DurableMemoryHealth::Healthy,
    }));
    let _ = degraded_modes.update(HealthUpdate::StateMachine(HealthFact {
        revision: NonZeroU64::MIN,
        state: StateMachineHealth::Healthy,
    }));
    let _ = degraded_modes.update(HealthUpdate::HubSync(HealthFact {
        revision: NonZeroU64::MIN,
        state: HubSyncHealth::Disconnected,
    }));
    Ok(degraded_modes)
}

type AdapterServer = Pin<Box<dyn Future<Output = Result<(), DaemonError>> + Send>>;

struct DegradedCanonicalWriteGate {
    degraded_modes: DegradedModes,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedAppendBundle {
    source_policy: String,
    not_before_unix_seconds: i64,
    expires_at_unix_seconds: i64,
    signature_hex: String,
}

fn adapter_ledger(
    path: &std::path::Path,
) -> Result<(EdgeLedger, SourceAdmissionPolicySnapshot), DaemonError> {
    use engram_ledger::LocalAuthorityGrant;
    use std::io::Read;
    let error = || DaemonError::AdapterOpenFailed;
    match (
        std::env::var_os("ENGRAM_EDGE_APPEND_BUNDLE"),
        std::env::var_os("ENGRAM_EDGE_APPEND_TRUST_KEY_HEX"),
    ) {
        (None, None) => {
            let policy = SourceAdmissionPolicySnapshot::compile(LOCAL_CANDIDATE_POLICY.into())
                .map_err(|_| error())?;
            Ok((
                EdgeLedger::open_local_candidate(path, &policy).map_err(|_| error())?,
                policy,
            ))
        }
        (Some(bundle), Some(anchor)) => {
            let mut bytes = Vec::new();
            std::fs::File::open(bundle)
                .map_err(|_| error())?
                .take(2_097_153)
                .read_to_end(&mut bytes)
                .map_err(|_| error())?;
            if bytes.len() > 2_097_152 {
                return Err(error());
            }
            let bundle: SignedAppendBundle = serde_json::from_slice(&bytes).map_err(|_| error())?;
            let policy = SourceAdmissionPolicySnapshot::compile(
                bundle.source_policy.into_bytes().into_boxed_slice(),
            )
            .map_err(|_| error())?;
            let key_bytes = hex::decode(anchor.to_str().ok_or_else(error)?)
                .map_err(|_| error())?
                .try_into()
                .map_err(|_| error())?;
            let key = ed25519_dalek::VerifyingKey::from_bytes(&key_bytes).map_err(|_| error())?;
            let sig = ed25519_dalek::Signature::from_slice(
                &hex::decode(bundle.signature_hex).map_err(|_| error())?,
            )
            .map_err(|_| error())?;
            let grant = LocalAuthorityGrant::new(
                &policy,
                bundle.not_before_unix_seconds,
                bundle.expires_at_unix_seconds,
            );
            Ok((
                EdgeLedger::open_with_local_grant(path, &policy, grant, &sig, &key)
                    .map_err(|_| error())?,
                policy,
            ))
        }
        _ => Err(error()),
    }
}

struct LocalMcapEventAppender {
    evidence_root: Option<PathBuf>,
    sync_scope: Option<LocalSyncScope>,
}

impl LocalEdgeEventAppender for LocalMcapEventAppender {
    fn append(
        &self,
        ledger: &mut EdgeLedger,
        matched: SourcePolicyMatchedEventEnvelope,
    ) -> Result<LocalCandidateAppendOutcome, LedgerError> {
        let event = matched.event();
        let Some(payload) = event.payload.as_ref() else {
            return Err(LedgerError::InvalidIndexedEvent);
        };
        if event.event_type != EVIDENCE_OBJECT_EVENT_TYPE
            || event.schema_version != EVIDENCE_OBJECT_SCHEMA_VERSION
            || payload.type_url != EVIDENCE_OBJECT_TYPE_URL
        {
            return ledger.append_local_candidate(matched);
        }

        let object = EvidenceObject::decode(payload.value.as_slice())
            .map_err(|_| LedgerError::InvalidIndexedEvent)?;
        if object.kind != EvidenceKind::Mcap as i32 {
            return ledger.append_local_candidate(matched);
        }
        let sync_scope = self.sync_scope.ok_or(LedgerError::StorageFailure)?;
        if event.tenant_id.as_slice() != sync_scope.tenant_id()
            || event.site_id.as_slice() != sync_scope.site_id()
            || event.robot_id.as_slice() != sync_scope.robot_id()
            || event.robot_boot_id.as_slice() != sync_scope.robot_boot_id()
        {
            return Err(LedgerError::InvalidIndexedEvent);
        }
        let evidence_id =
            Uuid::from_slice(&object.evidence_id).map_err(|_| LedgerError::InvalidIndexedEvent)?;
        if object.mime_type != "application/mcap"
            || object.byte_size == 0
            || object.byte_size > MAX_LOCAL_MCAP_BYTES
        {
            return Err(LedgerError::InvalidIndexedEvent);
        }
        let sha256: [u8; 32] = object
            .sha256
            .as_slice()
            .try_into()
            .map_err(|_| LedgerError::InvalidIndexedEvent)?;
        let local_locator = format!("objects/{evidence_id}.mcap");
        if let Some(acknowledgement) =
            ledger.read_exact_local_evidence_replay(&matched, &local_locator)?
        {
            return Ok(LocalCandidateAppendOutcome::Duplicate(acknowledgement));
        }
        let evidence_root = self
            .evidence_root
            .as_ref()
            .ok_or(LedgerError::StorageFailure)?;
        let opened = read_indexed_file(
            evidence_root,
            std::path::Path::new(&local_locator),
            Some(AdapterByteSha256::from_bytes(sha256)),
            &local_capture_index_limits(object.byte_size),
        )
        .map_err(|error| map_local_mcap_index_error(&error))?;
        if opened.index().file_bytes != object.byte_size {
            return Err(LedgerError::InvalidIndexedEvent);
        }
        let outcome = ledger.append_local_evidence_candidate(matched, &local_locator);
        // Keep the verified file descriptor open through the SQLite commit. This
        // narrows replacement races but does not make the filesystem immutable.
        drop(opened);
        outcome
    }
}

const fn map_local_mcap_index_error(error: &IndexError) -> LedgerError {
    match error {
        IndexError::Path(
            PathErrorKind::Missing | PathErrorKind::PermissionDenied | PathErrorKind::Unavailable,
        )
        | IndexError::ReadFailed
        | IndexError::SourceChanged
        | IndexError::UnsupportedPlatform => LedgerError::StorageFailure,
        IndexError::Path(
            PathErrorKind::Invalid | PathErrorKind::UnsafeResolution | PathErrorKind::NotRegular,
        )
        | IndexError::HashMismatch
        | IndexError::SizeMismatch
        | IndexError::LimitExceeded(_)
        | IndexError::Corrupt(_)
        | IndexError::DuplicateDefinition(_)
        | IndexError::UnsupportedCompression => LedgerError::InvalidIndexedEvent,
    }
}

const fn local_capture_index_limits(maximum_file_bytes: u64) -> IndexLimits {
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

impl CanonicalWriteGate for DegradedCanonicalWriteGate {
    fn run(
        &self,
        operation: CanonicalWriteOperation,
    ) -> Result<engram_append::AppendReply, AppendError> {
        self.degraded_modes
            .with_canonical_write_admission(operation)
            .unwrap_or(Err(AppendError::SinkUnavailable))
    }
}

struct AdapterIngressRuntime {
    bind: SocketAddr,
    shutdown: Option<oneshot::Sender<()>>,
    server: AdapterServer,
    ingress_fence: AppendIngressFence,
    writer_fence: EdgeEventBatchSink<'static>,
}

async fn prepare_optional_adapter(
    ledger_path: &std::path::Path,
    config: Option<Box<AdapterIngressConfig>>,
    degraded_modes: DegradedModes,
    local_mcap_root: Option<PathBuf>,
    local_mcap_sync_scope: Option<LocalSyncScope>,
) -> Result<Option<AdapterIngressRuntime>, DaemonError> {
    match config {
        Some(config) => prepare_adapter_ingress(
            ledger_path,
            *config,
            degraded_modes,
            local_mcap_root,
            local_mcap_sync_scope,
        )
        .await
        .map(Some),
        None => Ok(None),
    }
}

async fn prepare_adapter_ingress(
    ledger_path: &std::path::Path,
    config: AdapterIngressConfig,
    degraded_modes: DegradedModes,
    local_mcap_root: Option<PathBuf>,
    local_mcap_sync_scope: Option<LocalSyncScope>,
) -> Result<AdapterIngressRuntime, DaemonError> {
    let listener = TcpListener::bind(config.bind)
        .await
        .map_err(|_| DaemonError::AdapterBindFailed)?;
    let bind = listener
        .local_addr()
        .map_err(|_| DaemonError::AdapterBindFailed)?;
    let (adapter_ledger, policy) = adapter_ledger(ledger_path)?;
    let mut sink = EdgeEventBatchSink::new(
        adapter_ledger,
        vec![
            evidence_object_schema_registration(),
            action_outcome_schema_registration(),
            robot_observation_schema_registration(),
        ],
        policy,
    )
    .map_err(|_| DaemonError::AdapterOpenFailed)?;
    sink = sink
        .with_local_event_appender(Arc::new(LocalMcapEventAppender {
            evidence_root: local_mcap_root,
            sync_scope: local_mcap_sync_scope,
        }))
        .map_err(|_| DaemonError::AdapterOpenFailed)?;
    let sink =
        sink.with_canonical_write_gate(Arc::new(DegradedCanonicalWriteGate { degraded_modes }));
    let writer_fence = sink.clone();
    let service = GrpcAppendEvents::for_target(
        Arc::new(AppendEvents::new(sink)),
        config.scope,
        AppendPersistTarget::Edge,
    )
    .into_server();
    let ingress_fence = service.ingress_fence();
    let (shutdown, receiver) = oneshot::channel();
    let server = Box::pin(async move {
        Server::builder()
            .add_service(service)
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = receiver.await;
            })
            .await
            .map_err(|_| DaemonError::AdapterServerFailed)
    });
    Ok(AdapterIngressRuntime {
        bind,
        shutdown: Some(shutdown),
        server,
        ingress_fence,
        writer_fence,
    })
}

async fn drain_adapter_ingress(
    runtime: Option<&mut AdapterIngressRuntime>,
    already_finished: bool,
) -> Result<(), DaemonError> {
    let Some(runtime) = runtime else {
        return Ok(());
    };
    let writer_fence = runtime.writer_fence.clone();
    let ingress_fence = runtime.ingress_fence.clone();
    let drain = async {
        if !already_finished {
            runtime.server.as_mut().await?;
        }
        ingress_fence
            .wait_idle()
            .await
            .map_err(|_| DaemonError::AdapterServerFailed)?;
        writer_fence
            .wait_idle()
            .await
            .map_err(|_| DaemonError::AdapterServerFailed)
    };
    match timeout(ADAPTER_DRAIN_TIMEOUT, drain).await {
        Ok(result) => result,
        Err(_) => Err(DaemonError::AdapterDrainTimedOut),
    }
}

async fn drain_sync_task(task: Option<tokio::task::JoinHandle<()>>) -> Result<(), DaemonError> {
    drain_sync_task_with_timeouts(task, SYNC_DRAIN_TIMEOUT, SYNC_ABORT_JOIN_TIMEOUT).await
}

fn spawn_local_sync(
    path: PathBuf,
    config: LocalSyncConfig,
    shutdown: watch::Receiver<bool>,
    degraded_modes: DegradedModes,
    artifact_hints: crate::sync::ArtifactHintState,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(Box::pin(crate::sync::run_reconnecting_local_event_sync(
        path,
        config,
        shutdown,
        degraded_modes,
        artifact_hints,
    )))
}

async fn drain_sync_task_with_timeouts(
    task: Option<tokio::task::JoinHandle<()>>,
    drain_timeout: Duration,
    abort_join_timeout: Duration,
) -> Result<(), DaemonError> {
    let Some(mut task) = task else {
        return Ok(());
    };
    match timeout(drain_timeout, &mut task).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(_)) => Err(DaemonError::SyncTaskFailed),
        Err(_) => {
            task.abort();
            let _ = timeout(abort_join_timeout, &mut task).await;
            Err(DaemonError::SyncDrainTimedOut)
        }
    }
}

async fn check_ready(address: SocketAddr, json: bool) -> Result<(), DaemonError> {
    let receipt = timeout(READINESS_PROBE_TIMEOUT, async {
        let mut stream = tokio::net::TcpStream::connect(address)
            .await
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        stream
            .write_all(b"GET /ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        let mut response = Vec::with_capacity(MAX_READINESS_RESPONSE_BYTES);
        stream
            .take(u64::try_from(MAX_READINESS_RESPONSE_BYTES + 1).expect("bounded limit fits u64"))
            .read_to_end(&mut response)
            .await
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        validate_readiness_response(&response)
    })
    .await
    .map_err(|_| DaemonError::ReadinessCheckFailed)??;
    write_readiness_receipt(&receipt, json)
}

fn validate_readiness_response(response: &[u8]) -> Result<ReadyProbeResponse, DaemonError> {
    if response.len() > MAX_READINESS_RESPONSE_BYTES {
        return Err(DaemonError::ReadinessCheckFailed);
    }
    let separator = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or(DaemonError::ReadinessCheckFailed)?;
    let (head, body_with_separator) = response.split_at(separator);
    let body = body_with_separator
        .get(4..)
        .ok_or(DaemonError::ReadinessCheckFailed)?;
    let head = std::str::from_utf8(head).map_err(|_| DaemonError::ReadinessCheckFailed)?;
    let mut lines = head.split("\r\n");
    let mut status = lines
        .next()
        .ok_or(DaemonError::ReadinessCheckFailed)?
        .split_ascii_whitespace();
    if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1"))
        || status.next() != Some("200")
        || status.next().is_none()
    {
        return Err(DaemonError::ReadinessCheckFailed);
    }

    let mut content_length = None;
    let mut json_content_type = false;
    for line in lines {
        let (name, value) = line
            .split_once(':')
            .ok_or(DaemonError::ReadinessCheckFailed)?;
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err(DaemonError::ReadinessCheckFailed);
            }
            content_length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| DaemonError::ReadinessCheckFailed)?,
            );
        } else if name.eq_ignore_ascii_case("content-type") {
            if json_content_type
                || !value
                    .split(';')
                    .next()
                    .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
            {
                return Err(DaemonError::ReadinessCheckFailed);
            }
            json_content_type = true;
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(DaemonError::ReadinessCheckFailed);
        }
    }
    if content_length != Some(body.len()) || !json_content_type {
        return Err(DaemonError::ReadinessCheckFailed);
    }

    let receipt: ReadyProbeResponse =
        serde_json::from_slice(body).map_err(|_| DaemonError::ReadinessCheckFailed)?;
    let coherent = match receipt.status.as_str() {
        "NORMAL" => receipt.ledger == "READY" && receipt.hub == "CONNECTED",
        "OFFLINE_READY" => receipt.ledger == "READY" && receipt.hub == "DISCONNECTED",
        "VERIFY_ONLY" | "ABSTAIN_PROTECTED" => {
            matches!(receipt.ledger.as_str(), "READY" | "CONSTRAINED")
                && matches!(
                    receipt.hub.as_str(),
                    "CONNECTED" | "DISCONNECTED" | "UNKNOWN"
                )
        }
        _ => false,
    };
    if receipt.schema_version != RECEIPT_SCHEMA_VERSION || !coherent {
        return Err(DaemonError::ReadinessCheckFailed);
    }
    Ok(receipt)
}

/// Writes one redacted failure receipt to stderr.
pub fn write_failure_receipt(error: DaemonError, json: bool) {
    let mut stderr = io::stderr().lock();
    if json {
        let _ = writeln!(
            stderr,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_failed\",\"code\":\"{}\"}}",
            error.code()
        );
    } else {
        let _ = writeln!(stderr, "event=engramd_failed code={}", error.code());
    }
}

#[derive(Clone, Debug)]
struct HealthState {
    degraded_modes: DegradedModes,
    sync_configured: bool,
    artifact_hints: crate::sync::ArtifactHintState,
}

fn health_router(state: HealthState) -> Router {
    Router::new()
        .route("/live", get(live))
        .route("/ready", get(ready))
        .route("/health", get(health))
        .route("/metrics", get(metrics))
        .route("/version", get(version))
        .with_state(state)
}

async fn live() -> Json<LiveResponse> {
    Json(LiveResponse {
        schema_version: RECEIPT_SCHEMA_VERSION,
        status: "LIVE",
    })
}

async fn ready(State(state): State<HealthState>) -> (StatusCode, Json<ReadyResponse>) {
    let snapshot = state.degraded_modes.snapshot();
    let response = ReadyResponse {
        schema_version: RECEIPT_SCHEMA_VERSION,
        status: snapshot.mode.code(),
        ledger: durable_component(&snapshot),
        hub: hub_component(&snapshot),
    };
    (
        if snapshot.ready {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        Json(response),
    )
}

async fn health(State(state): State<HealthState>) -> Json<HealthResponse> {
    let snapshot = state.degraded_modes.snapshot();
    let artifact_hints = state.artifact_hints.observation();
    Json(HealthResponse {
        schema_version: HEALTH_SCHEMA_VERSION,
        status: snapshot.mode.code(),
        degraded_mode: snapshot.mode.code(),
        transition_generation: snapshot.generation,
        reasons: snapshot
            .reasons
            .iter()
            .copied()
            .map(ReasonResponse::from)
            .collect(),
        operational_envelope: OperationalEnvelopeResponse {
            durable_capture: snapshot.envelope.durable_capture.code(),
            memory_reads: snapshot.envelope.memory_reads.code(),
            verification: snapshot.envelope.verification.code(),
            protected_actions: snapshot.envelope.protected_actions.code(),
        },
        components: ComponentStates {
            ledger: durable_component(&snapshot),
            event_outbox: durable_component(&snapshot),
            evidence_queue: durable_component(&snapshot),
            hub: hub_component(&snapshot),
            sync_client: if state.sync_configured {
                "CONFIGURED_LOCAL_ONLY"
            } else {
                "UNAVAILABLE"
            },
            query_cache: "NOT_REQUIRED",
            policy_runtime: snapshot.components.policy.code(),
            authority: snapshot.components.authority.code(),
            required_models: snapshot.components.required_models.code(),
            calibration: snapshot.components.calibration.code(),
            required_evidence: snapshot.components.required_evidence.code(),
            clock: snapshot.components.clock.code(),
            required_sensors: snapshot.components.required_sensors.code(),
            state_machine: snapshot.components.state_machine.code(),
            queue_pressure: "UNKNOWN",
            storage_pressure: "UNKNOWN",
        },
        artifact_update_hints: ArtifactHintHealthResponse {
            observed: artifact_hints.observed,
            generation: artifact_hints.generation,
            count: artifact_hints.count,
        },
        version: version_value(),
    })
}

async fn metrics(State(state): State<HealthState>) -> impl IntoResponse {
    let body = metrics_body(&state.degraded_modes.snapshot());
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
}

fn metrics_body(snapshot: &DegradedSnapshot) -> String {
    use std::fmt::Write as _;

    let mut metrics = String::new();
    let _ = writeln!(
        metrics,
        "# HELP engram_edge_ready Whether the declared local Edge capability is ready.\n\
# TYPE engram_edge_ready gauge\n\
engram_edge_ready {}",
        u8::from(snapshot.ready)
    );
    let queues_ready = matches!(
        snapshot.components.durable_memory,
        ComponentHealth::Healthy | ComponentHealth::Constrained
    );
    let _ = writeln!(
        metrics,
        "# HELP engram_edge_queues_ready Whether the durable event and Evidence queues are available.\n\
# TYPE engram_edge_queues_ready gauge\n\
engram_edge_queues_ready {}",
        u8::from(queues_ready)
    );
    let hub_connected = snapshot.components.hub_sync == ComponentHealth::Connected;
    let _ = writeln!(
        metrics,
        "# HELP engram_edge_hub_connected Whether the Edge has an authenticated Hub connection.\n\
# TYPE engram_edge_hub_connected gauge\n\
engram_edge_hub_connected {}",
        u8::from(hub_connected)
    );
    let _ = writeln!(
        metrics,
        "# HELP engram_edge_degraded_transitions_total Applied degraded-mode health transitions.\n\
# TYPE engram_edge_degraded_transitions_total counter\n\
engram_edge_degraded_transitions_total {}",
        snapshot.generation
    );
    metrics.push_str(
        "# HELP engram_edge_degraded_mode Current degraded mode as a one-hot gauge.\n\
# TYPE engram_edge_degraded_mode gauge\n",
    );
    for mode in DegradedMode::ALL {
        let _ = writeln!(
            metrics,
            "engram_edge_degraded_mode{{mode=\"{}\"}} {}",
            mode.code(),
            u8::from(snapshot.mode == mode)
        );
    }
    metrics.push_str(
        "# HELP engram_edge_degraded_reason Active stable degraded reasons.\n\
# TYPE engram_edge_degraded_reason gauge\n",
    );
    for reason in DegradedReason::ALL {
        let _ = writeln!(
            metrics,
            "engram_edge_degraded_reason{{reason=\"{}\"}} {}",
            reason.code(),
            u8::from(has_reason(snapshot, reason))
        );
    }
    metrics.push_str(
        "# HELP engram_edge_queue_pressure Current configured queue pressure class.\n\
# TYPE engram_edge_queue_pressure gauge\n\
engram_edge_queue_pressure{level=\"UNKNOWN\"} 1\n\
# HELP engram_edge_storage_pressure Current observed storage pressure class.\n\
# TYPE engram_edge_storage_pressure gauge\n\
engram_edge_storage_pressure{level=\"UNKNOWN\"} 1\n",
    );
    metrics
}

fn has_reason(snapshot: &DegradedSnapshot, reason: DegradedReason) -> bool {
    snapshot
        .reasons
        .iter()
        .any(|active| active.reason == reason)
}

fn hub_component(snapshot: &DegradedSnapshot) -> &'static str {
    match snapshot.components.hub_sync {
        ComponentHealth::Connected => "CONNECTED",
        ComponentHealth::Disconnected => "DISCONNECTED",
        ComponentHealth::Unknown => "UNKNOWN",
        ComponentHealth::InvariantViolation => "INVARIANT_VIOLATION",
        other => other.code(),
    }
}

fn durable_component(snapshot: &DegradedSnapshot) -> &'static str {
    match snapshot.components.durable_memory {
        ComponentHealth::Healthy => "READY",
        ComponentHealth::Constrained => "CONSTRAINED",
        ComponentHealth::Critical | ComponentHealth::Unavailable | ComponentHealth::Corrupt => {
            "CRITICAL"
        }
        ComponentHealth::Unknown => "UNKNOWN",
        ComponentHealth::InvariantViolation => "INVARIANT_VIOLATION",
        other => other.code(),
    }
}

async fn version() -> Json<serde_json::Value> {
    Json(version_value())
}

fn version_value() -> serde_json::Value {
    serde_json::from_str(&BuildInfo::current().to_json()).expect("engram-version emits valid JSON")
}

#[cfg(unix)]
fn shutdown_signal(
) -> Result<impl std::future::Future<Output = Result<(), DaemonError>>, DaemonError> {
    use tokio::signal::unix::{signal, SignalKind};

    let mut interrupt = signal(SignalKind::interrupt()).map_err(|_| DaemonError::SignalFailed)?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|_| DaemonError::SignalFailed)?;
    Ok(async move {
        let received = tokio::select! {
            received = interrupt.recv() => received,
            received = terminate.recv() => received,
        };
        received.ok_or(DaemonError::SignalFailed)
    })
}

#[cfg(not(unix))]
fn shutdown_signal(
) -> Result<impl std::future::Future<Output = Result<(), DaemonError>>, DaemonError> {
    Ok(async {
        tokio::signal::ctrl_c()
            .await
            .map_err(|_| DaemonError::SignalFailed)
    })
}

fn ensure_checkpoint_complete(
    checkpoint: WalCheckpointStatus,
) -> Result<WalCheckpointStatus, DaemonError> {
    if checkpoint.busy || checkpoint.checkpointed_frames < checkpoint.log_frames {
        Err(DaemonError::CheckpointBusy)
    } else {
        Ok(checkpoint)
    }
}

fn write_startup_receipt(
    health_bind: SocketAddr,
    adapter_bind: Option<SocketAddr>,
    snapshot: &DegradedSnapshot,
    json: bool,
) -> Result<(), DaemonError> {
    let mut stdout = io::stdout().lock();
    let state = snapshot.mode.code();
    let hub = hub_component(snapshot);
    let ledger = durable_component(snapshot);
    if let (true, Some(adapter_bind)) = (json, adapter_bind) {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_started\",\"state\":\"{state}\",\"hub\":\"{hub}\",\"ledger\":\"{ledger}\",\"health_bind\":\"{health_bind}\",\"adapter_grpc_bind\":\"{adapter_bind}\",\"adapter_admission\":\"LOCAL_DEVELOPMENT_ONLY\"}}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else if json {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_started\",\"state\":\"{state}\",\"hub\":\"{hub}\",\"ledger\":\"{ledger}\",\"health_bind\":\"{health_bind}\"}}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else if let Some(adapter_bind) = adapter_bind {
        writeln!(
            stdout,
            "event=engramd_started state={state} hub={hub} ledger={ledger} health_bind={health_bind} adapter_grpc_bind={adapter_bind} adapter_admission=LOCAL_DEVELOPMENT_ONLY"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else {
        writeln!(
            stdout,
            "event=engramd_started state={state} hub={hub} ledger={ledger} health_bind={health_bind}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    }
    stdout.flush().map_err(|_| DaemonError::OutputFailed)
}

fn write_shutdown_receipt(
    checkpoint: WalCheckpointStatus,
    drain: HealthDrain,
    json: bool,
) -> Result<(), DaemonError> {
    let mut stdout = io::stdout().lock();
    if json {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_stopped\",\"state\":\"STOPPED\",\"health_drain\":\"{}\",\"checkpoint\":{{\"mode\":\"PASSIVE\",\"busy\":false,\"log_frames\":{},\"checkpointed_frames\":{}}}}}",
            drain.as_str(),
            checkpoint.log_frames, checkpoint.checkpointed_frames
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else {
        writeln!(
            stdout,
            "event=engramd_stopped state=STOPPED health_drain={} checkpoint_mode=PASSIVE checkpoint_busy=false log_frames={} checkpointed_frames={}",
            drain.as_str(),
            checkpoint.log_frames, checkpoint.checkpointed_frames
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    }
    stdout.flush().map_err(|_| DaemonError::OutputFailed)
}

fn write_readiness_receipt(receipt: &ReadyProbeResponse, json: bool) -> Result<(), DaemonError> {
    let mut stdout = io::stdout().lock();
    let status = &receipt.status;
    let ledger = &receipt.ledger;
    let hub = &receipt.hub;
    if json {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_readiness_checked\",\"status\":\"{status}\",\"ledger\":\"{ledger}\",\"hub\":\"{hub}\"}}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else {
        writeln!(
            stdout,
            "event=engramd_readiness_checked status={status} ledger={ledger} hub={hub}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    }
    stdout.flush().map_err(|_| DaemonError::OutputFailed)
}

#[derive(Serialize)]
struct LiveResponse {
    schema_version: u8,
    status: &'static str,
}

#[derive(Serialize)]
struct ReadyResponse {
    schema_version: u8,
    status: &'static str,
    ledger: &'static str,
    hub: &'static str,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct ReadyProbeResponse {
    schema_version: u8,
    status: String,
    ledger: String,
    hub: String,
}

#[derive(Serialize)]
struct HealthResponse {
    schema_version: u8,
    status: &'static str,
    degraded_mode: &'static str,
    transition_generation: u64,
    reasons: Vec<ReasonResponse>,
    operational_envelope: OperationalEnvelopeResponse,
    components: ComponentStates,
    artifact_update_hints: ArtifactHintHealthResponse,
    version: serde_json::Value,
}

#[derive(Serialize)]
struct ArtifactHintHealthResponse {
    observed: bool,
    generation: u64,
    count: usize,
}

#[derive(Serialize)]
struct ReasonResponse {
    code: &'static str,
    minimum_mode: &'static str,
    recovery_condition: &'static str,
    operator_guidance: &'static str,
}

impl From<ActiveReason> for ReasonResponse {
    fn from(active: ActiveReason) -> Self {
        Self {
            code: active.reason.code(),
            minimum_mode: active.minimum_mode.code(),
            recovery_condition: active.reason.recovery_condition(),
            operator_guidance: active.reason.operator_guidance(),
        }
    }
}

#[derive(Serialize)]
struct OperationalEnvelopeResponse {
    durable_capture: &'static str,
    memory_reads: &'static str,
    verification: &'static str,
    protected_actions: &'static str,
}

#[derive(Clone, Copy)]
enum HealthDrain {
    Complete,
    TimedOut,
}

impl HealthDrain {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "COMPLETE",
            Self::TimedOut => "TIMED_OUT",
        }
    }
}

#[derive(Serialize)]
struct ComponentStates {
    ledger: &'static str,
    event_outbox: &'static str,
    evidence_queue: &'static str,
    hub: &'static str,
    sync_client: &'static str,
    query_cache: &'static str,
    policy_runtime: &'static str,
    authority: &'static str,
    required_models: &'static str,
    calibration: &'static str,
    required_evidence: &'static str,
    clock: &'static str,
    required_sensors: &'static str,
    state_machine: &'static str,
    queue_pressure: &'static str,
    storage_pressure: &'static str,
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Instant;

    use rusqlite::params;

    use super::*;

    static NEXT_QUEUE_TEMP: AtomicU64 = AtomicU64::new(0);

    struct QueueTempDir(PathBuf);

    impl QueueTempDir {
        fn new() -> Self {
            let unique = NEXT_QUEUE_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "engram-edge-scheduler-race-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir(&path).expect("unique temporary directory is created");
            Self(path)
        }

        fn ledger_path(&self) -> PathBuf {
            self.0.join("edge.sqlite")
        }
    }

    impl Drop for QueueTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn insert_scheduler_evidence(path: &Path) {
        let connection = Connection::open(path).expect("test database opens");
        connection
            .execute(
                "INSERT INTO edge_evidence_queue_items_v1 (
                     evidence_id, site_id, kind, local_locator, mime_type, sha256,
                     byte_size, created_at_seconds, created_at_nanos, encrypted,
                     key_reference, privacy_class, retention_class,
                     source_actor_id, scope
                 ) VALUES (
                     ?1, ?2, 1, 'captures/race.mcap', 'application/mcap', ?3,
                     '00000000000000000016', 1700000000, 123456789, 0, X'',
                     1, 2, ?4, 'LOCAL_DEVELOPMENT_ONLY'
                 )",
                params![
                    scheduler_uuid_v7(0x61),
                    scheduler_uuid_v7(0x62),
                    [0x63_u8; 32],
                    scheduler_uuid_v7(0x64),
                ],
            )
            .expect("valid local-development Evidence fixture inserts");
    }

    fn scheduler_uuid_v7(seed: u8) -> [u8; 16] {
        let mut value = [seed; 16];
        value[6] = 0x70 | (seed & 0x0f);
        value[8] = 0x80 | (seed & 0x3f);
        value
    }

    fn insert_scheduler_event(connection: &Connection) -> rusqlite::Result<usize> {
        connection.execute(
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
                 ?1, ?2, ?3, ?4, ?5, ?6, '00000000000000000001',
                 1, 0, 1, 0, 0, 1, 0, X'01', 0, 'engram.test.event',
                 '1.0.0', 'type.engram.test/Event', ?7, ?8, 1, 2, ?9, ?10,
                 'engram.schema-admission-receipt/1', ?11,
                 'engram.integrity-receipt/1', ?12, 'local-development-only',
                 ?13, '00000000000000000001'
             )",
            params![
                [0x71_u8; 16],
                [0x72_u8; 16],
                [0x73_u8; 16],
                [0x74_u8; 16],
                [0x75_u8; 16],
                [0x76_u8; 16],
                [0x77_u8; 16],
                [0x78_u8; 32],
                [0x79_u8; 2],
                [0x7A_u8; 161],
                [0x7B_u8; 125],
                [0x7C_u8; 42],
                [0x7D_u8; 32],
            ],
        )
    }

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn strict_config_accepts_only_absolute_ledger_and_loopback_listener() {
        assert!(Config::parse(args(&[
            "--ledger-path",
            "/var/lib/engram/edge.sqlite3",
            "--health-bind",
            "[::1]:8080",
            "--json",
        ]))
        .is_ok());
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "relative.sqlite3",
                "--health-bind",
                "127.0.0.1:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--health-bind",
                "192.0.2.1:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--health-bind",
                "localhost:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--ledger-path",
                "/var/lib/engram/other.sqlite3",
                "--health-bind",
                "127.0.0.1:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&["--unknown"])).err(),
            Some(DaemonError::InvalidConfig)
        );
    }

    #[test]
    fn local_sync_config_is_explicit_complete_and_loopback_only() {
        let complete = [
            "--ledger-path",
            "/var/lib/engram/edge.sqlite3",
            "--health-bind",
            "127.0.0.1:8080",
            "--hub-endpoint",
            "http://127.0.0.1:50051",
            "--sync-peer-id",
            "01989abc-0000-7000-8000-000000000001",
            "--sync-tenant-id",
            "01989abc-0000-7000-8000-000000000002",
            "--sync-site-id",
            "01989abc-0000-7000-8000-000000000003",
            "--sync-robot-id",
            "01989abc-0000-7000-8000-000000000004",
            "--sync-robot-boot-id",
            "01989abc-0000-7000-8000-000000000005",
        ];
        assert!(Config::parse(args(&complete)).is_ok());

        let incomplete = &complete[..complete.len() - 2];
        assert_eq!(
            Config::parse(args(incomplete)).err(),
            Some(DaemonError::InvalidConfig)
        );

        let mut insecure_boundary = complete;
        insecure_boundary[5] = "https://127.0.0.1:50051";
        assert_eq!(
            Config::parse(args(&insecure_boundary)).err(),
            Some(DaemonError::InvalidConfig)
        );

        let mut non_loopback = complete;
        non_loopback[5] = "http://192.0.2.1:50051";
        assert_eq!(
            Config::parse(args(&non_loopback)).err(),
            Some(DaemonError::InvalidConfig)
        );

        let mut non_v7_scope = complete;
        non_v7_scope[7] = "00000000-0000-4000-8000-000000000001";
        assert_eq!(
            Config::parse(args(&non_v7_scope)).err(),
            Some(DaemonError::InvalidConfig)
        );
    }

    #[test]
    fn optional_evidence_upload_configuration_is_all_or_none() {
        let complete = [
            "--ledger-path",
            "/var/lib/engram/edge.sqlite3",
            "--health-bind",
            "127.0.0.1:8080",
            "--hub-endpoint",
            "http://127.0.0.1:50051",
            "--sync-peer-id",
            "01989abc-0000-7000-8000-000000000001",
            "--sync-tenant-id",
            "01989abc-0000-7000-8000-000000000002",
            "--sync-site-id",
            "01989abc-0000-7000-8000-000000000003",
            "--sync-robot-id",
            "01989abc-0000-7000-8000-000000000004",
            "--sync-robot-boot-id",
            "01989abc-0000-7000-8000-000000000005",
            "--sync-evidence-root",
            "/var/lib/engram/evidence",
            "--sync-evidence-upload-capability",
            "0123456789abcdef0123456789abcdef",
            "--sync-evidence-upload-origin",
            "http://127.0.0.1:50052",
        ];
        assert!(Config::parse(args(&complete)).is_ok());

        assert_eq!(
            Config::parse(args(&complete[..complete.len() - 2])).err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&complete[..complete.len() - 4])).err(),
            Some(DaemonError::InvalidConfig)
        );
        assert!(Config::parse(args(&complete[..complete.len() - 6])).is_ok());
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--health-bind",
                "127.0.0.1:8080",
                "--sync-evidence-root",
                "/var/lib/engram/evidence",
                "--sync-evidence-upload-capability",
                "0123456789abcdef0123456789abcdef",
                "--sync-evidence-upload-origin",
                "http://127.0.0.1:50052",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
    }

    #[test]
    fn workload_mtls_sync_config_requires_the_complete_reloadable_file_set() {
        let complete = [
            "--ledger-path",
            "/var/lib/engram/edge.sqlite3",
            "--health-bind",
            "127.0.0.1:8080",
            "--hub-endpoint",
            "https://hub.engram.internal:443",
            "--sync-peer-id",
            "01989abc-0000-7000-8000-000000000001",
            "--sync-tenant-id",
            "01989abc-0000-7000-8000-000000000002",
            "--sync-site-id",
            "01989abc-0000-7000-8000-000000000003",
            "--sync-robot-id",
            "01989abc-0000-7000-8000-000000000004",
            "--sync-robot-boot-id",
            "01989abc-0000-7000-8000-000000000005",
            "--sync-certificate",
            "/run/engram/svid.pem",
            "--sync-private-key",
            "/run/engram/svid-key.pem",
            "--sync-ca-certificate",
            "/run/engram/bundle.pem",
            "--sync-server-name",
            "hub.engram.internal",
        ];
        assert!(Config::parse(args(&complete)).is_ok());

        let incomplete = &complete[..complete.len() - 2];
        assert_eq!(
            Config::parse(args(incomplete)).err(),
            Some(DaemonError::InvalidConfig)
        );
    }

    #[test]
    fn local_adapter_ingress_requires_an_explicit_complete_loopback_scope() {
        let complete = [
            "--ledger-path",
            "/var/lib/engram/edge.sqlite3",
            "--health-bind",
            "127.0.0.1:8080",
            "--adapter-grpc-bind",
            "127.0.0.1:50052",
            "--adapter-tenant-id",
            "01989abc-0000-7000-8000-000000000002",
            "--adapter-site-id",
            "01989abc-0000-7000-8000-000000000003",
            "--adapter-principal-id",
            "01989abc-0000-7000-8000-000000000004",
            "--adapter-robot-id",
            "01989abc-0000-7000-8000-000000000005",
            "--adapter-purpose",
            "robot-observation",
            "--adapter-local-candidate",
        ];
        assert!(Config::parse(args(&complete)).is_ok());

        let incomplete = &complete[..complete.len() - 2];
        assert_eq!(
            Config::parse(args(incomplete)).err(),
            Some(DaemonError::InvalidConfig)
        );

        let mut non_loopback = complete;
        non_loopback[5] = "192.0.2.1:50052";
        assert_eq!(
            Config::parse(args(&non_loopback)).err(),
            Some(DaemonError::InvalidConfig)
        );

        let mut non_v7_scope = complete;
        non_v7_scope[7] = "00000000-0000-4000-8000-000000000002";
        assert_eq!(
            Config::parse(args(&non_v7_scope)).err(),
            Some(DaemonError::InvalidConfig)
        );
    }

    #[tokio::test]
    async fn configured_local_sync_is_visible_without_claiming_hub_connectivity() {
        let degraded_modes = capture_only_degraded_modes().expect("valid capture-only reducer");
        let artifact_hints = crate::sync::ArtifactHintState::default();
        let Json(configured) = health(State(HealthState {
            degraded_modes: degraded_modes.clone(),
            sync_configured: true,
            artifact_hints: artifact_hints.clone(),
        }))
        .await;
        assert_eq!(configured.status, "OFFLINE_READY");
        assert_eq!(configured.components.hub, "DISCONNECTED");
        assert_eq!(configured.components.sync_client, "CONFIGURED_LOCAL_ONLY");
        assert!(!configured.artifact_update_hints.observed);
        assert_eq!(configured.artifact_update_hints.generation, 0);
        assert_eq!(configured.artifact_update_hints.count, 0);

        artifact_hints.observe(&[engram_core::proto::ArtifactVersion {
            name: "model/private-name".to_owned(),
            version: "private-version".to_owned(),
            content_hash: vec![0x51; 32],
        }]);
        let Json(observed) = health(State(HealthState {
            degraded_modes: degraded_modes.clone(),
            sync_configured: true,
            artifact_hints: artifact_hints.clone(),
        }))
        .await;
        assert!(observed.artifact_update_hints.observed);
        assert_eq!(observed.artifact_update_hints.generation, 1);
        assert_eq!(observed.artifact_update_hints.count, 1);
        let wire = serde_json::to_string(&observed).expect("health response serializes");
        assert!(!wire.contains("private-name"));
        assert!(!wire.contains("private-version"));
        assert!(!wire.contains("content_hash"));

        let Json(default) = health(State(HealthState {
            degraded_modes,
            sync_configured: false,
            artifact_hints: crate::sync::ArtifactHintState::default(),
        }))
        .await;
        assert_eq!(default.components.sync_client, "UNAVAILABLE");
    }

    #[tokio::test]
    async fn fault_matrix_keeps_ready_health_and_metrics_on_one_snapshot() {
        use crate::degraded::{
            AuthorityHealth, CalibrationHealth, ClockHealth, ConfigurableInput, PolicyHealth,
            RequiredEvidenceHealth, RequiredModelHealth, RequiredSensorHealth,
        };

        fn fact<T>(revision: u64, state: T) -> HealthFact<T> {
            HealthFact {
                revision: NonZeroU64::new(revision).expect("test revision is non-zero"),
                state,
            }
        }

        let modes = DegradedModes::start(DegradedConfig::protected_actions(
            [
                ConfigurableInput::RequiredModels,
                ConfigurableInput::Calibration,
                ConfigurableInput::RequiredEvidence,
                ConfigurableInput::RequiredSensors,
            ],
            [
                ConfigurableInput::RequiredEvidence,
                ConfigurableInput::RequiredSensors,
            ],
        ))
        .expect("valid protected config");
        for update in [
            HealthUpdate::HubSync(fact(1, HubSyncHealth::AuthenticatedReachable)),
            HealthUpdate::DurableMemory(fact(1, DurableMemoryHealth::Healthy)),
            HealthUpdate::Policy(fact(1, PolicyHealth::Current)),
            HealthUpdate::Authority(fact(1, AuthorityHealth::Current)),
            HealthUpdate::RequiredModels(fact(1, RequiredModelHealth::Current)),
            HealthUpdate::Calibration(fact(1, CalibrationHealth::Current)),
            HealthUpdate::RequiredEvidence(fact(1, RequiredEvidenceHealth::Current)),
            HealthUpdate::Clock(fact(1, ClockHealth::WithinBounds)),
            HealthUpdate::RequiredSensors(fact(1, RequiredSensorHealth::Current)),
            HealthUpdate::StateMachine(fact(1, StateMachineHealth::Healthy)),
        ] {
            let _ = modes.update(update);
        }
        let state = HealthState {
            degraded_modes: modes.clone(),
            sync_configured: true,
            artifact_hints: crate::sync::ArtifactHintState::default(),
        };

        let Json(normal) = health(State(state.clone())).await;
        assert_eq!(normal.status, "NORMAL");
        assert!(normal.reasons.is_empty());

        let _ = modes.update(HealthUpdate::HubSync(fact(2, HubSyncHealth::Disconnected)));
        assert_eq!(health(State(state.clone())).await.0.status, "OFFLINE_READY");

        let _ = modes.update(HealthUpdate::HubSync(fact(
            3,
            HubSyncHealth::AuthenticatedReachable,
        )));
        let _ = modes.update(HealthUpdate::DurableMemory(fact(
            2,
            DurableMemoryHealth::Constrained,
        )));
        assert_eq!(health(State(state.clone())).await.0.status, "VERIFY_ONLY");

        let _ = modes.update(HealthUpdate::DurableMemory(fact(
            3,
            DurableMemoryHealth::Healthy,
        )));
        let _ = modes.update(HealthUpdate::Policy(fact(2, PolicyHealth::Stale)));
        let Json(abstain) = health(State(state.clone())).await;
        assert_eq!(abstain.status, "ABSTAIN_PROTECTED");
        assert_eq!(abstain.components.policy_runtime, "STALE");
        assert_eq!(abstain.reasons[0].code, "POLICY_STALE");
        assert_eq!(abstain.reasons[0].minimum_mode, "ABSTAIN_PROTECTED");

        let _ = modes.update(HealthUpdate::Policy(fact(3, PolicyHealth::Current)));
        let _ = modes.update(HealthUpdate::DurableMemory(fact(
            4,
            DurableMemoryHealth::Critical,
        )));
        let (status, Json(not_ready)) = ready(State(state.clone())).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(not_ready.status, "SAFE_STOP_MEMORY");
        assert_eq!(not_ready.ledger, "CRITICAL");

        let snapshot = modes.snapshot();
        let metrics = metrics_body(&snapshot);
        assert_eq!(
            metrics.matches("engram_edge_degraded_mode{mode=").count(),
            5
        );
        assert_eq!(
            metrics
                .matches("engram_edge_degraded_reason{reason=")
                .count(),
            13
        );
        assert!(metrics.contains("engram_edge_degraded_mode{mode=\"SAFE_STOP_MEMORY\"} 1"));
        assert!(metrics.contains("engram_edge_degraded_reason{reason=\"STORAGE_CRITICAL\"} 1"));

        let _ = modes.update(HealthUpdate::DurableMemory(fact(
            5,
            DurableMemoryHealth::Healthy,
        )));
        let (status, Json(recovered)) = ready(State(state)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(recovered.status, "NORMAL");
    }

    #[test]
    fn canonical_write_fence_linearizes_safe_stop_before_publication() {
        let degraded_modes = capture_only_degraded_modes().expect("valid capture-only reducer");
        let gate = Arc::new(DegradedCanonicalWriteGate {
            degraded_modes: degraded_modes.clone(),
        });
        let (entered_send, entered_receive) = mpsc::channel();
        let (release_send, release_receive) = mpsc::channel();
        let write_gate = Arc::clone(&gate);
        let writer = thread::spawn(move || {
            write_gate.run(Box::new(move || {
                entered_send
                    .send(())
                    .expect("test observes write admission");
                release_receive
                    .recv()
                    .expect("test releases admitted write");
                Ok(engram_append::AppendReply {
                    results: Vec::new(),
                    highest_durable_source_sequence: None,
                    update_hints: Vec::new(),
                    server_time: None,
                })
            }))
        });
        entered_receive
            .recv()
            .expect("canonical operation holds the shared fence");

        let health_modes = degraded_modes.clone();
        let (health_send, health_receive) = mpsc::channel();
        let health_updater = thread::spawn(move || {
            health_send
                .send(health_modes.update(HealthUpdate::HubSync(HealthFact {
                    revision: NonZeroU64::new(2).expect("non-zero revision"),
                    state: HubSyncHealth::AuthenticatedReachable,
                })))
                .expect("test observes ordinary health transition");
        });
        let health_transition = health_receive
            .recv_timeout(Duration::from_millis(250))
            .expect("ordinary health update does not wait for persistence");
        health_updater
            .join()
            .expect("health update thread does not panic");
        assert_eq!(health_transition.current.mode, DegradedMode::Normal);

        let update_modes = degraded_modes.clone();
        let (update_started_send, update_started_receive) = mpsc::channel();
        let (transition_send, transition_receive) = mpsc::channel();
        let updater = thread::spawn(move || {
            update_started_send
                .send(())
                .expect("test observes update attempt");
            let transition = update_modes.update(HealthUpdate::DurableMemory(HealthFact {
                revision: NonZeroU64::new(2).expect("non-zero revision"),
                state: DurableMemoryHealth::Critical,
            }));
            transition_send
                .send(transition)
                .expect("test observes published transition");
        });
        update_started_receive
            .recv()
            .expect("restrictive update reached the fence");
        assert!(transition_receive
            .recv_timeout(Duration::from_millis(25))
            .is_err());
        assert_eq!(degraded_modes.snapshot().mode, DegradedMode::Normal);
        release_send.send(()).expect("admitted write may finish");
        writer
            .join()
            .expect("writer thread does not panic")
            .expect("pre-transition write completes");
        updater.join().expect("transition thread does not panic");
        let transition = transition_receive
            .recv()
            .expect("safe-stop publishes after the writer exits");
        assert_eq!(transition.current.mode, DegradedMode::SafeStopMemory);

        let rejected = gate.run(Box::new(|| panic!("rejected operation must not run")));
        assert_eq!(
            rejected.expect_err("safe stop rejects the append"),
            AppendError::SinkUnavailable
        );
    }

    #[test]
    fn full_event_adapter_rejects_metadata_only_capture_posture() {
        let degraded_modes = capture_only_degraded_modes().expect("valid capture-only reducer");
        let gate = DegradedCanonicalWriteGate {
            degraded_modes: degraded_modes.clone(),
        };
        let transition = degraded_modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: NonZeroU64::new(2).expect("non-zero revision"),
            state: DurableMemoryHealth::Constrained,
        }));
        assert_eq!(transition.current.mode, DegradedMode::VerifyOnly);
        assert_eq!(
            gate.run(Box::new(|| panic!("full Event operation must not run")))
                .expect_err("metadata-only posture rejects the full Event adapter"),
            AppendError::SinkUnavailable
        );
    }

    #[test]
    fn memory_read_fence_linearizes_safe_stop_before_publication() {
        let degraded_modes = capture_only_degraded_modes().expect("valid capture-only reducer");
        let constrained = degraded_modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: NonZeroU64::new(2).expect("non-zero revision"),
            state: DurableMemoryHealth::Constrained,
        }));
        assert_eq!(constrained.current.mode, DegradedMode::VerifyOnly);

        let (entered_send, entered_receive) = mpsc::channel();
        let (release_send, release_receive) = mpsc::channel();
        let read_modes = degraded_modes.clone();
        let reader = thread::spawn(move || {
            read_modes.with_memory_read_admission(move || {
                entered_send.send(()).expect("test observes read admission");
                release_receive.recv().expect("test releases memory read");
            })
        });
        entered_receive
            .recv()
            .expect("memory read holds the shared fence");

        let update_modes = degraded_modes.clone();
        let (update_started_send, update_started_receive) = mpsc::channel();
        let (transition_send, transition_receive) = mpsc::channel();
        let updater = thread::spawn(move || {
            update_started_send
                .send(())
                .expect("test observes update attempt");
            transition_send
                .send(update_modes.update(HealthUpdate::StateMachine(HealthFact {
                    revision: NonZeroU64::new(2).expect("non-zero revision"),
                    state: StateMachineHealth::InvariantViolation,
                })))
                .expect("test observes published transition");
        });
        update_started_receive
            .recv()
            .expect("safe-stop update reached the fence");
        assert!(transition_receive
            .recv_timeout(Duration::from_millis(25))
            .is_err());
        assert_eq!(degraded_modes.snapshot().mode, DegradedMode::VerifyOnly);
        release_send.send(()).expect("admitted read may finish");
        assert_eq!(
            reader.join().expect("reader thread does not panic"),
            Some(())
        );
        updater.join().expect("transition thread does not panic");
        assert_eq!(
            transition_receive
                .recv()
                .expect("safe-stop publishes after the reader exits")
                .current
                .mode,
            DegradedMode::SafeStopMemory
        );
        assert_eq!(
            degraded_modes.with_memory_read_admission(|| panic!("rejected read must not run")),
            None
        );
    }

    #[test]
    fn integrity_latches_clear_positive_component_metrics() {
        let modes = capture_only_degraded_modes().expect("valid capture-only reducer");
        let _ = modes.update(HealthUpdate::HubSync(HealthFact {
            revision: NonZeroU64::new(2).expect("non-zero revision"),
            state: HubSyncHealth::AuthenticatedReachable,
        }));
        let _ = modes.update(HealthUpdate::HubSync(HealthFact {
            revision: NonZeroU64::new(2).expect("non-zero revision"),
            state: HubSyncHealth::Disconnected,
        }));
        let _ = modes.update(HealthUpdate::DurableMemory(HealthFact {
            revision: NonZeroU64::MIN,
            state: DurableMemoryHealth::Critical,
        }));

        let snapshot = modes.snapshot();
        assert_eq!(
            snapshot.components.hub_sync,
            ComponentHealth::InvariantViolation
        );
        assert_eq!(
            snapshot.components.durable_memory,
            ComponentHealth::InvariantViolation
        );
        let metrics = metrics_body(&snapshot);
        assert!(metrics.contains("engram_edge_hub_connected 0\n"));
        assert!(metrics.contains("engram_edge_queues_ready 0\n"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn configured_sync_shutdown_remains_bounded_while_sqlite_is_busy() {
        let temporary = QueueTempDir::new();
        let path = temporary.ledger_path();
        drop(EdgeLedger::open(&path).expect("shared ledger migration succeeds"));
        let blocker = Connection::open(&path).expect("blocking connection opens");
        blocker
            .execute_batch("BEGIN IMMEDIATE")
            .expect("blocking write transaction begins");
        let (entered_tx, entered_rx) = mpsc::sync_channel(0);
        let task_path = path.clone();
        let task = tokio::spawn(async move {
            let connection = Connection::open(task_path).expect("sync connection opens");
            connection
                .busy_timeout(Duration::from_millis(250))
                .expect("bounded sync busy timeout configures");
            entered_tx
                .send(())
                .expect("test observes sync storage entry");
            let _ = connection.execute_batch("BEGIN IMMEDIATE");
        });
        entered_rx
            .recv()
            .expect("sync task reaches the busy SQLite boundary");

        let started = Instant::now();
        assert_eq!(
            drain_sync_task_with_timeouts(
                Some(task),
                Duration::from_millis(10),
                Duration::from_millis(10),
            )
            .await,
            Err(DaemonError::SyncDrainTimedOut)
        );
        assert!(
            started.elapsed() < Duration::from_millis(150),
            "post-abort join must retain an outer deadline"
        );
        blocker
            .execute_batch("ROLLBACK")
            .expect("blocking write transaction releases");
    }

    #[test]
    fn incomplete_checkpoint_fails_closed() {
        assert_eq!(
            ensure_checkpoint_complete(WalCheckpointStatus {
                busy: true,
                log_frames: 2,
                checkpointed_frames: 1,
            }),
            Err(DaemonError::CheckpointBusy)
        );
        assert_eq!(
            ensure_checkpoint_complete(WalCheckpointStatus {
                busy: false,
                log_frames: 2,
                checkpointed_frames: 1,
            }),
            Err(DaemonError::CheckpointBusy)
        );
        assert_eq!(DaemonError::CheckpointBusy.code(), "CHECKPOINT_BUSY");
    }

    #[test]
    fn readiness_response_requires_one_complete_exact_json_document() {
        let valid = b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 83\r\n\r\n{\"schema_version\":1,\"status\":\"OFFLINE_READY\",\"ledger\":\"READY\",\"hub\":\"DISCONNECTED\"}";
        assert_eq!(
            validate_readiness_response(valid)
                .expect("offline receipt is valid")
                .status,
            "OFFLINE_READY"
        );

        let verify_body = r#"{"schema_version":1,"status":"VERIFY_ONLY","ledger":"CONSTRAINED","hub":"CONNECTED"}"#;
        let verify = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{verify_body}",
            verify_body.len()
        );
        assert_eq!(
            validate_readiness_response(verify.as_bytes())
                .expect("verify-only receipt is ready")
                .status,
            "VERIFY_ONLY"
        );

        let safe_stop_body = r#"{"schema_version":1,"status":"SAFE_STOP_MEMORY","ledger":"CRITICAL","hub":"DISCONNECTED"}"#;
        let safe_stop = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{safe_stop_body}",
            safe_stop_body.len()
        );
        assert_eq!(
            validate_readiness_response(safe_stop.as_bytes()),
            Err(DaemonError::ReadinessCheckFailed)
        );

        let extra_field = b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 99\r\n\r\n{\"schema_version\":1,\"status\":\"OFFLINE_READY\",\"ledger\":\"READY\",\"hub\":\"DISCONNECTED\",\"admin\":\"READY\"}";
        assert_eq!(
            validate_readiness_response(extra_field),
            Err(DaemonError::ReadinessCheckFailed)
        );
        assert_eq!(
            validate_readiness_response(&vec![b'x'; MAX_READINESS_RESPONSE_BYTES + 1]),
            Err(DaemonError::ReadinessCheckFailed)
        );
    }

    #[test]
    fn scheduler_arbitration_blocks_event_commit_between_lane_reads() {
        let temporary = QueueTempDir::new();
        let path = temporary.ledger_path();
        drop(EdgeLedger::open(&path).expect("shared ledger migration succeeds"));
        insert_scheduler_evidence(&path);
        let mut queues = EdgeUploadQueues::open(&path).expect("shared queues open");

        let (event_read_tx, event_read_rx) = mpsc::sync_channel(0);
        let (release_selection_tx, release_selection_rx) = mpsc::sync_channel(0);
        let selector = thread::spawn(move || {
            let selected = queues.next_upload_after_event_read(8, 1_024, || {
                event_read_tx
                    .send(())
                    .expect("test observes the empty event read");
                release_selection_rx
                    .recv()
                    .expect("test releases scheduler arbitration");
            });
            (queues, selected)
        });
        event_read_rx
            .recv()
            .expect("empty event lane is observed before writer starts");

        let writer_path = path.clone();
        let (blocked_tx, blocked_rx) = mpsc::sync_channel(0);
        let (retry_tx, retry_rx) = mpsc::sync_channel(0);
        let writer = thread::spawn(move || {
            let connection = Connection::open(writer_path).expect("writer database opens");
            connection
                .busy_timeout(Duration::ZERO)
                .expect("zero-timeout probe configures");
            let first_error = insert_scheduler_event(&connection)
                .expect_err("scheduler arbitration blocks the event commit");
            blocked_tx
                .send(first_error.sqlite_error_code())
                .expect("writer reports the blocked commit");
            retry_rx.recv().expect("test releases writer retry");
            connection
                .busy_timeout(SCHEDULER_BUSY_TIMEOUT)
                .expect("bounded writer timeout configures");
            insert_scheduler_event(&connection).expect("event commits after arbitration releases");
        });
        assert!(matches!(
            blocked_rx.recv().expect("blocked writer reports"),
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
        ));

        release_selection_tx
            .send(())
            .expect("selection may commit its arbitration");
        let (mut queues, selected) = selector.join().expect("selector thread joins");
        assert!(matches!(
            selected.expect("arbitrated selection succeeds"),
            ScheduledUpload::Evidence(_)
        ));

        retry_tx.send(()).expect("writer may retry");
        writer.join().expect("writer thread joins");
        match queues
            .next_upload(8, 1_024)
            .expect("next arbitration observes committed event")
        {
            ScheduledUpload::Events(events) => {
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].event_id, [0x71; 16]);
            }
            other => panic!("expected Event after writer commit, got {other:?}"),
        }
    }
}
