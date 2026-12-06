use std::fmt::{self, Debug, Formatter};

use engram_core::claim::{AuthorityEpoch, AuthorityId, AuthorityReceipt};
use engram_core::event::EventSchemaRegistration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use super::{
    CorrectionAuthorizationInput, CorrectionAuthorizationPolicy, CorrectionCandidate,
    CorrectionCanonicalStatus, CorrectionError, CorrectionProjectionRequest,
    CorrectionProjectionStatus, CorrectionProjector, CorrectionReceipt, PreparedCorrection,
};
use crate::claims::postgres::{
    append_claim_evidence_relation_in_transaction, append_claim_relation_in_transaction,
};
use crate::claims::{scope_claim_transaction, ClaimStore, ClaimStoreContext};
use crate::events::{
    append_local_candidate_event_in_transaction, EventAppendDisposition, EventAppendReason,
    SiteEventContext, SiteEventLedger, SiteEventLedgerError,
};

const OPERATION_HASH_DOMAIN: &[u8] = b"ENGRAM\0MEMORY_CORRECTION_OPERATION\0V1\0";

const INSERT_AUDIT_SQL: &str = "SELECT correction_event_id
FROM engram.append_memory_correction_audit(
    $1, $2, $3, $4, $5, $6, $7, $8, $9, $10::text::numeric,
    $11, ARRAY[$12::text]::text[]
)";

const SELECT_AUDIT_SQL: &str = "SELECT
    correction_admission.protobuf,
    correcting_claim.append_request_sha256,
    correction_edge.append_request_sha256,
    evidence_edge.append_request_sha256
FROM engram.memory_correction_audit AS audit
JOIN engram.event_admission_records AS correction_admission
  ON correction_admission.tenant_id = audit.tenant_id
 AND correction_admission.site_id = audit.site_id
 AND correction_admission.event_id = audit.correction_event_id
JOIN engram.claims AS correcting_claim
  ON correcting_claim.tenant_id = audit.tenant_id
 AND correcting_claim.site_id = audit.site_id
 AND correcting_claim.claim_id = audit.new_claim_id
JOIN engram.claim_edges AS correction_edge
  ON correction_edge.tenant_id = audit.tenant_id
 AND correction_edge.site_id = audit.site_id
 AND correction_edge.edge_id = audit.corrects_edge_id
LEFT JOIN engram.claim_edges AS evidence_edge
  ON evidence_edge.tenant_id = audit.tenant_id
 AND evidence_edge.site_id = audit.site_id
 AND evidence_edge.edge_id = audit.evidence_edge_id
WHERE audit.tenant_id = $1
  AND audit.site_id = $2
  AND audit.correction_event_id = $3";

const SELECT_ORIGINAL_AUTHORITY_SQL: &str = "SELECT authority_id, authority_epoch::text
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
        let event_context = event_scope(&context)?;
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

    /// Opens the CLI's correction connection without provisioning any policy.
    /// Source admission checks the installed policy inside the authorized write.
    /// # Errors
    /// Rejects an invalid context, schema registry or local database connection.
    pub async fn open_for_signed_grant(
        database_url: &str,
        context: ClaimStoreContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        local_candidate: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, CorrectionError> {
        let event_ledger = SiteEventLedger::open(database_url, event_scope(&context)?, registry)
            .await
            .map_err(map_event_error)?;
        Ok(Self {
            event_ledger,
            claim_context: context,
            local_candidate,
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
        authorization
            .authorize(CorrectionAuthorizationInput::in_transaction(
                &candidate,
                None,
                &transaction,
            ))
            .await?;
        let target = get_correction_target(&transaction, &candidate)
            .await?
            .ok_or(CorrectionError::NotFound)?;
        let current_authority_receipt = authorization
            .authorize(CorrectionAuthorizationInput::in_transaction(
                &candidate,
                Some(&target),
                &transaction,
            ))
            .await?;

        append_event(
            &transaction,
            schema_admission,
            local_candidate,
            event_context,
            &candidate,
        )
        .await?;
        let authority_receipt = existing_authority_receipt(
            &transaction,
            &self.claim_context,
            candidate.correction_event_id(),
        )
        .await?
        .unwrap_or(current_authority_receipt);
        let prepared = candidate.prepare(&target, authority_receipt)?;
        let authority_receipt = prepared
            .claim()
            .authority_receipt()
            .ok_or(CorrectionError::InvalidStoredState)?;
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

fn event_scope(context: &ClaimStoreContext) -> Result<SiteEventContext, CorrectionError> {
    SiteEventContext::new(
        context.tenant_id(),
        context.site_id(),
        context.actor_id(),
        context.purpose(),
    )
    .map_err(map_event_error)
}

// Bind the lookup to the signed axis before disclosing existence. Claims
// outside any additional signed scope dimensions also look absent.
async fn get_correction_target(
    tx: &Transaction<'_>,
    candidate: &CorrectionCandidate,
) -> Result<Option<engram_core::claim::Claim>, CorrectionError> {
    use crate::claims::{canonical_claim_from_row, CANONICAL_CLAIM_SELECT_COLUMNS};
    let sql = format!("SELECT {CANONICAL_CLAIM_SELECT_COLUMNS} FROM engram.claims
        WHERE claim_id=$1 AND subject_entity_id=$2 AND predicate='owned_by' AND claim_contract_version=1
        AND tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id()
        AND purpose_scope=ARRAY[$3::text]");
    let row = tx
        .query_opt(
            &sql,
            &[
                &Uuid::from_bytes(candidate.target_claim_id.into_bytes()),
                &Uuid::from_bytes(candidate.subject.into_bytes()),
                &candidate.context.purpose(),
            ],
        )
        .await
        .map_err(|_| CorrectionError::Database)?;
    let target = row.as_ref().map(canonical_claim_from_row).transpose()?;
    Ok(target.filter(|claim| super::scope_matches(&candidate.requested_scope, claim.scope())))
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
    let durable = durable_correction_event(result.disposition)?;
    if durable.event_id.as_bytes() != candidate.correction_event_id().as_bytes() {
        return Err(CorrectionError::InvalidStoredState);
    }
    Ok(())
}

fn durable_correction_event(
    disposition: EventAppendDisposition,
) -> Result<crate::events::DurableSiteEvent, CorrectionError> {
    match disposition {
        EventAppendDisposition::Accepted(value) | EventAppendDisposition::Duplicate(value) => {
            Ok(value)
        }
        EventAppendDisposition::Rejected(EventAppendReason::IdentityConflict) => {
            Err(CorrectionError::Conflict)
        }
        EventAppendDisposition::Rejected(_) | EventAppendDisposition::Quarantined(_) => {
            Err(CorrectionError::InvalidEvent)
        }
    }
}

async fn existing_authority_receipt(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    correction_event_id: engram_core::entity::EventId,
) -> Result<Option<AuthorityReceipt>, CorrectionError> {
    let row = transaction
        .query_opt(
            SELECT_ORIGINAL_AUTHORITY_SQL,
            &[
                &context.tenant_id(),
                &context.site_id(),
                &uuid(*correction_event_id.as_bytes()),
            ],
        )
        .await
        .map_err(|_| CorrectionError::Database)?;
    row.map(|row| {
        let authority_uuid = row
            .try_get::<_, Uuid>("authority_id")
            .map_err(|_| CorrectionError::InvalidStoredState)?;
        let authority_id = AuthorityId::from_bytes(*authority_uuid.as_bytes())
            .map_err(|_| CorrectionError::InvalidStoredState)?;
        let epoch = row
            .try_get::<_, String>("authority_epoch")
            .map_err(|_| CorrectionError::InvalidStoredState)?
            .parse::<u64>()
            .map_err(|_| CorrectionError::InvalidStoredState)?;
        Ok(AuthorityReceipt::new(
            authority_id,
            AuthorityEpoch::new(epoch),
        ))
    })
    .transpose()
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
        Some(row) if durable_operation_sha256(&row, authority_receipt)? == operation_sha256 => {
            Ok(CorrectionCanonicalStatus::Duplicate)
        }
        Some(_) | None => Err(CorrectionError::Conflict),
    }
}

fn durable_operation_sha256(
    row: &tokio_postgres::Row,
    authority_receipt: AuthorityReceipt,
) -> Result<[u8; 32], CorrectionError> {
    let exact_event_wire = row
        .try_get::<_, Vec<u8>>(0)
        .map_err(|_| CorrectionError::InvalidStoredState)?;
    let claim_fingerprint = stored_digest(row, 1)?;
    let correction_edge_fingerprint = stored_digest(row, 2)?;
    let evidence_fingerprint = row
        .try_get::<_, Option<Vec<u8>>>(3)
        .map_err(|_| CorrectionError::InvalidStoredState)?
        .map(|value| {
            value
                .try_into()
                .map_err(|_| CorrectionError::InvalidStoredState)
        })
        .transpose()?;
    Ok(operation_sha256_from_fields(
        &exact_event_wire,
        &claim_fingerprint,
        &correction_edge_fingerprint,
        evidence_fingerprint.as_ref(),
        authority_receipt,
    ))
}

fn stored_digest(row: &tokio_postgres::Row, index: usize) -> Result<[u8; 32], CorrectionError> {
    row.try_get::<_, Vec<u8>>(index)
        .map_err(|_| CorrectionError::InvalidStoredState)?
        .try_into()
        .map_err(|_| CorrectionError::InvalidStoredState)
}

fn operation_sha256(
    candidate: &CorrectionCandidate,
    prepared: &PreparedCorrection,
    authority_receipt: AuthorityReceipt,
) -> [u8; 32] {
    let evidence_fingerprint = prepared
        .evidence_relation()
        .map(|value| value.append_fingerprint().into_bytes());
    operation_sha256_from_fields(
        candidate.exact_event_wire(),
        prepared.claim().append_fingerprint().as_bytes(),
        prepared.relation().append_fingerprint().as_bytes(),
        evidence_fingerprint.as_ref(),
        authority_receipt,
    )
}

fn operation_sha256_from_fields(
    exact_event_wire: &[u8],
    claim_fingerprint: &[u8; 32],
    correction_edge_fingerprint: &[u8; 32],
    evidence_fingerprint: Option<&[u8; 32]>,
    authority_receipt: AuthorityReceipt,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(OPERATION_HASH_DOMAIN);
    hash_field(&mut hasher, exact_event_wire);
    hash_field(&mut hasher, claim_fingerprint);
    hash_field(&mut hasher, correction_edge_fingerprint);
    match evidence_fingerprint {
        Some(value) => {
            hasher.update([1]);
            hash_field(&mut hasher, value);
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
    use crate::events::{DurableSiteEvent, EventAppendDisposition, EventAppendReason};

    #[test]
    fn audit_contract_has_a_constrained_database_stamped_append_path() {
        let migration = include_str!("../../../../db/migrations/0016_memory_correction_audit.sql");
        for required in [
            "CREATE TABLE engram.memory_correction_audit",
            "event_content_sha256 bytea NOT NULL",
            "CREATE FUNCTION engram.append_memory_correction_audit(",
            "SECURITY INVOKER",
            "NEW.accepted_at := clock_timestamp()",
            "JOIN engram.event_admission_records AS correction_admission",
            "edge_kind = 'CORRECTS'",
            "correcting_claim.source_event_id = NEW.correction_event_id",
            "correcting_claim.authority_id = NEW.authority_id",
            "correction_event.content_hash = NEW.event_content_sha256",
            "correction_event.event_type = 'engram.memory.correction.recorded'",
            "correction_event.schema_version = 'draft-0001'",
            "'type.googleapis.com/engram.v1.CorrectMemoryRequest'",
            "substring(correction_admission.schema_receipt FROM 98 FOR 32)",
            "'03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416'",
            "substring(correction_admission.schema_receipt FROM 130 FOR 32)",
            "'e1abf391a8293add55b94ed3c1f78bd13c1a91b1335bcf25a871180cff4ef7c3'",
            "correction_event.trace_id IS NOT DISTINCT FROM NEW.trace_id",
            "correcting_claim.predicate = target_claim.predicate",
            "correcting_claim.subject_entity_id = target_claim.subject_entity_id",
            "correcting_claim.object_entity_id <> target_claim.object_entity_id",
            "correcting_claim.visibility_groups = target_claim.visibility_groups",
            "correcting_claim.privacy_class = target_claim.privacy_class",
            "ENABLE ROW LEVEL SECURITY",
            "FORCE ROW LEVEL SECURITY",
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            "BEFORE UPDATE OR DELETE OR TRUNCATE",
            "GRANT EXECUTE ON FUNCTION engram.append_memory_correction_audit(",
        ] {
            assert!(migration.contains(required), "missing {required}");
        }
        assert!(!migration.contains("GRANT SELECT, INSERT ON engram.memory_correction_audit"));
        assert!(!migration.contains("rationale_sha256 bytea"));
        assert!(!migration.contains("operation_sha256 bytea"));
    }

    #[test]
    fn event_identity_conflict_is_a_correction_conflict() {
        assert!(matches!(
            super::durable_correction_event(EventAppendDisposition::Rejected(
                EventAppendReason::IdentityConflict,
            )),
            Err(super::CorrectionError::Conflict)
        ));
        assert!(matches!(
            super::durable_correction_event(EventAppendDisposition::Rejected(
                EventAppendReason::IntegrityOrSourceRejected,
            )),
            Err(super::CorrectionError::InvalidEvent)
        ));
        let durable = DurableSiteEvent {
            event_id: uuid::Uuid::from_bytes([0; 16]),
            robot_id: None,
            robot_boot_id: None,
            source_sequence: None,
        };
        assert_eq!(
            super::durable_correction_event(EventAppendDisposition::Duplicate(durable)).unwrap(),
            durable
        );
    }

    #[test]
    fn exact_retry_loads_original_authority_after_event_serialization() {
        let source = include_str!("postgres.rs");
        let operation = source
            .split("pub async fn correct")
            .nth(1)
            .and_then(|rest| rest.split("impl Debug for CorrectionStore").next())
            .expect("correction operation source");
        let discovery = operation
            .find("CorrectionAuthorizationInput::in_transaction")
            .unwrap();
        let target_read = operation.find("get_correction_target").unwrap();
        let target_authority = operation.find("Some(&target)").unwrap();
        let event_append = operation.find("append_event(").unwrap();
        let original_authority = operation.find("existing_authority_receipt(").unwrap();
        let prepare = operation.find("candidate.prepare(").unwrap();

        assert!(discovery < target_read);
        assert!(target_read < target_authority);
        assert!(target_authority < event_append);
        assert!(event_append < original_authority);
        assert!(original_authority < prepare);
    }
}
