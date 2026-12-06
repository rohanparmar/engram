//! Canonical HUMAN append content and exact retry, never a reusable current-use permit.

#[cfg(test)]
#[path = "human_teaching_builder_vectors.rs"]
mod builder_vectors;

use engram_core::claim::{
    Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
    NewClaimEvidenceRelation,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::proto::{homewalk_predicate_teaching::TaughtValue, HomewalkEntityMapping};
use prost_types::{value::Kind, ListValue, Struct, Value};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::super::human_teaching_resolution::HumanTeachingSource;
use super::{Error, LocalHomewalkContext};
use crate::claims::{
    append_claim_evidence_relation_in_transaction, canonical_v1_lineage_from_row,
    scope_claim_transaction, CanonicalV1LineageEntry, ClaimAppendReceipt, ClaimStore,
    ClaimStoreContext, CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use crate::events::{scope_transaction, SiteEventContext};
use crate::homewalk::identities::mapping::ReviewedNativeIdentity;
use crate::homewalk::identities::NormalizedIdentityEvidence;

pub(super) const VERSION: &str = "engram.native-human-normal-location-claim/v1";
const ARTIFACT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/engram-core/fixtures/homewalk/v1/native-human-source-claim-v1.json"
));

pub(super) struct HumanClaimAppend<'a> {
    pub(super) context: &'a LocalHomewalkContext,
    pub(super) import_id: Uuid,
    pub(super) request_sha256: &'a [u8; 32],
    pub(super) source: &'a HumanTeachingSource,
    pub(super) input: &'a ReviewedNativeIdentity,
    pub(super) mapping: &'a HomewalkEntityMapping,
    pub(super) resolution: Uuid,
}

impl HumanClaimAppend<'_> {
    pub(super) async fn append_as_source(
        &self,
        tx: &Transaction<'_>,
        evidence: &NormalizedIdentityEvidence,
        operator: &SiteEventContext,
    ) -> Result<ClaimAppendReceipt, Error> {
        // Internal canonical owner composition only: callers cannot choose this
        // actor or gain Review authority. Restore the operator on success/error.
        scope_claim_transaction(tx, &self.claim_context()?)
            .await
            .map_err(|_| Error::Database)?;
        let result = self.append(tx, evidence).await;
        scope_transaction(tx, operator)
            .await
            .map_err(|_| Error::Database)?;
        result
    }

    pub(super) fn claim_context(&self) -> Result<ClaimStoreContext, Error> {
        ClaimStoreContext::new(
            self.context.tenant_id(),
            self.context.site_id(),
            Uuid::from_slice(&self.source.event.source_actor_id)
                .map_err(|_| Error::InvalidEnvelope)?,
            self.context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)
    }

    pub(super) fn place(&self) -> Result<Uuid, Error> {
        place(self.source)
    }

    fn candidate(&self, id: Uuid) -> Result<NewClaim, Error> {
        let source = &self.source;
        let teaching = source
            .assertion
            .teaching
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let valid = teaching
            .world_valid_time
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let stamp = |t: prost_types::Timestamp| {
            ExactTimestamp::new(
                t.seconds,
                u32::try_from(t.nanos).map_err(|_| Error::InvalidEnvelope)?,
            )
            .map_err(|_| Error::InvalidEnvelope)
        };
        let scope = ClaimScope::new(
            SiteId::from_bytes(*self.context.site_id().as_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            ScopeDimensions::new(
                ScopeId::from_bytes(*self.context.tenant_id().as_bytes())
                    .map_err(|_| Error::InvalidEnvelope)?,
                None,
                None,
                None,
                None,
                None,
            ),
            ScopeValue::new(self.context.purpose()).map_err(|_| Error::InvalidEnvelope)?,
            None,
            vec![],
            privacy(self.context.privacy_class())?,
        )
        .map_err(|_| Error::InvalidEnvelope)?;
        NewClaim::new(
            ClaimId::from_bytes(*id.as_bytes()).map_err(|_| Error::Database)?,
            ClaimProposition::new(
                EntityId::from_bytes(
                    self.mapping
                        .observed_entity_id
                        .as_slice()
                        .try_into()
                        .map_err(|_| Error::Database)?,
                )
                .map_err(|_| Error::Database)?,
                Predicate::new("normal_location").map_err(|_| Error::InvalidEnvelope)?,
                ScalarValue::Entity(
                    EntityId::from_bytes(*self.place()?.as_bytes())
                        .map_err(|_| Error::InvalidEnvelope)?,
                ),
                None,
            ),
            WorldValidInterval::new(
                stamp(valid.start.ok_or(Error::InvalidEnvelope)?)?,
                valid.end.map(stamp).transpose()?,
            )
            .map_err(|_| Error::InvalidEnvelope)?,
            ClaimProvenance::new(
                EventId::from_bytes(
                    source
                        .event
                        .event_id
                        .as_slice()
                        .try_into()
                        .map_err(|_| Error::InvalidEnvelope)?,
                )
                .map_err(|_| Error::InvalidEnvelope)?,
                ActorId::from_bytes(
                    source
                        .event
                        .source_actor_id
                        .as_slice()
                        .try_into()
                        .map_err(|_| Error::InvalidEnvelope)?,
                )
                .map_err(|_| Error::InvalidEnvelope)?,
                Proposer::Human(
                    ProposerVersion::new(VERSION).map_err(|_| Error::InvalidConfiguration)?,
                ),
            ),
            scope,
            EmbodimentConstraints::new(vec![]).map_err(|_| Error::InvalidEnvelope)?,
            None,
            Probability::new(
                source
                    .assertion
                    .initial_confidence
                    .ok_or(Error::InvalidEnvelope)?,
            )
            .map_err(|_| Error::InvalidEnvelope)?,
            ClaimStatus::Proposed,
            self.metadata()?,
        )
        .map_err(|_| Error::InvalidEnvelope)
    }

    fn metadata(&self) -> Result<StructuredValue, Error> {
        let teaching = self
            .source
            .assertion
            .teaching
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let r = teaching.candidate.as_ref().ok_or(Error::InvalidEnvelope)?;
        let valid = teaching
            .world_valid_time
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let start = valid.start.ok_or(Error::InvalidEnvelope)?;
        let mut candidate = json!({ "source_session_id": r.source_session_id,
            "source_package_sha256": hex(&r.source_package_sha256), "imported_revision": r.imported_revision.to_string(),
            "candidate_batch_event_id": hex(&r.candidate_batch_event_id), "candidate_batch_sha256": hex(&r.candidate_batch_sha256),
            "external_candidate_id": r.external_candidate_id, "candidate_sha256": hex(&r.candidate_sha256),
            "subject_external_id": teaching.subject_external_id, "predicate": teaching.predicate,
            "canonical_value_entity_id": hex(self.place()?.as_bytes()),
            "valid_start_seconds": start.seconds.to_string(), "valid_start_nanos": start.nanos.to_string() });
        if let Some(end) = valid.end {
            candidate["valid_end_seconds"] = json!(end.seconds.to_string());
            candidate["valid_end_nanos"] = json!(end.nanos.to_string());
        }
        let mut selected = teaching.source_evidence.clone();
        selected.sort_by(|a, b| {
            (&a.event_id, a.evidence_ref_ordinal).cmp(&(&b.event_id, b.evidence_ref_ordinal))
        });
        let selectors = selected
            .iter()
            .map(|s| {
                Ok(json!({ "event_id": hex(&s.event_id),
            "ordinal": s.evidence_ref_ordinal.ok_or(Error::InvalidEnvelope)?.to_string() }))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let metadata = json!({
            "transformation": { "name": "engram.native-human-normal-location-claim", "version": "1", "sha256": hex(&Sha256::digest(ARTIFACT)) },
            "import_id": hex(self.import_id.as_bytes()), "import_request_sha256": hex(self.request_sha256),
            "assertion_event_id": hex(&self.source.event.event_id), "assertion_wire_sha256": hex(&self.source.wire_sha256),
            "original_prior_ieee754_hex": format!("{:016x}", self.source.assertion.initial_confidence.ok_or(Error::InvalidEnvelope)?.to_bits()),
            "candidate": candidate, "mapping": { "declaration_event_id": hex(self.input.declaration_id.as_bytes()),
                "assessment_event_id": hex(self.input.assessment_id.as_bytes()), "review_event_id": hex(self.input.review_id.as_bytes()),
                "mapping_effect_event_id": hex(&self.mapping.mapping_receipt_event_id),
                "identity_hypothesis_id": hex(&self.mapping.identity_hypothesis_id),
                "identity_resolution_id": hex(self.resolution.as_bytes()), "observed_entity_id": hex(&self.mapping.observed_entity_id) },
            "source_evidence": selectors,
        });
        let Some(Kind::StructValue(value)) = structured(&metadata)?.kind else {
            return Err(Error::InvalidEnvelope);
        };
        StructuredValue::new(value).map_err(|_| Error::InvalidEnvelope)
    }

    async fn append(
        &self,
        tx: &Transaction<'_>,
        evidence: &NormalizedIdentityEvidence,
    ) -> Result<ClaimAppendReceipt, Error> {
        let existing = self.existing_id(tx).await?;
        let id = match existing {
            Some(id) => id,
            None => new_id(tx).await?,
        };
        let claim = self.candidate(id)?;
        let context = self.claim_context()?;
        let edges = retained_edges(tx, id).await?;
        let selected = self.selections()?;
        if (existing.is_none() && !edges.is_empty())
            || (existing.is_some() && edges.len() != selected.len())
        {
            return Err(Error::Conflict);
        }
        let receipt = ClaimStore::append_claim_in_transaction(tx, &context, &claim)
            .await
            .map_err(claim_error)?;
        for selection in selected {
            let reference = evidence_reference(evidence, selection)?;
            let prior = edges
                .iter()
                .find(|edge| edge.evidence_reference() == reference);
            let edge_id = if let Some(prior) = prior {
                prior.edge_id()
            } else if existing.is_none() {
                EdgeId::from_bytes(*new_id(tx).await?.as_bytes()).map_err(|_| Error::Database)?
            } else {
                return Err(Error::Conflict);
            };
            let edge = derived_edge(edge_id, &claim, reference);
            if prior.is_some_and(|prior| prior.append_content() != &edge) {
                return Err(Error::Conflict);
            }
            append_claim_evidence_relation_in_transaction(tx, &context, &edge)
                .await
                .map_err(claim_error)?;
        }
        Ok(receipt)
    }

    /// Exact retained content and complete lineage only; never append or repair.
    pub(super) async fn read_existing(
        &self,
        tx: &Transaction<'_>,
        evidence: &NormalizedIdentityEvidence,
    ) -> Result<Claim, Error> {
        let id = self.existing_id(tx).await?.ok_or(Error::AccessDenied)?;
        let expected = self.candidate(id)?;
        let claim = ClaimStore::get_canonical_claim_in_transaction(tx, expected.claim_id())
            .await
            .map_err(claim_error)?
            .ok_or(Error::AccessDenied)?;
        if claim.append_content() != &expected {
            return Err(Error::Conflict);
        }
        let edges = retained_edges(tx, id).await?;
        let selected = self.selections()?;
        if edges.len() != selected.len() {
            return Err(Error::Conflict);
        }
        for selection in selected {
            let reference = evidence_reference(evidence, selection)?;
            let prior = edges
                .iter()
                .find(|edge| edge.evidence_reference() == reference)
                .ok_or(Error::Conflict)?;
            if prior.append_content() != &derived_edge(prior.edge_id(), &expected, reference) {
                return Err(Error::Conflict);
            }
        }
        Ok(claim)
    }

    fn selections(&self) -> Result<&[engram_core::proto::HomewalkSourceSelection], Error> {
        Ok(&self
            .source
            .assertion
            .teaching
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?
            .source_evidence)
    }

    async fn existing_id(&self, tx: &Transaction<'_>) -> Result<Option<Uuid>, Error> {
        let source_id =
            Uuid::from_slice(&self.source.event.event_id).map_err(|_| Error::InvalidEnvelope)?;
        let existing = tx
            .query(
                "SELECT claim_id FROM engram.claims WHERE tenant_id=$1 AND site_id=$2
            AND source_event_id=$3 AND purpose_scope=ARRAY[$4::text] ORDER BY claim_id LIMIT 2",
                &[
                    &self.context.tenant_id(),
                    &self.context.site_id(),
                    &source_id,
                    &self.context.purpose(),
                ],
            )
            .await
            .map_err(|_| Error::Database)?;
        if existing.len() > 1 {
            return Err(Error::Conflict);
        }
        Ok(existing.first().map(|row| row.get(0)))
    }
}

fn evidence_reference(
    evidence: &NormalizedIdentityEvidence,
    selection: &engram_core::proto::HomewalkSourceSelection,
) -> Result<EventEvidenceReferenceKey, Error> {
    let actual = evidence.get(selection).ok_or(Error::AccessDenied)?;
    if actual.source() != selection {
        return Err(Error::AccessDenied);
    }
    EventEvidenceReferenceKey::new(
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
    .map_err(|_| Error::InvalidEnvelope)
}

pub(in crate::homewalk::admission) fn derived_edge(
    edge_id: EdgeId,
    claim: &NewClaim,
    reference: EventEvidenceReferenceKey,
) -> NewClaimEvidenceRelation {
    NewClaimEvidenceRelation::new(
        edge_id,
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
    )
}

pub(in crate::homewalk::admission) fn claim_error(error: crate::claims::ClaimStoreError) -> Error {
    match error {
        crate::claims::ClaimStoreError::Database => Error::Database,
        _ => Error::Conflict,
    }
}

pub(super) fn place(source: &HumanTeachingSource) -> Result<Uuid, Error> {
    match source
        .assertion
        .teaching
        .as_ref()
        .and_then(|t| t.taught_value.as_ref())
    {
        Some(TaughtValue::CanonicalEntityId(id)) => {
            Uuid::from_slice(id).map_err(|_| Error::InvalidEnvelope)
        }
        _ => Err(Error::AccessDenied),
    }
}

pub(in crate::homewalk::admission) async fn retained_edges(
    tx: &Transaction<'_>,
    id: Uuid,
) -> Result<Vec<engram_core::claim_edge::ClaimEvidenceRelation>, Error> {
    let rows = tx
        .query(
            &format!(
                "SELECT {CANONICAL_V1_LINEAGE_SELECT_COLUMNS} FROM engram.claim_edges
        WHERE tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id()
          AND (from_claim_id=$1 OR to_claim_id=$1) ORDER BY edge_id LIMIT 514"
            ),
            &[&id],
        )
        .await
        .map_err(|_| Error::Database)?;
    rows.iter()
        .map(
            |row| match canonical_v1_lineage_from_row(row).map_err(claim_error)? {
                CanonicalV1LineageEntry::Evidence(edge)
                    if edge.claim_id().as_bytes() == id.as_bytes() =>
                {
                    Ok(edge)
                }
                _ => Err(Error::Conflict),
            },
        )
        .collect()
}

pub(super) async fn new_id(tx: &Transaction<'_>) -> Result<Uuid, Error> {
    tx.query_one("SELECT uuidv7()", &[])
        .await
        .map(|r| r.get(0))
        .map_err(|_| Error::Database)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("String writing is infallible");
        text
    })
}

pub(in crate::homewalk::admission) fn structured(
    input: &serde_json::Value,
) -> Result<Value, Error> {
    Ok(Value {
        kind: Some(match input {
            serde_json::Value::String(text) => Kind::StringValue(text.clone()),
            serde_json::Value::Array(items) => Kind::ListValue(ListValue {
                values: items.iter().map(structured).collect::<Result<_, _>>()?,
            }),
            serde_json::Value::Object(fields) => Kind::StructValue(Struct {
                fields: fields
                    .iter()
                    .map(|(key, value)| Ok((key.clone(), structured(value)?)))
                    .collect::<Result<_, Error>>()?,
            }),
            _ => return Err(Error::InvalidEnvelope),
        }),
    })
}

pub(in crate::homewalk::admission) fn privacy(
    value: engram_core::proto::PrivacyClass,
) -> Result<PrivacyClass, Error> {
    use engram_core::proto::PrivacyClass as P;
    Ok(match value {
        P::Public => PrivacyClass::Public,
        P::SiteInternal => PrivacyClass::SiteInternal,
        P::Personal => PrivacyClass::Personal,
        P::SensitivePersonal => PrivacyClass::SensitivePersonal,
        P::RestrictedOperational => PrivacyClass::RestrictedOperational,
        P::SafetyCritical => PrivacyClass::SafetyCritical,
        P::Unspecified => return Err(Error::InvalidEnvelope),
    })
}
