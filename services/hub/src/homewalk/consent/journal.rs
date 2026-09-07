//! One receiver connection, separate from an import client's effects connection.

use sha2::{Digest, Sha256};
use std::fmt;
use tokio_postgres::{Client, IsolationLevel, NoTls, Transaction};
use uuid::Uuid;

use super::{ConsentError as Error, InstalledConsentAuthority};

/// Inputs established by the authenticated owner, not a participant declaration.
pub struct ConsentUseRequest {
    pub(super) actor: Uuid,
    pub(super) purpose: String,
    pub(super) native_session: String,
    pub(super) imported_revision: u64,
    pub(super) manifest_sha256: [u8; 32],
    pub(super) import_request_sha256: [u8; 32],
}

impl fmt::Debug for ConsentUseRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsentUseRequest(REDACTED)")
    }
}

impl ConsentUseRequest {
    /// Bind the actual authenticated assertion before protected I/O.
    ///
    /// # Errors
    /// Rejects unbounded scope and non-v7 actor identities; does not grant use.
    pub fn new(
        actor: Uuid,
        engram_purpose: &str,
        native_session_id: &str,
        imported_revision: u64,
        manifest_sha256: [u8; 32],
        import_request_sha256: [u8; 32],
    ) -> Result<Self, Error> {
        super::uuid(&actor.to_string())?;
        if !super::token(engram_purpose)
            || native_session_id.is_empty()
            || native_session_id.len() > 256
            || imported_revision == 0
        {
            return Err(Error::InvalidCommand);
        }
        Ok(Self {
            actor,
            purpose: engram_purpose.into(),
            native_session: native_session_id.into(),
            imported_revision,
            manifest_sha256,
            import_request_sha256,
        })
    }
}

/// Durable append identity only. No current-use permission is represented here.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ConsentJournalHead {
    pub(super) revision: u64,
    pub(super) sha256: [u8; 32],
}
impl fmt::Debug for ConsentJournalHead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsentJournalHead(REDACTED)")
    }
}
impl ConsentJournalHead {
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }
}

/// Real append/check receiver; no credential or native contents in Debug.
pub struct CurrentConsentJournal {
    pub(super) client: Client,
    pub(super) authority: InstalledConsentAuthority,
}
impl fmt::Debug for CurrentConsentJournal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CurrentConsentJournal(REDACTED)")
    }
}

impl CurrentConsentJournal {
    /// Recheck current journal state before protected I/O; this returns no permit.
    ///
    /// # Errors
    /// Denies missing or revoked scope and unavailable receiver state.
    pub async fn check_before_io(&mut self, request: &ConsentUseRequest) -> Result<(), Error> {
        let retained = self.retained_before_io(request).await?;
        let _ = retained.exact_bytes();
        Ok(())
    }

    /// Open a separately provisioned receiver credential. Does not enroll anyone.
    ///
    /// # Errors
    /// Rejects nonlocal databases, missing role membership or inaccessible storage.
    pub async fn open_receiver(
        database_url: &str,
        authority: InstalledConsentAuthority,
    ) -> Result<Self, Error> {
        let config = crate::events::local_database_config(database_url)
            .map_err(|_| Error::InvalidConfiguration)?;
        let (mut client, connection) = config.connect(NoTls).await.map_err(|_| Error::Database)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        owner_scope(&tx, &authority).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(Self { client, authority })
    }

    /// Authenticate and retain the exact initial enrollment and original sources.
    ///
    /// # Errors
    /// Rejects unavailable authority, invalid/changed bytes or incomplete sources.
    pub async fn enroll(
        &mut self,
        wire: &[u8],
        signature: &[u8],
    ) -> Result<ConsentJournalHead, Error> {
        let authority = &self.authority;
        let (body, corpus) = super::validation::enrollment(authority, wire, signature)?;
        let tx = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        owner_scope(&tx, authority).await?;
        lock(&tx, authority, &body).await?;
        let now = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        super::validation::current_key(&authority.profile.enrollment_key, now)?;
        super::validation::current_key(&authority.profile.verifier_key, now)?;
        let tenant = super::uuid(&authority.profile.tenant_id)?;
        let site = super::uuid(&authority.profile.site_id)?;
        let receiver = super::uuid(&authority.profile.receiver_actor_id)?;
        let enrollment = super::uuid(&body.enrollment_id)?;
        if let Some(row)=tx.query_opt("SELECT command_wire,signature,enrollment_id FROM engram.homewalk_consent_enrollments WHERE tenant_id=$1 AND site_id=$2 AND native_session_id=$3",&[&tenant,&site,&body.native_session_id]).await.map_err(|_|Error::Database)? {
            if row.get::<_,Vec<u8>>(0)!=wire || row.get::<_,Vec<u8>>(1)!=signature || row.get::<_,Uuid>(2)!=enrollment { return Err(Error::Conflict); }
            let row=tx.query_one("SELECT revision,head_sha256 FROM engram.homewalk_consent_heads WHERE enrollment_id=$1 AND revision=1",&[&enrollment]).await.map_err(|_|Error::Database)?;
            let head=read_head(&row)?;tx.commit().await.map_err(|_|Error::Database)?;return Ok(head);
        }
        let mut sources = Vec::new();
        sources.push(
            super::sources::resolve(
                &tx,
                authority,
                &body.corpus,
                &authority.profile.enrollment_key,
                authority.profile.maximum_corpus_bytes,
            )
            .await?,
        );
        sources.push(
            super::sources::resolve(
                &tx,
                authority,
                &body.coverage,
                &authority.profile.verifier_key,
                1_048_576,
            )
            .await?,
        );
        for person in &body.participant_authorities {
            super::validation::current_key(&person.key, now)?;
            sources.push(
                super::sources::resolve(
                    &tx,
                    authority,
                    &person.attestation,
                    &person.key,
                    4 * 1_048_576,
                )
                .await?,
            );
            sources.push(
                super::sources::resolve(
                    &tx,
                    authority,
                    &person.verification,
                    &authority.profile.verifier_key,
                    1_048_576,
                )
                .await?,
            );
        }
        owner_scope(&tx, authority).await?;
        let digest: [u8; 32] = Sha256::digest(wire).into();
        tx.execute("INSERT INTO engram.homewalk_consent_enrollments (enrollment_id,tenant_id,site_id,receiver_actor_id,native_session_id,profile_sha256,command_wire,command_sha256,signature) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            &[&enrollment,&tenant,&site,&receiver,&body.native_session_id,&&authority.sha256[..],&wire,&&digest[..],&signature]).await.map_err(database_error)?;
        let head = append_head(
            &tx,
            authority,
            &body,
            "enrollment",
            wire,
            signature,
            &corpus,
            0,
            &[0; 32],
        )
        .await?;
        insert_manifest(
            &tx,
            authority,
            &body,
            head.revision,
            body.imported_revision,
            &super::hex::<32>(&body.manifest_sha256)?,
            &corpus,
        )
        .await?;
        retain_sources(&tx, authority, &body, head.revision, &sources).await?;
        queue_withdrawals(&tx, authority, &body, head.revision, &corpus).await?;
        let final_now = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        super::validation::current_key(&authority.profile.enrollment_key, final_now)?;
        super::validation::current_key(&authority.profile.verifier_key, final_now)?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(head)
    }
}

pub(super) fn database_error(error: tokio_postgres::Error) -> Error {
    if error.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) {
        Error::Conflict
    } else {
        Error::Database
    }
}

pub(super) fn read_head(row: &tokio_postgres::Row) -> Result<ConsentJournalHead, Error> {
    Ok(ConsentJournalHead {
        revision: u64::try_from(row.get::<_, i64>(0)).map_err(|_| Error::Database)?,
        sha256: row
            .get::<_, Vec<u8>>(1)
            .try_into()
            .map_err(|_| Error::Database)?,
    })
}

pub(super) async fn lock(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &super::wire::Enrollment,
) -> Result<(), Error> {
    tx.query_one(
        "SELECT engram.lock_current_consent($1,$2,$3,$4)",
        &[
            &super::uuid(&authority.profile.tenant_id)?,
            &super::uuid(&authority.profile.site_id)?,
            &body.native_session_id,
            &super::uuid(&body.enrollment_id)?,
        ],
    )
    .await
    .map_err(|_| Error::Database)?;
    Ok(())
}

pub(super) async fn append_head(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &super::wire::Enrollment,
    request_id: &str,
    wire: &[u8],
    signature: &[u8],
    corpus: &[u8],
    prior_revision: u64,
    prior: &[u8; 32],
) -> Result<ConsentJournalHead, Error> {
    let revision = prior_revision.checked_add(1).ok_or(Error::Conflict)?;
    let sql_revision = i64::try_from(revision).map_err(|_| Error::Conflict)?;
    let enrollment = super::uuid(&body.enrollment_id)?;
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0CURRENT_CONSENT_HEAD\0V1\0");
    hash.update(authority.sha256);
    hash.update(enrollment.as_bytes());
    hash.update(revision.to_be_bytes());
    hash.update(prior);
    hash.update((wire.len() as u64).to_be_bytes());
    hash.update(wire);
    hash.update(signature);
    let sha256: [u8; 32] = hash.finalize().into();
    let wire_digest: [u8; 32] = Sha256::digest(wire).into();
    let corpus_digest: [u8; 32] = Sha256::digest(corpus).into();
    tx.execute("INSERT INTO engram.homewalk_consent_heads (enrollment_id,revision,tenant_id,site_id,receiver_actor_id,native_session_id,request_id,prior_head_sha256,head_sha256,command_wire,command_sha256,signature,corpus_wire,corpus_sha256,state) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'ACTIVE')",
        &[&enrollment,&sql_revision,&super::uuid(&authority.profile.tenant_id)?,&super::uuid(&authority.profile.site_id)?,&super::uuid(&authority.profile.receiver_actor_id)?,&body.native_session_id,&request_id,&&prior[..],&&sha256[..],&wire,&&wire_digest[..],&signature,&corpus,&&corpus_digest[..]]).await.map_err(database_error)?;
    Ok(ConsentJournalHead { revision, sha256 })
}

pub(super) async fn insert_manifest(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &super::wire::Enrollment,
    revision: u64,
    imported_revision: u64,
    manifest_sha256: &[u8; 32],
    historical: &[u8],
) -> Result<(), Error> {
    let digest: [u8; 32] = Sha256::digest(historical).into();
    tx.execute("INSERT INTO engram.homewalk_consent_manifest_bindings (enrollment_id,revision,tenant_id,site_id,receiver_actor_id,native_session_id,imported_revision,manifest_sha256,historical_corpus_wire,historical_corpus_sha256) VALUES ($1,$2,$3,$4,$5,$6,$7::text::numeric,$8,$9,$10)",
        &[&super::uuid(&body.enrollment_id)?,&i64::try_from(revision).map_err(|_|Error::Conflict)?,&super::uuid(&authority.profile.tenant_id)?,&super::uuid(&authority.profile.site_id)?,&super::uuid(&authority.profile.receiver_actor_id)?,&body.native_session_id,&imported_revision.to_string(),&&manifest_sha256[..],&historical,&&digest[..]]).await.map_err(database_error)?;
    Ok(())
}

pub(super) async fn retain_sources(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &super::wire::Enrollment,
    revision: u64,
    sources: &[super::sources::RetainedSource],
) -> Result<(), Error> {
    for source in sources {
        tx.execute("INSERT INTO engram.homewalk_consent_sources (enrollment_id,revision,tenant_id,site_id,receiver_actor_id,native_session_id,event_id,evidence_id,event_wire_sha256,source_sha256,source_bytes) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            &[&super::uuid(&body.enrollment_id)?,&i64::try_from(revision).map_err(|_|Error::Conflict)?,&super::uuid(&authority.profile.tenant_id)?,&super::uuid(&authority.profile.site_id)?,&super::uuid(&authority.profile.receiver_actor_id)?,&body.native_session_id,&source.event_id,&source.evidence_id,&&source.wire_sha256[..],&&source.sha256[..],&source.bytes]).await.map_err(database_error)?;
    }
    Ok(())
}

pub(super) async fn queue_withdrawals(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &super::wire::Enrollment,
    revision: u64,
    corpus: &[u8],
) -> Result<(), Error> {
    let document: serde_json::Value =
        serde_json::from_slice(corpus).map_err(|_| Error::InvalidCommand)?;
    for r in document["revocations"]
        .as_array()
        .ok_or(Error::InvalidCommand)?
    {
        let request = r["deletion_workflow"]["deletion_request_id"]
            .as_str()
            .ok_or(Error::InvalidCommand)?;
        let revocation = super::hex::<32>(
            r["revocation_record_sha256"]
                .as_str()
                .ok_or(Error::InvalidCommand)?,
        )?;
        let receipt = super::hex::<32>(
            r["deletion_workflow"]["request_receipt_sha256"]
                .as_str()
                .ok_or(Error::InvalidCommand)?,
        )?;
        tx.execute("INSERT INTO engram.homewalk_consent_deletion_outbox (enrollment_id,revision,tenant_id,site_id,receiver_actor_id,native_session_id,deletion_request_id,revocation_sha256,request_receipt_sha256) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING",
            &[&super::uuid(&body.enrollment_id)?,&i64::try_from(revision).map_err(|_|Error::Conflict)?,&super::uuid(&authority.profile.tenant_id)?,&super::uuid(&authority.profile.site_id)?,&super::uuid(&authority.profile.receiver_actor_id)?,&body.native_session_id,&request,&&revocation[..],&&receipt[..]]).await.map_err(database_error)?;
        let row=tx.query_one("SELECT revocation_sha256,request_receipt_sha256 FROM engram.homewalk_consent_deletion_outbox WHERE enrollment_id=$1 AND deletion_request_id=$2",&[&super::uuid(&body.enrollment_id)?,&request]).await.map_err(|_|Error::Database)?;
        if row.get::<_, Vec<u8>>(0) != revocation || row.get::<_, Vec<u8>>(1) != receipt {
            return Err(Error::Conflict);
        }
    }
    Ok(())
}

pub(super) async fn owner_scope(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
) -> Result<(), Error> {
    tx.batch_execute("SET LOCAL ROLE engram_consent_receiver")
        .await
        .map_err(|_| Error::AuthorityUnavailable)?;
    let p = &authority.profile;
    tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose','engram-current-consent',true)",
        &[&p.tenant_id,&p.site_id,&p.receiver_actor_id]).await.map_err(|_| Error::Database)?;
    Ok(())
}
