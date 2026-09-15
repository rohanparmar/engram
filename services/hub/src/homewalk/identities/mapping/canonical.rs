//! Reuse the existing Entity, MODEL hypothesis and HUMAN resolution owners.

use super::{Error, NativeIdentityMappingOwner, ReviewedNativeIdentity};
use crate::entities::{postgres, EntityRegistryContext};
use crate::homewalk::admission::review::RetainedReviews;
use crate::identity::{resolve_in_transaction, IdentityResolutionCommand};
use engram_core::entity::{
    ActorId, Entity, EntityId, EntityStatus, EntityType, EventId, EvidenceSegmentId,
    HumanIdentityOutcome, HypothesisId, IdentityCandidate, IdentityCandidateProbability,
    IdentityHypothesis, IdentityHypothesisStatus, ProbabilityTolerance, ResolutionId, SiteId,
};
use engram_core::proto::{homewalk_identity_probability::Candidate, HomewalkReviewDecision};
use tokio_postgres::Transaction;
use uuid::Uuid;

pub(super) struct CanonicalIds {
    pub identity: Uuid,
    pub observed: Uuid,
    pub hypothesis: Uuid,
    pub resolution: Option<Uuid>,
    pub merge: Option<Uuid>,
    pub split: Option<Uuid>,
    pub supersedes: Option<Uuid>,
}

pub(super) async fn new_id(tx: &Transaction<'_>) -> Result<Uuid, Error> {
    tx.query_one("SELECT uuidv7()", &[])
        .await
        .map(|r| r.get(0))
        .map_err(|_| Error::Database)
}

impl NativeIdentityMappingOwner {
    pub(super) async fn review_source(
        &self,
        tx: &Transaction<'_>,
        policy: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
        input: &ReviewedNativeIdentity,
    ) -> Result<(Uuid, [u8; 32]), Error> {
        let (event, wire_sha256) = crate::homewalk::admission::retained_human_event(
            tx,
            &self.context,
            policy,
            input.review_id,
            &[engram_core::homewalk_admission::review_schema_registration()],
        )
        .await?;
        let review = engram_core::homewalk_demo::decode_review_receipt(
            &event.payload.as_ref().ok_or(Error::AccessDenied)?.value,
        )
        .map_err(|_| Error::AccessDenied)?;
        if review != input.review {
            return Err(Error::AccessDenied);
        }
        Ok((
            Uuid::from_slice(&event.source_actor_id).map_err(|_| Error::AccessDenied)?,
            wire_sha256,
        ))
    }

    pub(super) fn entity_context(&self, actor: Uuid) -> Result<EntityRegistryContext, Error> {
        EntityRegistryContext::new(
            self.context.tenant_id(),
            self.context.site_id(),
            actor,
            self.context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)
    }

    pub(super) async fn canonical_effects(
        &self,
        tx: &Transaction<'_>,
        input: &ReviewedNativeIdentity,
        observation: &crate::homewalk::identities::NormalizedEvidenceSelection,
        retained: &RetainedReviews,
        ids: &mut CanonicalIds,
    ) -> Result<(), Error> {
        let model_actor = Uuid::from_slice(
            &retained
                .events()
                .get(input.assessment_id.as_bytes().as_slice())
                .ok_or(Error::AccessDenied)?
                .source_actor_id,
        )
        .map_err(|_| Error::InvalidEnvelope)?;
        let model_context = self.entity_context(model_actor)?;
        postgres::scope_transaction(tx, &model_context)
            .await
            .map_err(|_| Error::Database)?;
        let hypothesis = source_hypothesis(input, observation, model_actor, ids)?;
        postgres::record_hypothesis_in_transaction(
            tx,
            &model_context,
            self.receiving.merge_policy,
            &hypothesis,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        if input.review.decision != HomewalkReviewDecision::Reject as i32 {
            let human_actor = Uuid::from_slice(
                &retained
                    .events()
                    .get(input.review_id.as_bytes().as_slice())
                    .ok_or(Error::AccessDenied)?
                    .source_actor_id,
            )
            .map_err(|_| Error::InvalidEnvelope)?;
            let human_context = self.entity_context(human_actor)?;
            postgres::scope_transaction(tx, &human_context)
                .await
                .map_err(|_| Error::Database)?;
            let outcome = match HomewalkReviewDecision::try_from(input.review.decision) {
                Ok(HomewalkReviewDecision::ConfirmNew) => HumanIdentityOutcome::ConfirmNewEntity,
                Ok(HomewalkReviewDecision::ConfirmSame) => {
                    HumanIdentityOutcome::MergeExistingEntity(
                        EntityId::from_bytes(
                            input
                                .review
                                .target_entity_id
                                .as_slice()
                                .try_into()
                                .map_err(|_| Error::InvalidEnvelope)?,
                        )
                        .map_err(|_| Error::InvalidEnvelope)?,
                    )
                }
                Ok(HomewalkReviewDecision::Unresolved) => HumanIdentityOutcome::RemainUnresolved,
                _ => return Err(Error::InvalidEnvelope),
            };
            let resolution = ids.resolution.ok_or(Error::Database)?;
            let command = IdentityResolutionCommand::new(
                ResolutionId::from_bytes(*resolution.as_bytes()).map_err(|_| Error::Database)?,
                hypothesis.hypothesis_id(),
                EventId::from_bytes(*input.review_id.as_bytes())
                    .map_err(|_| Error::InvalidEnvelope)?,
                outcome,
                "Homewalk signed identity review",
            )
            .map_err(|_| Error::InvalidEnvelope)?;
            let receipt = resolve_in_transaction(tx, &human_context, command)
                .await
                .map_err(|_| Error::AccessDenied)?;
            let merge = receipt
                .case()
                .merge()
                .map(|m| Uuid::from_bytes(m.merge_id.into_bytes()));
            if ids.merge.is_some() && ids.merge != merge {
                return Err(Error::Database);
            }
            ids.merge = merge;
        }
        postgres::scope_transaction(tx, &self.entity_context(self.context.operator_actor_id())?)
            .await
            .map_err(|_| Error::Database)
    }

    pub(super) fn identity_lock_key(
        &self,
        input: &ReviewedNativeIdentity,
    ) -> Result<String, Error> {
        let session = &input
            .declaration
            .candidate
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?
            .source_session_id;
        Ok(format!(
            "engram.native-reviewed-identity/v1:{}:{}:{}:{}:{session}:OBJECT:{}",
            self.context.tenant_id(),
            self.context.site_id(),
            self.context.purpose(),
            self.context.producer_namespace(),
            input.declaration.external_identity_id
        ))
    }

    pub(super) async fn observed_entity(
        &self,
        tx: &Transaction<'_>,
        input: &ReviewedNativeIdentity,
    ) -> Result<(Uuid, Uuid), Error> {
        let session = &input
            .declaration
            .candidate
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?
            .source_session_id;
        let external = &input.declaration.external_identity_id;
        let key = self.identity_lock_key(input)?;
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&key],
        )
        .await
        .map_err(|_| Error::Database)?;
        if let Some(row) = tx.query_opt("SELECT identity_id,observed_entity_id,declaration_event_id FROM engram.homewalk_external_identities
            WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND producer_namespace=$4 AND source_session_id=$5 AND identity_kind='OBJECT' AND external_identity_id=$6",
            &[&self.context.tenant_id(),&self.context.site_id(),&self.context.purpose(),&self.context.producer_namespace(),session,external])
            .await.map_err(|_| Error::Database)? {
            // Original AR IDs are artifact-local. Until explicit continuity is
            // reviewed, another declaration cannot silently adopt the same ID.
            if row.get::<_,Uuid>(2) != input.declaration_id { return Err(Error::AccessDenied); }
            return Ok((row.get(0),row.get(1)));
        }
        let identity = new_id(tx).await?;
        let observed = new_id(tx).await?;
        let entity = Entity::new(
            EntityId::from_bytes(*observed.as_bytes()).map_err(|_| Error::Database)?,
            SiteId::from_bytes(*self.context.site_id().as_bytes()).map_err(|_| Error::Database)?,
            EntityType::ObjectInstance,
            EntityStatus::Unresolved,
            None,
            self.receiving.entity_scope.clone(),
        )
        .map_err(|_| Error::Database)?;
        postgres::create_entity_in_transaction(
            tx,
            &self.entity_context(self.context.operator_actor_id())?,
            &entity,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        tx.execute("INSERT INTO engram.homewalk_external_identities
            (identity_id,tenant_id,site_id,producer_namespace,purpose,purpose_scope,source_session_id,identity_kind,external_identity_id,observed_entity_id,declaration_event_id)
            VALUES($1,$2,$3,$4,$5,ARRAY[$5::text],$6,'OBJECT',$7,$8,$9)",
            &[&identity,&self.context.tenant_id(),&self.context.site_id(),&self.context.producer_namespace(),&self.context.purpose(),session,external,&observed,&input.declaration_id])
            .await.map_err(|_| Error::Database)?;
        Ok((identity, observed))
    }
}

pub(super) fn source_hypothesis(
    input: &ReviewedNativeIdentity,
    observation: &crate::homewalk::identities::NormalizedEvidenceSelection,
    model_actor: Uuid,
    ids: &CanonicalIds,
) -> Result<IdentityHypothesis, Error> {
    let tolerance = ProbabilityTolerance::new(
        f64::from(
            input
                .assessment
                .probability_tolerance_ppm
                .ok_or(Error::InvalidEnvelope)?,
        ) / 1_000_000.0,
    )
    .map_err(|_| Error::InvalidEnvelope)?;
    let candidates = input
        .assessment
        .identity_distribution
        .iter()
        .map(|p| {
            let candidate = match &p.candidate {
                Some(Candidate::NewEntity(true)) => IdentityCandidate::NewEntity,
                Some(Candidate::KnownEntityId(id)) => IdentityCandidate::Known(
                    EntityId::from_bytes(
                        id.as_slice()
                            .try_into()
                            .map_err(|_| Error::InvalidEnvelope)?,
                    )
                    .map_err(|_| Error::InvalidEnvelope)?,
                ),
                _ => return Err(Error::InvalidEnvelope),
            };
            IdentityCandidateProbability::new(
                candidate,
                f64::from(p.probability_ppm.ok_or(Error::InvalidEnvelope)?) / 1_000_000.0,
            )
            .map_err(|_| Error::InvalidEnvelope)
        })
        .collect::<Result<Vec<_>, Error>>()?;
    IdentityHypothesis::new(
        HypothesisId::from_bytes(*ids.hypothesis.as_bytes()).map_err(|_| Error::Database)?,
        EventId::from_bytes(
            observation
                .source()
                .event_id
                .as_slice()
                .try_into()
                .map_err(|_| Error::InvalidEnvelope)?,
        )
        .map_err(|_| Error::InvalidEnvelope)?,
        EntityId::from_bytes(*ids.observed.as_bytes()).map_err(|_| Error::Database)?,
        ActorId::from_bytes(*model_actor.as_bytes()).map_err(|_| Error::InvalidEnvelope)?,
        IdentityHypothesisStatus::Unresolved,
        candidates,
        vec![
            EvidenceSegmentId::from_bytes(*observation.segment_id().as_bytes())
                .map_err(|_| Error::Database)?,
        ],
        tolerance,
    )
    .map_err(|_| Error::InvalidEnvelope)
}
