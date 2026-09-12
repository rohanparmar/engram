//! Read-only startup checks. Never provision roles, policy, sources or consent.

use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use std::net::SocketAddr;
use tokio_postgres::config::Host;
use tokio_postgres::{Client, NoTls};

use super::{super::admission::LocalHomewalkContext, Error};
use crate::events::{
    local_database_config, require_current_local_candidate, scope_transaction, SiteEventContext,
    SiteEventLedgerError,
};

pub(super) struct Identity {
    database: String,
    server_address: Option<String>,
    server_port: Option<i32>,
    login: String,
    endpoint: Option<SocketAddr>,
}

pub(super) enum ConnectionError {
    InvalidConfiguration,
    AccessDenied,
    Unavailable,
}

impl From<tokio_postgres::Error> for ConnectionError {
    fn from(error: tokio_postgres::Error) -> Self {
        match error.code().map(tokio_postgres::error::SqlState::code) {
            Some("28000" | "28P01" | "42501") => Self::AccessDenied,
            _ => Self::Unavailable,
        }
    }
}

pub(super) async fn app(
    database_url: &str,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    native: bool,
) -> Result<Identity, ConnectionError> {
    let (mut client, identity) = connection(database_url, false, native).await?;
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(ConnectionError::from)?;
    let scope = SiteEventContext::new(
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    )
    .map_err(|_| ConnectionError::InvalidConfiguration)?;
    scope_transaction(&tx, &scope)
        .await
        .map_err(|_| ConnectionError::Unavailable)?;
    require_current_local_candidate(&tx, &scope, policy)
        .await
        .map_err(|error| match error {
            SiteEventLedgerError::PolicyAuthorityUnavailable
            | SiteEventLedgerError::InvalidStoredState => ConnectionError::AccessDenied,
            _ => ConnectionError::Unavailable,
        })?;
    let row = tx.query_one("SELECT exact_policy FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2", &[&context.tenant_id(), &context.site_id()]).await.map_err(ConnectionError::from)?;
    if row.get::<_, Vec<u8>>(0) != policy.exact_bytes() {
        return Err(ConnectionError::AccessDenied);
    }
    tx.commit().await.map_err(ConnectionError::from)?;
    Ok(identity)
}

pub(super) async fn receiver(database_url: &str, app: &Identity) -> Result<(), Error> {
    let (_, receiver) = connection(database_url, true, true)
        .await
        .map_err(|_| Error)?;
    if receiver.login == app.login
        || receiver.database != app.database
        || receiver.server_address != app.server_address
        || receiver.server_port != app.server_port
        || receiver.endpoint != app.endpoint
    {
        return Err(Error);
    }
    Ok(())
}

pub(super) async fn connection(
    database_url: &str,
    receiver: bool,
    tcp: bool,
) -> Result<(Client, Identity), ConnectionError> {
    let config =
        local_database_config(database_url).map_err(|_| ConnectionError::InvalidConfiguration)?;
    let endpoint = if tcp {
        Some(endpoint(&config).map_err(|_| ConnectionError::InvalidConfiguration)?)
    } else {
        None
    };
    let (client, connection) = config.connect(NoTls).await.map_err(ConnectionError::from)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let row = client.query_one("SELECT current_database(),inet_server_addr()::text,inet_server_port(),session_user::text,
        current_user=session_user,
        pg_has_role(session_user,'engram_app','MEMBER'),
        pg_has_role(session_user,'engram_consent_receiver','MEMBER'),
        EXISTS (SELECT 1 FROM pg_roles r WHERE pg_has_role(session_user,r.oid,'MEMBER') AND
          (r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR r.rolname='engram_owner' OR left(r.rolname,3)='pg_'))", &[]).await.map_err(ConnectionError::from)?;
    if !row.get::<_, bool>(4)
        || row.get::<_, bool>(7)
        || row.get::<_, bool>(5) == receiver
        || row.get::<_, bool>(6) != receiver
    {
        return Err(ConnectionError::AccessDenied);
    }
    let identity = Identity {
        database: row.get(0),
        server_address: row.get(1),
        server_port: row.get(2),
        login: row.get(3),
        endpoint,
    };
    if tcp && (identity.server_address.is_none() || identity.server_port.is_none()) {
        return Err(ConnectionError::InvalidConfiguration);
    }
    Ok((client, identity))
}

pub(super) fn endpoint(config: &tokio_postgres::Config) -> Result<SocketAddr, Error> {
    let ([Host::Tcp(host)], [port]) = (config.get_hosts(), config.get_ports()) else {
        return Err(Error);
    };
    let address: std::net::IpAddr = host.parse().map_err(|_| Error)?;
    if !address.is_loopback()
        || *port == 0
        || !matches!(config.get_hostaddrs(), [] | [_])
        || config.get_hostaddrs().iter().any(|value| *value != address)
    {
        return Err(Error);
    }
    // Both configured socket and observed database identity must agree. Docker
    // namespaces may report identical internal addresses for different servers.
    Ok(SocketAddr::new(address, *port))
}
