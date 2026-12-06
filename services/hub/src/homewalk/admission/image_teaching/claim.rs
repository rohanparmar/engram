//! HUMAN PROPOSED canonical Claim and complete exact original-source lineage.
use super::super::native::human_teaching_claim::{
    claim_error, derived_edge, privacy, retained_edges, structured,
};
use super::effects::uuid;
use super::{Error, ImageSource, ImageTeachingResult, LocalHomewalkContext};
use crate::claims::{
    append_claim_evidence_relation_in_transaction, scope_claim_transaction, ClaimStore,
    ClaimStoreContext,
};
use crate::events::{scope_transaction, SiteEventContext};
use engram_core::claim::{
    Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, Proposer, ProposerVersion, ScalarValue, ScopeDimensions,
    ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{EdgeId, EventEvidenceReferenceKey};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_mcap_adapter::projection::ExactMessageCoordinate;
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

const VERSION: &str = "engram.human-image-normal-location-claim/v1";
const ARTIFACT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/engram-core/fixtures/homewalk/v1/human-image-source-claim-v1.json"
));

pub(super) async fn append(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    image: &ExactMessageCoordinate,
    existing: bool,
    operator: &SiteEventContext,
) -> Result<Claim, Error> {
    let claim = candidate(context, source, effects, image)?;
    let scope = ClaimStoreContext::new(
        context.tenant_id(),
        context.site_id(),
        uuid(&source.event.source_actor_id)?,
        context.purpose(),
    )
    .map_err(|_| Error::InvalidConfiguration)?;
    scope_claim_transaction(tx, &scope)
        .await
        .map_err(claim_error)?;
    let result = append_scoped(tx, &scope, &claim, source, existing).await;
    scope_transaction(tx, operator)
        .await
        .map_err(|_| Error::Database)?;
    result
}

async fn append_scoped(
    tx: &Transaction<'_>,
    context: &ClaimStoreContext,
    claim: &NewClaim,
    source: &ImageSource,
    existing: bool,
) -> Result<Claim, Error> {
    let id = Uuid::from_bytes(claim.claim_id().into_bytes());
    let rows = tx.query("SELECT claim_id FROM engram.claims WHERE tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id() AND source_event_id=$1 ORDER BY claim_id LIMIT 2",
        &[&uuid(&source.event.event_id)?]).await.map_err(|_| Error::Database)?;
    if (!existing && !rows.is_empty())
        || (existing && (rows.len() != 1 || rows[0].get::<_, Uuid>(0) != id))
    {
        return Err(Error::Conflict);
    }
    let selection = source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    let reference = EventEvidenceReferenceKey::new(
        EventId::from_bytes(*uuid(&selection.event_id)?.as_bytes())
            .map_err(|_| Error::InvalidEnvelope)?,
        selection
            .evidence_ref_ordinal
            .ok_or(Error::InvalidEnvelope)?,
    )
    .map_err(|_| Error::InvalidEnvelope)?;
    let edges = retained_edges(tx, id).await?;
    let edge_id = if existing {
        if edges.len() != 1 || edges[0].evidence_reference() != reference {
            return Err(Error::Conflict);
        }
        edges[0].edge_id()
    } else {
        if !edges.is_empty() {
            return Err(Error::Conflict);
        }
        EdgeId::from_bytes(*Uuid::now_v7().as_bytes()).map_err(|_| Error::Database)?
    };
    let edge = derived_edge(edge_id, claim, reference);
    if existing && edges[0].append_content() != &edge {
        return Err(Error::Conflict);
    }
    let receipt = ClaimStore::append_claim_in_transaction(tx, context, claim)
        .await
        .map_err(claim_error)?;
    append_claim_evidence_relation_in_transaction(tx, context, &edge)
        .await
        .map_err(claim_error)?;
    Ok(receipt.claim().clone())
}

pub(super) fn candidate(
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    coordinate: &ExactMessageCoordinate,
) -> Result<NewClaim, Error> {
    let valid = source
        .assertion
        .world_valid_time
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let stamp = |value: prost_types::Timestamp| {
        ExactTimestamp::new(
            value.seconds,
            u32::try_from(value.nanos).map_err(|_| Error::InvalidEnvelope)?,
        )
        .map_err(|_| Error::InvalidEnvelope)
    };
    let image = source
        .assertion
        .image
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let selected = image.source.as_ref().ok_or(Error::InvalidEnvelope)?;
    let metadata = json!({
        "transformation": {"name":"engram.human-image-normal-location-claim", "version":"1", "sha256":hex(&Sha256::digest(ARTIFACT))},
        "source_import_id": effects.source_import_id.to_string(),
        "source_import_request_sha256":hex(&source.assertion.source_import_request_sha256),
        "assertion_wire_sha256":hex(&source.wire_sha256),
        "image": {"source_event_id":uuid(&selected.event_id)?.to_string(),
            "reference_ordinal":selected.evidence_ref_ordinal.ok_or(Error::InvalidEnvelope)?.to_string(),
            "message_wire_sha256":hex(&image.message_wire_sha256), "header_wire_sha256":hex(&image.header_wire_sha256),
            "pixel_payload_sha256":hex(&image.pixel_payload_sha256), "width":image.width.to_string(), "height":image.height.to_string(),
            "original_record_ordinal":coordinate.record_ordinal.to_string(), "original_message_ordinal":coordinate.message_ordinal.to_string(),
            "original_channel_message_ordinal":coordinate.channel_message_ordinal.to_string(), "original_channel_id":coordinate.channel_id.to_string(),
            "original_sequence":coordinate.sequence.to_string(), "original_log_time_ns":coordinate.log_time_ns.to_string(),
            "original_publish_time_ns":coordinate.publish_time_ns.to_string()},
        "object_entity_id":effects.object_entity_id.to_string(), "place_entity_id":effects.place_entity_id.to_string(),
        "attribution":"HUMAN_TEACHING", "physical_qualification":"NOT_PERFORMED"
    });
    let Some(prost_types::value::Kind::StructValue(metadata)) = structured(&metadata)?.kind else {
        return Err(Error::InvalidEnvelope);
    };
    NewClaim::new(
        ClaimId::from_bytes(*effects.claim_id.as_bytes()).map_err(|_| Error::Database)?,
        ClaimProposition::new(
            EntityId::from_bytes(*effects.object_entity_id.as_bytes())
                .map_err(|_| Error::Database)?,
            Predicate::new("normal_location").map_err(|_| Error::InvalidEnvelope)?,
            ScalarValue::Entity(
                EntityId::from_bytes(*effects.place_entity_id.as_bytes())
                    .map_err(|_| Error::Database)?,
            ),
            None,
        ),
        WorldValidInterval::new(
            stamp(valid.start.ok_or(Error::InvalidEnvelope)?)?,
            valid.end.map(stamp).transpose()?,
        )
        .map_err(|_| Error::InvalidEnvelope)?,
        ClaimProvenance::new(
            EventId::from_bytes(*effects.assertion_event_id.as_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            ActorId::from_bytes(*uuid(&source.event.source_actor_id)?.as_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            Proposer::Human(
                ProposerVersion::new(VERSION).map_err(|_| Error::InvalidConfiguration)?,
            ),
        ),
        ClaimScope::new(
            SiteId::from_bytes(*context.site_id().as_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            ScopeDimensions::new(
                ScopeId::from_bytes(*context.tenant_id().as_bytes())
                    .map_err(|_| Error::InvalidEnvelope)?,
                None,
                None,
                None,
                None,
                None,
            ),
            ScopeValue::new(context.purpose()).map_err(|_| Error::InvalidEnvelope)?,
            None,
            vec![],
            privacy(context.privacy_class())?,
        )
        .map_err(|_| Error::InvalidEnvelope)?,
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
        StructuredValue::new(metadata).map_err(|_| Error::InvalidEnvelope)?,
    )
    .map_err(|_| Error::InvalidEnvelope)
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").expect("String writes");
        s
    })
}

pub(super) async fn read(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    coordinate: &ExactMessageCoordinate,
) -> Result<Claim, Error> {
    let expected = candidate(context, source, effects, coordinate)?;
    let claim = ClaimStore::get_canonical_claim_in_transaction(tx, expected.claim_id())
        .await
        .map_err(claim_error)?
        .ok_or(Error::AccessDenied)?;
    if claim.append_content() != &expected {
        return Err(Error::Conflict);
    }
    let edges = retained_edges(tx, effects.claim_id).await?;
    let selection = source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    let reference = EventEvidenceReferenceKey::new(
        EventId::from_bytes(*uuid(&selection.event_id)?.as_bytes())
            .map_err(|_| Error::InvalidEnvelope)?,
        selection
            .evidence_ref_ordinal
            .ok_or(Error::InvalidEnvelope)?,
    )
    .map_err(|_| Error::InvalidEnvelope)?;
    if edges.len() != 1
        || edges[0].append_content() != &derived_edge(edges[0].edge_id(), &expected, reference)
    {
        return Err(Error::Conflict);
    }
    Ok(claim)
}
