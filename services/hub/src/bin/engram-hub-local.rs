#![forbid(unsafe_code)]

//! Explicitly local-development-only M1-006 gRPC and HTTP listener.
//!
//! Evidence HTTP may use either the local manifest/root variables or the
//! complete `ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_*` Draft variable set, never
//! both. The shared evidence capability gates browser reads; the presigned URL
//! remains an in-memory transport capability and is never logged.

use std::io::Read as _;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use chrono::Duration as ChronoDuration;
use engram_core::event::{
    action_outcome_schema_registration, evidence_object_schema_registration,
    robot_observation_schema_registration, EventSchemaRegistration,
};
use engram_core::homewalk_admission::source_schema_registrations;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{AppendEvents, TrustedEventScope};
use engram_hub::evidence::{
    load_local_site_mcap_catalog, load_presigned_site_mcap_catalog, PresignedGetSource,
    PresignedReadCapability,
};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::CompositeEngramMemoryService;
use engram_hub::homewalk::admission::{HomewalkAdmissionStore, LocalHomewalkContext};
use engram_hub::homewalk::startup::LocalReceivingStartup;
use engram_hub::http::events::router as http_router;
use engram_hub::http::evidence::router as evidence_http_router;
use engram_hub::http::evidence_upload::router as evidence_upload_http_router;
use engram_hub::site_append::SiteEventBatchSink;
use engram_hub::sync::postgres::LocalSyncScope;
use engram_hub::sync::service::{
    LocalBackpressureProfile, LocalEvidenceSyncProfile, LocalSyncHandler,
};
use engram_hub::sync::state::TrustedSyncScope;
use engram_hub::sync::workload_identity::AuthenticatedSyncHandler;
use engram_identity::{
    read_bounded_pem_file, validate_certificate_pem_lifetime, CertificateWorkloadAuthorizer,
    RobotWorkloadScope, WorkloadRegistration, WorkloadRevocations,
};
use engram_mcap_adapter::IndexLimits;
use rustls::pki_types::{pem::PemObject, CertificateDer};
use rustls::RootCertStore;
use sha2::{Digest as _, Sha256};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, Semaphore};
use tokio_postgres::config::Host;
use tokio_postgres::Config as PostgresConfig;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::{Certificate, Identity, Server, ServerTlsConfig};
use uuid::Uuid;

const DATABASE_URL: &str = "ENGRAM_HUB_LOCAL_DATABASE_URL";
const SOURCE_POLICY_FILE: &str = "ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE";
const SOURCE_POLICY_SHA256: &str = "ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256";
const HOMEWALK_PROFILE_FILE: &str = "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_FILE";
const HOMEWALK_PROFILE_SHA256: &str = "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256";
const HOMEWALK_RECEIVING_FILE: &str = "ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_FILE";
const HOMEWALK_RECEIVING_SHA256: &str = "ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_SHA256";
const NATIVE_IDENTITY_WRITER_FILE: &str = "ENGRAM_HUB_LOCAL_NATIVE_IDENTITY_WRITER_FILE";
const NATIVE_IDENTITY_WRITER_SHA256: &str = "ENGRAM_HUB_LOCAL_NATIVE_IDENTITY_WRITER_SHA256";
const MAX_SOURCE_POLICY_BYTES: u64 = 1_048_576;
const GRPC_BIND: &str = "ENGRAM_HUB_LOCAL_GRPC_BIND";
const HTTP_BIND: &str = "ENGRAM_HUB_LOCAL_HTTP_BIND";
const EVIDENCE_MANIFEST: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST";
const EVIDENCE_ROOT: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_ROOT";
const EVIDENCE_CAPABILITY: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY";
const EVIDENCE_UPLOAD_ROOT: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_UPLOAD_ROOT";
const EVIDENCE_UPLOAD_CAPABILITY: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_UPLOAD_CAPABILITY";
const PRESIGNED_EVIDENCE_MANIFEST: &str = "ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_MANIFEST";
const PRESIGNED_EVIDENCE_URL: &str = "ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_URL";
const PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS: &str =
    "ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS";
const PRESIGNED_EVIDENCE_CA_CERTIFICATE: &str =
    "ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_CA_CERTIFICATE";
const PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS: &str =
    "ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS";
const TENANT_ID: &str = "ENGRAM_HUB_LOCAL_TENANT_ID";
const SITE_ID: &str = "ENGRAM_HUB_LOCAL_SITE_ID";
const PRINCIPAL_ID: &str = "ENGRAM_HUB_LOCAL_PRINCIPAL_ID";
const ROBOT_ID: &str = "ENGRAM_HUB_LOCAL_ROBOT_ID";
const ROBOT_BOOT_ID: &str = "ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID";
const PURPOSE: &str = "ENGRAM_HUB_LOCAL_PURPOSE";
const TLS_CERTIFICATE: &str = "ENGRAM_HUB_LOCAL_TLS_CERTIFICATE";
const TLS_PRIVATE_KEY: &str = "ENGRAM_HUB_LOCAL_TLS_PRIVATE_KEY";
const TLS_CLIENT_CA: &str = "ENGRAM_HUB_LOCAL_TLS_CLIENT_CA";
const ROBOT_SPIFFE_ID: &str = "ENGRAM_HUB_LOCAL_ROBOT_SPIFFE_ID";
const MAX_CERTIFICATE_LIFETIME_SECONDS: &str = "ENGRAM_HUB_LOCAL_MAX_CERTIFICATE_LIFETIME_SECONDS";
const REVOKED_SPIFFE_IDS: &str = "ENGRAM_HUB_LOCAL_REVOKED_SPIFFE_IDS";
const BACKPRESSURE_MODE: &str = "ENGRAM_HUB_LOCAL_BACKPRESSURE_MODE";
const BACKPRESSURE_MAXIMUM_EVENTS: &str = "ENGRAM_HUB_LOCAL_BACKPRESSURE_MAXIMUM_EVENTS";
const BACKPRESSURE_LIFETIME_MILLISECONDS: &str =
    "ENGRAM_HUB_LOCAL_BACKPRESSURE_LIFETIME_MILLISECONDS";
const BACKPRESSURE_SAFE_REASON: &str = "ENGRAM_HUB_LOCAL_BACKPRESSURE_SAFE_REASON";
const CREDENTIAL_READ_TIMEOUT: Duration = Duration::from_secs(2);
const MAXIMUM_OUTSTANDING_CREDENTIAL_READS: usize = 3;
static CREDENTIAL_READ_PERMITS: Semaphore =
    Semaphore::const_new(MAXIMUM_OUTSTANDING_CREDENTIAL_READS);
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m3-009-adapter-source-profile.json"
));

struct Config {
    database_url: String,
    source_policy_file: Option<SourcePolicyFile>,
    homewalk_profile: Option<SourcePolicyFile>,
    homewalk_receiving: Option<SourcePolicyFile>,
    native_identity_writer: Option<SourcePolicyFile>,
    grpc_bind: SocketAddr,
    http_bind: SocketAddr,
    scope: TrustedEventScope,
    sync_scope: LocalSyncScope,
    workload_tls: Option<HubWorkloadTlsConfig>,
    evidence: Option<EvidenceConfig>,
    evidence_upload: Option<EvidenceUploadConfig>,
    backpressure: Option<LocalBackpressureProfile>,
}

struct SourcePolicyFile {
    path: PathBuf,
    sha256: [u8; 32],
}

/// One optional and mutually exclusive local-development evidence mode.
enum EvidenceConfig {
    Local(LocalEvidenceConfig),
    DraftPresigned(DraftPresignedEvidenceConfig),
}

struct LocalEvidenceConfig {
    manifest_path: PathBuf,
    evidence_root: PathBuf,
    capability: String,
}

struct EvidenceUploadConfig {
    root: PathBuf,
    capability: String,
}

struct DraftPresignedEvidenceConfig {
    manifest_path: PathBuf,
    read_capability: PresignedReadCapability,
    ca_certificate_path: PathBuf,
    request_timeout: Duration,
    capability: String,
}

struct HubWorkloadTlsConfig {
    certificate_path: PathBuf,
    private_key_path: PathBuf,
    client_ca_path: PathBuf,
    robot_spiffe_id: String,
    maximum_certificate_lifetime: Duration,
    revoked_spiffe_ids: Vec<String>,
}

impl Config {
    fn from_environment() -> Result<Self, String> {
        let mut policy = std::collections::HashMap::new();
        for name in [
            SOURCE_POLICY_FILE,
            SOURCE_POLICY_SHA256,
            HOMEWALK_PROFILE_FILE,
            HOMEWALK_PROFILE_SHA256,
            HOMEWALK_RECEIVING_FILE,
            HOMEWALK_RECEIVING_SHA256,
            NATIVE_IDENTITY_WRITER_FILE,
            NATIVE_IDENTITY_WRITER_SHA256,
        ] {
            let value = std::env::var_os(name)
                .map(std::ffi::OsString::into_string)
                .transpose()
                .map_err(|_| "source-policy configuration must be UTF-8".to_owned())?;
            policy.insert(name, value);
        }
        let args: Vec<_> = std::env::args().skip(1).collect();
        let (bind, dev) = match args.as_slice() {
            [] => (None, false),
            [flag] if flag == "--dev-insecure-loopback" => (None, true),
            [flag, addr] if flag == "--bind" => (Some(addr), false),
            [flag, addr, dev] if flag == "--bind" && dev == "--dev-insecure-loopback" => {
                (Some(addr), true)
            }
            _ => {
                return Err(
                    "usage: engram hub [--bind <grpc-address>] [--dev-insecure-loopback]".into(),
                )
            }
        };
        let mut config = Self::from_reader(|name| match policy.get(name) {
            Some(value) => value.clone(),
            None if bind.is_some() && name == GRPC_BIND => Some("127.0.0.1:0".into()),
            None => std::env::var(name).ok(),
        })?;
        if let Some(bind) = bind {
            let addr: SocketAddr = bind
                .parse()
                .map_err(|_| "--bind requires a literal socket address")?;
            if !addr.ip().is_loopback() && (dev || config.workload_tls.is_none()) {
                return Err(
                    "non-loopback gRPC requires complete workload mTLS configuration".into(),
                );
            }
            config.grpc_bind = addr;
        }
        Ok(config)
    }

    fn from_reader(mut read: impl FnMut(&str) -> Option<String>) -> Result<Self, String> {
        let database_url = required(&mut read, DATABASE_URL)?;
        validate_local_database_url(&database_url)?;
        let source_policy_file = source_policy_file(&mut read)?;
        let homewalk_profile = homewalk_profile_file(&mut read)?;
        let homewalk_receiving = receiving_profile_file(&mut read)?;
        let native_identity_writer = identity_writer_profile_file(&mut read)?;
        if native_identity_writer.is_some() && homewalk_receiving.is_none() {
            return Err("Native identity writer requires explicit Homewalk receiving".to_owned());
        }
        if homewalk_receiving.is_some() && homewalk_profile.is_none() {
            return Err(
                "Homewalk receiving requires an explicit pinned Homewalk profile".to_owned(),
            );
        }
        if homewalk_profile.is_some() && source_policy_file.is_none() {
            return Err("Homewalk ingress requires an explicit pinned source policy".to_owned());
        }
        let grpc_bind = loopback_bind(&required(&mut read, GRPC_BIND)?, GRPC_BIND)?;
        let http_bind = loopback_bind(&required(&mut read, HTTP_BIND)?, HTTP_BIND)?;
        let tenant_id = uuid(&required(&mut read, TENANT_ID)?, TENANT_ID)?;
        let site_id = uuid(&required(&mut read, SITE_ID)?, SITE_ID)?;
        let principal_id = uuid(&required(&mut read, PRINCIPAL_ID)?, PRINCIPAL_ID)?;
        let robot_id = uuid(&required(&mut read, ROBOT_ID)?, ROBOT_ID)?;
        let robot_boot_id = uuid(&required(&mut read, ROBOT_BOOT_ID)?, ROBOT_BOOT_ID)?;
        let purpose = required(&mut read, PURPOSE)?;
        let scope = TrustedEventScope::new(tenant_id, site_id, principal_id, robot_id, purpose)
            .map_err(|_| {
                "trusted local Scope requires UUIDv7 identities and a bounded purpose".to_owned()
            })?;
        let sync_scope = LocalSyncScope::try_new(
            TrustedSyncScope::try_new(tenant_id, site_id, robot_id, robot_boot_id)
                .map_err(|_| "trusted local sync Scope requires UUIDv7 identities".to_owned())?,
            principal_id,
            scope.purpose(),
        )
        .map_err(|_| "trusted local sync Scope requires UUIDv7 identities".to_owned())?;
        let workload_tls = workload_tls_config(&mut read)?;
        let evidence = evidence_config(&mut read)?;
        if native_identity_writer.is_some() && !matches!(&evidence, Some(EvidenceConfig::Local(_)))
        {
            return Err(
                "Native identity writer requires an explicit local MCAP catalog".to_owned(),
            );
        }
        let evidence_upload = evidence_upload_config(&mut read)?;
        let backpressure =
            backpressure_config(&mut read, workload_tls.is_some(), evidence_upload.is_some())?;
        Ok(Self {
            database_url,
            source_policy_file,
            homewalk_profile,
            homewalk_receiving,
            native_identity_writer,
            grpc_bind,
            http_bind,
            scope,
            sync_scope,
            workload_tls,
            evidence,
            evidence_upload,
            backpressure,
        })
    }

    #[cfg(test)]
    fn from_values(values: &std::collections::HashMap<&str, &str>) -> Result<Self, String> {
        Self::from_reader(|name| values.get(name).map(|value| (*value).to_owned()))
    }
}

fn backpressure_config(
    read: &mut impl FnMut(&str) -> Option<String>,
    workload_tls_configured: bool,
    evidence_upload_configured: bool,
) -> Result<Option<LocalBackpressureProfile>, String> {
    let mode = read(BACKPRESSURE_MODE);
    let maximum_events = read(BACKPRESSURE_MAXIMUM_EVENTS);
    let lifetime_milliseconds = read(BACKPRESSURE_LIFETIME_MILLISECONDS);
    let safe_reason = read(BACKPRESSURE_SAFE_REASON);
    if mode.is_none()
        && maximum_events.is_none()
        && lifetime_milliseconds.is_none()
        && safe_reason.is_none()
    {
        return Ok(None);
    }
    let (Some(mode), Some(lifetime_milliseconds), Some(safe_reason)) =
        (mode, lifetime_milliseconds, safe_reason)
    else {
        return Err("local backpressure configuration must be complete".to_owned());
    };
    if !workload_tls_configured {
        return Err("local backpressure requires complete workload TLS configuration".to_owned());
    }
    let lifetime_milliseconds =
        positive_u64(&lifetime_milliseconds, BACKPRESSURE_LIFETIME_MILLISECONDS)?;
    let lifetime_milliseconds = i64::try_from(lifetime_milliseconds)
        .map_err(|_| "local backpressure lifetime is invalid".to_owned())?;
    let lifetime = ChronoDuration::milliseconds(lifetime_milliseconds);
    let profile = match mode.as_str() {
        "reduce-event-count" => {
            let maximum_events = maximum_events
                .ok_or_else(|| {
                    "reduce-event-count backpressure requires a maximum Event count".to_owned()
                })?
                .parse::<u32>()
                .map_err(|_| "local backpressure maximum Event count is invalid".to_owned())?;
            LocalBackpressureProfile::try_reduce_event_batch(maximum_events, lifetime, &safe_reason)
        }
        "pause-evidence" => {
            if maximum_events.is_some() {
                return Err("pause-evidence backpressure forbids a maximum Event count".to_owned());
            }
            if !evidence_upload_configured {
                return Err(
                    "pause-evidence backpressure requires local Evidence upload configuration"
                        .to_owned(),
                );
            }
            LocalBackpressureProfile::try_pause_evidence(lifetime, &safe_reason)
        }
        _ => {
            return Err(
                "local backpressure mode must be reduce-event-count or pause-evidence".to_owned(),
            )
        }
    }
    .map_err(|_| "local backpressure profile is invalid".to_owned())?;
    Ok(Some(profile))
}

fn evidence_upload_config(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<EvidenceUploadConfig>, String> {
    let root = read(EVIDENCE_UPLOAD_ROOT);
    let capability = read(EVIDENCE_UPLOAD_CAPABILITY);
    let (root, capability) = match (root, capability) {
        (None, None) => return Ok(None),
        (Some(root), Some(capability)) => (PathBuf::from(root), capability),
        _ => return Err("local Evidence upload configuration must be complete".to_owned()),
    };
    if !root.is_absolute() || root.file_name().is_none() {
        return Err("local Evidence upload root must be absolute".to_owned());
    }
    validate_evidence_http_capability(&capability)
        .map_err(|_| "local Evidence upload capability is invalid".to_owned())?;
    Ok(Some(EvidenceUploadConfig { root, capability }))
}

fn evidence_config(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<EvidenceConfig>, String> {
    let manifest = read(EVIDENCE_MANIFEST);
    let root = read(EVIDENCE_ROOT);
    let capability = read(EVIDENCE_CAPABILITY);
    let presigned_manifest = read(PRESIGNED_EVIDENCE_MANIFEST);
    let presigned_url = read(PRESIGNED_EVIDENCE_URL);
    let presigned_expiry = read(PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS);
    let presigned_ca = read(PRESIGNED_EVIDENCE_CA_CERTIFICATE);
    let presigned_timeout = read(PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS);
    let has_local = manifest.is_some() || root.is_some();
    let has_presigned = presigned_manifest.is_some()
        || presigned_url.is_some()
        || presigned_expiry.is_some()
        || presigned_ca.is_some()
        || presigned_timeout.is_some();
    if has_local && has_presigned {
        return Err(
            "local and Draft presigned evidence configurations are mutually exclusive".to_owned(),
        );
    }
    if has_presigned {
        let (
            Some(manifest),
            Some(url),
            Some(expiry),
            Some(ca_certificate),
            Some(timeout),
            Some(capability),
        ) = (
            presigned_manifest,
            presigned_url,
            presigned_expiry,
            presigned_ca,
            presigned_timeout,
            capability,
        )
        else {
            return Err("Draft presigned evidence configuration must be complete".to_owned());
        };
        let manifest_path = absolute_file(&manifest).ok_or_else(|| {
            "Draft presigned evidence manifest and CA certificate must be absolute files".to_owned()
        })?;
        let ca_certificate_path = absolute_file(&ca_certificate).ok_or_else(|| {
            "Draft presigned evidence manifest and CA certificate must be absolute files".to_owned()
        })?;
        let expires_at_unix_seconds =
            positive_u64(&expiry, PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS)?;
        let request_timeout_milliseconds =
            positive_u64(&timeout, PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS)?;
        let read_capability = PresignedReadCapability::new(&url, expires_at_unix_seconds)
            .map_err(|_| format!("{PRESIGNED_EVIDENCE_URL} is invalid"))?;
        validate_evidence_http_capability(&capability)?;
        return Ok(Some(EvidenceConfig::DraftPresigned(
            DraftPresignedEvidenceConfig {
                manifest_path,
                read_capability,
                ca_certificate_path,
                request_timeout: Duration::from_millis(request_timeout_milliseconds),
                capability,
            },
        )));
    }
    let (manifest, root, capability) = match (manifest, root, capability) {
        (None, None, None) => return Ok(None),
        (Some(manifest), Some(root), Some(capability)) => (manifest, root, capability),
        _ => return Err("local evidence configuration must be complete".to_owned()),
    };
    let manifest_path = PathBuf::from(manifest);
    let evidence_root = PathBuf::from(root);
    if !manifest_path.is_absolute()
        || manifest_path.file_name().is_none()
        || !evidence_root.is_absolute()
    {
        return Err("local evidence paths must be absolute".to_owned());
    }
    validate_evidence_http_capability(&capability)?;
    Ok(Some(EvidenceConfig::Local(LocalEvidenceConfig {
        manifest_path,
        evidence_root,
        capability,
    })))
}

fn absolute_file(value: &str) -> Option<PathBuf> {
    let path = PathBuf::from(value);
    (path.is_absolute() && path.file_name().is_some()).then_some(path)
}

fn positive_u64(value: &str, name: &'static str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("{name} must be a positive integer"))
}

fn validate_evidence_http_capability(capability: &str) -> Result<(), String> {
    if !(32..=256).contains(&capability.len())
        || !capability.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return Err("local evidence capability is invalid".to_owned());
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(message) = Box::pin(run()).await {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one local binary composition keeps listener ownership and shutdown order visible"
)]
async fn run() -> Result<(), String> {
    let config = Config::from_environment()?;
    let policy = local_source_admission_policy(config.source_policy_file.as_ref())?;
    let policy_bytes = policy.exact_bytes().to_vec();
    let context = load_homewalk_context(&config)?;
    let mut receiving = if let Some(pin) = &config.homewalk_receiving {
        Some(
            LocalReceivingStartup::from_pinned_file(
                &pin.path,
                pin.sha256,
                context
                    .as_ref()
                    .ok_or_else(|| "Homewalk receiving requires a source profile".to_owned())?,
                &policy,
                &config.database_url,
            )
            .await
            .map_err(|error| error.to_string())?,
        )
    } else {
        None
    };
    if let Some(pin) = &config.native_identity_writer {
        use std::fmt::Write as _;
        let digest = pin
            .sha256
            .iter()
            .fold(String::with_capacity(64), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");
                text
            });
        receiving = Some(
            receiving
                .take()
                .ok_or_else(|| "Native identity writer requires Homewalk receiving".to_owned())?
                .with_native_identity_writer(
                    &pin.path,
                    &digest,
                    context.as_ref().ok_or_else(|| {
                        "Native identity writer requires a source profile".to_owned()
                    })?,
                )
                .await
                .map_err(|error| error.to_string())?,
        );
    }
    let mut homewalk_store = build_homewalk_store(&config, &policy_bytes, context).await?;
    let registrations = adapter_schema_registrations();
    let sink = SiteEventBatchSink::open_local_candidate(
        &config.database_url,
        config.scope.clone(),
        registrations,
        policy,
    )
    .await
    .map_err(|_| "local-development Site Event sink could not open".to_owned())?;
    let local_evidence_limits = receiving
        .as_ref()
        .and_then(LocalReceivingStartup::bounded_source_index_limits)
        .unwrap_or_else(prototype_evidence_limits);
    let local_evidence_http =
        build_local_evidence_http(&config, &mut homewalk_store, local_evidence_limits).await?;
    let local_evidence_upload_http = build_local_evidence_upload_http(&config)?;
    let (grpc_listener, http_listener) = bind_listeners(&config).await?;
    let grpc_address = listener_address(&grpc_listener, "gRPC")?;
    let http_address = listener_address(&http_listener, "HTTP")?;
    let append = Arc::new(AppendEvents::new(sink.clone()));
    let mut http = http_router(Arc::clone(&append), config.scope.clone()).route(
        "/healthz",
        axum::routing::get(move || {
            let sink = sink.clone();
            async move {
                if matches!(
                    tokio::time::timeout(Duration::from_secs(2), sink.check_ready()).await,
                    Ok(Ok(()))
                ) {
                    axum::http::StatusCode::OK
                } else {
                    axum::http::StatusCode::SERVICE_UNAVAILABLE
                }
            }
        }),
    );
    if let Some(homewalk) = homewalk_store {
        let store = Arc::new(tokio::sync::Mutex::new(homewalk));
        http = http.merge(match receiving {
            Some(receiving) => receiving.into_router(store),
            None => engram_hub::http::homewalk::router(store),
        });
    }
    if let Some(evidence) = local_evidence_http {
        http = http.merge(evidence);
    }
    if let Some(upload) = local_evidence_upload_http {
        http = http.merge(upload);
    }
    let sync_evidence_profile = config
        .evidence_upload
        .as_ref()
        .map(|upload| {
            LocalEvidenceSyncProfile::try_new(&format!("http://{http_address}"), &upload.capability)
                .map_err(|_| "local Evidence sync upload profile is invalid".to_owned())
        })
        .transpose()?;
    let (shutdown_tx, _) = broadcast::channel(1);
    let (grpc_shutdown, http_shutdown) = (shutdown_tx.subscribe(), shutdown_tx.subscribe());
    let grpc_task = if let Some(tls) = config.workload_tls {
        let scope = workload_scope(&config.sync_scope)?;
        let (server_tls, authorizer) = load_workload_tls(&tls, scope).await?;
        let fallback =
            GrpcAppendEvents::new(Arc::clone(&append), config.scope.clone()).into_server();
        let interceptor =
            engram_hub::sync::workload_identity::workload_interceptor(authorizer.clone(), scope);
        let mut handler = LocalSyncHandler::new(
            config.database_url.clone(),
            config.sync_scope.clone(),
            registrations,
            &policy_bytes,
        );
        if let Some(profile) = sync_evidence_profile.clone() {
            handler = handler.with_local_evidence(profile);
        }
        if let Some(profile) = config.backpressure.clone() {
            handler = handler.with_local_backpressure(profile);
        }
        let service = CompositeEngramMemoryService::new(
            fallback,
            AuthenticatedSyncHandler::new(handler, authorizer, scope),
        );
        let service = tonic::service::interceptor::InterceptedService::new(service, interceptor);
        eprintln!("warning=local-development-only sync_authentication=workload_mtls");
        println!("grpc=https://{grpc_address}");
        tokio::spawn(async move {
            Server::builder()
                .tls_config(server_tls)
                .map_err(|_| "gRPC TLS configuration failed".to_owned())?
                .add_service(service)
                .serve_with_incoming_shutdown(
                    TcpListenerStream::new(grpc_listener),
                    await_shutdown(grpc_shutdown),
                )
                .await
                .map_err(|_| "gRPC listener failed".to_owned())
        })
    } else {
        let fallback =
            GrpcAppendEvents::new(Arc::clone(&append), config.scope.clone()).into_server();
        let mut handler = LocalSyncHandler::new(
            config.database_url.clone(),
            config.sync_scope.clone(),
            registrations,
            &policy_bytes,
        );
        if let Some(profile) = sync_evidence_profile {
            handler = handler.with_local_evidence(profile);
        }
        let service = CompositeEngramMemoryService::new(fallback, handler);
        eprintln!("warning=local-development-only authentication=absent tls=absent");
        println!("grpc=http://{grpc_address}");
        tokio::spawn(async move {
            Server::builder()
                .add_service(service)
                .serve_with_incoming_shutdown(
                    TcpListenerStream::new(grpc_listener),
                    await_shutdown(grpc_shutdown),
                )
                .await
                .map_err(|_| "gRPC listener failed".to_owned())
        })
    };
    println!("http=http://{http_address}");

    tokio::try_join!(
        async {
            grpc_task
                .await
                .map_err(|_| "gRPC listener task failed".to_owned())?
        },
        async {
            axum::serve(http_listener, http)
                .with_graceful_shutdown(await_shutdown(http_shutdown))
                .await
                .map_err(|_| "HTTP listener failed".to_owned())
        },
        async {
            tokio::signal::ctrl_c()
                .await
                .map_err(|_| "shutdown signal handler failed".to_owned())?;
            let _ = shutdown_tx.send(());
            Ok(())
        },
    )?;
    Ok(())
}

fn build_local_evidence_upload_http(config: &Config) -> Result<Option<axum::Router>, String> {
    let Some(upload) = config.evidence_upload.as_ref() else {
        return Ok(None);
    };
    evidence_upload_http_router(
        config.database_url.clone(),
        config.sync_scope.clone(),
        &upload.root,
        prototype_evidence_limits(),
    )
    .map(Some)
    .map_err(|_| "local Evidence upload HTTP configuration is invalid".to_owned())
}

fn adapter_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    Box::leak(Box::new([
        evidence_object_schema_registration(),
        action_outcome_schema_registration(),
        robot_observation_schema_registration(),
    ]))
}

fn homewalk_profile_file(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<SourcePolicyFile>, String> {
    // Reuse only the existing bounded path/digest parser, never its fixture
    // fallback or source-policy compiler. The two pins remain independent.
    source_policy_file(&mut |name| {
        read(if name == SOURCE_POLICY_FILE {
            HOMEWALK_PROFILE_FILE
        } else {
            HOMEWALK_PROFILE_SHA256
        })
    })
    .map_err(|_| {
        "Homewalk profile requires a bounded absolute path and exact SHA-256 together".to_owned()
    })
}

fn receiving_profile_file(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<SourcePolicyFile>, String> {
    source_policy_file(&mut |name| {
        read(if name == SOURCE_POLICY_FILE {
            HOMEWALK_RECEIVING_FILE
        } else {
            HOMEWALK_RECEIVING_SHA256
        })
    })
    .map_err(|_| {
        "Homewalk receiving requires a bounded absolute path and exact SHA-256 together".to_owned()
    })
}

fn identity_writer_profile_file(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<SourcePolicyFile>, String> {
    source_policy_file(&mut |name| {
        read(if name == SOURCE_POLICY_FILE {
            NATIVE_IDENTITY_WRITER_FILE
        } else {
            NATIVE_IDENTITY_WRITER_SHA256
        })
    })
    .map_err(|_| {
        "Native identity writer requires a bounded absolute path and exact SHA-256 together"
            .to_owned()
    })
}

fn load_homewalk_context(config: &Config) -> Result<Option<LocalHomewalkContext>, String> {
    let Some(pin) = &config.homewalk_profile else {
        return Ok(None);
    };
    let invalid = || "Homewalk source profile is unavailable, invalid or mismatched".to_owned();
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                .bits()
                .cast_signed(),
        );
    }
    let file = options.open(&pin.path).map_err(|_| invalid())?;
    if !file.metadata().map_err(|_| invalid())?.is_file() {
        return Err(invalid());
    }
    let mut wire = Vec::new();
    file.take(65_537)
        .read_to_end(&mut wire)
        .map_err(|_| invalid())?;
    if <[u8; 32]>::from(Sha256::digest(&wire)) != pin.sha256 {
        return Err(invalid());
    }
    let context = LocalHomewalkContext::decode_profile(&wire).map_err(|_| invalid())?;
    if !context.matches_hub_scope(&config.scope) {
        return Err(invalid());
    }
    Ok(Some(context))
}

async fn build_homewalk_store(
    config: &Config,
    policy: &[u8],
    context: Option<LocalHomewalkContext>,
) -> Result<Option<HomewalkAdmissionStore<'static>>, String> {
    let Some(context) = context else {
        return Ok(None);
    };
    let invalid = || "Homewalk source profile is unavailable, invalid or mismatched".to_owned();
    let policy = SourceAdmissionPolicySnapshot::compile(policy.to_vec().into_boxed_slice())
        .map_err(|_| invalid())?;
    let store = HomewalkAdmissionStore::open_local_candidate(
        &config.database_url,
        context,
        source_schema_registrations(),
        policy,
    )
    .await
    .map_err(|_| invalid())?;
    Ok(Some(store))
}

fn source_policy_file(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<SourcePolicyFile>, String> {
    match (read(SOURCE_POLICY_FILE), read(SOURCE_POLICY_SHA256)) {
        (None, None) => Ok(None),
        (Some(path), Some(digest)) => {
            if !Path::new(&path).is_absolute()
                || path.len() > 4096
                || path.contains(['\0', '\n', '\r'])
            {
                return Err("source-policy file must be one bounded absolute path".to_owned());
            }
            if digest.len() != 64
                || !digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            {
                return Err(
                    "source-policy SHA-256 must be 64 lowercase hexadecimal digits".to_owned(),
                );
            }
            let mut sha256 = [0; 32];
            for (index, byte) in sha256.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&digest[index * 2..index * 2 + 2], 16)
                    .map_err(|_| "source-policy digest is invalid".to_owned())?;
            }
            Ok(Some(SourcePolicyFile {
                path: path.into(),
                sha256,
            }))
        }
        _ => Err("source-policy file and SHA-256 must be configured together".to_owned()),
    }
}

fn local_source_admission_policy(
    configured: Option<&SourcePolicyFile>,
) -> Result<SourceAdmissionPolicySnapshot, String> {
    let bytes = if let Some(configured) = configured {
        if !std::fs::symlink_metadata(&configured.path)
            .map_err(|_| "source-policy file is unavailable".to_owned())?
            .is_file()
        {
            return Err("source-policy path must name a regular non-symlink file".to_owned());
        }
        let file = std::fs::File::open(&configured.path)
            .map_err(|_| "source-policy file is unavailable".to_owned())?;
        if !file
            .metadata()
            .map_err(|_| "source-policy metadata is unavailable".to_owned())?
            .is_file()
        {
            return Err("source-policy file must be a regular file".to_owned());
        }
        let mut bytes = Vec::new();
        file.take(MAX_SOURCE_POLICY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "source-policy file could not be read".to_owned())?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_SOURCE_POLICY_BYTES {
            return Err("source-policy file exceeds its byte bounds".to_owned());
        }
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        if digest != configured.sha256 {
            return Err("source-policy file does not match its pinned SHA-256".to_owned());
        }
        bytes.into_boxed_slice()
    } else {
        POLICY.into()
    };
    SourceAdmissionPolicySnapshot::compile(bytes)
        .map_err(|_| "local Draft source-admission policy is invalid".to_owned())
}

async fn build_local_evidence_http(
    config: &Config,
    homewalk: &mut Option<HomewalkAdmissionStore<'static>>,
    local_limits: IndexLimits,
) -> Result<Option<axum::Router>, String> {
    let Some(evidence) = config.evidence.as_ref() else {
        return Ok(None);
    };
    match evidence {
        EvidenceConfig::Local(local_evidence) => {
            let catalog = load_local_site_mcap_catalog(
                &config.database_url,
                &config.scope,
                &local_evidence.manifest_path,
                &local_evidence.evidence_root,
                local_limits,
            )
            .await
            .map_err(|_| "local evidence catalog could not open".to_owned())?;
            let catalog = Arc::new(catalog);
            if let Some(store) = homewalk.take() {
                *homewalk = Some(
                    store
                        .with_mcap_catalog(catalog.clone())
                        .map_err(|_| "Homewalk evidence scope does not match".to_owned())?,
                );
            }
            evidence_http_router(catalog, &local_evidence.capability)
                .map(Some)
                .map_err(|_| "local evidence HTTP configuration is invalid".to_owned())
        }
        EvidenceConfig::DraftPresigned(presigned) => {
            let roots = load_draft_presigned_root_store(&presigned.ca_certificate_path).await?;
            let source = PresignedGetSource::new(
                roots,
                prototype_evidence_limits(),
                presigned.request_timeout,
            )
            .map_err(|_| "Draft presigned evidence source is invalid".to_owned())?;
            let catalog = load_presigned_site_mcap_catalog(
                &config.database_url,
                &config.scope,
                &presigned.manifest_path,
                source,
                presigned.read_capability.clone(),
            )
            .await
            .map_err(|_| "Draft presigned evidence catalog could not open".to_owned())?;
            let catalog = Arc::new(catalog);
            if let Some(store) = homewalk.take() {
                *homewalk = Some(
                    store
                        .with_mcap_catalog(catalog.clone())
                        .map_err(|_| "Homewalk evidence scope does not match".to_owned())?,
                );
            }
            evidence_http_router(catalog, &presigned.capability)
                .map(Some)
                .map_err(|_| "Draft presigned evidence HTTP configuration is invalid".to_owned())
        }
    }
}

async fn bind_listeners(config: &Config) -> Result<(TcpListener, TcpListener), String> {
    let grpc = TcpListener::bind(config.grpc_bind)
        .await
        .map_err(|_| "gRPC loopback bind failed".to_owned())?;
    let http = TcpListener::bind(config.http_bind)
        .await
        .map_err(|_| "HTTP loopback bind failed".to_owned())?;
    Ok((grpc, http))
}

fn listener_address(listener: &TcpListener, label: &str) -> Result<SocketAddr, String> {
    listener
        .local_addr()
        .map_err(|_| format!("{label} listener address is unavailable"))
}

async fn await_shutdown(mut receiver: broadcast::Receiver<()>) {
    let _ = receiver.recv().await;
}

fn workload_tls_config(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<HubWorkloadTlsConfig>, String> {
    let certificate = read(TLS_CERTIFICATE);
    let private_key = read(TLS_PRIVATE_KEY);
    let client_ca = read(TLS_CLIENT_CA);
    let robot_spiffe_id = read(ROBOT_SPIFFE_ID);
    let maximum_lifetime = read(MAX_CERTIFICATE_LIFETIME_SECONDS);
    let revoked = read(REVOKED_SPIFFE_IDS);
    let (certificate, private_key, client_ca, robot_spiffe_id, maximum_lifetime) = match (
        certificate,
        private_key,
        client_ca,
        robot_spiffe_id,
        maximum_lifetime,
    ) {
        (None, None, None, None, None) => {
            if revoked.is_some() {
                return Err(format!(
                    "{REVOKED_SPIFFE_IDS} requires complete workload TLS configuration"
                ));
            }
            return Ok(None);
        }
        (
            Some(certificate),
            Some(private_key),
            Some(client_ca),
            Some(robot_spiffe_id),
            Some(maximum_lifetime),
        ) => (
            certificate,
            private_key,
            client_ca,
            robot_spiffe_id,
            maximum_lifetime,
        ),
        _ => return Err("workload TLS configuration must be complete".to_owned()),
    };
    let paths = [
        PathBuf::from(certificate),
        PathBuf::from(private_key),
        PathBuf::from(client_ca),
    ];
    if paths
        .iter()
        .any(|path| !path.is_absolute() || path.file_name().is_none())
    {
        return Err("workload TLS paths must be absolute files".to_owned());
    }
    let seconds = maximum_lifetime
        .parse::<u64>()
        .map_err(|_| format!("{MAX_CERTIFICATE_LIFETIME_SECONDS} must be a positive integer"))?;
    if seconds == 0 {
        return Err(format!(
            "{MAX_CERTIFICATE_LIFETIME_SECONDS} must be a positive integer"
        ));
    }
    let revoked_spiffe_ids = revoked
        .map(|value| value.split(',').map(str::to_owned).collect::<Vec<_>>())
        .unwrap_or_default();
    if revoked_spiffe_ids
        .iter()
        .any(|identity| identity.is_empty() || identity.trim() != identity)
    {
        return Err(format!(
            "{REVOKED_SPIFFE_IDS} must be a comma-separated exact identity list"
        ));
    }
    let [certificate_path, private_key_path, client_ca_path] = paths;
    Ok(Some(HubWorkloadTlsConfig {
        certificate_path,
        private_key_path,
        client_ca_path,
        robot_spiffe_id,
        maximum_certificate_lifetime: Duration::from_secs(seconds),
        revoked_spiffe_ids,
    }))
}

fn workload_scope(scope: &LocalSyncScope) -> Result<RobotWorkloadScope, String> {
    RobotWorkloadScope::try_new(
        scope.trusted().tenant_id().into_bytes(),
        scope.trusted().site_id().into_bytes(),
        scope.trusted().robot_id().into_bytes(),
    )
    .map_err(|_| "configured sync Scope cannot become a workload Scope".to_owned())
}

async fn load_workload_tls(
    config: &HubWorkloadTlsConfig,
    scope: RobotWorkloadScope,
) -> Result<(ServerTlsConfig, CertificateWorkloadAuthorizer), String> {
    let (certificate, private_key, client_ca) = tokio::try_join!(
        read_workload_pem_file(&config.certificate_path),
        read_workload_pem_file(&config.private_key_path),
        read_workload_pem_file(&config.client_ca_path),
    )?;
    validate_hub_server_certificate(&certificate, config.maximum_certificate_lifetime)?;
    let server_tls = ServerTlsConfig::new()
        .identity(Identity::from_pem(certificate, private_key))
        .client_ca_root(Certificate::from_pem(client_ca));
    let revocations = config
        .revoked_spiffe_ids
        .iter()
        .fold(WorkloadRevocations::default(), |revocations, identity| {
            revocations.revoke_spiffe_id(identity)
        });
    let registration = WorkloadRegistration::try_new(&config.robot_spiffe_id, scope)
        .map_err(|_| "configured robot SPIFFE ID is invalid".to_owned())?;
    let authorizer = CertificateWorkloadAuthorizer::try_new(
        config.maximum_certificate_lifetime,
        vec![registration],
        revocations,
    )
    .map_err(|_| "workload authorization policy is invalid".to_owned())?;
    Ok((server_tls, authorizer))
}

async fn read_workload_pem_file(path: &Path) -> Result<Vec<u8>, String> {
    let path = path.to_path_buf();
    let read = async move {
        let permit = CREDENTIAL_READ_PERMITS
            .acquire()
            .await
            .map_err(|_| "workload TLS PEM reader is unavailable".to_owned())?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            read_bounded_pem_file(&path)
        })
        .await
        .map_err(|_| "workload TLS PEM file reader failed".to_owned())?
        .map_err(|_| "workload TLS PEM file was rejected".to_owned())
    };
    tokio::time::timeout(CREDENTIAL_READ_TIMEOUT, read)
        .await
        .map_err(|_| "workload TLS PEM file read timed out".to_owned())?
}

async fn load_draft_presigned_root_store(path: &Path) -> Result<RootCertStore, String> {
    let pem = read_workload_pem_file(path)
        .await
        .map_err(|_| "Draft presigned evidence CA certificate was rejected".to_owned())?;
    draft_presigned_root_store(&pem)
}

fn draft_presigned_root_store(pem: &[u8]) -> Result<RootCertStore, String> {
    let certificates = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Draft presigned evidence CA certificate was rejected".to_owned())?;
    if certificates.is_empty() {
        return Err("Draft presigned evidence CA certificate was rejected".to_owned());
    }
    let mut roots = RootCertStore::empty();
    for certificate in certificates {
        roots
            .add(certificate)
            .map_err(|_| "Draft presigned evidence CA certificate was rejected".to_owned())?;
    }
    Ok(roots)
}

fn validate_hub_server_certificate(
    certificate: &[u8],
    maximum_certificate_lifetime: Duration,
) -> Result<(), String> {
    validate_certificate_pem_lifetime(certificate, maximum_certificate_lifetime, SystemTime::now())
        .map_err(|_| "Hub service certificate violates the workload lifetime policy".to_owned())
}

fn required(
    read: &mut impl FnMut(&str) -> Option<String>,
    name: &'static str,
) -> Result<String, String> {
    let value = read(name).ok_or_else(|| format!("{name} is required"))?;
    if value.is_empty() || value.trim() != value {
        return Err(format!(
            "{name} must be nonempty with no surrounding whitespace"
        ));
    }
    Ok(value)
}

fn loopback_bind(value: &str, name: &'static str) -> Result<SocketAddr, String> {
    let address = value
        .parse::<SocketAddr>()
        .map_err(|_| format!("{name} must be a literal socket address"))?;
    if !address.ip().is_loopback() {
        return Err(format!("{name} must use a literal loopback address"));
    }
    Ok(address)
}

fn uuid(value: &str, name: &'static str) -> Result<Uuid, String> {
    Uuid::parse_str(value).map_err(|_| format!("{name} must be a UUID"))
}

fn validate_local_database_url(value: &str) -> Result<(), String> {
    let config = PostgresConfig::from_str(value)
        .map_err(|_| format!("{DATABASE_URL} must be a PostgreSQL URL"))?;
    let hosts_are_local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(hostname) => {
                hostname.eq_ignore_ascii_case("localhost")
                    || hostname
                        .parse::<IpAddr>()
                        .is_ok_and(|address| address.is_loopback())
            }
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    let addresses_are_local = config.get_hostaddrs().iter().all(IpAddr::is_loopback);
    if !hosts_are_local || !addresses_are_local {
        return Err(format!(
            "{DATABASE_URL} must target a loopback or Unix-socket database"
        ));
    }
    Ok(())
}

fn prototype_evidence_limits() -> IndexLimits {
    // Local-development-only values until M1 owns an accepted resource policy.
    IndexLimits {
        max_file_bytes: 64 * 1_024 * 1_024,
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use rcgen::{CertificateParams, KeyPair};
    use time::{Duration as TimeDuration, OffsetDateTime};

    use super::*;

    const UUID7: [&str; 5] = [
        "01989abc-0000-7000-8000-000000000002",
        "01989abc-0000-7000-8000-000000000003",
        "01989abc-0000-7000-8000-000000000004",
        "01989abc-0000-7000-8000-000000000005",
        "01989abc-0000-7000-8000-000000000006",
    ];

    #[test]
    fn hub_server_certificate_lifetime_must_fit_the_workload_policy() {
        let now = OffsetDateTime::now_utc();
        let mut current = CertificateParams::default();
        current.not_before = now - TimeDuration::minutes(1);
        current.not_after = now + TimeDuration::minutes(2);
        let current = current
            .self_signed(&KeyPair::generate().unwrap())
            .unwrap()
            .pem();
        assert!(
            validate_hub_server_certificate(current.as_bytes(), Duration::from_mins(5)).is_ok()
        );

        let mut overlong = CertificateParams::default();
        overlong.not_before = now - TimeDuration::minutes(1);
        overlong.not_after = now + TimeDuration::days(365);
        let overlong = overlong
            .self_signed(&KeyPair::generate().unwrap())
            .unwrap()
            .pem();
        assert!(
            validate_hub_server_certificate(overlong.as_bytes(), Duration::from_mins(5)).is_err()
        );
    }

    #[test]
    fn draft_presigned_ca_pem_requires_at_least_one_valid_certificate() {
        let certificate = CertificateParams::default()
            .self_signed(&KeyPair::generate().unwrap())
            .unwrap()
            .pem();

        assert_eq!(
            draft_presigned_root_store(certificate.as_bytes())
                .expect("valid CA PEM")
                .len(),
            1
        );
        assert!(draft_presigned_root_store(b"not PEM").is_err());
    }

    #[test]
    fn external_source_policy_requires_an_explicit_digest() {
        let mut values = valid_values();
        values.insert(
            "ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE",
            "/run/engram/source-policy.json",
        );
        assert!(Config::from_values(&values).is_err());
    }

    #[test]
    fn homewalk_profile_requires_a_digest_and_an_explicit_source_policy() {
        let mut values = valid_values();
        values.insert(
            "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_FILE",
            "/run/engram/homewalk.json",
        );
        assert!(Config::from_values(&values).is_err());
        values.insert(
            "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        assert!(Config::from_values(&values).is_err());
        values.insert(SOURCE_POLICY_FILE, "/run/engram/source-policy.json");
        values.insert(
            SOURCE_POLICY_SHA256,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        );
        assert!(Config::from_values(&values)
            .unwrap()
            .homewalk_profile
            .is_some());
    }

    #[test]
    fn external_source_policy_is_pinned_bounded_and_does_not_fall_back() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "engram-source-policy-{}-{unique}.json",
            std::process::id()
        ));
        let external = String::from_utf8(POLICY.to_vec())
            .unwrap()
            .replace("\"policy_epoch\": 1", "\"policy_epoch\": 2")
            .into_bytes();
        assert_ne!(external.as_slice(), POLICY);
        std::fs::write(&path, &external).unwrap();
        let configured = SourcePolicyFile {
            path: path.clone(),
            sha256: Sha256::digest(&external).into(),
        };
        let loaded = local_source_admission_policy(Some(&configured)).unwrap();
        assert_eq!(loaded.exact_bytes(), external);
        assert_eq!(loaded.policy_epoch(), 2);
        assert_ne!(
            loaded.sha256(),
            local_source_admission_policy(None).unwrap().sha256()
        );
        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(loaded.exact_bytes(), external);
        assert!(local_source_admission_policy(Some(&configured))
            .unwrap_err()
            .contains("pinned SHA-256"));
        std::fs::write(
            &path,
            vec![b' '; usize::try_from(MAX_SOURCE_POLICY_BYTES).unwrap() + 1],
        )
        .unwrap();
        assert!(local_source_admission_policy(Some(&configured))
            .unwrap_err()
            .contains("byte bounds"));
        std::fs::remove_file(&path).unwrap();
        assert!(local_source_admission_policy(Some(&configured)).is_err());
    }

    #[test]
    fn external_source_policy_configuration_rejects_relative_paths_and_noncanonical_digests() {
        let mut values = valid_values();
        values.insert(SOURCE_POLICY_FILE, "source-policy.json");
        values.insert(
            SOURCE_POLICY_SHA256,
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        );
        assert!(Config::from_values(&values).is_err());
        values.insert(SOURCE_POLICY_FILE, "/run/engram/source-policy.json");
        values.insert(
            SOURCE_POLICY_SHA256,
            "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
        );
        assert!(Config::from_values(&values).is_err());
        values.insert(
            SOURCE_POLICY_SHA256,
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        );
        assert!(Config::from_values(&values)
            .unwrap()
            .source_policy_file
            .is_some());
    }

    #[test]
    fn explicit_local_configuration_builds_trusted_scope() {
        let values = valid_values();
        let config = Config::from_values(&values).expect("valid explicit local config");

        assert_eq!(config.database_url, "postgresql://engram@127.0.0.1/engram");
        assert_eq!(config.grpc_bind, "127.0.0.1:0".parse().unwrap());
        assert_eq!(config.http_bind, "[::1]:0".parse().unwrap());
        assert_eq!(config.scope.tenant_id().to_string(), UUID7[0]);
        assert_eq!(config.scope.site_id().to_string(), UUID7[1]);
        assert_eq!(config.scope.principal_id().to_string(), UUID7[2]);
        assert_eq!(config.scope.robot_id().to_string(), UUID7[3]);
        assert_eq!(config.scope.purpose(), "fixture");
        assert_eq!(
            config.sync_scope.trusted().robot_boot_id().to_string(),
            UUID7[4]
        );
        assert!(config.evidence.is_none());
        assert!(config.backpressure.is_none());
    }

    #[test]
    fn complete_local_evidence_configuration_is_accepted() {
        let mut values = valid_values();
        values.extend([
            (
                EVIDENCE_MANIFEST,
                "/run/engram/evidence/catalog-manifest.json",
            ),
            (EVIDENCE_ROOT, "/var/lib/engram/evidence"),
            (
                EVIDENCE_CAPABILITY,
                "fixture-capability-that-is-at-least-thirty-two-bytes",
            ),
        ]);

        let config = Config::from_values(&values).expect("complete local evidence config is valid");
        let EvidenceConfig::Local(evidence) = config
            .evidence
            .expect("local evidence configuration is present")
        else {
            panic!("expected local evidence configuration");
        };
        assert_eq!(
            evidence.manifest_path,
            PathBuf::from("/run/engram/evidence/catalog-manifest.json")
        );
        assert_eq!(
            evidence.evidence_root,
            PathBuf::from("/var/lib/engram/evidence")
        );
    }

    #[test]
    fn evidence_upload_configuration_is_explicit_complete_and_local() {
        let mut values = valid_values();
        values.extend([
            (
                EVIDENCE_UPLOAD_ROOT,
                "/var/lib/engram/evidence-sync-uploads",
            ),
            (
                EVIDENCE_UPLOAD_CAPABILITY,
                "fixture-upload-capability-that-is-at-least-thirty-two-bytes",
            ),
        ]);

        let config = Config::from_values(&values).expect("complete upload config is valid");
        let upload = config
            .evidence_upload
            .expect("Evidence upload configuration is present");
        assert_eq!(
            upload.root,
            PathBuf::from("/var/lib/engram/evidence-sync-uploads")
        );
    }

    #[test]
    fn evidence_upload_configuration_rejects_partial_relative_or_short_values() {
        let mut partial = valid_values();
        partial.insert(
            EVIDENCE_UPLOAD_ROOT,
            "/var/lib/engram/evidence-sync-uploads",
        );
        assert_eq!(
            Config::from_values(&partial).err().as_deref(),
            Some("local Evidence upload configuration must be complete")
        );

        let mut relative = valid_values();
        relative.extend([
            (EVIDENCE_UPLOAD_ROOT, "relative/uploads"),
            (
                EVIDENCE_UPLOAD_CAPABILITY,
                "fixture-upload-capability-that-is-at-least-thirty-two-bytes",
            ),
        ]);
        assert_eq!(
            Config::from_values(&relative).err().as_deref(),
            Some("local Evidence upload root must be absolute")
        );

        let mut short = valid_values();
        short.extend([
            (
                EVIDENCE_UPLOAD_ROOT,
                "/var/lib/engram/evidence-sync-uploads",
            ),
            (EVIDENCE_UPLOAD_CAPABILITY, "too-short"),
        ]);
        assert_eq!(
            Config::from_values(&short).err().as_deref(),
            Some("local Evidence upload capability is invalid")
        );
    }

    #[test]
    fn complete_draft_presigned_evidence_configuration_is_accepted() {
        let values = valid_presigned_values();

        let config = Config::from_values(&values)
            .expect("complete Draft presigned evidence config is valid");
        let EvidenceConfig::DraftPresigned(evidence) =
            config.evidence.expect("presigned evidence is configured")
        else {
            panic!("expected Draft presigned evidence configuration");
        };
        assert_eq!(
            evidence.manifest_path,
            PathBuf::from("/run/engram/evidence/presigned-catalog-manifest.json")
        );
        assert_eq!(
            evidence.ca_certificate_path,
            PathBuf::from("/run/engram/evidence/object-store-ca.pem")
        );
        assert_eq!(
            evidence.read_capability.expires_at_unix_seconds(),
            1_800_000_000
        );
        assert_eq!(evidence.request_timeout, Duration::from_millis(2_500));
    }

    #[test]
    fn local_and_draft_presigned_evidence_modes_are_mutually_exclusive() {
        let mut values = valid_presigned_values();
        values.extend([
            (EVIDENCE_MANIFEST, "/run/engram/evidence/catalog.json"),
            (EVIDENCE_ROOT, "/var/lib/engram/evidence"),
        ]);

        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("local and Draft presigned evidence configurations are mutually exclusive")
        );
    }

    #[test]
    fn draft_presigned_evidence_configuration_fails_closed_when_partial_or_paths_are_relative() {
        let mut partial = valid_values();
        partial.extend([
            (
                PRESIGNED_EVIDENCE_MANIFEST,
                "/run/engram/evidence/presigned-catalog-manifest.json",
            ),
            (
                EVIDENCE_CAPABILITY,
                "fixture-capability-that-is-at-least-thirty-two-bytes",
            ),
        ]);
        assert_eq!(
            Config::from_values(&partial).err().as_deref(),
            Some("Draft presigned evidence configuration must be complete")
        );

        for (name, value) in [
            (
                PRESIGNED_EVIDENCE_MANIFEST,
                "relative/presigned-catalog-manifest.json",
            ),
            (
                PRESIGNED_EVIDENCE_CA_CERTIFICATE,
                "relative/object-store-ca.pem",
            ),
        ] {
            let mut relative = valid_presigned_values();
            relative.insert(name, value);
            assert_eq!(
                Config::from_values(&relative).err().as_deref(),
                Some("Draft presigned evidence manifest and CA certificate must be absolute files")
            );
        }
    }

    #[test]
    fn draft_presigned_evidence_numeric_fields_must_be_positive() {
        for name in [
            PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS,
            PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS,
        ] {
            let mut values = valid_presigned_values();
            values.insert(name, "0");
            assert_eq!(
                Config::from_values(&values).err().as_deref(),
                Some(format!("{name} must be a positive integer").as_str())
            );
        }
    }

    #[test]
    fn invalid_draft_presigned_url_is_never_disclosed_by_configuration_errors() {
        let raw_url = "http://object-store.local/site-evidence/session.mcap?signature=secret";
        let mut values = valid_presigned_values();
        values.insert(PRESIGNED_EVIDENCE_URL, raw_url);

        let error = Config::from_values(&values)
            .err()
            .expect("HTTP bearer URL must be rejected");
        assert_eq!(error, format!("{PRESIGNED_EVIDENCE_URL} is invalid"));
        assert!(!error.contains(raw_url));
    }

    #[test]
    fn local_evidence_configuration_fails_closed_when_partial_or_invalid() {
        let mut partial = valid_values();
        partial.insert(EVIDENCE_MANIFEST, "/run/engram/evidence/catalog.json");
        assert_eq!(
            Config::from_values(&partial).err().as_deref(),
            Some("local evidence configuration must be complete")
        );

        let mut relative_root = valid_values();
        relative_root.extend([
            (EVIDENCE_MANIFEST, "/run/engram/evidence/catalog.json"),
            (EVIDENCE_ROOT, "relative/evidence"),
            (
                EVIDENCE_CAPABILITY,
                "fixture-capability-that-is-at-least-thirty-two-bytes",
            ),
        ]);
        assert_eq!(
            Config::from_values(&relative_root).err().as_deref(),
            Some("local evidence paths must be absolute")
        );

        let mut short_capability = valid_values();
        short_capability.extend([
            (EVIDENCE_MANIFEST, "/run/engram/evidence/catalog.json"),
            (EVIDENCE_ROOT, "/var/lib/engram/evidence"),
            (EVIDENCE_CAPABILITY, "too-short"),
        ]);
        assert_eq!(
            Config::from_values(&short_capability).err().as_deref(),
            Some("local evidence capability is invalid")
        );
    }

    #[test]
    fn configuration_fails_closed_on_missing_or_untrusted_values() {
        let mut values = valid_values();
        values.remove(PURPOSE);
        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("ENGRAM_HUB_LOCAL_PURPOSE is required")
        );

        let mut values = valid_values();
        values.insert(GRPC_BIND, "0.0.0.0:50051");
        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("ENGRAM_HUB_LOCAL_GRPC_BIND must use a literal loopback address")
        );

        let mut values = valid_values();
        values.insert(DATABASE_URL, "postgresql://engram@198.51.100.3/engram");
        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("ENGRAM_HUB_LOCAL_DATABASE_URL must target a loopback or Unix-socket database")
        );

        let mut values = valid_values();
        values.insert(TENANT_ID, "550e8400-e29b-41d4-a716-446655440000");
        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("trusted local Scope requires UUIDv7 identities and a bounded purpose")
        );

        let mut values = valid_values();
        values.insert(ROBOT_BOOT_ID, "550e8400-e29b-41d4-a716-446655440000");
        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("trusted local sync Scope requires UUIDv7 identities")
        );

        let mut values = valid_values();
        values.insert(TLS_CERTIFICATE, "/run/engram/hub.pem");
        assert_eq!(
            Config::from_values(&values).err().as_deref(),
            Some("workload TLS configuration must be complete")
        );
    }

    #[test]
    fn complete_workload_tls_configuration_is_accepted() {
        let mut values = valid_values();
        values.extend([
            (TLS_CERTIFICATE, "/run/engram/hub.pem"),
            (TLS_PRIVATE_KEY, "/run/engram/hub-key.pem"),
            (TLS_CLIENT_CA, "/run/engram/bundle.pem"),
            (ROBOT_SPIFFE_ID, "spiffe://engram.example/robot/fixture"),
            (MAX_CERTIFICATE_LIFETIME_SECONDS, "3600"),
            (REVOKED_SPIFFE_IDS, "spiffe://engram.example/robot/revoked"),
        ]);
        let config = Config::from_values(&values).expect("complete workload TLS is valid");
        let tls = config.workload_tls.expect("workload TLS is configured");
        assert_eq!(tls.certificate_path, PathBuf::from("/run/engram/hub.pem"));
        assert_eq!(tls.maximum_certificate_lifetime, Duration::from_hours(1));
        assert_eq!(tls.revoked_spiffe_ids.len(), 1);
    }

    #[test]
    fn backpressure_configuration_is_explicit_mtls_only_and_selects_one_effect() {
        let mut reduce = valid_workload_values();
        reduce.extend([
            (BACKPRESSURE_MODE, "reduce-event-count"),
            (BACKPRESSURE_MAXIMUM_EVENTS, "1"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "5000"),
            (BACKPRESSURE_SAFE_REASON, "bounded local ingress pressure"),
        ]);
        assert!(Config::from_values(&reduce)
            .expect("mTLS Event reduction is valid")
            .backpressure
            .is_some());

        let mut pause = valid_workload_values();
        pause.extend([
            (
                EVIDENCE_UPLOAD_ROOT,
                "/var/lib/engram/evidence-sync-uploads",
            ),
            (
                EVIDENCE_UPLOAD_CAPABILITY,
                "fixture-upload-capability-that-is-at-least-thirty-two-bytes",
            ),
            (BACKPRESSURE_MODE, "pause-evidence"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "200"),
            (BACKPRESSURE_SAFE_REASON, "bounded local Evidence pressure"),
        ]);
        assert!(Config::from_values(&pause)
            .expect("mTLS Evidence pause is valid")
            .backpressure
            .is_some());

        let mut plaintext = valid_values();
        plaintext.extend([
            (BACKPRESSURE_MODE, "reduce-event-count"),
            (BACKPRESSURE_MAXIMUM_EVENTS, "1"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "5000"),
            (BACKPRESSURE_SAFE_REASON, "bounded local ingress pressure"),
        ]);
        assert_eq!(
            Config::from_values(&plaintext).err().as_deref(),
            Some("local backpressure requires complete workload TLS configuration")
        );
    }

    #[test]
    fn backpressure_configuration_rejects_partial_ambiguous_or_unavailable_effects() {
        let mut partial = valid_workload_values();
        partial.insert(BACKPRESSURE_MODE, "reduce-event-count");
        assert_eq!(
            Config::from_values(&partial).err().as_deref(),
            Some("local backpressure configuration must be complete")
        );

        let mut missing_count = valid_workload_values();
        missing_count.extend([
            (BACKPRESSURE_MODE, "reduce-event-count"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "5000"),
            (BACKPRESSURE_SAFE_REASON, "bounded local pressure"),
        ]);
        assert_eq!(
            Config::from_values(&missing_count).err().as_deref(),
            Some("reduce-event-count backpressure requires a maximum Event count")
        );

        let mut unknown = valid_workload_values();
        unknown.extend([
            (BACKPRESSURE_MODE, "drop-payloads"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "5000"),
            (BACKPRESSURE_SAFE_REASON, "bounded local pressure"),
        ]);
        assert_eq!(
            Config::from_values(&unknown).err().as_deref(),
            Some("local backpressure mode must be reduce-event-count or pause-evidence")
        );

        let mut ambiguous_pause = valid_workload_values();
        ambiguous_pause.extend([
            (BACKPRESSURE_MODE, "pause-evidence"),
            (BACKPRESSURE_MAXIMUM_EVENTS, "1"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "200"),
            (BACKPRESSURE_SAFE_REASON, "bounded local Evidence pressure"),
        ]);
        assert_eq!(
            Config::from_values(&ambiguous_pause).err().as_deref(),
            Some("pause-evidence backpressure forbids a maximum Event count")
        );

        let mut unavailable_pause = valid_workload_values();
        unavailable_pause.extend([
            (BACKPRESSURE_MODE, "pause-evidence"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "200"),
            (BACKPRESSURE_SAFE_REASON, "bounded local Evidence pressure"),
        ]);
        assert_eq!(
            Config::from_values(&unavailable_pause).err().as_deref(),
            Some("pause-evidence backpressure requires local Evidence upload configuration")
        );

        let mut non_reducing = valid_workload_values();
        non_reducing.extend([
            (BACKPRESSURE_MODE, "reduce-event-count"),
            (BACKPRESSURE_MAXIMUM_EVENTS, "64"),
            (BACKPRESSURE_LIFETIME_MILLISECONDS, "5000"),
            (BACKPRESSURE_SAFE_REASON, "bounded local pressure"),
        ]);
        assert_eq!(
            Config::from_values(&non_reducing).err().as_deref(),
            Some("local backpressure profile is invalid")
        );
    }

    #[tokio::test]
    async fn listener_wiring_binds_two_loopback_sockets_without_postgresql() {
        let config = Config::from_values(&valid_values()).expect("valid explicit local config");
        let (grpc, http) = bind_listeners(&config)
            .await
            .expect("both loopback listeners bind");

        assert!(grpc.local_addr().unwrap().ip().is_loopback());
        assert!(http.local_addr().unwrap().ip().is_loopback());
        assert_ne!(grpc.local_addr().unwrap(), http.local_addr().unwrap());
    }

    fn valid_values() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            (DATABASE_URL, "postgresql://engram@127.0.0.1/engram"),
            (GRPC_BIND, "127.0.0.1:0"),
            (HTTP_BIND, "[::1]:0"),
            (TENANT_ID, UUID7[0]),
            (SITE_ID, UUID7[1]),
            (PRINCIPAL_ID, UUID7[2]),
            (ROBOT_ID, UUID7[3]),
            (ROBOT_BOOT_ID, UUID7[4]),
            (PURPOSE, "fixture"),
        ])
    }

    fn valid_workload_values() -> HashMap<&'static str, &'static str> {
        let mut values = valid_values();
        values.extend([
            (TLS_CERTIFICATE, "/run/engram/hub.pem"),
            (TLS_PRIVATE_KEY, "/run/engram/hub-key.pem"),
            (TLS_CLIENT_CA, "/run/engram/bundle.pem"),
            (ROBOT_SPIFFE_ID, "spiffe://engram.example/robot/fixture"),
            (MAX_CERTIFICATE_LIFETIME_SECONDS, "3600"),
        ]);
        values
    }

    fn valid_presigned_values() -> HashMap<&'static str, &'static str> {
        let mut values = valid_values();
        values.extend([
            (
                PRESIGNED_EVIDENCE_MANIFEST,
                "/run/engram/evidence/presigned-catalog-manifest.json",
            ),
            (
                PRESIGNED_EVIDENCE_URL,
                "https://object-store.local/site-evidence/session.mcap?signature=secret",
            ),
            (PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS, "1800000000"),
            (
                PRESIGNED_EVIDENCE_CA_CERTIFICATE,
                "/run/engram/evidence/object-store-ca.pem",
            ),
            (PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS, "2500"),
            (
                EVIDENCE_CAPABILITY,
                "fixture-capability-that-is-at-least-thirty-two-bytes",
            ),
        ]);
        values
    }
}
