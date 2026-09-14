//! Original-byte reopening against existing canonical indexes; never repairs.

use super::{
    database, ordered_selections, require_context, segment_metadata, BTreeMap, Duration, Error,
    EventEnvelope, EvidenceAccessContext, EvidenceReference, HomewalkSourceSelection,
    ImportEvidenceVerifier, NormalizedEvidenceSelection, NormalizedIdentityEvidence,
    ResolvedEvidence, Transaction, Uuid, MAX_MESSAGES,
};
use prost::Message as _;
use sha2::{Digest as _, Sha256};

impl NormalizedEvidenceSelection {
    /// Check another admitted Event's association to this exact signed selector.
    /// The caller has reopened this selection's original bytes and must retain
    /// its current source/consent checks through commit. This metadata read does
    /// not establish new evidence, independence or permission and never repairs.
    pub(crate) async fn existing_matching_event_segment(
        &self,
        tx: &Transaction<'_>,
        context: &EvidenceAccessContext,
        event_id: Uuid,
        expected_wire_sha256: &[u8; 32],
    ) -> Result<Uuid, Error> {
        require_context(tx, context).await?;
        let row = tx
            .query_opt(
                "SELECT protobuf FROM engram.event_admission_records
                WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3",
                &[
                    &Uuid::from_bytes(*context.tenant_id()),
                    &Uuid::from_bytes(*context.site_id()),
                    &event_id,
                ],
            )
            .await
            .map_err(database)?
            .ok_or(Error::NotFound)?;
        let wire: Vec<u8> = row.get(0);
        if wire.len() > 1_048_576 || Sha256::digest(&wire).as_slice() != expected_wire_sha256 {
            return Err(Error::Corrupt);
        }
        let event = EventEnvelope::decode(wire.as_slice()).map_err(|_| Error::Corrupt)?;
        if event.event_id != event_id.as_bytes()
            || event.tenant_id != context.tenant_id()
            || event.site_id != context.site_id()
            || event.evidence_refs.as_slice() != std::slice::from_ref(&self.selector)
        {
            return Err(Error::Corrupt);
        }
        let source = HomewalkSourceSelection {
            event_id: event_id.as_bytes().to_vec(),
            evidence_ref_ordinal: Some(0),
        };
        existing_segment(tx, context, &source, &wire, &self.selector, &self.resolved)
            .await?
            .ok_or(Error::NotFound)
    }
}

/// `None` means an exact scoped normalization index is absent. Catalog/read
/// errors and inconsistent existing normalization remain errors, never absence.
pub(crate) async fn reopen_identity_evidence_in_transaction(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
    sources: &BTreeMap<Vec<u8>, Vec<u8>>,
    verifier: &dyn ImportEvidenceVerifier,
    selections: &[HomewalkSourceSelection],
) -> Result<Option<NormalizedIdentityEvidence>, Error> {
    if verifier.access_context() != context {
        return Err(Error::ScopeMismatch);
    }
    let ordered = ordered_selections(selections)?;
    require_context(tx, context).await?;
    for (event, ordinal) in ordered.keys() {
        let key = format!(
            "engram-homewalk-identity-evidence-v1:{}:{}:{}:{event}:{ordinal}",
            Uuid::from_bytes(*context.tenant_id()),
            Uuid::from_bytes(*context.site_id()),
            context.purpose()
        );
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&key],
        )
        .await
        .map_err(database)?;
    }
    tokio::time::timeout(
        Duration::from_secs(10),
        reopen_all(tx, context, sources, verifier, ordered),
    )
    .await
    .map_err(|_| Error::StorageUnavailable)?
}

async fn reopen_all(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
    sources: &BTreeMap<Vec<u8>, Vec<u8>>,
    verifier: &dyn ImportEvidenceVerifier,
    ordered: BTreeMap<(Uuid, u32), &HomewalkSourceSelection>,
) -> Result<Option<NormalizedIdentityEvidence>, Error> {
    let mut result = BTreeMap::new();
    let mut messages = 0_usize;
    let mut missing_normalization = false;
    for ((event_id, ordinal), source) in ordered {
        let wire = sources.get(&source.event_id).ok_or(Error::NotFound)?;
        if wire.len() > 1_048_576 {
            return Err(Error::LimitExceeded);
        }
        let resolved = verifier
            .verify_existing(
                event_id,
                usize::try_from(ordinal).map_err(|_| Error::InvalidReference)?,
                wire,
            )
            .await?;
        messages = messages
            .checked_add(resolved.messages().len())
            .filter(|count| *count <= MAX_MESSAGES)
            .ok_or(Error::LimitExceeded)?;
        let event = EventEnvelope::decode(wire.as_slice()).map_err(|_| Error::Corrupt)?;
        let selector = event
            .evidence_refs
            .get(usize::try_from(ordinal).map_err(|_| Error::InvalidReference)?)
            .ok_or(Error::InvalidReference)?
            .clone();
        if event.event_id != source.event_id
            || selector.evidence_id != resolved.evidence_id().as_bytes()
        {
            return Err(Error::Corrupt);
        }
        let segment_id = existing_segment(tx, context, source, wire, &selector, &resolved).await?;
        verifier
            .recheck(
                tx,
                event_id,
                usize::try_from(ordinal).map_err(|_| Error::InvalidReference)?,
                wire,
            )
            .await?;
        if let Some(segment_id) = segment_id {
            result.insert(
                (event_id, ordinal),
                NormalizedEvidenceSelection {
                    segment_id,
                    source: source.clone(),
                    selector,
                    resolved,
                },
            );
        } else {
            // Do not let absence hide later corruption or skip source rechecks.
            // Never return the partial prefix as normalized evidence.
            missing_normalization = true;
        }
    }
    Ok((!missing_normalization).then_some(NormalizedIdentityEvidence { selections: result }))
}

pub(super) async fn existing_segment(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
    source: &HomewalkSourceSelection,
    wire: &[u8],
    selector: &EvidenceReference,
    resolved: &ResolvedEvidence,
) -> Result<Option<Uuid>, Error> {
    let tenant = Uuid::from_bytes(*context.tenant_id());
    let site = Uuid::from_bytes(*context.site_id());
    let event = Uuid::from_slice(&source.event_id).map_err(|_| Error::InvalidReference)?;
    let ordinal = i32::try_from(source.evidence_ref_ordinal.ok_or(Error::InvalidReference)?)
        .map_err(|_| Error::InvalidReference)?;
    let evidence = Uuid::from_bytes(*resolved.evidence_id().as_bytes());
    let metadata = segment_metadata(event, ordinal, wire, selector, resolved);
    // Genuine absence is epistemic: the read owner must not create an index.
    // Once this exact scoped normalization exists, missing/changed relational
    // parents or selector metadata are inconsistency, not absent evidence.
    let exists = tx
        .query_opt(
            "SELECT evidence_segment_id FROM engram.homewalk_identity_evidence
        WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3
          AND source_event_id=$4 AND reference_ordinal=$5",
            &[&tenant, &site, &context.purpose(), &event, &ordinal],
        )
        .await
        .map_err(database)?;
    if exists.is_none() {
        return Ok(None);
    }
    // Recheck all relational parents after potentially blocked protected I/O.
    let row = tx.query_opt("SELECT a.protobuf,h.evidence_segment_id
        FROM engram.homewalk_identity_evidence h
        JOIN engram.evidence_segments s USING(tenant_id,site_id,evidence_segment_id)
        JOIN engram.event_evidence_segments association ON
          (association.tenant_id,association.site_id,association.event_id,association.evidence_segment_id)=
          (h.tenant_id,h.site_id,h.source_event_id,h.evidence_segment_id)
        JOIN engram.event_admission_records a ON (a.tenant_id,a.site_id,a.event_id)=(h.tenant_id,h.site_id,h.source_event_id)
        JOIN engram.events e ON (e.tenant_id,e.site_id,e.event_id)=(a.tenant_id,a.site_id,a.event_id)
        JOIN engram.actors actor ON (actor.tenant_id,actor.site_id,actor.actor_id)=(e.tenant_id,e.site_id,e.source_actor_id)
        JOIN engram.event_mcap_evidence_references r ON (r.tenant_id,r.site_id,r.event_id,r.reference_ordinal)=
          (h.tenant_id,h.site_id,h.source_event_id,h.reference_ordinal)
        JOIN engram.evidence_objects o ON (o.tenant_id,o.site_id,o.evidence_id)=(r.tenant_id,r.site_id,r.evidence_id)
        WHERE h.tenant_id=$1 AND h.site_id=$2 AND h.purpose=$3 AND h.purpose_scope=ARRAY[$3::text]
          AND h.source_event_id=$4 AND h.reference_ordinal=$5 AND s.evidence_id=$6 AND o.evidence_id=$6
          AND o.sha256=$7 AND r.channel_or_topic=$8 AND s.channel_or_topic=$8
          AND s.purpose_scope=ARRAY[$3::text] AND association.purpose_scope=ARRAY[$3::text] AND s.metadata=$9
          AND s.start_time IS NULL AND s.end_time IS NULL AND s.frame_start IS NULL AND s.frame_end IS NULL
          AND s.region_2d IS NULL AND s.region_3d IS NULL AND s.coordinate_frame IS NULL AND s.transcript_span IS NULL",
        &[&tenant, &site, &context.purpose(), &event, &ordinal, &evidence,
            &&resolved.content().as_bytes()[..], &resolved.topic(), &metadata])
        .await.map_err(database)?.ok_or(Error::Corrupt)?;
    if row.get::<_, Vec<u8>>(0) != wire {
        return Err(Error::Corrupt);
    }
    Ok(Some(row.get(1)))
}
