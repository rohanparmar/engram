//! Explicit local database credentials, separate from mission/source authority.

use std::{
    net::IpAddr,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use postgres_protocol::{
    escape::{escape_identifier, escape_literal},
    password::scram_sha_256,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::task::JoinSet;
use tokio_postgres::{config::Host, Client, Config, NoTls, Transaction};
use uuid::Uuid;

type Error = LocalDatabaseError;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: String,
    setup_url: String,
    database_url: String,
    reserved_consent_url: String,
}

struct Credential {
    config: Config,
    sha256: [u8; 32],
}

#[derive(Serialize)]
struct Receipt {
    schema_version: &'static str,
    status: &'static str,
    provisioning_id: Uuid,
}

/// Stable diagnostics never include credentials or server debug text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalDatabaseError {
    InvalidArgument,
    AccessDenied,
    Conflict,
    DatabaseUnavailable,
    OutcomeUnknown,
}

impl std::fmt::Display for LocalDatabaseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for LocalDatabaseError {}

/// Provision the existing canonical private login pair from retained stdin bytes.
///
/// # Errors
/// Invalid inputs, unauthorized administration, catalog conflicts or unavailable
/// storage refuse. An ambiguous commit requires retrying the original bytes.
/// The 30-second operation owns every connection task, including on cancellation.
/// Input is private retained launcher data; output is historical setup evidence,
/// never mission authority, source admission, policy approval or consent.
pub async fn provision_json(input: &[u8]) -> Result<Vec<u8>, LocalDatabaseError> {
    let mut connections = JoinSet::new();
    let committing = AtomicBool::new(false);
    let result = tokio::time::timeout(
        Duration::from_secs(30),
        provision(input, &mut connections, &committing),
    )
    .await
    .unwrap_or_else(|_| {
        Err(if committing.load(Ordering::Acquire) {
            Error::OutcomeUnknown
        } else {
            Error::DatabaseUnavailable
        })
    });
    connections.shutdown().await;
    result
}

async fn provision(
    input: &[u8],
    connections: &mut JoinSet<()>,
    committing: &AtomicBool,
) -> Result<Vec<u8>, Error> {
    if input.is_empty() || input.len() > 65_536 {
        return Err(Error::InvalidArgument);
    }
    let request: Request = serde_json::from_slice(input).map_err(|_| Error::InvalidArgument)?;
    if request.schema_version != "engram.swarm-demo/local-database.v1" {
        return Err(Error::InvalidArgument);
    }
    let admin = Credential::parse(&request.setup_url)?;
    let app = Credential::parse(&request.database_url)?;
    let reserved = Credential::parse(&request.reserved_consent_url)?;
    for credential in [&app, &reserved] {
        if endpoint(&credential.config)? != endpoint(&admin.config)?
            || credential.config.get_dbname() != admin.config.get_dbname()
            || credential.config.get_user() == admin.config.get_user()
        {
            return Err(Error::InvalidArgument);
        }
    }
    let app_password = app.password()?;
    let reserved_password = reserved.password()?;
    if app.name()? == reserved.name()?
        || normalized_password(app_password) == normalized_password(reserved_password)
    {
        return Err(Error::InvalidArgument);
    }
    let mut client = connect(&admin.config, connections).await?;
    let authority = client
        .query_one(
            "SELECT current_user=session_user,rolsuper FROM pg_roles WHERE rolname=session_user",
            &[],
        )
        .await
        .map_err(|_| Error::DatabaseUnavailable)?;
    if !authority.get::<_, bool>(0) || !authority.get::<_, bool>(1) {
        return Err(Error::AccessDenied);
    }
    // The operator owns this local cluster and its audit extensions. Plaintext
    // passwords never enter SQL; disable built-in query logging before BEGIN
    // (transaction sampling is latched there) and before generating verifiers.
    client
        .batch_execute(
            "SET log_statement='none'; SET log_duration=off;
        SET log_min_duration_statement=-1; SET log_min_duration_sample=-1;
        SET log_transaction_sample_rate=0; SET log_min_error_statement='panic';
        SET log_parameter_max_length=0; SET log_parameter_max_length_on_error=0;
        SET track_activities=off; SET search_path=pg_catalog,public;
        SET lock_timeout='3s'; SET statement_timeout='5s'",
        )
        .await
        .map_err(|_| Error::DatabaseUnavailable)?;
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
        .start()
        .await
        .map_err(|_| Error::DatabaseUnavailable)?;
    // Migration 0042 has one existing audit owner. Share its lock identity;
    // there is no second swarm credential table or legacy runtime invocation.
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended('engram.local-homewalk-runtime-logins/v1',0))", &[])
        .await.map_err(|_| Error::DatabaseUnavailable)?;
    validate_catalog(&tx).await?;
    let request_hash: [u8; 32] = Sha256::digest(input).into();
    let retained = tx.query_opt("SELECT provisioning_id,request_sha256,app_credential_sha256,consent_credential_sha256 FROM engram_meta.homewalk_runtime_logins", &[])
        .await.map_err(|_| Error::DatabaseUnavailable)?;
    let id = if let Some(row) = retained {
        if row.get::<_, Vec<u8>>(1) != request_hash
            || row.get::<_, Vec<u8>>(2) != app.sha256
            || row.get::<_, Vec<u8>>(3) != reserved.sha256
        {
            return Err(Error::Conflict);
        }
        row.get(0)
    } else {
        create_pair(&tx, &app, &reserved, &request_hash).await?
    };
    validate_catalog(&tx).await?;
    committing.store(true, Ordering::Release);
    tx.commit().await.map_err(|_| Error::OutcomeUnknown)?;
    verify_credentials(&app, &reserved, connections)
        .await
        .map_err(|_| Error::OutcomeUnknown)?;
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(|_| Error::OutcomeUnknown)?;
    validate_catalog(&tx)
        .await
        .map_err(|_| Error::OutcomeUnknown)?;
    tx.commit().await.map_err(|_| Error::OutcomeUnknown)?;
    serde_json::to_vec(&Receipt {
        schema_version: "engram.swarm-demo/local-database-receipt.v1",
        status: "PROVISIONED",
        provisioning_id: id,
    })
    .map_err(|_| Error::OutcomeUnknown)
}

impl Credential {
    fn parse(dsn: &str) -> Result<Self, Error> {
        if dsn.is_empty() || dsn.len() > 8192 {
            return Err(Error::InvalidArgument);
        }
        let config =
            crate::events::local_database_config(dsn).map_err(|_| Error::InvalidArgument)?;
        endpoint(&config)?;
        let credential = Self {
            config,
            sha256: Sha256::digest(dsn.as_bytes()).into(),
        };
        let name = credential.name()?;
        let password = credential.password()?;
        if credential.config.get_dbname().is_none_or(str::is_empty)
            || credential.config.get_options().is_some()
            || name.is_empty()
            || name.len() > 63
            || !name.as_bytes()[0].is_ascii_lowercase()
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            || name.starts_with("pg_")
            || matches!(
                name,
                "engram_owner" | "engram_app" | "engram_readonly" | "engram_consent_receiver"
            )
            || password.is_empty()
            || password.len() > 1024
            || password.contains(&0)
        {
            return Err(Error::InvalidArgument);
        }
        Ok(credential)
    }

    fn name(&self) -> Result<&str, Error> {
        self.config.get_user().ok_or(Error::InvalidArgument)
    }

    fn password(&self) -> Result<&[u8], Error> {
        self.config.get_password().ok_or(Error::InvalidArgument)
    }
}

fn endpoint(config: &Config) -> Result<(IpAddr, u16), Error> {
    let ([Host::Tcp(host)], [port]) = (config.get_hosts(), config.get_ports()) else {
        return Err(Error::InvalidArgument);
    };
    let address = host.parse::<IpAddr>().map_err(|_| Error::InvalidArgument)?;
    if !address.is_loopback()
        || *port == 0
        || !(config.get_hostaddrs().is_empty() || config.get_hostaddrs() == [address])
    {
        return Err(Error::InvalidArgument);
    }
    Ok((address, *port))
}

// Use the same normalization library/behavior as locked postgres-protocol.
fn normalized_password(password: &[u8]) -> Vec<u8> {
    std::str::from_utf8(password)
        .ok()
        .and_then(|value| stringprep::saslprep(value).ok())
        .map_or_else(
            || password.to_vec(),
            |value| value.into_owned().into_bytes(),
        )
}

async fn connect(config: &Config, connections: &mut JoinSet<()>) -> Result<Client, Error> {
    let (client, connection) = config.connect(NoTls).await.map_err(|error| {
        if error.code() == Some(&tokio_postgres::error::SqlState::INVALID_PASSWORD) {
            Error::AccessDenied
        } else {
            Error::DatabaseUnavailable
        }
    })?;
    connections.spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

async fn verify_credentials(
    app: &Credential,
    reserved: &Credential,
    connections: &mut JoinSet<()>,
) -> Result<(), Error> {
    let mut identity = None;
    for (credential, other, app_role) in [(app, reserved, true), (reserved, app, false)] {
        // A correct password alone cannot rule out HBA trust. Demand actual
        // INVALID_PASSWORD for the other separately normalized credential.
        let mut wrong = credential.config.clone();
        wrong.password(other.password()?);
        match wrong.connect(NoTls).await {
            Err(error)
                if error.code() == Some(&tokio_postgres::error::SqlState::INVALID_PASSWORD) => {}
            _ => return Err(Error::AccessDenied),
        }
        let client = connect(&credential.config, connections).await?;
        let row = client.query_one("SELECT current_database(),inet_server_addr()::text,inet_server_port(),session_user::text,
            current_user=session_user,pg_has_role(session_user,'engram_app','MEMBER'),pg_has_role(session_user,'engram_consent_receiver','MEMBER'),
            EXISTS(SELECT 1 FROM pg_roles r WHERE pg_has_role(session_user,r.oid,'MEMBER') AND
            (r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR r.rolname='engram_owner' OR left(r.rolname,3)='pg_'))", &[])
            .await.map_err(|_| Error::DatabaseUnavailable)?;
        let current = (
            row.get::<_, String>(0),
            row.get::<_, String>(1),
            row.get::<_, i32>(2),
        );
        if Some(current.0.as_str()) != credential.config.get_dbname()
            || row.get::<_, String>(3) != credential.name()?
            || !row.get::<_, bool>(4)
            || row.get::<_, bool>(5) != app_role
            || row.get::<_, bool>(6) == app_role
            || row.get::<_, bool>(7)
            || identity
                .as_ref()
                .is_some_and(|previous| previous != &current)
        {
            return Err(Error::AccessDenied);
        }
        identity = Some(current);
    }
    Ok(())
}

async fn validate_catalog(tx: &Transaction<'_>) -> Result<(), Error> {
    if tx
        .query_one(
            "SELECT engram_meta.homewalk_runtime_logins_valid(true)",
            &[],
        )
        .await
        .map_err(|_| Error::DatabaseUnavailable)?
        .get::<_, bool>(0)
    {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}

async fn create_pair(
    tx: &Transaction<'_>,
    app: &Credential,
    reserved: &Credential,
    request_hash: &[u8; 32],
) -> Result<Uuid, Error> {
    let names = [app.name()?, reserved.name()?];
    if tx
        .query_one(
            "SELECT EXISTS(SELECT FROM pg_roles WHERE rolname::text=ANY($1))",
            &[&&names[..]],
        )
        .await
        .map_err(|_| Error::DatabaseUnavailable)?
        .get::<_, bool>(0)
    {
        return Err(Error::Conflict);
    }
    for (credential, capability) in [(app, "engram_app"), (reserved, "engram_consent_receiver")] {
        let name = escape_identifier(credential.name()?);
        let verifier = scram_sha_256(credential.password()?);
        let command = format!("CREATE ROLE {name} LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS PASSWORD {}; GRANT {capability} TO {name} WITH ADMIN FALSE, INHERIT FALSE, SET TRUE", escape_literal(&verifier));
        tx.batch_execute(&command).await.map_err(|error| {
            match error.code().map(tokio_postgres::error::SqlState::code) {
                Some("42710" | "23505") => Error::Conflict,
                _ => Error::DatabaseUnavailable,
            }
        })?;
    }
    let id = Uuid::now_v7();
    let inserted = tx.execute("INSERT INTO engram_meta.homewalk_runtime_logins
        (provisioning_id,request_sha256,app_credential_sha256,consent_credential_sha256,
        database_oid,database_name,cluster_identifier,app_login_oid,app_login,consent_login_oid,consent_login,
        app_role_oid,consent_role_oid,app_membership_oid,consent_membership_oid,grantor_oid,provisioner_oid,app_verifier_sha256,consent_verifier_sha256)
        SELECT $1,$2,$3,$4,d.oid,d.datname,c.system_identifier::text,a.oid,a.rolname,r.oid,r.rolname,
        ma.roleid,mr.roleid,ma.oid,mr.oid,ma.grantor,p.oid,digest(a.rolpassword,'sha256'),digest(r.rolpassword,'sha256')
        FROM pg_database d,pg_control_system() c,pg_authid a,pg_authid r,pg_auth_members ma,pg_auth_members mr,pg_roles p
        WHERE d.datname=current_database() AND a.rolname=$5 AND r.rolname=$6 AND p.rolname=session_user
          AND ma.member=a.oid AND mr.member=r.oid AND ma.grantor=mr.grantor",
        &[&id, &&request_hash[..], &&app.sha256[..], &&reserved.sha256[..], &names[0], &names[1]])
        .await.map_err(|_| Error::DatabaseUnavailable)?;
    if inserted != 1 {
        return Err(Error::Conflict);
    }
    Ok(id)
}
