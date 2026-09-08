//! Reopen existing identity provenance for HUMAN consumption; never apply effects.

use super::super::canonical::source_hypothesis;
use super::{
    CanonicalIds, Error, HomewalkEntityMapping, HomewalkReviewDecision, NativeIdentityMappingOwner,
    RetainedReviews, ReviewedNativeIdentity, SourceAdmissionPolicySnapshot, Transaction, Uuid,
};
use crate::entities::postgres::lock_entity_projections;
use crate::homewalk::identities::NormalizedEvidenceSelection;
use crate::identity::{load_case, IdentityCaseState};
use engram_core::entity::{EntityId, EntityStatus, HumanIdentityOutcome, HypothesisId};

impl NativeIdentityMappingOwner {
    pub(crate) async fn require_human_claim_endpoints(
        &self,
        tx: &Transaction<'_>,
        observed: Uuid,
        place: Uuid,
    ) -> Result<(), Error> {
        let core =
            |id: Uuid| EntityId::from_bytes(*id.as_bytes()).map_err(|_| Error::InvalidEnvelope);
        let projections = lock_entity_projections(tx, [core(observed)?, core(place)?])
            .await
            .map_err(|_| Error::AccessDenied)?;
        let privacy = self
            .receiving
            .entity_scope
            .values()
            .map(engram_core::entity::ScopeValue::as_str)
            .collect::<Vec<_>>();
        for (id, kind) in [(observed, "OBJECT_INSTANCE"), (place, "PLACE")] {
            let projection = projections.get(&core(id)?).ok_or(Error::AccessDenied)?;
            if projection.0 != EntityStatus::Active
                || projection.2.is_some()
                || projection.3.is_some()
            {
                return Err(Error::AccessDenied);
            }
            tx.query_opt("SELECT entity_id FROM engram.entities WHERE tenant_id=$1 AND site_id=$2
                AND entity_id=$3 AND entity_type=$4 AND purpose_scope=ARRAY[$5::text] AND privacy_scope=$6",
                &[&self.context.tenant_id(), &self.context.site_id(), &id, &kind, &self.context.purpose(), &privacy])
                .await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        }
        Ok(())
    }

    pub(crate) async fn require_existing_human_mapping(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        input: &ReviewedNativeIdentity,
        observation: &NormalizedEvidenceSelection,
        retained: &RetainedReviews,
        mapping: &HomewalkEntityMapping,
    ) -> Result<Uuid, Error> {
        self.recheck(tx, policy, input.assessment_id).await?;
        if input.review.decision != HomewalkReviewDecision::ConfirmNew as i32
            || !input.review.supersedes_review_event_id.is_empty()
        {
            return Err(Error::AccessDenied);
        }
        let candidate = input
            .declaration
            .candidate
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let row = tx.query_opt("SELECT identity_id,observed_entity_id,declaration_event_id FROM engram.homewalk_external_identities
            WHERE tenant_id=$1 AND site_id=$2 AND producer_namespace=$3 AND purpose=$4 AND source_session_id=$5
              AND identity_kind='OBJECT' AND external_identity_id=$6",
            &[&self.context.tenant_id(), &self.context.site_id(), &self.context.producer_namespace(),
                &self.context.purpose(), &candidate.source_session_id, &input.declaration.external_identity_id])
            .await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        let identity: Uuid = row.get(0);
        let observed: Uuid = row.get(1);
        if row.get::<_, Uuid>(2) != input.declaration_id {
            return Err(Error::AccessDenied);
        }
        let entity = EntityId::from_bytes(*observed.as_bytes()).map_err(|_| Error::Database)?;
        let projections = lock_entity_projections(tx, [entity])
            .await
            .map_err(|_| Error::AccessDenied)?;
        let projection = projections.get(&entity).ok_or(Error::AccessDenied)?;
        if projection.0 != EntityStatus::Active || projection.2.is_some() || projection.3.is_some()
        {
            return Err(Error::AccessDenied);
        }
        let (effect_id, ids) = self
            .existing_effect(tx, policy, input, identity, observed)
            .await?
            .ok_or(Error::AccessDenied)?;
        let resolution = ids.resolution.ok_or(Error::AccessDenied)?;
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
        if count != 1 || ids.merge.is_some() {
            return Err(Error::AccessDenied);
        }
        let expected = self.existing_human_receipt(input, retained, effect_id, &ids)?;
        if mapping != &expected {
            return Err(Error::AccessDenied);
        }
        let actor = |id: Uuid| {
            Uuid::from_slice(
                &retained
                    .events()
                    .get(id.as_bytes().as_slice())
                    .ok_or(Error::AccessDenied)?
                    .source_actor_id,
            )
            .map_err(|_| Error::Database)
        };
        let case = load_case(
            tx,
            HypothesisId::from_bytes(*ids.hypothesis.as_bytes()).map_err(|_| Error::Database)?,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        let audit = case.resolution().ok_or(Error::AccessDenied)?;
        if case.hypothesis()
            != &source_hypothesis(input, observation, actor(input.assessment_id)?, &ids)?
            || !matches!(case.state(), IdentityCaseState::ConfirmedNew { resolution_id, resolution_event_id, .. }
                if resolution_id.as_bytes() == resolution.as_bytes() && resolution_event_id.as_bytes() == input.review_id.as_bytes())
            || audit.resolution_id.as_bytes() != resolution.as_bytes()
            || audit.resolution_event_id.as_bytes() != input.review_id.as_bytes()
            || audit.actor_id.as_bytes() != actor(input.review_id)?.as_bytes()
            || audit.outcome != HumanIdentityOutcome::ConfirmNewEntity
            || audit.reason != "Homewalk signed identity review"
            || audit.selected_entity_id.is_some()
            || case.merge().is_some()
            || case.split().is_some()
        {
            return Err(Error::AccessDenied);
        }
        self.recheck(tx, policy, input.assessment_id).await?;
        Ok(resolution)
    }

    fn existing_human_receipt(
        &self,
        input: &ReviewedNativeIdentity,
        retained: &RetainedReviews,
        effect_id: Uuid,
        ids: &CanonicalIds,
    ) -> Result<HomewalkEntityMapping, Error> {
        Ok(HomewalkEntityMapping {
            mapping_version: engram_core::homewalk_demo::IDENTITY_VERSION.into(),
            producer_namespace: self.context.producer_namespace().into(),
            external_candidate_id: input.review.external_candidate_id.clone(),
            observed_entity_id: ids.observed.as_bytes().to_vec(),
            identity_hypothesis_id: ids.hypothesis.as_bytes().to_vec(),
            resolution: input.review.decision,
            alternative_entity_ids: input.review.alternative_entity_ids.clone(),
            source_event_ids: retained
                .request()
                .request()
                .import_request
                .as_ref()
                .ok_or(Error::InvalidEnvelope)?
                .source_event_ids
                .clone(),
            review_event_ids: vec![input.review_id.as_bytes().to_vec()],
            mapping_receipt_event_id: effect_id.as_bytes().to_vec(),
            supersedes_mapping_receipt_event_id: vec![],
        })
    }
}
