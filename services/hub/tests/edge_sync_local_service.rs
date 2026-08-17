#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use ed25519_dalek::SigningKey;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    sync_message, ArtifactVersion, EventEnvelope, EvidenceKind, HubDurabilityReceipt,
    ProtocolVersion, SyncCursor, SyncHeartbeat, SyncHelloAck, SyncMessage, SyncSession,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_edge::outbox::{EventAcknowledgement, EventOutbox};
use engram_edge::sync::protocol::{
    build_hello, validate_event_ack, validate_hello_ack, LocalEventResultStatus,
    LocalSyncScope as EdgeLocalSyncScope,
};
use engram_edge::sync::store::{BatchIdentity, EdgeSyncStore, LocalSyncPeerId, PendingEventBatch};
use engram_edge::sync::{
    synchronize_local_events_until_idle, EvidenceUploadConfig, LocalSyncConfig, LocalSyncError,
    WorkloadTlsClientConfig,
};
use engram_hub::append::{AppendEvents, AppendFuture, EventBatchSink, TrustedEventScope};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::{
    CompositeEngramMemoryService, ExactSyncMessage, RawSyncHandler, RawSyncHandlerFuture,
    RawSyncOutcome, RawSyncStreamContext, RawSyncStreamHandler,
};
use engram_hub::http::evidence_upload::router as evidence_upload_router;
use engram_hub::sync::postgres::LocalSyncScope as HubLocalSyncScope;
use engram_hub::sync::service::{
    LocalBackpressureProfile, LocalEvidenceSyncProfile, LocalSyncHandler,
};
use engram_hub::sync::state::TrustedSyncScope;
use engram_hub::sync::workload_identity::AuthenticatedSyncHandler;
use engram_identity::{
    CertificateWorkloadAuthorizer, RobotWorkloadScope, WorkloadRegistration, WorkloadRevocations,
};
use engram_ledger::{EdgeLedger, LocalCandidateAppendOutcome};
use engram_mcap_adapter::IndexLimits;
use engram_version::BuildInfo;
use prost::Message;
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose, SanType,
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use time::{Duration as CertificateDuration, OffsetDateTime};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{timeout, Duration};
use tokio_postgres::NoTls;
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
use tonic::transport::{Certificate, ClientTlsConfig, Endpoint, Identity, Server, ServerTlsConfig};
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
const PEER_ID: &str = "01989abc-0000-7000-8000-000000000007";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000008";
const CONTROL_REQUEST_ID: &str = "01989abc-0000-7000-8000-000000000009";
const BOOTSTRAP_EVIDENCE_ID: &str = "01989abc-0000-7000-8000-00000000000a";
const CONTROLLED_EVENT_ID: &str = "01989abc-0000-7000-8000-00000000000b";
const LEGACY_VERSION: &str = "1.0.0-draft.1";
const PURPOSE: &str = "fixture";
const CONTIGUOUS_SOURCE_SEQUENCE: &str = "0";
const ROBOT_SPIFFE_ID: &str = "spiffe://engram.example/robot/fixture";
const EVIDENCE_UPLOAD_CAPABILITY: &str = "local-evidence-upload-capability-0001";
const MCAP_FIXTURE: &[u8] =
    include_bytes!("../../../adapters/mcap/fixtures/synthetic-two-channel.mcap");
// Public RFC 8032 Ed25519 test-vector-1 seed already used by the canonical
// repository fixture generator in crates/engram-core/tests/integrity.rs.
const TEST_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);

#[tokio::test]
async fn stalled_hello_ack_is_bounded_and_preserves_edge_sync_state() {
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    seed_edge_ledger(&ledger_path, &signed_contiguous_golden_event());
    let durable_before = edge_sync_row_counts(&ledger_path);
    assert_eq!(durable_before, [0; 5]);

    let handled = Arc::new(AtomicU64::new(0));
    let (endpoint, stop, server) = start_server(StalledHandler {
        handled: Arc::clone(&handled),
    })
    .await;
    let config = LocalSyncConfig::try_new(endpoint, uuid(PEER_ID).into_bytes(), edge_scope())
        .expect("loopback stalled-peer configuration is valid");
    let started = Instant::now();
    let result = timeout(
        Duration::from_secs(12),
        synchronize_local_events_until_idle(&ledger_path, config),
    )
    .await
    .expect("the public Edge client enforces its own protocol deadline");
    let elapsed = started.elapsed();

    assert_eq!(result, Err(LocalSyncError::Transport));
    assert!(
        elapsed >= Duration::from_secs(9) && elapsed < Duration::from_secs(12),
        "the real stalled stream must end at the ten-second protocol deadline"
    );
    assert_eq!(handled.load(Ordering::SeqCst), 1);
    assert_eq!(edge_sync_row_counts(&ledger_path), durable_before);

    stop.send(())
        .expect("stalled server stop receiver remains open");
    server.await.expect("stalled server task joins");
}

#[tokio::test]
async fn malformed_hello_ack_does_not_install_an_edge_cursor() {
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    seed_edge_ledger(&ledger_path, &signed_contiguous_golden_event());
    assert_eq!(edge_sync_row_counts(&ledger_path), [0; 5]);

    let (endpoint, stop, server) = start_server(MalformedHelloAckHandler).await;
    let config = LocalSyncConfig::try_new(endpoint, uuid(PEER_ID).into_bytes(), edge_scope())
        .expect("loopback malformed-peer configuration is valid");

    assert_eq!(
        synchronize_local_events_until_idle(&ledger_path, config).await,
        Err(LocalSyncError::Protocol)
    );
    assert_eq!(
        edge_sync_row_counts(&ledger_path),
        [0; 5],
        "a malformed HELLO_ACK cannot install even the initial cursor"
    );

    stop.send(())
        .expect("malformed peer stop receiver remains open");
    server.await.expect("malformed peer server task joins");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn workload_certificate_rotation_preserves_edge_and_hub_sync_state() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    seed_edge_ledger(&ledger_path, &signed_contiguous_golden_event());
    for source_sequence in 1..=65 {
        seed_edge_ledger(
            &ledger_path,
            &signed_contiguous_event(source_sequence, Uuid::now_v7()),
        );
    }

    let pki = WorkloadTestPki::new();
    let certificate_path = temporary.path().join("robot-svid.pem");
    let private_key_path = temporary.path().join("robot-svid-key.pem");
    let ca_path = temporary.path().join("bundle.pem");
    fs::write(&ca_path, &pki.ca_pem).expect("test trust bundle is written");
    write_identity(&certificate_path, &private_key_path, &pki.client);

    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let backpressure = LocalBackpressureProfile::try_reduce_event_batch(
        1,
        chrono::Duration::seconds(5),
        "workload-authenticated test ingress pressure",
    )
    .expect("local backpressure profile is bounded");
    let handler = LocalSyncHandler::new(database_url.clone(), hub_scope(), registrations, POLICY)
        .with_local_backpressure(backpressure.clone());
    let (endpoint, stop, server) = start_mtls_server(handler, &pki.server, &pki.ca_pem).await;
    let first = synchronize_local_events_until_idle(
        &ledger_path,
        mtls_edge_config(endpoint, &certificate_path, &private_key_path, &ca_path),
    )
    .await
    .expect("first workload-authenticated sync completes");
    assert_eq!(first.batches_applied, 3);
    assert_eq!(first.events_resolved, 66);
    assert_eq!(first.backpressure_directives_applied, 1);
    let durable_before_rotation = edge_sync_facts(&ledger_path);
    stop.send(()).unwrap();
    server.await.unwrap();

    let rotated_client = pki.issue_client();
    let rotated_server = pki.issue_server();
    assert_ne!(rotated_client.cert_pem, pki.client.cert_pem);
    assert_ne!(rotated_server.cert_pem, pki.server.cert_pem);
    write_identity(&certificate_path, &private_key_path, &rotated_client);
    let handler = LocalSyncHandler::new(database_url, hub_scope(), registrations, POLICY)
        .with_local_backpressure(backpressure);
    let (endpoint, stop, server) = start_mtls_server(handler, &rotated_server, &pki.ca_pem).await;
    let after_rotation = synchronize_local_events_until_idle(
        &ledger_path,
        mtls_edge_config(endpoint, &certificate_path, &private_key_path, &ca_path),
    )
    .await
    .expect("rotated workload credentials reconnect from durable state");
    assert_eq!(after_rotation.batches_applied, 0);
    assert_eq!(after_rotation.events_resolved, 0);
    assert_eq!(after_rotation.backpressure_directives_applied, 1);
    assert_eq!(edge_sync_facts(&ledger_path), durable_before_rotation);
    assert_eq!(hub_rotation_counts(&admin_url).await, (66, 3, 66, 2));

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered lost-Ack synchronization acceptance scenario"
)]
async fn edge_client_replays_pending_batch_after_lost_ack_without_duplicate_effect() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    let event_wire = signed_contiguous_golden_event();
    seed_edge_ledger(&ledger_path, &event_wire);

    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let plaintext_backpressure = LocalBackpressureProfile::try_reduce_event_batch(
        1,
        chrono::Duration::seconds(5),
        "configured but forbidden on plaintext",
    )
    .expect("bounded local backpressure profile");
    let handler = LocalSyncHandler::new(database_url, hub_scope(), registrations, POLICY)
        .with_local_backpressure(plaintext_backpressure)
        .try_with_site_artifact_versions(site_artifacts())
        .expect("site artifact snapshot is valid");
    let (endpoint, stop, server) = start_server(handler).await;
    let scope = edge_scope();
    let peer_id = uuid(PEER_ID).into_bytes();
    let config = LocalSyncConfig::try_new(endpoint.clone(), peer_id, scope)
        .expect("loopback local sync configuration is valid")
        .try_with_local_artifact_versions(vec![site_artifacts()[0].clone()])
        .expect("local artifact assertion is valid");

    let lost = timeout(
        Duration::from_secs(10),
        commit_hub_event_and_drop_ack(&ledger_path, &endpoint, scope, peer_id),
    )
    .await
    .expect("lost-Ack setup stays bounded");
    assert_ne!(lost.initial_cursor, lost.committed_cursor);
    assert_eq!(
        lost.committed_cursor
            .durably_resolved_through_source_sequence,
        Some(0)
    );

    let replay = timeout(
        Duration::from_secs(10),
        synchronize_local_events_until_idle(&ledger_path, config.clone()),
    )
    .await
    .expect("lost-Ack reconnect stays bounded")
    .expect("pending Event operation replays after the lost Ack");
    assert_eq!(replay.batches_applied, 1);
    assert_eq!(replay.events_resolved, 1);
    assert_eq!(replay.backpressure_directives_applied, 0);
    assert_eq!(replay.artifact_update_hints, site_artifacts());
    let first = edge_sync_facts(&ledger_path);
    assert_eq!(first.operation_count, 1);
    assert_eq!(first.ack_count, 1);
    assert_eq!(first.result_count, 1);
    assert_eq!(first.result_status, "ACCEPTED");
    assert_eq!(first.result_authority, "LOCAL_DEVELOPMENT_ONLY");
    assert_eq!(first.pending_operation_count, 0);
    assert_eq!(
        first.resolved_source_sequence.as_deref(),
        Some("00000000000000000000")
    );
    assert_eq!(
        first.cursor_token.as_slice(),
        lost.committed_cursor.opaque_token.as_slice()
    );
    assert_eq!(first.message_id, lost.pending.message_id());
    assert_eq!(first.trace_id, lost.pending.trace_id());
    assert_eq!(first.operation_digest, lost.pending.operation_digest());
    assert_eq!(first.batch_id, lost.pending.batch_id());
    assert_eq!(first.batch_hash, lost.pending.batch_hash());
    assert_eq!(
        first.canonical_batch_body,
        lost.pending.canonical_body_bytes()
    );
    assert_eq!(first.original_session_id, lost.original_session_id);
    assert_eq!(first.result_receipt_id, lost.receipt_id);
    assert_eq!(first.outbox_receipt_id, first.result_receipt_id);
    assert!(!first.canonical_receipt_bytes.is_empty());

    let outbox = EventOutbox::open(&ledger_path).expect("migrated Edge outbox reopens");
    let milestones = outbox
        .milestones(uuid(EVENT_ID).into_bytes())
        .expect("golden Event remains in the outbox");
    assert_eq!(
        milestones.acknowledgement,
        EventAcknowledgement::LocalDevelopmentOnly
    );
    assert!(!milestones.reclaimable);

    let idle = timeout(
        Duration::from_secs(10),
        synchronize_local_events_until_idle(&ledger_path, config),
    )
    .await
    .expect("reconnect local sync run stays bounded")
    .expect("reconnect resumes from the persisted cursor and closes idle");
    assert_eq!(idle.batches_applied, 0);
    assert_eq!(idle.events_resolved, 0);
    assert_eq!(idle.backpressure_directives_applied, 0);
    assert_eq!(idle.artifact_update_hints, site_artifacts());
    let second = edge_sync_facts(&ledger_path);
    assert_eq!(
        second, first,
        "idle reconnect creates no duplicate Edge effect"
    );

    let hub = hub_sync_facts(&admin_url).await;
    assert_eq!(hub.event_count, 1);
    assert_eq!(hub.operation_count, 1);
    assert_eq!(hub.result_count, 1);
    assert_eq!(hub.session_count, 3);
    assert_eq!(hub.cursor_token, second.cursor_token);
    assert_eq!(hub.cursor_receipt_id, second.cursor_receipt_id);
    assert_eq!(hub.applied_session_id, second.original_session_id);
    assert_eq!(hub.message_id, second.message_id);
    assert_eq!(hub.operation_digest, second.operation_digest);
    assert_eq!(hub.batch_id, second.batch_id);
    assert_eq!(hub.batch_hash, second.batch_hash);
    assert_eq!(
        hub.replay_presented_cursor.as_slice(),
        lost.initial_cursor.opaque_token.as_slice()
    );
    assert_eq!(hub.idle_presented_cursor, second.cursor_token);
    assert_ne!(hub.active_session_id, hub.applied_session_id);
    assert_eq!(
        hub.resolved_source_sequence.as_deref(),
        Some(CONTIGUOUS_SOURCE_SEQUENCE)
    );
    assert_eq!(
        hub.durable_watermark.as_deref(),
        Some(CONTIGUOUS_SOURCE_SEQUENCE)
    );

    stop.send(()).expect("local Hub stop receiver remains open");
    server.await.expect("local Hub server task joins");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered mTLS Evidence pause, transfer, and reconnect acceptance scenario"
)]
async fn edge_client_transfers_exact_mcap_and_reconnects_without_duplicate_effect() {
    edge_client_transfers_exact_mcap_with_purpose(PURPOSE).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered authenticated durable Pause, Ack, and Evidence acceptance scenario"
)]
async fn edge_client_applies_committed_pause_and_persists_ack() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    let edge_evidence_root = temporary.path().join("edge-evidence");
    let hub_evidence_root = temporary.path().join("hub-evidence");
    fs::create_dir(&edge_evidence_root).expect("Edge Evidence root is created");
    fs::create_dir(edge_evidence_root.join("objects"))
        .expect("server-owned Edge object directory is created");
    fs::create_dir(&hub_evidence_root).expect("Hub Evidence root is created");
    fs::write(
        edge_evidence_root.join(format!("objects/{}.mcap", uuid(EVIDENCE_ID))),
        MCAP_FIXTURE,
    )
    .expect("exact Edge MCAP fixture is written at the server-owned locator");
    seed_edge_ledger(&ledger_path, &signed_control_bootstrap_event());

    let pki = WorkloadTestPki::new();
    let certificate_path = temporary.path().join("robot-svid.pem");
    let private_key_path = temporary.path().join("robot-svid-key.pem");
    let ca_path = temporary.path().join("bundle.pem");
    fs::write(&ca_path, &pki.ca_pem).expect("test trust bundle is written");
    write_identity(&certificate_path, &private_key_path, &pki.client);

    let upload_router = evidence_upload_router(
        database_url.clone(),
        hub_scope(),
        &hub_evidence_root,
        evidence_limits(),
    )
    .expect("local Evidence upload router is valid");
    let (upload_origin, stop_http, http_server) = start_http_server(upload_router).await;
    let evidence_profile =
        LocalEvidenceSyncProfile::try_new(&upload_origin, EVIDENCE_UPLOAD_CAPABILITY)
            .expect("local Evidence sync profile is valid");
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let handler = LocalSyncHandler::new(database_url.clone(), hub_scope(), registrations, POLICY)
        .with_local_evidence(evidence_profile);
    let (endpoint, stop_grpc, grpc_server) =
        start_mtls_server(handler, &pki.server, &pki.ca_pem).await;
    let config = mtls_edge_config(endpoint, &certificate_path, &private_key_path, &ca_path)
        .with_evidence_upload(
            EvidenceUploadConfig::try_new(
                edge_evidence_root,
                EVIDENCE_UPLOAD_CAPABILITY.to_owned(),
                &upload_origin,
            )
            .expect("local Edge Evidence upload configuration is valid"),
        );

    let bootstrap = synchronize_local_events_until_idle(&ledger_path, config.clone())
        .await
        .expect("the authenticated stream establishes a durable head");
    assert_eq!(bootstrap.events_resolved, 1);
    assert_eq!(bootstrap.backpressure_directives_applied, 0);

    admit_sync_pause(
        &database_url,
        uuid(CONTROL_REQUEST_ID),
        "pause new Evidence selection for operator inspection",
        500,
    )
    .await;
    seed_edge_mcap_evidence_at(&ledger_path, 1);

    let started = Instant::now();
    let controlled_result = timeout(
        Duration::from_secs(15),
        synchronize_local_events_until_idle(&ledger_path, config.clone()),
    )
    .await
    .expect("durable Pause and Evidence transfer stay bounded");
    let controlled =
        controlled_result.expect("durable Pause applies and exact MCAP becomes durable");
    assert_eq!(controlled.events_resolved, 1);
    assert_eq!(controlled.evidence_uploaded, 1);
    assert_eq!(controlled.evidence_durable, 1);
    assert_eq!(controlled.backpressure_directives_applied, 1);
    assert!(
        started.elapsed() >= Duration::from_millis(250),
        "new Evidence selection waits for the committed operator Pause"
    );

    let outcomes = pause_outcomes(&admin_url, uuid(CONTROL_REQUEST_ID)).await;
    assert_eq!(
        outcomes
            .iter()
            .map(|fact| fact.status.as_str())
            .collect::<Vec<_>>(),
        ["DISPATCHED", "APPLIED"]
    );
    assert_eq!(outcomes[0].trace_id, outcomes[1].trace_id);
    assert_eq!(outcomes[0].session_id, outcomes[1].session_id);
    assert_eq!(outcomes[0].session_epoch, outcomes[1].session_epoch);
    assert_eq!(outcomes[0].directive_id, outcomes[1].directive_id);
    assert_eq!(outcomes[0].directive_revision.as_deref(), Some("1"));
    assert_eq!(outcomes[1].directive_revision.as_deref(), Some("1"));
    assert!(outcomes[0].ack_message_id.is_none());
    assert!(outcomes[0].ack_operation_digest.is_none());
    assert!(outcomes[1]
        .ack_message_id
        .is_some_and(|value| value.get_version_num() == 7));
    assert_eq!(
        outcomes[1].ack_operation_digest.as_deref().map(<[u8]>::len),
        Some(32)
    );

    let idle = synchronize_local_events_until_idle(&ledger_path, config)
        .await
        .expect("an idle reconnect cannot redispatch the completed command");
    assert_eq!(idle.backpressure_directives_applied, 0);
    assert_eq!(
        pause_outcomes(&admin_url, uuid(CONTROL_REQUEST_ID)).await,
        outcomes
    );

    stop_grpc.send(()).expect("gRPC stop receiver remains open");
    grpc_server.await.expect("gRPC server joins");
    stop_http.send(()).expect("HTTP stop receiver remains open");
    http_server.await.expect("HTTP server joins");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered legacy mTLS negotiation and non-dispatch acceptance scenario"
)]
async fn legacy_sync_version_leaves_pause_pending_without_dispatch() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    seed_edge_ledger(&ledger_path, &signed_control_bootstrap_event());

    let pki = WorkloadTestPki::new();
    let certificate_path = temporary.path().join("robot-svid.pem");
    let private_key_path = temporary.path().join("robot-svid-key.pem");
    let ca_path = temporary.path().join("bundle.pem");
    fs::write(&ca_path, &pki.ca_pem).expect("test trust bundle is written");
    write_identity(&certificate_path, &private_key_path, &pki.client);
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let evidence_profile =
        LocalEvidenceSyncProfile::try_new("http://127.0.0.1:1", EVIDENCE_UPLOAD_CAPABILITY)
            .expect("unused loopback Evidence capability is valid");
    let handler = LocalSyncHandler::new(database_url.clone(), hub_scope(), registrations, POLICY)
        .with_local_evidence(evidence_profile);
    let (endpoint, stop_grpc, grpc_server) =
        start_mtls_server(handler, &pki.server, &pki.ca_pem).await;
    let config = mtls_edge_config(
        endpoint.clone(),
        &certificate_path,
        &private_key_path,
        &ca_path,
    );
    synchronize_local_events_until_idle(&ledger_path, config)
        .await
        .expect("bootstrap sync establishes the resumable durable head");
    admit_sync_pause(
        &database_url,
        uuid(CONTROL_REQUEST_ID),
        "remain pending on a legacy negotiated stream",
        5_000,
    )
    .await;

    let store = EdgeSyncStore::open(
        &ledger_path,
        LocalSyncPeerId::try_new(uuid(PEER_ID).into_bytes()).expect("fixture peer is valid"),
    )
    .expect("Edge sync store reopens for legacy resume");
    let resume_cursor = store
        .resume_state(&edge_scope())
        .expect("Edge resume state is readable")
        .expect("bootstrap installed a cursor")
        .cursor()
        .proto()
        .clone();
    let offered_versions = vec![LEGACY_VERSION.to_owned()];
    let hello = build_hello(
        &edge_scope(),
        &offered_versions,
        Some(resume_cursor.clone()),
        Uuid::now_v7().into_bytes(),
        Uuid::now_v7().into_bytes(),
    )
    .expect("legacy resume Hello is valid");
    let channel = Endpoint::from_shared(endpoint)
        .expect("mTLS endpoint is valid")
        .tls_config(
            ClientTlsConfig::new()
                .identity(Identity::from_pem(
                    fs::read(&certificate_path).expect("client certificate is readable"),
                    fs::read(&private_key_path).expect("client private key is readable"),
                ))
                .ca_certificate(Certificate::from_pem(
                    fs::read(&ca_path).expect("trust bundle is readable"),
                ))
                .domain_name("localhost"),
        )
        .expect("mTLS client configuration is valid")
        .connect()
        .await
        .expect("generated legacy client connects over mTLS");
    let mut client = EngramMemoryServiceClient::new(channel);
    let (outbound, receiver) = mpsc::channel(4);
    outbound
        .send(hello.clone())
        .await
        .expect("legacy Hello enters the stream");
    let mut inbound = client
        .synchronize(ReceiverStream::new(receiver))
        .await
        .expect("legacy bidirectional stream opens")
        .into_inner();
    let hello_response = next_sync_message(&mut inbound).await;
    let hello_ack = validate_hello_ack(
        &edge_scope(),
        &offered_versions,
        Some(&resume_cursor),
        false,
        &hello,
        &hello_response,
    )
    .expect("legacy Hello acknowledgement validates");
    assert_eq!(hello_ack.selected_version(), LEGACY_VERSION);

    let heartbeat = SyncHeartbeat {
        last_local_source_sequence: 0,
        cursor: Some(hello_ack.cursor().clone()),
        ..SyncHeartbeat::default()
    };
    let heartbeat_wire = heartbeat.encode_to_vec();
    outbound
        .send(SyncMessage {
            message_id: Uuid::now_v7().as_bytes().to_vec(),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            session_id: hello_ack.session_id().to_vec(),
            in_reply_to_message_id: Vec::new(),
            operation_digest: engram_core::sync::operation_digest(16, &heartbeat_wire).to_vec(),
            body: Some(sync_message::Body::Heartbeat(heartbeat)),
        })
        .await
        .expect("legacy Heartbeat enters the stream");
    assert!(
        timeout(Duration::from_millis(250), inbound.message())
            .await
            .is_err(),
        "an unsupported version must emit no operator directive"
    );
    assert!(pause_outcomes(&admin_url, uuid(CONTROL_REQUEST_ID))
        .await
        .is_empty());

    drop(outbound);
    stop_grpc.send(()).expect("gRPC stop receiver remains open");
    grpc_server.await.expect("gRPC server joins");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn wildcard_sync_client_transfers_event_and_evidence_without_runtime_observation() {
    edge_client_transfers_exact_mcap_with_purpose("*").await;
}

#[allow(
    clippy::too_many_lines,
    reason = "one ordered mTLS Evidence pause, transfer, and reconnect acceptance scenario"
)]
async fn edge_client_transfers_exact_mcap_with_purpose(purpose: &str) {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let temporary = TempDir::new();
    let ledger_path = temporary.path().join("edge.sqlite3");
    let edge_evidence_root = temporary.path().join("edge-evidence");
    let hub_evidence_root = temporary.path().join("hub-evidence");
    fs::create_dir(&edge_evidence_root).expect("Edge Evidence root is created");
    fs::create_dir(edge_evidence_root.join("objects"))
        .expect("server-owned Edge object directory is created");
    fs::create_dir(&hub_evidence_root).expect("Hub Evidence root is created");
    fs::write(
        edge_evidence_root.join(format!("objects/{}.mcap", uuid(EVIDENCE_ID))),
        MCAP_FIXTURE,
    )
    .expect("exact Edge MCAP fixture is written at the server-owned locator");
    seed_edge_mcap_evidence(&ledger_path);
    let hub_scope = hub_scope_with_purpose(purpose);

    let pki = WorkloadTestPki::new();
    let certificate_path = temporary.path().join("robot-svid.pem");
    let private_key_path = temporary.path().join("robot-svid-key.pem");
    let ca_path = temporary.path().join("bundle.pem");
    fs::write(&ca_path, &pki.ca_pem).expect("test trust bundle is written");
    write_identity(&certificate_path, &private_key_path, &pki.client);

    let upload_router = evidence_upload_router(
        database_url.clone(),
        hub_scope.clone(),
        &hub_evidence_root,
        evidence_limits(),
    )
    .expect("local Evidence upload router is valid");
    let (upload_origin, stop_http, http_server) = start_http_server(upload_router).await;
    let evidence_profile =
        LocalEvidenceSyncProfile::try_new(&upload_origin, EVIDENCE_UPLOAD_CAPABILITY)
            .expect("local Evidence sync profile is valid");
    let backpressure = LocalBackpressureProfile::try_pause_evidence(
        chrono::Duration::milliseconds(200),
        "workload-authenticated Evidence ingress pressure",
    )
    .expect("local Evidence pause is bounded");
    let registrations = Box::leak(Box::new([evidence_object_schema_registration()]));
    let handler = LocalSyncHandler::new(database_url, hub_scope, registrations, POLICY)
        .with_local_evidence(evidence_profile)
        .with_local_backpressure(backpressure);
    let (endpoint, stop_grpc, grpc_server) =
        start_mtls_server(handler, &pki.server, &pki.ca_pem).await;
    let config = mtls_edge_config(endpoint, &certificate_path, &private_key_path, &ca_path)
        .with_evidence_upload(
            EvidenceUploadConfig::try_new(
                edge_evidence_root,
                EVIDENCE_UPLOAD_CAPABILITY.to_owned(),
                &upload_origin,
            )
            .expect("local Edge Evidence upload configuration is valid"),
        );

    let started = Instant::now();
    let first = timeout(
        Duration::from_secs(15),
        synchronize_local_events_until_idle(&ledger_path, config.clone()),
    )
    .await
    .expect("Evidence transfer stays bounded")
    .expect("exact MCAP transfers and receives local durability");
    assert_eq!(first.batches_applied, 1);
    assert_eq!(first.events_resolved, 1);
    assert_eq!(first.evidence_uploaded, 1);
    assert_eq!(first.evidence_durable, 1);
    assert_eq!(first.backpressure_directives_applied, 1);
    assert!(
        started.elapsed() >= Duration::from_millis(150),
        "new Evidence selection waits for the authenticated pause to expire"
    );
    assert_eq!(
        fs::read(hub_evidence_root.join(format!("{}.mcap", uuid(EVIDENCE_ID))))
            .expect("Hub Evidence object is durable"),
        MCAP_FIXTURE
    );
    assert_eq!(edge_evidence_milestones(&ledger_path), (true, true));
    assert_eq!(hub_evidence_counts(&admin_url).await, (1, 1, 1, 1));
    if purpose == "*" {
        assert_eq!(
            hub_selected_protocol_versions(&admin_url).await,
            [LEGACY_VERSION.to_owned()]
        );
        assert_eq!(runtime_observation_count(&admin_url).await, 0);
    }

    let lost_ack_ledger_path = temporary.path().join("edge-lost-ack.sqlite3");
    seed_edge_evidence(&lost_ack_ledger_path);
    copy_edge_sync_head(&ledger_path, &lost_ack_ledger_path);
    let recovered = timeout(
        Duration::from_secs(10),
        synchronize_local_events_until_idle(&lost_ack_ledger_path, config.clone()),
    )
    .await
    .expect("lost Evidence Ack recovery stays bounded")
    .expect("re-manifest recovers the existing Hub durability receipt");
    assert_eq!(recovered.evidence_uploaded, 0);
    assert_eq!(recovered.evidence_durable, 1);
    assert_eq!(
        edge_evidence_milestones(&lost_ack_ledger_path),
        (false, true)
    );
    assert_eq!(hub_evidence_counts(&admin_url).await, (1, 1, 1, 1));

    let replay = timeout(
        Duration::from_secs(10),
        synchronize_local_events_until_idle(&ledger_path, config),
    )
    .await
    .expect("durable Evidence reconnect stays bounded")
    .expect("durable Evidence reconnect closes cleanly");
    assert_eq!(replay.evidence_uploaded, 0);
    assert_eq!(replay.evidence_durable, 0);
    assert_eq!(hub_evidence_counts(&admin_url).await, (1, 1, 1, 1));
    if purpose == "*" {
        assert!(hub_selected_protocol_versions(&admin_url)
            .await
            .iter()
            .all(|version| version == LEGACY_VERSION));
        assert_eq!(runtime_observation_count(&admin_url).await, 0);
    }

    stop_grpc.send(()).expect("gRPC stop receiver remains open");
    grpc_server.await.expect("gRPC server joins");
    stop_http.send(()).expect("HTTP stop receiver remains open");
    http_server.await.expect("HTTP server joins");
}

#[derive(Debug)]
struct LostAckFacts {
    pending: PendingEventBatch,
    initial_cursor: SyncCursor,
    committed_cursor: SyncCursor,
    original_session_id: Uuid,
    receipt_id: Uuid,
}

#[allow(
    clippy::too_many_lines,
    reason = "one ordered generated-client crash-window setup"
)]
async fn commit_hub_event_and_drop_ack(
    ledger_path: &Path,
    endpoint: &str,
    scope: EdgeLocalSyncScope,
    peer_id: [u8; 16],
) -> LostAckFacts {
    let mut store = EdgeSyncStore::open(
        ledger_path,
        LocalSyncPeerId::try_new(peer_id).expect("fixture peer is valid"),
    )
    .expect("Edge sync store opens before bootstrap");
    assert!(store
        .resume_state(&scope)
        .expect("empty sync state is readable")
        .is_none());

    let offered_versions = BuildInfo::current()
        .emp_supported_versions
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let hello = build_hello(
        &scope,
        &offered_versions,
        None,
        Uuid::now_v7().into_bytes(),
        Uuid::now_v7().into_bytes(),
    )
    .expect("bootstrap Hello is valid");
    let mut client = EngramMemoryServiceClient::connect(endpoint.to_owned())
        .await
        .expect("generated Edge client connects to the local Hub");
    let (outbound, receiver) = mpsc::channel(1);
    outbound
        .send(hello.clone())
        .await
        .expect("bootstrap Hello enters the stream");
    let mut inbound = client
        .synchronize(ReceiverStream::new(receiver))
        .await
        .expect("generated bidirectional stream opens")
        .into_inner();
    let hello_response = next_sync_message(&mut inbound).await;
    let hello_ack = validate_hello_ack(
        &scope,
        &offered_versions,
        None,
        false,
        &hello,
        &hello_response,
    )
    .expect("local Hub bootstrap acknowledgement validates");
    let initial_cursor = hello_ack.cursor().clone();
    store
        .install_initial_cursor(&scope, &hello_ack)
        .expect("initial Hub cursor installs durably");

    let pending = store
        .stage_next_event_batch(
            &scope,
            BatchIdentity::try_new(
                Uuid::now_v7().into_bytes(),
                Uuid::now_v7().into_bytes(),
                Uuid::now_v7().into_bytes(),
            )
            .expect("pending identities are valid"),
            usize::try_from(hello_ack.maximum_event_batch_size())
                .expect("negotiated Event limit fits usize"),
        )
        .expect("pending Event operation stages")
        .expect("seeded Event creates pending work");
    assert_eq!(
        pending.canonical_body_bytes(),
        pending.body().encode_to_vec()
    );
    let event_request = pending_message(&pending, hello_ack.session_id());
    outbound
        .send(event_request.clone())
        .await
        .expect("pending Event operation enters the stream");
    let event_response = next_sync_message(&mut inbound).await;
    let acknowledgement = validate_event_ack(&scope, &event_request, &event_response)
        .expect("Hub EventAck validates before the simulated cut");
    assert!(matches!(
        acknowledgement.results(),
        [result] if result.status() == LocalEventResultStatus::Accepted
    ));
    let receipt = acknowledgement.results()[0]
        .receipt()
        .expect("accepted Event carries a local receipt");
    assert_eq!(receipt.original_session_id(), hello_ack.session_id());
    let receipt_proto = HubDurabilityReceipt::decode(receipt.canonical_receipt_bytes())
        .expect("canonical typed local receipt decodes");
    let facts = LostAckFacts {
        pending: pending.clone(),
        initial_cursor,
        committed_cursor: acknowledgement.committed_cursor().clone(),
        original_session_id: Uuid::from_bytes(receipt.original_session_id()),
        receipt_id: Uuid::from_slice(&receipt_proto.receipt_id)
            .expect("validated local receipt ID is UUID"),
    };

    drop(acknowledgement);
    drop(event_response);
    drop(outbound);
    drop(inbound);
    drop(client);
    drop(store);

    let reopened = EdgeSyncStore::open(
        ledger_path,
        LocalSyncPeerId::try_new(peer_id).expect("fixture peer remains valid"),
    )
    .expect("Edge sync store reopens after the simulated cut");
    let durable_pending = reopened
        .resume_state(&scope)
        .expect("pending state remains readable")
        .and_then(|state| state.pending().cloned())
        .expect("lost EventAck leaves the exact operation pending");
    assert_eq!(durable_pending, pending);
    facts
}

fn pending_message(pending: &PendingEventBatch, session_id: [u8; 16]) -> SyncMessage {
    SyncMessage {
        message_id: pending.message_id().to_vec(),
        trace_id: pending.trace_id().to_vec(),
        session_id: session_id.to_vec(),
        in_reply_to_message_id: Vec::new(),
        operation_digest: pending.operation_digest().to_vec(),
        body: Some(sync_message::Body::EventBatch(pending.body().clone())),
    }
}

async fn next_sync_message(inbound: &mut tonic::Streaming<SyncMessage>) -> SyncMessage {
    inbound
        .message()
        .await
        .expect("local sync transport remains valid")
        .expect("local sync response is present")
}

fn signed_contiguous_golden_event() -> Vec<u8> {
    signed_contiguous_event(0, uuid(EVENT_ID))
}

fn signed_contiguous_event(source_sequence: u64, event_id: Uuid) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).expect("golden Event decodes");
    event.event_id = event_id.as_bytes().to_vec();
    event.source_sequence = Some(source_sequence);
    event.content_hash.clear();
    event.signature = None;
    let validated = decode_and_validate(
        &event.encode_to_vec(),
        &[evidence_object_schema_registration()],
    )
    .expect("contiguous golden-derived Event validates before signing");
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)
        .expect("public fixture signing validity is valid");
    sign(&validated, &SigningKeyRecord::new(&signing_key, validity))
        .expect("contiguous golden-derived Event signs")
        .wire()
        .to_vec()
}

fn signed_control_bootstrap_event() -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).expect("golden Event decodes");
    event.source_sequence = Some(0);
    let mut evidence = engram_core::proto::EvidenceObject::decode(
        event
            .payload
            .as_ref()
            .expect("golden payload is present")
            .value
            .as_slice(),
    )
    .expect("golden EvidenceObject decodes");
    evidence.evidence_id = uuid(BOOTSTRAP_EVIDENCE_ID).as_bytes().to_vec();
    evidence.metadata = None;
    event.evidence_refs.clear();
    event.causal_parent_ids.clear();
    event
        .payload
        .as_mut()
        .expect("golden payload remains present")
        .value = evidence.encode_to_vec();
    event.content_hash.clear();
    event.signature = None;
    let validated = decode_and_validate(
        &event.encode_to_vec(),
        &[evidence_object_schema_registration()],
    )
    .expect("control bootstrap Event validates before signing");
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)
        .expect("public fixture signing validity is valid");
    let wire = sign(&validated, &SigningKeyRecord::new(&signing_key, validity))
        .expect("control bootstrap Event signs")
        .wire()
        .to_vec();
    assert!(
        !wire
            .windows(16)
            .any(|window| window == uuid(EVIDENCE_ID).as_bytes()),
        "the bootstrap wire must not mention the later Evidence identity"
    );
    wire
}

fn signed_local_mcap_evidence_event_at(source_sequence: u64) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).expect("golden Event decodes");
    event.event_id = uuid(CONTROLLED_EVENT_ID).as_bytes().to_vec();
    event.source_sequence = Some(source_sequence);
    event.privacy_class = engram_core::proto::PrivacyClass::SiteInternal as i32;
    event.retention_class = engram_core::proto::RetentionClass::AuditRequired as i32;
    let mut evidence = engram_core::proto::EvidenceObject::decode(
        event
            .payload
            .as_ref()
            .expect("golden payload is present")
            .value
            .as_slice(),
    )
    .expect("golden EvidenceObject decodes");
    evidence.evidence_id = uuid(EVIDENCE_ID).as_bytes().to_vec();
    evidence.site_id.clone_from(&event.site_id);
    evidence.kind = EvidenceKind::Mcap as i32;
    "engram-fixture://edge/capture".clone_into(&mut evidence.uri);
    "application/mcap".clone_into(&mut evidence.mime_type);
    evidence.byte_size = u64::try_from(MCAP_FIXTURE.len()).expect("fixture size fits u64");
    evidence.sha256 = Sha256::digest(MCAP_FIXTURE).to_vec();
    evidence.created_at = Some(prost_types::Timestamp {
        seconds: 1_700_000_000,
        nanos: 0,
    });
    evidence.encrypted = false;
    evidence.key_reference.clear();
    evidence.retention_class = event.retention_class;
    evidence.privacy_class = event.privacy_class;
    evidence.source_actor_id.clone_from(&event.source_actor_id);
    event
        .payload
        .as_mut()
        .expect("golden payload remains present")
        .value = evidence.encode_to_vec();
    event.content_hash.clear();
    event.signature = None;
    let validated = decode_and_validate(
        &event.encode_to_vec(),
        &[evidence_object_schema_registration()],
    )
    .expect("local MCAP EvidenceObject validates before signing");
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)
        .expect("public fixture signing validity is valid");
    sign(&validated, &SigningKeyRecord::new(&signing_key, validity))
        .expect("local MCAP EvidenceObject signs")
        .wire()
        .to_vec()
}

fn seed_edge_ledger(path: &Path, event_wire: &[u8]) {
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into())
        .expect("checked-in local source policy compiles");
    let event = decode_and_validate(event_wire, &[evidence_object_schema_registration()])
        .expect("checked-in golden Event validates");
    let matched = policy
        .evaluate(event)
        .expect("golden Event matches the local policy");
    let mut ledger =
        EdgeLedger::open_local_candidate(path, &policy).expect("migrated local Edge ledger opens");
    assert!(matches!(
        ledger
            .append_local_candidate(matched)
            .expect("golden Event commits locally"),
        LocalCandidateAppendOutcome::Accepted(_)
    ));
}

fn seed_edge_evidence(path: &Path) {
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into())
        .expect("checked-in local source policy compiles");
    drop(
        EdgeLedger::open_local_candidate(path, &policy).expect("migrated local Edge ledger opens"),
    );
    let connection = Connection::open(path).expect("Edge ledger opens for Evidence seed");
    let digest: [u8; 32] = Sha256::digest(MCAP_FIXTURE).into();
    connection
        .execute(
            "INSERT INTO edge_evidence_queue_items_v1 (
                evidence_id, site_id, kind, local_locator, mime_type, sha256,
                byte_size, created_at_seconds, created_at_nanos, encrypted,
                key_reference, privacy_class, retention_class,
                source_actor_id, scope
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0, ?9, 2, 5, ?10, ?11)",
            rusqlite::params![
                uuid(EVIDENCE_ID).as_bytes(),
                uuid(SITE_ID).as_bytes(),
                EvidenceKind::Mcap as i32,
                format!("objects/{}.mcap", uuid(EVIDENCE_ID)),
                "application/mcap",
                digest,
                format!("{:020}", MCAP_FIXTURE.len()),
                1_700_000_000_i64,
                Vec::<u8>::new(),
                uuid(SOURCE_ACTOR_ID).as_bytes(),
                "LOCAL_DEVELOPMENT_ONLY",
            ],
        )
        .expect("complete local Evidence descriptor is seeded");
}

fn seed_edge_mcap_evidence(path: &Path) {
    seed_edge_mcap_evidence_at(path, 0);
}

fn seed_edge_mcap_evidence_at(path: &Path, source_sequence: u64) {
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into())
        .expect("checked-in local source policy compiles");
    let wire = signed_local_mcap_evidence_event_at(source_sequence);
    let event = decode_and_validate(&wire, &[evidence_object_schema_registration()])
        .expect("local MCAP EvidenceObject validates");
    let matched = policy
        .evaluate(event)
        .expect("local MCAP EvidenceObject matches the local policy");
    let mut ledger =
        EdgeLedger::open_local_candidate(path, &policy).expect("migrated local Edge ledger opens");
    assert!(matches!(
        ledger
            .append_local_evidence_candidate(
                matched,
                &format!("objects/{}.mcap", uuid(EVIDENCE_ID)),
            )
            .expect("Event, outbox, and Evidence descriptor commit atomically"),
        LocalCandidateAppendOutcome::Accepted(_)
    ));
}

fn edge_evidence_milestones(path: &Path) -> (bool, bool) {
    let connection = Connection::open(path).expect("Edge ledger opens for Evidence facts");
    connection
        .query_row(
            "SELECT upload_receipt_id IS NOT NULL, ack_receipt_id IS NOT NULL
             FROM edge_evidence_queue_items_v1 WHERE evidence_id = ?1",
            [uuid(EVIDENCE_ID).as_bytes()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("one Edge Evidence queue item is durable")
}

fn copy_edge_sync_head(source: &Path, target: &Path) {
    let source = Connection::open(source).expect("source Edge ledger opens");
    let row = source
        .query_row(
            "SELECT peer_id, tenant_id, site_id, robot_id, robot_boot_id,
                    cursor_token, cursor_receipt_id, resolved_source_sequence,
                    canonical_cursor_bytes, authority_scope
             FROM edge_sync_heads_v1",
            [],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                    row.get::<_, Vec<u8>>(5)?,
                    row.get::<_, Vec<u8>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Vec<u8>>(8)?,
                    row.get::<_, String>(9)?,
                ))
            },
        )
        .expect("source Edge sync head is durable");
    let target = Connection::open(target).expect("target Edge ledger opens");
    target
        .execute(
            "INSERT INTO edge_sync_heads_v1 (
                peer_id, tenant_id, site_id, robot_id, robot_boot_id,
                cursor_token, cursor_receipt_id, resolved_source_sequence,
                canonical_cursor_bytes, authority_scope
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9,
            ],
        )
        .expect("lost-Ack fixture resumes from the exact durable cursor");
}

async fn admit_sync_pause(
    database_url: &str,
    control_request_id: Uuid,
    reason: &str,
    lifetime_ms: i64,
) {
    let (mut client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .expect("Pause admission connection opens");
    let connection_task = tokio::spawn(connection);
    let transaction = client
        .transaction()
        .await
        .expect("Pause admission transaction opens");
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .expect("Pause admission assumes the application capability role");
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&TENANT_ID, &SITE_ID, &SOURCE_ACTOR_ID, &PURPOSE],
        )
        .await
        .expect("Pause admission installs exact transaction Scope");
    let result: String = transaction
        .query_one(
            "SELECT admission_result
               FROM engram.admit_sync_pause($1, $2, $3, $4, $5)",
            &[
                &control_request_id,
                &uuid(ROBOT_ID),
                &uuid(ROBOT_BOOT_ID),
                &reason,
                &lifetime_ms,
            ],
        )
        .await
        .expect("authenticated Pause admission succeeds")
        .get(0);
    assert_eq!(result, "CREATED");
    transaction
        .commit()
        .await
        .expect("Pause admission commits before Edge contact");
    drop(client);
    connection_task
        .await
        .expect("Pause admission connection task joins")
        .expect("Pause admission connection closes cleanly");
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PauseOutcomeFact {
    status: String,
    trace_id: Vec<u8>,
    session_id: Option<Uuid>,
    session_epoch: Option<String>,
    directive_id: Option<Uuid>,
    directive_revision: Option<String>,
    ack_message_id: Option<Uuid>,
    ack_operation_digest: Option<Vec<u8>>,
}

async fn pause_outcomes(admin_url: &str, control_request_id: Uuid) -> Vec<PauseOutcomeFact> {
    let (client, connection) = tokio_postgres::connect(admin_url, NoTls)
        .await
        .expect("Pause outcome probe connects");
    let connection_task = tokio::spawn(connection);
    let outcomes = client
        .query(
            "SELECT status, trace_id, session_id, session_epoch::text,
                    directive_id, directive_revision::text,
                    ack_message_id, ack_operation_digest
               FROM engram.sync_control_outcomes
              WHERE control_request_id = $1
                AND status <> 'CONFLICT'
              ORDER BY observed_at, outcome_id",
            &[&control_request_id],
        )
        .await
        .expect("Pause outcomes are queryable")
        .into_iter()
        .map(|row| PauseOutcomeFact {
            status: row.get(0),
            trace_id: row.get(1),
            session_id: row.get(2),
            session_epoch: row.get(3),
            directive_id: row.get(4),
            directive_revision: row.get(5),
            ack_message_id: row.get(6),
            ack_operation_digest: row.get(7),
        })
        .collect();
    drop(client);
    connection_task
        .await
        .expect("Pause outcome connection task joins")
        .expect("Pause outcome connection closes cleanly");
    outcomes
}

async fn hub_evidence_counts(admin_url: &str) -> (i64, i64, i64, i64) {
    let (client, connection) = tokio_postgres::connect(admin_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    let row = client
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.evidence_objects),
                (SELECT count(*) FROM engram.hub_evidence_upload_tickets),
                (SELECT count(*) FROM engram.hub_evidence_upload_observations),
                (SELECT count(*) FROM engram.hub_evidence_durability_receipts)",
            &[],
        )
        .await
        .expect("Hub Evidence lifecycle counts are queryable");
    let counts = (row.get(0), row.get(1), row.get(2), row.get(3));
    drop(client);
    connection_task
        .await
        .expect("PostgreSQL facts connection task joins")
        .expect("PostgreSQL facts connection closes cleanly");
    counts
}

async fn runtime_observation_count(admin_url: &str) -> i64 {
    let (client, connection) = tokio_postgres::connect(admin_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    let count = client
        .query_one(
            "SELECT count(*) FROM engram.hub_sync_runtime_observations",
            &[],
        )
        .await
        .expect("Hub runtime-observation count is queryable")
        .get(0);
    drop(client);
    connection_task
        .await
        .expect("PostgreSQL runtime count task joins")
        .expect("PostgreSQL runtime count connection closes cleanly");
    count
}

async fn hub_selected_protocol_versions(admin_url: &str) -> Vec<String> {
    let (client, connection) = tokio_postgres::connect(admin_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    let versions = client
        .query(
            "SELECT selected_protocol_version
             FROM engram.hub_sync_sessions
             ORDER BY session_epoch",
            &[],
        )
        .await
        .expect("Hub selected protocol versions are queryable")
        .into_iter()
        .map(|row| row.get(0))
        .collect();
    drop(client);
    connection_task
        .await
        .expect("PostgreSQL protocol version task joins")
        .expect("PostgreSQL protocol version connection closes cleanly");
    versions
}

#[derive(Debug, PartialEq, Eq)]
struct EdgeSyncFacts {
    operation_count: i64,
    ack_count: i64,
    result_count: i64,
    pending_operation_count: i64,
    result_status: String,
    result_authority: String,
    cursor_token: Vec<u8>,
    cursor_receipt_id: Uuid,
    resolved_source_sequence: Option<String>,
    result_receipt_id: Uuid,
    original_session_id: Uuid,
    canonical_receipt_bytes: Vec<u8>,
    outbox_receipt_id: Uuid,
    message_id: [u8; 16],
    trace_id: [u8; 16],
    operation_digest: [u8; 32],
    batch_id: [u8; 16],
    batch_hash: [u8; 32],
    canonical_batch_body: Vec<u8>,
}

fn edge_sync_facts(path: &Path) -> EdgeSyncFacts {
    let connection = Connection::open(path).expect("Edge sync journal opens");
    connection
        .query_row(
            "SELECT
                 (SELECT count(*) FROM edge_sync_event_operations_v1),
                 (SELECT count(*) FROM edge_sync_event_acks_v1),
                 (SELECT count(*) FROM edge_sync_event_results_v1),
                 (SELECT count(*) FROM edge_sync_heads_v1
                    WHERE pending_operation_order IS NOT NULL),
                 result.result_status,
                 result.authority_scope,
                 head.cursor_token,
                 head.cursor_receipt_id,
                 head.resolved_source_sequence,
                 result.receipt_id,
                 result.original_session_id,
                 result.canonical_receipt_bytes,
                 (SELECT queued.ack_receipt_id
                    FROM edge_event_outbox_v1 AS queued
                   WHERE queued.event_id = result.event_id),
                 operation.message_id,
                 operation.trace_id,
                 operation.operation_digest,
                 operation.batch_id,
                 operation.batch_hash,
                 operation.canonical_event_batch_body
             FROM edge_sync_heads_v1 AS head
             JOIN edge_sync_event_results_v1 AS result ON true
             JOIN edge_sync_event_acks_v1 AS ack
               ON ack.ack_order = result.ack_order
             JOIN edge_sync_event_operations_v1 AS operation
               ON operation.operation_order = ack.operation_order",
            [],
            |row| {
                let receipt: Vec<u8> = row.get(7)?;
                let result_receipt: Vec<u8> = row.get(9)?;
                let original_session: Vec<u8> = row.get(10)?;
                let outbox_receipt: Vec<u8> = row.get(12)?;
                let message_id: Vec<u8> = row.get(13)?;
                let trace_id: Vec<u8> = row.get(14)?;
                let operation_digest: Vec<u8> = row.get(15)?;
                let batch_id: Vec<u8> = row.get(16)?;
                let batch_hash: Vec<u8> = row.get(17)?;
                Ok(EdgeSyncFacts {
                    operation_count: row.get(0)?,
                    ack_count: row.get(1)?,
                    result_count: row.get(2)?,
                    pending_operation_count: row.get(3)?,
                    result_status: row.get(4)?,
                    result_authority: row.get(5)?,
                    cursor_token: row.get(6)?,
                    cursor_receipt_id: Uuid::from_slice(&receipt).expect("stored receipt is UUID"),
                    resolved_source_sequence: row.get(8)?,
                    result_receipt_id: Uuid::from_slice(&result_receipt)
                        .expect("stored Event receipt is UUID"),
                    original_session_id: Uuid::from_slice(&original_session)
                        .expect("stored original session is UUID"),
                    canonical_receipt_bytes: row.get(11)?,
                    outbox_receipt_id: Uuid::from_slice(&outbox_receipt)
                        .expect("outbox receipt is UUID"),
                    message_id: message_id.try_into().expect("stored message ID is UUID"),
                    trace_id: trace_id.try_into().expect("stored trace ID is UUID"),
                    operation_digest: operation_digest
                        .try_into()
                        .expect("stored operation digest is SHA-256"),
                    batch_id: batch_id.try_into().expect("stored batch ID is UUID"),
                    batch_hash: batch_hash.try_into().expect("stored batch hash is SHA-256"),
                    canonical_batch_body: row.get(18)?,
                })
            },
        )
        .expect("one completed local Edge sync operation is durable")
}

#[derive(Debug)]
struct HubSyncFacts {
    event_count: i64,
    operation_count: i64,
    result_count: i64,
    session_count: i64,
    cursor_token: Vec<u8>,
    cursor_receipt_id: Uuid,
    resolved_source_sequence: Option<String>,
    durable_watermark: Option<String>,
    applied_session_id: Uuid,
    active_session_id: Uuid,
    message_id: [u8; 16],
    operation_digest: [u8; 32],
    batch_id: [u8; 16],
    batch_hash: [u8; 32],
    replay_presented_cursor: Vec<u8>,
    idle_presented_cursor: Vec<u8>,
}

async fn hub_sync_facts(admin_url: &str) -> HubSyncFacts {
    let (client, connection) = tokio_postgres::connect(admin_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    let row = client
        .query_one(
            "SELECT
                 (SELECT count(*) FROM engram.events),
                 (SELECT count(*) FROM engram.hub_sync_operations),
                 (SELECT count(*) FROM engram.hub_sync_event_results),
                 (SELECT count(*) FROM engram.hub_sync_sessions),
                 head.current_cursor_token,
                 head.cursor_receipt_id,
                 head.resolved_through_source_sequence::text,
                 head.durable_watermark::text,
                 operation.applied_session_id,
                 head.active_session_id,
                 operation.message_id,
                 operation.operation_digest,
                 operation.batch_id,
                 operation.batch_sha256,
                 (SELECT session.presented_cursor_token
                    FROM engram.hub_sync_sessions AS session
                   ORDER BY session.session_epoch
                   LIMIT 1 OFFSET 1),
                 (SELECT session.presented_cursor_token
                    FROM engram.hub_sync_sessions AS session
                   ORDER BY session.session_epoch
                   LIMIT 1 OFFSET 2)
             FROM engram.hub_sync_heads AS head
             JOIN engram.hub_sync_operations AS operation
               ON operation.tenant_id = head.tenant_id
              AND operation.site_id = head.site_id
              AND operation.robot_id = head.robot_id
              AND operation.robot_boot_id = head.robot_boot_id",
            &[],
        )
        .await
        .expect("one Hub sync head is durable");
    let message_id: Vec<u8> = row.get(10);
    let operation_digest: Vec<u8> = row.get(11);
    let batch_id: Vec<u8> = row.get(12);
    let batch_hash: Vec<u8> = row.get(13);
    let facts = HubSyncFacts {
        event_count: row.get(0),
        operation_count: row.get(1),
        result_count: row.get(2),
        session_count: row.get(3),
        cursor_token: row.get(4),
        cursor_receipt_id: row.get(5),
        resolved_source_sequence: row.get(6),
        durable_watermark: row.get(7),
        applied_session_id: row.get(8),
        active_session_id: row.get(9),
        message_id: message_id.try_into().expect("Hub message ID is UUID"),
        operation_digest: operation_digest
            .try_into()
            .expect("Hub operation digest is SHA-256"),
        batch_id: batch_id.try_into().expect("Hub batch ID is UUID"),
        batch_hash: batch_hash.try_into().expect("Hub batch hash is SHA-256"),
        replay_presented_cursor: row.get(14),
        idle_presented_cursor: row.get(15),
    };
    drop(client);
    connection_task
        .await
        .expect("PostgreSQL connection task joins")
        .expect("PostgreSQL connection closes cleanly");
    facts
}

async fn start_server<H: RawSyncHandler>(
    handler: H,
) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let fallback = GrpcAppendEvents::new(
        Arc::new(AppendEvents::new(UnusedSink)),
        TrustedEventScope::new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(SOURCE_ACTOR_ID),
            uuid(ROBOT_ID),
            PURPOSE,
        )
        .expect("golden append Scope is valid"),
    )
    .into_server();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("loopback Hub listener binds");
    let address = listener
        .local_addr()
        .expect("listener address is available");
    let service = CompositeEngramMemoryService::new(fallback, handler);
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .add_service(service)
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .expect("local Hub server runs");
    });
    (format!("http://{address}"), stop_tx, server)
}

async fn start_http_server(
    router: axum::Router,
) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("loopback HTTP listener binds");
    let address = listener
        .local_addr()
        .expect("HTTP listener address is available");
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = stop_rx.await;
            })
            .await
            .expect("local Evidence HTTP server runs");
    });
    (format!("http://{address}"), stop_tx, server)
}

const fn evidence_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 64 * 1_024 * 1_024,
        max_record_bytes: 16 * 1_024 * 1_024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1_024 * 1_024,
        max_total_decoded_chunk_bytes: 256 * 1_024 * 1_024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1_024 * 1_024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1_024 * 1_024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1_024 * 1_024,
        max_string_bytes: 64 * 1_024,
        max_attachment_records: 1_024,
    }
}

#[derive(Clone)]
struct StalledHandler {
    handled: Arc<AtomicU64>,
}

struct StalledStreamHandler {
    handled: Arc<AtomicU64>,
}

impl RawSyncHandler for StalledHandler {
    type StreamHandler = StalledStreamHandler;

    fn open_stream(&self, _context: RawSyncStreamContext) -> Self::StreamHandler {
        StalledStreamHandler {
            handled: Arc::clone(&self.handled),
        }
    }
}

impl RawSyncStreamHandler for StalledStreamHandler {
    fn handle(&mut self, _message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        self.handled.fetch_add(1, Ordering::SeqCst);
        Box::pin(std::future::ready(Ok(RawSyncOutcome::Continue(None))))
    }
}

#[derive(Clone, Copy)]
struct MalformedHelloAckHandler;

struct MalformedHelloAckStreamHandler;

impl RawSyncHandler for MalformedHelloAckHandler {
    type StreamHandler = MalformedHelloAckStreamHandler;

    fn open_stream(&self, _context: RawSyncStreamContext) -> Self::StreamHandler {
        MalformedHelloAckStreamHandler
    }
}

impl RawSyncStreamHandler for MalformedHelloAckStreamHandler {
    fn handle(&mut self, message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        let request = message.message();
        let Some(sync_message::Body::Hello(hello)) = request.body.as_ref() else {
            return Box::pin(std::future::ready(Ok(RawSyncOutcome::Close(None))));
        };
        let session_id = Uuid::now_v7().into_bytes();
        let scope = edge_scope();
        let body = SyncHelloAck {
            selected_version: Some(hello.protocol_versions.first().cloned().unwrap_or(
                ProtocolVersion {
                    canonical_semver: "1.0.0-draft.1".to_owned(),
                },
            )),
            session: Some(SyncSession {
                session_id: session_id.to_vec(),
                session_epoch: 1,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
            }),
            resume_cursor: Some(SyncCursor {
                opaque_token: vec![0x41; 32],
                durably_resolved_through_source_sequence: None,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
                checkpoint_receipt_id: Uuid::now_v7().as_bytes().to_vec(),
            }),
            maximum_event_batch_size: 64,
            site_artifact_versions: vec![ArtifactVersion {
                name: "model/alpha".to_owned(),
                version: "1".to_owned(),
                content_hash: vec![0x51; 33],
            }],
            ..SyncHelloAck::default()
        };
        let body_wire = body.encode_to_vec();
        let response = SyncMessage {
            message_id: Uuid::now_v7().as_bytes().to_vec(),
            trace_id: request.trace_id.clone(),
            session_id: session_id.to_vec(),
            in_reply_to_message_id: request.message_id.clone(),
            operation_digest: engram_core::sync::operation_digest(4, &body_wire).to_vec(),
            body: Some(sync_message::Body::HelloAck(body)),
        };
        Box::pin(std::future::ready(Ok(RawSyncOutcome::Close(Some(
            response,
        )))))
    }
}

fn edge_sync_row_counts(ledger_path: &Path) -> [i64; 5] {
    let connection = Connection::open(ledger_path).expect("Edge ledger opens for state probe");
    connection
        .query_row(
            "SELECT
                (SELECT COUNT(*) FROM edge_sync_heads_v1),
                (SELECT COUNT(*) FROM edge_sync_event_operations_v1),
                (SELECT COUNT(*) FROM edge_sync_operation_events_v1),
                (SELECT COUNT(*) FROM edge_sync_event_acks_v1),
                (SELECT COUNT(*) FROM edge_sync_event_results_v1)",
            [],
            |row| {
                Ok([
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ])
            },
        )
        .expect("Edge sync durability tables remain readable")
}

async fn start_mtls_server(
    handler: LocalSyncHandler,
    server_identity: &IssuedIdentity,
    ca_pem: &str,
) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let fallback = GrpcAppendEvents::new(
        Arc::new(AppendEvents::new(UnusedSink)),
        TrustedEventScope::new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(SOURCE_ACTOR_ID),
            uuid(ROBOT_ID),
            PURPOSE,
        )
        .expect("golden append Scope is valid"),
    )
    .into_server();
    let scope = workload_scope(SITE_ID);
    let authorizer = CertificateWorkloadAuthorizer::try_new(
        Duration::from_mins(5),
        vec![WorkloadRegistration::try_new(ROBOT_SPIFFE_ID, scope).unwrap()],
        WorkloadRevocations::default(),
    )
    .unwrap();
    let handler = AuthenticatedSyncHandler::new(handler, authorizer, scope);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("loopback mTLS Hub listener binds");
    let address = listener.local_addr().unwrap();
    let service = CompositeEngramMemoryService::new(fallback, handler);
    let tls = ServerTlsConfig::new()
        .identity(Identity::from_pem(
            &server_identity.cert_pem,
            &server_identity.key_pem,
        ))
        .client_ca_root(Certificate::from_pem(ca_pem));
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .tls_config(tls)
            .unwrap()
            .add_service(service)
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .expect("workload-authenticated Hub server runs");
    });
    (format!("https://{address}"), stop_tx, server)
}

fn mtls_edge_config(
    endpoint: String,
    certificate_path: &Path,
    private_key_path: &Path,
    ca_path: &Path,
) -> LocalSyncConfig {
    let tls = WorkloadTlsClientConfig::try_new(
        certificate_path.to_path_buf(),
        private_key_path.to_path_buf(),
        ca_path.to_path_buf(),
        "localhost".to_owned(),
    )
    .unwrap();
    LocalSyncConfig::try_new_mtls(endpoint, uuid(PEER_ID).into_bytes(), edge_scope(), tls).unwrap()
}

fn workload_scope(site_id: &str) -> RobotWorkloadScope {
    RobotWorkloadScope::try_new(
        uuid(TENANT_ID).into_bytes(),
        uuid(site_id).into_bytes(),
        uuid(ROBOT_ID).into_bytes(),
    )
    .unwrap()
}

async fn hub_rotation_counts(admin_url: &str) -> (i64, i64, i64, i64) {
    let (client, connection) = tokio_postgres::connect(admin_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    let row = client
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.hub_sync_operations),
                (SELECT count(*) FROM engram.hub_sync_event_results),
                (SELECT count(*) FROM engram.hub_sync_sessions)",
            &[],
        )
        .await
        .expect("rotated Hub state is queryable");
    let counts = (row.get(0), row.get(1), row.get(2), row.get(3));
    drop(client);
    connection_task.await.unwrap().unwrap();
    counts
}

struct WorkloadTestPki {
    ca: CertifiedIssuer<'static, KeyPair>,
    ca_pem: String,
    server: IssuedIdentity,
    client: IssuedIdentity,
}

impl WorkloadTestPki {
    fn new() -> Self {
        let now = OffsetDateTime::now_utc();
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::CrlSign,
        ];
        params.not_before = now - CertificateDuration::days(1);
        params.not_after = now + CertificateDuration::days(365);
        let ca = CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
        let ca_pem = ca.pem();
        let server = issue_server(&ca);
        let client = issue_client(&ca);
        Self {
            ca,
            ca_pem,
            server,
            client,
        }
    }

    fn issue_server(&self) -> IssuedIdentity {
        issue_server(&self.ca)
    }

    fn issue_client(&self) -> IssuedIdentity {
        issue_client(&self.ca)
    }
}

struct IssuedIdentity {
    cert_pem: String,
    key_pem: String,
}

fn issue_server(ca: &CertifiedIssuer<'_, KeyPair>) -> IssuedIdentity {
    let now = OffsetDateTime::now_utc();
    let mut params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    params.not_before = now - CertificateDuration::minutes(1);
    params.not_after = now + CertificateDuration::minutes(2);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    issue(&params, ca)
}

fn issue_client(ca: &CertifiedIssuer<'_, KeyPair>) -> IssuedIdentity {
    let now = OffsetDateTime::now_utc();
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::ExplicitNoCa;
    params.subject_alt_names = vec![SanType::URI(ROBOT_SPIFFE_ID.try_into().unwrap())];
    params.not_before = now - CertificateDuration::minutes(1);
    params.not_after = now + CertificateDuration::minutes(2);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![
        ExtendedKeyUsagePurpose::ServerAuth,
        ExtendedKeyUsagePurpose::ClientAuth,
    ];
    issue(&params, ca)
}

fn issue(params: &CertificateParams, ca: &CertifiedIssuer<'_, KeyPair>) -> IssuedIdentity {
    let key = KeyPair::generate().unwrap();
    let certificate = params.signed_by(&key, ca).unwrap();
    IssuedIdentity {
        cert_pem: certificate.pem(),
        key_pem: key.serialize_pem(),
    }
}

fn write_identity(certificate_path: &Path, private_key_path: &Path, identity: &IssuedIdentity) {
    fs::write(certificate_path, &identity.cert_pem).expect("test SVID is written");
    fs::write(private_key_path, &identity.key_pem).expect("test SVID key is written");
}

fn hub_scope() -> HubLocalSyncScope {
    hub_scope_with_purpose(PURPOSE)
}

fn hub_scope_with_purpose(purpose: &str) -> HubLocalSyncScope {
    HubLocalSyncScope::try_new(
        TrustedSyncScope::try_new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(ROBOT_ID),
            uuid(ROBOT_BOOT_ID),
        )
        .expect("golden Hub Sync Scope is valid"),
        uuid(SOURCE_ACTOR_ID),
        purpose,
    )
    .expect("golden local Hub Scope is valid")
}

fn edge_scope() -> EdgeLocalSyncScope {
    EdgeLocalSyncScope::try_new(
        uuid(TENANT_ID).into_bytes(),
        uuid(SITE_ID).into_bytes(),
        uuid(ROBOT_ID).into_bytes(),
        uuid(ROBOT_BOOT_ID).into_bytes(),
    )
    .expect("golden Edge Scope is valid")
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("checked-in fixture UUID is valid")
}

fn site_artifacts() -> Vec<ArtifactVersion> {
    vec![
        ArtifactVersion {
            name: "model/alpha".to_owned(),
            version: "1".to_owned(),
            content_hash: vec![0x51; 32],
        },
        ArtifactVersion {
            name: "schema/zeta".to_owned(),
            version: "2".to_owned(),
            content_hash: vec![0x52; 32],
        },
    ]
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

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let unique = NEXT_TEMPORARY_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "engram-edge-sync-local-service-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("unique temporary directory is created");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
