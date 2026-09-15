//! Short pre-I/O checking and non-detachable transaction-time state reads.

use chrono::{DateTime, SecondsFormat, Utc};
use engram_core::homewalk_native_consent::{
    decode_consent_corpus, evaluate_consistency, ConsentRequest,
};
use engram_core::homewalk_native_manifest::NativeSessionManifest;
use std::fmt;
use tokio_postgres::IsolationLevel;

use super::{
    journal, validation, wire, ConsentError as Error, ConsentUseRequest, CurrentConsentJournal,
    InstalledConsentAuthority,
};

/// Protected historical input, never a use permit or source of currentness.
pub(crate) struct RetainedConsentCorpus(Vec<u8>);
impl fmt::Debug for RetainedConsentCorpus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RetainedConsentCorpus(REDACTED)")
    }
}
impl RetainedConsentCorpus {
    pub(crate) fn exact_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl CurrentConsentJournal {
    pub(crate) async fn retained_before_io(
        &mut self,
        request: &ConsentUseRequest,
    ) -> Result<RetainedConsentCorpus, Error> {
        let authority = &self.authority;
        let tx = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        journal::owner_scope(&tx, authority).await?;
        // The initial immutable identity is only used to acquire the lock. Current
        // head and manifest binding are deliberately read in the next statement.
        let row=tx.query_opt("SELECT enrollment_id FROM engram.homewalk_consent_enrollments WHERE native_session_id=$1 AND profile_sha256=$2",
            &[&request.native_session,&&authority.sha256[..]]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
        let enrollment: uuid::Uuid = row.get(0);
        tx.query_one(
            "SELECT engram.lock_current_consent($1,$2,$3,$4)",
            &[
                &super::uuid(&authority.profile.tenant_id)?,
                &super::uuid(&authority.profile.site_id)?,
                &request.native_session,
                &enrollment,
            ],
        )
        .await
        .map_err(|_| Error::Database)?;
        let row=tx.query_opt("SELECT e.command_wire,e.signature,h.corpus_wire,b.historical_corpus_wire FROM engram.homewalk_consent_enrollments e
            JOIN LATERAL (SELECT * FROM engram.homewalk_consent_heads x WHERE x.enrollment_id=e.enrollment_id ORDER BY x.revision DESC LIMIT 1) h ON true
            JOIN engram.homewalk_consent_manifest_bindings b ON b.enrollment_id=e.enrollment_id
            WHERE e.enrollment_id=$1 AND e.profile_sha256=$2 AND b.imported_revision=$3::text::numeric AND b.manifest_sha256=$4 AND h.state='ACTIVE'",
            &[&enrollment,&&authority.sha256[..],&request.imported_revision.to_string(),&&request.manifest_sha256[..]]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
        let original: Vec<u8> = row.get(0);
        let signature: Vec<u8> = row.get(1);
        let current: Vec<u8> = row.get(2);
        let (body, _) = validation::enrollment(authority, &original, &signature)?;
        validation::check_corpus(&body, &current, authority.profile.maximum_corpus_bytes)?;
        let now = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        evaluate_current(authority, &body, &current, request, now, None)?;
        let historical = row.get(3);
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(RetainedConsentCorpus(historical))
    }
}

pub(super) fn evaluate_current(
    authority: &InstalledConsentAuthority,
    body: &wire::EnrollmentCommand,
    current: &[u8],
    request: &ConsentUseRequest,
    now: DateTime<Utc>,
    actual: Option<&NativeSessionManifest>,
) -> Result<(), Error> {
    validation::current_key(&authority.profile.enrollment_key, now)?;
    validation::current_key(&authority.profile.verifier_key, now)?;
    for person in &body.participant_authorities {
        validation::current_key(&person.key, now)?;
    }
    if body.native_session_id != request.native_session {
        return Err(Error::AccessDenied);
    }
    let participants = body
        .participant_authorities
        .iter()
        .map(|a| a.participant_id.clone())
        .collect::<Vec<_>>();
    if let Some(manifest) = actual {
        // This is a projection of already fully checked opaque privacy bytes,
        // never a new caller-supplied manifest or an unchecked Value constructor.
        #[derive(serde::Deserialize)]
        struct NativeTenant<'a> {
            tenant_id: &'a str,
        }
        let privacy: NativeTenant<'_> = serde_json::from_slice(manifest.privacy_canonical_bytes())
            .map_err(|_| Error::AccessDenied)?;
        if super::hex::<32>(manifest.raw_sha256_hex())? != request.manifest_sha256
            || privacy.tenant_id != body.native_tenant_id
            || manifest.session_id() != body.native_session_id
            || manifest.site_id() != body.native_site_id
            || manifest.participant_ids().collect::<Vec<_>>()
                != participants.iter().map(String::as_str).collect::<Vec<_>>()
        {
            return Err(Error::AccessDenied);
        }
    }
    let mapping = body
        .use_mappings
        .iter()
        .find(|m| m.engram_purpose == request.purpose)
        .ok_or(Error::AccessDenied)?;
    let corpus = decode_consent_corpus(current, authority.profile.maximum_corpus_bytes)
        .map_err(|_| Error::AccessDenied)?;
    let instant = now.to_rfc3339_opts(SecondsFormat::Micros, true);
    let selected = evaluate_consistency(
        &corpus,
        &ConsentRequest {
            tenant_id: body.native_tenant_id.clone(),
            site_id: body.native_site_id.clone(),
            session_id: body.native_session_id.clone(),
            participant_ids: participants,
            operation: mapping.operation.clone(),
            purpose: mapping.native_purpose.clone(),
            zone_id: mapping.zone_id.clone(),
            planned_at_utc: instant.clone(),
            commit_at_utc: instant,
        },
    )
    .map_err(|_| Error::AccessDenied)?;
    if body.historical_corpus.is_some()
        && selected.selected_consent_sha256().iter().any(|hash| {
            !body
                .current_grants
                .iter()
                .any(|grant| grant.consent_record_sha256 == *hash)
        })
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}
