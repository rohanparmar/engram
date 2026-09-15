//! Explicit append-once local source policy installation through its canonical owner.
use std::{path::Path, time::Duration};

use engram_core::homewalk_review_inputs::reviewed_source_schema_registrations;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{database, hex, Error, LocalHomewalkContext, Pin};
use crate::events::{SiteEventContext, SiteEventLedger, SiteEventLedgerError};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    contract_version: String,
    database: Pin,
    source_profile: Pin,
    source_policy: Pin,
}

pub(super) struct SourceConfiguration {
    pub database: String,
    pub context: LocalHomewalkContext,
    pub policy: SourceAdmissionPolicySnapshot,
}

/// Identifies the registered candidate bytes; not approved production policy.
#[derive(Serialize)]
pub struct LocalSourcePolicyReceipt {
    contract_version: &'static str,
    status: &'static str,
    tenant_id: Uuid,
    site_id: Uuid,
    policy_sha256: String,
    policy_epoch: String,
}

/// Register explicitly supplied local candidate policy without replacing prior bytes.
/// Does not register scope, actors, grants, source Events or participant consent.
///
/// # Errors
/// Refuses malformed pins/configuration, broad credentials, missing scope, changed
/// existing policy or unavailable storage. Whole operation is bounded to 15 seconds.
pub async fn install_source_policy(
    path: &Path,
    sha256: &str,
) -> Result<LocalSourcePolicyReceipt, Error> {
    tokio::time::timeout(Duration::from_secs(15), install(path, sha256))
        .await
        .map_err(|_| Error::Database)?
}

async fn install(path: &Path, sha256: &str) -> Result<LocalSourcePolicyReceipt, Error> {
    let config = load(path, sha256).await?;
    let SourceConfiguration {
        database: dsn,
        context,
        policy,
    } = config;
    let _credential = database::connection(&dsn, false, true).await?;
    let receipt = LocalSourcePolicyReceipt {
        contract_version: "engram.local-homewalk-source-policy-receipt/v1",
        status: "SOURCE_POLICY_REGISTERED",
        tenant_id: context.tenant_id(),
        site_id: context.site_id(),
        policy_sha256: hex(policy.sha256()),
        policy_epoch: policy.policy_epoch().to_string(),
    };
    let scope = SiteEventContext::new(
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    )
    .map_err(|_| Error::InvalidConfiguration)?;
    let _ledger = SiteEventLedger::open_local_candidate(
        &dsn,
        scope,
        reviewed_source_schema_registrations(),
        policy,
    )
    .await
    .map_err(ledger_error)?;
    Ok(receipt)
}

pub(super) fn ledger_error(error: SiteEventLedgerError) -> Error {
    match error {
        SiteEventLedgerError::InvalidStoredState => Error::Conflict,
        SiteEventLedgerError::PolicyAuthorityUnavailable => Error::AccessDenied,
        SiteEventLedgerError::Database => Error::Database,
        _ => Error::InvalidConfiguration,
    }
}

pub(super) async fn load(path: &Path, sha256: &str) -> Result<SourceConfiguration, Error> {
    let raw = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(1_048_576, true)
    .await
    .map_err(|_| Error::InvalidConfiguration)?;
    let config: Configuration =
        serde_json::from_slice(&raw).map_err(|_| Error::InvalidConfiguration)?;
    if config.contract_version != "engram.local-homewalk-source-policy/v1" {
        return Err(Error::InvalidConfiguration);
    }
    let raw = config
        .source_profile
        .read(65_536, false)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    let context =
        LocalHomewalkContext::decode_profile(&raw).map_err(|_| Error::InvalidConfiguration)?;
    let raw = config
        .source_policy
        .read(1_048_576, false)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    let policy = SourceAdmissionPolicySnapshot::compile(raw.into_boxed_slice())
        .map_err(|_| Error::InvalidConfiguration)?;
    let raw = config
        .database
        .read(8192, true)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    let database = String::from_utf8(raw).map_err(|_| Error::InvalidConfiguration)?;
    Ok(SourceConfiguration {
        database,
        context,
        policy,
    })
}
