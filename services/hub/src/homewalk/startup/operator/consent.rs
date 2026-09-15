//! Exact signed consent inputs through canonical source and journal owners.
use std::{path::Path, time::Duration};

use engram_core::event::evidence_object_schema_registration;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{database, hex, source_policy, Error, Pin};
use crate::events::{
    scope_transaction, EventAppendDisposition, SiteEventContext, SiteEventLedger,
    SiteEventLedgerError,
};
use crate::homewalk::consent::{ConsentError, CurrentConsentJournal, InstalledConsentAuthority};

#[derive(Clone, Copy, Deserialize)]
enum AuthorityContract {
    #[serde(rename = "engram.current-consent-authority/v1")]
    Original,
    #[serde(rename = "engram.current-consent-authority/v2")]
    Aa9,
    #[serde(rename = "engram.current-consent-authority/v3")]
    App,
    #[serde(rename = "engram.current-consent-authority/v4")]
    App2271d48,
}

/// Selects one existing signed command; never infers or signs participant input.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConsentOperation {
    Enroll,
    Append,
    BindManifest,
    Suspend,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceCommand {
    contract_version: String,
    source_configuration: Pin,
    authority_contract: AuthorityContract,
    authority_profile: Pin,
    event: Pin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalCommand {
    contract_version: String,
    operation: ConsentOperation,
    database: Pin,
    authority_contract: AuthorityContract,
    authority_profile: Pin,
    command: Pin,
    signature: Pin,
}

/// Canonical source disposition only; this is never a consent decision.
#[derive(Serialize)]
pub struct LocalConsentSourceReceipt {
    contract_version: &'static str,
    status: &'static str,
    reason: Option<&'static str>,
    event_id: Option<Uuid>,
    event_sha256: String,
    authority_sha256: String,
}

/// Exact committed journal identity; no present-use permission is represented.
#[derive(Serialize)]
pub struct LocalConsentReceipt {
    contract_version: &'static str,
    status: &'static str,
    operation: ConsentOperation,
    authority_sha256: String,
    command_sha256: String,
    journal_revision: String,
    journal_head_sha256: String,
}

async fn configuration<T: DeserializeOwned>(path: &Path, sha256: &str) -> Result<T, Error> {
    let bytes = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(1_048_576, true)
    .await
    .map_err(|_| Error::InvalidConfiguration)?;
    serde_json::from_slice(&bytes).map_err(|_| Error::InvalidConfiguration)
}

async fn authority(
    pin: &Pin,
    contract: AuthorityContract,
) -> Result<InstalledConsentAuthority, Error> {
    let wire = pin
        .read(65_536, false)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    match contract {
        AuthorityContract::Original => InstalledConsentAuthority::decode(&wire),
        AuthorityContract::Aa9 => InstalledConsentAuthority::decode_aa9(&wire),
        AuthorityContract::App => InstalledConsentAuthority::decode_app(&wire),
        AuthorityContract::App2271d48 => InstalledConsentAuthority::decode_app_2271d48(&wire),
    }
    .map_err(|_| Error::InvalidConfiguration)
}

/// Admit an original signed HUMAN/SERVICE `EvidenceObject` under installed policy.
/// Requires explicit app-only credentials and the authority's exact source scope.
/// It does not install policy, enroll authority, alter bytes or grant consent.
///
/// # Errors
/// Rejects invalid/private pins, wrong scope/credentials and missing policy.
/// Storage failure or timeout after dispatch may leave the outcome unknown;
/// replay the exact original Event rather than assigning another identity.
pub async fn admit_consent_source(
    path: &Path,
    sha256: &str,
) -> Result<LocalConsentSourceReceipt, Error> {
    tokio::time::timeout(Duration::from_secs(30), admit(path, sha256))
        .await
        .map_err(|_| Error::OutcomeUnknown)?
}

async fn admit(path: &Path, sha256: &str) -> Result<LocalConsentSourceReceipt, Error> {
    let config: SourceCommand = configuration(path, sha256).await?;
    let expected_contract = match config.authority_contract {
        AuthorityContract::App => "engram.local-homewalk-consent-source/v2",
        AuthorityContract::App2271d48 => "engram.local-homewalk-consent-source/v3",
        AuthorityContract::Original | AuthorityContract::Aa9 => {
            "engram.local-homewalk-consent-source/v1"
        }
    };
    if config.contract_version != expected_contract {
        return Err(Error::InvalidConfiguration);
    }
    let authority = authority(&config.authority_profile, config.authority_contract).await?;
    let source = source_policy::load(
        &config.source_configuration.path,
        &config.source_configuration.sha256,
    )
    .await?;
    if !authority.matches_source_context(&source.context) {
        return Err(Error::InvalidConfiguration);
    }
    // This read-only preflight requires the append-once policy to exist before
    // opening a source owner or reading the supplied Event body.
    let _identity = database::app(&source.database, &source.context, &source.policy, true).await?;
    let scope = SiteEventContext::new(
        source.context.tenant_id(),
        source.context.site_id(),
        source.context.operator_actor_id(),
        source.context.purpose(),
    )
    .map_err(|_| Error::InvalidConfiguration)?;
    let registrations = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        &source.database,
        scope,
        &registrations,
        source.policy,
    )
    .await
    .map_err(source_policy::ledger_error)?;
    let wire = config
        .event
        .read(1_048_576, true)
        .await
        .map_err(|_| Error::InvalidCommand)?;
    require_human_source(&mut ledger, &wire).await?;
    let receipt = ledger
        .append_local_candidate_batch(&[&wire])
        .await
        .map_err(|error| {
            if matches!(error, SiteEventLedgerError::Database) {
                Error::OutcomeUnknown
            } else {
                source_policy::ledger_error(error)
            }
        })?;
    let [result] = receipt.results.as_slice() else {
        return Err(Error::OutcomeUnknown);
    };
    let (status, reason) = match result.disposition {
        EventAppendDisposition::Accepted(_) => ("ACCEPTED", None),
        EventAppendDisposition::Duplicate(_) => ("DUPLICATE", None),
        EventAppendDisposition::Rejected(reason) => ("REJECTED", Some(reason.code())),
        EventAppendDisposition::Quarantined(reason) => ("QUARANTINED", Some(reason.code())),
    };
    Ok(LocalConsentSourceReceipt {
        contract_version: "engram.local-homewalk-consent-source-receipt/v1",
        status,
        reason,
        event_id: result.event_id,
        event_sha256: hex(&Sha256::digest(&wire)),
        authority_sha256: hex(authority.sha256()),
    })
}

async fn require_human_source(ledger: &mut SiteEventLedger<'_>, wire: &[u8]) -> Result<(), Error> {
    let event = ledger
        .schema_admission
        .decode(wire)
        .map_err(|_| Error::InvalidCommand)?;
    let event = event.event();
    if !event.robot_id.is_empty()
        || !event.robot_boot_id.is_empty()
        || event.source_sequence.is_some()
    {
        return Err(Error::AccessDenied);
    }
    let actor = Uuid::from_slice(&event.source_actor_id).map_err(|_| Error::InvalidCommand)?;
    let tx = ledger
        .client
        .transaction()
        .await
        .map_err(|_| Error::Database)?;
    scope_transaction(&tx, &ledger.context)
        .await
        .map_err(source_policy::ledger_error)?;
    let allowed = tx
        .query_opt(
            "SELECT actor_type IN ('HUMAN','SERVICE') FROM engram.actors WHERE actor_id=$1",
            &[&actor],
        )
        .await
        .map_err(|_| Error::Database)?
        .is_some_and(|row| row.get::<_, bool>(0));
    if !allowed {
        return Err(Error::AccessDenied);
    }
    tx.commit().await.map_err(|_| Error::Database)
}

/// Submit exact original JSON and detached signature to one canonical owner.
/// Each invocation opens a fresh receiver-only connection. Existing command
/// signatures, source checks, permanent retry identities and history are unchanged.
///
/// # Errors
/// Refuses invalid pins/operation/profile/credentials, invalid signed commands,
/// missing authority or conflicting history. `OutcomeUnknown` requires exact retry;
/// a later expired-key refusal does not prove an earlier attempt uncommitted.
pub async fn change_consent(
    path: &Path,
    sha256: &str,
    operation: ConsentOperation,
) -> Result<LocalConsentReceipt, Error> {
    tokio::time::timeout(Duration::from_secs(30), change(path, sha256, operation))
        .await
        .map_err(|_| Error::OutcomeUnknown)?
}

async fn change(
    path: &Path,
    sha256: &str,
    operation: ConsentOperation,
) -> Result<LocalConsentReceipt, Error> {
    let config: JournalCommand = configuration(path, sha256).await?;
    let expected_contract = match config.authority_contract {
        AuthorityContract::App => "engram.local-homewalk-consent-command/v2",
        AuthorityContract::App2271d48 => "engram.local-homewalk-consent-command/v3",
        AuthorityContract::Original | AuthorityContract::Aa9 => {
            "engram.local-homewalk-consent-command/v1"
        }
    };
    if config.contract_version != expected_contract || config.operation != operation {
        return Err(Error::InvalidConfiguration);
    }
    let authority = authority(&config.authority_profile, config.authority_contract).await?;
    let authority_sha256 = hex(authority.sha256());
    let raw = config
        .database
        .read(8192, true)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    let database_url = std::str::from_utf8(&raw).map_err(|_| Error::InvalidConfiguration)?;
    let _credential = database::connection(database_url, true, true).await?;
    let mut journal = CurrentConsentJournal::open_receiver(database_url, authority)
        .await
        .map_err(consent_error)?;
    let wire = config
        .command
        .read(128 * 1_048_576, true)
        .await
        .map_err(|_| Error::InvalidCommand)?;
    let signature = config
        .signature
        .read(64, true)
        .await
        .map_err(|_| Error::InvalidCommand)?;
    if signature.len() != 64 {
        return Err(Error::InvalidCommand);
    }
    // No reserialization: the journal validates the exact signed input bytes.
    let result = match operation {
        ConsentOperation::Enroll => journal.enroll(&wire, &signature).await,
        ConsentOperation::Append => journal.append(&wire, &signature).await,
        ConsentOperation::BindManifest => journal.bind_manifest(&wire, &signature).await,
        ConsentOperation::Suspend => journal.suspend(&wire, &signature).await,
    };
    let head = result.map_err(|error| {
        if error == ConsentError::Database {
            Error::OutcomeUnknown
        } else {
            consent_error(error)
        }
    })?;
    Ok(LocalConsentReceipt {
        contract_version: "engram.local-homewalk-consent-receipt/v1",
        status: "COMMITTED",
        operation,
        authority_sha256,
        command_sha256: hex(&Sha256::digest(&wire)),
        journal_revision: head.revision().to_string(),
        journal_head_sha256: hex(head.sha256()),
    })
}

fn consent_error(error: ConsentError) -> Error {
    match error {
        ConsentError::InvalidConfiguration => Error::InvalidConfiguration,
        ConsentError::InvalidCommand => Error::InvalidCommand,
        ConsentError::AccessDenied | ConsentError::AuthorityUnavailable => Error::AccessDenied,
        ConsentError::Conflict => Error::Conflict,
        ConsentError::Database => Error::Database,
    }
}
