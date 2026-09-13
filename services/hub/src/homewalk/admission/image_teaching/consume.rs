//! One ordered transaction: current sources, exact RGB, canonical effects, recheck.
use super::super::{
    human_teaching_resolution::retained_human_event,
    imports::retained_source_import,
    native::SourceImportAttempt,
    review::{recheck_review_access, ReviewAccess},
    NativeEvidenceReadError, NativeEvidenceSelection, NativeImportOwner,
};
use super::{
    claim, decode_human_image_teaching, effects, image, image_teaching_schema_registrations,
    CapabilitySecret, Error, HomewalkAdmissionStore, ImageSource, ImageTeachingResult,
    LocalHomewalkContext,
};
use crate::events::scope_transaction;
use crate::homewalk::identities::normalize_identity_evidence_in_transaction;
use engram_core::{entity::PrivacyScope, source_admission::SourceAdmissionPolicySnapshot};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

impl HomewalkAdmissionStore<'_> {
    /// Create/select both canonical endpoints and append one HUMAN PROPOSED Claim.
    /// This consumes an already admitted source; it grants no Review authority.
    /// # Errors
    /// Refuses unsupported profiles, hidden or changed sources, ambiguous images,
    /// unavailable evidence, expired consent and inconsistent prior effects.
    pub async fn consume_image_teaching(
        &mut self,
        secret: &CapabilitySecret,
        import: Uuid,
        assertion: Uuid,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageTeachingResult, Error> {
        native.require_writable()?;
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.consume_image_source(secret, import, assertion, privacy, native)),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one ordered transaction retains current source, canonical effects and final permission rechecks"
    )]
    async fn consume_image_source(
        &mut self,
        secret: &CapabilitySecret,
        import: Uuid,
        assertion: Uuid,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageTeachingResult, Error> {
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
        let access = ReviewAccess::Import(secret);
        recheck_review_access(&tx, &self.context, policy, access).await?;
        let key = format!(
            "engram.human-image-teaching/v1/{}/{}/{}/{assertion}",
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
        let (wire, receipt) =
            retained_source_import(&tx, &self.context, import, native.source_import_contract())
                .await?;
        let source = resolve(&tx, &self.context, policy, assertion).await?;
        if source.assertion.source_import_id != import.as_bytes()
            || source.assertion.source_import_request_sha256 != receipt.request_sha256
        {
            return Err(Error::AccessDenied);
        }
        let selected = source
            .assertion
            .image
            .as_ref()
            .and_then(|i| i.source.as_ref())
            .ok_or(Error::InvalidEnvelope)?;
        let selection = NativeEvidenceSelection::new(
            import,
            effects::uuid(&selected.event_id)?,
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
            .await
            .map_err(|failure| match NativeEvidenceReadError::from(failure) {
                NativeEvidenceReadError::Admission(error) => error,
                NativeEvidenceReadError::ResourceLimit => Error::InvalidEnvelope,
            })?;
        let coordinate = image::verify(
            prepared.take_image_projection()?,
            source
                .assertion
                .image
                .clone()
                .ok_or(Error::InvalidEnvelope)?,
        )
        .await?;
        let verifier = self.evidence.as_deref().ok_or(Error::AccessDenied)?;
        let evidence = normalize_identity_evidence_in_transaction(
            &tx,
            verifier.access_context(),
            prepared.exact_sources(),
            verifier,
            std::slice::from_ref(selected),
        )
        .await
        .map_err(|error| match error {
            crate::evidence::EvidenceCatalogError::StorageUnavailable => Error::Database,
            _ => Error::AccessDenied,
        })?;
        let segment = evidence
            .get(selected)
            .ok_or(Error::AccessDenied)?
            .segment_id();
        native.recheck_source_import(&attempt, &prepared).await?;
        let prior = effects::existing(&tx, &self.context, &source, privacy).await?;
        let new = prior.is_none();
        let result = prior.map_or_else(|| effects::allocate(&source), Ok)?;
        effects::endpoints(&tx, &self.context, &source, &result, privacy, new).await?;
        claim::append(
            &tx,
            &self.context,
            &source,
            &result,
            &coordinate,
            !new,
            &operator,
        )
        .await?;
        effects::retain(&tx, &self.context, &source, &result, privacy, segment, new).await?;
        if resolve(&tx, &self.context, policy, assertion)
            .await?
            .wire_sha256
            != source.wire_sha256
            || retained_source_import(&tx, &self.context, import, native.source_import_contract())
                .await?
                != (wire.clone(), receipt)
        {
            return Err(Error::AccessDenied);
        }
        native.recheck_source_import(&attempt, &prepared).await?;
        effects::endpoints(&tx, &self.context, &source, &result, privacy, false).await?;
        recheck_review_access(&tx, &self.context, policy, access).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(result)
    }
}

pub(super) async fn resolve(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    id: Uuid,
) -> Result<ImageSource, Error> {
    let (event, wire_sha256) = retained_human_event(
        tx,
        context,
        policy,
        id,
        image_teaching_schema_registrations(),
    )
    .await?;
    super::require_scope(context, &event)?;
    let assertion =
        decode_human_image_teaching(&event.payload.as_ref().ok_or(Error::InvalidEnvelope)?.value)
            .map_err(|_| Error::InvalidEnvelope)?;
    Ok(ImageSource {
        event,
        assertion,
        wire_sha256,
    })
}
