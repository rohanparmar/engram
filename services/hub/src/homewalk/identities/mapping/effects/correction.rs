//! Consume a later HUMAN review through the canonical compensating-history owner.

use super::*;
use crate::entities::postgres::scope_transaction;
use crate::homewalk::admission::qualification::identity::IdentityCheckState;
use crate::homewalk::identities::mapping::ReviewedNativeIdentityCorrection;
use crate::homewalk::identities::NormalizedEvidenceSelection;
use crate::identity::{reverse_merge_in_transaction, IdentityReverseMergeCommand};
use engram_core::entity::{
    ActorId, EntityId, EventId, HumanIdentityOutcome, IdentityResolution, MergeId, ResolutionId,
    SplitId,
};

pub(super) struct RetainedCorrection {
    pub(super) event_id: Uuid,
    pub(super) input: ReviewedNativeIdentity,
    pub(super) ids: CanonicalIds,
    review_evidence: Vec<engram_core::proto::EvidenceReference>,
}

pub(crate) fn require_correction_shape(
    original: &ReviewedNativeIdentity,
    replacement: &ReviewedNativeIdentity,
) -> Result<(), Error> {
    let mut expected = original.review.clone();
    expected.decision = replacement.review.decision;
    expected
        .target_entity_id
        .clone_from(&replacement.review.target_entity_id);
    expected
        .alternative_entity_ids
        .clone_from(&replacement.review.alternative_entity_ids);
    expected.supersedes_review_event_id = original.review_id.as_bytes().to_vec();
    if replacement.review != expected
        || original.review_id == replacement.review_id
        || original.declaration_id != replacement.declaration_id
        || original.declaration != replacement.declaration
        || original.assessment_id != replacement.assessment_id
        || original.assessment != replacement.assessment
    {
        return Err(Error::AccessDenied);
    }
    // Compensate one original SAME through a new HUMAN resolution. CONFIRM_NEW
    // and further correction cycles retain their separate forward-history contract.
    if !original.review.supersedes_review_event_id.is_empty()
        || original.review.decision != HomewalkReviewDecision::ConfirmSame as i32
        || !matches!(
            HomewalkReviewDecision::try_from(replacement.review.decision),
            Ok(HomewalkReviewDecision::Unresolved | HomewalkReviewDecision::ConfirmSame)
        )
    {
        return Err(Error::UnsupportedContract);
    }
    Ok(())
}

impl NativeIdentityMappingOwner {
    pub(super) async fn retained_correction(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        original: &ReviewedNativeIdentity,
        prior_mapping: (Uuid, &CanonicalIds),
    ) -> Result<Option<RetainedCorrection>, Error> {
        let (original_event, prior) = prior_mapping;
        let Some(row) = tx.query_opt("SELECT mapping_event_id,review_event_id FROM engram.homewalk_identity_reviews
            WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND identity_id=$4 AND supersedes_mapping_event_id=$5",
            &[&self.context.tenant_id(), &self.context.site_id(), &self.context.purpose(), &prior.identity, &original_event])
            .await.map_err(|_| Error::Database)? else { return Ok(None); };
        let review_id: Uuid = row.get(1);
        let (event, _) = crate::homewalk::admission::retained_human_event(
            tx,
            &self.context,
            policy,
            review_id,
            &[engram_core::homewalk_admission::review_schema_registration()],
        )
        .await?;
        let mut replacement = original.clone();
        replacement.review_id = review_id;
        replacement.review = engram_core::homewalk_demo::decode_review_receipt(
            &event.payload.as_ref().ok_or(Error::AccessDenied)?.value,
        )
        .map_err(|_| Error::AccessDenied)?;
        require_correction_shape(original, &replacement)?;
        let (id, next) = self
            .existing_effect(tx, policy, &replacement, prior.identity, prior.observed)
            .await?
            .ok_or(Error::AccessDenied)?;
        if row.get::<_, Uuid>(0) != id || next.supersedes != Some(original_event) {
            return Err(Error::AccessDenied);
        }
        Ok(Some(RetainedCorrection {
            event_id: id,
            input: replacement,
            ids: next,
            review_evidence: event.evidence_refs,
        }))
    }

    pub(super) async fn read_correction(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        original: &ReviewedNativeIdentity,
        observation: &NormalizedEvidenceSelection,
        retained: &RetainedReviews,
        prior_mapping: (Uuid, &CanonicalIds),
    ) -> Result<RetainedCorrection, Error> {
        let corrected = self
            .retained_correction(tx, policy, original, prior_mapping)
            .await?
            .ok_or(Error::AccessDenied)?;
        if corrected.review_evidence.as_slice() != std::slice::from_ref(observation.selector()) {
            return Err(Error::AccessDenied);
        }
        self.check_compensation(
            tx,
            policy,
            observation,
            &corrected.input,
            prior_mapping,
            &corrected.ids,
        )
        .await?;
        let model_actor = Uuid::from_slice(
            &retained
                .events()
                .get(original.assessment_id.as_bytes().as_slice())
                .ok_or(Error::AccessDenied)?
                .source_actor_id,
        )
        .map_err(|_| Error::AccessDenied)?;
        let expected = super::super::canonical::source_hypothesis(
            &corrected.input,
            observation,
            model_actor,
            &corrected.ids,
        )?;
        let case = crate::identity::load_case(tx, expected.hypothesis_id())
            .await
            .map_err(|_| Error::AccessDenied)?;
        if !crate::entities::postgres::same_hypothesis(case.hypothesis(), &expected) {
            return Err(Error::AccessDenied);
        }
        Ok(corrected)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep original-history validation, exact retry, compensation and final source recheck in one ordered owner operation"
    )]
    pub(crate) async fn apply_correction(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        correction: &ReviewedNativeIdentityCorrection,
        observation: &NormalizedEvidenceSelection,
        retained: &RetainedReviews,
    ) -> Result<HomewalkEntityMapping, Error> {
        self.require_writable()?;
        let original = &correction.original;
        let replacement = &correction.replacement;
        require_correction_shape(original, replacement)?;
        self.recheck(tx, policy, original.assessment_id).await?;
        let (identity, observed) = self.observed_entity(tx, original).await?;
        self.lock_identity_reads(tx, policy, &[original.clone(), replacement.clone()])
            .await?;
        let (original_event, original_ids) = self
            .existing_effect(tx, policy, original, identity, observed)
            .await?
            .ok_or(Error::AccessDenied)?;
        if self.existing_human_receipt(original, retained, original_event, &original_ids)?
            != correction.original_mapping
        {
            return Err(Error::AccessDenied);
        }
        if let Some((event, ids)) = self
            .existing_effect(tx, policy, replacement, identity, observed)
            .await?
        {
            let (_, _, current_hypothesis) = self
                .read_current_mapping(
                    tx,
                    policy,
                    original,
                    observation,
                    retained,
                    Some(&correction.original_mapping),
                )
                .await?;
            if current_hypothesis != Some(ids.hypothesis) {
                return Err(Error::AccessDenied);
            }
            return self.existing_human_receipt(replacement, retained, event, &ids);
        }
        let count: i64 = tx
            .query_one(
                "SELECT count(*) FROM engram.homewalk_identity_reviews
            WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND identity_id=$4",
                &[
                    &self.context.tenant_id(),
                    &self.context.site_id(),
                    &self.context.purpose(),
                    &identity,
                ],
            )
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        if count != 1 {
            return Err(Error::Conflict);
        }
        let (original_state, _, _) = self
            .read_current_mapping(
                tx,
                policy,
                original,
                observation,
                retained,
                Some(&correction.original_mapping),
            )
            .await?;
        if original_state != IdentityCheckState::Current {
            return Err(Error::Conflict);
        }
        let (actor, _) = self.review_source(tx, policy, replacement).await?;
        let human = self.entity_context(actor)?;
        scope_transaction(tx, &human)
            .await
            .map_err(|_| Error::Database)?;
        let split = new_id(tx).await?;
        reverse_merge_in_transaction(
            tx,
            &human,
            IdentityReverseMergeCommand::new(
                SplitId::from_bytes(*split.as_bytes()).map_err(|_| Error::Database)?,
                MergeId::from_bytes(*original_ids.merge.ok_or(Error::Conflict)?.as_bytes())
                    .map_err(|_| Error::Database)?,
                EventId::from_bytes(*replacement.review_id.as_bytes())
                    .map_err(|_| Error::InvalidEnvelope)?,
            ),
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        let mut ids = CanonicalIds {
            identity,
            observed,
            hypothesis: new_id(tx).await?,
            resolution: Some(new_id(tx).await?),
            merge: None,
            split: Some(split),
            supersedes: Some(original_event),
        };
        self.canonical_effects(tx, replacement, observation, retained, &mut ids)
            .await?;
        let event = new_id(tx).await?;
        self.append_effect(
            tx,
            policy,
            event,
            replacement,
            &effect(self, replacement, &ids),
        )
        .await?;
        self.index_effect(tx, replacement, event, &ids).await?;
        self.check_compensation(
            tx,
            policy,
            observation,
            replacement,
            (original_event, &original_ids),
            &ids,
        )
        .await?;
        if replacement.review.decision == HomewalkReviewDecision::ConfirmSame as i32 {
            let (corrected_state, _, _) = self
                .read_canonical_mapping(
                    tx,
                    policy,
                    replacement,
                    observation,
                    retained,
                    (event, &ids),
                )
                .await?;
            if corrected_state != IdentityCheckState::Current {
                return Err(Error::AccessDenied);
            }
        }
        self.recheck(tx, policy, original.assessment_id).await?;
        self.existing_human_receipt(replacement, retained, event, &ids)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep the exact original HUMAN Split evidence and replacement resolution bindings in one compensation proof"
    )]
    async fn check_compensation(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        observation: &NormalizedEvidenceSelection,
        replacement: &ReviewedNativeIdentity,
        prior_mapping: (Uuid, &CanonicalIds),
        next: &CanonicalIds,
    ) -> Result<(), Error> {
        let (original_event, prior) = prior_mapping;
        if next.identity != prior.identity
            || next.observed != prior.observed
            || next.supersedes != Some(original_event)
        {
            return Err(Error::AccessDenied);
        }
        scope_transaction(tx, &self.entity_context(self.context.operator_actor_id())?)
            .await
            .map_err(|_| Error::Database)?;
        let (actor, wire_sha256) = self.review_source(tx, policy, replacement).await?;
        let context = crate::evidence::EvidenceAccessContext::new(
            *self.context.tenant_id().as_bytes(),
            *self.context.site_id().as_bytes(),
            *self.context.operator_actor_id().as_bytes(),
            self.context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)?;
        let review_segment = observation
            .existing_matching_event_segment(tx, &context, replacement.review_id, &wire_sha256)
            .await
            .map_err(|_| Error::AccessDenied)?;
        let core = |id: Uuid| {
            engram_core::entity::HypothesisId::from_bytes(*id.as_bytes())
                .map_err(|_| Error::Database)
        };
        let old = crate::identity::load_case(tx, core(prior.hypothesis)?)
            .await
            .map_err(|_| Error::AccessDenied)?;
        let new = crate::identity::load_case(tx, core(next.hypothesis)?)
            .await
            .map_err(|_| Error::AccessDenied)?;
        let split = old.split().ok_or(Error::AccessDenied)?;
        let resolution = new.resolution().ok_or(Error::AccessDenied)?;
        let selected = match HomewalkReviewDecision::try_from(replacement.review.decision) {
            Ok(HomewalkReviewDecision::Unresolved) => None,
            Ok(HomewalkReviewDecision::ConfirmSame) => Some(
                EntityId::from_bytes(
                    replacement
                        .review
                        .target_entity_id
                        .as_slice()
                        .try_into()
                        .map_err(|_| Error::AccessDenied)?,
                )
                .map_err(|_| Error::AccessDenied)?,
            ),
            _ => return Err(Error::AccessDenied),
        };
        let outcome = selected.map_or(
            HumanIdentityOutcome::RemainUnresolved,
            HumanIdentityOutcome::MergeExistingEntity,
        );
        let expected_resolution = IdentityResolution::new(
            ResolutionId::from_bytes(*next.resolution.ok_or(Error::AccessDenied)?.as_bytes())
                .map_err(|_| Error::AccessDenied)?,
            EventId::from_bytes(*replacement.review_id.as_bytes())
                .map_err(|_| Error::AccessDenied)?,
            ActorId::from_bytes(*actor.as_bytes()).map_err(|_| Error::AccessDenied)?,
            new.hypothesis(),
            outcome,
        )
        .map_err(|_| Error::AccessDenied)?;
        if Some(Uuid::from_bytes(split.split_id.into_bytes())) != next.split
            || Some(Uuid::from_bytes(split.compensates_merge_id.into_bytes())) != prior.merge
            || split.source_event_id.as_bytes() != replacement.review_id.as_bytes()
            || split.actor_id.as_bytes() != actor.as_bytes()
            || split.evidence_segment_ids.len() != 1
            || split.evidence_segment_ids[0].as_bytes() != review_segment.as_bytes()
            || Some(Uuid::from_bytes(resolution.resolution_id.into_bytes())) != next.resolution
            || resolution.resolution_event_id.as_bytes() != replacement.review_id.as_bytes()
            || resolution.actor_id.as_bytes() != actor.as_bytes()
            || resolution.outcome != outcome
            || resolution.selected_entity_id != selected
            || resolution.selected_probability != expected_resolution.selected_probability()
            || resolution.reason != "Homewalk signed identity review"
            || new.hypothesis().observed_entity_id().as_bytes() != prior.observed.as_bytes()
            || old.hypothesis().observed_entity_id() != new.hypothesis().observed_entity_id()
            || old.hypothesis().evidence_segment_ids().collect::<Vec<_>>()
                != new.hypothesis().evidence_segment_ids().collect::<Vec<_>>()
            || new
                .merge()
                .map(|merge| Uuid::from_bytes(merge.merge_id.into_bytes()))
                != next.merge
            || next.merge.is_some() != selected.is_some()
            || (selected.is_none() && new.split().is_some())
        {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }
}
