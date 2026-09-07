//! Private read capabilities bind the existing effects transaction, never permission.

use engram_core::homewalk_native_manifest::NativeSessionManifest;
use std::{future::Future, pin::Pin};
use tokio_postgres::{Client, IsolationLevel, Transaction};
use uuid::Uuid;

use super::{
    checks, journal, validation, ConsentError as Error, ConsentUseRequest, CurrentConsentJournal,
};

impl CurrentConsentJournal {
    /// Run trusted owner effects with pre/post checks in one real transaction.
    ///
    /// The callback must perform only transaction-local effects. A returned value
    /// is ordinary application data, not a detachable permission for later I/O.
    ///
    /// # Errors
    /// Any denial or callback failure rolls back the effects transaction.
    pub async fn with_current_use<T, F>(
        &mut self,
        effects: &mut Client,
        request: &ConsentUseRequest,
        actual_manifest: &NativeSessionManifest,
        effect: F,
    ) -> Result<T, Error>
    where
        F: for<'a, 'b> FnOnce(
            &'a Transaction<'b>,
        )
            -> Pin<Box<dyn Future<Output = Result<T, Error>> + Send + 'a>>,
    {
        let tx = effects
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        let profile = &self.authority.profile;
        crate::events::scope_transaction(
            &tx,
            &crate::events::SiteEventContext::new(
                super::uuid(&profile.tenant_id)?,
                super::uuid(&profile.site_id)?,
                request.actor,
                &request.purpose,
            )
            .map_err(|_| Error::InvalidConfiguration)?,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        self.check_current_in_transaction(&tx, request, actual_manifest)
            .await?;
        let output = effect(&tx).await?;
        self.check_current_in_transaction(&tx, request, actual_manifest)
            .await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(output)
    }

    pub(crate) async fn check_current_in_transaction(
        &mut self,
        tx: &Transaction<'_>,
        request: &ConsentUseRequest,
        actual_manifest: &NativeSessionManifest,
    ) -> Result<(), Error> {
        self.check_locked_request(tx, request, Some(actual_manifest))
            .await
    }

    /// Serialize a negative receipt with withdrawals. This metadata-only check
    /// cannot qualify native bytes or authorize successful import effects.
    pub(crate) async fn check_negative_receipt_in_transaction(
        &mut self,
        tx: &Transaction<'_>,
        request: &ConsentUseRequest,
    ) -> Result<(), Error> {
        self.check_locked_request(tx, request, None).await
    }

    async fn check_locked_request(
        &mut self,
        tx: &Transaction<'_>,
        request: &ConsentUseRequest,
        actual_manifest: Option<&NativeSessionManifest>,
    ) -> Result<(), Error> {
        let ticket = self.issue_read_request(tx, request).await?;
        let row = tx
            .query_one(
                "SELECT * FROM engram.read_current_consent($1,$2)",
                &[
                    &ticket,
                    &super::uuid(&self.authority.profile.receiver_actor_id)?,
                ],
            )
            .await
            .map_err(|_| Error::AccessDenied)?;
        let original: Vec<u8> = row.get("enrollment_wire");
        let signature: Vec<u8> = row.get("enrollment_signature");
        let current: Vec<u8> = row.get("current_corpus");
        let (body, _) = validation::enrollment(&self.authority, &original, &signature)?;
        validation::check_corpus(&body, &current, self.authority.profile.maximum_corpus_bytes)?;
        // A fresh DB clock follows the lock wait and full material validation.
        let now = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        checks::evaluate_current(
            &self.authority,
            &body,
            &current,
            request,
            now,
            actual_manifest,
        )
    }

    async fn issue_read_request(
        &mut self,
        caller: &Transaction<'_>,
        request: &ConsentUseRequest,
    ) -> Result<Vec<u8>, Error> {
        let context=caller.query_one("SELECT pg_current_xact_id()::text,pg_backend_pid(),current_user,
            current_setting('transaction_isolation'),engram.current_tenant_id(),engram.current_site_id(),engram.current_actor_id(),engram.current_purpose()",
            &[]).await.map_err(|_|Error::AccessDenied)?;
        let p = &self.authority.profile;
        let tenant = super::uuid(&p.tenant_id)?;
        let site = super::uuid(&p.site_id)?;
        if context.get::<_, String>(2) != "engram_app"
            || context.get::<_, String>(3) != "read committed"
            || context.get::<_, Uuid>(4) != tenant
            || context.get::<_, Uuid>(5) != site
            || context.get::<_, Uuid>(6) != request.actor
            || context.get::<_, String>(7) != request.purpose
        {
            return Err(Error::AccessDenied);
        }
        let owner = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        journal::owner_scope(&owner, &self.authority).await?;
        let row=owner.query_opt("SELECT enrollment_id FROM engram.homewalk_consent_enrollments WHERE native_session_id=$1 AND profile_sha256=$2",
            &[&request.native_session,&&self.authority.sha256[..]]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
        let enrollment: Uuid = row.get(0);
        // pgcrypto is an existing migration prerequisite. No secret is retained
        // in a table, receipt, Debug value, log or caller-visible return type.
        let ticket: Vec<u8> = owner
            .query_one("SELECT public.gen_random_bytes(32)", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        owner.execute("INSERT INTO engram.homewalk_consent_read_requests
            (ticket_sha256,tenant_id,site_id,receiver_actor_id,enrollment_id,native_session_id,transaction_id,backend_pid,caller_actor_id,caller_purpose,profile_sha256,imported_revision,manifest_sha256,import_request_sha256)
            VALUES (public.digest($1::bytea,'sha256'),$2,$3,$4,$5,$6,$7::text::xid8,$8,$9,$10,$11,$12::text::numeric,$13,$14)",
            &[&ticket,&tenant,&site,&super::uuid(&p.receiver_actor_id)?,&enrollment,&request.native_session,&context.get::<_,String>(0),&context.get::<_,i32>(1),&request.actor,&request.purpose,
                &&self.authority.sha256[..],&request.imported_revision.to_string(),&&request.manifest_sha256[..],&&request.import_request_sha256[..]])
            .await.map_err(|_|Error::Database)?;
        owner.commit().await.map_err(|_| Error::Database)?;
        Ok(ticket)
    }
}
