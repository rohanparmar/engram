//! Generated-EMP adapter for transport-neutral Event append.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fmt, str};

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
use engram_telemetry::{extract_grpc_metadata, SpanName};
use http_body_util::{BodyExt as _, Full, LengthLimitError, Limited};
use opentelemetry::trace::{SpanKind, Status as SpanStatus, TraceContextExt as _, Tracer as _};
use opentelemetry::{global, Context as OtelContext, KeyValue};
use prost_types::Timestamp;
use tokio::sync::Semaphore;
use tonic::codegen::{http, Body as HttpBody, BoxFuture, Service, StdError};
use tonic::metadata::{MetadataMap, MetadataValue};
use tonic::{Code, Request, Response, Status};

use crate::append::{
    AppendAdmissionScope, AppendCall, AppendError, AppendEventResult, AppendEvents, AppendReason,
    AppendReply, AppendStatus, EventBatchSink, TrustedEventScope,
};

/// ASCII gRPC metadata key carrying a stable [`EventAppendReasonCode`] name.
pub const APPEND_REASON_METADATA_KEY: &str = "engram-append-reason-code";
/// ASCII gRPC metadata key carrying the validated 16-byte trace ID as lowercase hex.
pub const APPEND_TRACE_METADATA_KEY: &str = "engram-trace-id";

const MAX_GRPC_MESSAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_GRPC_FRAME_BYTES: usize = MAX_GRPC_MESSAGE_BYTES + 5;
const APPEND_EVENTS_PATH: &str = "/engram.v1.EngramMemoryService/AppendEvents";
const MAX_EVENT_COUNT: usize = 64;
const MAX_EVENT_WIRE_BYTES: usize = 1024 * 1024;
const MAX_BATCH_WIRE_BYTES: usize = 4 * 1024 * 1024;
const MAX_PROTOBUF_GROUP_DEPTH: usize = 100;
const APPEND_BODY_READ_TIMEOUT: Duration = Duration::from_secs(1);
/// Maximum number of `AppendEvents` bodies and writer calls retained concurrently
/// by one server service and all of its generated-service clones.
pub const MAX_CONCURRENT_APPEND_CALLS: usize = 8;

/// Allocation-free failures found before Prost decodes `AppendEventsRequest`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppendEventsPreflightError {
    /// The encoded request exceeds the transport's message-size limit.
    MessageTooLarge,
    /// The protobuf wire stream is truncated, malformed, or type-invalid.
    MalformedProtobuf,
    /// The deprecated decoded-and-re-encoded Event field is present.
    DeprecatedTypedEvents,
    /// More than 64 exact Event wires are present.
    TooManyEvents,
    /// One exact Event wire exceeds 1 MiB.
    EventTooLarge,
    /// The aggregate exact Event wire bytes exceed 4 MiB.
    BatchTooLarge,
}

impl fmt::Display for AppendEventsPreflightError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MessageTooLarge => "AppendEvents protobuf message exceeds 5 MiB",
            Self::MalformedProtobuf => "AppendEvents protobuf message is malformed",
            Self::DeprecatedTypedEvents => "typed events are deprecated; send exact event_wires",
            Self::TooManyEvents => "AppendEvents batch exceeds 64 events",
            Self::EventTooLarge => "an exact Event wire exceeds 1 MiB",
            Self::BatchTooLarge => "exact Event wire bytes exceed 4 MiB",
        })
    }
}

impl std::error::Error for AppendEventsPreflightError {}

/// Validate an encoded `AppendEventsRequest` before generated Prost allocation.
///
/// The scan performs no heap allocation. It rejects the deprecated typed Event
/// field at its first tag and enforces count, per-wire, and aggregate limits on
/// exact Event wires before the generated decoder can grow repeated vectors.
///
/// # Errors
///
/// Returns a bounded, value-free error when the message is malformed or
/// violates the candidate transport shape.
pub fn preflight_append_events_message(message: &[u8]) -> Result<(), AppendEventsPreflightError> {
    if message.len() > MAX_GRPC_MESSAGE_BYTES {
        return Err(AppendEventsPreflightError::MessageTooLarge);
    }

    let mut cursor = WireCursor::new(message);
    let mut event_count = 0_usize;
    let mut event_wire_bytes = 0_usize;
    while !cursor.is_empty() {
        let (field, wire_type) = cursor.key()?;
        match field {
            1 => {
                require_wire_type(wire_type, 2)?;
                validate_request_context(cursor.length_delimited()?)?;
            }
            2 | 5 => {
                require_wire_type(wire_type, 2)?;
                cursor.length_delimited()?;
            }
            3 => return Err(AppendEventsPreflightError::DeprecatedTypedEvents),
            4 => {
                require_wire_type(wire_type, 0)?;
                cursor.varint()?;
            }
            6 => {
                require_wire_type(wire_type, 2)?;
                let length = cursor.length()?;
                event_count = event_count
                    .checked_add(1)
                    .ok_or(AppendEventsPreflightError::TooManyEvents)?;
                if event_count > MAX_EVENT_COUNT {
                    return Err(AppendEventsPreflightError::TooManyEvents);
                }
                if length > MAX_EVENT_WIRE_BYTES {
                    return Err(AppendEventsPreflightError::EventTooLarge);
                }
                event_wire_bytes = event_wire_bytes
                    .checked_add(length)
                    .ok_or(AppendEventsPreflightError::BatchTooLarge)?;
                if event_wire_bytes > MAX_BATCH_WIRE_BYTES {
                    return Err(AppendEventsPreflightError::BatchTooLarge);
                }
                cursor.take(length)?;
            }
            _ => cursor.skip(field, wire_type, 0)?,
        }
    }
    Ok(())
}

fn validate_request_context(message: &[u8]) -> Result<(), AppendEventsPreflightError> {
    let mut cursor = WireCursor::new(message);
    while !cursor.is_empty() {
        let (field, wire_type) = cursor.key()?;
        match field {
            1..=8 => {
                require_wire_type(wire_type, 2)?;
                cursor.length_delimited()?;
            }
            9 => {
                require_wire_type(wire_type, 2)?;
                str::from_utf8(cursor.length_delimited()?)
                    .map_err(|_| AppendEventsPreflightError::MalformedProtobuf)?;
            }
            _ => cursor.skip(field, wire_type, 0)?,
        }
    }
    Ok(())
}

fn require_wire_type(actual: u8, expected: u8) -> Result<(), AppendEventsPreflightError> {
    if actual == expected {
        Ok(())
    } else {
        Err(AppendEventsPreflightError::MalformedProtobuf)
    }
}

struct WireCursor<'a> {
    remaining: &'a [u8],
}

impl<'a> WireCursor<'a> {
    const fn new(message: &'a [u8]) -> Self {
        Self { remaining: message }
    }

    const fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    fn key(&mut self) -> Result<(u32, u8), AppendEventsPreflightError> {
        let key = self.varint()?;
        let field = u32::try_from(key >> 3)
            .ok()
            .filter(|field| (1..=(1 << 29) - 1).contains(field))
            .ok_or(AppendEventsPreflightError::MalformedProtobuf)?;
        let wire_type =
            u8::try_from(key & 0x07).map_err(|_| AppendEventsPreflightError::MalformedProtobuf)?;
        Ok((field, wire_type))
    }

    fn varint(&mut self) -> Result<u64, AppendEventsPreflightError> {
        let mut value = 0_u64;
        for index in 0..10 {
            let byte = *self
                .remaining
                .first()
                .ok_or(AppendEventsPreflightError::MalformedProtobuf)?;
            self.remaining = &self.remaining[1..];
            if index == 9 && byte > 1 {
                return Err(AppendEventsPreflightError::MalformedProtobuf);
            }
            value |= u64::from(byte & 0x7f) << (index * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(AppendEventsPreflightError::MalformedProtobuf)
    }

    fn length(&mut self) -> Result<usize, AppendEventsPreflightError> {
        usize::try_from(self.varint()?).map_err(|_| AppendEventsPreflightError::MalformedProtobuf)
    }

    fn length_delimited(&mut self) -> Result<&'a [u8], AppendEventsPreflightError> {
        let length = self.length()?;
        self.take(length)
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], AppendEventsPreflightError> {
        if length > self.remaining.len() {
            return Err(AppendEventsPreflightError::MalformedProtobuf);
        }
        let (value, remaining) = self.remaining.split_at(length);
        self.remaining = remaining;
        Ok(value)
    }

    fn skip(
        &mut self,
        field: u32,
        wire_type: u8,
        depth: usize,
    ) -> Result<(), AppendEventsPreflightError> {
        match wire_type {
            0 => {
                self.varint()?;
            }
            1 => {
                self.take(8)?;
            }
            2 => {
                self.length_delimited()?;
            }
            3 => self.skip_group(field, depth + 1)?,
            5 => {
                self.take(4)?;
            }
            _ => return Err(AppendEventsPreflightError::MalformedProtobuf),
        }
        Ok(())
    }

    fn skip_group(
        &mut self,
        expected_field: u32,
        depth: usize,
    ) -> Result<(), AppendEventsPreflightError> {
        if depth > MAX_PROTOBUF_GROUP_DEPTH {
            return Err(AppendEventsPreflightError::MalformedProtobuf);
        }
        loop {
            let (field, wire_type) = self.key()?;
            if wire_type == 4 {
                return if field == expected_field {
                    Ok(())
                } else {
                    Err(AppendEventsPreflightError::MalformedProtobuf)
                };
            }
            self.skip(field, wire_type, depth)?;
        }
    }
}

/// Persistence boundary represented by one `AppendEvents` server.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppendPersistTarget {
    Edge,
    Hub,
}

impl AppendPersistTarget {
    const fn tracer_name(self) -> &'static str {
        match self {
            Self::Edge => "engram.edge.grpc",
            Self::Hub => "engram.hub.grpc",
        }
    }

    const fn span_name(self) -> SpanName {
        match self {
            Self::Edge => SpanName::EdgeAppend,
            Self::Hub => SpanName::HubPersist,
        }
    }
}

/// Generated EMP service whose implemented vertical is `AppendEvents`.
pub struct GrpcAppendEvents<B> {
    append: Arc<AppendEvents<B>>,
    scope: TrustedEventScope,
    persist_target: AppendPersistTarget,
}

/// Generated service protected by the raw `AppendEvents` transport boundary.
pub struct AppendEventsGrpcServer<T> {
    inner: EngramMemoryServiceServer<T>,
    persist_target: AppendPersistTarget,
    admission: Arc<Semaphore>,
}

/// Cloneable shutdown fence for all admitted `AppendEvents` work, including
/// request work whose client-side waiter was canceled.
#[derive(Clone)]
pub struct AppendIngressFence {
    admission: Arc<Semaphore>,
}

impl AppendIngressFence {
    /// Waits until all request bodies and append handlers admitted by the
    /// associated service have completed.
    ///
    /// # Errors
    ///
    /// Returns [`AppendError::SinkUnavailable`] only if the internal admission
    /// semaphore was closed unexpectedly.
    pub async fn wait_idle(&self) -> Result<(), AppendError> {
        let permit_count =
            u32::try_from(MAX_CONCURRENT_APPEND_CALLS).map_err(|_| AppendError::SinkUnavailable)?;
        let permits = Arc::clone(&self.admission)
            .acquire_many_owned(permit_count)
            .await
            .map_err(|_| AppendError::SinkUnavailable)?;
        drop(permits);
        Ok(())
    }
}

impl<T> Clone for AppendEventsGrpcServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            persist_target: self.persist_target,
            admission: Arc::clone(&self.admission),
        }
    }
}

impl<T> tonic::server::NamedService for AppendEventsGrpcServer<T> {
    const NAME: &'static str = <EngramMemoryServiceServer<T> as tonic::server::NamedService>::NAME;
}

impl<T> AppendEventsGrpcServer<T> {
    /// Returns a shutdown fence sharing this service's admission state.
    #[must_use]
    pub fn ingress_fence(&self) -> AppendIngressFence {
        AppendIngressFence {
            admission: Arc::clone(&self.admission),
        }
    }
}

impl<B: EventBatchSink> GrpcAppendEvents<B> {
    /// Constructs the existing Hub persistence profile.
    #[must_use]
    pub fn new(append: Arc<AppendEvents<B>>, scope: TrustedEventScope) -> Self {
        Self::for_target(append, scope, AppendPersistTarget::Hub)
    }

    /// Constructs an append service with truthful Edge or Hub persistence telemetry.
    #[must_use]
    pub fn for_target(
        append: Arc<AppendEvents<B>>,
        scope: TrustedEventScope,
        persist_target: AppendPersistTarget,
    ) -> Self {
        Self {
            append,
            scope,
            persist_target,
        }
    }

    #[must_use]
    pub fn into_server(self) -> AppendEventsGrpcServer<Self>
    where
        B: 'static,
    {
        let persist_target = self.persist_target;
        AppendEventsGrpcServer {
            inner: EngramMemoryServiceServer::new(self)
                .max_decoding_message_size(MAX_GRPC_MESSAGE_BYTES)
                .max_encoding_message_size(1024 * 1024),
            persist_target,
            admission: Arc::new(Semaphore::new(MAX_CONCURRENT_APPEND_CALLS)),
        }
    }
}

impl<T, B> Service<http::Request<B>> for AppendEventsGrpcServer<T>
where
    T: EngramMemoryService,
    B: HttpBody + Send + 'static,
    B::Data: Send,
    B::Error: Into<StdError> + Send + 'static,
{
    type Response = http::Response<tonic::body::Body>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, _context: &mut TaskContext<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one ordered raw-body, admission, preflight, and handler fence"
    )]
    fn call(&mut self, request: http::Request<B>) -> Self::Future {
        if request.uri().path() != APPEND_EVENTS_PATH {
            let message = unsupported_route_message(request.uri().path());
            return Box::pin(async move { Ok(Status::unimplemented(message).into_http()) });
        }

        let mut inner = self.inner.clone();
        let persist_target = self.persist_target;
        let admission = Arc::clone(&self.admission);
        Box::pin(async move {
            let (mut parts, body) = request.into_parts();
            let Ok(trace) = extract_append_trace(&parts.headers) else {
                return Ok(boundary_status(
                    Code::InvalidArgument,
                    EventAppendReasonCode::InvalidEnvelope,
                    "missing or invalid W3C trace context",
                    None,
                )
                .into_http());
            };
            let span = start_append_span(&trace.parent, persist_target);
            let Ok(permit) = admission.try_acquire_owned() else {
                return Ok(finish_boundary_failure(
                    &span,
                    Code::ResourceExhausted,
                    EventAppendReasonCode::StorageUnavailable,
                    "AppendEvents concurrency limit reached",
                    &trace,
                ));
            };

            let collected = match tokio::time::timeout(
                APPEND_BODY_READ_TIMEOUT,
                Limited::new(body, MAX_GRPC_FRAME_BYTES).collect(),
            )
            .await
            {
                Ok(Ok(collected)) => collected,
                Ok(Err(error)) => {
                    let code = if error.downcast_ref::<LengthLimitError>().is_some() {
                        Code::ResourceExhausted
                    } else {
                        Code::InvalidArgument
                    };
                    return Ok(finish_boundary_failure(
                        &span,
                        code,
                        EventAppendReasonCode::InvalidEnvelope,
                        "AppendEvents gRPC frame is malformed or oversized",
                        &trace,
                    ));
                }
                Err(_) => {
                    return Ok(finish_boundary_failure(
                        &span,
                        Code::DeadlineExceeded,
                        EventAppendReasonCode::StorageUnavailable,
                        "AppendEvents gRPC body read deadline exceeded",
                        &trace,
                    ));
                }
            };
            let frame = collected.to_bytes();
            let message = match preflight_grpc_frame(&frame) {
                Ok(message) => message,
                Err(error) => {
                    let (code, reason) = error.status();
                    return Ok(finish_boundary_failure(
                        &span,
                        code,
                        reason,
                        error.to_string(),
                        &trace,
                    ));
                }
            };
            if let Err(error) = preflight_append_events_message(message) {
                let (code, reason) = preflight_status(error);
                return Ok(finish_boundary_failure(
                    &span,
                    code,
                    reason,
                    error.to_string(),
                    &trace,
                ));
            }

            parts.extensions.insert(trace.clone());
            let request =
                http::Request::from_parts(parts, tonic::body::Body::new(Full::new(frame)));
            let failure_trace = trace.clone();
            let append = tokio::spawn(async move {
                // The handler owns admission after body collection. Dropping a
                // client waiter detaches this task but cannot release the
                // permit or cancel an in-flight durable write.
                let _permit = permit;
                let response = inner.call(request).await?;
                Ok(observe_append_response(span, response, &trace))
            });
            match append.await {
                Ok(response) => response,
                Err(_) => Ok(boundary_status(
                    Code::Internal,
                    EventAppendReasonCode::StorageUnavailable,
                    "AppendEvents handler failed",
                    Some(&failure_trace),
                )
                .into_http()),
            }
        })
    }
}

fn unsupported_route_message(path: &str) -> &'static str {
    match path {
        "/engram.v1.EngramMemoryService/RegisterRobot" => {
            "RegisterRobot is not implemented by this service slice"
        }
        "/engram.v1.EngramMemoryService/Synchronize" => {
            "Synchronize is not implemented by this service slice"
        }
        "/engram.v1.EngramMemoryService/QueryMemory" => {
            "QueryMemory is not implemented by this service slice"
        }
        "/engram.v1.EngramMemoryService/AuthorizeAction" => {
            "AuthorizeAction is not implemented by this service slice"
        }
        "/engram.v1.EngramMemoryService/CommitOutcome" => {
            "CommitOutcome is not implemented by this service slice"
        }
        "/engram.v1.EngramMemoryService/CorrectMemory" => {
            "CorrectMemory is not implemented by this service slice"
        }
        "/engram.v1.EngramMemoryService/Forget" => {
            "Forget is not implemented by this service slice"
        }
        _ => "unknown EngramMemoryService method",
    }
}

#[derive(Clone)]
struct ValidatedAppendTrace {
    parent: OtelContext,
    trace_id: [u8; 16],
    trace_id_hex: String,
}

fn extract_append_trace(headers: &http::HeaderMap) -> Result<ValidatedAppendTrace, ()> {
    for (name, value) in headers {
        if matches!(name.as_str(), "traceparent-bin" | "tracestate-bin") {
            return Err(());
        }
        if matches!(name.as_str(), "traceparent" | "tracestate") && value.to_str().is_err() {
            return Err(());
        }
    }
    let parent = extract_grpc_metadata(
        headers
            .iter()
            .filter_map(|(name, value)| value.to_str().ok().map(|value| (name.as_str(), value))),
    )
    .map_err(|_| ())?;
    let trace_id = parent.span().span_context().trace_id().to_bytes();
    Ok(ValidatedAppendTrace {
        parent,
        trace_id,
        trace_id_hex: hex_trace_id(&trace_id),
    })
}

fn start_append_span(parent: &OtelContext, persist_target: AppendPersistTarget) -> OtelContext {
    let span_name = persist_target.span_name();
    let tracer = global::tracer(persist_target.tracer_name());
    let span = tracer
        .span_builder(span_name.as_str())
        .with_kind(SpanKind::Server)
        .with_attributes(vec![
            KeyValue::new("engram.operation", span_name.as_str()),
            KeyValue::new("rpc.method", "AppendEvents"),
            KeyValue::new("rpc.system.name", "grpc"),
        ])
        .start_with_context(&tracer, parent);
    parent.with_span(span)
}

fn observe_append_response(
    span: OtelContext,
    mut response: http::Response<tonic::body::Body>,
    trace: &ValidatedAppendTrace,
) -> http::Response<tonic::body::Body> {
    if let Some(status) = Status::from_header_map(response.headers()) {
        if status.code() != Code::Ok {
            ensure_append_error_metadata(
                response.headers_mut(),
                EventAppendReasonCode::InvalidEnvelope,
                &trace.trace_id_hex,
            );
        }
        let status = Status::from_header_map(response.headers())
            .expect("the gRPC status header remains present");
        finish_append_span_from_status(&span, &status);
        return response;
    }

    let (parts, body) = response.into_parts();
    let trace_id_hex = trace.trace_id_hex.clone();
    let mut span = Some(span);
    let observed = body.map_frame(move |mut frame| {
        if let Some(trailers) = frame.trailers_mut() {
            if let Some(status) = Status::from_header_map(trailers) {
                if status.code() != Code::Ok {
                    ensure_append_error_metadata(
                        trailers,
                        EventAppendReasonCode::StorageUnavailable,
                        &trace_id_hex,
                    );
                }
                let status = Status::from_header_map(trailers)
                    .expect("the gRPC status trailer remains present");
                if let Some(span) = span.take() {
                    finish_append_span_from_status(&span, &status);
                }
            }
        }
        frame
    });
    http::Response::from_parts(parts, tonic::body::Body::new(observed))
}

fn ensure_append_error_metadata(
    headers: &mut http::HeaderMap,
    fallback_reason: EventAppendReasonCode,
    trace_id_hex: &str,
) {
    headers
        .entry(http::header::HeaderName::from_static(
            APPEND_REASON_METADATA_KEY,
        ))
        .or_insert(http::HeaderValue::from_static(
            fallback_reason.as_str_name(),
        ));
    headers
        .entry(http::header::HeaderName::from_static(
            APPEND_TRACE_METADATA_KEY,
        ))
        .or_insert_with(|| {
            http::HeaderValue::from_str(trace_id_hex)
                .expect("lowercase trace hex is valid ASCII metadata")
        });
}

fn finish_append_span_from_status(span: &OtelContext, status: &Status) {
    if status.code() == Code::Ok {
        finish_append_span(span, "ok", None, None);
        return;
    }
    let reason = status
        .metadata()
        .get(APPEND_REASON_METADATA_KEY)
        .and_then(|value| value.to_str().ok());
    finish_append_span(span, "error", reason, Some(status.code()));
}

fn finish_append_span(
    span: &OtelContext,
    result: &'static str,
    reason: Option<&str>,
    error_code: Option<Code>,
) {
    let active = span.span();
    active.set_attribute(KeyValue::new("engram.result", result));
    if let Some(reason) = reason {
        active.set_attribute(KeyValue::new("engram.reason_code", reason.to_owned()));
    }
    if let Some(error_code) = error_code {
        active.set_attribute(KeyValue::new("error.type", format!("grpc.{error_code:?}")));
        active.set_status(SpanStatus::error(format!("grpc.{error_code:?}")));
    } else {
        active.set_status(SpanStatus::Ok);
    }
    active.end();
}

fn finish_boundary_failure(
    span: &OtelContext,
    code: Code,
    reason: EventAppendReasonCode,
    message: impl Into<String>,
    trace: &ValidatedAppendTrace,
) -> http::Response<tonic::body::Body> {
    finish_append_span(span, "error", Some(reason.as_str_name()), Some(code));
    boundary_status(code, reason, message, Some(trace)).into_http()
}

fn boundary_status(
    code: Code,
    reason: EventAppendReasonCode,
    message: impl Into<String>,
    trace: Option<&ValidatedAppendTrace>,
) -> Status {
    let mut metadata = MetadataMap::new();
    metadata.insert(
        APPEND_REASON_METADATA_KEY,
        MetadataValue::from_static(reason.as_str_name()),
    );
    if let Some(trace) = trace {
        metadata.insert(
            APPEND_TRACE_METADATA_KEY,
            MetadataValue::try_from(trace.trace_id_hex.as_str())
                .expect("lowercase trace hex is valid ASCII metadata"),
        );
    }
    Status::with_metadata(code, message, metadata)
}

fn hex_trace_id(trace_id: &[u8; 16]) -> String {
    use fmt::Write as _;

    let mut output = String::with_capacity(32);
    for byte in trace_id {
        write!(&mut output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GrpcFrameError {
    Malformed,
    UnsupportedCompression,
    MessageTooLarge,
}

impl GrpcFrameError {
    const fn status(self) -> (Code, EventAppendReasonCode) {
        match self {
            Self::Malformed => (
                Code::InvalidArgument,
                EventAppendReasonCode::InvalidEnvelope,
            ),
            Self::UnsupportedCompression => (
                Code::InvalidArgument,
                EventAppendReasonCode::UnsupportedCompression,
            ),
            Self::MessageTooLarge => (
                Code::ResourceExhausted,
                EventAppendReasonCode::InvalidEnvelope,
            ),
        }
    }
}

impl fmt::Display for GrpcFrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Malformed => "AppendEvents gRPC frame is malformed",
            Self::UnsupportedCompression => "compressed AppendEvents gRPC frames are unsupported",
            Self::MessageTooLarge => "AppendEvents gRPC message exceeds 5 MiB",
        })
    }
}

fn preflight_grpc_frame(frame: &[u8]) -> Result<&[u8], GrpcFrameError> {
    let header: [u8; 5] = frame
        .get(..5)
        .and_then(|header| header.try_into().ok())
        .ok_or(GrpcFrameError::Malformed)?;
    match header[0] {
        0 => {}
        1 => return Err(GrpcFrameError::UnsupportedCompression),
        _ => return Err(GrpcFrameError::Malformed),
    }
    let length = usize::try_from(u32::from_be_bytes(
        header[1..].try_into().expect("four bytes"),
    ))
    .map_err(|_| GrpcFrameError::MessageTooLarge)?;
    if length > MAX_GRPC_MESSAGE_BYTES {
        return Err(GrpcFrameError::MessageTooLarge);
    }
    if frame.len() != length + 5 {
        return Err(GrpcFrameError::Malformed);
    }
    Ok(&frame[5..])
}

const fn preflight_status(error: AppendEventsPreflightError) -> (Code, EventAppendReasonCode) {
    let code = match error {
        AppendEventsPreflightError::MessageTooLarge
        | AppendEventsPreflightError::EventTooLarge
        | AppendEventsPreflightError::BatchTooLarge => Code::ResourceExhausted,
        AppendEventsPreflightError::MalformedProtobuf
        | AppendEventsPreflightError::DeprecatedTypedEvents
        | AppendEventsPreflightError::TooManyEvents => Code::InvalidArgument,
    };
    (code, EventAppendReasonCode::InvalidEnvelope)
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
        let trace_id = request
            .extensions()
            .get::<ValidatedAppendTrace>()
            .map(|trace| trace.trace_id);
        let request = request.into_inner();
        if !request.events.is_empty() {
            return Err(status_with_reason_and_trace(
                Code::InvalidArgument,
                EventAppendReasonCode::InvalidEnvelope,
                "typed events are deprecated; send exact event_wires",
                trace_id.as_ref(),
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
            .map_err(|error| grpc_error(error, trace_id.as_ref()))?;
        Ok(Response::new(proto_reply(reply, trace_id.as_ref())))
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

fn proto_reply(reply: AppendReply, trace_id: Option<&[u8; 16]>) -> AppendEventsResponse {
    AppendEventsResponse {
        results: reply
            .results
            .into_iter()
            .map(|result| proto_result(result, trace_id))
            .collect(),
        highest_durable_source_sequence: reply.highest_durable_source_sequence.unwrap_or_default(),
        update_hints: reply.update_hints,
        server_time: reply.server_time.and_then(timestamp),
    }
}

fn proto_result(result: AppendEventResult, trace_id: Option<&[u8; 16]>) -> EventAppendResult {
    EventAppendResult {
        event_id: result
            .event_id
            .map_or_else(Vec::new, |event_id| event_id.as_bytes().to_vec()),
        status: proto_status(result.status) as i32,
        error: result.reason.map(|reason| error_detail(reason, trace_id)),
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

fn error_detail(reason: AppendReason, trace_id: Option<&[u8; 16]>) -> ErrorDetail {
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
        trace_id: trace_id.map_or_else(Vec::new, |trace_id| trace_id.to_vec()),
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

fn grpc_error(error: AppendError, trace_id: Option<&[u8; 16]>) -> Status {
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
    status_with_reason_and_trace(code, reason, error.to_string(), trace_id)
}

fn status_with_reason_and_trace(
    code: Code,
    reason: EventAppendReasonCode,
    message: impl Into<String>,
    trace_id: Option<&[u8; 16]>,
) -> Status {
    let mut metadata = MetadataMap::new();
    metadata.insert(
        APPEND_REASON_METADATA_KEY,
        MetadataValue::from_static(reason.as_str_name()),
    );
    if let Some(trace_id) = trace_id {
        metadata.insert(
            APPEND_TRACE_METADATA_KEY,
            MetadataValue::try_from(hex_trace_id(trace_id))
                .expect("lowercase trace hex is valid ASCII metadata"),
        );
    }
    Status::with_metadata(code, message, metadata)
}
