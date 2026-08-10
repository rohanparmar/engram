//! Generated-EMP adapter for transport-neutral Event append.

use std::pin::Pin;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use engram_core::proto::engram_memory_service_server::{
    EngramMemoryService, EngramMemoryServiceServer,
};
use engram_core::proto::{
    AppendEventsRequest, AppendEventsResponse, AuthorizationDecision, AuthorizeActionRequest,
    CommitOutcomeRequest, CommitOutcomeResponse, CorrectMemoryRequest, CorrectMemoryResponse,
    EngramErrorCode, ErrorDetail, EventAdmissionScope, EventAppendReasonCode, EventAppendResult,
    EventAppendStatus, ForgetRequest, ForgetResponse, MemoryBundle, QueryMemoryRequest,
    RegisterRobotRequest, RegisterRobotResponse, SyncMessage,
};
use prost_types::Timestamp;
use tonic::metadata::{MetadataMap, MetadataValue};
use tonic::{Code, Request, Response, Status};

use crate::append::{
    AppendAdmissionScope, AppendCall, AppendError, AppendEventResult, AppendEvents, AppendReason,
    AppendReply, AppendStatus, EventBatchSink, TrustedEventScope,
};

/// ASCII gRPC metadata key carrying a stable [`EventAppendReasonCode`] name.
pub const APPEND_REASON_METADATA_KEY: &str = "engram-append-reason-code";

/// Generated EMP service whose implemented vertical is `AppendEvents`.
pub struct GrpcAppendEvents<B> {
    append: Arc<AppendEvents<B>>,
    scope: TrustedEventScope,
}

impl<B: EventBatchSink> GrpcAppendEvents<B> {
    #[must_use]
    pub fn new(append: Arc<AppendEvents<B>>, scope: TrustedEventScope) -> Self {
        Self { append, scope }
    }

    #[must_use]
    pub fn into_server(self) -> EngramMemoryServiceServer<Self>
    where
        B: 'static,
    {
        EngramMemoryServiceServer::new(self)
            .max_decoding_message_size(5 * 1024 * 1024)
            .max_encoding_message_size(1024 * 1024)
    }
}

#[tonic::async_trait]
impl<B> EngramMemoryService for GrpcAppendEvents<B>
where
    B: EventBatchSink + 'static,
{
    async fn register_robot(
        &self,
        _request: Request<RegisterRobotRequest>,
    ) -> Result<Response<RegisterRobotResponse>, Status> {
        Err(Status::unimplemented(
            "RegisterRobot is not implemented by this service slice",
        ))
    }

    #[allow(deprecated)]
    async fn append_events(
        &self,
        request: Request<AppendEventsRequest>,
    ) -> Result<Response<AppendEventsResponse>, Status> {
        let request = request.into_inner();
        if !request.events.is_empty() {
            return Err(status_with_reason(
                Code::InvalidArgument,
                EventAppendReasonCode::InvalidEnvelope,
                "typed events are deprecated; send exact event_wires",
            ));
        }
        let reply = self
            .append
            .append(
                &self.scope,
                AppendCall {
                    request_context: request.context,
                    robot_boot_id: request.robot_boot_id,
                    event_wires: request.event_wires,
                    compression: request.compression,
                    batch_hash: request.batch_hash,
                },
            )
            .await
            .map_err(grpc_error)?;
        Ok(Response::new(proto_reply(reply)))
    }

    type SynchronizeStream = Pin<
        Box<
            dyn tonic::codegen::tokio_stream::Stream<Item = Result<SyncMessage, Status>>
                + Send
                + 'static,
        >,
    >;

    async fn synchronize(
        &self,
        _request: Request<tonic::Streaming<SyncMessage>>,
    ) -> Result<Response<Self::SynchronizeStream>, Status> {
        Err(Status::unimplemented(
            "Synchronize is not implemented by this service slice",
        ))
    }

    async fn query_memory(
        &self,
        _request: Request<QueryMemoryRequest>,
    ) -> Result<Response<MemoryBundle>, Status> {
        Err(Status::unimplemented(
            "QueryMemory is not implemented by this service slice",
        ))
    }

    async fn authorize_action(
        &self,
        _request: Request<AuthorizeActionRequest>,
    ) -> Result<Response<AuthorizationDecision>, Status> {
        Err(Status::unimplemented(
            "AuthorizeAction is not implemented by this service slice",
        ))
    }

    async fn commit_outcome(
        &self,
        _request: Request<CommitOutcomeRequest>,
    ) -> Result<Response<CommitOutcomeResponse>, Status> {
        Err(Status::unimplemented(
            "CommitOutcome is not implemented by this service slice",
        ))
    }

    async fn correct_memory(
        &self,
        _request: Request<CorrectMemoryRequest>,
    ) -> Result<Response<CorrectMemoryResponse>, Status> {
        Err(Status::unimplemented(
            "CorrectMemory is not implemented by this service slice",
        ))
    }

    async fn forget(
        &self,
        _request: Request<ForgetRequest>,
    ) -> Result<Response<ForgetResponse>, Status> {
        Err(Status::unimplemented(
            "Forget is not implemented by this service slice",
        ))
    }
}

fn proto_reply(reply: AppendReply) -> AppendEventsResponse {
    AppendEventsResponse {
        results: reply.results.into_iter().map(proto_result).collect(),
        highest_durable_source_sequence: reply.highest_durable_source_sequence.unwrap_or_default(),
        update_hints: reply.update_hints,
        server_time: reply.server_time.and_then(timestamp),
    }
}

fn proto_result(result: AppendEventResult) -> EventAppendResult {
    EventAppendResult {
        event_id: result
            .event_id
            .map_or_else(Vec::new, |event_id| event_id.as_bytes().to_vec()),
        status: proto_status(result.status) as i32,
        error: result.reason.map(error_detail),
        reason_code: result
            .reason
            .map_or(EventAppendReasonCode::Unspecified as i32, |reason| {
                proto_reason(reason) as i32
            }),
        admission_scope: match result.admission_scope {
            AppendAdmissionScope::LocalDevelopmentOnly => {
                EventAdmissionScope::LocalDevelopmentOnly as i32
            }
        },
    }
}

const fn proto_status(status: AppendStatus) -> EventAppendStatus {
    match status {
        AppendStatus::Accepted => EventAppendStatus::Accepted,
        AppendStatus::Duplicate => EventAppendStatus::Duplicate,
        AppendStatus::Rejected => EventAppendStatus::Rejected,
        AppendStatus::Quarantined => EventAppendStatus::Quarantined,
        AppendStatus::RetryableError => EventAppendStatus::RetryableError,
    }
}

const fn proto_reason(reason: AppendReason) -> EventAppendReasonCode {
    match reason {
        AppendReason::InvalidEnvelope => EventAppendReasonCode::InvalidEnvelope,
        AppendReason::UnknownSchema => EventAppendReasonCode::UnknownSchema,
        AppendReason::IntegrityOrSourceRejected => EventAppendReasonCode::IntegrityOrSourceRejected,
        AppendReason::ScopeMismatch => EventAppendReasonCode::ScopeMismatch,
        AppendReason::StalePolicyMatch => EventAppendReasonCode::StalePolicyMatch,
        AppendReason::IdentityConflict => EventAppendReasonCode::IdentityConflict,
        AppendReason::StorageUnavailable => EventAppendReasonCode::StorageUnavailable,
    }
}

fn error_detail(reason: AppendReason) -> ErrorDetail {
    let (code, message, retryable, recovery) = match reason {
        AppendReason::InvalidEnvelope => (
            EngramErrorCode::InvalidArgument,
            "Event envelope is invalid",
            false,
            "repair the Event envelope before retrying",
        ),
        AppendReason::UnknownSchema => (
            EngramErrorCode::UnsupportedSchema,
            "Event schema is not registered",
            false,
            "refresh the active schema package before retrying",
        ),
        AppendReason::IntegrityOrSourceRejected => (
            EngramErrorCode::PolicyDenied,
            "Event integrity or source policy rejected the Event",
            false,
            "repair source identity and signature material before retrying",
        ),
        AppendReason::ScopeMismatch => (
            EngramErrorCode::ScopeDenied,
            "Event Scope does not match the request Scope",
            false,
            "send the Event only to its authenticated Scope",
        ),
        AppendReason::StalePolicyMatch => (
            EngramErrorCode::AuthorityStale,
            "Event policy match is stale",
            false,
            "refresh current policy before retrying",
        ),
        AppendReason::IdentityConflict => (
            EngramErrorCode::InvalidArgument,
            "Event identity conflicts with immutable history",
            false,
            "do not reuse Event identity or source sequence",
        ),
        AppendReason::StorageUnavailable => (
            EngramErrorCode::Retryable,
            "durable Event storage is unavailable",
            true,
            "retry the identical request after storage recovers",
        ),
    };
    ErrorDetail {
        code: code as i32,
        human_safe_message: message.to_owned(),
        retryable,
        trace_id: Vec::new(),
        related_object_ids: Vec::new(),
        suggested_recovery: recovery.to_owned(),
    }
}

fn timestamp(value: SystemTime) -> Option<Timestamp> {
    let duration = value.duration_since(UNIX_EPOCH).ok()?;
    Some(Timestamp {
        seconds: i64::try_from(duration.as_secs()).ok()?,
        nanos: i32::try_from(duration.subsec_nanos()).ok()?,
    })
}

fn grpc_error(error: AppendError) -> Status {
    let (code, reason) = match error {
        AppendError::MissingRequestContext => {
            (Code::Unauthenticated, EventAppendReasonCode::ScopeMismatch)
        }
        AppendError::ContextMismatch => {
            (Code::PermissionDenied, EventAppendReasonCode::ScopeMismatch)
        }
        AppendError::SinkUnavailable => {
            (Code::Unavailable, EventAppendReasonCode::StorageUnavailable)
        }
        AppendError::BatchTooLarge | AppendError::EventTooLarge => (
            Code::ResourceExhausted,
            EventAppendReasonCode::InvalidEnvelope,
        ),
        AppendError::UnsupportedCompression => (
            Code::InvalidArgument,
            EventAppendReasonCode::UnsupportedCompression,
        ),
        AppendError::BatchHashMismatch => (
            Code::InvalidArgument,
            EventAppendReasonCode::BatchHashMismatch,
        ),
        AppendError::InvalidTrustedScope | AppendError::InvalidSchemaRegistry => {
            (Code::Internal, EventAppendReasonCode::StorageUnavailable)
        }
        AppendError::InvalidRobotBootId | AppendError::EmptyBatch | AppendError::TooManyEvents => (
            Code::InvalidArgument,
            EventAppendReasonCode::InvalidEnvelope,
        ),
    };
    status_with_reason(code, reason, error.to_string())
}

fn status_with_reason(
    code: Code,
    reason: EventAppendReasonCode,
    message: impl Into<String>,
) -> Status {
    let mut metadata = MetadataMap::new();
    metadata.insert(
        APPEND_REASON_METADATA_KEY,
        MetadataValue::from_static(reason.as_str_name()),
    );
    Status::with_metadata(code, message, metadata)
}
