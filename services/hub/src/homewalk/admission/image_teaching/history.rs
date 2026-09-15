//! Complete immutable correction chain, reconstructed from canonical owners.
use super::super::native::human_teaching_claim::{claim_error, derived_edge};
use super::{
    claim, correction, effects, Error, ImageSource, ImageTeachingResult, LocalHomewalkContext,
};
use crate::claims::{
    canonical_v1_lineage_from_row, CanonicalV1LineageEntry as Edge, ClaimStore,
    CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use crate::corrections::{CorrectionEvidence, CorrectionIds};
use engram_core::{
    claim::Claim,
    claim_edge::{EdgeId, EventEvidenceReferenceKey},
    entity::{ClaimId, EventId, PrivacyScope},
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_mcap_adapter::projection::ExactMessageCoordinate;
use std::collections::BTreeMap;
use tokio_postgres::Transaction;
use uuid::Uuid;

pub(super) async fn lock(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    exclusive: bool,
) -> Result<(), Error> {
    tx.batch_execute(
        "SET LOCAL engram.image_history_contract='engram.homewalk-image-teaching-history/v1'",
    )
    .await
    .map_err(database)?;
    tx.query_one("SELECT engram.lock_image_teaching_history($1,$2,$3,$4),engram.require_image_correction_audit_visibility()",
        &[&context.tenant_id(), &context.site_id(), &context.purpose(), &exclusive]).await.map_err(database)?;
    Ok(())
}

/// Check only the requested roots after their index read has taken the history
/// latch. A correction to an unrelated object must not disable a name lookup.
pub(super) async fn require_originals(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    assertions: &[Uuid],
) -> Result<(), Error> {
    let corrected: bool = tx
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM engram.memory_correction_audit a
            JOIN engram.homewalk_image_teachings t ON (t.tenant_id,t.site_id,t.claim_id)=
                (a.tenant_id,a.site_id,a.image_root_claim_id)
            WHERE a.tenant_id=$1 AND a.site_id=$2 AND a.purpose_scope=ARRAY[$3::text]
                AND a.audit_contract_version=2 AND t.assertion_event_id=ANY($4))",
            &[
                &context.tenant_id(),
                &context.site_id(),
                &context.purpose(),
                &assertions,
            ],
        )
        .await
        .map_err(database)?
        .get(0);
    if corrected {
        return Err(Error::UnsupportedContract);
    }
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "owned Result::map_err callback discards private database diagnostics"
)]
pub(super) fn database(error: tokio_postgres::Error) -> Error {
    if error.code().is_some_and(|code| code.code() == "P7505") {
        Error::UnsupportedContract
    } else {
        Error::Database
    }
}

pub(super) fn reference(source: &ImageSource) -> Result<EventEvidenceReferenceKey, Error> {
    let selected = source
        .assertion
        .image
        .as_ref()
        .and_then(|image| image.source.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    EventEvidenceReferenceKey::new(
        EventId::from_bytes(*effects::uuid(&selected.event_id)?.as_bytes())
            .map_err(|_| Error::InvalidEnvelope)?,
        selected
            .evidence_ref_ordinal
            .ok_or(Error::InvalidEnvelope)?,
    )
    .map_err(|_| Error::InvalidEnvelope)
}

pub(super) fn ids(
    claim: Uuid,
    corrects: Uuid,
    evidence: Uuid,
    source: &ImageSource,
) -> Result<CorrectionIds, Error> {
    CorrectionIds::new(
        ClaimId::from_bytes(*claim.as_bytes()).map_err(|_| Error::Conflict)?,
        EdgeId::from_bytes(*corrects.as_bytes()).map_err(|_| Error::Conflict)?,
        Some(CorrectionEvidence::new(
            EdgeId::from_bytes(*evidence.as_bytes()).map_err(|_| Error::Conflict)?,
            reference(source)?,
        )),
    )
    .map_err(|_| Error::Conflict)
}

/// Every incident canonical Edge must be accounted for by the original evidence
/// or an exact audited correction. Hidden, competing or disconnected history refuses.
#[allow(
    clippy::too_many_lines,
    reason = "one complete bounded chain validates exact Claims and the entire incident lineage inventory"
)]
pub(super) async fn read(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    privacy: &PrivacyScope,
    policy: &SourceAdmissionPolicySnapshot,
    coordinate: &ExactMessageCoordinate,
) -> Result<(Claim, Vec<correction::ImageCorrectionMemory>), Error> {
    tx.query_one(
        "SELECT engram.require_image_correction_audit_visibility()",
        &[],
    )
    .await
    .map_err(database)?;
    let expected = claim::candidate(context, source, effects, coordinate)?;
    let original = ClaimStore::get_canonical_claim_in_transaction(tx, expected.claim_id())
        .await
        .map_err(claim_error)?
        .ok_or(Error::AccessDenied)?;
    if original.append_content() != &expected {
        return Err(Error::Conflict);
    }
    let rows = tx.query("SELECT * FROM engram.memory_correction_audit WHERE tenant_id=$1 AND site_id=$2
        AND image_root_claim_id=$3 AND audit_contract_version=2 ORDER BY correction_event_id LIMIT 33",
        &[&context.tenant_id(), &context.site_id(), &effects.claim_id]).await.map_err(database)?;
    if rows.len() > 32 {
        return Err(Error::Conflict);
    }
    let mut claims = vec![effects.claim_id];
    let mut successors = BTreeMap::new();
    for row in rows {
        claims.push(row.get::<_, Uuid>("new_claim_id"));
        if successors
            .insert(row.get::<_, Uuid>("target_claim_id"), row)
            .is_some()
        {
            return Err(Error::Conflict);
        }
    }
    let sql = format!("SELECT {CANONICAL_V1_LINEAGE_SELECT_COLUMNS} FROM engram.claim_edges
        WHERE tenant_id=$1 AND site_id=$2 AND (from_claim_id=ANY($3) OR to_claim_id=ANY($3)) ORDER BY edge_id LIMIT 67");
    let rows = tx
        .query(&sql, &[&context.tenant_id(), &context.site_id(), &claims])
        .await
        .map_err(database)?;
    let mut edges = BTreeMap::new();
    for row in rows {
        let edge = canonical_v1_lineage_from_row(&row).map_err(claim_error)?;
        edges.insert(edge.edge_id(), edge);
    }
    let root_evidence = edges
        .iter()
        .filter_map(|(id, edge)| match edge {
            Edge::Evidence(edge) if edge.append_content().claim_id() == expected.claim_id() => {
                Some(*id)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    if root_evidence.len() != 1 {
        return Err(Error::Conflict);
    }
    let Some(Edge::Evidence(root_edge)) = edges.remove(&root_evidence[0]) else {
        return Err(Error::Conflict);
    };
    if root_edge.append_content()
        != &derived_edge(root_edge.edge_id(), &expected, reference(source)?)
    {
        return Err(Error::Conflict);
    }
    let mut current = &original;
    let mut result: Vec<correction::ImageCorrectionMemory> = Vec::new();
    while let Some(row) = successors.remove(&Uuid::from_bytes(current.claim_id().into_bytes())) {
        let event_id: Uuid = row.get("correction_event_id");
        let correction = correction::resolve(tx, context, policy, event_id).await?;
        correction::correlate(&correction, source, effects)?;
        let selected = ids(
            row.get("new_claim_id"),
            row.get("corrects_edge_id"),
            row.get("evidence_edge_id"),
            source,
        )?;
        let candidate = crate::corrections::image::prepare(
            current,
            &correction.assertion,
            &correction.event,
            selected,
        )
        .map_err(|_| Error::Conflict)?;
        let retained =
            ClaimStore::get_canonical_claim_in_transaction(tx, candidate.claim().claim_id())
                .await
                .map_err(claim_error)?
                .ok_or(Error::AccessDenied)?;
        let trace =
            (!correction.event.trace_id.is_empty()).then_some(correction.event.trace_id.clone());
        if retained.append_content() != candidate.claim()
            || row.get::<_, Uuid>("actor_id") != effects::uuid(&correction.event.source_actor_id)?
            || row.get::<_, Vec<u8>>("event_content_sha256") != correction.event.content_hash
            || row.get::<_, Option<Vec<u8>>>("trace_id") != trace
            || row.get::<_, Vec<String>>("purpose_scope") != [context.purpose()]
            || row.get::<_, Option<Uuid>>("authority_id").is_some()
            || row.get::<_, Option<Uuid>>("controller_grant_id").is_none()
        {
            return Err(Error::Conflict);
        }
        let Some(Edge::Claim(relation)) = edges.remove(&selected.corrects_edge_id()) else {
            return Err(Error::Conflict);
        };
        let evidence_id = selected.evidence().ok_or(Error::Conflict)?.edge_id();
        let Some(Edge::Evidence(evidence)) = edges.remove(&evidence_id) else {
            return Err(Error::Conflict);
        };
        if relation.append_content() != candidate.relation()
            || Some(evidence.append_content()) != candidate.evidence_relation()
        {
            return Err(Error::Conflict);
        }
        let effect = correction::result(&correction, effects, selected)?;
        result.push(correction::ImageCorrectionMemory {
            effects: effect,
            claim: retained,
            assertion: correction.assertion,
        });
        current = &result.last().ok_or(Error::Conflict)?.claim;
    }
    if !successors.is_empty() || !edges.is_empty() {
        return Err(Error::Conflict);
    }
    let mut places = vec![effects.place_entity_id];
    places.extend(result.iter().map(|item| item.effects.place_entity_id));
    endpoints(tx, context, effects.object_entity_id, &places, privacy).await?;
    Ok((original, result))
}

pub(super) async fn endpoints(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    object: Uuid,
    places: &[Uuid],
    privacy: &PrivacyScope,
) -> Result<(), Error> {
    let mut ids = places.to_vec();
    ids.push(object);
    ids.sort_unstable();
    ids.dedup();
    let rows = tx.query("SELECT entity_id,entity_type,status::text,merge_target_entity_id,privacy_scope,purpose_scope
        FROM engram.entities WHERE tenant_id=$1 AND site_id=$2 AND entity_id=ANY($3) ORDER BY entity_id FOR SHARE",
        &[&context.tenant_id(), &context.site_id(), &ids]).await.map_err(database)?;
    if rows.len() != ids.len() {
        return Err(Error::AccessDenied);
    }
    let scopes = privacy
        .values()
        .map(|value| value.as_str().to_owned())
        .collect::<Vec<_>>();
    for row in rows {
        if row.get::<_, String>("entity_type")
            != if row.get::<_, Uuid>("entity_id") == object {
                "OBJECT_INSTANCE"
            } else {
                "PLACE"
            }
            || row.get::<_, String>("status") != "ACTIVE"
            || row
                .get::<_, Option<Uuid>>("merge_target_entity_id")
                .is_some()
            || row.get::<_, Vec<String>>("privacy_scope") != scopes
            || row.get::<_, Vec<String>>("purpose_scope") != [context.purpose()]
        {
            return Err(Error::AccessDenied);
        }
    }
    if places.contains(&object) {
        return Err(Error::AccessDenied);
    }
    Ok(())
}
