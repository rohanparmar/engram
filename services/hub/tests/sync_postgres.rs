use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::SyncCursor;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::sync::postgres::{
    LocalEventStatus, LocalSyncCursor, LocalSyncScope, OperationApplication, PostgresSyncError,
    PostgresSyncStore, ValidatedEventBatch,
};
use engram_hub::sync::state::TrustedSyncScope;
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, NoTls};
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
