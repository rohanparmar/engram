use std::convert::Infallible;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    AppendEventsRequest, ArtifactVersion, Compression, EventAppendReasonCode, RegisterRobotRequest,
    RequestContext,
};
use engram_hub::append::{
    draft_batch_hash, AppendAdmissionScope, AppendEventResult, AppendEvents, AppendFuture,
    AppendReason, AppendReply, AppendStatus, EventBatchSink, TrustedEventScope,
};
use engram_hub::grpc::events::{
    AppendPersistTarget, GrpcAppendEvents, APPEND_REASON_METADATA_KEY, APPEND_TRACE_METADATA_KEY,
    MAX_CONCURRENT_APPEND_CALLS,
};
use http_body::Frame;
use http_body_util::{BodyExt as _, Full};
use opentelemetry::trace::Status as SpanStatus;
use opentelemetry::{global, Value};
use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider, SpanData};
use tokio::sync::{oneshot, watch, Mutex};
use tokio::time::timeout;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::codegen::{http, Bytes};
use tonic::transport::{Channel, Endpoint, Server};
use tonic::{Code, Request, Status};
use tower::ServiceExt as _;
use uuid::Uuid;

const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
const TRACE_ID_HEX: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const TRACE_ID: &[u8] = &[
    0x4b, 0xf9, 0x2f, 0x35, 0x77, 0xb3, 0x4d, 0xa6, 0xa3, 0xce, 0x92, 0x9d, 0x0e, 0x0e, 0x47, 0x36,
];
const PARENT_SPAN_ID_HEX: &str = "00f067aa0ba902b7";
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "fixture";
static TELEMETRY_TEST_LOCK: Mutex<()> = Mutex::const_new(());

#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered raw transport, trace, and telemetry contract scenario"
)]
async fn append_events_preflights_raw_frames_and_correlates_failures() {
    let _telemetry_guard = TELEMETRY_TEST_LOCK.lock().await;
    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(exporter.clone())
        .build();
    global::set_tracer_provider(provider.clone());

    let grpc = GrpcAppendEvents::for_target(
        Arc::new(AppendEvents::new(RejectingSink)),
        trusted_scope(),
        AppendPersistTarget::Hub,
    );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .add_service(grpc.into_server())
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .unwrap();
    });
    let endpoint = format!("http://{address}");
    let channel = Endpoint::from_shared(endpoint)
        .unwrap()
        .connect()
        .await
        .unwrap();
    let mut client = EngramMemoryServiceClient::new(channel.clone());

    let response = client
        .append_events(traced_request(valid_request()))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(
        response.results[0].error.as_ref().unwrap().trace_id,
        TRACE_ID
    );

    let mut bad_hash = valid_request();
    bad_hash.batch_hash.fill(0);
    assert_correlated_status(
        &client
            .append_events(traced_request(bad_hash))
            .await
            .unwrap_err(),
        Code::InvalidArgument,
        EventAppendReasonCode::BatchHashMismatch,
    );

    let encoded_too_large = client
        .append_events(traced_request(valid_request_with_wire(vec![0x08, 0x02])))
        .await
        .unwrap_err();
    assert_correlated_status(
        &encoded_too_large,
        Code::OutOfRange,
        EventAppendReasonCode::StorageUnavailable,
    );

    let missing_trace = client.append_events(valid_request()).await.unwrap_err();
    assert_untrusted_trace_status(&missing_trace);

    let mut forbidden_state = traced_request(valid_request());
    forbidden_state
        .metadata_mut()
        .insert("tracestate", "vendor=HOSTILE-SENTINEL".parse().unwrap());
    let forbidden_state = client.append_events(forbidden_state).await.unwrap_err();
    assert_untrusted_trace_status(&forbidden_state);

    let mut duplicate_trace = traced_request(valid_request());
    duplicate_trace.metadata_mut().append(
        "traceparent",
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b8-01"
            .parse()
            .unwrap(),
    );
    let duplicate_trace = client.append_events(duplicate_trace).await.unwrap_err();
    assert_untrusted_trace_status(&duplicate_trace);

    let mut binary_trace = traced_request(valid_request());
    binary_trace.metadata_mut().insert_bin(
        "traceparent-bin",
        tonic::metadata::MetadataValue::from_bytes(b"HOSTILE-SENTINEL"),
    );
    let binary_trace = client.append_events(binary_trace).await.unwrap_err();
    assert_untrusted_trace_status(&binary_trace);

    let malformed_nested = raw_status(
        channel.clone(),
        grpc_frame(&[0x0a, 0x01, 0x80]),
        TRACEPARENT,
    )
    .await;
    assert_correlated_status(
        &malformed_nested,
        Code::InvalidArgument,
        EventAppendReasonCode::InvalidEnvelope,
    );

    let mut millions_of_typed_events = Vec::with_capacity(4_000_000);
    for _ in 0..2_000_000 {
        millions_of_typed_events.extend_from_slice(&[0x1a, 0x00]);
    }
    let typed = raw_status(
        channel.clone(),
        grpc_frame(&millions_of_typed_events),
        TRACEPARENT,
    )
    .await;
    assert_correlated_status(
        &typed,
        Code::InvalidArgument,
        EventAppendReasonCode::InvalidEnvelope,
    );

    let oversized_message = vec![0; 5 * 1024 * 1024 + 1];
    let oversized = raw_status(channel.clone(), grpc_frame(&oversized_message), TRACEPARENT).await;
    assert_correlated_status(
        &oversized,
        Code::ResourceExhausted,
        EventAppendReasonCode::InvalidEnvelope,
    );

    let unimplemented = client
        .register_robot(RegisterRobotRequest::default())
        .await
        .unwrap_err();
    assert_eq!(unimplemented.code(), Code::Unimplemented);
    let raw_unimplemented = raw_status_at(
        channel,
        "/engram.v1.EngramMemoryService/RegisterRobot",
        vec![0xff],
        TRACEPARENT,
    )
    .await;
    assert_eq!(raw_unimplemented.code(), Code::Unimplemented);

    provider.force_flush().unwrap();
    let spans = exporter.get_finished_spans().unwrap();
    assert_eq!(spans.len(), 6);
    assert_eq!(
        spans
            .iter()
            .filter(|span| span.status == SpanStatus::Ok)
            .count(),
        1,
    );
    assert_eq!(
        spans
            .iter()
            .filter(|span| matches!(span.status, SpanStatus::Error { .. }))
            .count(),
        5,
    );
    assert!(spans.iter().any(|span| {
        span_attribute(span, "engram.reason_code")
            == Some(EventAppendReasonCode::BatchHashMismatch.as_str_name())
            && matches!(span.status, SpanStatus::Error { .. })
    }));
    assert!(spans.iter().any(|span| {
        span_attribute(span, "engram.reason_code")
            == Some(EventAppendReasonCode::StorageUnavailable.as_str_name())
            && matches!(span.status, SpanStatus::Error { .. })
    }));
    for span in &spans {
        assert_eq!(span.name, "hub.persist");
        assert_eq!(span.span_context.trace_id().to_string(), TRACE_ID_HEX);
        assert_eq!(span.parent_span_id.to_string(), PARENT_SPAN_ID_HEX);
        let rendered = format!("{:?}", span.attributes);
        assert!(rendered.contains("engram.operation"));
        assert!(rendered.contains("rpc.method"));
        assert!(rendered.contains("rpc.system.name"));
        assert!(!rendered.contains("HOSTILE-SENTINEL"));
    }

    stop_tx.send(()).unwrap();
    server.await.unwrap();

    let edge_grpc = GrpcAppendEvents::for_target(
        Arc::new(AppendEvents::new(RejectingSink)),
        trusted_scope(),
        AppendPersistTarget::Edge,
    );
    let edge_listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let edge_address = edge_listener.local_addr().unwrap();
    let (edge_stop_tx, edge_stop_rx) = oneshot::channel();
    let edge_server = tokio::spawn(async move {
        Server::builder()
            .add_service(edge_grpc.into_server())
            .serve_with_incoming_shutdown(TcpListenerStream::new(edge_listener), async {
                let _ = edge_stop_rx.await;
            })
            .await
            .unwrap();
    });
    let mut edge_client = EngramMemoryServiceClient::connect(format!("http://{edge_address}"))
        .await
        .unwrap();
    edge_client
        .append_events(traced_request(valid_request()))
        .await
        .unwrap();
    edge_stop_tx.send(()).unwrap();
    edge_server.await.unwrap();

    provider.force_flush().unwrap();
    let spans = exporter.get_finished_spans().unwrap();
    assert_eq!(
        spans
            .iter()
            .filter(|span| span.name == "edge.append")
            .count(),
        1,
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn append_events_rejects_work_beyond_the_service_wide_admission_bound_after_cancellation() {
    let _telemetry_guard = TELEMETRY_TEST_LOCK.lock().await;
    let entered = Arc::new(AtomicUsize::new(0));
    let (release, receiver) = watch::channel(false);
    let grpc = GrpcAppendEvents::for_target(
        Arc::new(AppendEvents::new(HoldingSink {
            entered: Arc::clone(&entered),
            release: receiver,
        })),
        trusted_scope(),
        AppendPersistTarget::Edge,
    );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .add_service(grpc.into_server())
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .unwrap();
    });
    let channel = Endpoint::from_shared(format!("http://{address}"))
        .unwrap()
        .connect()
        .await
        .unwrap();

    let mut admitted = Vec::with_capacity(MAX_CONCURRENT_APPEND_CALLS);
    for _ in 0..MAX_CONCURRENT_APPEND_CALLS {
        let mut client = EngramMemoryServiceClient::new(channel.clone());
        admitted.push(tokio::spawn(async move {
            client
                .append_events(traced_request(valid_request()))
                .await
                .unwrap();
        }));
    }
    timeout(Duration::from_secs(2), async {
        while entered.load(Ordering::Acquire) != MAX_CONCURRENT_APPEND_CALLS {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the bounded calls reach the sink");

    for task in admitted {
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;

    let mut overflow = EngramMemoryServiceClient::new(channel);
    let status = timeout(
        Duration::from_secs(1),
        overflow.append_events(traced_request(valid_request())),
    )
    .await
    .expect("overflow is rejected without waiting")
    .unwrap_err();
    assert_correlated_status(
        &status,
        Code::ResourceExhausted,
        EventAppendReasonCode::StorageUnavailable,
    );
    assert_eq!(entered.load(Ordering::Acquire), MAX_CONCURRENT_APPEND_CALLS);

    release.send(true).unwrap();
    stop_tx.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn append_events_times_out_an_incomplete_request_body() {
    let _telemetry_guard = TELEMETRY_TEST_LOCK.lock().await;
    let service = GrpcAppendEvents::for_target(
        Arc::new(AppendEvents::new(RejectingSink)),
        trusted_scope(),
        AppendPersistTarget::Edge,
    )
    .into_server();
    let request = http::Request::builder()
        .method(http::Method::POST)
        .uri("/engram.v1.EngramMemoryService/AppendEvents")
        .header(http::header::CONTENT_TYPE, "application/grpc")
        .header("te", "trailers")
        .header("traceparent", TRACEPARENT)
        .body(PendingBody)
        .unwrap();

    let response = timeout(Duration::from_secs(2), service.oneshot(request))
        .await
        .expect("the ingress deadline responds")
        .unwrap();
    let status = Status::from_header_map(response.headers()).expect("gRPC status is in headers");
    assert_correlated_status(
        &status,
        Code::DeadlineExceeded,
        EventAppendReasonCode::StorageUnavailable,
    );
}

struct PendingBody;

impl http_body::Body for PendingBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        Poll::Pending
    }
}

#[derive(Clone, Copy)]
struct RejectingSink;

impl EventBatchSink for RejectingSink {
    fn append<'a>(
        &'a self,
        _scope: &'a TrustedEventScope,
        _robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        Box::pin(async move {
            let encoded_too_large = event_wires == [vec![0x08, 0x02]];
            Ok(AppendReply {
                results: event_wires
                    .into_iter()
                    .map(|_| AppendEventResult {
                        event_id: None,
                        status: AppendStatus::Rejected,
                        reason: Some(AppendReason::InvalidEnvelope),
                        admission_scope: AppendAdmissionScope::LocalDevelopmentOnly,
                    })
                    .collect(),
                highest_durable_source_sequence: None,
                update_hints: encoded_too_large
                    .then(|| ArtifactVersion {
                        name: "x".repeat(1024 * 1024 + 1),
                        ..ArtifactVersion::default()
                    })
                    .into_iter()
                    .collect(),
                server_time: None,
            })
        })
    }
}

#[derive(Clone)]
struct HoldingSink {
    entered: Arc<AtomicUsize>,
    release: watch::Receiver<bool>,
}

impl EventBatchSink for HoldingSink {
    fn append<'a>(
        &'a self,
        _scope: &'a TrustedEventScope,
        _robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        let entered = Arc::clone(&self.entered);
        let mut release = self.release.clone();
        Box::pin(async move {
            entered.fetch_add(1, Ordering::Release);
            while !*release.borrow() {
                release
                    .changed()
                    .await
                    .map_err(|_| engram_hub::append::AppendError::SinkUnavailable)?;
            }
            Ok(AppendReply {
                results: event_wires
                    .into_iter()
                    .map(|_| AppendEventResult {
                        event_id: None,
                        status: AppendStatus::Rejected,
                        reason: Some(AppendReason::InvalidEnvelope),
                        admission_scope: AppendAdmissionScope::LocalDevelopmentOnly,
                    })
                    .collect(),
                highest_durable_source_sequence: None,
                update_hints: Vec::new(),
                server_time: None,
            })
        })
    }
}

fn valid_request() -> AppendEventsRequest {
    valid_request_with_wire(vec![0x08, 0x01])
}

fn valid_request_with_wire(wire: Vec<u8>) -> AppendEventsRequest {
    let event_wires = vec![wire];
    AppendEventsRequest {
        context: Some(RequestContext {
            principal_id: uuid(PRINCIPAL_ID).as_bytes().to_vec(),
            tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
            site_id: uuid(SITE_ID).as_bytes().to_vec(),
            robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
            purpose: PURPOSE.to_owned(),
            ..RequestContext::default()
        }),
        robot_boot_id: uuid(ROBOT_BOOT_ID).as_bytes().to_vec(),
        compression: Compression::None as i32,
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
        ..AppendEventsRequest::default()
    }
}

fn span_attribute<'a>(span: &'a SpanData, key: &str) -> Option<&'a str> {
    span.attributes.iter().find_map(|attribute| {
        (attribute.key.as_str() == key)
            .then_some(&attribute.value)
            .and_then(|value| match value {
                Value::String(value) => Some(value.as_str()),
                _ => None,
            })
    })
}

fn traced_request(message: AppendEventsRequest) -> Request<AppendEventsRequest> {
    let mut request = Request::new(message);
    request
        .metadata_mut()
        .insert("traceparent", TRACEPARENT.parse().unwrap());
    request
}

async fn raw_status(channel: Channel, frame: Vec<u8>, traceparent: &str) -> Status {
    raw_status_at(
        channel,
        "/engram.v1.EngramMemoryService/AppendEvents",
        frame,
        traceparent,
    )
    .await
}

async fn raw_status_at(channel: Channel, path: &str, frame: Vec<u8>, traceparent: &str) -> Status {
    let request = http::Request::builder()
        .method(http::Method::POST)
        .uri(path)
        .header(http::header::CONTENT_TYPE, "application/grpc")
        .header("te", "trailers")
        .header("traceparent", traceparent)
        .body(tonic::body::Body::new(Full::new(Bytes::from(frame))))
        .unwrap();
    let response = channel.oneshot(request).await.unwrap();
    if let Some(status) = Status::from_header_map(response.headers()) {
        return status;
    }
    let collected = response.into_body().collect().await.unwrap();
    Status::from_header_map(collected.trailers().expect("gRPC status trailers"))
        .expect("gRPC response carries status")
}

fn grpc_frame(message: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(message.len() + 5);
    frame.push(0);
    frame.extend_from_slice(&u32::try_from(message.len()).unwrap().to_be_bytes());
    frame.extend_from_slice(message);
    frame
}

fn assert_correlated_status(status: &Status, code: Code, reason_code: EventAppendReasonCode) {
    assert_eq!(status.code(), code);
    assert_eq!(reason(status), reason_code.as_str_name());
    assert_eq!(
        status
            .metadata()
            .get(APPEND_TRACE_METADATA_KEY)
            .unwrap()
            .to_str()
            .unwrap(),
        TRACE_ID_HEX
    );
}

fn assert_untrusted_trace_status(status: &Status) {
    assert_eq!(status.code(), Code::InvalidArgument);
    assert_eq!(
        reason(status),
        EventAppendReasonCode::InvalidEnvelope.as_str_name()
    );
    assert!(status.metadata().get(APPEND_TRACE_METADATA_KEY).is_none());
}

fn reason(status: &Status) -> &str {
    status
        .metadata()
        .get(APPEND_REASON_METADATA_KEY)
        .unwrap()
        .to_str()
        .unwrap()
}

fn trusted_scope() -> TrustedEventScope {
    TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRINCIPAL_ID),
        uuid(ROBOT_ID),
        PURPOSE,
    )
    .unwrap()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}
