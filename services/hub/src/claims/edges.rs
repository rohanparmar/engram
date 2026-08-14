//! Concrete append-only Claim-lineage operations for [`super::ClaimStore`].

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use engram_core::claim::{
    AuthorityEpoch, AuthorityReceipt, ClaimProvenance, ProposerVersion, RecordedTime,
    StructuredValue,
};
use engram_core::claim_edge::{
    ClaimEvidenceRelation, ClaimRelation, ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope,
    EventEvidenceReferenceKey, EvidenceRelationKind, NewClaimEvidenceRelation, NewClaimRelation,
};
use engram_core::entity::{ClaimId, ScopeValue};
use prost::Message;
use prost_types::Struct;
use serde_json::Value as JsonValue;
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::Uuid;

use super::postgres::{
    actor_uuid, authority_uuid, claim_uuid, core_actor_id, core_authority_id, core_claim_id,
    core_event_id, core_scope_id, core_site_id, digest_from_row, event_uuid, map_db_error,
    optional_digest_from_row, proposer_from_columns, recorded_time_from_columns,
    require_visible_ids, row_uuid, scope_transaction, scope_uuid, site_uuid, struct_to_json,
    structured_contains_negative_zero, timestamp_projection, ClaimStore, ScopedParent,
};
use super::{
    CanonicalV1LineageEntry, CanonicalV1LineagePage, ClaimStoreContext, ClaimStoreError,
    LineageAppendReceipt, LineageAppendStatus, LineageCursor, PageLimit,
};

macro_rules! canonical_v1_lineage_select_columns {
    () => {
        "edge_id, tenant_id, site_id, claim_edge_contract_version, from_claim_id,
         to_claim_id, target_event_id, target_evidence_reference_ordinal,
         edge_kind::text, source_event_id, proposed_by_actor_id, proposer_type,
         proposer_version, model_id, model_content_hash, input_hash, prompt_hash,
         authority_id, authority_epoch::text, purpose_scope, metadata,
         metadata_protobuf, metadata_sha256, canonical_v1_bytes,
         canonical_v1_sha256, append_request_sha256, recorded_at,
         recorded_at_seconds, recorded_at_nanos"
    };
}

macro_rules! canonical_v1_lineage_select_columns_from_edge {
    () => {
        "edge.edge_id, edge.tenant_id, edge.site_id,
         edge.claim_edge_contract_version, edge.from_claim_id,
         edge.to_claim_id, edge.target_event_id,
         edge.target_evidence_reference_ordinal, edge.edge_kind::text,
         edge.source_event_id, edge.proposed_by_actor_id, edge.proposer_type,
         edge.proposer_version, edge.model_id, edge.model_content_hash,
         edge.input_hash, edge.prompt_hash, edge.authority_id,
         edge.authority_epoch::text, edge.purpose_scope, edge.metadata,
         edge.metadata_protobuf, edge.metadata_sha256,
         edge.canonical_v1_bytes, edge.canonical_v1_sha256,
         edge.append_request_sha256, edge.recorded_at,
         edge.recorded_at_seconds, edge.recorded_at_nanos"
    };
}

/// Exact ordered row projection consumed by
/// [`canonical_v1_lineage_from_row`].
pub const CANONICAL_V1_LINEAGE_SELECT_COLUMNS: &str = canonical_v1_lineage_select_columns!();

const GET_CANONICAL_V1_LINEAGE_SQL: &str = concat!(
    "SELECT ",
    canonical_v1_lineage_select_columns!(),
    "
     FROM engram.claim_edges
     WHERE edge_id = $1
       AND tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()"
);

const LIST_CANONICAL_V1_LINEAGE_SQL: &str = concat!(
    "SELECT ",
    canonical_v1_lineage_select_columns_from_edge!(),
    "
     FROM engram.claim_edges AS edge
     JOIN engram.claims AS source_claim
       ON source_claim.tenant_id = edge.tenant_id
      AND source_claim.site_id = edge.site_id
      AND source_claim.claim_id = edge.from_claim_id
      AND source_claim.claim_contract_version = 1
     LEFT JOIN engram.claims AS target_claim
       ON target_claim.tenant_id = edge.tenant_id
      AND target_claim.site_id = edge.site_id
      AND target_claim.claim_id = edge.to_claim_id
      AND target_claim.claim_contract_version = 1
     JOIN engram.events AS source_event
       ON source_event.tenant_id = edge.tenant_id
      AND source_event.site_id = edge.site_id
      AND source_event.event_id = edge.source_event_id
     JOIN engram.event_admission_records AS source_admission
       ON source_admission.tenant_id = edge.tenant_id
      AND source_admission.site_id = edge.site_id
      AND source_admission.event_id = edge.source_event_id
     JOIN engram.actors AS proposer
       ON proposer.tenant_id = edge.tenant_id
      AND proposer.site_id = edge.site_id
      AND proposer.actor_id = edge.proposed_by_actor_id
     LEFT JOIN engram.events AS evidence_event
       ON evidence_event.tenant_id = edge.tenant_id
      AND evidence_event.site_id = edge.site_id
      AND evidence_event.event_id = edge.target_event_id
     LEFT JOIN engram.event_admission_records AS evidence_admission
       ON evidence_admission.tenant_id = edge.tenant_id
      AND evidence_admission.site_id = edge.site_id
      AND evidence_admission.event_id = edge.target_event_id
     LEFT JOIN engram.event_mcap_evidence_references AS evidence_reference
       ON evidence_reference.tenant_id = edge.tenant_id
      AND evidence_reference.site_id = edge.site_id
      AND evidence_reference.event_id = edge.target_event_id
      AND evidence_reference.reference_ordinal = edge.target_evidence_reference_ordinal
     WHERE edge.tenant_id = engram.current_tenant_id()
       AND edge.site_id = engram.current_site_id()
       AND edge.claim_edge_contract_version = 1
       AND (edge.from_claim_id = $1 OR edge.to_claim_id = $1)
       AND ($2::uuid IS NULL OR edge.edge_id > $2)
       AND (
            (edge.to_claim_id IS NOT NULL AND target_claim.claim_id IS NOT NULL)
            OR (
                edge.target_event_id IS NOT NULL
                AND evidence_event.event_id IS NOT NULL
                AND evidence_admission.event_id IS NOT NULL
                AND evidence_reference.event_id IS NOT NULL
            )
       )
     ORDER BY edge.edge_id
     LIMIT $3"
);

const INSERT_CANONICAL_V1_LINEAGE_SQL: &str = "INSERT INTO engram.claim_edges (
        edge_id, tenant_id, site_id, from_claim_id, to_claim_id,
        target_event_id, target_evidence_reference_ordinal, edge_kind,
        source_event_id, proposed_by_actor_id, proposer_type, proposer_version,
        model_id, model_content_hash, input_hash, prompt_hash, authority_id,
        authority_epoch, purpose_scope, metadata, metadata_protobuf,
        metadata_sha256, canonical_v1_bytes, canonical_v1_sha256,
        append_request_sha256, claim_edge_contract_version,
        recorded_at_seconds, recorded_at_nanos
     ) VALUES (
        $1, $2, $3, $4, $5, $6, $7, $8::text::engram.claim_edge_kind,
        $9, $10, $11, $12, $13, $14, $15, $16, $17,
        $18::text::numeric, $19, $20, $21, $22, $23, $24, $25, 1, 0, 0
     )
     ON CONFLICT DO NOTHING
     RETURNING recorded_at_seconds, recorded_at_nanos, append_request_sha256";

const REQUIRE_EXACT_EVIDENCE_REFERENCE_SQL: &str = "SELECT event_id, reference_ordinal
     FROM engram.event_mcap_evidence_references
     WHERE tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()
       AND event_id = $1
       AND reference_ordinal = $2";

impl ClaimStore {
    /// Appends one immutable Claim-to-Claim relation or returns its original receipt.
    ///
    /// # Errors
    ///
    /// Rejects cross-scope input, hidden or non-canonical parents, semantic
    /// cycles rejected by persistence, and Edge-ID reuse with different bytes.
    pub async fn append_claim_relation(
        &mut self,
        candidate: &NewClaimRelation,
    ) -> Result<LineageAppendReceipt<ClaimRelation>, ClaimStoreError> {
        let context = self.context.clone();
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_db_error)?;
        scope_transaction(&transaction, &context).await?;
        let receipt =
            append_claim_relation_in_transaction(&transaction, &context, candidate).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(receipt)
    }

    /// Appends one immutable relation to an exact admitted Event Evidence reference.
    ///
    /// # Errors
    ///
    /// Rejects cross-scope input, hidden or non-canonical parents, an absent
    /// exact Event/reference-ordinal pair, and conflicting Edge-ID reuse.
    pub async fn append_claim_evidence_relation(
        &mut self,
        candidate: &NewClaimEvidenceRelation,
    ) -> Result<LineageAppendReceipt<ClaimEvidenceRelation>, ClaimStoreError> {
        let context = self.context.clone();
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_db_error)?;
        scope_transaction(&transaction, &context).await?;
        let receipt =
            append_claim_evidence_relation_in_transaction(&transaction, &context, candidate)
                .await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(receipt)
    }

    /// Lists one bounded direct-adjacency page for a visible canonical-v1 Claim.
    ///
    /// Both incoming and outgoing Claim relations are returned. Evidence
    /// relations are incident only on their focal Claim. The cursor is
    /// exclusive and does not claim a frozen graph snapshot.
    ///
    /// # Errors
    ///
    /// Fails closed when the focal Claim or any returned parent is hidden or
    /// malformed, or stored canonical bytes do not match their projections.
    pub async fn list_canonical_v1_lineage(
        &mut self,
        claim_id: ClaimId,
        cursor: Option<LineageCursor>,
        limit: PageLimit,
    ) -> Result<CanonicalV1LineagePage, ClaimStoreError> {
        let context = self.context.clone();
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &context).await?;
        require_visible_ids(
            &transaction,
            ScopedParent::CanonicalClaim,
            &BTreeSet::from([claim_uuid(claim_id)]),
        )
        .await?;
        let cursor = cursor.map(|value| edge_uuid(value.0));
        let fetch_limit = i64::from(limit.get()) + 1;
        let mut rows = transaction
            .query(
                LIST_CANONICAL_V1_LINEAGE_SQL,
                &[&claim_uuid(claim_id), &cursor, &fetch_limit],
            )
            .await
            .map_err(map_db_error)?;
        let has_next_page = rows.len() > usize::from(limit.get());
        if has_next_page {
            rows.truncate(usize::from(limit.get()));
        }
        let entries = rows
            .iter()
            .map(lineage_from_row)
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor = if has_next_page {
            entries
                .last()
                .map(CanonicalV1LineageEntry::edge_id)
                .map(LineageCursor::new)
        } else {
            None
        };
        transaction.commit().await.map_err(map_db_error)?;
        Ok(CanonicalV1LineagePage::new(entries, next_cursor))
    }
}

/// Transaction-local Claim-relation append retained for the later atomic
/// correction flow. The caller must use `READ COMMITTED` isolation and owns
/// scoping and commit/rollback; replacement-family cycle correctness relies on
/// the database's commit-time constraint trigger under that isolation level.
pub(crate) async fn append_claim_relation_in_transaction(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    candidate: &NewClaimRelation,
) -> Result<LineageAppendReceipt<ClaimRelation>, ClaimStoreError> {
    let receipt =
        append_lineage_in_transaction(transaction, context, NewLineage::Claim(candidate)).await?;
    match receipt.entry {
        CanonicalV1LineageEntry::Claim(relation) => Ok(LineageAppendReceipt::new(
            receipt.status,
            relation,
            receipt.append_request_sha256,
        )),
        CanonicalV1LineageEntry::Evidence(_) => Err(ClaimStoreError::InvalidStoredState),
    }
}

/// Transaction-local Evidence-relation append retained for atomic producers.
/// The caller owns scoping and commit/rollback.
pub(crate) async fn append_claim_evidence_relation_in_transaction(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    candidate: &NewClaimEvidenceRelation,
) -> Result<LineageAppendReceipt<ClaimEvidenceRelation>, ClaimStoreError> {
    let receipt =
        append_lineage_in_transaction(transaction, context, NewLineage::Evidence(candidate))
            .await?;
    match receipt.entry {
        CanonicalV1LineageEntry::Evidence(relation) => Ok(LineageAppendReceipt::new(
            receipt.status,
            relation,
            receipt.append_request_sha256,
        )),
        CanonicalV1LineageEntry::Claim(_) => Err(ClaimStoreError::InvalidStoredState),
    }
}

/// Shared implementation seam retained inside the concrete adapter so a
/// later correction transaction can append its Claim and relations atomically.
#[allow(
    clippy::too_many_lines,
    reason = "one transaction derives and binds every normalized canonical-v1 Edge field"
)]
async fn append_lineage_in_transaction(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    candidate: NewLineage<'_>,
) -> Result<StoredLineageReceipt, ClaimStoreError> {
    require_candidate_context(context, candidate)?;
    let canonical_v1_bytes = candidate.canonical_v1_bytes();
    let expected_digest = candidate.append_fingerprint();
    if Sha256::digest(&canonical_v1_bytes).as_slice() != expected_digest {
        return Err(ClaimStoreError::InvalidRequest);
    }
    let edge_id = edge_uuid(candidate.edge_id());
    lock_scoped_edge_id(transaction, context, edge_id).await?;

    // A once-valid parent may later become unavailable. Exact retry
    // classification therefore deliberately precedes current-parent checks.
    if let Some(receipt) =
        classify_existing(transaction, edge_id, &canonical_v1_bytes, expected_digest).await?
    {
        return Ok(receipt);
    }

    let scope = candidate.scope();
    require_visible_ids(
        transaction,
        ScopedParent::Site,
        &BTreeSet::from([site_uuid(scope.site_id())]),
    )
    .await?;
    require_visible_ids(
        transaction,
        ScopedParent::CanonicalClaim,
        &candidate.claim_ids(),
    )
    .await?;
    let source_event_id = event_uuid(candidate.provenance().claim_provenance().source_event_id());
    let mut event_ids = BTreeSet::from([source_event_id]);
    if let Some(reference) = candidate.evidence_reference() {
        event_ids.insert(event_uuid(reference.event_id()));
    }
    require_visible_ids(transaction, ScopedParent::Event, &event_ids).await?;
    require_visible_ids(transaction, ScopedParent::EventAdmission, &event_ids).await?;
    let proposed_by_actor_id = actor_uuid(
        candidate
            .provenance()
            .claim_provenance()
            .proposed_by_actor_id(),
    );
    require_visible_ids(
        transaction,
        ScopedParent::Actor,
        &BTreeSet::from([proposed_by_actor_id]),
    )
    .await?;
    if let Some(reference) = candidate.evidence_reference() {
        require_exact_evidence_reference(transaction, reference).await?;
    }

    let source_claim_id = claim_uuid(candidate.source_claim_id());
    let target_claim_id = candidate.target_claim_id().map(claim_uuid);
    let target_event_id = candidate
        .evidence_reference()
        .map(EventEvidenceReferenceKey::event_id)
        .map(event_uuid);
    let target_evidence_reference_ordinal = candidate
        .evidence_reference()
        .map(EventEvidenceReferenceKey::reference_ordinal)
        .map(|value| i32::try_from(value).map_err(|_| ClaimStoreError::InvalidRequest))
        .transpose()?;
    let provenance = candidate.provenance();
    let proposer = provenance.claim_provenance().proposer();
    let proposer_type = proposer.proposer_type().as_str();
    let proposer_version = proposer.version().as_str();
    let model_id = proposer
        .model()
        .map(|model| Uuid::from_bytes(model.model_id().into_bytes()));
    let model_content_hash = proposer
        .model()
        .map(|model| model.content_hash().as_bytes().to_vec());
    let input_hash = proposer
        .model()
        .map(|model| model.input_hash().as_bytes().to_vec());
    let prompt_hash = proposer
        .model()
        .map(|model| model.prompt_hash().as_bytes().to_vec());
    let authority_receipt = provenance.authority_receipt();
    let authority_id = authority_receipt.map(|value| authority_uuid(value.authority_id()));
    let authority_epoch = authority_receipt.map(|value| value.epoch().get().to_string());
    let purpose_scope = vec![scope.purpose().as_str().to_owned()];
    let metadata = struct_to_json(candidate.metadata().as_struct());
    let metadata_protobuf = candidate.metadata().as_struct().encode_to_vec();
    let metadata_sha256 = Sha256::digest(&metadata_protobuf).to_vec();
    let canonical_v1_sha256 = expected_digest.to_vec();
    let append_request_sha256 = expected_digest.to_vec();
    let inserted = transaction
        .query_opt(
            INSERT_CANONICAL_V1_LINEAGE_SQL,
            &[
                &edge_id,
                &scope_uuid(scope.tenant_id()),
                &site_uuid(scope.site_id()),
                &source_claim_id,
                &target_claim_id,
                &target_event_id,
                &target_evidence_reference_ordinal,
                &candidate.kind_name(),
                &source_event_id,
                &proposed_by_actor_id,
                &proposer_type,
                &proposer_version,
                &model_id,
                &model_content_hash,
                &input_hash,
                &prompt_hash,
                &authority_id,
                &authority_epoch,
                &purpose_scope,
                &metadata,
                &metadata_protobuf,
                &metadata_sha256,
                &canonical_v1_bytes,
                &canonical_v1_sha256,
                &append_request_sha256,
            ],
        )
        .await
        .map_err(map_db_error)?;

    if let Some(row) = inserted {
        let recorded_at = recorded_time_from_columns(&row, 0, 1)?;
        let stored_digest = digest_from_row(&row, 2)?;
        if stored_digest != expected_digest {
            return Err(ClaimStoreError::InvalidStoredState);
        }
        Ok(StoredLineageReceipt {
            status: LineageAppendStatus::Accepted,
            entry: candidate.record(recorded_at),
            append_request_sha256: stored_digest,
        })
    } else {
        classify_existing(transaction, edge_id, &canonical_v1_bytes, expected_digest)
            .await?
            .ok_or(ClaimStoreError::Conflict)
    }
}

async fn lock_scoped_edge_id(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    edge_id: Uuid,
) -> Result<(), ClaimStoreError> {
    transaction
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended(
                $1::uuid::text || ':' || $2::uuid::text || ':' || $3 || ':' || $4::uuid::text,
                0
            ))",
            &[
                &context.tenant_id,
                &context.site_id,
                &context.purpose,
                &edge_id,
            ],
        )
        .await
        .map_err(map_db_error)?;
    Ok(())
}

async fn require_exact_evidence_reference(
    transaction: &Transaction<'_>,
    reference: EventEvidenceReferenceKey,
) -> Result<(), ClaimStoreError> {
    let ordinal = i32::try_from(reference.reference_ordinal())
        .map_err(|_| ClaimStoreError::InvalidRequest)?;
    let row = transaction
        .query_opt(
            REQUIRE_EXACT_EVIDENCE_REFERENCE_SQL,
            &[&event_uuid(reference.event_id()), &ordinal],
        )
        .await
        .map_err(map_db_error)?;
    if row.is_some() {
        Ok(())
    } else {
        Err(ClaimStoreError::NotFound)
    }
}

async fn classify_existing(
    transaction: &Transaction<'_>,
    edge_id: Uuid,
    expected_bytes: &[u8],
    expected_digest: [u8; 32],
) -> Result<Option<StoredLineageReceipt>, ClaimStoreError> {
    let Some(row) = transaction
        .query_opt(GET_CANONICAL_V1_LINEAGE_SQL, &[&edge_id])
        .await
        .map_err(map_db_error)?
    else {
        return Ok(None);
    };
    let stored_bytes = row
        .try_get::<_, Vec<u8>>(23)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let stored_digest = digest_from_row(&row, 25)?;
    if stored_bytes != expected_bytes || stored_digest != expected_digest {
        return Err(ClaimStoreError::Conflict);
    }
    let entry = lineage_from_row(&row)?;
    if entry_fingerprint(&entry) != stored_digest {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    Ok(Some(StoredLineageReceipt {
        status: LineageAppendStatus::Duplicate,
        entry,
        append_request_sha256: stored_digest,
    }))
}

#[allow(
    clippy::too_many_lines,
    reason = "rehydration validates every normalized canonical-v1 Edge field"
)]
fn lineage_from_row(row: &Row) -> Result<CanonicalV1LineageEntry, ClaimStoreError> {
    if row
        .try_get::<_, i16>(3)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        != 1
    {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let edge_id = row_uuid(row, 0).and_then(core_edge_id)?;
    let tenant_id = row_uuid(row, 1).and_then(core_scope_id)?;
    let site_id = row_uuid(row, 2).and_then(core_site_id)?;
    let source_claim_id = row_uuid(row, 4).and_then(core_claim_id)?;
    let target_claim_id = row
        .try_get::<_, Option<Uuid>>(5)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(core_claim_id)
        .transpose()?;
    let target_event_id = row
        .try_get::<_, Option<Uuid>>(6)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(core_event_id)
        .transpose()?;
    let target_evidence_reference_ordinal = row
        .try_get::<_, Option<i32>>(7)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(|value| u32::try_from(value).map_err(|_| ClaimStoreError::InvalidStoredState))
        .transpose()?;
    let kind = row
        .try_get::<_, String>(8)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let source_event_id = row_uuid(row, 9).and_then(core_event_id)?;
    let proposed_by_actor_id = row_uuid(row, 10).and_then(core_actor_id)?;
    let proposer_version = row
        .try_get::<_, String>(12)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(|value| {
            ProposerVersion::new(value).map_err(|_| ClaimStoreError::InvalidStoredState)
        })?;
    let model_id = row
        .try_get::<_, Option<Uuid>>(13)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(|value| value.to_string());
    let proposer = proposer_from_columns(
        &row.try_get::<_, String>(11)
            .map_err(|_| ClaimStoreError::InvalidStoredState)?,
        proposer_version,
        model_id,
        optional_digest_from_row(row, 14)?,
        optional_digest_from_row(row, 15)?,
        optional_digest_from_row(row, 16)?,
    )?;
    let authority_id = row
        .try_get::<_, Option<Uuid>>(17)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(core_authority_id)
        .transpose()?;
    let authority_epoch = row
        .try_get::<_, Option<String>>(18)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(|value| {
            value
                .parse::<u64>()
                .map(AuthorityEpoch::new)
                .map_err(|_| ClaimStoreError::InvalidStoredState)
        })
        .transpose()?;
    let authority_receipt = match (authority_id, authority_epoch) {
        (None, None) => None,
        (Some(authority_id), Some(authority_epoch)) => {
            Some(AuthorityReceipt::new(authority_id, authority_epoch))
        }
        _ => return Err(ClaimStoreError::InvalidStoredState),
    };
    let purpose_scope = row
        .try_get::<_, Vec<String>>(19)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let [purpose] = purpose_scope.as_slice() else {
        return Err(ClaimStoreError::InvalidStoredState);
    };
    let purpose =
        ScopeValue::new(purpose.clone()).map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let metadata_json = row
        .try_get::<_, JsonValue>(20)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let metadata_protobuf = row
        .try_get::<_, Vec<u8>>(21)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let metadata_sha256 = digest_from_row(row, 22)?;
    if Sha256::digest(&metadata_protobuf).as_slice() != metadata_sha256 {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let metadata_struct = Struct::decode(metadata_protobuf.as_slice())
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let metadata =
        StructuredValue::new(metadata_struct).map_err(|_| ClaimStoreError::InvalidStoredState)?;
    if metadata.as_struct().encode_to_vec() != metadata_protobuf
        || struct_to_json(metadata.as_struct()) != metadata_json
    {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let canonical_v1_bytes = row
        .try_get::<_, Vec<u8>>(23)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let canonical_v1_sha256 = digest_from_row(row, 24)?;
    let append_request_sha256 = digest_from_row(row, 25)?;
    if Sha256::digest(&canonical_v1_bytes).as_slice() != canonical_v1_sha256
        || canonical_v1_sha256 != append_request_sha256
    {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let recorded_projection = row
        .try_get::<_, DateTime<Utc>>(26)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let recorded_at = recorded_time_from_columns(row, 27, 28)?;
    if timestamp_projection(recorded_at.timestamp())? != recorded_projection {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let provenance = EdgeProvenance::new(
        ClaimProvenance::new(source_event_id, proposed_by_actor_id, proposer),
        authority_receipt,
    );
    let scope = EdgeScope::new(tenant_id, site_id, purpose);
    let entry = match (
        target_claim_id,
        target_event_id,
        target_evidence_reference_ordinal,
    ) {
        (Some(target_claim_id), None, None) => {
            let kind = ClaimRelationKind::try_from(kind.as_str())
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            let append_content = NewClaimRelation::new(
                edge_id,
                source_claim_id,
                target_claim_id,
                kind,
                provenance,
                scope,
                metadata,
            )
            .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            CanonicalV1LineageEntry::Claim(ClaimRelation::record(append_content, recorded_at))
        }
        (None, Some(target_event_id), Some(reference_ordinal)) => {
            let kind = EvidenceRelationKind::try_from(kind.as_str())
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            let evidence_reference =
                EventEvidenceReferenceKey::new(target_event_id, reference_ordinal)
                    .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            let append_content = NewClaimEvidenceRelation::new(
                edge_id,
                source_claim_id,
                evidence_reference,
                kind,
                provenance,
                scope,
                metadata,
            );
            CanonicalV1LineageEntry::Evidence(ClaimEvidenceRelation::record(
                append_content,
                recorded_at,
            ))
        }
        _ => return Err(ClaimStoreError::InvalidStoredState),
    };
    if entry_canonical_v1_bytes(&entry) != canonical_v1_bytes
        || entry_fingerprint(&entry) != append_request_sha256
    {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    Ok(entry)
}

/// Rehydrates one exact canonical-v1 direct-lineage Edge from
/// [`CANONICAL_V1_LINEAGE_SELECT_COLUMNS`] in its declared order.
///
/// # Errors
///
/// Fails closed when the row is malformed or disagrees with its canonical
/// bytes, hashes, typed endpoints, projections, or recorder timestamp.
pub fn canonical_v1_lineage_from_row(
    row: &Row,
) -> Result<CanonicalV1LineageEntry, ClaimStoreError> {
    lineage_from_row(row)
}

fn require_candidate_context(
    context: &ClaimStoreContext,
    candidate: NewLineage<'_>,
) -> Result<(), ClaimStoreError> {
    let scope = candidate.scope();
    if scope_uuid(scope.tenant_id()) != context.tenant_id
        || site_uuid(scope.site_id()) != context.site_id
        || actor_uuid(
            candidate
                .provenance()
                .claim_provenance()
                .proposed_by_actor_id(),
        ) != context.actor_id
        || scope.purpose().as_str() != context.purpose
        || structured_contains_negative_zero(candidate.metadata().as_struct())
    {
        Err(ClaimStoreError::InvalidRequest)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum NewLineage<'a> {
    Claim(&'a NewClaimRelation),
    Evidence(&'a NewClaimEvidenceRelation),
}

impl<'a> NewLineage<'a> {
    const fn edge_id(self) -> EdgeId {
        match self {
            Self::Claim(value) => value.edge_id(),
            Self::Evidence(value) => value.edge_id(),
        }
    }

    const fn source_claim_id(self) -> ClaimId {
        match self {
            Self::Claim(value) => value.source_claim_id(),
            Self::Evidence(value) => value.claim_id(),
        }
    }

    const fn target_claim_id(self) -> Option<ClaimId> {
        match self {
            Self::Claim(value) => Some(value.target_claim_id()),
            Self::Evidence(_) => None,
        }
    }

    const fn evidence_reference(self) -> Option<EventEvidenceReferenceKey> {
        match self {
            Self::Claim(_) => None,
            Self::Evidence(value) => Some(value.evidence_reference()),
        }
    }

    const fn kind_name(self) -> &'static str {
        match self {
            Self::Claim(value) => value.kind().as_str(),
            Self::Evidence(value) => value.kind().as_str(),
        }
    }

    const fn provenance(self) -> &'a EdgeProvenance {
        match self {
            Self::Claim(value) => value.provenance(),
            Self::Evidence(value) => value.provenance(),
        }
    }

    const fn scope(self) -> &'a EdgeScope {
        match self {
            Self::Claim(value) => value.scope(),
            Self::Evidence(value) => value.scope(),
        }
    }

    const fn metadata(self) -> &'a StructuredValue {
        match self {
            Self::Claim(value) => value.metadata(),
            Self::Evidence(value) => value.metadata(),
        }
    }

    fn canonical_v1_bytes(self) -> Vec<u8> {
        match self {
            Self::Claim(value) => value.canonical_v1_bytes(),
            Self::Evidence(value) => value.canonical_v1_bytes(),
        }
    }

    fn append_fingerprint(self) -> [u8; 32] {
        match self {
            Self::Claim(value) => value.append_fingerprint().into_bytes(),
            Self::Evidence(value) => value.append_fingerprint().into_bytes(),
        }
    }

    fn claim_ids(self) -> BTreeSet<Uuid> {
        let mut values = BTreeSet::from([claim_uuid(self.source_claim_id())]);
        if let Some(target) = self.target_claim_id() {
            values.insert(claim_uuid(target));
        }
        values
    }

    fn record(self, recorded_at: RecordedTime) -> CanonicalV1LineageEntry {
        match self {
            Self::Claim(value) => {
                CanonicalV1LineageEntry::Claim(ClaimRelation::record(value.clone(), recorded_at))
            }
            Self::Evidence(value) => CanonicalV1LineageEntry::Evidence(
                ClaimEvidenceRelation::record(value.clone(), recorded_at),
            ),
        }
    }
}

struct StoredLineageReceipt {
    status: LineageAppendStatus,
    entry: CanonicalV1LineageEntry,
    append_request_sha256: [u8; 32],
}

fn edge_uuid(value: EdgeId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

fn core_edge_id(value: Uuid) -> Result<EdgeId, ClaimStoreError> {
    EdgeId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

fn entry_canonical_v1_bytes(value: &CanonicalV1LineageEntry) -> Vec<u8> {
    match value {
        CanonicalV1LineageEntry::Claim(value) => value.canonical_v1_bytes(),
        CanonicalV1LineageEntry::Evidence(value) => value.canonical_v1_bytes(),
    }
}

fn entry_fingerprint(value: &CanonicalV1LineageEntry) -> [u8; 32] {
    match value {
        CanonicalV1LineageEntry::Claim(value) => value.append_fingerprint().into_bytes(),
        CanonicalV1LineageEntry::Evidence(value) => value.append_fingerprint().into_bytes(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prost::Message;
    use prost_types::{value::Kind, Struct, Value};
    use sha2::{Digest, Sha256};

    use super::{
        structured_contains_negative_zero, StructuredValue, GET_CANONICAL_V1_LINEAGE_SQL,
        INSERT_CANONICAL_V1_LINEAGE_SQL, LIST_CANONICAL_V1_LINEAGE_SQL,
        REQUIRE_EXACT_EVIDENCE_REFERENCE_SQL,
    };

    #[test]
    fn lineage_adapter_exposes_only_canonical_v1_operations() {
        let source = include_str!("edges.rs");

        for operation in [
            "pub async fn append_claim_relation",
            "pub async fn append_claim_evidence_relation",
            "pub async fn list_canonical_v1_lineage",
        ] {
            assert!(source.contains(operation), "missing {operation}");
        }
        for forbidden in [
            ["UPDATE ", "engram.claims"].concat(),
            ["DELETE FROM ", "engram.claims"].concat(),
        ] {
            assert!(!source.contains(&forbidden));
        }
    }

    #[test]
    fn append_locks_and_classifies_before_current_parent_preflights() {
        let source = include_str!("edges.rs");
        assert!(source.contains("pub(crate) async fn append_claim_relation_in_transaction"));
        let append = source
            .split("async fn append_lineage_in_transaction")
            .nth(1)
            .expect("shared transaction append");
        let lock = append
            .find("lock_scoped_edge_id")
            .expect("scoped Edge lock");
        let classify = append.find("classify_existing").expect("retry classify");
        let parent = append
            .find("ScopedParent::CanonicalClaim")
            .expect("canonical Claim preflight");

        assert!(lock < classify);
        assert!(classify < parent);
        assert!(source.contains(
            "$1::uuid::text || ':' || $2::uuid::text || ':' || $3 || ':' || $4::uuid::text"
        ));
        assert!(append.contains("ScopedParent::EventAdmission"));
        assert!(append.contains("ScopedParent::Actor"));
        assert!(append.contains("require_exact_evidence_reference"));
        assert!(INSERT_CANONICAL_V1_LINEAGE_SQL.contains("ON CONFLICT DO NOTHING"));
        assert!(source.matches("IsolationLevel::ReadCommitted").count() >= 2);
        assert!(source.contains("append_claim_relation_in_transaction"));
        assert!(source.contains("append_claim_evidence_relation_in_transaction"));
    }

    #[test]
    fn direct_adjacency_is_visible_deterministic_and_buffers_only_seventeen() {
        for parent in [
            "engram.claims AS source_claim",
            "engram.claims AS target_claim",
            "engram.events AS source_event",
            "engram.event_admission_records AS source_admission",
            "engram.actors AS proposer",
            "engram.events AS evidence_event",
            "engram.event_admission_records AS evidence_admission",
            "engram.event_mcap_evidence_references AS evidence_reference",
        ] {
            assert!(LIST_CANONICAL_V1_LINEAGE_SQL.contains(parent));
        }
        assert!(LIST_CANONICAL_V1_LINEAGE_SQL.contains("edge.from_claim_id = $1"));
        assert!(LIST_CANONICAL_V1_LINEAGE_SQL.contains("edge.to_claim_id = $1"));
        assert!(LIST_CANONICAL_V1_LINEAGE_SQL.contains("edge.edge_id > $2"));
        assert!(LIST_CANONICAL_V1_LINEAGE_SQL.contains("ORDER BY edge.edge_id"));
        assert!(LIST_CANONICAL_V1_LINEAGE_SQL.contains("LIMIT $3"));
        let source = include_str!("edges.rs");
        assert!(source.contains("let fetch_limit = i64::from(limit.get()) + 1"));
        assert!(source.contains("rows.truncate(usize::from(limit.get()))"));
    }

    #[test]
    fn evidence_preflight_uses_exact_event_and_reference_ordinal() {
        assert!(
            REQUIRE_EXACT_EVIDENCE_REFERENCE_SQL.contains("engram.event_mcap_evidence_references")
        );
        assert!(REQUIRE_EXACT_EVIDENCE_REFERENCE_SQL.contains("event_id = $1"));
        assert!(REQUIRE_EXACT_EVIDENCE_REFERENCE_SQL.contains("reference_ordinal = $2"));
    }

    #[test]
    fn stored_reads_bind_canonical_bytes_metadata_and_database_record_time() {
        for sql in [
            GET_CANONICAL_V1_LINEAGE_SQL,
            LIST_CANONICAL_V1_LINEAGE_SQL,
            INSERT_CANONICAL_V1_LINEAGE_SQL,
        ] {
            for field in [
                "metadata_protobuf",
                "metadata_sha256",
                "canonical_v1_bytes",
                "canonical_v1_sha256",
                "append_request_sha256",
                "recorded_at_seconds",
                "recorded_at_nanos",
            ] {
                assert!(sql.contains(field), "{field} must round-trip");
            }
        }
    }

    #[test]
    fn metadata_wire_round_trip_retains_exact_struct_and_digest() {
        let metadata = StructuredValue::new(Struct {
            fields: BTreeMap::from([(
                "reason".to_owned(),
                Value {
                    kind: Some(Kind::StringValue("verified".to_owned())),
                },
            )]),
        })
        .expect("metadata");
        let wire = metadata.as_struct().encode_to_vec();
        let decoded = Struct::decode(wire.as_slice()).expect("canonical Struct wire");

        assert_eq!(decoded, *metadata.as_struct());
        assert_eq!(
            Sha256::digest(&wire),
            Sha256::digest(decoded.encode_to_vec())
        );
        assert!(!structured_contains_negative_zero(&decoded));
    }
}
