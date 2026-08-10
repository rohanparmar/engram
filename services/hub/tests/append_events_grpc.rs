use std::sync::Arc;

use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    AppendEventsRequest, Compression, EventAdmissionScope, EventAppendReasonCode,
    EventAppendStatus, EventEnvelope, RequestContext,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{draft_batch_hash, AppendEvents, EdgeEventBatchSink, TrustedEventScope};
use engram_hub::grpc::events::{GrpcAppendEvents, APPEND_REASON_METADATA_KEY};
use engram_ledger::EdgeLedger;
use prost::Message;
use tokio::sync::oneshot;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::Server;
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const TAMPERED_WIRE: &[u8] =
    include_bytes!("../../../tests/fixtures/golden_event_tampered_signature.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "fixture";
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

#[tokio::test]
#[allow(deprecated)]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered network contract scenario"
)]
async fn generated_grpc_sdk_appends_exact_golden_wire_to_edge() {
    let database = temporary_database();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let sink = EdgeEventBatchSink::new(ledger, vec![evidence_object_schema_registration()], policy)
        .unwrap();
    let scope = trusted_scope();
    let grpc = GrpcAppendEvents::new(Arc::new(AppendEvents::new(sink)), scope);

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
    let mut client = EngramMemoryServiceClient::connect(format!("http://{address}"))
        .await
        .unwrap();

    let accepted = client
        .append_events(traced(request(GOLDEN_WIRE)))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(accepted.results.len(), 1);
    assert_eq!(
        accepted.results[0].status,
        EventAppendStatus::Accepted as i32
    );
    assert_eq!(
        accepted.results[0].admission_scope,
        EventAdmissionScope::LocalDevelopmentOnly as i32
    );
    assert_eq!(
        accepted.highest_durable_source_sequence,
        EventEnvelope::decode(GOLDEN_WIRE)
            .unwrap()
            .source_sequence
            .unwrap()
    );
    assert!(accepted.server_time.is_some());

    let duplicate = client
        .append_events(traced(request(GOLDEN_WIRE)))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(
        duplicate.results[0].status,
        EventAppendStatus::Duplicate as i32
    );

    let rejected = client
        .append_events(traced(request(TAMPERED_WIRE)))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(
        rejected.results[0].status,
        EventAppendStatus::Rejected as i32
    );
    assert_eq!(
        rejected.results[0].reason_code,
        EventAppendReasonCode::IntegrityOrSourceRejected as i32
    );

    let mut wrong_boot = EventEnvelope::decode(TAMPERED_WIRE).unwrap();
    wrong_boot.robot_boot_id = uuid(PRINCIPAL_ID).as_bytes().to_vec();
    let rejected_before_scope_disclosure = client
        .append_events(traced(request(&wrong_boot.encode_to_vec())))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(
        rejected_before_scope_disclosure.results[0].reason_code,
        EventAppendReasonCode::IntegrityOrSourceRejected as i32
    );

    let mut typed = request(GOLDEN_WIRE);
    typed.events = vec![EventEnvelope::decode(GOLDEN_WIRE).unwrap()];
    assert_status(
        &client.append_events(traced(typed)).await.unwrap_err(),
        tonic::Code::InvalidArgument,
        EventAppendReasonCode::InvalidEnvelope,
    );

    let mut bad_hash = request(GOLDEN_WIRE);
    bad_hash.batch_hash = vec![0; 32];
    assert_status(
        &client.append_events(traced(bad_hash)).await.unwrap_err(),
        tonic::Code::InvalidArgument,
        EventAppendReasonCode::BatchHashMismatch,
    );

    let mut delegated = request(GOLDEN_WIRE);
    delegated.context.as_mut().unwrap().on_behalf_of_id = uuid(PRINCIPAL_ID).as_bytes().to_vec();
    assert_status(
        &client.append_events(traced(delegated)).await.unwrap_err(),
        tonic::Code::PermissionDenied,
        EventAppendReasonCode::ScopeMismatch,
    );

    stop_tx.send(()).unwrap();
    server.await.unwrap();
    remove_database(&database);
}

#[allow(deprecated)]
fn request(wire: &[u8]) -> AppendEventsRequest {
    let event_wires = vec![wire.to_vec()];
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
        events: Vec::new(),
        compression: Compression::None as i32,
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
    }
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

fn traced(message: AppendEventsRequest) -> tonic::Request<AppendEventsRequest> {
    let mut request = tonic::Request::new(message);
    request
        .metadata_mut()
        .insert("traceparent", TRACEPARENT.parse().unwrap());
    request
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn assert_status(status: &tonic::Status, code: tonic::Code, reason: EventAppendReasonCode) {
    assert_eq!(status.code(), code);
    assert_eq!(
        status
            .metadata()
            .get(APPEND_REASON_METADATA_KEY)
            .unwrap()
            .to_str()
            .unwrap(),
        reason.as_str_name(),
    );
}

fn temporary_database() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("engram-m1-006-grpc-{}.sqlite", std::process::id()))
}

fn remove_database(path: &std::path::Path) {
    for suffix in ["", "-shm", "-wal"] {
        let candidate = std::path::PathBuf::from(format!("{}{suffix}", path.display()));
        let _ = std::fs::remove_file(candidate);
    }
}
