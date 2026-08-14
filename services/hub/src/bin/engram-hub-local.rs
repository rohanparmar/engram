#![forbid(unsafe_code)]

//! Explicitly local-development-only M1-006 gRPC and HTTP listener.

use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;
use std::sync::Arc;

use engram_core::event::evidence_object_schema_registration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{AppendEvents, TrustedEventScope};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::CompositeEngramMemoryService;
use engram_hub::http::events::router as http_router;
use engram_hub::site_append::SiteEventBatchSink;
use engram_hub::sync::postgres::LocalSyncScope;
use engram_hub::sync::service::LocalSyncHandler;
use engram_hub::sync::state::TrustedSyncScope;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio_postgres::config::Host;
use tokio_postgres::Config as PostgresConfig;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::Server;
use uuid::Uuid;

const DATABASE_URL: &str = "ENGRAM_HUB_LOCAL_DATABASE_URL";
const GRPC_BIND: &str = "ENGRAM_HUB_LOCAL_GRPC_BIND";
const HTTP_BIND: &str = "ENGRAM_HUB_LOCAL_HTTP_BIND";
const TENANT_ID: &str = "ENGRAM_HUB_LOCAL_TENANT_ID";
const SITE_ID: &str = "ENGRAM_HUB_LOCAL_SITE_ID";
const PRINCIPAL_ID: &str = "ENGRAM_HUB_LOCAL_PRINCIPAL_ID";
const ROBOT_ID: &str = "ENGRAM_HUB_LOCAL_ROBOT_ID";
const ROBOT_BOOT_ID: &str = "ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID";
const PURPOSE: &str = "ENGRAM_HUB_LOCAL_PURPOSE";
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
        Ok(Self {
            database_url,
            grpc_bind,
            http_bind,
            scope,
            sync_scope,
        })
    }

    #[cfg(test)]
    fn from_values(values: &std::collections::HashMap<&str, &str>) -> Result<Self, String> {
        Self::from_reader(|name| values.get(name).map(|value| (*value).to_owned()))
    }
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
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into())
        .map_err(|_| "bundled Draft source-admission policy is invalid".to_owned())?;
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let sink = SiteEventBatchSink::open_local_candidate(
        &config.database_url,
        config.scope.clone(),
        registrations,
        policy,
    )
    .await
    .map_err(|_| "local-development Site Event sink could not open".to_owned())?;
    let (grpc_listener, http_listener) = bind_listeners(&config).await?;
    let grpc_address = grpc_listener
        .local_addr()
        .map_err(|_| "gRPC listener address is unavailable".to_owned())?;
    let http_address = http_listener
        .local_addr()
        .map_err(|_| "HTTP listener address is unavailable".to_owned())?;
    let append = Arc::new(AppendEvents::new(sink));
    let grpc = GrpcAppendEvents::new(Arc::clone(&append), config.scope.clone()).into_server();
    let grpc = CompositeEngramMemoryService::new(
        grpc,
        LocalSyncHandler::new(
            config.database_url.clone(),
            config.sync_scope.clone(),
            registrations,
            POLICY,
        ),
    );
    let http = http_router(append, config.scope);
    let (shutdown_tx, _) = broadcast::channel(1);
    let grpc_shutdown = shutdown_tx.subscribe();
    let http_shutdown = shutdown_tx.subscribe();

    eprintln!("warning=local-development-only authentication=absent tls=absent");
    println!("grpc=http://{grpc_address}");
    println!("http=http://{http_address}");

    tokio::try_join!(
        async {
            Server::builder()
                .add_service(grpc)
                .serve_with_incoming_shutdown(
                    TcpListenerStream::new(grpc_listener),
                    await_shutdown(grpc_shutdown),
                )
                .await
                .map_err(|_| "gRPC listener failed".to_owned())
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

async fn bind_listeners(config: &Config) -> Result<(TcpListener, TcpListener), String> {
    let grpc = TcpListener::bind(config.grpc_bind)
        .await
        .map_err(|_| "gRPC loopback bind failed".to_owned())?;
    let http = TcpListener::bind(config.http_bind)
        .await
        .map_err(|_| "HTTP loopback bind failed".to_owned())?;
    Ok((grpc, http))
}

async fn await_shutdown(mut receiver: broadcast::Receiver<()>) {
    let _ = receiver.recv().await;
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const UUID7: [&str; 5] = [
        "01989abc-0000-7000-8000-000000000002",
        "01989abc-0000-7000-8000-000000000003",
        "01989abc-0000-7000-8000-000000000004",
        "01989abc-0000-7000-8000-000000000005",
        "01989abc-0000-7000-8000-000000000006",
    ];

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
