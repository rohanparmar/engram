use chrono::{DateTime, Utc};
use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::{
    sync_message, EdgeRuntimeBacklog, EdgeRuntimeDegradedMode, EdgeRuntimeDegradedSnapshot,
    EdgeRuntimeDisk, EdgeRuntimeDurableCapturePosture, EdgeRuntimeMemoryReadPosture,
    EdgeRuntimeObservation, EdgeRuntimeObservationStatus, EdgeRuntimeOperationalEnvelope,
    EdgeRuntimeProtectedActionPosture, EdgeRuntimeVerificationPosture, SyncCursor, SyncGoodbye,
    SyncHeartbeat, SyncMessage,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::sync::inspector::{
    list_sync_runtime_observations_in_scoped_transaction, SyncInspectorReadError,
    MAX_RUNTIME_OBSERVATIONS, MAX_RUNTIME_OBSERVATION_BYTES,
};
use engram_hub::sync::postgres::{
    LocalEventStatus, LocalSyncCursor, LocalSyncScope, OperationApplication, PostgresSyncError,
    PostgresSyncStore, RuntimeObservationKind, RuntimeTransportProfile, ValidatedEventBatch,
    ValidatedRuntimeObservation,
};
use engram_hub::sync::state::{
    operation_digest, BodyKind, Direction, RawSyncMessage, SessionLease, TrustedSyncScope,
};
use prost::Message as _;
use sha2::{Digest, Sha256};
use tokio::time::Duration;
use tokio_postgres::{Client, IsolationLevel, NoTls, Transaction};
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const SOURCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "fixture";
const VERSION: &str = "1.0.0-draft.1";
const BATCH_HASH_DOMAIN: &[u8] = b"engram.append-events.batch-hash/draft-v1\0";

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("fixed UUID")
}

fn database_urls() -> (String, String) {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    (database_url, admin_url)
}

fn scope() -> LocalSyncScope {
    LocalSyncScope::try_new(
        TrustedSyncScope::try_new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(ROBOT_ID),
            uuid(ROBOT_BOOT_ID),
        )
        .expect("trusted sync Scope fixture is valid"),
        uuid(SOURCE_ACTOR_ID),
        PURPOSE,
    )
    .expect("local sync Scope fixture is valid")
}

fn policy() -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(POLICY.to_vec().into_boxed_slice())
        .expect("checked-in policy candidate compiles")
}

async fn connect(database_url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    drop(connection_task);
    client
}

async fn visible_runtime_count(
    client: &mut Client,
    tenant_id: &str,
    site_id: &str,
    purpose: &str,
) -> i64 {
    let transaction = client
        .transaction()
        .await
        .expect("runtime RLS probe transaction opens");
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .expect("runtime RLS probe assumes the application capability role");
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&tenant_id, &site_id, &SOURCE_ACTOR_ID, &purpose],
        )
        .await
        .expect("runtime RLS probe installs transaction-local context");
    let count = transaction
        .query_one(
            "SELECT count(*)
               FROM engram.hub_sync_runtime_observations",
            &[],
        )
        .await
        .expect("runtime RLS probe reads the visible rows")
        .get(0);
    transaction
        .rollback()
        .await
        .expect("runtime RLS probe rolls back");
    count
}

async fn runtime_usage(client: &Client) -> (String, String) {
    let row = client
        .query_one(
            "SELECT count(*)::text,
                    COALESCE(sum(octet_length(canonical_observation_bytes)), 0)::text
               FROM engram.hub_sync_runtime_observations",
            &[],
        )
        .await
        .expect("runtime usage is readable");
    (row.get(0), row.get(1))
}

async fn configure_app_context(transaction: &Transaction<'_>, purpose: &str) {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .expect("Inspector probe assumes the application capability role");
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&TENANT_ID, &SITE_ID, &SOURCE_ACTOR_ID, &purpose],
        )
        .await
        .expect("Inspector probe installs transaction-local context");
}

async fn inspect_runtime(
    client: &mut Client,
) -> Result<Vec<engram_hub::sync::inspector::SyncRuntimeObservationSnapshot>, SyncInspectorReadError>
{
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .expect("Inspector probe starts a repeatable-read transaction");
    configure_app_context(&transaction, PURPOSE).await;
    let result = list_sync_runtime_observations_in_scoped_transaction(&transaction).await;
    transaction
        .rollback()
        .await
        .expect("Inspector probe rolls back its read-only transaction");
    result
}

#[allow(
    clippy::too_many_arguments,
    reason = "the fixture controls each persisted column independently"
)]
async fn insert_app_runtime_observation(
    client: &mut Client,
    lease: SessionLease,
    message_id: Vec<u8>,
    operation_digest: Vec<u8>,
    producer_revision: u64,
    observation_kind: &str,
    transport_profile: &str,
    observed_at_seconds: i64,
    observed_at_nanos: i32,
    canonical_observation_bytes: Vec<u8>,
) {
    let transaction = client
        .transaction()
        .await
        .expect("app-role observation insert transaction starts");
    configure_app_context(&transaction, PURPOSE).await;
    let session_epoch = lease.session_epoch.to_string();
    let producer_revision = producer_revision.to_string();
    let server_observation_id = Uuid::now_v7();
    let purpose = PURPOSE.to_owned();
    transaction
        .execute(
            "INSERT INTO engram.hub_sync_runtime_observations (
                tenant_id, site_id, robot_id, robot_boot_id,
                session_id, session_epoch, server_observation_id,
                message_id, operation_digest, producer_revision,
                observation_kind, transport_profile,
                observed_at_seconds, observed_at_nanos,
                canonical_observation_bytes, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6::text::numeric, $7,
                $8, $9, $10::text::numeric, $11, $12, $13, $14,
                $15, ARRAY[$16::text]
             )",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ROBOT_ID),
                &uuid(ROBOT_BOOT_ID),
                &lease.session_id,
                &session_epoch,
                &server_observation_id,
                &message_id,
                &operation_digest,
                &producer_revision,
                &observation_kind,
                &transport_profile,
                &observed_at_seconds,
                &observed_at_nanos,
                &canonical_observation_bytes,
                &purpose,
            ],
        )
        .await
        .expect("app-role observation insert commits valid relational bindings");
    transaction
        .commit()
        .await
        .expect("app-role observation insert transaction commits");
}

async fn insert_runtime_observation_series(
    client: &mut Client,
    lease: SessionLease,
    first_revision: i64,
    last_revision: i64,
    body_bytes: i32,
    purpose: &str,
) -> Result<u64, tokio_postgres::Error> {
    let transaction = client.transaction().await?;
    configure_app_context(&transaction, purpose).await;
    let session_epoch = lease.session_epoch.to_string();
    let inserted = transaction
        .execute(
            "INSERT INTO engram.hub_sync_runtime_observations (
                tenant_id, site_id, robot_id, robot_boot_id,
                session_id, session_epoch, server_observation_id,
                message_id, operation_digest, producer_revision,
                observation_kind, transport_profile,
                observed_at_seconds, observed_at_nanos,
                canonical_observation_bytes, purpose_scope
             )
             SELECT $1, $2, $3, $4, $5, $6::text::numeric, uuidv7(),
                    int8send(generated.revision),
                    decode(lpad(to_hex(generated.revision), 64, '0'), 'hex'),
                    generated.revision::numeric,
                    'HEARTBEAT', 'LOCAL_DEVELOPMENT_ONLY',
                    1700000000, 123,
                    decode(repeat('00', $9::integer), 'hex'),
                    ARRAY[$10::text]
               FROM generate_series($7::bigint, $8::bigint) AS generated(revision)
              ORDER BY generated.revision",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ROBOT_ID),
                &uuid(ROBOT_BOOT_ID),
                &lease.session_id,
                &session_epoch,
                &first_revision,
                &last_revision,
                &body_bytes,
                &purpose,
            ],
        )
        .await?;
    transaction.commit().await?;
    Ok(inserted)
}

#[allow(
    clippy::too_many_arguments,
    reason = "the hostile fixture controls each persisted column independently"
)]
async fn insert_app_runtime_observation_with_recorded_at(
    client: &mut Client,
    lease: SessionLease,
    message_id: Vec<u8>,
    operation_digest: Vec<u8>,
    producer_revision: u64,
    observation_kind: &str,
    transport_profile: &str,
    observed_at_seconds: i64,
    observed_at_nanos: i32,
    canonical_observation_bytes: Vec<u8>,
    recorded_at: DateTime<Utc>,
) {
    let transaction = client
        .transaction()
        .await
        .expect("app-role timestamp insert transaction starts");
    configure_app_context(&transaction, PURPOSE).await;
    let session_epoch = lease.session_epoch.to_string();
    let producer_revision = producer_revision.to_string();
    let server_observation_id = Uuid::now_v7();
    let purpose = PURPOSE.to_owned();
    transaction
        .execute(
            "INSERT INTO engram.hub_sync_runtime_observations (
                tenant_id, site_id, robot_id, robot_boot_id,
                session_id, session_epoch, server_observation_id,
                message_id, operation_digest, producer_revision,
                observation_kind, transport_profile,
                observed_at_seconds, observed_at_nanos,
                canonical_observation_bytes, purpose_scope, recorded_at
             ) VALUES (
                $1, $2, $3, $4, $5, $6::text::numeric, $7,
                $8, $9, $10::text::numeric, $11, $12, $13, $14,
                $15, ARRAY[$16::text], $17
             )",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ROBOT_ID),
                &uuid(ROBOT_BOOT_ID),
                &lease.session_id,
                &session_epoch,
                &server_observation_id,
                &message_id,
                &operation_digest,
                &producer_revision,
                &observation_kind,
                &transport_profile,
                &observed_at_seconds,
                &observed_at_nanos,
                &canonical_observation_bytes,
                &purpose,
                &recorded_at,
            ],
        )
        .await
        .expect("app-role timestamp insert commits valid relational bindings");
    transaction
        .commit()
        .await
        .expect("app-role timestamp insert transaction commits");
}

async fn insert_raw_goodbye_in_transaction(
    transaction: &Transaction<'_>,
    lease: SessionLease,
    raw: &RawSyncMessage,
    server_observation_id: Uuid,
) -> Result<u64, tokio_postgres::Error> {
    let session_epoch = lease.session_epoch.to_string();
    let producer_revision = raw
        .message()
        .body
        .as_ref()
        .and_then(|body| match body {
            sync_message::Body::Goodbye(goodbye) => Some(goodbye.producer_revision),
            _ => None,
        })
        .expect("raw direct-concurrency fixture is a Goodbye")
        .to_string();
    let observed_at_seconds = 1_700_000_000_i64;
    let observed_at_nanos = 123_i32;
    let purpose = PURPOSE.to_owned();
    transaction
        .execute(
            "INSERT INTO engram.hub_sync_runtime_observations (
                tenant_id, site_id, robot_id, robot_boot_id,
                session_id, session_epoch, server_observation_id,
                message_id, operation_digest, producer_revision,
                observation_kind, transport_profile,
                observed_at_seconds, observed_at_nanos,
                canonical_observation_bytes, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6::text::numeric, $7,
                $8, $9, $10::text::numeric, 'GOODBYE',
                'LOCAL_DEVELOPMENT_ONLY', $11, $12, $13,
                ARRAY[$14::text]
             )",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ROBOT_ID),
                &uuid(ROBOT_BOOT_ID),
                &lease.session_id,
                &session_epoch,
                &server_observation_id,
                &raw.message().message_id,
                &raw.operation_digest(),
                &producer_revision,
                &observed_at_seconds,
                &observed_at_nanos,
                &raw.body_wire(),
                &purpose,
            ],
        )
        .await
}

async fn insert_raw_goodbye(
    database_url: String,
    lease: SessionLease,
    raw: RawSyncMessage,
) -> Result<(), String> {
    let mut client = connect(&database_url).await;
    let transaction = client
        .transaction()
        .await
        .map_err(|error| error.to_string())?;
    configure_app_context(&transaction, PURPOSE).await;
    insert_raw_goodbye_in_transaction(&transaction, lease, &raw, Uuid::now_v7())
        .await
        .map_err(|error| error.to_string())?;
    transaction
        .commit()
        .await
        .map_err(|error| error.to_string())
}

fn batch_hash(wires: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(BATCH_HASH_DOMAIN);
    hasher.update(
        u64::try_from(wires.len())
            .expect("fixture count fits")
            .to_be_bytes(),
    );
    for wire in wires {
        hasher.update(
            u64::try_from(wire.len())
                .expect("fixture length fits")
                .to_be_bytes(),
        );
        hasher.update(wire);
    }
    hasher.finalize().into()
}

fn event_batch<'wire>(
    message_id: &'wire [u8],
    operation_digest: [u8; 32],
    batch_id: &'wire [u8],
    prior_cursor: &LocalSyncCursor,
    wires: &'wire [Vec<u8>],
) -> ValidatedEventBatch<'wire> {
    let wire_refs = wires.iter().map(Vec::as_slice).collect::<Vec<_>>();
    ValidatedEventBatch {
        message_id,
        operation_digest,
        batch_id,
        batch_sha256: batch_hash(&wire_refs),
        prior_cursor_token: prior_cursor.opaque_token,
        prior_cursor_receipt_id: prior_cursor.checkpoint_receipt_id,
        prior_cursor_resolved_through_source_sequence: prior_cursor
            .resolved_through_source_sequence,
        prior_cursor_scope: scope().trusted().clone(),
        event_wires: wires,
    }
}

fn cursor_proto(cursor: &LocalSyncCursor) -> SyncCursor {
    cursor.to_proto(scope().trusted())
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

fn runtime_message(
    message_id: &[u8],
    session_id: Uuid,
    producer_revision: u64,
    kind: RuntimeObservationKind,
) -> RawSyncMessage {
    let (body_kind, body) = match kind {
        RuntimeObservationKind::Heartbeat => {
            let body = SyncHeartbeat {
                sent_at: Some(prost_types::Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 123,
                }),
                last_local_source_sequence: 7,
                cursor: None,
                producer_revision,
                runtime_observation: Some(runtime_snapshot()),
                ..SyncHeartbeat::default()
            };
            (BodyKind::Heartbeat, sync_message::Body::Heartbeat(body))
        }
        RuntimeObservationKind::Goodbye => {
            let body = SyncGoodbye {
                safe_reason: "fixture shutdown".to_owned(),
                clean_shutdown: true,
                producer_revision,
                observed_at: Some(prost_types::Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 123,
                }),
            };
            (BodyKind::Goodbye, sync_message::Body::Goodbye(body))
        }
    };
    let body_wire = match &body {
        sync_message::Body::Heartbeat(value) => value.encode_to_vec(),
        sync_message::Body::Goodbye(value) => value.encode_to_vec(),
        _ => unreachable!("runtime fixture has one lifecycle body"),
    };
    let message = SyncMessage {
        message_id: message_id.to_vec(),
        trace_id: vec![0; 16],
        session_id: session_id.as_bytes().to_vec(),
        operation_digest: operation_digest(body_kind, &body_wire).to_vec(),
        body: Some(body),
        ..SyncMessage::default()
    };
    RawSyncMessage::parse_exact(&message.encode_to_vec(), Direction::EdgeToHub)
        .expect("runtime fixture passes exact wire gate")
}

fn validated_runtime_observation(raw: &RawSyncMessage) -> ValidatedRuntimeObservation<'_> {
    ValidatedRuntimeObservation::from_raw(raw).expect("runtime fixture passes typed validation")
}

#[test]
fn local_scope_rejects_invalid_actor_and_unbounded_purpose() {
    assert_eq!(
        LocalSyncScope::try_new(
            scope().trusted().clone(),
            uuid("550e8400-e29b-41d4-a716-446655440000"),
            PURPOSE,
        ),
        Err(PostgresSyncError::InvalidScope)
    );
    assert_eq!(
        LocalSyncScope::try_new(
            scope().trusted().clone(),
            uuid(SOURCE_ACTOR_ID),
            "x".repeat(257),
        ),
        Err(PostgresSyncError::InvalidScope)
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one PostgreSQL lifecycle proves replay, conflicts, and cursor bindings"
)]
async fn postgres_sync_replays_exact_operation_and_conflicts_on_digest() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let initial = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000021"), VERSION, None)
        .await
        .expect("first session commits");
    assert_eq!(
        store
            .begin_session(uuid("550e8400-e29b-41d4-a716-446655440000"), VERSION, None,)
            .await
            .expect_err("session identity must be an RFC 4122 UUIDv7"),
        PostgresSyncError::InvalidSession
    );
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000027"), VERSION, None)
        .await
        .expect("cursorless recovery is allowed before any sync operation");
    assert_eq!(session.lease.session_epoch, 2);
    assert_eq!(session.cursor, initial.cursor);
    let wires = vec![GOLDEN_WIRE.to_vec()];

    let first = store
        .append_event_batch(
            session.lease,
            event_batch(b"message-1", [1; 32], b"batch-1", &session.cursor, &wires),
        )
        .await
        .expect("first exact operation commits");
    assert_eq!(first.application, OperationApplication::Applied);
    assert_eq!(first.results.len(), 1);
    assert_eq!(first.results[0].status, LocalEventStatus::Accepted);
    assert_eq!(first.applied_lease, session.lease);
    let receipt = first.results[0]
        .receipt
        .expect("accepted local Event has an item receipt");
    assert_ne!(receipt.receipt_id, Uuid::nil());
    assert_eq!(receipt.authority, "local-development-only");

    let replay = store
        .append_event_batch(
            session.lease,
            event_batch(b"message-1", [1; 32], b"batch-1", &session.cursor, &wires),
        )
        .await
        .expect("same ID and digest returns the durable semantic result");
    assert_eq!(replay.application, OperationApplication::Replayed);
    assert_eq!(replay.applied_lease, session.lease);
    assert_eq!(replay.results, first.results);
    assert_eq!(replay.committed_cursor, first.committed_cursor);

    assert_eq!(
        store
            .append_event_batch(
                session.lease,
                event_batch(b"message-1", [2; 32], b"batch-1", &session.cursor, &wires,),
            )
            .await
            .expect_err("same message ID with another digest is terminal"),
        PostgresSyncError::IdempotencyConflict
    );

    let admin = connect(&admin_url).await;
    let counts = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.event_admission_records),
                (SELECT count(*) FROM engram.hub_sync_operations),
                (SELECT count(*) FROM engram.hub_sync_event_results)",
            &[],
        )
        .await
        .expect("durable counts are readable");
    assert_eq!(counts.get::<_, i64>(0), 1);
    assert_eq!(counts.get::<_, i64>(1), 1);
    assert_eq!(counts.get::<_, i64>(2), 1);
    assert_eq!(counts.get::<_, i64>(3), 1);

    assert_eq!(
        store
            .begin_session(uuid("01989abc-0000-7000-8000-000000000028"), VERSION, None)
            .await
            .expect_err("a cursor is mandatory after the first sync operation"),
        PostgresSyncError::InvalidCursor
    );

    let mut wrong_receipt = cursor_proto(&first.committed_cursor);
    wrong_receipt.checkpoint_receipt_id = uuid("01989abc-0000-7000-8000-000000000022")
        .as_bytes()
        .to_vec();
    assert_eq!(
        store
            .begin_session(
                uuid("01989abc-0000-7000-8000-000000000023"),
                VERSION,
                Some(&wrong_receipt),
            )
            .await
            .expect_err("a cursor receipt must match its durable checkpoint"),
        PostgresSyncError::InvalidCursor
    );

    let mut wrong_resolved = cursor_proto(&first.committed_cursor);
    wrong_resolved.durably_resolved_through_source_sequence = Some(0);
    assert_eq!(
        store
            .begin_session(
                uuid("01989abc-0000-7000-8000-000000000024"),
                VERSION,
                Some(&wrong_resolved),
            )
            .await
            .expect_err("a cursor sequence must match its durable checkpoint"),
        PostgresSyncError::InvalidCursor
    );

    let current_cursor = cursor_proto(&first.committed_cursor);
    let reconnect = store
        .begin_session(
            uuid("01989abc-0000-7000-8000-000000000025"),
            VERSION,
            Some(&current_cursor),
        )
        .await
        .expect("the exact durable checkpoint opens the next epoch");
    let replay = store
        .append_event_batch(
            reconnect.lease,
            event_batch(b"message-1", [1; 32], b"batch-1", &session.cursor, &wires),
        )
        .await
        .expect("a reconnect replays the exact historical operation");
    assert_eq!(replay.application, OperationApplication::Replayed);
    assert_eq!(replay.applied_lease, session.lease);
    assert_ne!(replay.applied_lease, reconnect.lease);

    let mut wrong_event_cursor = session.cursor.clone();
    wrong_event_cursor.checkpoint_receipt_id = uuid("01989abc-0000-7000-8000-000000000026");
    assert_eq!(
        store
            .append_event_batch(
                reconnect.lease,
                event_batch(
                    b"message-1",
                    [1; 32],
                    b"batch-1",
                    &wrong_event_cursor,
                    &wires,
                ),
            )
            .await
            .expect_err("an exact replay still validates its historical checkpoint"),
        PostgresSyncError::InvalidCursor
    );

    let mut wrong_event_cursor = session.cursor.clone();
    wrong_event_cursor.resolved_through_source_sequence = Some(0);
    assert_eq!(
        store
            .append_event_batch(
                reconnect.lease,
                event_batch(
                    b"message-1",
                    [1; 32],
                    b"batch-1",
                    &wrong_event_cursor,
                    &wires,
                ),
            )
            .await
            .expect_err("an Event cursor sequence must match its historical checkpoint"),
        PostgresSyncError::InvalidCursor
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_sync_supersedes_concurrent_streams_before_effects() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut first =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("first store opens");
    let mut second =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("second store opens");
    let initial = first
        .begin_session(uuid("01989abc-0000-7000-8000-000000000031"), VERSION, None)
        .await
        .expect("initial session commits");
    let cursor = cursor_proto(&initial.cursor);

    let (left, right) = tokio::join!(
        first.begin_session(
            uuid("01989abc-0000-7000-8000-000000000032"),
            VERSION,
            Some(&cursor),
        ),
        second.begin_session(
            uuid("01989abc-0000-7000-8000-000000000033"),
            VERSION,
            Some(&cursor),
        )
    );
    let left = left.expect("one concurrent stream receives an epoch");
    let right = right.expect("the other concurrent stream receives the next epoch");
    assert_eq!(
        [left.lease.session_epoch, right.lease.session_epoch]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [2, 3].into_iter().collect()
    );
    let (stale_store, stale, current_store, current) =
        if left.lease.session_epoch < right.lease.session_epoch {
            (&mut first, left, &mut second, right)
        } else {
            (&mut second, right, &mut first, left)
        };
    assert_eq!(
        current_store.authoritative_lease().await.unwrap(),
        current.lease
    );

    let wires = vec![GOLDEN_WIRE.to_vec()];
    assert_eq!(
        stale_store
            .append_event_batch(
                stale.lease,
                event_batch(b"stale", [3; 32], b"stale-batch", &initial.cursor, &wires,),
            )
            .await
            .expect_err("superseded epoch is denied before Event effects"),
        PostgresSyncError::SessionSuperseded
    );

    let admin = connect(&admin_url).await;
    let counts = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.hub_sync_operations),
                (SELECT count(*) FROM engram.hub_sync_sessions)",
            &[],
        )
        .await
        .expect("durable counts are readable");
    assert_eq!(counts.get::<_, i64>(0), 0);
    assert_eq!(counts.get::<_, i64>(1), 0);
    assert_eq!(counts.get::<_, i64>(2), 3);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_sync_failure_rolls_back_event_receipt_and_cursor() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000041"), VERSION, None)
        .await
        .expect("first session commits");
    let admin = connect(&admin_url).await;
    admin
        .batch_execute(
            "CREATE FUNCTION public.fail_sync_operation()
             RETURNS trigger LANGUAGE plpgsql AS $function$
             BEGIN
                 RAISE EXCEPTION 'injected sync operation failure';
             END $function$;
             CREATE TRIGGER fail_sync_operation
             BEFORE INSERT ON engram.hub_sync_operations
             FOR EACH ROW EXECUTE FUNCTION public.fail_sync_operation();",
        )
        .await
        .expect("acceptance probe installs an operation failure");

    let wires = vec![GOLDEN_WIRE.to_vec()];
    assert_eq!(
        store
            .append_event_batch(
                session.lease,
                event_batch(
                    b"message-fail",
                    [4; 32],
                    b"batch-fail",
                    &session.cursor,
                    &wires,
                ),
            )
            .await
            .expect_err("operation failure aborts the entire transaction"),
        PostgresSyncError::Database
    );

    let counts = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.event_admission_records),
                (SELECT count(*) FROM engram.event_projection_outbox),
                (SELECT count(*) FROM engram.hub_sync_operations),
                (SELECT count(*) FROM engram.hub_sync_event_results),
                (SELECT count(*) FROM engram.hub_sync_checkpoints)",
            &[],
        )
        .await
        .expect("atomic rollback counts are readable");
    assert_eq!(counts.get::<_, i64>(0), 0);
    assert_eq!(counts.get::<_, i64>(1), 0);
    assert_eq!(counts.get::<_, i64>(2), 0);
    assert_eq!(counts.get::<_, i64>(3), 0);
    assert_eq!(counts.get::<_, i64>(4), 0);
    assert_eq!(counts.get::<_, i64>(5), 1, "initial cursor remains exact");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one PostgreSQL lifecycle proves runtime observation replay/order/close rules"
)]
async fn postgres_runtime_observations_are_append_only_and_forward_ordered() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000051"), VERSION, None)
        .await
        .expect("runtime observation session commits");

    let first_gap_raw = runtime_message(
        b"runtime-message-first-gap",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&first_gap_raw),
            )
            .await
            .expect_err("the first lifecycle fact must use producer revision one"),
        PostgresSyncError::IdempotencyConflict
    );

    let first_raw = runtime_message(
        b"runtime-message-1",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let first = store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_raw),
        )
        .await
        .expect("first heartbeat commits");
    assert_eq!(first.application, OperationApplication::Applied);
    assert_eq!(first.kind, RuntimeObservationKind::Heartbeat);
    assert_eq!(
        first.transport_profile,
        RuntimeTransportProfile::LocalDevelopmentOnly
    );
    let heartbeat_wire = first.canonical_observation_bytes.clone();
    assert!(!heartbeat_wire.is_empty());
    assert_ne!(first.server_observation_id, Uuid::nil());

    let replay_raw = runtime_message(
        b"runtime-message-1",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let replay = store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&replay_raw),
        )
        .await
        .expect("same scoped message and digest replay");
    assert_eq!(replay.application, OperationApplication::Replayed);
    assert_eq!(replay.server_observation_id, first.server_observation_id);
    assert_eq!(
        replay.transport_profile,
        RuntimeTransportProfile::LocalDevelopmentOnly,
        "replay returns the committed provenance rather than rewriting it"
    );

    let profile_conflict_raw = runtime_message(
        b"runtime-message-1",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::WorkloadMtls,
                validated_runtime_observation(&profile_conflict_raw),
            )
            .await
            .expect_err("a replay under another server-derived profile conflicts"),
        PostgresSyncError::IdempotencyConflict
    );

    let conflict_raw = runtime_message(
        b"runtime-message-1",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&conflict_raw),
            )
            .await
            .expect_err("same message with another digest conflicts"),
        PostgresSyncError::IdempotencyConflict
    );

    let later_raw = runtime_message(
        b"runtime-message-3",
        session.lease.session_id,
        3,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&later_raw),
            )
            .await
            .expect_err("a forward revision gap must fail closed"),
        PostgresSyncError::IdempotencyConflict
    );

    let second_raw = runtime_message(
        b"runtime-message-2",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Heartbeat,
    );
    let second = store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&second_raw),
        )
        .await
        .expect("the contiguous second revision commits");
    assert_eq!(second.application, OperationApplication::Applied);

    let stale_raw = runtime_message(
        b"runtime-message-2-conflict",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&stale_raw),
            )
            .await
            .expect_err("unused lower revision cannot perturb history"),
        PostgresSyncError::IdempotencyConflict
    );

    let goodbye_raw = runtime_message(
        b"runtime-message-3",
        session.lease.session_id,
        3,
        RuntimeObservationKind::Goodbye,
    );
    let goodbye = store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::WorkloadMtls,
            validated_runtime_observation(&goodbye_raw),
        )
        .await
        .expect("explicit clean Goodbye commits");
    assert_eq!(goodbye.kind, RuntimeObservationKind::Goodbye);
    assert_eq!(
        goodbye.transport_profile,
        RuntimeTransportProfile::WorkloadMtls
    );

    let mut inspector = connect(&database_url).await;
    let projected = inspect_runtime(&mut inspector)
        .await
        .expect("Inspector reads the accepted runtime lifecycle");
    let projected_goodbye = projected
        .iter()
        .find(|observation| observation.lifecycle_kind.code() == "GOODBYE")
        .expect("Inspector retains the accepted Goodbye");
    assert_eq!(
        projected_goodbye.lifecycle_transport.profile, "WORKLOAD_MTLS",
        "Inspector preserves the stored server-owned transport profile"
    );
    assert_eq!(
        projected_goodbye.lifecycle_transport.authentication,
        "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
        "Inspector derives authentication only from the stored transport profile"
    );

    let after_goodbye_raw = runtime_message(
        b"runtime-message-4",
        session.lease.session_id,
        4,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&after_goodbye_raw),
            )
            .await
            .expect_err("transport/application cannot append after explicit close"),
        PostgresSyncError::IdempotencyConflict
    );

    let next_session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000052"), VERSION, None)
        .await
        .expect("a new stream can supersede the closed observation session");
    let cross_session_replay_raw = runtime_message(
        b"runtime-message-1",
        next_session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                next_session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&cross_session_replay_raw),
            )
            .await
            .expect_err("a prior-session message cannot replay into a new lifecycle"),
        PostgresSyncError::IdempotencyConflict
    );

    let mut app = connect(&database_url).await;
    assert_eq!(
        visible_runtime_count(&mut app, TENANT_ID, SITE_ID, PURPOSE).await,
        3,
        "application SELECT sees rows only in the trusted context"
    );
    assert_eq!(
        visible_runtime_count(&mut app, TENANT_ID, SITE_ID, "wrong-purpose").await,
        0,
        "purpose escape is hidden by the restrictive RLS policy"
    );

    let admin = connect(&admin_url).await;
    let row = admin
        .query_one(
            "SELECT count(*),
                    min(producer_revision)::text,
                    max(producer_revision)::text,
                    bool_and(transport_profile IN ('LOCAL_DEVELOPMENT_ONLY', 'WORKLOAD_MTLS')),
                    (SELECT canonical_observation_bytes
                       FROM engram.hub_sync_runtime_observations
                      WHERE message_id = $1),
                    (SELECT observation_kind
                       FROM engram.hub_sync_runtime_observations
                      WHERE message_id = $2)
               FROM engram.hub_sync_runtime_observations",
            &[
                &b"runtime-message-1".as_slice(),
                &b"runtime-message-3".as_slice(),
            ],
        )
        .await
        .expect("runtime observation rows are readable by admin");
    assert_eq!(row.get::<_, i64>(0), 3);
    assert_eq!(row.get::<_, String>(1), "1");
    assert_eq!(row.get::<_, String>(2), "3");
    assert!(row.get::<_, bool>(3));
    assert_eq!(row.get::<_, Vec<u8>>(4), heartbeat_wire);
    assert_eq!(row.get::<_, String>(5), "GOODBYE");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_writer_enforces_robot_boot_row_budget() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("runtime quota store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000085"), VERSION, None)
        .await
        .expect("runtime quota session commits");
    let first_raw = runtime_message(
        b"runtime-quota-first",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_raw),
        )
        .await
        .expect("first canonical heartbeat commits");

    let mut app = connect(&database_url).await;
    admin
        .batch_execute("ALTER TABLE engram.hub_sync_runtime_observations DISABLE TRIGGER USER")
        .await
        .expect("disposable fixture temporarily disables the per-row guard");
    assert_eq!(
        insert_runtime_observation_series(
            &mut app,
            session.lease,
            2,
            i64::try_from(MAX_RUNTIME_OBSERVATIONS).expect("row cap fits i64"),
            1,
            PURPOSE,
        )
        .await
        .expect("rows through the exact cap commit"),
        MAX_RUNTIME_OBSERVATIONS - 1
    );
    admin
        .batch_execute("ALTER TABLE engram.hub_sync_runtime_observations ENABLE TRIGGER USER")
        .await
        .expect("disposable fixture restores the per-row guard");

    let replay = store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_raw),
        )
        .await
        .expect("exact replay remains available at the cap");
    assert_eq!(replay.application, OperationApplication::Replayed);

    let over_limit_revision = MAX_RUNTIME_OBSERVATIONS + 1;
    let over_limit_raw = runtime_message(
        b"runtime-quota-over-limit",
        session.lease.session_id,
        over_limit_revision,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&over_limit_raw),
            )
            .await,
        Err(PostgresSyncError::RuntimeObservationLimit)
    );
    assert!(
        insert_runtime_observation_series(
            &mut app,
            session.lease,
            i64::try_from(over_limit_revision).expect("over-limit revision fits i64"),
            i64::try_from(over_limit_revision).expect("over-limit revision fits i64"),
            1,
            PURPOSE,
        )
        .await
        .is_err(),
        "direct application-role inserts cannot bypass the row cap"
    );

    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.hub_sync_runtime_observations",
            &[],
        )
        .await
        .expect("runtime row count is readable")
        .get(0);
    assert_eq!(
        count,
        i64::try_from(MAX_RUNTIME_OBSERVATIONS).expect("row cap fits i64")
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_rejects_wildcard_purpose_rows() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let wildcard_scope =
        LocalSyncScope::try_new(scope().trusted().clone(), uuid(SOURCE_ACTOR_ID), "*")
            .expect("the shared sync Scope still permits a wildcard purpose");
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, wildcard_scope, &registry, policy())
            .await
            .expect("wildcard sync session store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000086"), VERSION, None)
        .await
        .expect("wildcard sync session commits");
    let raw = runtime_message(
        b"runtime-wildcard-purpose",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&raw),
            )
            .await,
        Err(PostgresSyncError::InvalidScope),
        "Hub runtime capture requires one concrete purpose"
    );

    let mut app = connect(&database_url).await;
    assert!(
        insert_runtime_observation_series(&mut app, session.lease, 1, 1, 1, "*")
            .await
            .is_err(),
        "direct application-role inserts cannot create a cross-purpose runtime row"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_rejects_concrete_rows_on_wildcard_sessions() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let wildcard_scope =
        LocalSyncScope::try_new(scope().trusted().clone(), uuid(SOURCE_ACTOR_ID), "*")
            .expect("the shared sync Scope still permits a wildcard purpose");
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, wildcard_scope, &registry, policy())
            .await
            .expect("wildcard sync session store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000087"), VERSION, None)
        .await
        .expect("wildcard sync session commits");

    assert!(
        insert_runtime_observation_series(
            &mut connect(&database_url).await,
            session.lease,
            1,
            1,
            1,
            PURPOSE
        )
        .await
        .is_err(),
        "direct application-role runtime rows must match the referenced session purpose"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_rejects_rows_with_mismatched_session_purpose() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("concrete sync session store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000088"), VERSION, None)
        .await
        .expect("concrete sync session commits");

    assert!(
        insert_runtime_observation_series(
            &mut connect(&database_url).await,
            session.lease,
            1,
            1,
            1,
            "other-purpose",
        )
        .await
        .is_err(),
        "direct application-role runtime rows must match the referenced session purpose"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_replay_rejects_malformed_stored_canonical_body() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000071"), VERSION, None)
        .await
        .expect("runtime replay session commits");
    let raw = runtime_message(
        b"malformed-stored-runtime",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let mut app = connect(&database_url).await;
    insert_app_runtime_observation(
        &mut app,
        session.lease,
        raw.message().message_id.clone(),
        raw.operation_digest().to_vec(),
        1,
        "HEARTBEAT",
        "LOCAL_DEVELOPMENT_ONLY",
        1_700_000_000,
        123,
        vec![0],
    )
    .await;

    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&raw),
            )
            .await,
        Err(PostgresSyncError::InvalidStoredState),
        "a replay must validate the retained canonical body before returning Replayed"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_replay_rejects_tampered_stored_indexed_field() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000074"), VERSION, None)
        .await
        .expect("tampered replay session commits");
    let raw = runtime_message(
        b"tampered-stored-runtime",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let seed = runtime_message(
        b"tampered-stored-seed",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&seed),
        )
        .await
        .expect("tampered replay session has a valid heartbeat prefix");
    let mut app = connect(&database_url).await;
    insert_app_runtime_observation(
        &mut app,
        session.lease,
        raw.message().message_id.clone(),
        raw.operation_digest().to_vec(),
        2,
        "HEARTBEAT",
        "LOCAL_DEVELOPMENT_ONLY",
        1_700_000_000,
        123,
        raw.body_wire().to_vec(),
    )
    .await;

    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&raw),
            )
            .await,
        Err(PostgresSyncError::InvalidStoredState),
        "a canonical body and duplicated producer revision must agree before replay"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_goodbye_and_heartbeat_race_is_serialized() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut first_store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("first local sync store opens");
    let session = first_store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000072"), VERSION, None)
        .await
        .expect("runtime concurrency session commits");
    let first_raw = runtime_message(
        b"runtime-race-first",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    first_store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_raw),
        )
        .await
        .expect("first heartbeat commits");

    let mut second_store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("second local sync store opens");
    let goodbye_raw = runtime_message(
        b"runtime-race-goodbye",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Goodbye,
    );
    let heartbeat_raw = runtime_message(
        b"runtime-race-heartbeat",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Heartbeat,
    );
    let (goodbye, heartbeat) = tokio::join!(
        first_store.append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::WorkloadMtls,
            validated_runtime_observation(&goodbye_raw),
        ),
        second_store.append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&heartbeat_raw),
        ),
    );
    let applied = [goodbye.as_ref(), heartbeat.as_ref()]
        .into_iter()
        .filter(|result| {
            matches!(
                result,
                Ok(observation) if observation.application == OperationApplication::Applied
            )
        })
        .count();
    assert_eq!(
        applied, 1,
        "the close race can create only one revision-two row"
    );
    assert!(
        matches!(
            (&goodbye, &heartbeat),
            (Ok(observation), Err(PostgresSyncError::IdempotencyConflict))
                if observation.kind == RuntimeObservationKind::Goodbye
        ) || matches!(
            (&goodbye, &heartbeat),
            (Err(PostgresSyncError::IdempotencyConflict), Ok(observation))
                if observation.kind == RuntimeObservationKind::Heartbeat
        )
    );

    let admin = connect(&admin_url).await;
    let row = admin
        .query_one(
            "SELECT count(*), max(producer_revision)::text
               FROM engram.hub_sync_runtime_observations
              WHERE session_id = $1",
            &[&session.lease.session_id],
        )
        .await
        .expect("runtime race rows are readable by admin");
    assert_eq!(row.get::<_, i64>(0), 2);
    assert_eq!(row.get::<_, String>(1), "2");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_direct_goodbye_inserts_serialize_before_close_check() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000073"), VERSION, None)
        .await
        .expect("direct-concurrency session commits");
    let first_heartbeat = runtime_message(
        b"runtime-direct-goodbye-heartbeat",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_heartbeat),
        )
        .await
        .expect("direct-concurrency heartbeat commits");
    let first_raw = runtime_message(
        b"runtime-direct-goodbye-1",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Goodbye,
    );
    let second_raw = runtime_message(
        b"runtime-direct-goodbye-2",
        session.lease.session_id,
        2,
        RuntimeObservationKind::Goodbye,
    );

    let mut first_client = connect(&database_url).await;
    let first_transaction = first_client
        .transaction()
        .await
        .expect("first direct insert transaction starts");
    configure_app_context(&first_transaction, PURPOSE).await;
    insert_raw_goodbye_in_transaction(
        &first_transaction,
        session.lease,
        &first_raw,
        Uuid::now_v7(),
    )
    .await
    .expect("first direct Goodbye insert reaches the uncommitted trigger lock");

    let second_task = tokio::spawn(insert_raw_goodbye(
        database_url.clone(),
        session.lease,
        second_raw,
    ));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        !second_task.is_finished(),
        "the second direct insert must wait on the shared Scope advisory lock"
    );

    first_transaction
        .commit()
        .await
        .expect("first direct Goodbye commits");
    let second_result = second_task.await.expect("second direct insert task joins");
    assert!(
        second_result.is_err(),
        "the serialized second Goodbye must fail after the committed close"
    );

    let admin = connect(&admin_url).await;
    let row = admin
        .query_one(
            "SELECT count(*), count(*) FILTER (WHERE observation_kind = 'GOODBYE')
               FROM engram.hub_sync_runtime_observations
              WHERE session_id = $1",
            &[&session.lease.session_id],
        )
        .await
        .expect("direct Goodbye rows are readable by admin");
    assert_eq!(row.get::<_, i64>(0), 2);
    assert_eq!(row.get::<_, i64>(1), 1);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_direct_inserts_require_heartbeat_first_and_contiguous_revision() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("direct lifecycle session opens");
    let first_session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000075"), VERSION, None)
        .await
        .expect("first direct lifecycle session commits");

    let first_goodbye = runtime_message(
        b"runtime-direct-goodbye-without-heartbeat",
        first_session.lease.session_id,
        1,
        RuntimeObservationKind::Goodbye,
    );
    assert!(
        insert_raw_goodbye(database_url.clone(), first_session.lease, first_goodbye,)
            .await
            .is_err(),
        "a direct Goodbye must not become the first lifecycle row"
    );

    let second_session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000076"), VERSION, None)
        .await
        .expect("second direct lifecycle session commits");
    let first_heartbeat = runtime_message(
        b"runtime-direct-heartbeat",
        second_session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let mut app = connect(&database_url).await;
    insert_app_runtime_observation(
        &mut app,
        second_session.lease,
        first_heartbeat.message().message_id.clone(),
        first_heartbeat.operation_digest().to_vec(),
        1,
        "HEARTBEAT",
        "LOCAL_DEVELOPMENT_ONLY",
        1_700_000_000,
        123,
        first_heartbeat.body_wire().to_vec(),
    )
    .await;

    let skipped_goodbye = runtime_message(
        b"runtime-direct-goodbye-gap",
        second_session.lease.session_id,
        3,
        RuntimeObservationKind::Goodbye,
    );
    assert!(
        insert_raw_goodbye(database_url.clone(), second_session.lease, skipped_goodbye,)
            .await
            .is_err(),
        "a direct lifecycle row must not skip a producer revision"
    );

    let contiguous_goodbye = runtime_message(
        b"runtime-direct-goodbye-contiguous",
        second_session.lease.session_id,
        2,
        RuntimeObservationKind::Goodbye,
    );
    insert_raw_goodbye(database_url, second_session.lease, contiguous_goodbye)
        .await
        .expect("a direct Goodbye after the contiguous heartbeat may commit");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_direct_insert_recorded_at_is_server_stamped() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("server timestamp session opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000077"), VERSION, None)
        .await
        .expect("server timestamp session commits");
    let raw = runtime_message(
        b"runtime-direct-forged-recorded-at",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let forged = DateTime::<Utc>::from_timestamp(1, 0).expect("sentinel timestamp");
    let mut app = connect(&database_url).await;
    insert_app_runtime_observation_with_recorded_at(
        &mut app,
        session.lease,
        raw.message().message_id.clone(),
        raw.operation_digest().to_vec(),
        1,
        "HEARTBEAT",
        "LOCAL_DEVELOPMENT_ONLY",
        1_700_000_000,
        123,
        raw.body_wire().to_vec(),
        forged,
    )
    .await;

    let admin = connect(&admin_url).await;
    let recorded_at = admin
        .query_one(
            "SELECT recorded_at
               FROM engram.hub_sync_runtime_observations
              WHERE message_id = $1",
            &[&raw.message().message_id],
        )
        .await
        .expect("runtime row is readable by admin")
        .get::<_, DateTime<Utc>>(0);
    assert_ne!(
        recorded_at, forged,
        "an app-role insert must not control the server recording timestamp"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_inspector_rejects_runtime_body_column_and_digest_mismatch() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("Inspector validation session opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000078"), VERSION, None)
        .await
        .expect("Inspector validation session commits");
    let raw = runtime_message(
        b"runtime-inspector-mismatched-indexes",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let mut app = connect(&database_url).await;
    insert_app_runtime_observation(
        &mut app,
        session.lease,
        raw.message().message_id.clone(),
        vec![0; 32],
        1,
        "HEARTBEAT",
        "LOCAL_DEVELOPMENT_ONLY",
        1_700_000_000,
        123,
        raw.body_wire().to_vec(),
    )
    .await;

    assert_eq!(
        inspect_runtime(&mut app).await,
        Err(SyncInspectorReadError::InvalidStoredState),
        "Inspector must reject a canonical body whose duplicated columns or digest disagree"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_inspector_rejects_malformed_goodbye_before_offline_projection() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000061"), VERSION, None)
        .await
        .expect("Inspector malformed-row session commits");
    let heartbeat = runtime_message(
        b"malformed-goodbye-prefix",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&heartbeat),
        )
        .await
        .expect("Inspector malformed-row session has a valid heartbeat prefix");

    let malformed = SyncGoodbye {
        safe_reason: "x".repeat(1_025),
        clean_shutdown: false,
        producer_revision: 2,
        observed_at: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 123,
        }),
    };
    let mut app = connect(&database_url).await;
    insert_app_runtime_observation(
        &mut app,
        session.lease,
        b"malformed-goodbye".to_vec(),
        operation_digest(BodyKind::Goodbye, &malformed.encode_to_vec()).to_vec(),
        2,
        "GOODBYE",
        "WORKLOAD_MTLS",
        1_700_000_000,
        123,
        malformed.encode_to_vec(),
    )
    .await;

    assert_eq!(
        inspect_runtime(&mut app).await,
        Err(SyncInspectorReadError::InvalidStoredState),
        "an app-role row with malformed Goodbye fields must not project OFFLINE"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn postgres_runtime_writer_enforces_robot_boot_byte_budget() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut store =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("runtime byte quota store opens");
    let session = store
        .begin_session(uuid("01989abc-0000-7000-8000-000000000062"), VERSION, None)
        .await
        .expect("runtime byte quota session commits");
    let first_raw = runtime_message(
        b"runtime-byte-quota-first",
        session.lease.session_id,
        1,
        RuntimeObservationKind::Heartbeat,
    );
    let first_body_bytes =
        u64::try_from(first_raw.body_wire().len()).expect("body length fits u64");
    store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_raw),
        )
        .await
        .expect("first canonical heartbeat commits");

    let maximum_body_bytes =
        u64::try_from(engram_hub::sync::postgres::MAX_RUNTIME_OBSERVATION_BYTES)
            .expect("per-row body cap fits u64");
    let full_body_rows = 15_u64;
    let final_body_bytes = MAX_RUNTIME_OBSERVATION_BYTES
        .checked_sub(first_body_bytes + full_body_rows * maximum_body_bytes)
        .expect("fixture leaves a positive exact-bound remainder");
    assert!((1..=maximum_body_bytes).contains(&final_body_bytes));

    let mut app = connect(&database_url).await;
    assert_eq!(
        insert_runtime_observation_series(
            &mut app,
            session.lease,
            2,
            i64::try_from(full_body_rows + 1).expect("fixture revision fits i64"),
            i32::try_from(maximum_body_bytes).expect("per-row body cap fits i32"),
            PURPOSE,
        )
        .await
        .expect("full-size bodies through revision sixteen commit"),
        full_body_rows
    );
    assert_eq!(
        insert_runtime_observation_series(
            &mut app,
            session.lease,
            17,
            17,
            i32::try_from(final_body_bytes).expect("final body remainder fits i32"),
            PURPOSE,
        )
        .await
        .expect("the exact aggregate byte boundary commits"),
        1
    );

    let replay = store
        .append_runtime_observation(
            session.lease,
            RuntimeTransportProfile::LocalDevelopmentOnly,
            validated_runtime_observation(&first_raw),
        )
        .await
        .expect("exact replay remains available at the byte cap");
    assert_eq!(replay.application, OperationApplication::Replayed);

    let over_limit_raw = runtime_message(
        b"runtime-byte-quota-over-limit",
        session.lease.session_id,
        18,
        RuntimeObservationKind::Heartbeat,
    );
    assert_eq!(
        store
            .append_runtime_observation(
                session.lease,
                RuntimeTransportProfile::LocalDevelopmentOnly,
                validated_runtime_observation(&over_limit_raw),
            )
            .await,
        Err(PostgresSyncError::RuntimeObservationLimit)
    );
    assert!(
        insert_runtime_observation_series(&mut app, session.lease, 18, 18, 1, PURPOSE)
            .await
            .is_err(),
        "direct application-role inserts cannot bypass the byte cap"
    );

    let admin = connect(&admin_url).await;
    assert_eq!(
        runtime_usage(&admin).await,
        ("17".to_owned(), MAX_RUNTIME_OBSERVATION_BYTES.to_string())
    );
}
