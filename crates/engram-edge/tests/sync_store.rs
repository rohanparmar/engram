use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use engram_core::proto::{
    sync_message, EngramErrorCode, ErrorDetail, EventAppendReasonCode, EventAppendStatus,
    EventEnvelope, HubDurabilityAuthority, HubDurabilityReceipt, ProtocolVersion, SyncCursor,
    SyncEventAck, SyncEventResult, SyncHelloAck, SyncMessage, SyncSession,
};
use engram_core::sync::operation_digest;
use engram_edge::sync::protocol::{
    build_hello, validate_event_ack_with_durable_sequences, validate_hello_ack,
    LocalEventResultStatus, LocalSyncScope, ValidatedHelloAck, ValidatedLocalEventAck,
};
use engram_edge::sync::store::{
    AckApplication, BatchIdentity, EdgeSyncStore, LocalSyncPeerId, SyncStoreError,
};
use engram_ledger::EdgeLedger;
use prost::Message;
use rusqlite::{params, Connection, TransactionBehavior};
use sha2::{Digest as _, Sha256};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
type OutboxFact = (Vec<u8>, Option<Vec<u8>>, Option<String>);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        for _ in 0..1_000 {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "engram-edge-sync-store-test-{}-{sequence}",
                std::process::id()
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique test directory",
        ))
    }

    fn database(&self) -> PathBuf {
        self.0.join("edge.sqlite3")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn uuid_v7(seed: u8) -> [u8; 16] {
    let mut value = [seed; 16];
    value[6] = 0x70 | (seed & 0x0f);
    value[8] = 0x80 | (seed & 0x3f);
    value
}

fn scope() -> LocalSyncScope {
    LocalSyncScope::try_new(uuid_v7(1), uuid_v7(2), uuid_v7(3), uuid_v7(4)).unwrap()
}

fn cursor(scope: LocalSyncScope, seed: u8, resolved: Option<u64>) -> SyncCursor {
    SyncCursor {
        opaque_token: vec![seed; 32],
        durably_resolved_through_source_sequence: resolved,
        tenant_id: scope.tenant_id().to_vec(),
        site_id: scope.site_id().to_vec(),
        robot_id: scope.robot_id().to_vec(),
        robot_boot_id: scope.robot_boot_id().to_vec(),
        checkpoint_receipt_id: vec![seed; 16],
    }
}

fn batch_identity(seed: u8) -> BatchIdentity {
    BatchIdentity::try_new(uuid_v7(seed), uuid_v7(seed + 1), uuid_v7(seed + 2)).unwrap()
}

fn validated_hello(scope: &LocalSyncScope, cursor: &SyncCursor) -> ValidatedHelloAck {
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let request = build_hello(
        scope,
        &offered,
        &[],
        Some(cursor.clone()),
        uuid_v7(91),
        uuid_v7(92),
    )
    .unwrap();
    let body = SyncHelloAck {
        maximum_event_batch_size: 64,
        selected_version: Some(ProtocolVersion {
            canonical_semver: "1.0.0-draft.1".to_owned(),
        }),
        resume_cursor: Some(cursor.clone()),
        session: Some(SyncSession {
            session_id: uuid_v7(93).to_vec(),
            session_epoch: 1,
            tenant_id: scope.tenant_id().to_vec(),
            site_id: scope.site_id().to_vec(),
            robot_id: scope.robot_id().to_vec(),
            robot_boot_id: scope.robot_boot_id().to_vec(),
        }),
        ..SyncHelloAck::default()
    };
    let body_wire = body.encode_to_vec();
    let response = SyncMessage {
        message_id: uuid_v7(94).to_vec(),
        trace_id: uuid_v7(92).to_vec(),
        session_id: uuid_v7(93).to_vec(),
        in_reply_to_message_id: uuid_v7(91).to_vec(),
        operation_digest: operation_digest(4, &body_wire).to_vec(),
        body: Some(sync_message::Body::HelloAck(body)),
    };
    validate_hello_ack(scope, &offered, Some(cursor), false, &request, &response).unwrap()
}

fn insert_event(path: &Path, scope: LocalSyncScope, event_id: [u8; 16], sequence: u64) -> Vec<u8> {
    let wire = EventEnvelope {
        event_id: event_id.to_vec(),
        tenant_id: scope.tenant_id().to_vec(),
        site_id: scope.site_id().to_vec(),
        robot_id: scope.robot_id().to_vec(),
        robot_boot_id: scope.robot_boot_id().to_vec(),
        source_sequence: Some(sequence),
        ..EventEnvelope::default()
    }
    .encode_to_vec();
    let connection = Connection::open(path).unwrap();
    connection
        .execute(
            "INSERT INTO edge_events_v1 (
                event_id, tenant_id, site_id, source_actor_id, robot_id,
                robot_boot_id, source_sequence, observed_at_seconds,
                observed_at_nanos, recorded_at_seconds, recorded_at_nanos,
                clock_uncertainty_ms, hlc_physical_time_ms,
                hlc_logical_counter, hlc_node_id,
                hlc_source_clock_uncertainty_ms, event_type, schema_version,
                payload_type_url, trace_id, content_hash, privacy_class,
                retention_class, protobuf, schema_receipt, integrity_profile,
                integrity_receipt, source_policy_profile, source_policy_receipt,
                admission_scope, policy_snapshot_sha256, policy_epoch
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 0, 2, 0, 0, 1, 0, ?8, 0,
                'engram.test.v1', '1', 'type.googleapis.com/engram.test.v1',
                ?9, ?10, 1, 1, ?11, ?12, 'test-integrity', ?13,
                'test-source-policy', ?14, 'local-development-only', ?15,
                '00000000000000000001'
             )",
            params![
                event_id,
                scope.tenant_id(),
                scope.site_id(),
                uuid_v7(90),
                scope.robot_id(),
                scope.robot_boot_id(),
                format!("{sequence:020}"),
                [1_u8],
                [2_u8; 16],
                [3_u8; 32],
                wire,
                [4_u8; 161],
                [5_u8; 125],
                [6_u8; 42],
                [7_u8; 32],
            ],
        )
        .unwrap();
    wire
}

fn result_for(
    input_index: usize,
    event_id: [u8; 16],
    wire: &[u8],
    status: LocalEventResultStatus,
    batch_id: [u8; 16],
    response_trace_id: [u8; 16],
) -> SyncEventResult {
    let success = matches!(
        status,
        LocalEventResultStatus::Accepted | LocalEventResultStatus::Duplicate
    );
    let retryable = status == LocalEventResultStatus::Retryable;
    let wire_sha256: [u8; 32] = Sha256::digest(wire).into();
    SyncEventResult {
        input_index: u32::try_from(input_index).unwrap(),
        event_id: event_id.to_vec(),
        event_wire_sha256: wire_sha256.to_vec(),
        status: match status {
            LocalEventResultStatus::Accepted => EventAppendStatus::Accepted as i32,
            LocalEventResultStatus::Duplicate => EventAppendStatus::Duplicate as i32,
            LocalEventResultStatus::Retryable => EventAppendStatus::RetryableError as i32,
            LocalEventResultStatus::Rejected => EventAppendStatus::Rejected as i32,
            LocalEventResultStatus::Quarantined => EventAppendStatus::Quarantined as i32,
        },
        reason_code: if success {
            EventAppendReasonCode::Unspecified as i32
        } else if retryable {
            EventAppendReasonCode::StorageUnavailable as i32
        } else {
            EventAppendReasonCode::InvalidEnvelope as i32
        },
        error: (!success).then_some(ErrorDetail {
            code: if retryable {
                EngramErrorCode::Retryable as i32
            } else {
                EngramErrorCode::InvalidArgument as i32
            },
            human_safe_message: "bounded local result".to_owned(),
            retryable,
            trace_id: response_trace_id.to_vec(),
            suggested_recovery: "follow local retry policy".to_owned(),
            ..ErrorDetail::default()
        }),
        durability_receipt: success.then_some(HubDurabilityReceipt {
            receipt_id: uuid_v7(31).to_vec(),
            operation_id: batch_id.to_vec(),
            object_digest: wire_sha256.to_vec(),
            durable_object_ids: vec![event_id.to_vec()],
            session_id: uuid_v7(32).to_vec(),
            authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
            ..HubDurabilityReceipt::default()
        }),
    }
}

fn acknowledgement(
    scope: &LocalSyncScope,
    pending: &engram_edge::sync::store::PendingEventBatch,
    committed_cursor: SyncCursor,
    event_ids: &[[u8; 16]],
    wires: &[Vec<u8>],
    statuses: &[LocalEventResultStatus],
    previously_durable_sequences: &[u64],
) -> ValidatedLocalEventAck {
    let session_id = uuid_v7(33);
    let request = SyncMessage {
        message_id: pending.message_id().to_vec(),
        trace_id: pending.trace_id().to_vec(),
        session_id: session_id.to_vec(),
        operation_digest: pending.operation_digest().to_vec(),
        body: Some(sync_message::Body::EventBatch(pending.body().clone())),
        ..SyncMessage::default()
    };
    let body = SyncEventAck {
        batch_id: pending.batch_id().to_vec(),
        committed_cursor: Some(committed_cursor),
        batch_hash: pending.batch_hash().to_vec(),
        sync_results: statuses
            .iter()
            .enumerate()
            .map(|(index, status)| {
                result_for(
                    index,
                    event_ids[index],
                    &wires[index],
                    *status,
                    pending.batch_id(),
                    pending.trace_id(),
                )
            })
            .collect(),
        ..SyncEventAck::default()
    };
    let canonical_ack_body_bytes = body.encode_to_vec();
    let response = SyncMessage {
        message_id: uuid_v7(40).to_vec(),
        trace_id: pending.trace_id().to_vec(),
        session_id: session_id.to_vec(),
        in_reply_to_message_id: pending.message_id().to_vec(),
        operation_digest: operation_digest(6, &canonical_ack_body_bytes).to_vec(),
        body: Some(sync_message::Body::EventAck(body)),
    };
    validate_event_ack_with_durable_sequences(
        scope,
        &request,
        &response,
        previously_durable_sequences,
    )
    .unwrap()
}

fn assert_direct_head_clear_without_results_is_rejected(
    path: &Path,
    pending: &engram_edge::sync::store::PendingEventBatch,
    committed: &SyncCursor,
) {
    let mut connection = Connection::open(path).unwrap();
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let operation_order: i64 = transaction
        .query_row(
            "SELECT pending_operation_order
             FROM edge_sync_heads_v1
             WHERE pending_operation_order IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    transaction
        .execute(
            "INSERT INTO edge_sync_event_acks_v1 (
                operation_order, response_message_id,
                response_operation_digest, batch_id, batch_hash,
                committed_cursor_token, committed_cursor_receipt_id,
                committed_resolved_source_sequence, canonical_cursor_bytes,
                canonical_ack_body_bytes, authority_scope
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                operation_order,
                uuid_v7(80),
                [8_u8; 32],
                pending.batch_id(),
                pending.batch_hash(),
                committed.opaque_token,
                committed.checkpoint_receipt_id,
                committed
                    .durably_resolved_through_source_sequence
                    .map(|value| format!("{value:020}")),
                committed.encode_to_vec(),
                [9_u8],
                "LOCAL_DEVELOPMENT_ONLY",
            ],
        )
        .unwrap();
    let attempted = transaction.execute(
        "UPDATE edge_sync_heads_v1
         SET cursor_token = ?1,
             cursor_receipt_id = ?2,
             resolved_source_sequence = ?3,
             canonical_cursor_bytes = ?4,
             pending_operation_order = NULL
         WHERE pending_operation_order = ?5",
        params![
            committed.opaque_token,
            committed.checkpoint_receipt_id,
            committed
                .durably_resolved_through_source_sequence
                .map(|value| format!("{value:020}")),
            committed.encode_to_vec(),
            operation_order,
        ],
    );
    assert!(
        attempted.is_err(),
        "database trigger must reject clearing a pending head without one exact result per input"
    );
    transaction.rollback().unwrap();
}

#[test]
fn eligibility_probe_does_not_stage_and_pending_batch_reopens_byte_identically() {
    let directory = TempDir::new().unwrap();
    let path = directory.database();
    drop(EdgeLedger::open(&path).unwrap());
    let scope = scope();
    let second = insert_event(&path, scope, uuid_v7(12), 2);
    let first = insert_event(&path, scope, uuid_v7(11), 1);
    let peer = LocalSyncPeerId::try_new(uuid_v7(10)).unwrap();
    let initial = cursor(scope, 1, None);
    let hello = validated_hello(&scope, &initial);
    let mut store = EdgeSyncStore::open(&path, peer).unwrap();
    assert_eq!(
        store
            .install_initial_cursor(&scope, &hello)
            .unwrap()
            .proto(),
        &initial
    );
    assert!(store.has_eligible_event(&scope).unwrap());
    assert!(store
        .resume_state(&scope)
        .unwrap()
        .unwrap()
        .pending()
        .is_none());

    let staged = store
        .stage_next_event_batch(&scope, batch_identity(20), 2)
        .unwrap()
        .unwrap();
    assert_eq!(staged.body().event_wires, [first, second]);
    let exact_body = staged.canonical_body_bytes().to_vec();
    let exact_message_id = staged.message_id();
    drop(store);

    let mut reopened = EdgeSyncStore::open(&path, peer).unwrap();
    let resumed = reopened.resume_state(&scope).unwrap().unwrap();
    assert_eq!(
        resumed.pending().unwrap().canonical_body_bytes(),
        exact_body
    );
    assert_eq!(
        reopened.stage_next_event_batch(&scope, batch_identity(50), 1),
        Err(SyncStoreError::InvalidBound),
        "an exact replay must not bypass a newly lowered negotiated maximum"
    );
    let restaged = reopened
        .stage_next_event_batch(&scope, batch_identity(50), 2)
        .unwrap()
        .unwrap();
    assert_eq!(restaged.message_id(), exact_message_id);
    assert_eq!(restaged.canonical_body_bytes(), exact_body);
    assert!(reopened
        .resume_state(&scope)
        .unwrap()
        .unwrap()
        .pending()
        .is_some());
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one end-to-end transaction scenario keeps the crash and replay assertions ordered"
)]
fn ack_apply_is_atomic_idempotent_and_only_retryable_work_is_restaged() {
    let directory = TempDir::new().unwrap();
    let path = directory.database();
    drop(EdgeLedger::open(&path).unwrap());
    let scope = scope();
    let wires = [
        insert_event(&path, scope, uuid_v7(11), 0),
        insert_event(&path, scope, uuid_v7(12), 1),
        insert_event(&path, scope, uuid_v7(13), 2),
    ];
    let peer = LocalSyncPeerId::try_new(uuid_v7(10)).unwrap();
    let mut store = EdgeSyncStore::open(&path, peer).unwrap();
    let hello = validated_hello(&scope, &cursor(scope, 1, None));
    store.install_initial_cursor(&scope, &hello).unwrap();
    let pending = store
        .stage_next_event_batch(&scope, batch_identity(20), 3)
        .unwrap()
        .unwrap();
    assert_direct_head_clear_without_results_is_rejected(
        &path,
        &pending,
        &cursor(scope, 2, Some(0)),
    );
    let ack = acknowledgement(
        &scope,
        &pending,
        cursor(scope, 2, Some(0)),
        &[uuid_v7(11), uuid_v7(12), uuid_v7(13)],
        &wires,
        &[
            LocalEventResultStatus::Accepted,
            LocalEventResultStatus::Rejected,
            LocalEventResultStatus::Retryable,
        ],
        &[],
    );

    let crash = Connection::open(&path).unwrap();
    crash
        .execute_batch(
            "CREATE TRIGGER test_abort_sync_head_clear
             BEFORE UPDATE ON edge_sync_heads_v1
             WHEN OLD.pending_operation_order IS NOT NULL
              AND NEW.pending_operation_order IS NULL
             BEGIN
                 SELECT RAISE(ABORT, 'injected crash boundary');
             END;",
        )
        .unwrap();
    assert!(store.apply_local_event_ack(&scope, &ack).is_err());
    assert_eq!(
        crash
            .query_row("SELECT count(*) FROM edge_sync_event_acks_v1", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap(),
        0
    );
    assert_eq!(
        crash
            .query_row(
                "SELECT count(*) FROM edge_sync_event_results_v1",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    assert!(store
        .resume_state(&scope)
        .unwrap()
        .unwrap()
        .pending()
        .is_some());
    crash
        .execute_batch("DROP TRIGGER test_abort_sync_head_clear")
        .unwrap();
    drop(crash);

    assert_eq!(
        store.apply_local_event_ack(&scope, &ack).unwrap(),
        AckApplication::Applied
    );
    assert!(store
        .resume_state(&scope)
        .unwrap()
        .unwrap()
        .pending()
        .is_none());
    assert_eq!(
        store.apply_local_event_ack(&scope, &ack).unwrap(),
        AckApplication::Replayed
    );
    let next = store
        .stage_next_event_batch(&scope, batch_identity(60), 3)
        .unwrap()
        .unwrap();
    assert_eq!(next.body().event_wires, [wires[2].clone()]);

    let connection = Connection::open(path).unwrap();
    let outbox: Vec<OutboxFact> = connection
        .prepare(
            "SELECT event_id, ack_receipt_id, ack_scope
             FROM edge_event_outbox_v1 ORDER BY queue_order",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(outbox[0].1, Some(uuid_v7(31).to_vec()));
    assert_eq!(outbox[0].2.as_deref(), Some("LOCAL_DEVELOPMENT_ONLY"));
    assert_eq!(outbox[1].1, None);
    assert_eq!(outbox[2].1, None);
}

#[test]
fn partial_retry_catches_up_over_a_previously_durable_higher_sequence() {
    let directory = TempDir::new().unwrap();
    let path = directory.database();
    drop(EdgeLedger::open(&path).unwrap());
    let scope = scope();
    let event_ids = [uuid_v7(11), uuid_v7(12), uuid_v7(13)];
    let wires = [
        insert_event(&path, scope, event_ids[0], 0),
        insert_event(&path, scope, event_ids[1], 1),
        insert_event(&path, scope, event_ids[2], 2),
    ];
    let peer = LocalSyncPeerId::try_new(uuid_v7(10)).unwrap();
    let mut store = EdgeSyncStore::open(&path, peer).unwrap();
    let hello = validated_hello(&scope, &cursor(scope, 1, None));
    store.install_initial_cursor(&scope, &hello).unwrap();

    let first = store
        .stage_next_event_batch(&scope, batch_identity(20), 3)
        .unwrap()
        .unwrap();
    let partial = acknowledgement(
        &scope,
        &first,
        cursor(scope, 2, Some(0)),
        &event_ids,
        &wires,
        &[
            LocalEventResultStatus::Accepted,
            LocalEventResultStatus::Retryable,
            LocalEventResultStatus::Accepted,
        ],
        &[],
    );
    assert_eq!(
        store.apply_local_event_ack(&scope, &partial).unwrap(),
        AckApplication::Applied
    );

    let retry = store
        .stage_next_event_batch(&scope, batch_identity(60), 3)
        .unwrap()
        .unwrap();
    assert_eq!(retry.body().event_wires, [wires[1].clone()]);
    let caught_up = acknowledgement(
        &scope,
        &retry,
        cursor(scope, 3, Some(2)),
        &event_ids[1..2],
        &wires[1..2],
        &[LocalEventResultStatus::Accepted],
        &[2],
    );
    assert_eq!(
        store.apply_local_event_ack(&scope, &caught_up).unwrap(),
        AckApplication::Applied
    );
    let resumed = store.resume_state(&scope).unwrap().unwrap();
    assert_eq!(
        resumed
            .cursor()
            .proto()
            .durably_resolved_through_source_sequence,
        Some(2)
    );
    assert!(resumed.pending().is_none());
    assert!(!store.has_eligible_event(&scope).unwrap());
}
