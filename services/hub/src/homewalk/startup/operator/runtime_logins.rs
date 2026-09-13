//! Explicit one-pair local credential provisioning, separate from product trust.
use super::{database, Error, Pin};
use postgres_protocol::{
    escape::{escape_identifier, escape_literal},
    password::scram_sha_256,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio_postgres::{Client, Config, NoTls, Transaction};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    contract_version: String,
    database: Pin,
    app_database: Pin,
    consent_database: Pin,
}

struct Credential {
    dsn: String,
    config: Config,
    sha256: [u8; 32],
}

/// A historical provisioning receipt, not current runtime or product authority.
#[derive(Serialize)]
pub struct LocalRuntimeLoginsReceipt {
    contract_version: &'static str,
    status: &'static str,
    provisioning_id: Uuid,
}

/// Create two new, distinct, audited runtime logins in an explicitly administered
/// local cluster. Exact retries verify retained identities; no adoption or rotation.
///
/// # Errors
/// Private pinned inputs, direct superuser, schema 42, safe isolated role catalogs,
/// actual separate credentials and loaded password authentication are required.
/// Commit/reconnection/output ambiguity requires retrying the same exact command.
pub async fn provision_runtime_logins(
    path: &Path,
    sha256: &str,
) -> Result<LocalRuntimeLoginsReceipt, Error> {
    let committing = AtomicBool::new(false);
    tokio::time::timeout(
        Duration::from_secs(30),
        provision(path, sha256, &committing),
    )
    .await
    .map_err(|_| {
        if committing.load(Ordering::Acquire) {
            Error::OutcomeUnknown
        } else {
            Error::Database
        }
    })?
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered private input, atomic credential commit and fresh authentication checks"
)]
async fn provision(
    path: &Path,
    sha256: &str,
    committing: &AtomicBool,
) -> Result<LocalRuntimeLoginsReceipt, Error> {
    let raw = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(65_536, true)
    .await
    .map_err(|_| Error::InvalidConfiguration)?;
    let request: Request = serde_json::from_slice(&raw).map_err(|_| Error::InvalidConfiguration)?;
    if request.contract_version != "engram.local-homewalk-runtime-logins/v1" {
        return Err(Error::InvalidConfiguration);
    }
    let admin = Credential::read(&request.database).await?;
    let app = Credential::read(&request.app_database).await?;
    let consent = Credential::read(&request.consent_database).await?;
    for credential in [&app, &consent] {
        if database::endpoint(&credential.config).map_err(|_| Error::InvalidConfiguration)?
            != database::endpoint(&admin.config).map_err(|_| Error::InvalidConfiguration)?
            || credential.config.get_dbname() != admin.config.get_dbname()
            || credential.config.get_user() == admin.config.get_user()
        {
            return Err(Error::InvalidConfiguration);
        }
    }
    let app_password = app
        .config
        .get_password()
        .ok_or(Error::InvalidConfiguration)?;
    let consent_password = consent
        .config
        .get_password()
        .ok_or(Error::InvalidConfiguration)?;
    if app.config.get_user() == consent.config.get_user()
        || scram_password(app_password) == scram_password(consent_password)
    {
        return Err(Error::InvalidConfiguration);
    }
    let mut client = connect(&admin.config).await?;
    let authority = client
        .query_one(
            "SELECT current_user=session_user,rolsuper FROM pg_roles WHERE rolname=session_user",
            &[],
        )
        .await
        .map_err(|_| Error::Database)?;
    if !authority.get::<_, bool>(0) || !authority.get::<_, bool>(1) {
        return Err(Error::AccessDenied);
    }
    // A trusted local cluster without additional query-audit hooks is required.
    // Set these before BEGIN: transaction sampling is latched at transaction start.
    // The binary installs no driver logger. Plaintext never enters SQL at all.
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
        .map_err(|_| Error::Database)?;
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
        .start()
        .await
        .map_err(|_| Error::Database)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended('engram.local-homewalk-runtime-logins/v1',0))",&[])
        .await.map_err(|_| Error::Database)?;
    validate_catalog(&tx).await?;
    let request_hash: [u8; 32] = Sha256::digest(&raw).into();
    let retained=tx.query_opt("SELECT provisioning_id,request_sha256,app_credential_sha256,consent_credential_sha256 FROM engram_meta.homewalk_runtime_logins",&[])
        .await.map_err(|_| Error::Database)?;
    let id = if let Some(row) = retained {
        if row.get::<_, Vec<u8>>(1) != request_hash
            || row.get::<_, Vec<u8>>(2) != app.sha256
            || row.get::<_, Vec<u8>>(3) != consent.sha256
        {
            return Err(Error::Conflict);
        }
        row.get(0)
    } else {
        create_pair(&tx, &app, &consent, &request_hash).await?
    };
    validate_catalog(&tx).await?;
    committing.store(true, Ordering::Release);
    tx.commit().await.map_err(|_| Error::OutcomeUnknown)?;
    // A successful connection alone may be HBA trust. Demand that each role
    // rejects the other role's password, then open both proper credentials.
    for (config, other_password) in [
        (&app.config, consent_password),
        (&consent.config, app_password),
    ] {
        refuse_password(config, other_password)
            .await
            .map_err(|_| Error::OutcomeUnknown)?;
    }
    let (_, app_identity) = database::connection(&app.dsn, false, true)
        .await
        .map_err(|_| Error::OutcomeUnknown)?;
    database::receiver(&consent.dsn, &app_identity)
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
    Ok(LocalRuntimeLoginsReceipt {
        contract_version: "engram.local-homewalk-runtime-logins-receipt/v1",
        status: "PROVISIONED",
        provisioning_id: id,
    })
}

impl Credential {
    async fn read(pin: &Pin) -> Result<Self, Error> {
        let raw = pin
            .read(8192, true)
            .await
            .map_err(|_| Error::InvalidConfiguration)?;
        let sha256 = Sha256::digest(&raw).into();
        let dsn = String::from_utf8(raw).map_err(|_| Error::InvalidConfiguration)?;
        let config =
            crate::events::local_database_config(&dsn).map_err(|_| Error::InvalidConfiguration)?;
        database::endpoint(&config).map_err(|_| Error::InvalidConfiguration)?;
        let user = config.get_user().ok_or(Error::InvalidConfiguration)?;
        let password = config.get_password().ok_or(Error::InvalidConfiguration)?;
        if config.get_dbname().is_none_or(str::is_empty)
            || config.get_options().is_some()
            || user.is_empty()
            || user.len() > 63
            || !user.as_bytes()[0].is_ascii_lowercase()
            || !user
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            || user.starts_with("pg_")
            || matches!(
                user,
                "engram_app" | "engram_owner" | "engram_readonly" | "engram_consent_receiver"
            )
            || password.is_empty()
            || password.len() > 1024
            || password.contains(&0)
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(Self {
            dsn,
            config,
            sha256,
        })
    }
}

async fn connect(config: &Config) -> Result<Client, Error> {
    let (client, connection) = config
        .connect(NoTls)
        .await
        .map_err(database::ConnectionError::from)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

// Match the locked postgres-protocol verifier and client: SASLprep when valid,
// otherwise the original bytes. Reuse their same locked normalization library.
fn scram_password(password: &[u8]) -> Vec<u8> {
    std::str::from_utf8(password)
        .ok()
        .and_then(|value| stringprep::saslprep(value).ok())
        .map_or_else(
            || password.to_vec(),
            |value| value.into_owned().into_bytes(),
        )
}

async fn refuse_password(config: &Config, password: &[u8]) -> Result<(), Error> {
    let mut wrong = config.clone();
    wrong.password(password);
    match wrong.connect(NoTls).await {
        Err(error) if error.code() == Some(&tokio_postgres::error::SqlState::INVALID_PASSWORD) => {
            Ok(())
        }
        _ => Err(Error::AccessDenied),
    }
}

async fn validate_catalog(tx: &Transaction<'_>) -> Result<(), Error> {
    let valid = tx
        .query_one(
            "SELECT engram_meta.homewalk_runtime_logins_valid(true)",
            &[],
        )
        .await
        .map_err(|_| Error::Database)?
        .get::<_, bool>(0);
    if valid {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}

async fn create_pair(
    tx: &Transaction<'_>,
    app: &Credential,
    consent: &Credential,
    request_hash: &[u8; 32],
) -> Result<Uuid, Error> {
    let names = [
        app.config.get_user().ok_or(Error::InvalidConfiguration)?,
        consent
            .config
            .get_user()
            .ok_or(Error::InvalidConfiguration)?,
    ];
    if tx
        .query_one(
            "SELECT EXISTS(SELECT FROM pg_roles WHERE rolname::text=ANY($1))",
            &[&&names[..]],
        )
        .await
        .map_err(|_| Error::Database)?
        .get::<_, bool>(0)
    {
        return Err(Error::Conflict);
    }
    for (credential, capability) in [(app, "engram_app"), (consent, "engram_consent_receiver")] {
        let name = escape_identifier(
            credential
                .config
                .get_user()
                .ok_or(Error::InvalidConfiguration)?,
        );
        let password = credential
            .config
            .get_password()
            .ok_or(Error::InvalidConfiguration)?;
        let verifier = scram_sha_256(password);
        let command=format!("CREATE ROLE {name} LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS PASSWORD {}; GRANT {capability} TO {name} WITH ADMIN FALSE, INHERIT FALSE, SET TRUE",escape_literal(&verifier));
        tx.batch_execute(&command).await.map_err(|error| {
            match error.code().map(tokio_postgres::error::SqlState::code) {
                Some("42710" | "23505") => Error::Conflict,
                _ => Error::Database,
            }
        })?;
    }
    let id = Uuid::now_v7();
    let inserted=tx.execute("INSERT INTO engram_meta.homewalk_runtime_logins
        (provisioning_id,request_sha256,app_credential_sha256,consent_credential_sha256,
        database_oid,database_name,cluster_identifier,app_login_oid,app_login,consent_login_oid,consent_login,
        app_role_oid,consent_role_oid,app_membership_oid,consent_membership_oid,grantor_oid,provisioner_oid,app_verifier_sha256,consent_verifier_sha256)
        SELECT $1,$2,$3,$4,d.oid,d.datname,c.system_identifier::text,a.oid,a.rolname,r.oid,r.rolname,
        ma.roleid,mr.roleid,ma.oid,mr.oid,ma.grantor,p.oid,digest(a.rolpassword,'sha256'),digest(r.rolpassword,'sha256')
        FROM pg_database d,pg_control_system() c,pg_authid a,pg_authid r,pg_auth_members ma,pg_auth_members mr,pg_roles p
        WHERE d.datname=current_database() AND a.rolname=$5 AND r.rolname=$6 AND p.rolname=session_user
          AND ma.member=a.oid AND mr.member=r.oid AND ma.grantor=mr.grantor",
        &[&id,&&request_hash[..],&&app.sha256[..],&&consent.sha256[..],&names[0],&names[1]])
        .await.map_err(|_| Error::Database)?;
    if inserted != 1 {
        return Err(Error::Conflict);
    }
    Ok(id)
}
