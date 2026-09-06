//! Normalize only catalog-opened exact selectors, retaining nanosecond lineage.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use engram_core::proto::{EventEnvelope, EvidenceReference, HomewalkSourceSelection};
use engram_evidence::{ResolvedEvidence, MCAP_SELECTOR_PROFILE};
use prost::Message as _;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use crate::evidence::{EvidenceAccessContext, EvidenceCatalogError as Error};
use crate::homewalk::admission::imports::ImportEvidenceVerifier;

const MAX_SELECTIONS: usize = 512;
const MAX_MESSAGES: usize = 65_536;

/// Point-in-time catalog evidence and pending/durable canonical Segment IDs.
/// Not an identity resolution, independent-root verdict or reusable permission.
pub struct NormalizedIdentityEvidence {
    selections: BTreeMap<(Uuid, u32), NormalizedEvidenceSelection>,
}

impl NormalizedIdentityEvidence {
    #[must_use]
    pub fn get(&self, selection: &HomewalkSourceSelection) -> Option<&NormalizedEvidenceSelection> {
        self.selections.get(&(
            Uuid::from_slice(&selection.event_id).ok()?,
            selection.evidence_ref_ordinal?,
        ))
    }
}

/// Original signed selector plus the actual catalog-verified content/coordinates.
pub struct NormalizedEvidenceSelection {
    segment_id: Uuid,
    source: HomewalkSourceSelection,
    selector: EvidenceReference,
    resolved: ResolvedEvidence,
}
impl NormalizedEvidenceSelection {
    #[must_use]
    pub const fn segment_id(&self) -> Uuid {
        self.segment_id
    }
    #[must_use]
    pub const fn source(&self) -> &HomewalkSourceSelection {
        &self.source
    }
    #[must_use]
    pub const fn selector(&self) -> &EvidenceReference {
        &self.selector
    }
    #[must_use]
    pub const fn resolved(&self) -> &ResolvedEvidence {
        &self.resolved
    }
}

/// Caller owns the READ COMMITTED transaction and must roll it back on any error.
/// Catalog verification independently checks exact admitted wire/current read
/// policy; this does not authenticate a Homewalk role or qualify source meaning.
/// The encompassing import must recheck current grants immediately before commit.
pub(crate) async fn normalize_identity_evidence_in_transaction(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
    exact_sources: &BTreeMap<Vec<u8>, Vec<u8>>,
    verifier: &dyn ImportEvidenceVerifier,
    selections: &[HomewalkSourceSelection],
) -> Result<NormalizedIdentityEvidence, Error> {
    if selections.is_empty() || selections.len() > MAX_SELECTIONS {
        return Err(Error::LimitExceeded);
    }
    let mut ordered = BTreeMap::new();
    for selection in selections {
        let id = Uuid::from_slice(&selection.event_id).map_err(|_| Error::InvalidReference)?;
        let ordinal = selection
            .evidence_ref_ordinal
            .filter(|value| *value < 256)
            .ok_or(Error::InvalidReference)?;
        if ordered.insert((id, ordinal), selection).is_some() {
            return Err(Error::InvalidReference);
        }
    }
    require_context(tx, context).await?;
    // A fixed total order avoids cross-selection deadlocks. Exact retries still
    // reopen source bytes/current policy before they may return an existing ID.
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
        normalize_all(tx, context, exact_sources, verifier, ordered),
    )
    .await
    .map_err(|_| Error::StorageUnavailable)?
}

async fn normalize_all(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
    sources: &BTreeMap<Vec<u8>, Vec<u8>>,
    verifier: &dyn ImportEvidenceVerifier,
    ordered: BTreeMap<(Uuid, u32), &HomewalkSourceSelection>,
) -> Result<NormalizedIdentityEvidence, Error> {
    let mut result = BTreeMap::new();
    let mut messages = 0_usize;
    for ((event_id, ordinal), source) in ordered {
        let wire = sources.get(&source.event_id).ok_or(Error::NotFound)?;
        if wire.len() > 1_048_576 {
            return Err(Error::LimitExceeded);
        }
        let resolved = verifier
            .verify(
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
        let segment_id = retain_segment(tx, context, source, wire, &selector, &resolved).await?;
        result.insert(
            (event_id, ordinal),
            NormalizedEvidenceSelection {
                segment_id,
                source: source.clone(),
                selector,
                resolved,
            },
        );
    }
    Ok(NormalizedIdentityEvidence { selections: result })
}

async fn retain_segment(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
    source: &HomewalkSourceSelection,
    wire: &[u8],
    selector: &EvidenceReference,
    resolved: &ResolvedEvidence,
) -> Result<Uuid, Error> {
    let tenant = Uuid::from_bytes(*context.tenant_id());
    let site = Uuid::from_bytes(*context.site_id());
    let event = Uuid::from_slice(&source.event_id).map_err(|_| Error::InvalidReference)?;
    let ordinal = i32::try_from(source.evidence_ref_ordinal.ok_or(Error::InvalidReference)?)
        .map_err(|_| Error::InvalidReference)?;
    let evidence_id = Uuid::from_bytes(*resolved.evidence_id().as_bytes());
    // Recheck current relational visibility after potentially blocked source I/O.
    let visible = tx.query_opt("SELECT a.protobuf FROM engram.event_admission_records a
        JOIN engram.events e USING (tenant_id,site_id,event_id)
        JOIN engram.actors actor ON (actor.tenant_id,actor.site_id,actor.actor_id)=(e.tenant_id,e.site_id,e.source_actor_id)
        JOIN engram.event_mcap_evidence_references r ON (r.tenant_id,r.site_id,r.event_id)=(a.tenant_id,a.site_id,a.event_id)
        JOIN engram.evidence_objects o ON (o.tenant_id,o.site_id,o.evidence_id)=(r.tenant_id,r.site_id,r.evidence_id)
        WHERE a.tenant_id=$1 AND a.site_id=$2 AND a.event_id=$3 AND r.reference_ordinal=$4
          AND o.evidence_id=$5 AND o.sha256=$6 AND r.channel_or_topic=$7",
        &[&tenant,&site,&event,&ordinal,&evidence_id,&&resolved.content().as_bytes()[..],&resolved.topic()]).await.map_err(database)?.ok_or(Error::NotFound)?;
    if visible.get::<_, Vec<u8>>(0) != wire {
        return Err(Error::Corrupt);
    }
    let metadata = serde_json::json!({"profile":"engram.homewalk-identity-selector/v1", "selector_profile":MCAP_SELECTOR_PROFILE,
        "source_event_id":event.to_string(), "reference_ordinal":ordinal,
        "event_wire_sha256":hex(&Sha256::digest(wire)), "reference_projection_hex":hex(&selector.encode_to_vec()),
        "evidence_content_sha256":hex(resolved.content().as_bytes())});
    let existing = tx.query_opt("SELECT evidence_segment_id FROM engram.homewalk_identity_evidence WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND source_event_id=$4 AND reference_ordinal=$5",
        &[&tenant,&site,&context.purpose(),&event,&ordinal]).await.map_err(database)?;
    let segment = if let Some(row) = existing {
        row.get(0)
    } else {
        let id = Uuid::now_v7();
        tx.execute("INSERT INTO engram.evidence_segments (evidence_segment_id,tenant_id,site_id,evidence_id,channel_or_topic,purpose_scope,metadata) VALUES ($1,$2,$3,$4,$5,ARRAY[$6::text],$7)",
            &[&id,&tenant,&site,&evidence_id,&resolved.topic(),&context.purpose(),&metadata]).await.map_err(database)?;
        tx.execute("INSERT INTO engram.homewalk_identity_evidence (tenant_id,site_id,purpose,purpose_scope,source_event_id,reference_ordinal,evidence_segment_id) VALUES ($1,$2,$3,ARRAY[$3::text],$4,$5,$6)",
            &[&tenant,&site,&context.purpose(),&event,&ordinal,&id]).await.map_err(database)?;
        id
    };
    let exact = tx.query_opt("SELECT 1 FROM engram.evidence_segments WHERE tenant_id=$1 AND site_id=$2 AND evidence_segment_id=$3 AND evidence_id=$4 AND channel_or_topic=$5 AND purpose_scope=ARRAY[$6::text] AND metadata=$7
        AND start_time IS NULL AND end_time IS NULL AND frame_start IS NULL AND frame_end IS NULL AND region_2d IS NULL AND region_3d IS NULL AND coordinate_frame IS NULL AND transcript_span IS NULL",
        &[&tenant,&site,&segment,&evidence_id,&resolved.topic(),&context.purpose(),&metadata]).await.map_err(database)?;
    if exact.is_none() {
        return Err(Error::Corrupt);
    }
    tx.execute("INSERT INTO engram.event_evidence_segments (tenant_id,site_id,event_id,evidence_segment_id,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY[$5::text]) ON CONFLICT DO NOTHING",
        &[&tenant,&site,&event,&segment,&context.purpose()]).await.map_err(database)?;
    if tx.query_opt("SELECT 1 FROM engram.event_evidence_segments WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3 AND evidence_segment_id=$4 AND purpose_scope=ARRAY[$5::text]",
        &[&tenant,&site,&event,&segment,&context.purpose()]).await.map_err(database)?.is_none() { return Err(Error::NotFound); }
    Ok(segment)
}

async fn require_context(
    tx: &Transaction<'_>,
    context: &EvidenceAccessContext,
) -> Result<(), Error> {
    let row = tx.query_one("SELECT engram.current_tenant_id(),engram.current_site_id(),engram.current_actor_id(),current_setting('engram.purpose',true)", &[]).await.map_err(database)?;
    if row.get::<_, Option<Uuid>>(0) != Some(Uuid::from_bytes(*context.tenant_id()))
        || row.get::<_, Option<Uuid>>(1) != Some(Uuid::from_bytes(*context.site_id()))
        || row.get::<_, Option<Uuid>>(2) != Some(Uuid::from_bytes(*context.actor_id()))
        || row.get::<_, Option<String>>(3).as_deref() != Some(context.purpose())
    {
        return Err(Error::ScopeMismatch);
    }
    Ok(())
}
fn hex(bytes: &[u8]) -> String {
    let mut value = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut value, "{byte:02x}").expect("String write");
    }
    value
}
fn database(_: tokio_postgres::Error) -> Error {
    Error::StorageUnavailable
}
