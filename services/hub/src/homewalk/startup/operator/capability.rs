//! Explicit local grants through the existing current-use/revocation owner.
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use engram_core::homewalk_review_inputs::reviewed_source_schema_registrations;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt as _;
use uuid::Uuid;

use super::{database, source_policy, uuid, Error, Pin};
use crate::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionError, HomewalkAdmissionStore, SourceRole,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Issue {
    contract_version: String,
    source_configuration: Pin,
    actor_id: String,
    source_role: String,
    capability_kind: String,
    ttl_ms: u64,
    capability_file: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Revoke {
    contract_version: String,
    source_configuration: Pin,
    grant_id: String,
}

/// Nonsecret canonical grant identity; the token is only in the private file.
#[derive(Serialize)]
pub struct LocalCapabilityReceipt {
    contract_version: &'static str,
    status: &'static str,
    grant_id: Uuid,
    actor_id: Uuid,
    source_role: String,
    capability_kind: String,
    expires_at: String,
}

/// Idempotent canonical withdrawal, not deletion of grant history.
#[derive(Serialize)]
pub struct LocalRevocationReceipt {
    contract_version: &'static str,
    status: &'static str,
    grant_id: Uuid,
}

/// Issue one bounded grant to an existing actor and create its private token file.
/// No consent or source policy is implicitly installed; existing files are refused.
///
/// # Errors
/// Refuses invalid configuration, unavailable current policy/role, reused output
/// paths and storage failures. An interrupted issuance can leave an empty file;
/// grant expiry remains the bound if the process cannot complete revocation.
pub async fn issue_capability(path: &Path, sha256: &str) -> Result<LocalCapabilityReceipt, Error> {
    tokio::time::timeout(Duration::from_secs(15), issue(path, sha256))
        .await
        .map_err(|_| Error::Database)?
}

async fn issue(path: &Path, sha256: &str) -> Result<LocalCapabilityReceipt, Error> {
    let raw = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(1_048_576, true)
    .await
    .map_err(|_| Error::InvalidConfiguration)?;
    let config: Issue = serde_json::from_slice(&raw).map_err(|_| Error::InvalidConfiguration)?;
    if config.contract_version != "engram.local-homewalk-capability-issue/v1"
        || !(1..=86_400_000).contains(&config.ttl_ms)
    {
        return Err(Error::InvalidConfiguration);
    }
    let actor = uuid(&config.actor_id)?;
    let role = SourceRole::from_str(&config.source_role)
        .filter(|role| *role != SourceRole::Simulator)
        .ok_or(Error::InvalidConfiguration)?;
    let kind = match config.capability_kind.as_str() {
        "IMPORT" => CapabilityKind::Import,
        "REVIEW" => CapabilityKind::Review,
        "EVIDENCE_READ" => CapabilityKind::EvidenceRead,
        "MEMORY_READ" => CapabilityKind::MemoryRead,
        _ => return Err(Error::InvalidConfiguration),
    };
    if !kind.allows_role(role) {
        return Err(Error::AccessDenied);
    }
    super::super::pins::path(&config.capability_file).map_err(|_| Error::InvalidConfiguration)?;
    let mut store = open(&config.source_configuration).await?;
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    #[cfg(not(unix))]
    return Err(Error::InvalidConfiguration);
    let mut file = options
        .open(&config.capability_file)
        .await
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::AlreadyExists => Error::Conflict,
            std::io::ErrorKind::PermissionDenied => Error::AccessDenied,
            _ => Error::Database,
        })?;
    let grant = store
        .issue(actor, role, kind, Duration::from_millis(config.ttl_ms))
        .await
        .map_err(admission_error)?;
    let token = grant.secret().expose_header();
    if file.write_all(token.as_bytes()).await.is_err()
        || file.flush().await.is_err()
        || file.sync_all().await.is_err()
    {
        let _ = store.revoke(grant.grant_id()).await;
        return Err(Error::Database);
    }
    Ok(LocalCapabilityReceipt {
        contract_version: "engram.local-homewalk-capability-receipt/v1",
        status: "CAPABILITY_ISSUED",
        grant_id: grant.grant_id(),
        actor_id: actor,
        source_role: config.source_role,
        capability_kind: config.capability_kind,
        expires_at: grant
            .expires_at()
            .to_rfc3339_opts(chrono::SecondsFormat::Nanos, true),
    })
}

/// Append the existing canonical revocation and serialize with in-flight use.
///
/// # Errors
/// Refuses unknown/wrong-scope grants, absent policy, invalid configuration or
/// unavailable storage. Repeating the same scoped grant ID succeeds unchanged.
pub async fn revoke_capability(path: &Path, sha256: &str) -> Result<LocalRevocationReceipt, Error> {
    tokio::time::timeout(Duration::from_secs(15), revoke(path, sha256))
        .await
        .map_err(|_| Error::Database)?
}

async fn revoke(path: &Path, sha256: &str) -> Result<LocalRevocationReceipt, Error> {
    let raw = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(1_048_576, true)
    .await
    .map_err(|_| Error::InvalidConfiguration)?;
    let config: Revoke = serde_json::from_slice(&raw).map_err(|_| Error::InvalidConfiguration)?;
    if config.contract_version != "engram.local-homewalk-capability-revoke/v1" {
        return Err(Error::InvalidConfiguration);
    }
    let grant_id = uuid(&config.grant_id)?;
    let mut store = open(&config.source_configuration).await?;
    store.revoke(grant_id).await.map_err(admission_error)?;
    Ok(LocalRevocationReceipt {
        contract_version: "engram.local-homewalk-capability-revocation-receipt/v1",
        status: "CAPABILITY_REVOKED",
        grant_id,
    })
}

async fn open(pin: &Pin) -> Result<HomewalkAdmissionStore<'static>, Error> {
    let config = source_policy::load(&pin.path, &pin.sha256).await?;
    // This read-only check precedes the append-once canonical constructor.
    let _identity = database::app(&config.database, &config.context, &config.policy, true).await?;
    HomewalkAdmissionStore::open_local_candidate_typed(
        &config.database,
        config.context,
        reviewed_source_schema_registrations(),
        config.policy,
    )
    .await
    .map_err(source_policy::ledger_error)
}

fn admission_error(error: HomewalkAdmissionError) -> Error {
    match error {
        HomewalkAdmissionError::AccessDenied => Error::AccessDenied,
        HomewalkAdmissionError::Conflict => Error::Conflict,
        HomewalkAdmissionError::Database | HomewalkAdmissionError::EntropyUnavailable => {
            Error::Database
        }
        _ => Error::InvalidConfiguration,
    }
}
