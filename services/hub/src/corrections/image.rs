//! Canonical append content for the explicitly authorized local HUMAN profile.
use super::{
    claim_id, entity_id, event_id, scope_matches, world_valid_interval, Claim, ClaimProposition,
    ClaimProvenance, ClaimRelationKind, ClaimStatus, CorrectionError as Error, CorrectionIds,
    EdgeProvenance, EdgeScope, EvidenceRelationKind, NewClaim, NewClaimEvidenceRelation,
    NewClaimRelation, Predicate, PreparedCorrection, Proposer, ProposerVersion, StructuredValue,
};
use engram_core::{
    claim::ScalarValue,
    entity::{ActorId, Probability},
    proto::{scalar_value, EventEnvelope, HomewalkHumanImageCorrection},
};

/// Source integrity and current local capabilities are checked by the consuming
/// transaction. This pure transformation neither issues Authority nor promotes a Belief.
pub(crate) fn prepare(
    target: &Claim,
    intent: &HomewalkHumanImageCorrection,
    event: &EventEnvelope,
    ids: CorrectionIds,
) -> Result<PreparedCorrection, Error> {
    let correction = intent.correction.as_ref().ok_or(Error::InvalidRequest)?;
    let replacement = match correction
        .corrected_value
        .as_ref()
        .and_then(|v| v.value.as_ref())
    {
        Some(scalar_value::Value::EntityId(id)) => entity_id(id)?,
        _ => return Err(Error::InvalidRequest),
    };
    let actor = ActorId::from_bytes(*super::uuid_v7(&event.source_actor_id)?.as_bytes())
        .map_err(|_| Error::InvalidRequest)?;
    let valid = world_valid_interval(
        intent
            .world_valid_time
            .as_ref()
            .ok_or(Error::InvalidRequest)?,
    )?;
    if target.claim_id() != claim_id(&intent.target_claim_id)?
        || ids.new_claim_id() == target.claim_id()
        || correction.predicate != "normal_location"
        || target.proposition().predicate().as_str() != "normal_location"
        || target.proposition().subject() != entity_id(&correction.subject_entity_id)?
        || !matches!(target.proposition().value(), ScalarValue::Entity(old) if *old != replacement)
        || target.proposition().unit().is_some()
        || target.valid_time() != valid
        || !scope_matches(
            intent.scope.as_ref().ok_or(Error::InvalidRequest)?,
            target.scope(),
        )
        || target.provenance().proposed_by_actor_id() != actor
        || !matches!(target.provenance().proposer(), Proposer::Human(_))
        || target.status() != ClaimStatus::Proposed
        || target.authority_receipt().is_some()
    {
        return Err(Error::InvalidRequest);
    }
    let provenance = ClaimProvenance::new(
        event_id(&event.event_id)?,
        actor,
        Proposer::Human(
            ProposerVersion::new("engram.human-image-normal-location-correction/v1")
                .map_err(|_| Error::InvalidRequest)?,
        ),
    );
    // The complete rationale and correlation remain in the independently signed
    // source Event. The version identifies this deterministic transformation.
    let metadata = StructuredValue::empty();
    let claim = NewClaim::new(
        ids.new_claim_id(),
        ClaimProposition::new(
            target.proposition().subject(),
            Predicate::new("normal_location").map_err(|_| Error::InvalidRequest)?,
            ScalarValue::Entity(replacement),
            None,
        ),
        valid,
        provenance.clone(),
        target.scope().clone(),
        target.embodiment_constraints().clone(),
        None,
        Probability::new(intent.initial_confidence.ok_or(Error::InvalidRequest)?)
            .map_err(|_| Error::InvalidRequest)?,
        ClaimStatus::Proposed,
        metadata.clone(),
    )
    .map_err(|_| Error::InvalidRequest)?;
    let scope = EdgeScope::new(
        target.scope().tenant_id(),
        target.scope().site_id(),
        target.scope().purpose().clone(),
    );
    let provenance = EdgeProvenance::new(provenance, None);
    let relation = NewClaimRelation::new(
        ids.corrects_edge_id(),
        ids.new_claim_id(),
        target.claim_id(),
        ClaimRelationKind::Corrects,
        provenance.clone(),
        scope.clone(),
        metadata.clone(),
    )
    .map_err(|_| Error::InvalidRequest)?;
    let evidence = ids.evidence().ok_or(Error::InvalidRequest)?;
    let evidence_relation = Some(NewClaimEvidenceRelation::new(
        evidence.edge_id(),
        ids.new_claim_id(),
        evidence.reference(),
        EvidenceRelationKind::DerivedFrom,
        provenance,
        scope,
        metadata,
    ));
    Ok(PreparedCorrection {
        claim,
        relation,
        evidence_relation,
    })
}
