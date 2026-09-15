//! Read the retained mapping and the current canonical owner under its row locks.
use super::super::canonical::source_hypothesis;
use super::*;
use crate::entities::postgres::{lock_entity_projections, scope_transaction};
use crate::homewalk::admission::qualification::identity::{
    CurrentNativeIdentity, IdentityCheckState,
};
use crate::homewalk::identities::NormalizedEvidenceSelection;
use crate::identity::{load_case, IdentityCaseState};
use engram_core::entity::{
    ActorId, EntityId, EntityStatus, EventId, HumanIdentityOutcome, HypothesisId,
    IdentityResolution, MergeDecisionBasis, MergeSource, ResolutionId,
};
use std::collections::BTreeSet;

impl NativeIdentityMappingOwner {
    pub(crate) async fn lock_identity_inputs(
        &self,
        tx: &Transaction<'_>,
        inputs: &[ReviewedNativeIdentity],
    ) -> Result<(), Error> {
        let keys = inputs
            .iter()
            .map(|input| self.identity_lock_key(input))
            .collect::<Result<BTreeSet<_>, _>>()?;
        for key in keys {
            tx.query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
                &[&key],
            )
            .await
            .map_err(|_| Error::Database)?;
        }
        Ok(())
    }

    pub(crate) async fn lock_identity_reads(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        inputs: &[ReviewedNativeIdentity],
    ) -> Result<(), Error> {
        self.lock_identity_inputs(tx, inputs).await?;
        // Canonical writers also lock projections in EntityId order. Gather the
        // whole report set before reading any candidate, not one sorted pair at a time.
        scope_transaction(tx, &self.entity_context(self.context.operator_actor_id())?)
            .await
            .map_err(|_| Error::Database)?;
        let mut entities = BTreeSet::new();
        for input in inputs {
            let reference = input
                .declaration
                .candidate
                .as_ref()
                .ok_or(Error::InvalidEnvelope)?;
            let Some(row) = tx.query_opt("SELECT observed_entity_id,identity_id FROM engram.homewalk_external_identities WHERE tenant_id=$1 AND site_id=$2 AND producer_namespace=$3 AND purpose=$4 AND source_session_id=$5 AND identity_kind='OBJECT' AND external_identity_id=$6",
                &[&self.context.tenant_id(), &self.context.site_id(), &self.context.producer_namespace(), &self.context.purpose(), &reference.source_session_id, &input.declaration.external_identity_id]).await.map_err(|_| Error::Database)? else { continue; };
            let observed: Uuid = row.get(0);
            let identity: Uuid = row.get(1);
            entities
                .insert(EntityId::from_bytes(*observed.as_bytes()).map_err(|_| Error::Database)?);
            if input.review.decision == HomewalkReviewDecision::ConfirmSame as i32 {
                entities.insert(
                    EntityId::from_bytes(
                        input
                            .review
                            .target_entity_id
                            .as_slice()
                            .try_into()
                            .map_err(|_| Error::InvalidEnvelope)?,
                    )
                    .map_err(|_| Error::InvalidEnvelope)?,
                );
            }
            if !input.review.supersedes_review_event_id.is_empty() {
                continue;
            }
            let Some((event, ids)) = self
                .existing_effect(tx, policy, input, identity, observed)
                .await?
            else {
                continue;
            };
            let Some(corrected) = self
                .retained_correction(tx, policy, input, (event, &ids))
                .await?
            else {
                continue;
            };
            if corrected.input.review.decision == HomewalkReviewDecision::ConfirmSame as i32 {
                entities.insert(
                    EntityId::from_bytes(
                        corrected
                            .input
                            .review
                            .target_entity_id
                            .as_slice()
                            .try_into()
                            .map_err(|_| Error::AccessDenied)?,
                    )
                    .map_err(|_| Error::AccessDenied)?,
                );
            }
        }
        lock_entity_projections(tx, entities)
            .await
            .map_err(|_| Error::AccessDenied)?;
        Ok(())
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one locked read validates the complete signed mapping, canonical NEW/SAME lineage and current projections"
    )]
    pub(crate) async fn read_current_mapping(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        input: &ReviewedNativeIdentity,
        observation: &NormalizedEvidenceSelection,
        retained: &RetainedReviews,
        mapping: Option<&HomewalkEntityMapping>,
    ) -> Result<
        (
            IdentityCheckState,
            Option<CurrentNativeIdentity>,
            Option<Uuid>,
        ),
        Error,
    > {
        self.recheck(tx, policy, input.assessment_id).await?;
        scope_transaction(tx, &self.entity_context(self.context.operator_actor_id())?)
            .await
            .map_err(|_| Error::Database)?;
        if !input.review.supersedes_review_event_id.is_empty() {
            return Err(Error::AccessDenied);
        }
        let reference = input
            .declaration
            .candidate
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let row = tx.query_opt("SELECT identity_id,observed_entity_id,declaration_event_id FROM engram.homewalk_external_identities
            WHERE tenant_id=$1 AND site_id=$2 AND producer_namespace=$3 AND purpose=$4 AND source_session_id=$5
              AND identity_kind='OBJECT' AND external_identity_id=$6",
            &[&self.context.tenant_id(), &self.context.site_id(), &self.context.producer_namespace(), &self.context.purpose(),
                &reference.source_session_id, &input.declaration.external_identity_id]).await.map_err(|_| Error::Database)?;
        let Some(row) = row else {
            return Ok((IdentityCheckState::Unavailable, None, None));
        };
        let identity: Uuid = row.get(0);
        let observed: Uuid = row.get(1);
        if row.get::<_, Uuid>(2) != input.declaration_id {
            return Err(Error::AccessDenied);
        }
        let Some((effect_id, ids)) = self
            .existing_effect(tx, policy, input, identity, observed)
            .await?
        else {
            return Ok((IdentityCheckState::Unavailable, None, None));
        };
        if mapping != Some(&self.existing_human_receipt(input, retained, effect_id, &ids)?) {
            return Err(Error::AccessDenied);
        }

        let count: i64 = tx.query_one("SELECT count(*) FROM engram.homewalk_identity_reviews WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND identity_id=$4",
            &[&self.context.tenant_id(), &self.context.site_id(), &self.context.purpose(), &identity]).await.map_err(|_| Error::Database)?.get(0);
        if count != 1 && count != 2 {
            return Err(Error::AccessDenied);
        }
        let decision = HomewalkReviewDecision::try_from(input.review.decision)
            .map_err(|_| Error::InvalidEnvelope)?;
        match decision {
            HomewalkReviewDecision::Reject if count == 1 => {
                return Ok((IdentityCheckState::Rejected, None, Some(ids.hypothesis)))
            }
            HomewalkReviewDecision::Unresolved => {
                if count != 1 {
                    return Err(Error::AccessDenied);
                }
                return Ok((IdentityCheckState::Unresolved, None, Some(ids.hypothesis)));
            }
            HomewalkReviewDecision::ConfirmNew | HomewalkReviewDecision::ConfirmSame => {}
            HomewalkReviewDecision::Reject | HomewalkReviewDecision::Unspecified => {
                return Err(Error::AccessDenied)
            }
        }
        let (original_state, original_identity, original_hypothesis) = self
            .read_canonical_mapping(tx, policy, input, observation, retained, (effect_id, &ids))
            .await?;
        if count == 2 {
            if original_state == IdentityCheckState::Current {
                return Err(Error::AccessDenied);
            }
            let corrected = self
                .read_correction(tx, policy, input, observation, retained, (effect_id, &ids))
                .await?;
            if corrected.input.review.decision == HomewalkReviewDecision::ConfirmSame as i32 {
                return self
                    .read_canonical_mapping(
                        tx,
                        policy,
                        &corrected.input,
                        observation,
                        retained,
                        (corrected.event_id, &corrected.ids),
                    )
                    .await;
            }
            let observed =
                EntityId::from_bytes(*observed.as_bytes()).map_err(|_| Error::Database)?;
            let projections = lock_entity_projections(tx, [observed])
                .await
                .map_err(|_| Error::AccessDenied)?;
            let source = projections.get(&observed).ok_or(Error::AccessDenied)?;
            let state =
                if source.0 == EntityStatus::Unresolved && source.2.is_none() && source.3.is_none()
                {
                    IdentityCheckState::Unresolved
                } else {
                    IdentityCheckState::NoLongerCurrent
                };
            return Ok((state, None, Some(corrected.ids.hypothesis)));
        }
        Ok((original_state, original_identity, original_hypothesis))
    }

    #[allow(
        clippy::too_many_lines,
        reason = "validate the complete source hypothesis, HUMAN resolution, merge and current projections through one shared read"
    )]
    pub(super) async fn read_canonical_mapping(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        input: &ReviewedNativeIdentity,
        observation: &NormalizedEvidenceSelection,
        retained: &RetainedReviews,
        mapping: (Uuid, &CanonicalIds),
    ) -> Result<
        (
            IdentityCheckState,
            Option<CurrentNativeIdentity>,
            Option<Uuid>,
        ),
        Error,
    > {
        let (effect_id, ids) = mapping;
        let observed = ids.observed;
        let decision = HomewalkReviewDecision::try_from(input.review.decision)
            .map_err(|_| Error::AccessDenied)?;
        if !matches!(
            decision,
            HomewalkReviewDecision::ConfirmNew | HomewalkReviewDecision::ConfirmSame
        ) {
            return Err(Error::AccessDenied);
        }
        let core = |id: Uuid| EntityId::from_bytes(*id.as_bytes()).map_err(|_| Error::Database);
        let resolved = if decision == HomewalkReviewDecision::ConfirmSame {
            Uuid::from_slice(&input.review.target_entity_id).map_err(|_| Error::InvalidEnvelope)?
        } else {
            observed
        };
        let projections = lock_entity_projections(tx, [core(observed)?, core(resolved)?])
            .await
            .map_err(|_| Error::AccessDenied)?;
        for id in [observed, resolved] {
            tx.query_opt("SELECT entity_id FROM engram.entities WHERE tenant_id=$1 AND site_id=$2 AND entity_id=$3 AND entity_type='OBJECT_INSTANCE' AND $4::text=ANY(purpose_scope)",
                &[&self.context.tenant_id(), &self.context.site_id(), &id, &self.context.purpose()]).await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        }

        let receiving_privacy = self
            .receiving
            .entity_scope
            .values()
            .map(engram_core::entity::ScopeValue::as_str)
            .collect::<Vec<_>>();
        tx.query_opt("SELECT entity_id FROM engram.entities WHERE entity_id=$1 AND tenant_id=$2 AND site_id=$3 AND privacy_scope=$4",
            &[&observed, &self.context.tenant_id(), &self.context.site_id(), &receiving_privacy]).await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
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
        let model_actor = actor(input.assessment_id)?;
        let (human_actor, _) = self.review_source(tx, policy, input).await?;
        let case = load_case(
            tx,
            HypothesisId::from_bytes(*ids.hypothesis.as_bytes()).map_err(|_| Error::Database)?,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;

        let resolution = ids.resolution.ok_or(Error::AccessDenied)?;
        let outcome = if decision == HomewalkReviewDecision::ConfirmSame {
            HumanIdentityOutcome::MergeExistingEntity(core(resolved)?)
        } else {
            HumanIdentityOutcome::ConfirmNewEntity
        };
        let expected_hypothesis = source_hypothesis(input, observation, model_actor, ids)?;
        let expected_resolution = IdentityResolution::new(
            ResolutionId::from_bytes(*resolution.as_bytes()).map_err(|_| Error::Database)?,
            EventId::from_bytes(*input.review_id.as_bytes()).map_err(|_| Error::Database)?,
            ActorId::from_bytes(*human_actor.as_bytes()).map_err(|_| Error::Database)?,
            &expected_hypothesis,
            outcome,
        )
        .map_err(|_| Error::AccessDenied)?;
        let audit = case.resolution().ok_or(Error::AccessDenied)?;

        if !crate::entities::postgres::same_hypothesis(case.hypothesis(), &expected_hypothesis)
            || audit.resolution_id.as_bytes() != resolution.as_bytes()
            || audit.resolution_event_id.as_bytes() != input.review_id.as_bytes()
            || audit.actor_id.as_bytes() != human_actor.as_bytes()
            || audit.outcome != outcome
            || audit.selected_probability != expected_resolution.selected_probability()
            || audit.selected_entity_id
                != (decision == HomewalkReviewDecision::ConfirmSame).then_some(core(resolved)?)
            || audit.reason != "Homewalk signed identity review"
        {
            return Err(Error::AccessDenied);
        }

        let source = projections
            .get(&core(observed)?)
            .ok_or(Error::AccessDenied)?;
        let target = projections
            .get(&core(resolved)?)
            .ok_or(Error::AccessDenied)?;
        if source.1.as_slice() != [self.context.purpose()] {
            return Err(Error::AccessDenied);
        }
        let active = |p: &(
            EntityStatus,
            Vec<String>,
            Option<EntityId>,
            Option<engram_core::entity::MergeId>,
        )| p.0 == EntityStatus::Active && p.2.is_none() && p.3.is_none();
        let current = match case.state() {
            IdentityCaseState::ConfirmedNew {
                resolution_id,
                resolution_event_id,
                ..
            } if decision == HomewalkReviewDecision::ConfirmNew => {
                if resolution_id.as_bytes() != resolution.as_bytes()
                    || resolution_event_id.as_bytes() != input.review_id.as_bytes()
                    || ids.merge.is_some()
                    || case.merge().is_some()
                    || case.split().is_some()
                {
                    return Err(Error::AccessDenied);
                }
                active(source)
            }
            IdentityCaseState::Merged {
                merge_id,
                target_entity_id,
                reversed_by,
                ..
            } if decision == HomewalkReviewDecision::ConfirmSame => {
                let merge = case.merge().ok_or(Error::AccessDenied)?;
                let evidence = expected_hypothesis
                    .evidence_segment_ids()
                    .copied()
                    .collect::<Vec<_>>();
                if Some(Uuid::from_bytes(merge_id.into_bytes())) != ids.merge
                    || target_entity_id != core(resolved)?
                    || merge.merge_id != merge_id
                    || merge.decision_basis != MergeDecisionBasis::Human
                    || merge.resolution_id != Some(audit.resolution_id)
                    || merge.target_entity_id != core(resolved)?
                    || merge.source_event_id.as_bytes() != input.review_id.as_bytes()
                    || merge.actor_id.as_bytes() != human_actor.as_bytes()
                    || Some(merge.selected_probability) != audit.selected_probability
                    || merge.evidence_segment_ids.iter().collect::<BTreeSet<_>>()
                        != evidence.iter().collect::<BTreeSet<_>>()
                    || merge.sources
                        != vec![MergeSource::new(core(observed)?, EntityStatus::Unresolved)
                            .map_err(|_| Error::Database)?]
                {
                    return Err(Error::AccessDenied);
                }

                reversed_by.is_none()
                    && case.split().is_none()
                    && source.0 == EntityStatus::Merged
                    && source.2 == Some(core(resolved)?)
                    && source.3 == Some(merge_id)
                    && active(target)
            }
            _ => return Err(Error::AccessDenied),
        };
        if !current {
            return Ok((
                IdentityCheckState::NoLongerCurrent,
                None,
                Some(ids.hypothesis),
            ));
        }
        let (_, mapping_wire_sha256) = self.read_effect(tx, policy, effect_id).await?;
        self.recheck(tx, policy, input.assessment_id).await?;
        Ok((
            IdentityCheckState::Current,
            Some(CurrentNativeIdentity {
                observed,
                resolved,
                hypothesis: ids.hypothesis,
                resolution,
                mapping: effect_id,
                merge: ids.merge,
                declaration: input.declaration_id,
                assessment: input.assessment_id,
                model_actor,
                review: input.review_id,
                human_actor,
                mapping_wire_sha256,
                observation_segment: observation.segment_id(),
            }),
            Some(ids.hypothesis),
        ))
    }
}
