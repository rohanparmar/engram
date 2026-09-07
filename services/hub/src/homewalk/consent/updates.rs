//! Authenticated changes share one session history and never reset withdrawals.

use super::{
    journal, sources, validation, wire, ConsentError as Error, ConsentJournalHead,
    CurrentConsentJournal, InstalledConsentAuthority,
};
use tokio_postgres::{IsolationLevel, Transaction};

impl CurrentConsentJournal {
    /// Permanently suspend this delegated journal without changing native records.
    ///
    /// # Errors
    /// Rejects unauthenticated commands or a stale or conflicting journal head.
    pub async fn suspend(
        &mut self,
        exact: &[u8],
        signature: &[u8],
    ) -> Result<ConsentJournalHead, Error> {
        let authority = &self.authority;
        validation::signed(
            authority,
            &authority.profile.enrollment_key,
            exact,
            signature,
        )?;
        let suspension: wire::Suspension =
            serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand)?;
        command_identity(
            &suspension.enrollment_id,
            &suspension.request_id,
            suspension.expected_revision,
            &suspension.expected_head_sha256,
        )?;
        if suspension.contract_version != "engram.current-consent-suspension/v1" {
            return Err(Error::InvalidCommand);
        }
        match suspension.reason {
            wire::SuspensionReason::AuthorityWithdrawn
            | wire::SuspensionReason::CoverageInterrupted => {}
        }
        let tx = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        journal::owner_scope(&tx, authority).await?;
        let body = locked_enrollment(&tx, authority, &suspension.enrollment_id).await?;
        // Suspension needs the installed enrollment signer, not continued
        // participant or verifier validity: it only removes delegated use.
        let now = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        validation::current_key(&authority.profile.enrollment_key, now)?;
        if let Some(head) = retry(&tx, &body, &suspension.request_id, exact, signature).await? {
            tx.commit().await.map_err(|_| Error::Database)?;
            return Ok(head);
        }
        let (previous, corpus) = current(
            &tx,
            &body,
            suspension.expected_revision,
            &suspension.expected_head_sha256,
        )
        .await?;
        let head = journal::append_head(
            &tx,
            authority,
            &body,
            &suspension.request_id,
            (exact, signature),
            (&corpus, journal::HeadState::Suspended),
            previous,
        )
        .await?;
        let final_now = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        validation::current_key(&authority.profile.enrollment_key, final_now)?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(head)
    }

    /// Append authenticated cumulative native records and withdrawal outbox work.
    ///
    /// # Errors
    /// Denies unknown authority, replacement history and stale/conflicting heads.
    pub async fn append(
        &mut self,
        exact: &[u8],
        signature: &[u8],
    ) -> Result<ConsentJournalHead, Error> {
        if exact.is_empty() || exact.len() > 134_217_728 {
            return Err(Error::InvalidCommand);
        }
        let update: wire::Update =
            serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand)?;
        command_identity(
            &update.enrollment_id,
            &update.request_id,
            update.expected_revision,
            &update.expected_head_sha256,
        )?;
        if update.contract_version != "engram.current-consent-append/v1" {
            return Err(Error::InvalidCommand);
        }
        super::uuid(&update.signer_actor_id)?;
        let authority = &self.authority;
        let next =
            validation::source_bytes(&update.corpus, authority.profile.maximum_corpus_bytes)?;
        let tx = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        journal::owner_scope(&tx, authority).await?;
        let body = locked_enrollment(&tx, authority, &update.enrollment_id).await?;
        let signer = body
            .participant_authorities
            .iter()
            .find(|a| a.key.actor_id == update.signer_actor_id)
            .ok_or(Error::AccessDenied)?;
        validation::signed(authority, &signer.key, exact, signature)?;
        check_keys(&tx, authority, &body).await?;
        if let Some(head) = retry(&tx, &body, &update.request_id, exact, signature).await? {
            tx.commit().await.map_err(|_| Error::Database)?;
            return Ok(head);
        }
        let (previous, prior) = current(
            &tx,
            &body,
            update.expected_revision,
            &update.expected_head_sha256,
        )
        .await?;
        let prior =
            validation::check_corpus(&body, &prior, authority.profile.maximum_corpus_bytes)?;
        let next_document =
            validation::check_corpus(&body, &next, authority.profile.maximum_corpus_bytes)?;
        cumulative(&prior, &next_document, &signer.participant_id)?;
        let source = sources::resolve(
            &tx,
            authority,
            &update.corpus,
            &signer.key,
            authority.profile.maximum_corpus_bytes,
        )
        .await?;
        journal::owner_scope(&tx, authority).await?;
        let head = journal::append_head(
            &tx,
            authority,
            &body,
            &update.request_id,
            (exact, signature),
            (&next, journal::HeadState::Active),
            previous,
        )
        .await?;
        journal::retain_sources(&tx, authority, &body, head.revision, &[source]).await?;
        journal::queue_withdrawals(&tx, authority, &body, head.revision, &next).await?;
        check_keys(&tx, authority, &body).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(head)
    }

    /// Bind a later exact manifest under the existing cumulative session journal.
    ///
    /// # Errors
    /// Rejects unauthenticated, conflicting or unknown historical material.
    pub async fn bind_manifest(
        &mut self,
        exact: &[u8],
        signature: &[u8],
    ) -> Result<ConsentJournalHead, Error> {
        let authority = &self.authority;
        validation::signed(
            authority,
            &authority.profile.enrollment_key,
            exact,
            signature,
        )?;
        let binding: wire::ManifestBinding =
            serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand)?;
        command_identity(
            &binding.enrollment_id,
            &binding.request_id,
            binding.expected_revision,
            &binding.expected_head_sha256,
        )?;
        if binding.contract_version != "engram.current-consent-manifest-binding/v1"
            || binding.imported_revision == 0
        {
            return Err(Error::InvalidCommand);
        }
        let manifest = super::hex::<32>(&binding.manifest_sha256)?;
        let historical = validation::source_bytes(
            &binding.historical_corpus,
            authority.profile.maximum_corpus_bytes,
        )?;
        let tx = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        journal::owner_scope(&tx, authority).await?;
        let body = locked_enrollment(&tx, authority, &binding.enrollment_id).await?;
        check_keys(&tx, authority, &body).await?;
        if let Some(head) = retry(&tx, &body, &binding.request_id, exact, signature).await? {
            tx.commit().await.map_err(|_| Error::Database)?;
            return Ok(head);
        }
        let (previous, current) = current(
            &tx,
            &body,
            binding.expected_revision,
            &binding.expected_head_sha256,
        )
        .await?;
        validation::check_corpus(&body, &historical, authority.profile.maximum_corpus_bytes)?;
        // An original baseline is an exact retained former head, never a new
        // offline snapshot claiming to be complete or current.
        if tx.query_opt("SELECT 1 FROM engram.homewalk_consent_heads WHERE enrollment_id=$1 AND corpus_sha256=public.digest($2::bytea,'sha256') AND corpus_wire=$2 LIMIT 1",
            &[&super::uuid(&body.enrollment_id)?,&historical]).await.map_err(|_|Error::Database)?.is_none() {return Err(Error::AccessDenied);}
        let stored=tx.query_opt("SELECT event_wire_sha256,source_sha256,source_bytes FROM engram.homewalk_consent_sources WHERE enrollment_id=$1 AND event_id=$2 AND evidence_id=$3 AND source_sha256=public.digest($4::bytea,'sha256') LIMIT 1",
            &[&super::uuid(&body.enrollment_id)?,&super::uuid(&binding.historical_corpus.event_id)?,&super::uuid(&binding.historical_corpus.evidence_id)?,&historical]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
        let resolved =
            sources::resolve_known(&tx, authority, &body, &binding.historical_corpus).await?;
        if stored.get::<_, Vec<u8>>(0) != resolved.wire_sha256
            || stored.get::<_, Vec<u8>>(1) != resolved.sha256
            || stored.get::<_, i64>(2) != resolved.bytes
        {
            return Err(Error::AccessDenied);
        }
        journal::owner_scope(&tx, authority).await?;
        let head = journal::append_head(
            &tx,
            authority,
            &body,
            &binding.request_id,
            (exact, signature),
            (&current, journal::HeadState::Active),
            previous,
        )
        .await?;
        journal::insert_manifest(
            &tx,
            authority,
            &body,
            head.revision,
            binding.imported_revision,
            &manifest,
            &historical,
        )
        .await?;
        journal::retain_sources(&tx, authority, &body, head.revision, &[resolved]).await?;
        check_keys(&tx, authority, &body).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(head)
    }
}

fn cumulative(
    prior: &serde_json::Value,
    next: &serde_json::Value,
    participant: &str,
) -> Result<(), Error> {
    if prior["participants"] != next["participants"] {
        return Err(Error::Conflict);
    }
    let mut added = 0;
    for (kind, id) in [("consents", "consent_id"), ("revocations", "revocation_id")] {
        let prior = prior[kind].as_array().ok_or(Error::InvalidCommand)?;
        let next = next[kind].as_array().ok_or(Error::InvalidCommand)?;
        let prior = prior
            .iter()
            .map(|r| {
                r[id]
                    .as_str()
                    .map(|id| (id, r))
                    .ok_or(Error::InvalidCommand)
            })
            .collect::<Result<std::collections::BTreeMap<_, _>, _>>()?;
        let next = next
            .iter()
            .map(|r| {
                r[id]
                    .as_str()
                    .map(|id| (id, r))
                    .ok_or(Error::InvalidCommand)
            })
            .collect::<Result<std::collections::BTreeMap<_, _>, _>>()?;
        if prior
            .iter()
            .any(|(id, record)| next.get(id) != Some(record))
        {
            return Err(Error::Conflict);
        }
        for (id, record) in next {
            if !prior.contains_key(id) {
                if record["participant_id"] != participant {
                    return Err(Error::AccessDenied);
                }
                added += 1;
            }
        }
    }
    if added == 0 {
        return Err(Error::Conflict);
    }
    Ok(())
}

fn command_identity(
    enrollment: &str,
    request: &str,
    revision: u64,
    head: &str,
) -> Result<(), Error> {
    super::uuid(enrollment)?;
    super::hex::<32>(head)?;
    if request == "enrollment"
        || !super::token(request)
        || request.len() > 128
        || revision == 0
        || revision >= i64::MAX as u64
    {
        return Err(Error::InvalidCommand);
    }
    Ok(())
}

async fn locked_enrollment(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    id: &str,
) -> Result<wire::EnrollmentCommand, Error> {
    let row=tx.query_opt("SELECT command_wire,signature FROM engram.homewalk_consent_enrollments WHERE enrollment_id=$1 AND profile_sha256=$2",
        &[&super::uuid(id)?,&&authority.sha256[..]]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
    let (body, _) = validation::enrollment(
        authority,
        &row.get::<_, Vec<u8>>(0),
        &row.get::<_, Vec<u8>>(1),
    )?;
    journal::lock(tx, authority, &body).await?;
    Ok(body)
}

async fn retry(
    tx: &Transaction<'_>,
    body: &wire::EnrollmentCommand,
    id: &str,
    wire: &[u8],
    signature: &[u8],
) -> Result<Option<ConsentJournalHead>, Error> {
    let row=tx.query_opt("SELECT revision,head_sha256,command_wire,signature FROM engram.homewalk_consent_heads WHERE enrollment_id=$1 AND request_id=$2",
        &[&super::uuid(&body.enrollment_id)?,&id]).await.map_err(|_|Error::Database)?;
    row.map(|r| {
        if r.get::<_, Vec<u8>>(2) != wire || r.get::<_, Vec<u8>>(3) != signature {
            return Err(Error::Conflict);
        }
        journal::read_head(&r)
    })
    .transpose()
}

async fn current(
    tx: &Transaction<'_>,
    body: &wire::EnrollmentCommand,
    revision: u64,
    head: &str,
) -> Result<(ConsentJournalHead, Vec<u8>), Error> {
    // Separate statement after locking: READ COMMITTED observes a writer that
    // committed while the lock acquisition waited.
    let row=tx.query_one("SELECT revision,head_sha256,corpus_wire,state FROM engram.homewalk_consent_heads WHERE enrollment_id=$1 ORDER BY revision DESC LIMIT 1",
        &[&super::uuid(&body.enrollment_id)?]).await.map_err(|_|Error::Database)?;
    let actual = journal::read_head(&row)?;
    if row.get::<_, String>(3) != "ACTIVE" {
        return Err(Error::AccessDenied);
    }
    if actual.revision != revision || actual.sha256 != super::hex::<32>(head)? {
        return Err(Error::Conflict);
    }
    Ok((actual, row.get(2)))
}

async fn check_keys(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &wire::EnrollmentCommand,
) -> Result<(), Error> {
    let now = tx
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .map_err(|_| Error::Database)?
        .get(0);
    validation::current_key(&authority.profile.enrollment_key, now)?;
    validation::current_key(&authority.profile.verifier_key, now)?;
    for person in &body.participant_authorities {
        validation::current_key(&person.key, now)?;
    }
    Ok(())
}
