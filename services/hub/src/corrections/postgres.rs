use std::fmt::{self, Debug, Formatter};

use engram_core::claim::AuthorityReceipt;
use engram_core::event::EventSchemaRegistration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use super::{
    CorrectionAuthorizationPolicy, CorrectionCandidate, CorrectionCanonicalStatus, CorrectionError,
    CorrectionProjectionRequest, CorrectionProjectionStatus, CorrectionProjector,
    CorrectionReceipt, PreparedCorrection,
};
use crate::claims::postgres::{
    append_claim_evidence_relation_in_transaction, append_claim_relation_in_transaction,
};
use crate::claims::{scope_claim_transaction, ClaimStore, ClaimStoreContext};
use crate::events::{
    append_local_candidate_event_in_transaction, EventAppendDisposition, SiteEventContext,
    SiteEventLedger, SiteEventLedgerError,
};

const OPERATION_HASH_DOMAIN: &[u8] = b"ENGRAM\0MEMORY_CORRECTION_OPERATION\0V1\0";

const INSERT_AUDIT_SQL: &str = "INSERT INTO engram.memory_correction_audit (
    correction_event_id, tenant_id, site_id, target_claim_id, new_claim_id,
    corrects_edge_id, evidence_edge_id, actor_id, authority_id,
    authority_epoch, rationale_sha256, event_content_sha256, operation_sha256,
    trace_id, purpose_scope
) VALUES (
    $1, $2, $3, $4, $5, $6, $7, $8, $9, $10::text::numeric,
    $11, $12, $13, $14, ARRAY[$15::text]::text[]
)
ON CONFLICT DO NOTHING
RETURNING correction_event_id";

const SELECT_AUDIT_SQL: &str = "SELECT operation_sha256
FROM engram.memory_correction_audit
WHERE tenant_id = $1
  AND site_id = $2
  AND correction_event_id = $3";

/// Concrete local-development `PostgreSQL` correction adapter.
pub struct CorrectionStore<'registry> {
    event_ledger: SiteEventLedger<'registry>,
    claim_context: ClaimStoreContext,
    local_candidate: SourceAdmissionPolicySnapshot,
}

impl<'registry> CorrectionStore<'registry> {
    /// Opens an explicitly local-development correction store.
    ///
    /// The supplied policy must already allow the correction Event schema.
    /// This does not activate or approve it as a production policy.
    ///
    /// # Errors
    ///
    /// Rejects a nonlocal no-TLS endpoint, invalid registry/policy state, or
    /// database connection failure.
    pub async fn open_local_candidate(
        database_url: &str,
        context: ClaimStoreContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        local_candidate: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, CorrectionError> {
        let candidate_copy = SourceAdmissionPolicySnapshot::compile(
            local_candidate.exact_bytes().to_vec().into_boxed_slice(),
        )
        .map_err(|_| CorrectionError::InvalidRequest)?;
        let event_context = SiteEventContext::new(
            context.tenant_id(),
            context.site_id(),
            context.actor_id(),
            context.purpose(),
        )
        .map_err(map_event_error)?;
        let event_ledger = SiteEventLedger::open_local_candidate(
            database_url,
            event_context,
            registry,
            local_candidate,
        )
        .await
        .map_err(map_event_error)?;
        Ok(Self {
            event_ledger,
            claim_context: context,
            local_candidate: candidate_copy,
        })
    }

    /// Authorizes and atomically appends one correction, then invokes the
    /// supplied post-commit projector.
    ///
    /// A projection error becomes `ACCEPTED_PENDING_PROJECTION`; it never
    /// erases or disguises committed immutable correction history.
    ///
    /// # Errors
    ///
    /// Fails before commit for invalid Scope, unavailable/denied Authority,
    /// invalid Event admission, missing parents, conflicts, or database state.
    pub async fn correct<A, P>(
        &mut self,
        candidate: CorrectionCandidate,
        authorization: &A,
        projector: &mut P,
    ) -> Result<CorrectionReceipt, CorrectionError>
    where
        A: CorrectionAuthorizationPolicy,
        P: CorrectionProjector,
    {
        if candidate.context() != &self.claim_context {
            return Err(CorrectionError::InvalidRequest);
        }
        let event_context = &self.event_ledger.context;
        let schema_admission = &self.event_ledger.schema_admission;
        let local_candidate = &self.local_candidate;
        let transaction = self
            .event_ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| CorrectionError::Database)?;
        scope_claim_transaction(&transaction, &self.claim_context).await?;
        let target = ClaimStore::get_canonical_claim_in_transaction(
            &transaction,
            candidate.target_claim_id(),
        )
        .await?
        .ok_or(CorrectionError::NotFound)?;
        let prepared = candidate
            .authorize_and_prepare(&target, authorization)
            .await?;
        let authority_receipt = prepared
            .claim()
            .authority_receipt()
            .ok_or(CorrectionError::InvalidStoredState)?;

        append_event(
            &transaction,
            schema_admission,
            local_candidate,
            event_context,
            &candidate,
        )
        .await?;
        ClaimStore::append_claim_in_transaction(
            &transaction,
            &self.claim_context,
            prepared.claim(),
        )
        .await?;
        append_claim_relation_in_transaction(
            &transaction,
            &self.claim_context,
            prepared.relation(),
        )
        .await?;
        if let Some(evidence) = prepared.evidence_relation() {
            append_claim_evidence_relation_in_transaction(
                &transaction,
                &self.claim_context,
                evidence,
            )
            .await?;
        }
        let canonical_status = append_audit(
            &transaction,
            &self.claim_context,
            &candidate,
            &prepared,
            authority_receipt,
        )
        .await?;
        let projection_request = CorrectionProjectionRequest::new(&candidate, &target);
        transaction
            .commit()
            .await
            .map_err(|_| CorrectionError::Database)?;

        let projection_status = projector
            .project(projection_request)
            .await
            .unwrap_or(CorrectionProjectionStatus::AcceptedPendingProjection);
        Ok(CorrectionReceipt::new(
            &candidate,
            canonical_status,
            projection_status,
        ))
    }
}

impl Debug for CorrectionStore<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CorrectionStore([REDACTED])")
    }
}

async fn append_event(
    transaction: &Transaction<'_>,
    schema_admission: &engram_core::event::SchemaAdmission<'_>,
    local_candidate: &SourceAdmissionPolicySnapshot,
    event_context: &SiteEventContext,
    candidate: &CorrectionCandidate,
) -> Result<(), CorrectionError> {
    let result = append_local_candidate_event_in_transaction(
        transaction,
        schema_admission,
        local_candidate,
        event_context,
        candidate.exact_event_wire(),
    )
    .await
    .map_err(map_event_error)?;
    let durable = match result.disposition {
        EventAppendDisposition::Accepted(value) | EventAppendDisposition::Duplicate(value) => value,
        EventAppendDisposition::Rejected(_) | EventAppendDisposition::Quarantined(_) => {
            return Err(CorrectionError::InvalidEvent);
        }
    };
    if durable.event_id.as_bytes() != candidate.correction_event_id().as_bytes() {
        return Err(CorrectionError::InvalidStoredState);
    }
    Ok(())
}

async fn append_audit(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    candidate: &CorrectionCandidate,
    prepared: &PreparedCorrection,
    authority_receipt: AuthorityReceipt,
) -> Result<CorrectionCanonicalStatus, CorrectionError> {
    let operation_sha256 = operation_sha256(candidate, prepared, authority_receipt);
    let correction_event_id = uuid(*candidate.correction_event_id().as_bytes());
    let target_claim_id = uuid(*candidate.target_claim_id().as_bytes());
    let new_claim_id = uuid(*prepared.claim().claim_id().as_bytes());
    let corrects_edge_id = uuid(*prepared.relation().edge_id().as_bytes());
    let evidence_edge_id = prepared
        .evidence_relation()
        .map(|value| uuid(*value.edge_id().as_bytes()));
    let authority_id = uuid(*authority_receipt.authority_id().as_bytes());
    let authority_epoch = authority_receipt.epoch().get().to_string();
    let rationale_sha256 = candidate.rationale_sha256().to_vec();
    let event_content_sha256 = candidate.event_content_hash().to_vec();
    let operation_sha256_vec = operation_sha256.to_vec();
    let trace_id = candidate.trace_id().map(|value| value.to_vec());
    let inserted = transaction
        .query_opt(
            INSERT_AUDIT_SQL,
            &[
                &correction_event_id,
                &context.tenant_id(),
                &context.site_id(),
                &target_claim_id,
                &new_claim_id,
                &corrects_edge_id,
                &evidence_edge_id,
                &context.actor_id(),
                &authority_id,
                &authority_epoch,
                &rationale_sha256,
                &event_content_sha256,
                &operation_sha256_vec,
                &trace_id,
                &context.purpose(),
            ],
        )
        .await
        .map_err(|_| CorrectionError::Database)?;
    if inserted.is_some() {
        return Ok(CorrectionCanonicalStatus::Accepted);
    }
    let existing = transaction
        .query_opt(
            SELECT_AUDIT_SQL,
            &[
                &context.tenant_id(),
                &context.site_id(),
                &correction_event_id,
            ],
        )
        .await
        .map_err(|_| CorrectionError::Database)?;
    match existing {
        Some(row) if row.get::<_, Vec<u8>>(0).as_slice() == operation_sha256 => {
            Ok(CorrectionCanonicalStatus::Duplicate)
        }
        Some(_) | None => Err(CorrectionError::Conflict),
    }
}

fn operation_sha256(
    candidate: &CorrectionCandidate,
    prepared: &PreparedCorrection,
    authority_receipt: AuthorityReceipt,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(OPERATION_HASH_DOMAIN);
    hash_field(&mut hasher, candidate.exact_event_wire());
    hash_field(
        &mut hasher,
        prepared.claim().append_fingerprint().as_bytes(),
    );
    hash_field(
        &mut hasher,
        prepared.relation().append_fingerprint().as_bytes(),
    );
    match prepared.evidence_relation() {
        Some(value) => {
            hasher.update([1]);
            hash_field(&mut hasher, value.append_fingerprint().as_bytes());
        }
        None => hasher.update([0]),
    }
    hash_field(&mut hasher, authority_receipt.authority_id().as_bytes());
    hash_field(&mut hasher, &authority_receipt.epoch().get().to_be_bytes());
    hasher.finalize().into()
}

fn hash_field(hasher: &mut Sha256, value: &[u8]) {
    hasher.update(u64::try_from(value.len()).unwrap_or(u64::MAX).to_be_bytes());
    hasher.update(value);
}

const fn uuid(value: [u8; 16]) -> Uuid {
    Uuid::from_bytes(value)
}

fn map_event_error(value: SiteEventLedgerError) -> CorrectionError {
    match value {
        SiteEventLedgerError::InvalidContext | SiteEventLedgerError::InvalidSchemaRegistry => {
            CorrectionError::InvalidRequest
        }
        SiteEventLedgerError::LocalDatabaseRequired | SiteEventLedgerError::Database => {
            CorrectionError::Database
        }
        SiteEventLedgerError::PolicyAuthorityUnavailable => CorrectionError::AuthorityUnavailable,
        SiteEventLedgerError::InvalidStoredState => CorrectionError::InvalidStoredState,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn audit_contract_is_append_only_scope_guarded_and_reason_hash_bound() {
        let migration = include_str!("../../../../db/migrations/0016_memory_correction_audit.sql");
        for required in [
            "CREATE TABLE engram.memory_correction_audit",
            "rationale_sha256 bytea NOT NULL",
            "event_content_sha256 bytea NOT NULL",
            "operation_sha256 bytea NOT NULL",
            "edge_kind = 'CORRECTS'",
            "ENABLE ROW LEVEL SECURITY",
            "FORCE ROW LEVEL SECURITY",
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            "BEFORE UPDATE OR DELETE OR TRUNCATE",
        ] {
            assert!(migration.contains(required), "missing {required}");
        }
    }
}
