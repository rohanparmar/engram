//! `PostgreSQL` adapter for the transport-neutral Event append module.

use engram_core::event::EventSchemaRegistration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::append::{
    AppendAdmissionScope, AppendError, AppendEventResult, AppendFuture, AppendReason, AppendReply,
    AppendStatus, EventBatchSink, TrustedEventScope,
};
use crate::events::{
    EventAppendDisposition, EventAppendReason, SiteEventContext, SiteEventLedger,
    SiteEventLedgerError,
};

/// Real `PostgreSQL` batch sink, constructed from transport's trusted Scope.
#[derive(Clone)]
pub struct SiteEventBatchSink<'registry> {
    ledger: Arc<Mutex<SiteEventLedger<'registry>>>,
    scope: TrustedEventScope,
}

impl<'registry> SiteEventBatchSink<'registry> {
    /// Opens the explicit local-development candidate against a loopback database.
    ///
    /// # Errors
    ///
    /// Returns an error when Scope, schema, policy, or local database setup fails.
    pub async fn open_local_candidate(
        database_url: &str,
        scope: TrustedEventScope,
        registrations: &'registry [EventSchemaRegistration<'registry>],
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, AppendError> {
        let context = SiteEventContext::new(
            scope.tenant_id(),
            scope.site_id(),
            scope.principal_id(),
            scope.purpose(),
        )
        .map_err(|_| AppendError::InvalidTrustedScope)?;
        let ledger =
            SiteEventLedger::open_local_candidate(database_url, context, registrations, policy)
                .await
                .map_err(open_error)?;
        Ok(Self {
            ledger: Arc::new(Mutex::new(ledger)),
            scope,
        })
    }

    /// Checks the same connection, RLS scope and source policy used by append.
    /// # Errors
    /// Returns a redacted failure if the sink cannot read its live prerequisites.
    pub async fn check_ready(&self) -> Result<(), AppendError> {
        let mut ledger = self.ledger.lock().await;
        let SiteEventLedger {
            client,
            context,
            local_candidate,
            ..
        } = &mut *ledger;
        let candidate = local_candidate
            .as_ref()
            .ok_or(AppendError::SinkUnavailable)?;
        let tx = client
            .transaction()
            .await
            .map_err(|_| AppendError::SinkUnavailable)?;
        crate::events::scope_transaction(&tx, context)
            .await
            .map_err(open_error)?;
        crate::events::require_current_local_candidate(&tx, context, candidate)
            .await
            .map_err(open_error)?;
        tx.batch_execute("SELECT event_id FROM engram.events LIMIT 0; SELECT event_id FROM engram.event_admission_records LIMIT 0; SELECT event_id FROM engram.event_projection_outbox LIMIT 0")
            .await.map_err(|_| AppendError::SinkUnavailable)?;
        tx.commit().await.map_err(|_| AppendError::SinkUnavailable)
    }

    async fn append_batch(
        &self,
        scope: &TrustedEventScope,
        robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> Result<AppendReply, AppendError> {
        if scope != &self.scope {
            return Err(AppendError::ContextMismatch);
        }

        let result_count = event_wires.len();
        let refs = event_wires.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let mut ledger = self.ledger.lock().await;
        let receipt = match ledger
            .append_local_candidate_robot_batch(&refs, scope.robot_id(), robot_boot_id)
            .await
        {
            Ok(receipt) => receipt,
            Err(SiteEventLedgerError::Database) => {
                return Ok(AppendReply {
                    results: (0..result_count)
                        .map(|_| {
                            append_result(
                                None,
                                AppendStatus::RetryableError,
                                Some(AppendReason::StorageUnavailable),
                            )
                        })
                        .collect(),
                    highest_durable_source_sequence: None,
                    update_hints: Vec::new(),
                    server_time: None,
                });
            }
            Err(_) => return Err(AppendError::SinkUnavailable),
        };
        if receipt.results.len() != result_count {
            return Err(AppendError::SinkUnavailable);
        }
        let highest_durable_source_sequence = receipt
            .results
            .iter()
            .filter_map(durable_source_sequence)
            .max();
        let results = receipt.results.into_iter().map(site_result).collect();
        Ok(AppendReply {
            results,
            highest_durable_source_sequence,
            update_hints: Vec::new(),
            server_time: None,
        })
    }
}

impl EventBatchSink for SiteEventBatchSink<'_> {
    fn append<'a>(
        &'a self,
        scope: &'a TrustedEventScope,
        robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        Box::pin(self.append_batch(scope, robot_boot_id, event_wires))
    }
}

fn site_result(result: crate::events::EventAppendResult) -> AppendEventResult {
    let (status, reason) = match result.disposition {
        EventAppendDisposition::Accepted(_) => (AppendStatus::Accepted, None),
        EventAppendDisposition::Duplicate(_) => (AppendStatus::Duplicate, None),
        EventAppendDisposition::Rejected(reason) => {
            (AppendStatus::Rejected, Some(site_reason(reason)))
        }
        EventAppendDisposition::Quarantined(reason) => {
            (AppendStatus::Quarantined, Some(site_reason(reason)))
        }
    };
    append_result(result.event_id, status, reason)
}

const fn durable_source_sequence(result: &crate::events::EventAppendResult) -> Option<u64> {
    match result.disposition {
        EventAppendDisposition::Accepted(event) | EventAppendDisposition::Duplicate(event) => {
            event.source_sequence
        }
        EventAppendDisposition::Rejected(_) | EventAppendDisposition::Quarantined(_) => None,
    }
}

const fn site_reason(reason: EventAppendReason) -> AppendReason {
    match reason {
        EventAppendReason::InvalidEnvelope => AppendReason::InvalidEnvelope,
        EventAppendReason::UnknownSchema => AppendReason::UnknownSchema,
        EventAppendReason::IntegrityOrSourceRejected => AppendReason::IntegrityOrSourceRejected,
        EventAppendReason::ScopeMismatch => AppendReason::ScopeMismatch,
        EventAppendReason::StalePolicyMatch => AppendReason::StalePolicyMatch,
        EventAppendReason::IdentityConflict => AppendReason::IdentityConflict,
    }
}

const fn append_result(
    event_id: Option<Uuid>,
    status: AppendStatus,
    reason: Option<AppendReason>,
) -> AppendEventResult {
    AppendEventResult {
        event_id,
        status,
        reason,
        admission_scope: AppendAdmissionScope::LocalDevelopmentOnly,
    }
}

const fn open_error(error: SiteEventLedgerError) -> AppendError {
    match error {
        SiteEventLedgerError::InvalidContext => AppendError::InvalidTrustedScope,
        SiteEventLedgerError::InvalidSchemaRegistry => AppendError::InvalidSchemaRegistry,
        SiteEventLedgerError::LocalDatabaseRequired
        | SiteEventLedgerError::PolicyAuthorityUnavailable
        | SiteEventLedgerError::Database
        | SiteEventLedgerError::InvalidStoredState => AppendError::SinkUnavailable,
    }
}
