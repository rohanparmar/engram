#![forbid(unsafe_code)]

//! Explicitly local-development-only M1-006 gRPC and HTTP listener.

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use engram_core::event::evidence_object_schema_registration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{AppendEvents, TrustedEventScope};
use engram_hub::evidence::load_local_site_mcap_catalog;
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::CompositeEngramMemoryService;
use engram_hub::http::events::router as http_router;
use engram_hub::http::evidence::router as evidence_http_router;
use engram_hub::site_append::SiteEventBatchSink;
use engram_hub::sync::postgres::LocalSyncScope;
use engram_hub::sync::service::LocalSyncHandler;
use engram_hub::sync::state::TrustedSyncScope;
use engram_hub::sync::workload_identity::AuthenticatedSyncHandler;
use engram_identity::{
    read_bounded_pem_file, validate_certificate_pem_lifetime, CertificateWorkloadAuthorizer,
    RobotWorkloadScope, WorkloadRegistration, WorkloadRevocations,
};
use engram_mcap_adapter::IndexLimits;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, Semaphore};
use tokio_postgres::config::Host;
use tokio_postgres::Config as PostgresConfig;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::{Certificate, Identity, Server, ServerTlsConfig};
use uuid::Uuid;

const DATABASE_URL: &str = "ENGRAM_HUB_LOCAL_DATABASE_URL";
const GRPC_BIND: &str = "ENGRAM_HUB_LOCAL_GRPC_BIND";
const HTTP_BIND: &str = "ENGRAM_HUB_LOCAL_HTTP_BIND";
const EVIDENCE_MANIFEST: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST";
const EVIDENCE_ROOT: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_ROOT";
const EVIDENCE_CAPABILITY: &str = "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY";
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
const CREDENTIAL_READ_TIMEOUT: Duration = Duration::from_secs(2);
const MAXIMUM_OUTSTANDING_CREDENTIAL_READS: usize = 3;
static CREDENTIAL_READ_PERMITS: Semaphore =
    Semaphore::const_new(MAXIMUM_OUTSTANDING_CREDENTIAL_READS);
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

struct Config {
    database_url: String,
    grpc_bind: SocketAddr,
    http_bind: SocketAddr,
    scope: TrustedEventScope,
    sync_scope: LocalSyncScope,
    workload_tls: Option<HubWorkloadTlsConfig>,
    local_evidence: Option<LocalEvidenceConfig>,
}

struct LocalEvidenceConfig {
    manifest_path: PathBuf,
    evidence_root: PathBuf,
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
        Self::from_reader(|name| std::env::var(name).ok())
    }

    fn from_reader(mut read: impl FnMut(&str) -> Option<String>) -> Result<Self, String> {
        let database_url = required(&mut read, DATABASE_URL)?;
        validate_local_database_url(&database_url)?;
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
        let local_evidence = local_evidence_config(&mut read)?;
        Ok(Self {
            database_url,
            grpc_bind,
            http_bind,
            scope,
            sync_scope,
            workload_tls,
            local_evidence,
        })
    }

    #[cfg(test)]
    fn from_values(values: &std::collections::HashMap<&str, &str>) -> Result<Self, String> {
        Self::from_reader(|name| values.get(name).map(|value| (*value).to_owned()))
    }
}

fn local_evidence_config(
    read: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<LocalEvidenceConfig>, String> {
    let manifest = read(EVIDENCE_MANIFEST);
    let root = read(EVIDENCE_ROOT);
    let capability = read(EVIDENCE_CAPABILITY);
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
    if !(32..=256).contains(&capability.len())
        || !capability.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return Err("local evidence capability is invalid".to_owned());
    }
    Ok(Some(LocalEvidenceConfig {
        manifest_path,
        evidence_root,
        capability,
    }))
}

#[tokio::main]
async fn main() {
    if let Err(message) = run().await {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_environment()?;
    let policy = local_source_admission_policy()?;
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let sink = SiteEventBatchSink::open_local_candidate(
        &config.database_url,
        config.scope.clone(),
        registrations,
        policy,
    )
    .await
    .map_err(|_| "local-development Site Event sink could not open".to_owned())?;
    let local_evidence_http = build_local_evidence_http(&config).await?;
    let (grpc_listener, http_listener) = bind_listeners(&config).await?;
    let grpc_address = listener_address(&grpc_listener, "gRPC")?;
    let http_address = listener_address(&http_listener, "HTTP")?;
    let append = Arc::new(AppendEvents::new(sink));
    let mut http = http_router(Arc::clone(&append), config.scope.clone());
    if let Some(evidence) = local_evidence_http {
        http = http.merge(evidence);
    }
    let (shutdown_tx, _) = broadcast::channel(1);
    let (grpc_shutdown, http_shutdown) = (shutdown_tx.subscribe(), shutdown_tx.subscribe());
    let grpc_task = if let Some(tls) = config.workload_tls {
        let scope = workload_scope(&config.sync_scope)?;
        let (server_tls, authorizer) = load_workload_tls(&tls, scope).await?;
        let fallback =
            GrpcAppendEvents::new(Arc::clone(&append), config.scope.clone()).into_server();
        let handler = LocalSyncHandler::new(
            config.database_url.clone(),
            config.sync_scope.clone(),
            registrations,
            POLICY,
        );
        let service = CompositeEngramMemoryService::new(
            fallback,
            AuthenticatedSyncHandler::new(handler, authorizer, scope),
        );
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
        let service = CompositeEngramMemoryService::new(
            fallback,
            LocalSyncHandler::new(
                config.database_url.clone(),
                config.sync_scope.clone(),
                registrations,
                POLICY,
            ),
        );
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

fn local_source_admission_policy() -> Result<SourceAdmissionPolicySnapshot, String> {
    SourceAdmissionPolicySnapshot::compile(POLICY.into())
        .map_err(|_| "bundled Draft source-admission policy is invalid".to_owned())
}

async fn build_local_evidence_http(config: &Config) -> Result<Option<axum::Router>, String> {
    let Some(local_evidence) = config.local_evidence.as_ref() else {
        return Ok(None);
    };
    let catalog = load_local_site_mcap_catalog(
        &config.database_url,
        &config.scope,
        &local_evidence.manifest_path,
        &local_evidence.evidence_root,
        prototype_evidence_limits(),
    )
    .await
    .map_err(|_| "local evidence catalog could not open".to_owned())?;
    evidence_http_router(Arc::new(catalog), &local_evidence.capability)
        .map(Some)
        .map_err(|_| "local evidence HTTP configuration is invalid".to_owned())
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
        assert!(config.local_evidence.is_none());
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
        let evidence = config
            .local_evidence
            .expect("local evidence configuration is present");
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
}
