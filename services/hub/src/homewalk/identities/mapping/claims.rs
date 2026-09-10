//! Canonical append-only MODEL Claims within the native import transaction.

use engram_core::claim::{
    ClaimProposition, ClaimProvenance, ClaimStatus, EmbodimentConstraints, ExactTimestamp,
    NewClaim, Predicate, Proposer, ScalarValue, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
    NewClaimEvidenceRelation,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability};
use engram_core::proto::{
    homewalk_world_candidate::ProposedValue, scalar_value::Value, HomewalkReviewDecision,
    HomewalkWorldCandidate,
};
use prost_types::{value::Kind, Struct};
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{Error, NativeIdentityMappingOwner, ReviewedNativeIdentity};
use crate::claims::{
    append_claim_evidence_relation_in_transaction, scope_claim_transaction, ClaimStore,
    ClaimStoreContext,
};
use crate::homewalk::admission::review::RetainedReviews;
use crate::homewalk::identities::NormalizedIdentityEvidence;

impl NativeIdentityMappingOwner {
    pub(super) async fn append_proposed_claim(
        &self,
        tx: &Transaction<'_>,
        input: &ReviewedNativeIdentity,
        observed: Uuid,
        retained: &RetainedReviews,
        evidence: Option<&NormalizedIdentityEvidence>,
        source_policy: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    ) -> Result<Option<Uuid>, Error> {
        let Some(policy) = &self.claims else {
            return Ok(None);
        };
        if !matches!(
            HomewalkReviewDecision::try_from(input.review.decision),
            Ok(HomewalkReviewDecision::ConfirmNew | HomewalkReviewDecision::ConfirmSame)
        ) {
            return Ok(None);
        }
        let candidate = retained
            .correlation()
            .batch()
            .candidates
            .iter()
            .find(|candidate| {
                candidate.external_candidate_id == input.assessment.external_candidate_id
            })
            .ok_or(Error::AccessDenied)?;
        let place = canonical_place(candidate)?;
        if candidate
            .quality_profile
            .as_ref()
            .and_then(|q| q.artifact.as_ref())
            != Some(policy.artifact())
            || input.assessment.model_binding_event_id != policy.model_binding().as_bytes()
        {
            return Err(Error::AccessDenied);
        }
        let resolved = crate::homewalk::model_bindings::resolve_in_transaction(
            tx,
            &self.model,
            source_policy,
            input.assessment_id,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        let model_actor = Uuid::from_slice(
            &retained
                .events()
                .get(input.assessment_id.as_bytes().as_slice())
                .ok_or(Error::AccessDenied)?
                .source_actor_id,
        )
        .map_err(|_| Error::InvalidEnvelope)?;
        let context = ClaimStoreContext::new(
            self.context.tenant_id(),
            self.context.site_id(),
            model_actor,
            self.context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)?;
        scope_claim_transaction(tx, &context)
            .await
            .map_err(claim_error)?;
        self.require_endpoint_type(tx, observed, "OBJECT_INSTANCE")
            .await?;
        self.require_endpoint_type(tx, place, "PLACE").await?;
        let provenance = ClaimProvenance::new(
            EventId::from_bytes(input.assessment_id.into_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            ActorId::from_bytes(model_actor.into_bytes()).map_err(|_| Error::InvalidEnvelope)?,
            Proposer::Model(resolved.provenance().clone()),
        );
        let claim = self.proposed_claim(input, observed, place, candidate, provenance)?;
        ClaimStore::append_claim_in_transaction(tx, &context, &claim)
            .await
            .map_err(claim_error)?;
        append_derivations(
            tx,
            &context,
            &claim,
            candidate,
            evidence.ok_or(Error::AccessDenied)?,
        )
        .await?;
        crate::entities::postgres::scope_transaction(
            tx,
            &self.entity_context(self.context.operator_actor_id())?,
        )
        .await
        .map_err(|_| Error::Database)?;
        Ok(Some(Uuid::from_bytes(claim.claim_id().into_bytes())))
    }

    fn proposed_claim(
        &self,
        input: &ReviewedNativeIdentity,
        observed: Uuid,
        place: Uuid,
        candidate: &HomewalkWorldCandidate,
        provenance: ClaimProvenance,
    ) -> Result<NewClaim, Error> {
        let policy = self.claims.as_ref().ok_or(Error::InvalidConfiguration)?;
        NewClaim::new(
            ClaimId::from_bytes(self.claim_id(input)?.into_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            ClaimProposition::new(
                EntityId::from_bytes(observed.into_bytes()).map_err(|_| Error::InvalidEnvelope)?,
                Predicate::new(candidate.predicate.clone()).map_err(|_| Error::InvalidEnvelope)?,
                ScalarValue::Entity(
                    EntityId::from_bytes(place.into_bytes()).map_err(|_| Error::InvalidEnvelope)?,
                ),
                None,
            ),
            valid_time(candidate)?,
            provenance,
            policy.scope().clone(),
            EmbodimentConstraints::new(vec![]).map_err(|_| Error::InvalidEnvelope)?,
            None,
            Probability::new(
                f64::from(
                    input
                        .assessment
                        .initial_confidence_ppm
                        .ok_or(Error::InvalidEnvelope)?,
                ) / 1_000_000.0,
            )
            .map_err(|_| Error::InvalidEnvelope)?,
            ClaimStatus::Proposed,
            metadata(input, policy.artifact().content_hash.as_slice())?,
        )
        .map_err(|_| Error::InvalidEnvelope)
    }

    fn claim_id(&self, input: &ReviewedNativeIdentity) -> Result<Uuid, Error> {
        framed_id(
            b"engram.native-proposed-claim/v1\0",
            input.assessment_id,
            &[
                self.context.tenant_id().as_bytes(),
                self.context.site_id().as_bytes(),
                self.context.purpose().as_bytes(),
                self.context.producer_namespace().as_bytes(),
                input.assessment_id.as_bytes(),
                &input.assessment.candidate_sha256,
            ],
        )
    }

    async fn require_endpoint_type(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
        kind: &str,
    ) -> Result<(), Error> {
        let privacy = self
            .receiving
            .entity_scope
            .values()
            .map(engram_core::entity::ScopeValue::as_str)
            .collect::<Vec<_>>();
        tx.query_opt("SELECT entity_id FROM engram.entities WHERE tenant_id=$1 AND site_id=$2
            AND entity_id=$3 AND entity_type=$4 AND purpose_scope=ARRAY[$5::text] AND privacy_scope=$6 FOR SHARE",
            &[&self.context.tenant_id(),&self.context.site_id(),&id,&kind,&self.context.purpose(),&privacy])
            .await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        Ok(())
    }
}

async fn append_derivations(
    tx: &Transaction<'_>,
    context: &ClaimStoreContext,
    claim: &NewClaim,
    candidate: &HomewalkWorldCandidate,
    evidence: &NormalizedIdentityEvidence,
) -> Result<(), Error> {
    for selection in &candidate.source_evidence {
        let actual = evidence.get(selection).ok_or(Error::AccessDenied)?;
        let reference = EventEvidenceReferenceKey::new(
            EventId::from_bytes(
                selection
                    .event_id
                    .as_slice()
                    .try_into()
                    .map_err(|_| Error::InvalidEnvelope)?,
            )
            .map_err(|_| Error::InvalidEnvelope)?,
            selection
                .evidence_ref_ordinal
                .ok_or(Error::InvalidEnvelope)?,
        )
        .map_err(|_| Error::InvalidEnvelope)?;
        if actual.source() != selection {
            return Err(Error::AccessDenied);
        }
        let ordinal = reference.reference_ordinal().to_be_bytes();
        let edge_id = framed_id(
            b"engram.native-proposed-evidence-edge/v1\0",
            Uuid::from_bytes(claim.provenance().source_event_id().into_bytes()),
            &[
                claim.claim_id().as_bytes(),
                reference.event_id().as_bytes(),
                &ordinal,
            ],
        )?;
        let edge = NewClaimEvidenceRelation::new(
            EdgeId::from_bytes(edge_id.into_bytes()).map_err(|_| Error::InvalidEnvelope)?,
            claim.claim_id(),
            reference,
            EvidenceRelationKind::DerivedFrom,
            EdgeProvenance::new(claim.provenance().clone(), None),
            EdgeScope::new(
                claim.scope().tenant_id(),
                claim.scope().site_id(),
                claim.scope().purpose().clone(),
            ),
            StructuredValue::empty(),
        );
        append_claim_evidence_relation_in_transaction(tx, context, &edge)
            .await
            .map_err(claim_error)?;
    }
    Ok(())
}

fn canonical_place(candidate: &HomewalkWorldCandidate) -> Result<Uuid, Error> {
    if candidate.predicate != "normal_location" || !candidate.source_frame.is_empty() {
        return Err(Error::AccessDenied);
    }
    let Some(ProposedValue::CanonicalValue(value)) = &candidate.proposed_value else {
        return Err(Error::AccessDenied);
    };
    let Some(Value::EntityId(id)) = &value.value else {
        return Err(Error::AccessDenied);
    };
    Uuid::from_slice(id).map_err(|_| Error::InvalidEnvelope)
}

fn valid_time(candidate: &HomewalkWorldCandidate) -> Result<WorldValidInterval, Error> {
    let interval = candidate
        .world_valid_time
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let at = |stamp: &prost_types::Timestamp| {
        ExactTimestamp::new(
            stamp.seconds,
            u32::try_from(stamp.nanos).map_err(|_| Error::InvalidEnvelope)?,
        )
        .map_err(|_| Error::InvalidEnvelope)
    };
    WorldValidInterval::new(
        at(interval.start.as_ref().ok_or(Error::InvalidEnvelope)?)?,
        interval.end.as_ref().map(at).transpose()?,
    )
    .map_err(|_| Error::InvalidEnvelope)
}

fn framed_id(domain: &[u8], source: Uuid, fields: &[&[u8]]) -> Result<Uuid, Error> {
    let mut hash = Sha256::new();
    hash.update(domain);
    for value in fields {
        hash.update(
            u64::try_from(value.len())
                .map_err(|_| Error::InvalidEnvelope)?
                .to_be_bytes(),
        );
        hash.update(value);
    }
    let digest = hash.finalize();
    let mut id = [0; 16];
    id[..6].copy_from_slice(&source.as_bytes()[..6]);
    id[6] = 0x70 | (digest[0] & 0x0f);
    id[7] = digest[1];
    id[8] = 0x80 | (digest[2] & 0x3f);
    id[9..].copy_from_slice(&digest[3..10]);
    Ok(Uuid::from_bytes(id))
}

fn metadata(input: &ReviewedNativeIdentity, profile: &[u8]) -> Result<StructuredValue, Error> {
    let reference = input
        .declaration
        .candidate
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let fields = [
        ("profile", "engram.native-proposed-claim/v1".into()),
        ("applicability_profile_sha256", hex(profile)),
        ("candidate_sha256", hex(&input.assessment.candidate_sha256)),
        (
            "candidate_batch_sha256",
            hex(&input.assessment.candidate_batch_sha256),
        ),
        (
            "candidate_batch_event_id",
            Uuid::from_slice(&input.assessment.candidate_batch_event_id)
                .map_err(|_| Error::InvalidEnvelope)?
                .to_string(),
        ),
        (
            "model_binding_event_id",
            Uuid::from_slice(&input.assessment.model_binding_event_id)
                .map_err(|_| Error::InvalidEnvelope)?
                .to_string(),
        ),
        (
            "observed_declaration_event_id",
            input.declaration_id.to_string(),
        ),
        ("source_session_id", reference.source_session_id.clone()),
        (
            "source_package_sha256",
            hex(&reference.source_package_sha256),
        ),
        ("imported_revision", reference.imported_revision.to_string()),
        ("qualification", "LOCAL_UNQUALIFIED".into()),
    ]
    .into_iter()
    .map(|(name, value)| {
        (
            name.into(),
            prost_types::Value {
                kind: Some(Kind::StringValue(value)),
            },
        )
    })
    .collect();
    StructuredValue::new(Struct { fields }).map_err(|_| Error::InvalidEnvelope)
}

fn hex(raw: &[u8]) -> String {
    use std::fmt::Write as _;
    raw.iter()
        .fold(String::with_capacity(raw.len() * 2), |mut result, byte| {
            write!(result, "{byte:02x}").expect("String formatting cannot fail");
            result
        })
}
fn claim_error(error: crate::claims::ClaimStoreError) -> Error {
    match error {
        crate::claims::ClaimStoreError::Conflict => Error::Conflict,
        crate::claims::ClaimStoreError::Database => Error::Database,
        _ => Error::AccessDenied,
    }
}
