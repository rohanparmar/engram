//! Atomic `PostgreSQL` append for one immutable model proposal run.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use engram_core::entity::ClaimId;
use engram_core::event::EventSchemaRegistration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use super::{ProposalIngestContext, ProposalRunCandidate, ProposalRunDisposition};
use crate::claims::postgres::ClaimStore;
use crate::claims::{scope_claim_transaction, ClaimStoreContext, ClaimStoreError};
use crate::events::{
    append_local_candidate_event_in_transaction, EventAppendDisposition, EventAppendReason,
    SiteEventContext, SiteEventLedger, SiteEventLedgerError,
};

/// Whether the exact atomic proposal operation created state or replayed it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalAppendStatus {
    Accepted,
    Duplicate,
}

/// Stable receipt for one committed model run and its optional Claims.
pub struct ProposalAppendReceipt {
    status: ProposalAppendStatus,
    disposition: ProposalRunDisposition,
    claim_ids: Vec<ClaimId>,
}

impl ProposalAppendReceipt {
    #[must_use]
    pub const fn status(&self) -> ProposalAppendStatus {
        self.status
    }

    #[must_use]
    pub const fn disposition(&self) -> ProposalRunDisposition {
        self.disposition
    }

    #[must_use]
    pub fn claim_ids(&self) -> &[ClaimId] {
        &self.claim_ids
    }
}

impl Debug for ProposalAppendReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProposalAppendReceipt")
            .field("status", &self.status)
            .field("disposition", &self.disposition)
            .field("claim_count", &self.claim_ids.len())
            .finish()
    }
}

/// Stable, value-free failure at the durable proposal boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalStoreError {
    InvalidContext,
    LocalDatabaseRequired,
    InvalidRequest,
    InvalidEvent,
    NotFound,
    Conflict,
    Database,
    InvalidStoredState,
}

impl Display for ProposalStoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidContext => "proposal store context is invalid",
            Self::LocalDatabaseRequired => {
                "the no-TLS proposal store candidate requires a local database"
            }
            Self::InvalidRequest => "proposal ingestion request is invalid",
            Self::InvalidEvent => "model proposal Event is invalid",
            Self::NotFound => "proposal ingestion prerequisite was not found",
            Self::Conflict => "proposal ingestion conflicts with durable state",
            Self::Database => "proposal persistence failed",
            Self::InvalidStoredState => "proposal durable state is invalid",
        })
    }
}

impl Error for ProposalStoreError {}

/// Concrete adapter hiding one Event + Claim + Evidence transaction.
pub struct ProposalStore<'registry> {
    event_ledger: SiteEventLedger<'registry>,
    context: ProposalIngestContext,
    claim_context: ClaimStoreContext,
    local_candidate: SourceAdmissionPolicySnapshot,
}

impl<'registry> ProposalStore<'registry> {
    /// Opens the explicitly local candidate with one immutable source-policy snapshot.
    ///
    /// # Errors
    ///
    /// Returns a stable context, endpoint, registry, policy, or database failure.
    pub async fn open_local_candidate(
        database_url: &str,
        context: ProposalIngestContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        local_candidate: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, ProposalStoreError> {
        let claim_context = claim_context(&context)?;
        let event_context = SiteEventContext::new(
            claim_context.tenant_id(),
            claim_context.site_id(),
            claim_context.actor_id(),
            claim_context.purpose(),
        )
        .map_err(map_event_error)?;
        let candidate_copy = SourceAdmissionPolicySnapshot::compile(
            local_candidate.exact_bytes().to_vec().into_boxed_slice(),
        )
        .map_err(|_| ProposalStoreError::InvalidRequest)?;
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
            context,
            claim_context,
            local_candidate: candidate_copy,
        })
    }

    /// Atomically appends the model-run Event and, only for an in-domain run,
    /// its `PROPOSED` Claims and exact Evidence relations.
    ///
    /// # Errors
    ///
    /// Rolls back the entire operation on invalid admission, missing Evidence,
    /// Scope/privacy mismatch, identity conflict, or database failure.
    pub async fn ingest(
        &mut self,
        candidate: &ProposalRunCandidate,
    ) -> Result<ProposalAppendReceipt, ProposalStoreError> {
        if candidate.context() != &self.context {
            return Err(ProposalStoreError::InvalidRequest);
        }
        let transaction = self
            .event_ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| ProposalStoreError::Database)?;
        scope_claim_transaction(&transaction, &self.claim_context)
            .await
            .map_err(map_claim_error)?;
        require_evidence_privacy(&transaction, candidate).await?;
        let event_result = append_local_candidate_event_in_transaction(
            &transaction,
            &self.event_ledger.schema_admission,
            &self.local_candidate,
            &self.event_ledger.context,
            candidate.exact_event_wire(),
        )
        .await
        .map_err(map_event_error)?;
        let status = durable_event_status(event_result.disposition, candidate.event_id())?;
        for claim in candidate.claims() {
            ClaimStore::append_claim_in_transaction(&transaction, &self.claim_context, claim)
                .await
                .map_err(map_claim_error)?;
        }
        for relation in candidate.evidence_relations() {
            crate::claims::append_claim_evidence_relation_in_transaction(
                &transaction,
                &self.claim_context,
                relation,
            )
            .await
            .map_err(map_claim_error)?;
        }
        transaction
            .commit()
            .await
            .map_err(|_| ProposalStoreError::Database)?;
        Ok(ProposalAppendReceipt {
            status,
            disposition: candidate.disposition(),
            claim_ids: candidate
                .claims()
                .iter()
                .map(engram_core::claim::NewClaim::claim_id)
                .collect(),
        })
    }
}

impl Debug for ProposalStore<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ProposalStore([REDACTED])")
    }
}

fn claim_context(context: &ProposalIngestContext) -> Result<ClaimStoreContext, ProposalStoreError> {
    ClaimStoreContext::new(
        Uuid::from_bytes(context.tenant_id().into_bytes()),
        Uuid::from_bytes(context.site_id().into_bytes()),
        Uuid::from_bytes(context.actor_id().into_bytes()),
        context.purpose().as_str(),
    )
    .map_err(map_claim_error)
}

async fn require_evidence_privacy(
    transaction: &tokio_postgres::Transaction<'_>,
    candidate: &ProposalRunCandidate,
) -> Result<(), ProposalStoreError> {
    let evidence_event_id = Uuid::from_bytes(
        candidate
            .context
            .request_contract
            .source_event_id
            .into_bytes(),
    );
    let row = transaction
        .query_opt(
            "SELECT privacy_class::text
             FROM engram.events
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND event_id = $1",
            &[&evidence_event_id],
        )
        .await
        .map_err(|_| ProposalStoreError::Database)?
        .ok_or(ProposalStoreError::NotFound)?;
    let stored = row
        .try_get::<_, String>(0)
        .map_err(|_| ProposalStoreError::InvalidStoredState)?;
    if stored != candidate.context.privacy().as_str() {
        return Err(ProposalStoreError::InvalidRequest);
    }
    Ok(())
}

fn durable_event_status(
    disposition: EventAppendDisposition,
    expected_event_id: engram_core::entity::EventId,
) -> Result<ProposalAppendStatus, ProposalStoreError> {
    match disposition {
        EventAppendDisposition::Accepted(event)
            if event.event_id.as_bytes() == expected_event_id.as_bytes() =>
        {
            Ok(ProposalAppendStatus::Accepted)
        }
        EventAppendDisposition::Duplicate(event)
            if event.event_id.as_bytes() == expected_event_id.as_bytes() =>
        {
            Ok(ProposalAppendStatus::Duplicate)
        }
        EventAppendDisposition::Rejected(EventAppendReason::IdentityConflict) => {
            Err(ProposalStoreError::Conflict)
        }
        EventAppendDisposition::Accepted(_)
        | EventAppendDisposition::Duplicate(_)
        | EventAppendDisposition::Rejected(_)
        | EventAppendDisposition::Quarantined(_) => Err(ProposalStoreError::InvalidEvent),
    }
}

fn map_claim_error(error: ClaimStoreError) -> ProposalStoreError {
    match error {
        ClaimStoreError::InvalidContext => ProposalStoreError::InvalidContext,
        ClaimStoreError::LocalDatabaseRequired => ProposalStoreError::LocalDatabaseRequired,
        ClaimStoreError::InvalidRequest => ProposalStoreError::InvalidRequest,
        ClaimStoreError::NotFound => ProposalStoreError::NotFound,
        ClaimStoreError::Conflict => ProposalStoreError::Conflict,
        ClaimStoreError::Database => ProposalStoreError::Database,
        ClaimStoreError::InvalidStoredState => ProposalStoreError::InvalidStoredState,
    }
}

fn map_event_error(error: SiteEventLedgerError) -> ProposalStoreError {
    match error {
        SiteEventLedgerError::InvalidContext => ProposalStoreError::InvalidContext,
        SiteEventLedgerError::InvalidSchemaRegistry
        | SiteEventLedgerError::PolicyAuthorityUnavailable => ProposalStoreError::InvalidEvent,
        SiteEventLedgerError::LocalDatabaseRequired => ProposalStoreError::LocalDatabaseRequired,
        SiteEventLedgerError::Database => ProposalStoreError::Database,
        SiteEventLedgerError::InvalidStoredState => ProposalStoreError::InvalidStoredState,
    }
}
