//! One transaction reopens exact source bytes, canonical identity and current access.
use super::super::{
    human_teaching_resolution::{require_current_human_review, retained_human_event},
    image_entities,
    image_entities::uuid,
    image_teaching::image,
    imports::retained_source_import,
    native::{database_time, SourceImportAttempt},
    review::{recheck_review_access, ReviewAccess},
    NativeEvidenceReadError as ReadError, NativeEvidenceSelection, NativeImportOwner,
};
use super::{
    decode_human_image_identity, effects, image_identity_schema_registrations, CapabilitySecret,
    Error, HomewalkAdmissionStore, ImageIdentityMemory, ImageIdentitySource, LocalHomewalkContext,
};
use crate::{
    events::scope_transaction,
    homewalk::{
        identities::{
            normalize_identity_evidence_in_transaction, reopen_identity_evidence_in_transaction,
        },
        native_profile::NativeProfile,
    },
};
use engram_core::{entity::PrivacyScope, source_admission::SourceAdmissionPolicySnapshot};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

impl HomewalkAdmissionStore<'_> {
    /// Consume one current HUMAN decision through canonical Entity and alias owners.
    /// # Errors
    /// Refuses unsupported profiles, unauthorized or changed originals and conflicting effects.
    pub async fn consume_image_identity(
        &mut self,
        secret: &CapabilitySecret,
        import: Uuid,
        assertion: Uuid,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageIdentityMemory, ReadError> {
        native.require_writable()?;
        self.image_identity(secret, import, assertion, privacy, native, true)
            .await
    }

    /// Read retained identity evidence with current access; never normalize or repair.
    /// # Errors
    /// Refuses missing canonical state, unavailable originals and current denied access.
    pub async fn read_image_identity(
        &mut self,
        secret: &CapabilitySecret,
        import: Uuid,
        assertion: Uuid,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageIdentityMemory, ReadError> {
        self.image_identity(secret, import, assertion, privacy, native, false)
            .await
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "private shared read/write transaction over an exact two-ID source selection"
    )]
    async fn image_identity(
        &mut self,
        secret: &CapabilitySecret,
        import: Uuid,
        assertion: Uuid,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
        write: bool,
    ) -> Result<ImageIdentityMemory, ReadError> {
        if native.native_profile() != NativeProfile::PersonalBounded22ba9d8 {
            return Err(Error::UnsupportedContract.into());
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.identity_transaction(secret, import, assertion, privacy, native, write)),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    #[allow(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        reason = "one ordered transaction shares exact-source, identity and final access checks; only POST permits canonical writes"
    )]
    async fn identity_transaction(
        &mut self,
        secret: &CapabilitySecret,
        import: Uuid,
        assertion: Uuid,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
        write: bool,
    ) -> Result<ImageIdentityMemory, ReadError> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        let operator = self
            .context
            .event_context(self.context.operator_actor_id())?;
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        tx.batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
            .await
            .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        let access = if write {
            ReviewAccess::Import(secret)
        } else {
            ReviewAccess::MemoryRead(secret)
        };
        recheck_review_access(&tx, &self.context, policy, access).await?;
        if write {
            let key = format!(
                "engram.human-image-identity/v1/{}/{}/{}/{assertion}",
                self.context.tenant_id(),
                self.context.site_id(),
                self.context.purpose()
            );
            tx.query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
                &[&key],
            )
            .await
            .map_err(|_| Error::Database)?;
            recheck_review_access(&tx, &self.context, policy, access).await?;
        }
        let (wire, receipt) =
            retained_source_import(&tx, &self.context, import, native.source_import_contract())
                .await?;
        let source = resolve(&tx, &self.context, policy, assertion).await?;
        if source.assertion.source_import_id != import.as_bytes()
            || source.assertion.source_import_request_sha256 != receipt.request_sha256
        {
            return Err(Error::AccessDenied.into());
        }
        if write {
            require_current_human_review(&tx, &self.context, &source.event).await?;
        }
        let prior = effects::existing(&tx, &self.context, &source, privacy).await?;
        if !write && prior.is_none() {
            return Err(Error::AccessDenied.into());
        }
        let selected = source
            .assertion
            .image
            .as_ref()
            .and_then(|i| i.source.as_ref())
            .ok_or(Error::InvalidEnvelope)?;
        let selection = NativeEvidenceSelection::new(
            import,
            uuid(&selected.event_id)?,
            selected
                .evidence_ref_ordinal
                .and_then(|v| u8::try_from(v).ok())
                .ok_or(Error::InvalidEnvelope)?,
        )?;
        let attempt = SourceImportAttempt {
            tx: &tx,
            context: &self.context,
            admission: &self.ledger.schema_admission,
            policy,
            access,
            wire: &wire,
            evidence: self.evidence.as_deref(),
        };
        let mut prepared = native
            .prepare_source_import(&attempt, Some(selection))
            .await?;
        let original_image = image::verify_many(
            prepared.take_image_projection()?,
            vec![source
                .assertion
                .image
                .clone()
                .ok_or(Error::InvalidEnvelope)?],
        )
        .await?
        .pop()
        .ok_or(Error::AccessDenied)?;
        let verifier = self.evidence.as_deref().ok_or(Error::AccessDenied)?;
        let evidence = if write {
            normalize_identity_evidence_in_transaction(
                &tx,
                verifier.access_context(),
                prepared.exact_sources(),
                verifier,
                std::slice::from_ref(selected),
            )
            .await
        } else {
            reopen_identity_evidence_in_transaction(
                &tx,
                verifier.access_context(),
                prepared.exact_sources(),
                verifier,
                std::slice::from_ref(selected),
            )
            .await
            .and_then(|v| v.ok_or(crate::evidence::EvidenceCatalogError::NotFound))
        }
        .map_err(|error| match error {
            crate::evidence::EvidenceCatalogError::StorageUnavailable => Error::Database,
            _ => Error::AccessDenied,
        })?;
        let segment = evidence
            .get(selected)
            .ok_or(Error::AccessDenied)?
            .segment_id();
        native.recheck_source_import(&attempt, &prepared).await?;
        let new = prior.is_none();
        let effects = prior.map_or_else(|| effects::allocate(&source), |v| Ok(v.effects))?;
        image_entities::apply(
            &tx,
            &self.context,
            &[source.endpoint(&effects)?],
            privacy,
            new,
        )
        .await?;
        if new {
            effects::insert(&tx, &self.context, &source, &effects, privacy, segment).await?;
        }
        let retained = effects::existing(&tx, &self.context, &source, privacy)
            .await?
            .ok_or(Error::AccessDenied)?;
        if retained.effects != effects
            || retained.segment != segment
            || resolve(&tx, &self.context, policy, assertion)
                .await?
                .wire_sha256
                != source.wire_sha256
            || retained_source_import(&tx, &self.context, import, native.source_import_contract())
                .await?
                != (wire.clone(), receipt)
        {
            return Err(Error::AccessDenied.into());
        }
        // Recheck after all potentially blocking Entity/evidence writes and reads.
        image_entities::apply(
            &tx,
            &self.context,
            &[source.endpoint(&effects)?],
            privacy,
            false,
        )
        .await?;
        native.recheck_source_import(&attempt, &prepared).await?;
        if write {
            require_current_human_review(&tx, &self.context, &source.event).await?;
        }
        let checked_at = database_time(&tx).await?;
        recheck_review_access(&tx, &self.context, policy, access).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(ImageIdentityMemory {
            effects,
            reviewed_by_actor_id: uuid(&source.event.source_actor_id)?,
            assertion: source.assertion,
            recorded_at: retained.recorded_at,
            checked_at,
            original_image,
        })
    }
}

async fn resolve(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    id: Uuid,
) -> Result<ImageIdentitySource, Error> {
    let (event, wire_sha256) = retained_human_event(
        tx,
        context,
        policy,
        id,
        image_identity_schema_registrations(),
    )
    .await?;
    super::require_scope(context, &event)?;
    let assertion =
        decode_human_image_identity(&event.payload.as_ref().ok_or(Error::InvalidEnvelope)?.value)
            .map_err(|_| Error::InvalidEnvelope)?;
    Ok(ImageIdentitySource {
        event,
        assertion,
        wire_sha256,
    })
}
