//! Atomic correction of retained personal HUMAN testimony through canonical owners.
use super::super::{
    human_teaching_resolution::retained_human_event,
    imports::retained_source_import,
    native::SourceImportAttempt,
    postgres::{authorize_in_transaction, lock},
    review::{recheck_review_access, ReviewAccess},
    CapabilityKind, NativeEvidenceReadError, NativeEvidenceSelection, NativeImportOwner,
};
use super::{
    consume, effects, history, image, CapabilitySecret, Error, HomewalkAdmissionStore, ImageSource,
    ImageTeachingResult, LocalHomewalkContext,
};
use crate::{
    claims::{
        append_claim_evidence_relation_in_transaction,
        postgres::append_claim_relation_in_transaction, scope_claim_transaction, ClaimStore,
        ClaimStoreContext,
    },
    corrections::{CorrectionIds, PreparedCorrection},
    events::scope_transaction,
    homewalk::identities::reopen_identity_evidence_in_transaction,
};
use engram_core::{
    claim::Claim,
    entity::PrivacyScope,
    homewalk_image_correction::{
        decode_human_image_correction, image_correction_schema_registrations,
    },
    proto::{scalar_value, EventEnvelope, HomewalkHumanImageCorrection},
    source_admission::SourceAdmissionPolicySnapshot,
};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

/// Exact retained sources selected by the new public correction operation.
pub struct ImageCorrectionSelection {
    pub source_import_id: Uuid,
    pub assertion_event_id: Uuid,
    pub correction_event_id: Uuid,
}

/// Once-allocated canonical correction identities, never a Belief or permission.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ImageCorrectionResult {
    pub correction_event_id: Uuid,
    pub assertion_event_id: Uuid,
    pub source_import_id: Uuid,
    pub target_claim_id: Uuid,
    pub claim_id: Uuid,
    pub object_entity_id: Uuid,
    pub place_entity_id: Uuid,
    pub corrects_edge_id: Uuid,
    pub evidence_edge_id: Uuid,
}

/// Current-authorized retained testimony with its immutable signed rationale.
pub struct ImageCorrectionMemory {
    pub effects: ImageCorrectionResult,
    pub claim: Claim,
    pub assertion: HomewalkHumanImageCorrection,
}

pub(super) struct CorrectionSource {
    pub event: EventEnvelope,
    pub assertion: HomewalkHumanImageCorrection,
    pub wire_sha256: [u8; 32],
}

pub(super) async fn resolve(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    id: Uuid,
) -> Result<CorrectionSource, Error> {
    let (event, wire_sha256) = retained_human_event(
        tx,
        context,
        policy,
        id,
        image_correction_schema_registrations(),
    )
    .await?;
    super::super::image_correction::require_scope(context, &event)?;
    let assertion =
        decode_human_image_correction(&event.payload.as_ref().ok_or(Error::InvalidEnvelope)?.value)
            .map_err(|_| Error::InvalidEnvelope)?;
    Ok(CorrectionSource {
        event,
        assertion,
        wire_sha256,
    })
}

pub(super) fn correlate(
    source: &CorrectionSource,
    original: &ImageSource,
    effects: &ImageTeachingResult,
) -> Result<(), Error> {
    if source.assertion.source_import_id != effects.source_import_id.as_bytes()
        || source.assertion.source_import_request_sha256
            != original.assertion.source_import_request_sha256
        || source.assertion.image_assertion_event_id != effects.assertion_event_id.as_bytes()
        || source.assertion.world_valid_time != original.assertion.world_valid_time
        || source.assertion.scope != original.assertion.scope
        || source.event.source_actor_id != original.event.source_actor_id
        || source
            .assertion
            .correction
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?
            .subject_entity_id
            != effects.object_entity_id.as_bytes()
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}

fn place(source: &CorrectionSource) -> Result<Uuid, Error> {
    match source
        .assertion
        .correction
        .as_ref()
        .and_then(|c| c.corrected_value.as_ref())
        .and_then(|v| v.value.as_ref())
    {
        Some(scalar_value::Value::EntityId(id)) => effects::uuid(id),
        _ => Err(Error::InvalidEnvelope),
    }
}

pub(super) fn result(
    source: &CorrectionSource,
    root: &ImageTeachingResult,
    ids: CorrectionIds,
) -> Result<ImageCorrectionResult, Error> {
    Ok(ImageCorrectionResult {
        correction_event_id: effects::uuid(&source.event.event_id)?,
        assertion_event_id: root.assertion_event_id,
        source_import_id: root.source_import_id,
        target_claim_id: effects::uuid(&source.assertion.target_claim_id)?,
        claim_id: Uuid::from_bytes(ids.new_claim_id().into_bytes()),
        object_entity_id: root.object_entity_id,
        place_entity_id: place(source)?,
        corrects_edge_id: Uuid::from_bytes(ids.corrects_edge_id().into_bytes()),
        evidence_edge_id: Uuid::from_bytes(
            ids.evidence()
                .ok_or(Error::Conflict)?
                .edge_id()
                .into_bytes(),
        ),
    })
}

/// Historical admission alone cannot authorize a new correction. Hold the same
/// digest latch as revocation, then use a fresh database clock and current grant.
async fn current_review(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &CorrectionSource,
) -> Result<(), Error> {
    let event = effects::uuid(&source.event.event_id)?;
    let digest: Vec<u8> = tx.query_opt("SELECT g.token_sha256 FROM engram.homewalk_source_admissions s
        JOIN engram.homewalk_capability_grants g USING(tenant_id,site_id,grant_id)
        WHERE s.tenant_id=$1 AND s.site_id=$2 AND s.event_id=$3 AND s.profile_sha256=$4 AND s.purpose=$5",
        &[&context.tenant_id(), &context.site_id(), &event, &&context.profile_sha256()[..], &context.purpose()])
        .await.map_err(history::database)?.ok_or(Error::AccessDenied)?.get(0);
    lock(tx, &digest).await?;
    let row = tx.query_opt("SELECT g.grant_id FROM engram.homewalk_capability_grants g
        JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id,a.actor_type)=(g.tenant_id,g.site_id,g.actor_id,g.actor_type)
        WHERE g.token_sha256=$1 AND g.tenant_id=$2 AND g.site_id=$3 AND g.profile_sha256=$4
        AND g.producer_namespace=$5 AND g.purpose=$6 AND g.actor_id=$7 AND g.source_role='HUMAN'
        AND g.capability_kind='REVIEW' AND g.issued_at<=clock_timestamp() AND g.expires_at>clock_timestamp()
        AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations r WHERE r.grant_id=g.grant_id)",
        &[&digest, &context.tenant_id(), &context.site_id(), &&context.profile_sha256()[..],
            &context.producer_namespace(), &context.purpose(), &effects::uuid(&source.event.source_actor_id)?])
        .await.map_err(history::database)?;
    row.ok_or(Error::AccessDenied).map(|_| ())
}

impl HomewalkAdmissionStore<'_> {
    /// Append one authorized correction with exact retry and immutable history.
    /// # Errors
    /// Refuses nonpersonal input, changed or inaccessible originals, stale targets,
    /// wrong HUMAN author, missing current permissions or incomplete lineage.
    pub async fn consume_image_correction(
        &mut self,
        secret: &CapabilitySecret,
        selection: &ImageCorrectionSelection,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageCorrectionResult, Error> {
        native.require_writable()?;
        if native.source_import_contract()
            != engram_core::homewalk_source_import::SourceImportContract::Personal
        {
            return Err(Error::UnsupportedContract);
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.correct_image_source(secret, selection, privacy, native)),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one atomic transaction orders source/evidence reads, canonical appends and final current-permission checks"
    )]
    async fn correct_image_source(
        &mut self,
        secret: &CapabilitySecret,
        selection: &ImageCorrectionSelection,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageCorrectionResult, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(history::database)?;
        let operator = self
            .context
            .event_context(self.context.operator_actor_id())?;
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        tx.batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
            .await
            .map_err(history::database)?;
        let context = &self.context;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        let access = ReviewAccess::Import(secret);
        recheck_review_access(&tx, context, policy, access).await?;
        let controller =
            authorize_in_transaction(&tx, context, secret, CapabilityKind::Import).await?;
        let source = resolve(&tx, context, policy, selection.correction_event_id).await?;
        current_review(&tx, context, &source).await?;
        history::lock(&tx, context, true).await?;
        let original = consume::resolve(&tx, context, policy, selection.assertion_event_id).await?;
        let root = effects::existing(&tx, context, &original, privacy)
            .await?
            .ok_or(Error::AccessDenied)?;
        correlate(&source, &original, &root)?;
        if root.source_import_id != selection.source_import_id {
            return Err(Error::AccessDenied);
        }
        let (wire, receipt) = retained_source_import(
            &tx,
            context,
            root.source_import_id,
            native.source_import_contract(),
        )
        .await?;
        if original.assertion.source_import_request_sha256 != receipt.request_sha256 {
            return Err(Error::AccessDenied);
        }
        let selected = original
            .assertion
            .image
            .as_ref()
            .and_then(|image| image.source.as_ref())
            .ok_or(Error::InvalidEnvelope)?;
        let attempt = SourceImportAttempt {
            tx: &tx,
            context,
            admission: &self.ledger.schema_admission,
            policy,
            access,
            wire: &wire,
            evidence: self.evidence.as_deref(),
        };
        let mut prepared = native
            .prepare_source_import(
                &attempt,
                Some(NativeEvidenceSelection::new(
                    root.source_import_id,
                    effects::uuid(&selected.event_id)?,
                    selected
                        .evidence_ref_ordinal
                        .and_then(|v| u8::try_from(v).ok())
                        .ok_or(Error::InvalidEnvelope)?,
                )?),
            )
            .await
            .map_err(|error| match NativeEvidenceReadError::from(error) {
                NativeEvidenceReadError::Admission(error) => error,
                NativeEvidenceReadError::ResourceLimit => Error::InvalidEnvelope,
            })?;
        let coordinate = image::verify(
            prepared.take_image_projection()?,
            original
                .assertion
                .image
                .clone()
                .ok_or(Error::InvalidEnvelope)?,
        )
        .await?;
        let verifier = self.evidence.as_deref().ok_or(Error::AccessDenied)?;
        let normalized = reopen_identity_evidence_in_transaction(
            &tx,
            verifier.access_context(),
            prepared.exact_sources(),
            verifier,
            std::slice::from_ref(selected),
        )
        .await
        .map_err(|e| match e {
            crate::evidence::EvidenceCatalogError::StorageUnavailable => Error::Database,
            _ => Error::AccessDenied,
        })?
        .ok_or(Error::AccessDenied)?;
        let segment = normalized
            .get(selected)
            .ok_or(Error::AccessDenied)?
            .segment_id();
        effects::retain(&tx, context, &original, &root, privacy, segment, false).await?;
        native.recheck_source_import(&attempt, &prepared).await?;
        let (claim, prior) =
            history::read(&tx, context, &original, &root, privacy, policy, &coordinate).await?;
        let result = if let Some(existing) = prior
            .iter()
            .find(|item| item.effects.correction_event_id == selection.correction_event_id)
        {
            existing.effects.clone()
        } else {
            if prior.len() >= 32 {
                return Err(Error::Conflict);
            }
            let target = prior.last().map_or(&claim, |item| &item.claim);
            if source.assertion.target_claim_id != target.claim_id().as_bytes() {
                return Err(Error::Conflict);
            }
            let ids = history::ids(Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(), &original)?;
            let candidate =
                crate::corrections::image::prepare(target, &source.assertion, &source.event, ids)
                    .map_err(|_| Error::Conflict)?;
            let result = result(&source, &root, ids)?;
            history::endpoints(
                &tx,
                context,
                root.object_entity_id,
                &[result.place_entity_id],
                privacy,
            )
            .await?;
            current_review(&tx, context, &source).await?;
            recheck_review_access(&tx, context, policy, access).await?;
            append(
                &tx,
                context,
                &source,
                &result,
                &candidate,
                root.claim_id,
                controller.grant_id(),
            )
            .await?;
            scope_transaction(&tx, &operator)
                .await
                .map_err(|_| Error::Database)?;
            result
        };
        // Reconstruction checks the exact retained audit as well as every incident
        // Edge. A conflicting append never commits a partially created Claim.
        let (_, all) =
            history::read(&tx, context, &original, &root, privacy, policy, &coordinate).await?;
        if !all.iter().any(|item| item.effects == result) {
            return Err(Error::Conflict);
        }
        if resolve(&tx, context, policy, selection.correction_event_id)
            .await?
            .wire_sha256
            != source.wire_sha256
            || consume::resolve(&tx, context, policy, selection.assertion_event_id)
                .await?
                .wire_sha256
                != original.wire_sha256
            || retained_source_import(
                &tx,
                context,
                root.source_import_id,
                native.source_import_contract(),
            )
            .await?
                != (wire.clone(), receipt)
        {
            return Err(Error::AccessDenied);
        }
        effects::endpoints(&tx, context, &original, &root, privacy, false).await?;
        native.recheck_source_import(&attempt, &prepared).await?;
        current_review(&tx, context, &source).await?;
        recheck_review_access(&tx, context, policy, access).await?;
        tx.commit().await.map_err(history::database)?;
        Ok(result)
    }
}

async fn append(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &CorrectionSource,
    effect: &ImageCorrectionResult,
    candidate: &PreparedCorrection,
    root: Uuid,
    controller: Uuid,
) -> Result<(), Error> {
    let actor = effects::uuid(&source.event.source_actor_id)?;
    let scope = ClaimStoreContext::new(
        context.tenant_id(),
        context.site_id(),
        actor,
        context.purpose(),
    )
    .map_err(|_| Error::InvalidConfiguration)?;
    scope_claim_transaction(tx, &scope)
        .await
        .map_err(super::super::native::human_teaching_claim::claim_error)?;
    // One source may own only the exact once-allocated canonical effect.
    if !tx.query("SELECT claim_id FROM engram.claims WHERE tenant_id=$1 AND site_id=$2 AND source_event_id=$3 LIMIT 1",
        &[&context.tenant_id(), &context.site_id(), &effect.correction_event_id]).await.map_err(history::database)?.is_empty() {
        return Err(Error::Conflict);
    }
    ClaimStore::append_claim_in_transaction(tx, &scope, candidate.claim())
        .await
        .map_err(super::super::native::human_teaching_claim::claim_error)?;
    append_claim_relation_in_transaction(tx, &scope, candidate.relation())
        .await
        .map_err(super::super::native::human_teaching_claim::claim_error)?;
    append_claim_evidence_relation_in_transaction(
        tx,
        &scope,
        candidate.evidence_relation().ok_or(Error::Conflict)?,
    )
    .await
    .map_err(super::super::native::human_teaching_claim::claim_error)?;
    let trace = (!source.event.trace_id.is_empty()).then_some(source.event.trace_id.clone());
    let row = tx.query_opt("SELECT correction_event_id FROM engram.append_image_memory_correction_audit($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
        &[&effect.correction_event_id, &context.tenant_id(), &context.site_id(), &effect.target_claim_id, &effect.claim_id,
            &effect.corrects_edge_id, &effect.evidence_edge_id, &actor, &trace, &vec![context.purpose()], &root, &controller])
        .await.map_err(history::database)?;
    if row.is_none() {
        return Err(Error::Conflict);
    }
    Ok(())
}
