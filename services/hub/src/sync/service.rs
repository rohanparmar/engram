//! Local-only composition of the raw sync transport, state, and durable store.

use engram_core::event::EventSchemaRegistration;
use engram_core::proto::{
    sync_message, EngramErrorCode, ErrorDetail, EventAppendReasonCode, EventAppendStatus,
    HubDurabilityAuthority, HubDurabilityReceipt, SyncError, SyncEventAck, SyncEventResult,
    SyncGoodbye, SyncHelloAck, SyncMessage,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_version::BuildInfo;
use prost::Message;
use tonic::Status;
use uuid::Uuid;

use crate::events::EventAppendReason;
use crate::grpc::sync::{
    ExactSyncMessage, RawSyncHandler, RawSyncHandlerFuture, RawSyncOutcome, RawSyncStreamContext,
    RawSyncStreamHandler,
};
use crate::sync::postgres::{
    LocalEventStatus, LocalSyncScope, PostgresSyncError, PostgresSyncStore, StoredEventBatch,
    StoredEventResult, ValidatedEventBatch,
};
use crate::sync::state::{
    operation_digest, BodyKind, Direction, HubSyncState, RawSyncMessage, SessionLease, StreamPhase,
    SyncStateError,
};

const LOCAL_AUTHORITY: &str = "local-development-only";
const MAXIMUM_EVENT_BATCH_SIZE: u32 = 64;

/// Factory for isolated local-development sync streams.
#[derive(Clone)]
pub struct LocalSyncHandler {
    database_url: String,
    scope: LocalSyncScope,
    registry: &'static [EventSchemaRegistration<'static>],
    policy_bytes: &'static [u8],
    supported_versions: Vec<String>,
    compatible_major: u64,
}

impl LocalSyncHandler {
    /// Binds the handler to one explicit trusted local Scope.
    #[must_use]
    pub fn new(
        database_url: impl Into<String>,
        scope: LocalSyncScope,
        registry: &'static [EventSchemaRegistration<'static>],
        policy_bytes: &'static [u8],
    ) -> Self {
        let build = BuildInfo::current();
        Self {
            database_url: database_url.into(),
            scope,
            registry,
            policy_bytes,
            supported_versions: build
                .emp_supported_versions
                .into_iter()
                .map(str::to_owned)
                .collect(),
            compatible_major: build.emp_compatible_major,
        }
    }
}

impl RawSyncHandler for LocalSyncHandler {
    type StreamHandler = LocalSyncStream;

    fn open_stream(&self, _context: RawSyncStreamContext) -> Self::StreamHandler {
        LocalSyncStream {
            state: HubSyncState::new(
                self.scope.trusted().clone(),
                self.supported_versions.clone(),
                self.compatible_major,
            ),
            database_url: self.database_url.clone(),
            scope: self.scope.clone(),
            registry: self.registry,
            policy_bytes: self.policy_bytes,
            store: None,
            lease: None,
            terminal: false,
        }
    }
}

/// One stream's isolated state and database connection.
pub struct LocalSyncStream {
    state: HubSyncState,
    database_url: String,
    scope: LocalSyncScope,
    registry: &'static [EventSchemaRegistration<'static>],
    policy_bytes: &'static [u8],
    store: Option<PostgresSyncStore<'static>>,
    lease: Option<SessionLease>,
    terminal: bool,
}

impl RawSyncStreamHandler for LocalSyncStream {
    fn handle(&mut self, exact: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        Box::pin(async move {
            let response = self.handle_exact(exact).await?;
            if self.terminal {
                Ok(RawSyncOutcome::Close(response))
            } else {
                Ok(RawSyncOutcome::Continue(response))
            }
        })
    }
}

impl LocalSyncStream {
    async fn handle_exact(
        &mut self,
        exact: ExactSyncMessage,
    ) -> Result<Option<SyncMessage>, Status> {
        if self.terminal {
            return Err(Status::failed_precondition("sync stream is terminal"));
        }
        let request = exact.message().clone();
        let raw =
            match RawSyncMessage::parse_exact(exact.exact_message_wire(), Direction::EdgeToHub) {
                Ok(raw) => raw,
                Err(error) => return Ok(Some(self.state_error(&request, error))),
            };
        match raw.body_kind() {
            BodyKind::Hello => self.handle_hello(&request, &raw).await.map(Some),
            BodyKind::EventBatch => self.handle_event_batch(&request, &raw).await.map(Some),
            BodyKind::Heartbeat => self.handle_heartbeat(&request, &raw).await,
            BodyKind::Goodbye => self.handle_goodbye(&request, &raw).await.map(Some),
            BodyKind::Error => self.handle_edge_error(&request, &raw).await,
            _ => self.handle_unsupported(&request, &raw).await.map(Some),
        }
    }

    async fn handle_hello(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        let hello = match self.state.validate_hello(raw) {
            Ok(hello) => hello,
            Err(error) => return Ok(self.state_error(request, error)),
        };
        let Ok(policy) = SourceAdmissionPolicySnapshot::compile(self.policy_bytes.into()) else {
            return Ok(self.postgres_error(request, PostgresSyncError::EventAdmission));
        };
        let mut store = match PostgresSyncStore::open_local_candidate(
            &self.database_url,
            self.scope.clone(),
            self.registry,
            policy,
        )
        .await
        {
            Ok(store) => store,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        let durable = match store.begin_validated_session(Uuid::now_v7(), &hello).await {
            Ok(durable) => durable,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        let negotiated = match self.state.activate(hello, durable.lease) {
            Ok(negotiated) => negotiated,
            Err(error) => return Ok(self.state_error(request, error)),
        };
        self.lease = Some(durable.lease);
        self.store = Some(store);
        let body = SyncHelloAck {
            maximum_event_batch_size: MAXIMUM_EVENT_BATCH_SIZE,
            maximum_evidence_batch_bytes: 0,
            selected_version: Some(engram_core::proto::ProtocolVersion {
                canonical_semver: negotiated.selected_version,
            }),
            resume_cursor: Some(durable.cursor.to_proto(self.scope.trusted())),
            session: Some(negotiated.session),
            ..SyncHelloAck::default()
        };
        Ok(reply(
            request,
            durable.lease,
            BodyKind::HelloAck,
            body,
            sync_message::Body::HelloAck,
        ))
    }

    async fn handle_event_batch(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        if let Err(error) = validate_event_cursor(raw, &self.scope) {
            return Ok(self.postgres_error(request, error));
        }
        let batch = match ValidatedEventBatch::from_raw(raw) {
            Ok(batch) => batch,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        let Some(store) = self.store.as_mut() else {
            return Ok(self.state_error(request, SyncStateError::UnexpectedMessage));
        };
        let authoritative = match store.authoritative_lease().await {
            Ok(lease) => lease,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(self.state_error(request, error));
        }
        let Some(lease) = self.lease else {
            return Ok(self.state_error(request, SyncStateError::AuthorityStale));
        };
        let stored = match store.append_event_batch(lease, batch).await {
            Ok(stored) => stored,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        match event_ack(request, lease, &self.scope, stored) {
            Ok(reply) => Ok(reply),
            Err(error) => Ok(self.postgres_error(request, error)),
        }
    }

    async fn handle_heartbeat(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Option<SyncMessage>, Status> {
        let Some(store) = self.store.as_mut() else {
            return Ok(Some(
                self.state_error(request, SyncStateError::UnexpectedMessage),
            ));
        };
        let authoritative = match store.authoritative_lease().await {
            Ok(lease) => lease,
            Err(error) => return Ok(Some(self.postgres_error(request, error))),
        };
        match self.state.accept(raw, &authoritative) {
            Ok(_) => Ok(None),
            Err(error) => Ok(Some(self.state_error(request, error))),
        }
    }

    async fn handle_unsupported(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(reply),
        };
        match self.state.accept(raw, &authoritative) {
            Ok(_) => Ok(self.state_error(request, SyncStateError::UnsupportedEffect)),
            Err(error) => Ok(self.state_error(request, error)),
        }
    }

    async fn handle_goodbye(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(reply),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(self.state_error(request, error));
        }
        let Some(lease) = self.lease else {
            return Ok(self.state_error(request, SyncStateError::AuthorityStale));
        };
        if let Err(error) = self.state.close_gracefully() {
            return Ok(self.state_error(request, error));
        }
        self.terminal = true;
        let body = SyncGoodbye {
            safe_reason: "local sync stream closed".to_owned(),
            clean_shutdown: true,
        };
        Ok(reply(
            request,
            lease,
            BodyKind::Goodbye,
            body,
            sync_message::Body::Goodbye,
        ))
    }

    async fn handle_edge_error(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Option<SyncMessage>, Status> {
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(Some(reply)),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(Some(self.state_error(request, error)));
        }
        self.terminal = stream_phase_closes_transport(self.state.phase());
        Ok(None)
    }

    async fn authoritative_lease(
        &mut self,
        request: &SyncMessage,
    ) -> Result<SessionLease, SyncMessage> {
        let Some(store) = self.store.as_mut() else {
            return Err(self.state_error(request, SyncStateError::UnexpectedMessage));
        };
        store
            .authoritative_lease()
            .await
            .map_err(|error| self.postgres_error(request, error))
    }

    fn state_error(&mut self, request: &SyncMessage, error: SyncStateError) -> SyncMessage {
        let terminal = !matches!(error, SyncStateError::UnsupportedEffect);
        if terminal {
            self.terminal = true;
        }
        error_reply(
            request,
            self.lease,
            error.engram_error_code(),
            error.to_string(),
            false,
            terminal,
        )
    }

    fn postgres_error(&mut self, request: &SyncMessage, error: PostgresSyncError) -> SyncMessage {
        let (code, retryable, terminal) = match error {
            PostgresSyncError::InvalidScope => (EngramErrorCode::ScopeDenied, false, true),
            PostgresSyncError::InvalidProtocolVersion
            | PostgresSyncError::InvalidSession
            | PostgresSyncError::InvalidCursor
            | PostgresSyncError::InvalidBatch => (EngramErrorCode::InvalidArgument, false, true),
            PostgresSyncError::SessionNotCurrent | PostgresSyncError::SessionSuperseded => {
                (EngramErrorCode::AuthorityStale, false, true)
            }
            PostgresSyncError::IdempotencyConflict => (EngramErrorCode::HashMismatch, false, true),
            PostgresSyncError::EventAdmission => (EngramErrorCode::PolicyDenied, false, true),
            PostgresSyncError::Database => (EngramErrorCode::Retryable, true, false),
            PostgresSyncError::InvalidStoredState => (EngramErrorCode::Internal, false, true),
        };
        if terminal {
            self.terminal = true;
        }
        error_reply(
            request,
            self.lease,
            code,
            error.to_string(),
            retryable,
            terminal,
        )
    }
}

const fn stream_phase_closes_transport(phase: StreamPhase) -> bool {
    matches!(phase, StreamPhase::Closed | StreamPhase::TerminalError)
}

fn validate_event_cursor(
    raw: &RawSyncMessage,
    scope: &LocalSyncScope,
) -> Result<(), PostgresSyncError> {
    let Some(sync_message::Body::EventBatch(batch)) = raw.message().body.as_ref() else {
        return Err(PostgresSyncError::InvalidBatch);
    };
    let cursor = batch
        .prior_cursor
        .as_ref()
        .ok_or(PostgresSyncError::InvalidCursor)?;
    if cursor.opaque_token.len() != 32
        || cursor.checkpoint_receipt_id.len() != 16
        || cursor.tenant_id.as_slice() != scope.trusted().tenant_id().as_bytes()
        || cursor.site_id.as_slice() != scope.trusted().site_id().as_bytes()
        || cursor.robot_id.as_slice() != scope.trusted().robot_id().as_bytes()
        || cursor.robot_boot_id.as_slice() != scope.trusted().robot_boot_id().as_bytes()
    {
        return Err(PostgresSyncError::InvalidCursor);
    }
    Ok(())
}

fn event_ack(
    request: &SyncMessage,
    lease: SessionLease,
    scope: &LocalSyncScope,
    stored: StoredEventBatch,
) -> Result<SyncMessage, PostgresSyncError> {
    let results = stored
        .results
        .iter()
        .map(|result| {
            event_result(
                result,
                &stored.batch_id,
                stored.applied_lease,
                &request.trace_id,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    #[allow(deprecated)]
    let body = SyncEventAck {
        batch_id: stored.batch_id,
        results: Vec::new(),
        highest_durable_source_sequence: 0,
        committed_cursor: Some(stored.committed_cursor.to_proto(scope.trusted())),
        batch_hash: stored.batch_sha256.to_vec(),
        sync_results: results,
    };
    Ok(reply(
        request,
        lease,
        BodyKind::EventAck,
        body,
        sync_message::Body::EventAck,
    ))
}

fn event_result(
    result: &StoredEventResult,
    batch_id: &[u8],
    lease: SessionLease,
    trace_id: &[u8],
) -> Result<SyncEventResult, PostgresSyncError> {
    let receipt = result
        .receipt
        .map(|receipt| {
            let event_id = result
                .event_id
                .ok_or(PostgresSyncError::InvalidStoredState)?;
            if receipt.authority != LOCAL_AUTHORITY || receipt.durable_event_id != event_id {
                return Err(PostgresSyncError::InvalidStoredState);
            }
            Ok(HubDurabilityReceipt {
                receipt_id: receipt.receipt_id.as_bytes().to_vec(),
                operation_id: batch_id.to_vec(),
                object_digest: result.exact_wire_sha256.to_vec(),
                durable_object_ids: vec![event_id.as_bytes().to_vec()],
                session_id: lease.session_id.as_bytes().to_vec(),
                persisted_at: None,
                authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
                signature: None,
            })
        })
        .transpose()?;
    Ok(SyncEventResult {
        input_index: result.input_index,
        event_id: result
            .event_id
            .map_or_else(Vec::new, |event_id| event_id.as_bytes().to_vec()),
        event_wire_sha256: result.exact_wire_sha256.to_vec(),
        status: proto_status(result.status) as i32,
        reason_code: result
            .reason
            .map_or(EventAppendReasonCode::Unspecified as i32, |reason| {
                proto_reason(reason) as i32
            }),
        error: result.reason.map(|reason| item_error(reason, trace_id)),
        durability_receipt: receipt,
    })
}

const fn proto_status(status: LocalEventStatus) -> EventAppendStatus {
    match status {
        LocalEventStatus::Accepted => EventAppendStatus::Accepted,
        LocalEventStatus::Duplicate => EventAppendStatus::Duplicate,
        LocalEventStatus::Rejected => EventAppendStatus::Rejected,
        LocalEventStatus::Quarantined => EventAppendStatus::Quarantined,
    }
}

const fn proto_reason(reason: EventAppendReason) -> EventAppendReasonCode {
    match reason {
        EventAppendReason::InvalidEnvelope => EventAppendReasonCode::InvalidEnvelope,
        EventAppendReason::UnknownSchema => EventAppendReasonCode::UnknownSchema,
        EventAppendReason::IntegrityOrSourceRejected => {
            EventAppendReasonCode::IntegrityOrSourceRejected
        }
        EventAppendReason::ScopeMismatch => EventAppendReasonCode::ScopeMismatch,
        EventAppendReason::StalePolicyMatch => EventAppendReasonCode::StalePolicyMatch,
        EventAppendReason::IdentityConflict => EventAppendReasonCode::IdentityConflict,
    }
}

fn item_error(reason: EventAppendReason, trace_id: &[u8]) -> ErrorDetail {
    let (code, message, recovery) = match reason {
        EventAppendReason::InvalidEnvelope => (
            EngramErrorCode::InvalidArgument,
            "Event envelope is invalid",
            "repair the Event envelope before retrying",
        ),
        EventAppendReason::UnknownSchema => (
            EngramErrorCode::UnsupportedSchema,
            "Event schema is not registered",
            "refresh the active schema package before retrying",
        ),
        EventAppendReason::IntegrityOrSourceRejected => (
            EngramErrorCode::PolicyDenied,
            "Event integrity or source policy rejected the Event",
            "repair source identity and signature material before retrying",
        ),
        EventAppendReason::ScopeMismatch => (
            EngramErrorCode::ScopeDenied,
            "Event Scope does not match the stream Scope",
            "send the Event only to its authenticated Scope",
        ),
        EventAppendReason::StalePolicyMatch => (
            EngramErrorCode::AuthorityStale,
            "Event policy match is stale",
            "refresh current policy before retrying",
        ),
        EventAppendReason::IdentityConflict => (
            EngramErrorCode::InvalidArgument,
            "Event identity conflicts with immutable history",
            "do not reuse Event identity or source sequence",
        ),
    };
    ErrorDetail {
        code: code as i32,
        human_safe_message: message.to_owned(),
        retryable: false,
        trace_id: trace_id.to_vec(),
        related_object_ids: Vec::new(),
        suggested_recovery: recovery.to_owned(),
    }
}

fn error_reply(
    request: &SyncMessage,
    lease: Option<SessionLease>,
    code: EngramErrorCode,
    message: String,
    retryable: bool,
    stream_terminal: bool,
) -> SyncMessage {
    let trace_id = response_trace_id(request);
    let body = SyncError {
        detail: Some(ErrorDetail {
            code: code as i32,
            human_safe_message: message,
            retryable,
            trace_id: trace_id.clone(),
            related_object_ids: Vec::new(),
            suggested_recovery: if retryable {
                "retry the identical operation after the local service recovers".to_owned()
            } else {
                "open a new stream only after repairing the reported condition".to_owned()
            },
        }),
        stream_terminal,
    };
    let lease = lease.unwrap_or(SessionLease {
        session_id: Uuid::nil(),
        session_epoch: 0,
    });
    reply_with_trace(
        request,
        lease,
        BodyKind::Error,
        body,
        sync_message::Body::Error,
        trace_id,
    )
}

fn reply<M>(
    request: &SyncMessage,
    lease: SessionLease,
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
) -> SyncMessage
where
    M: Message,
{
    let trace_id = response_trace_id(request);
    reply_with_trace(request, lease, kind, body, wrap, trace_id)
}

fn reply_with_trace<M>(
    request: &SyncMessage,
    lease: SessionLease,
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
    trace_id: Vec<u8>,
) -> SyncMessage
where
    M: Message,
{
    let body_wire = body.encode_to_vec();
    SyncMessage {
        message_id: Uuid::now_v7().as_bytes().to_vec(),
        trace_id,
        session_id: if lease.session_epoch == 0 {
            Vec::new()
        } else {
            lease.session_id.as_bytes().to_vec()
        },
        in_reply_to_message_id: request.message_id.clone(),
        operation_digest: operation_digest(kind, &body_wire).to_vec(),
        body: Some(wrap(body)),
    }
}

fn response_trace_id(request: &SyncMessage) -> Vec<u8> {
    if request.trace_id.len() == 16 {
        request.trace_id.clone()
    } else {
        Uuid::now_v7().as_bytes().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use engram_core::proto::{sync_message, SyncCursor, SyncEventBatch, SyncMessage};

    use super::*;
    use crate::sync::state::StreamPhase;

    fn trusted_sync_scope() -> crate::sync::state::TrustedSyncScope {
        crate::sync::state::TrustedSyncScope::try_new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
        )
        .expect("test Scope uses UUIDv7 identities")
    }

    #[test]
    fn retryable_peer_error_phase_keeps_transport_open() {
        assert!(!stream_phase_closes_transport(StreamPhase::Negotiated));
        assert!(stream_phase_closes_transport(StreamPhase::TerminalError));
        assert!(stream_phase_closes_transport(StreamPhase::Closed));
    }

    #[test]
    fn event_cursor_cross_checks_every_inspectable_scope_field() {
        let scope = LocalSyncScope::try_new(trusted_sync_scope(), Uuid::now_v7(), "fixture")
            .expect("test local Scope is valid");
        let cursor = SyncCursor {
            opaque_token: vec![1; 32],
            tenant_id: scope.trusted().tenant_id().as_bytes().to_vec(),
            site_id: scope.trusted().site_id().as_bytes().to_vec(),
            robot_id: scope.trusted().robot_id().as_bytes().to_vec(),
            robot_boot_id: scope.trusted().robot_boot_id().as_bytes().to_vec(),
            checkpoint_receipt_id: Uuid::from_u128(6).as_bytes().to_vec(),
            ..SyncCursor::default()
        };
        let batch = SyncEventBatch {
            prior_cursor: Some(cursor),
            ..SyncEventBatch::default()
        };
        let body_wire = batch.encode_to_vec();
        let message = SyncMessage {
            message_id: b"message".to_vec(),
            trace_id: vec![0; 16],
            operation_digest: operation_digest(BodyKind::EventBatch, &body_wire).to_vec(),
            body: Some(sync_message::Body::EventBatch(batch)),
            ..SyncMessage::default()
        };
        let raw = RawSyncMessage::parse_exact(&message.encode_to_vec(), Direction::EdgeToHub)
            .expect("candidate message passes exact wire validation");
        assert_eq!(validate_event_cursor(&raw, &scope), Ok(()));

        let sync_message::Body::EventBatch(mut changed) = message.body.expect("Event body") else {
            unreachable!("test constructed an Event body");
        };
        changed.prior_cursor.as_mut().expect("test cursor").site_id =
            Uuid::from_u128(99).as_bytes().to_vec();
        let changed_wire = changed.encode_to_vec();
        let changed_message = SyncMessage {
            message_id: b"message".to_vec(),
            trace_id: vec![0; 16],
            operation_digest: operation_digest(BodyKind::EventBatch, &changed_wire).to_vec(),
            body: Some(sync_message::Body::EventBatch(changed)),
            ..SyncMessage::default()
        };
        let changed_raw =
            RawSyncMessage::parse_exact(&changed_message.encode_to_vec(), Direction::EdgeToHub)
                .expect("changed candidate still passes exact wire validation");
        assert_eq!(
            validate_event_cursor(&changed_raw, &scope),
            Err(PostgresSyncError::InvalidCursor)
        );
    }

    #[test]
    fn local_receipt_projection_never_claims_authenticated_hub_authority() {
        let result = StoredEventResult {
            input_index: 0,
            exact_wire_sha256: [9; 32],
            event_id: Some(Uuid::from_u128(7)),
            source_sequence: Some(0),
            status: LocalEventStatus::Accepted,
            reason: None,
            receipt: Some(crate::sync::postgres::LocalDurabilityReceipt {
                receipt_id: Uuid::from_u128(8),
                authority: LOCAL_AUTHORITY,
                durable_event_id: Uuid::from_u128(7),
            }),
        };
        let projected = event_result(
            &result,
            b"batch",
            SessionLease {
                session_id: Uuid::from_u128(9),
                session_epoch: 1,
            },
            &[0; 16],
        )
        .expect("valid local receipt projects");
        let receipt = projected.durability_receipt.expect("local receipt present");
        assert_eq!(
            receipt.authority,
            HubDurabilityAuthority::LocalDevelopmentOnly as i32
        );
        assert!(receipt.signature.is_none());
        assert!(receipt.persisted_at.is_none());
    }

    #[test]
    fn replay_ack_uses_current_envelope_and_original_receipt_sessions() {
        let scope = LocalSyncScope::try_new(trusted_sync_scope(), Uuid::now_v7(), "fixture")
            .expect("test local Scope is valid");
        let applied_lease = SessionLease {
            session_id: Uuid::from_u128(16),
            session_epoch: 1,
        };
        let current_lease = SessionLease {
            session_id: Uuid::from_u128(17),
            session_epoch: 2,
        };
        let stored = StoredEventBatch {
            application: crate::sync::postgres::OperationApplication::Replayed,
            message_id: b"message".to_vec(),
            batch_id: b"batch".to_vec(),
            batch_sha256: [8; 32],
            applied_lease,
            results: vec![StoredEventResult {
                input_index: 0,
                exact_wire_sha256: [9; 32],
                event_id: Some(Uuid::from_u128(18)),
                source_sequence: Some(0),
                status: LocalEventStatus::Accepted,
                reason: None,
                receipt: Some(crate::sync::postgres::LocalDurabilityReceipt {
                    receipt_id: Uuid::from_u128(19),
                    authority: LOCAL_AUTHORITY,
                    durable_event_id: Uuid::from_u128(18),
                }),
            }],
            committed_cursor: crate::sync::postgres::LocalSyncCursor {
                opaque_token: [7; 32],
                checkpoint_receipt_id: Uuid::from_u128(20),
                resolved_through_source_sequence: Some(0),
                durable_watermark: Some(0),
            },
        };
        let request = SyncMessage {
            message_id: b"message".to_vec(),
            trace_id: vec![0; 16],
            ..SyncMessage::default()
        };

        let reply = event_ack(&request, current_lease, &scope, stored)
            .expect("stored replay projects into an EventAck");
        assert_eq!(reply.session_id, current_lease.session_id.as_bytes());
        let Some(sync_message::Body::EventAck(ack)) = reply.body else {
            panic!("reply must carry EventAck");
        };
        assert_eq!(
            ack.sync_results[0]
                .durability_receipt
                .as_ref()
                .expect("durable result has its original receipt")
                .session_id,
            applied_lease.session_id.as_bytes()
        );
    }
}
