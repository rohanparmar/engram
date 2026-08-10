//! `PostgreSQL` adapter for the transport-neutral Event append module.

use engram_core::event::{EventSchemaRegistration, EventValidationError, SchemaAdmission};
use engram_core::proto::EventEnvelope;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message;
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
pub struct SiteEventBatchSink<'registry> {
    ledger: Mutex<SiteEventLedger<'registry>>,
    scope: TrustedEventScope,
    admission: SchemaAdmission<'registry>,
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
        let admission =
            SchemaAdmission::new(registrations).map_err(|_| AppendError::InvalidSchemaRegistry)?;
        let ledger =
            SiteEventLedger::open_local_candidate(database_url, context, registrations, policy)
                .await
                .map_err(open_error)?;
        Ok(Self {
            ledger: Mutex::new(ledger),
            scope,
            admission,
        })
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

        let mut retained = Vec::with_capacity(event_wires.len());
        let mut positions = Vec::with_capacity(event_wires.len());
        let mut results = vec![None; event_wires.len()];
        for (position, wire) in event_wires.into_iter().enumerate() {
            if self.wire_scope_mismatch(&wire, robot_boot_id) {
                results[position] = Some(append_result(
                    decoded_event_id(&wire),
                    AppendStatus::Rejected,
                    Some(AppendReason::ScopeMismatch),
                ));
            } else {
                positions.push(position);
                retained.push(wire);
            }
        }

        if !retained.is_empty() {
            let refs = retained.iter().map(Vec::as_slice).collect::<Vec<_>>();
            let mut ledger = self.ledger.lock().await;
            match ledger.append_local_candidate_batch(&refs).await {
                Ok(receipt) => {
                    if receipt.results.len() != positions.len() {
                        return Err(AppendError::SinkUnavailable);
                    }
                    for (position, result) in positions.into_iter().zip(receipt.results) {
                        results[position] = Some(site_result(result));
                    }
                }
                Err(SiteEventLedgerError::Database) => {
                    for position in positions {
                        results[position] = Some(append_result(
                            None,
                            AppendStatus::RetryableError,
                            Some(AppendReason::StorageUnavailable),
                        ));
                    }
                }
                Err(_) => return Err(AppendError::SinkUnavailable),
            }
        }

        let results = results
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or(AppendError::SinkUnavailable)?;
        Ok(AppendReply {
            results,
            // SiteEventLedger does not yet expose a contiguous per-boot checkpoint.
            highest_durable_source_sequence: None,
            update_hints: Vec::new(),
            server_time: None,
        })
    }

    fn wire_scope_mismatch(&self, wire: &[u8], robot_boot_id: Uuid) -> bool {
        let event = match self.admission.decode(wire) {
            Ok(validated) => validated.event().clone(),
            Err(EventValidationError::UnregisteredSchema(_)) => match EventEnvelope::decode(wire) {
                Ok(event) => event,
                Err(_) => return false,
            },
            Err(_) => return false,
        };
        event.tenant_id.as_slice() != self.scope.tenant_id().as_bytes()
            || event.site_id.as_slice() != self.scope.site_id().as_bytes()
            || event.robot_id.as_slice() != self.scope.robot_id().as_bytes()
            || event.robot_boot_id.as_slice() != robot_boot_id.as_bytes()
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

fn decoded_event_id(wire: &[u8]) -> Option<Uuid> {
    EventEnvelope::decode(wire)
        .ok()
        .and_then(|event| Uuid::from_slice(&event.event_id).ok())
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
