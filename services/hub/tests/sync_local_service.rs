use std::sync::Arc;

use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    sync_message, ArtifactVersion, Compression, EdgeRuntimeBacklog, EdgeRuntimeDegradedMode,
    EdgeRuntimeDegradedSnapshot, EdgeRuntimeDisk, EdgeRuntimeDurableCapturePosture,
    EdgeRuntimeMemoryReadPosture, EdgeRuntimeObservation, EdgeRuntimeObservationStatus,
    EdgeRuntimeOperationalEnvelope, EdgeRuntimeProtectedActionPosture,
    EdgeRuntimeVerificationPosture, EventAppendReasonCode, EventAppendStatus,
    HubDurabilityAuthority, ProtocolVersion, RobotManifest, SyncCursor, SyncEventBatch,
    SyncGoodbye, SyncHeartbeat, SyncHello, SyncMessage,
};
use engram_hub::append::{AppendEvents, AppendFuture, EventBatchSink, TrustedEventScope};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::CompositeEngramMemoryService;
use engram_hub::sync::postgres::LocalSyncScope;
use engram_hub::sync::service::LocalSyncHandler;
use engram_hub::sync::state::{
    operation_digest, BodyKind, Direction, RawSyncMessage, TrustedSyncScope,
};
use prost::Message;
use sha2::{Digest, Sha256};
use tokio::sync::{mpsc, oneshot};
use tokio_postgres::NoTls;
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
use tonic::transport::{Channel, Server};
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const SOURCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const VERSION: &str = "1.0.0-draft.2";
const LEGACY_VERSION: &str = "1.0.0-draft.1";
const PURPOSE: &str = "fixture";
const BATCH_ID: &[u8] = b"generated-client-batch";
const BATCH_HASH_DOMAIN: &[u8] = b"engram.append-events.batch-hash/draft-v1\0";

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered generated-client synchronization scenario"
)]
async fn generated_sync_client_replays_exact_batch_and_closes_cleanly() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let mut external_policy = String::from_utf8(POLICY.to_vec())
        .unwrap()
        .replace("\"policy_epoch\": 1", "\"policy_epoch\": 2")
        .into_bytes();
    assert_ne!(external_policy.as_slice(), POLICY);
    let handler =
        LocalSyncHandler::new(database_url, local_scope(), registrations, &external_policy)
            .try_with_site_artifact_versions(vec![
                ArtifactVersion {
                    name: "schema/zeta".to_owned(),
                    version: "2".to_owned(),
                    content_hash: vec![0x52; 32],
                },
                ArtifactVersion {
                    name: "model/alpha".to_owned(),
                    version: "1".to_owned(),
                    content_hash: vec![0x51; 32],
                },
            ])
            .expect("site artifact snapshot is valid");
    external_policy.clear(); // The handler owns the immutable snapshot, not this producer buffer.
    let (channel, stop, server) = start_server(handler).await;
    let mut client = EngramMemoryServiceClient::new(channel);

    let mut malformed_hello = sync_hello(None);
    malformed_hello.local_artifact_versions[0]
        .content_hash
        .push(0x51);
    let (malformed_sender, malformed_receiver) = mpsc::channel(1);
    malformed_sender
        .send(edge_message(
            b"malformed-hello",
            [0; 16],
            &[],
            BodyKind::Hello,
            malformed_hello,
            sync_message::Body::Hello,
        ))
        .await
        .unwrap();
    drop(malformed_sender);
    let mut malformed_inbound = client
        .synchronize(ReceiverStream::new(malformed_receiver))
        .await
        .unwrap()
        .into_inner();
    assert!(matches!(
        malformed_inbound.message().await.unwrap().unwrap().body,
        Some(sync_message::Body::Error(_))
    ));
    assert!(malformed_inbound.message().await.unwrap().is_none());

    let (admin, admin_connection) = tokio_postgres::connect(&admin_url, NoTls).await.unwrap();
    let admin_connection = tokio::spawn(admin_connection);
    let session_count: i64 = admin
        .query_one("SELECT count(*) FROM engram.hub_sync_sessions", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        session_count, 0,
        "malformed HELLO must fail before any durable session row"
    );
    drop(admin);
    admin_connection.await.unwrap().unwrap();

    let (lost_sender, lost_receiver) = mpsc::channel(4);
    lost_sender
        .send(edge_message(
            b"hello-lost-ack",
            [1; 16],
            &[],
            BodyKind::Hello,
            sync_hello(None),
            sync_message::Body::Hello,
        ))
        .await
        .unwrap();
    let lost_response = client
        .synchronize(ReceiverStream::new(lost_receiver))
        .await
        .unwrap();
    let mut lost_inbound = lost_response.into_inner();
    assert!(
        lost_inbound.message().await.unwrap().is_some(),
        "Hub emits the first committed HelloAck"
    );
    drop(lost_sender);
    drop(lost_inbound);

    let (sender, receiver) = mpsc::channel(4);

    sender
        .send(edge_message(
            b"hello",
            [2; 16],
            &[],
            BodyKind::Hello,
            sync_hello(None),
            sync_message::Body::Hello,
        ))
        .await
        .unwrap();
    let response = client
        .synchronize(ReceiverStream::new(receiver))
        .await
        .unwrap();
    let mut inbound = response.into_inner();

    let hello_reply = inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(&hello_reply, b"hello", BodyKind::HelloAck);
    let session_id = hello_reply.session_id.clone();
    let Some(sync_message::Body::HelloAck(hello_ack)) = hello_reply.body else {
        panic!("Hub must answer Hello with HelloAck");
    };
    assert_eq!(
        hello_ack
            .selected_version
            .as_ref()
            .map(|version| version.canonical_semver.as_str()),
        Some(VERSION)
    );
    assert_eq!(
        hello_ack
            .site_artifact_versions
            .iter()
            .map(|artifact| artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["model/alpha", "schema/zeta"]
    );
    let session = hello_ack.session.expect("HelloAck carries a session");
    assert_eq!(session.session_id, session_id);
    assert_eq!(session.session_epoch, 2);
    assert_eq!(session.tenant_id, uuid(TENANT_ID).as_bytes());
    assert_eq!(session.site_id, uuid(SITE_ID).as_bytes());
    assert_eq!(session.robot_id, uuid(ROBOT_ID).as_bytes());
    assert_eq!(session.robot_boot_id, uuid(ROBOT_BOOT_ID).as_bytes());
    let initial_cursor = hello_ack.resume_cursor.expect("HelloAck carries a cursor");
    assert_eq!(initial_cursor.opaque_token.len(), 32);
    assert_eq!(initial_cursor.checkpoint_receipt_id.len(), 16);
    assert_eq!(
        initial_cursor.durably_resolved_through_source_sequence, None,
        "losing only HelloAck leaves the next epoch operation-free"
    );

    let event_batch = SyncEventBatch {
        batch_id: BATCH_ID.to_vec(),
        compression: Compression::None as i32,
        batch_hash: batch_hash(&[GOLDEN_WIRE]).to_vec(),
        event_wires: vec![GOLDEN_WIRE.to_vec()],
        prior_cursor: Some(initial_cursor.clone()),
        uncompressed_event_bytes: u64::try_from(GOLDEN_WIRE.len()).unwrap(),
        ..SyncEventBatch::default()
    };
    let event_message = edge_message(
        b"event-batch",
        [3; 16],
        &session_id,
        BodyKind::EventBatch,
        event_batch,
        sync_message::Body::EventBatch,
    );
    sender.send(event_message.clone()).await.unwrap();
    let first_reply = inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(&first_reply, b"event-batch", BodyKind::EventAck);
    let Some(sync_message::Body::EventAck(first_ack)) = first_reply.body else {
        panic!("Hub must answer EventBatch with EventAck");
    };
    assert_eq!(first_ack.batch_id, BATCH_ID);
    assert_eq!(first_ack.batch_hash, batch_hash(&[GOLDEN_WIRE]));
    assert_eq!(first_ack.committed_cursor.as_ref(), Some(&initial_cursor));
    let committed_cursor = first_ack
        .committed_cursor
        .clone()
        .expect("EventAck carries the durable cursor");
    assert!(matches!(
        first_ack.sync_results.as_slice(),
        [result]
            if result.input_index == 0
                && result.event_id == uuid(EVENT_ID).as_bytes()
                && result.event_wire_sha256 == Sha256::digest(GOLDEN_WIRE).as_slice()
                && result.status == EventAppendStatus::Accepted as i32
                && result.reason_code == EventAppendReasonCode::Unspecified as i32
                && result.error.is_none()
    ));
    let first_receipt = first_ack.sync_results[0]
        .durability_receipt
        .clone()
        .expect("accepted Event carries a local receipt");
    assert_eq!(first_receipt.operation_id, BATCH_ID);
    assert_eq!(
        first_receipt.object_digest,
        Sha256::digest(GOLDEN_WIRE).as_slice()
    );
    assert_eq!(
        first_receipt.durable_object_ids,
        [uuid(EVENT_ID).as_bytes()]
    );
    assert_eq!(first_receipt.session_id, session_id);
    assert_eq!(
        first_receipt.authority,
        HubDurabilityAuthority::LocalDevelopmentOnly as i32
    );
    assert!(first_receipt.signature.is_none());

    drop(sender);
    drop(inbound);

    let (reconnect_sender, reconnect_receiver) = mpsc::channel(4);
    reconnect_sender
        .send(edge_message(
            b"hello-reconnect",
            [4; 16],
            &[],
            BodyKind::Hello,
            sync_hello(Some(committed_cursor.clone())),
            sync_message::Body::Hello,
        ))
        .await
        .unwrap();
    let reconnect_response = client
        .synchronize(ReceiverStream::new(reconnect_receiver))
        .await
        .unwrap();
    let mut reconnect_inbound = reconnect_response.into_inner();

    let reconnect_hello_reply = reconnect_inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(
        &reconnect_hello_reply,
        b"hello-reconnect",
        BodyKind::HelloAck,
    );
    let reconnect_session_id = reconnect_hello_reply.session_id.clone();
    assert_ne!(reconnect_session_id, session_id);
    let Some(sync_message::Body::HelloAck(reconnect_hello_ack)) = reconnect_hello_reply.body else {
        panic!("Hub must answer reconnect Hello with HelloAck");
    };
    assert_eq!(
        reconnect_hello_ack.resume_cursor.as_ref(),
        Some(&committed_cursor)
    );
    let reconnect_session = reconnect_hello_ack
        .session
        .expect("reconnect HelloAck carries a session");
    assert_eq!(reconnect_session.session_id, reconnect_session_id);
    assert_eq!(reconnect_session.session_epoch, 3);

    let mut reconnect_event_message = event_message;
    reconnect_event_message.session_id = reconnect_session_id.clone();
    reconnect_sender
        .send(reconnect_event_message)
        .await
        .unwrap();
    let replay_reply = reconnect_inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(&replay_reply, b"event-batch", BodyKind::EventAck);
    assert_eq!(replay_reply.session_id, reconnect_session_id);
    let Some(sync_message::Body::EventAck(replay_ack)) = replay_reply.body else {
        panic!("Hub must replay EventAck after reconnect");
    };
    let replay_receipt = replay_ack.sync_results[0]
        .durability_receipt
        .as_ref()
        .expect("replayed Event carries the original local receipt");
    assert_eq!(replay_receipt.receipt_id, first_receipt.receipt_id);
    assert_eq!(replay_receipt.session_id, session_id);
    assert_eq!(
        replay_receipt.encode_to_vec(),
        first_receipt.encode_to_vec(),
        "reconnect replay preserves every persisted receipt field"
    );
    assert_eq!(
        replay_ack.committed_cursor.as_ref(),
        Some(&committed_cursor)
    );
    assert_eq!(
        replay_ack, first_ack,
        "reconnect replay returns the original semantic result"
    );

    reconnect_sender
        .send(edge_message(
            b"heartbeat",
            [5; 16],
            &reconnect_session_id,
            BodyKind::Heartbeat,
            SyncHeartbeat {
                sent_at: Some(prost_types::Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 123,
                }),
                last_local_source_sequence: 7,
                producer_revision: 1,
                runtime_observation: Some(runtime_snapshot()),
                ..SyncHeartbeat::default()
            },
            sync_message::Body::Heartbeat,
        ))
        .await
        .unwrap();

    reconnect_sender
        .send(edge_message(
            b"goodbye",
            [5; 16],
            &reconnect_session_id,
            BodyKind::Goodbye,
            SyncGoodbye {
                safe_reason: "fixture complete".to_owned(),
                clean_shutdown: true,
                producer_revision: 2,
                observed_at: Some(prost_types::Timestamp {
                    seconds: 1_700_000_001,
                    nanos: 0,
                }),
            },
            sync_message::Body::Goodbye,
        ))
        .await
        .unwrap();
    let goodbye_reply = reconnect_inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(&goodbye_reply, b"goodbye", BodyKind::Goodbye);
    assert_eq!(goodbye_reply.session_id, reconnect_session_id);
    assert!(matches!(
        goodbye_reply.body,
        Some(sync_message::Body::Goodbye(SyncGoodbye {
            clean_shutdown: true,
            ..
        }))
    ));
    assert!(reconnect_inbound.message().await.unwrap().is_none());

    drop(reconnect_sender);
    assert_eq!(runtime_observation_count(&admin_url).await, 2);

    let (legacy_sender, legacy_receiver) = mpsc::channel(4);
    legacy_sender
        .send(edge_message(
            b"legacy-hello",
            [6; 16],
            &[],
            BodyKind::Hello,
            sync_hello_for_version(Some(committed_cursor), LEGACY_VERSION),
            sync_message::Body::Hello,
        ))
        .await
        .unwrap();
    let legacy_response = client
        .synchronize(ReceiverStream::new(legacy_receiver))
        .await
        .unwrap();
    let mut legacy_inbound = legacy_response.into_inner();
    let legacy_hello_reply = legacy_inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(&legacy_hello_reply, b"legacy-hello", BodyKind::HelloAck);
    let legacy_session_id = legacy_hello_reply.session_id.clone();
    let Some(sync_message::Body::HelloAck(legacy_hello_ack)) = legacy_hello_reply.body else {
        panic!("Hub must answer legacy Hello with HelloAck");
    };
    assert_eq!(
        legacy_hello_ack
            .selected_version
            .as_ref()
            .map(|version| version.canonical_semver.as_str()),
        Some(LEGACY_VERSION)
    );

    legacy_sender
        .send(edge_message(
            b"legacy-heartbeat",
            [7; 16],
            &legacy_session_id,
            BodyKind::Heartbeat,
            SyncHeartbeat::default(),
            sync_message::Body::Heartbeat,
        ))
        .await
        .unwrap();
    legacy_sender
        .send(edge_message(
            b"legacy-goodbye",
            [8; 16],
            &legacy_session_id,
            BodyKind::Goodbye,
            SyncGoodbye {
                safe_reason: "legacy fixture complete".to_owned(),
                clean_shutdown: true,
                ..SyncGoodbye::default()
            },
            sync_message::Body::Goodbye,
        ))
        .await
        .unwrap();
    let legacy_goodbye_reply = legacy_inbound.message().await.unwrap().unwrap();
    assert_hub_envelope(&legacy_goodbye_reply, b"legacy-goodbye", BodyKind::Goodbye);
    assert!(legacy_inbound.message().await.unwrap().is_none());
    drop(legacy_sender);

    assert_eq!(
        runtime_observation_count(&admin_url).await,
        2,
        "legacy Heartbeat and Goodbye must not create runtime-observation rows"
    );
    stop.send(()).unwrap();
    server.await.unwrap();
}

fn sync_hello(resume_cursor: Option<SyncCursor>) -> SyncHello {
    sync_hello_for_version(resume_cursor, VERSION)
}

fn sync_hello_for_version(resume_cursor: Option<SyncCursor>, protocol_version: &str) -> SyncHello {
    SyncHello {
        robot_manifest: Some(RobotManifest {
            robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
            ..RobotManifest::default()
        }),
        robot_boot_id: uuid(ROBOT_BOOT_ID).as_bytes().to_vec(),
        protocol_versions: vec![ProtocolVersion {
            canonical_semver: protocol_version.to_owned(),
        }],
        local_artifact_versions: vec![ArtifactVersion {
            name: "model/alpha".to_owned(),
            version: "1".to_owned(),
            content_hash: vec![0x51; 32],
        }],
        resume_cursor,
        ..SyncHello::default()
    }
}

async fn runtime_observation_count(database_url: &str) -> i64 {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls).await.unwrap();
    let connection = tokio::spawn(connection);
    let epoch: String = client
        .query_one(
            "SELECT policy_epoch::text FROM engram.site_event_local_policy",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(epoch, "2");
    let count = client
        .query_one(
            "SELECT count(*) FROM engram.hub_sync_runtime_observations",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    drop(client);
    connection.await.unwrap().unwrap();
    count
}

fn runtime_snapshot() -> EdgeRuntimeObservation {
    EdgeRuntimeObservation {
        event_backlog: Some(EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Reported as i32,
            unresolved_count: 2,
            unresolved_bytes: 64,
        }),
        evidence_backlog: Some(EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Reported as i32,
            unresolved_count: 1,
            unresolved_bytes: 32,
        }),
        disk: Some(EdgeRuntimeDisk {
            status: EdgeRuntimeObservationStatus::Reported as i32,
            available_disk_bytes: Some(4096),
        }),
        degraded: Some(EdgeRuntimeDegradedSnapshot {
            mode: EdgeRuntimeDegradedMode::Normal as i32,
            generation: 1,
            reasons: Vec::new(),
            envelope: Some(EdgeRuntimeOperationalEnvelope {
                durable_capture: EdgeRuntimeDurableCapturePosture::NoAdditionalRestriction as i32,
                memory_reads: EdgeRuntimeMemoryReadPosture::NoAdditionalRestriction as i32,
                verification: EdgeRuntimeVerificationPosture::NoAdditionalRestriction as i32,
                protected_actions: EdgeRuntimeProtectedActionPosture::NoAdditionalRestriction
                    as i32,
            }),
        }),
        declared_artifacts: Vec::new(),
    }
}

fn edge_message<M>(
    message_id: &[u8],
    trace_id: [u8; 16],
    session_id: &[u8],
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
) -> SyncMessage
where
    M: Message,
{
    let body_wire = body.encode_to_vec();
    SyncMessage {
        message_id: message_id.to_vec(),
        trace_id: trace_id.to_vec(),
        session_id: session_id.to_vec(),
        operation_digest: operation_digest(kind, &body_wire).to_vec(),
        body: Some(wrap(body)),
        ..SyncMessage::default()
    }
}

fn assert_hub_envelope(message: &SyncMessage, in_reply_to: &[u8], kind: BodyKind) {
    let raw = RawSyncMessage::parse_exact(&message.encode_to_vec(), Direction::HubToEdge)
        .expect("Hub response has a valid exact-wire envelope");
    assert_eq!(
        raw.body_kind(),
        kind,
        "unexpected Hub response: {message:?}"
    );
    assert_eq!(message.in_reply_to_message_id, in_reply_to);
}

fn batch_hash(wires: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(BATCH_HASH_DOMAIN);
    hasher.update(u64::try_from(wires.len()).unwrap().to_be_bytes());
    for wire in wires {
        hasher.update(u64::try_from(wire.len()).unwrap().to_be_bytes());
        hasher.update(wire);
    }
    hasher.finalize().into()
}

async fn start_server(
    handler: LocalSyncHandler,
) -> (Channel, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let fallback = GrpcAppendEvents::new(
        Arc::new(AppendEvents::new(UnusedSink)),
        TrustedEventScope::new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(SOURCE_ACTOR_ID),
            uuid(ROBOT_ID),
            PURPOSE,
        )
        .unwrap(),
    )
    .into_server();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    let service = CompositeEngramMemoryService::new(fallback, handler);
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .add_service(service)
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .unwrap();
    });
    let channel = Channel::from_shared(format!("http://{address}"))
        .unwrap()
        .connect()
        .await
        .unwrap();
    (channel, stop_tx, server)
}

fn local_scope() -> LocalSyncScope {
    LocalSyncScope::try_new(
        TrustedSyncScope::try_new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(ROBOT_ID),
            uuid(ROBOT_BOOT_ID),
        )
        .unwrap(),
        uuid(SOURCE_ACTOR_ID),
        PURPOSE,
    )
    .expect("fixture local Scope is valid")
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

#[derive(Clone, Copy)]
struct UnusedSink;

impl EventBatchSink for UnusedSink {
    fn append<'a>(
        &'a self,
        _scope: &'a TrustedEventScope,
        _robot_boot_id: Uuid,
        _event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        Box::pin(async { Err(engram_hub::append::AppendError::SinkUnavailable) })
    }
}
