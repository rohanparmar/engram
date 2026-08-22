//! Atomic `PostgreSQL` append for one immutable model proposal run.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use engram_core::entity::ClaimId;
use engram_core::event::EventSchemaRegistration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use super::{
    ProposalDomainPolicy, ProposalIngestContext, ProposalRunCandidate, ProposalRunDisposition,
};
use crate::claims::postgres::ClaimStore;
use crate::claims::{
    scope_claim_transaction, ClaimAppendStatus, ClaimStoreContext, ClaimStoreError,
    LineageAppendStatus,
};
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
    domain_policy: ProposalDomainPolicy,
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
        domain_policy: ProposalDomainPolicy,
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
            domain_policy,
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
        let durable_candidate = ProposalRunCandidate::decode(
            candidate.exact_event_wire().to_vec(),
            self.context.clone(),
            &self.domain_policy,
        )
        .map_err(|_| ProposalStoreError::InvalidRequest)?;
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
        require_model_actor(&transaction, &durable_candidate).await?;
        require_evidence_privacy(&transaction, &durable_candidate).await?;
        let event_result = append_local_candidate_event_in_transaction(
            &transaction,
            &self.event_ledger.schema_admission,
            &self.local_candidate,
            &self.event_ledger.context,
            durable_candidate.exact_event_wire(),
        )
        .await
        .map_err(map_event_error)?;
        let event_status =
            durable_event_status(event_result.disposition, durable_candidate.event_id())?;
        let mut accepted = event_status == ProposalAppendStatus::Accepted;
        for claim in durable_candidate.claims() {
            let receipt =
                ClaimStore::append_claim_in_transaction(&transaction, &self.claim_context, claim)
                    .await
                    .map_err(map_claim_error)?;
            accepted |= receipt.status() == ClaimAppendStatus::Accepted;
        }
        for relation in durable_candidate.evidence_relations() {
            let receipt = crate::claims::append_claim_evidence_relation_in_transaction(
                &transaction,
                &self.claim_context,
                relation,
            )
            .await
            .map_err(map_claim_error)?;
            accepted |= receipt.status() == LineageAppendStatus::Accepted;
        }
        transaction
            .commit()
            .await
            .map_err(|_| ProposalStoreError::Database)?;
        Ok(ProposalAppendReceipt {
            status: if accepted {
                ProposalAppendStatus::Accepted
            } else {
                ProposalAppendStatus::Duplicate
            },
            disposition: durable_candidate.disposition(),
            claim_ids: durable_candidate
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

async fn require_model_actor(
    transaction: &tokio_postgres::Transaction<'_>,
    candidate: &ProposalRunCandidate,
) -> Result<(), ProposalStoreError> {
    let actor_id = Uuid::from_bytes(candidate.context.actor_id().into_bytes());
    let exists = transaction
        .query_opt(
            "SELECT 1
             FROM engram.actors
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND actor_id = $1
               AND actor_type = 'MODEL'",
            &[&actor_id],
        )
        .await
        .map_err(|_| ProposalStoreError::Database)?
        .is_some();
    if !exists {
        return Err(ProposalStoreError::InvalidRequest);
    }
    Ok(())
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
    let reference_ordinal = i32::from(
        candidate
            .context
            .request_contract
            .evidence_reference_ordinal,
    );
    let row = transaction
        .query_opt(
            "SELECT event.privacy_class::text, object.privacy_class::text
             FROM engram.events AS event
             JOIN engram.event_mcap_evidence_references AS reference
               ON reference.tenant_id = event.tenant_id
              AND reference.site_id = event.site_id
              AND reference.event_id = event.event_id
              AND reference.reference_ordinal = $2
             JOIN engram.evidence_objects AS object
               ON object.tenant_id = reference.tenant_id
              AND object.site_id = reference.site_id
              AND object.evidence_id = reference.evidence_id
             WHERE event.tenant_id = engram.current_tenant_id()
               AND event.site_id = engram.current_site_id()
               AND event.event_id = $1",
            &[&evidence_event_id, &reference_ordinal],
        )
        .await
        .map_err(|_| ProposalStoreError::Database)?
        .ok_or(ProposalStoreError::NotFound)?;
    let event_privacy = row
        .try_get::<_, String>(0)
        .map_err(|_| ProposalStoreError::InvalidStoredState)?;
    let object_privacy = row
        .try_get::<_, String>(1)
        .map_err(|_| ProposalStoreError::InvalidStoredState)?;
    if event_privacy != candidate.context.privacy().as_str()
        || object_privacy != candidate.context.privacy().as_str()
    {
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
