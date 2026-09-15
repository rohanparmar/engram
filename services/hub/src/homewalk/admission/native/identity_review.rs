//! Later HUMAN identity semantics consume an immutable retained import.

use super::mapping::{mapping_inputs, selected_sources};
use super::{
    mapping, CapabilitySecret, Duration, Error, HomewalkAdmissionStore, HomewalkSourceSelection,
    Message, NativeImportAttempt, NativeImportFailure, NativeImportOwner, ReviewAccess, Uuid,
    WorldMemoryProfile,
};
use crate::events::scope_transaction;
use crate::homewalk::admission::human_teaching_resolution::{
    require_current_human_review, retained_human_event,
};
use crate::homewalk::admission::imports::retained_native_import;
use crate::homewalk::admission::review::recheck_review_controller;
use crate::homewalk::identities::{
    mapping::ReviewedNativeIdentityCorrection, normalize_identity_evidence_in_transaction,
};
use engram_core::homewalk_admission::review_schema_registration;
use engram_core::homewalk_demo::decode_review_receipt;
use engram_core::homewalk_ingest::decode_verified_import_request;
use engram_core::proto::HomewalkEntityMapping;
use tokio_postgres::IsolationLevel;

impl HomewalkAdmissionStore<'_> {
    /// Consume a separately admitted HUMAN review without changing import bytes.
    /// Compensate one original SAME with UNRESOLVED or a reviewed SAME target.
    /// Canonical IDs are allocated once by the receiver and exact retries reuse them.
    /// # Errors
    /// Refuses unsupported transitions, stale reviews, changed evidence or expired
    /// controller/HUMAN permissions. Every canonical effect rolls back on failure.
    pub async fn consume_native_identity_review(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        review_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<HomewalkEntityMapping, Error> {
        owner.require_writable()?;
        tokio::time::timeout(
            Duration::from_secs(30),
            Box::pin(self.consume_identity_review(secret, import_id, review_id, profile, owner)),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one transaction keeps original-source checks, compensation, final authorization rechecks and commit visibly ordered"
    )]
    async fn consume_identity_review(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        review_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<HomewalkEntityMapping, Error> {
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
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        let (original_wire, receipt) =
            retained_native_import(&tx, &self.context, import_id).await?;
        let (event, _) = retained_human_event(
            &tx,
            &self.context,
            policy,
            review_id,
            &[review_schema_registration()],
        )
        .await?;
        require_current_human_review(&tx, &self.context, &event).await?;
        let review =
            decode_review_receipt(&event.payload.as_ref().ok_or(Error::AccessDenied)?.value)
                .map_err(|_| Error::InvalidEnvelope)?;
        let prior_id = Uuid::from_slice(&review.supersedes_review_event_id)
            .map_err(|_| Error::InvalidEnvelope)?;
        let (prior_event, _) = retained_human_event(
            &tx,
            &self.context,
            policy,
            prior_id,
            &[review_schema_registration()],
        )
        .await?;
        let prior = decode_review_receipt(
            &prior_event
                .payload
                .as_ref()
                .ok_or(Error::AccessDenied)?
                .value,
        )
        .map_err(|_| Error::AccessDenied)?;
        let request =
            decode_verified_import_request(&original_wire).map_err(|_| Error::AccessDenied)?;
        let mut selected = request.request().clone();
        let reviews = &mut selected
            .import_request
            .as_mut()
            .ok_or(Error::AccessDenied)?
            .review_receipt_event_ids;
        if reviews.len() != 1
            || reviews[0] != prior_id.as_bytes()
            || receipt.entity_mappings.len() != 1
        {
            return Err(Error::UnsupportedContract);
        }
        // Only this ephemeral consuming selection changes. The reserved journal
        // key, original command, receipt and source acquisition all remain intact.
        reviews[0] = review_id.as_bytes().to_vec();
        let wire = selected.encode_to_vec();
        let attempt = NativeImportAttempt {
            tx: &tx,
            context: &self.context,
            admission: &self.ledger.schema_admission,
            policy,
            access: ReviewAccess::Import(secret),
            wire: &wire,
            profile,
            evidence: self.evidence.as_deref(),
        };
        let mut verified = owner
            .verify_sources(&attempt)
            .await
            .map_err(|error| match error {
                NativeImportFailure::Admission(error) => error,
                NativeImportFailure::Evidence(_) => Error::AccessDenied,
            })?;
        let mut inputs = mapping_inputs(&verified.retained)?;
        if inputs.len() != 1 {
            return Err(Error::UnsupportedContract);
        }
        owner
            .read_identity_originals(&attempt, &mut verified, &inputs)
            .await?;
        let replacement = inputs.pop().ok_or(Error::AccessDenied)?;
        let mut original = replacement.clone();
        original.review_id = prior_id;
        original.review = prior;
        let correction = ReviewedNativeIdentityCorrection {
            original,
            replacement,
            original_mapping: receipt.entity_mappings[0].clone(),
        };
        let (parent, _) = selected_sources(&verified, &correction.replacement)?;
        let references = correction
            .replacement
            .review
            .source_evidence
            .iter()
            .map(|source| {
                verified
                    .retained
                    .events()
                    .get(&source.event_id)
                    .and_then(|event| {
                        event
                            .evidence_refs
                            .get(source.evidence_ref_ordinal? as usize)
                    })
                    .cloned()
                    .ok_or(Error::AccessDenied)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if event.evidence_refs != references || references.len() != 1 {
            return Err(Error::AccessDenied);
        }
        let bytes = mapping::charge_mapping_reads(
            &verified,
            std::slice::from_ref(&correction.replacement),
            owner.limits.max_input_bytes,
            owner.mappings.as_ref().ok_or(Error::InvalidConfiguration)?,
        )?;
        let extra = usize::try_from(mapping::source_object(&verified.retained, parent)?.byte_size)
            .map_err(|_| Error::InvalidEnvelope)?;
        if bytes
            .checked_add(extra)
            .is_none_or(|total| total > owner.limits.max_input_bytes)
        {
            return Err(Error::InvalidEnvelope);
        }
        let mut selections = correction.replacement.review.source_evidence.clone();
        selections.push(HomewalkSourceSelection {
            event_id: review_id.as_bytes().to_vec(),
            evidence_ref_ordinal: Some(0),
        });
        let evidence = normalize_identity_evidence_in_transaction(
            &tx,
            &owner.context,
            verified.retained.exact_sources(),
            self.evidence.as_deref().ok_or(Error::AccessDenied)?,
            &selections,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        let mapping = owner
            .mappings
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?
            .apply_correction(
                &tx,
                policy,
                &correction,
                evidence.get(parent).ok_or(Error::AccessDenied)?,
                &verified.retained,
            )
            .await?;
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        owner.recheck(&attempt, &verified).await?;
        require_current_human_review(&tx, &self.context, &event).await?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(mapping)
    }
}
