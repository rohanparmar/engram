use std::sync::Arc;

use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    AppendEventsRequest, Compression, EventAdmissionScope, EventAppendReasonCode,
    EventAppendStatus, EventEnvelope, RequestContext,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{draft_batch_hash, AppendEvents, TrustedEventScope};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::site_append::SiteEventBatchSink;
use prost::Message;
use tokio::sync::oneshot;
use tokio_postgres::NoTls;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::Server;
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const TAMPERED_WIRE: &[u8] =
    include_bytes!("../../../tests/fixtures/golden_event_tampered_signature.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "fixture";
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered generated-client durability scenario"
)]
async fn generated_grpc_client_appends_exact_golden_wire_to_postgresql_hub() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let scope = trusted_scope();
    let sink = SiteEventBatchSink::open_local_candidate(
        &database_url,
        scope.clone(),
        registrations,
        policy,
    )
    .await
    .expect("PostgreSQL Hub sink opens");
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
    assert!(matches!(
        accepted.results.as_slice(),
        [result]
            if result.event_id == uuid(EVENT_ID).as_bytes()
                && result.status == EventAppendStatus::Accepted as i32
                && result.reason_code == EventAppendReasonCode::Unspecified as i32
                && result.admission_scope == EventAdmissionScope::LocalDevelopmentOnly as i32
    ));
    assert_eq!(
        accepted.highest_durable_source_sequence,
        EventEnvelope::decode(GOLDEN_WIRE)
            .unwrap()
            .source_sequence
            .unwrap()
    );
    assert!(accepted.update_hints.is_empty());
    assert!(accepted.server_time.is_some());

    let duplicate = client
        .append_events(traced(request(GOLDEN_WIRE)))
        .await
        .unwrap()
        .into_inner();
    assert!(matches!(
        duplicate.results.as_slice(),
        [result]
            if result.event_id == uuid(EVENT_ID).as_bytes()
                && result.status == EventAppendStatus::Duplicate as i32
                && result.reason_code == EventAppendReasonCode::Unspecified as i32
    ));

    let rejected = client
        .append_events(traced(request(TAMPERED_WIRE)))
        .await
        .unwrap()
        .into_inner();
    assert!(matches!(
        rejected.results.as_slice(),
        [result]
            if result.event_id == uuid(EVENT_ID).as_bytes()
                && result.status == EventAppendStatus::Rejected as i32
                && result.reason_code
                    == EventAppendReasonCode::IntegrityOrSourceRejected as i32
    ));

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

    let (admin, connection) = tokio_postgres::connect(&admin_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    let row = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.event_admission_records),
                (SELECT count(*) FROM engram.event_projection_outbox),
                (SELECT count(*) FROM engram.event_quarantine)",
            &[],
        )
        .await
        .expect("durable append effects are readable");
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 1);
    assert_eq!(row.get::<_, i64>(2), 1);
    assert_eq!(row.get::<_, i64>(3), 0);
    drop(admin);
    connection_task.await.unwrap().unwrap();

    drop(client);
    stop_tx.send(()).unwrap();
    server.await.unwrap();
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
