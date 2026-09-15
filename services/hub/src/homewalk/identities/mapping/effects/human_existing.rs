//! Reopen existing identity provenance for HUMAN consumption; never apply effects.

use super::{
    CanonicalIds, Error, HomewalkEntityMapping, HomewalkReviewDecision, NativeIdentityMappingOwner,
    RetainedReviews, ReviewedNativeIdentity, SourceAdmissionPolicySnapshot, Transaction, Uuid,
};
use crate::entities::postgres::lock_entity_projections;
use crate::homewalk::identities::NormalizedEvidenceSelection;
use engram_core::entity::{EntityId, EntityStatus};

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
        if input.review.decision != HomewalkReviewDecision::ConfirmNew as i32 {
            return Err(Error::AccessDenied);
        }
        let (_, current, _) = self
            .read_current_mapping(tx, policy, input, observation, retained, Some(mapping))
            .await?;
        current
            .map(|value| value.resolution_id())
            .ok_or(Error::AccessDenied)
    }

    pub(super) fn existing_human_receipt(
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
            supersedes_mapping_receipt_event_id: ids
                .supersedes
                .map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
        })
    }
}
