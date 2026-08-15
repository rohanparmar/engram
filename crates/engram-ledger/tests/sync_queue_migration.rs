use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use engram_ledger::{
    validate_existing_offline_queue_schema, EdgeLedger, LedgerError,
    MAX_ATOMIC_V1_QUEUE_MIGRATION_EVENTS,
};
use rusqlite::{params, Connection, TransactionBehavior};

const MIGRATION_V1: &str = include_str!("../../../db/edge/0001_event_ledger.sql");
const MIGRATION_V2: &str = include_str!("../../../db/edge/0002_sync_queue.sql");
const MIGRATION_V3: &str = include_str!("../../../db/edge/0003_sync_durability.sql");
const MIGRATION_V4: &str = include_str!("../../../db/edge/0004_evidence_sync_descriptor.sql");
const MIGRATION_V5: &str = include_str!("../../../db/edge/0005_evidence_upload_attempts.sql");

static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> io::Result<Self> {
        for _ in 0..1_000 {
            let sequence = NEXT_TEMPORARY_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "engram-sync-queue-migration-test-{}-{sequence}",
                std::process::id()
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique test directory",
        ))
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn names(connection: &Connection, object_type: &str) -> Vec<String> {
    connection
        .prepare("SELECT name FROM sqlite_schema WHERE type = ?1 ORDER BY name")
        .unwrap()
        .query_map([object_type], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn insert_v1_event(
    connection: &Connection,
    id: u8,
    source_sequence: u64,
    recorded_at_nanos: u32,
) -> rusqlite::Result<()> {
    connection.execute(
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
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 0, 2, ?8, 0, 1, 0, ?9, 0,
                'engram.test.v1', '1', 'type.googleapis.com/engram.test.v1',
                ?10, ?11, 1, 1, ?12, ?13, 'test-integrity', ?14,
                'test-source-policy', ?15, 'local-development-only', ?16, ?17
             )",
        params![
            [id; 16],
            [1_u8; 16],
            [2_u8; 16],
            [3_u8; 16],
            [4_u8; 16],
            [5_u8; 16],
            format!("{source_sequence:020}"),
            recorded_at_nanos,
            [6_u8; 1],
            [7_u8; 16],
            [id.wrapping_add(32); 32],
            [id; 1],
            [8_u8; 161],
            [9_u8; 125],
            [10_u8; 42],
            [11_u8; 32],
            "00000000000000000001",
        ],
    )?;
    Ok(())
}

fn insert_v1_events(connection: &Connection, count: u64) -> rusqlite::Result<()> {
    connection.execute(
        "WITH RECURSIVE ids(id) AS (
             VALUES (1)
             UNION ALL
             SELECT id + 1 FROM ids WHERE id < ?1
         )
         INSERT INTO edge_events_v1 (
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
         )
         SELECT
             CAST(printf('%016x', id) AS BLOB), zeroblob(16), zeroblob(16),
             zeroblob(16), x'01010101010101010101010101010101',
             x'02020202020202020202020202020202', printf('%020d', id),
             1, 0, 2, 0, 0, 1, 0, x'01', 0, 'engram.test.v1', '1',
             'type.googleapis.com/engram.test.v1', zeroblob(16), zeroblob(32),
             1, 1, x'01', zeroblob(161), 'test-integrity', zeroblob(125),
             'test-source-policy', zeroblob(42), 'local-development-only',
             zeroblob(32), '00000000000000000001'
         FROM ids",
        [i64::try_from(count).unwrap()],
    )?;
    Ok(())
}

fn assert_schema_version_mismatch(path: &Path) {
    match EdgeLedger::open(path) {
        Err(LedgerError::SchemaVersionMismatch) => {}
        Err(error) => panic!("expected schema mismatch, received {error}"),
        Ok(_) => panic!("malformed schema opened"),
    }
}

fn insert_legacy_evidence(
    connection: &Connection,
    id: u8,
    local_locator: &str,
    byte_size: &str,
    kind: i64,
    privacy_class: i64,
    retention_class: i64,
) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO edge_evidence_queue_items_v1 (
            evidence_id, site_id, kind, local_locator, sha256, byte_size,
            privacy_class, retention_class, scope
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'LOCAL_DEVELOPMENT_ONLY')",
        params![
            [id; 16],
            [12_u8; 16],
            kind,
            local_locator,
            [id.wrapping_add(64); 32],
            byte_size,
            privacy_class,
            retention_class,
        ],
    )?;
    Ok(())
}

fn insert_evidence(
    connection: &Connection,
    id: u8,
    local_locator: &str,
    byte_size: &str,
    kind: i64,
    privacy_class: i64,
    retention_class: i64,
) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO edge_evidence_queue_items_v1 (
            evidence_id, site_id, kind, local_locator, mime_type, sha256,
            byte_size, created_at_seconds, created_at_nanos, encrypted,
            key_reference, privacy_class, retention_class, source_actor_id,
            scope
         ) VALUES (
            ?1, ?2, ?3, ?4, 'application/mcap', ?5, ?6,
            1700000000, 123456789, 0, X'', ?7, ?8, ?9,
            'LOCAL_DEVELOPMENT_ONLY'
         )",
        params![
            [id; 16],
            [12_u8; 16],
            kind,
            local_locator,
            [id.wrapping_add(64); 32],
            byte_size,
            privacy_class,
            retention_class,
            [13_u8; 16],
        ],
    )?;
    Ok(())
}

#[test]
fn fresh_open_installs_the_exact_versioned_offline_queue_schema() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");

    drop(EdgeLedger::open(&path).expect("fresh ledger opens"));

    let connection = Connection::open(path).unwrap();
    let migrations: Vec<(i64, String)> = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        migrations,
        [
            (
                1,
                "engram.edge-event-ledger/0001-local-candidate".to_owned()
            ),
            (
                2,
                "engram.edge-offline-queues/0002-local-candidate".to_owned()
            ),
            (
                3,
                "engram.edge-sync-durability/0003-local-candidate".to_owned()
            ),
            (
                4,
                "engram.edge-evidence-sync-descriptor/0004-local-candidate".to_owned()
            ),
            (
                5,
                "engram.edge-evidence-upload-attempts/0005-local-candidate".to_owned()
            ),
        ]
    );

    let evidence_columns = connection
        .prepare("PRAGMA table_info(edge_evidence_queue_items_v1)")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    for expected in [
        "mime_type",
        "created_at_seconds",
        "created_at_nanos",
        "encrypted",
        "key_reference",
        "source_actor_id",
        "upload_ticket_id",
        "completion_message_id",
        "completion_trace_id",
    ] {
        assert!(
            evidence_columns.iter().any(|column| column == expected),
            "{expected}"
        );
    }

    let tables = names(&connection, "table");
    for expected in [
        "edge_event_outbox_v1",
        "edge_evidence_queue_items_v1",
        "edge_evidence_retention_decisions_v1",
        "edge_evidence_upload_attempts_v1",
        "edge_sync_heads_v1",
        "edge_sync_event_operations_v1",
        "edge_sync_operation_events_v1",
        "edge_sync_event_acks_v1",
        "edge_sync_event_results_v1",
    ] {
        assert!(tables.iter().any(|table| table == expected), "{expected}");
    }

    let triggers = names(&connection, "trigger");
    assert!(triggers
        .iter()
        .any(|trigger| trigger == "edge_event_outbox_enqueue_v1"));
}

#[test]
fn validate_only_queue_schema_check_rejects_same_name_no_op_triggers() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).expect("fresh ledger opens"));
    validate_existing_offline_queue_schema(&path).expect("exact v5 validates");

    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "DROP TRIGGER edge_event_outbox_no_delete_v1;
             CREATE TRIGGER edge_event_outbox_no_delete_v1
             BEFORE DELETE ON edge_event_outbox_v1
             BEGIN
                 SELECT 1;
             END;",
        )
        .unwrap();
    let tampered_sql: String = connection
        .query_row(
            "SELECT sql FROM sqlite_schema
             WHERE type = 'trigger' AND name = 'edge_event_outbox_no_delete_v1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    drop(connection);

    assert!(matches!(
        validate_existing_offline_queue_schema(&path),
        Err(LedgerError::SchemaVersionMismatch)
    ));
    let connection = Connection::open(path).unwrap();
    let after_sql: String = connection
        .query_row(
            "SELECT sql FROM sqlite_schema
             WHERE type = 'trigger' AND name = 'edge_event_outbox_no_delete_v1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(after_sql, tampered_sql);
}

#[test]
fn exact_v1_is_migrated_once_with_a_deterministic_existing_event_backfill() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    insert_v1_event(&connection, 2, 2, 20).unwrap();
    insert_v1_event(&connection, 1, 1, 10).unwrap();
    drop(connection);

    drop(EdgeLedger::open(&path).expect("exact v1 migrates"));
    drop(EdgeLedger::open(&path).expect("migrated v5 reopens"));

    let connection = Connection::open(path).unwrap();
    insert_v1_event(&connection, 3, 3, 30).unwrap();
    let outbox: Vec<(i64, Vec<u8>)> = connection
        .prepare("SELECT queue_order, event_id FROM edge_event_outbox_v1 ORDER BY queue_order")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        outbox,
        [(1, vec![1; 16]), (2, vec![2; 16]), (3, vec![3; 16])]
    );
}

#[test]
fn exact_v2_is_migrated_once_without_rewriting_existing_queue_facts() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    insert_v1_event(&connection, 7, 7, 70).unwrap();
    connection
        .execute(
            "UPDATE edge_event_outbox_v1
             SET ack_receipt_id = ?1, ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
             WHERE event_id = ?2",
            params![[8_u8; 16], [7_u8; 16]],
        )
        .unwrap();
    drop(connection);

    drop(EdgeLedger::open(&path).expect("exact v2 migrates"));
    drop(EdgeLedger::open(&path).expect("migrated v5 reopens"));

    let connection = Connection::open(path).unwrap();
    let queue_fact: (i64, Vec<u8>, Vec<u8>, String) = connection
        .query_row(
            "SELECT queue_order, event_id, ack_receipt_id, ack_scope
             FROM edge_event_outbox_v1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        queue_fact,
        (
            1,
            vec![7; 16],
            vec![8; 16],
            "LOCAL_DEVELOPMENT_ONLY".to_owned()
        )
    );
    let markers: Vec<(i64, String)> = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        markers,
        [
            (
                1,
                "engram.edge-event-ledger/0001-local-candidate".to_owned()
            ),
            (
                2,
                "engram.edge-offline-queues/0002-local-candidate".to_owned()
            ),
            (
                3,
                "engram.edge-sync-durability/0003-local-candidate".to_owned()
            ),
            (
                4,
                "engram.edge-evidence-sync-descriptor/0004-local-candidate".to_owned()
            ),
            (
                5,
                "engram.edge-evidence-upload-attempts/0005-local-candidate".to_owned()
            ),
        ]
    );
}

#[test]
fn v4_migration_rejects_legacy_evidence_without_inventing_descriptor_facts() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    connection.execute_batch(MIGRATION_V3).unwrap();
    insert_legacy_evidence(
        &connection,
        9,
        "captures/legacy.mcap",
        "00000000000000000016",
        1,
        2,
        2,
    )
    .unwrap();
    drop(connection);

    assert!(matches!(
        EdgeLedger::open(&path),
        Err(LedgerError::SchemaVersionMismatch)
    ));

    let connection = Connection::open(path).unwrap();
    let markers: Vec<(i64, String)> = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(markers.len(), 3);
    let legacy_rows: i64 = connection
        .query_row(
            "SELECT count(*) FROM edge_evidence_queue_items_v1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(legacy_rows, 1);
    let columns = connection
        .prepare("PRAGMA table_info(edge_evidence_queue_items_v1)")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(!columns.iter().any(|column| column == "mime_type"));
}

#[test]
fn exact_v4_is_migrated_to_v5_without_rewriting_descriptor_ack_or_retention_facts() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    connection.execute_batch(MIGRATION_V3).unwrap();
    connection.execute_batch(MIGRATION_V4).unwrap();
    insert_evidence(
        &connection,
        71,
        "camera/v4.mcap",
        "00000000000000001024",
        1,
        4,
        3,
    )
    .unwrap();
    connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET ack_receipt_id = ?1, ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
             WHERE evidence_id = ?2",
            params![[72_u8; 16], [71_u8; 16]],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO edge_evidence_retention_decisions_v1 (
                decision_id, evidence_id, policy_sha256, policy_epoch,
                disposition, scope
             ) VALUES (
                ?1, ?2, ?3, '00000000000000000001', 'RETAIN',
                'LOCAL_DEVELOPMENT_ONLY'
             )",
            params![[73_u8; 16], [71_u8; 16], [74_u8; 32]],
        )
        .unwrap();
    drop(connection);

    drop(EdgeLedger::open(&path).expect("exact v4 upgrades to v5"));
    let connection = Connection::open(path).unwrap();
    assert_eq!(
        connection
            .query_row(
                "SELECT migration_id FROM edge_schema_migrations WHERE version = 5",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
        "engram.edge-evidence-upload-attempts/0005-local-candidate"
    );
    let preserved: (Vec<u8>, String, Vec<u8>, i64) = connection
        .query_row(
            "SELECT q.ack_receipt_id, q.ack_scope, r.decision_id,
                    (SELECT count(*) FROM edge_evidence_upload_attempts_v1)
             FROM edge_evidence_queue_items_v1 AS q
             JOIN edge_evidence_retention_decisions_v1 AS r
               ON r.evidence_id = q.evidence_id
             WHERE q.evidence_id = ?1",
            [[71_u8; 16]],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        preserved,
        (
            vec![72_u8; 16],
            "LOCAL_DEVELOPMENT_ONLY".to_owned(),
            vec![73_u8; 16],
            0,
        )
    );
}

#[test]
fn v5_migration_fails_closed_on_v4_upload_state_it_cannot_reconstruct() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    connection.execute_batch(MIGRATION_V3).unwrap();
    connection.execute_batch(MIGRATION_V4).unwrap();
    insert_evidence(
        &connection,
        75,
        "camera/confirmed-v4.mcap",
        "00000000000000001024",
        1,
        4,
        3,
    )
    .unwrap();
    connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET upload_receipt_id = ?1, upload_ticket_id = ?2,
                 completion_message_id = ?3, completion_trace_id = ?4
             WHERE evidence_id = ?5",
            params![
                [76_u8; 16],
                [77_u8; 16],
                [78_u8; 16],
                [79_u8; 16],
                [75_u8; 16],
            ],
        )
        .unwrap();
    drop(connection);

    assert!(matches!(
        EdgeLedger::open(&path),
        Err(LedgerError::SchemaVersionMismatch)
    ));
    let connection = Connection::open(path).unwrap();
    assert!(!names(&connection, "table")
        .iter()
        .any(|name| name == "edge_evidence_upload_attempts_v1"));
    assert_eq!(
        connection
            .query_row(
                "SELECT max(version) FROM edge_schema_migrations",
                [],
                |row| { row.get::<_, i64>(0) }
            )
            .unwrap(),
        4
    );
}

#[test]
fn interrupted_v5_transaction_rolls_back_marker_and_attempt_objects() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let mut connection = Connection::open(path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    connection.execute_batch(MIGRATION_V3).unwrap();
    connection.execute_batch(MIGRATION_V4).unwrap();
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    transaction.execute_batch(MIGRATION_V5).unwrap();
    transaction.rollback().unwrap();

    assert!(!names(&connection, "table")
        .iter()
        .any(|name| name == "edge_evidence_upload_attempts_v1"));
    assert_eq!(
        connection
            .query_row(
                "SELECT max(version) FROM edge_schema_migrations",
                [],
                |row| { row.get::<_, i64>(0) }
            )
            .unwrap(),
        4
    );
}

#[test]
fn v4_migration_preserves_orphaned_legacy_retention_facts_for_forensics() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    connection.execute_batch(MIGRATION_V3).unwrap();
    connection
        .pragma_update(None, "foreign_keys", false)
        .unwrap();
    connection
        .execute(
            "INSERT INTO edge_evidence_retention_decisions_v1 (
                decision_id, evidence_id, policy_sha256, policy_epoch,
                disposition, scope
             ) VALUES (
                ?1, ?2, ?3, '00000000000000000001', 'RETAIN',
                'LOCAL_DEVELOPMENT_ONLY'
             )",
            params![[10_u8; 16], [11_u8; 16], [12_u8; 32]],
        )
        .expect("foreign keys are disabled on this forensic corruption fixture");
    drop(connection);

    assert!(matches!(
        EdgeLedger::open(&path),
        Err(LedgerError::SchemaVersionMismatch)
    ));

    let connection = Connection::open(path).unwrap();
    let legacy_rows: i64 = connection
        .query_row(
            "SELECT count(*) FROM edge_evidence_retention_decisions_v1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(legacy_rows, 1);
    let marker_count: i64 = connection
        .query_row("SELECT count(*) FROM edge_schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(marker_count, 3);
}

#[test]
fn v1_migration_enforces_the_supported_atomic_event_bound() {
    let boundary_directory = TempDir::new().unwrap();
    let boundary_path = boundary_directory.path().join("edge.sqlite3");
    let connection = Connection::open(&boundary_path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    insert_v1_events(&connection, MAX_ATOMIC_V1_QUEUE_MIGRATION_EVENTS).unwrap();
    drop(connection);
    drop(EdgeLedger::open(boundary_path).expect("the documented boundary migrates"));

    let overflow_directory = TempDir::new().unwrap();
    let overflow_path = overflow_directory.path().join("edge.sqlite3");
    let connection = Connection::open(&overflow_path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    insert_v1_events(&connection, MAX_ATOMIC_V1_QUEUE_MIGRATION_EVENTS + 1).unwrap();
    drop(connection);

    assert!(matches!(
        EdgeLedger::open(&overflow_path),
        Err(LedgerError::LegacyMigrationLimitExceeded)
    ));
    let connection = Connection::open(overflow_path).unwrap();
    assert!(!names(&connection, "table")
        .iter()
        .any(|table| table == "edge_event_outbox_v1"));
    let markers: Vec<(i64, String)> = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        markers,
        [(
            1,
            "engram.edge-event-ledger/0001-local-candidate".to_owned()
        )]
    );
}

#[test]
fn open_rejects_unknown_markers_and_malformed_versioned_objects() {
    let malformed_v1_directory = TempDir::new().unwrap();
    let malformed_v1_path = malformed_v1_directory.path().join("edge.sqlite3");
    let connection = Connection::open(&malformed_v1_path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection
        .execute_batch("DROP TRIGGER edge_events_v1_reject_delete")
        .unwrap();
    drop(connection);
    assert_schema_version_mismatch(&malformed_v1_path);

    let unknown_directory = TempDir::new().unwrap();
    let unknown_path = unknown_directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&unknown_path).unwrap());
    let connection = Connection::open(&unknown_path).unwrap();
    connection
        .execute(
            "INSERT INTO edge_schema_migrations (version, migration_id)
             VALUES (6, 'engram.edge-unknown/0006')",
            [],
        )
        .unwrap();
    drop(connection);
    assert_schema_version_mismatch(&unknown_path);

    let malformed_directory = TempDir::new().unwrap();
    let malformed_path = malformed_directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&malformed_path).unwrap());
    let connection = Connection::open(&malformed_path).unwrap();
    connection
        .execute_batch("DROP TRIGGER edge_event_outbox_enqueue_v1")
        .unwrap();
    drop(connection);
    assert_schema_version_mismatch(&malformed_path);
}

#[test]
fn open_rejects_queue_rows_with_broken_foreign_keys() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());

    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", false)
        .unwrap();
    connection
        .execute(
            "INSERT INTO edge_event_outbox_v1 (event_id) VALUES (?1)",
            [[99_u8; 16]],
        )
        .expect("the deliberately disabled foreign-key guard permits the corrupt fixture");
    let quick_check: String = connection
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .unwrap();
    assert_eq!(quick_check, "ok");
    drop(connection);

    assert!(matches!(
        EdgeLedger::open(path),
        Err(LedgerError::StorageCorrupt)
    ));
}

#[test]
fn interrupted_v2_transaction_rolls_back_the_marker_rebuild_and_all_queue_objects() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let mut connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        transaction.execute_batch(MIGRATION_V2).unwrap();
        assert!(transaction
            .execute_batch("INSERT INTO deliberately_missing_table VALUES (1)")
            .is_err());
    }

    let markers: Vec<(i64, String)> = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        markers,
        [(
            1,
            "engram.edge-event-ledger/0001-local-candidate".to_owned()
        )]
    );
    assert!(!names(&connection, "table")
        .iter()
        .any(|table| table == "edge_event_outbox_v1"));
    drop(connection);

    drop(EdgeLedger::open(path).expect("v1 reopens and retries migration after rollback"));
}

#[test]
fn interrupted_v3_transaction_rolls_back_the_marker_and_all_sync_objects() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    let mut connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATION_V1).unwrap();
    connection.execute_batch(MIGRATION_V2).unwrap();
    {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        transaction.execute_batch(MIGRATION_V3).unwrap();
        assert!(transaction
            .execute_batch("INSERT INTO deliberately_missing_table VALUES (1)")
            .is_err());
    }

    let markers: Vec<(i64, String)> = connection
        .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        markers,
        [
            (
                1,
                "engram.edge-event-ledger/0001-local-candidate".to_owned()
            ),
            (
                2,
                "engram.edge-offline-queues/0002-local-candidate".to_owned()
            ),
        ]
    );
    assert!(!names(&connection, "table")
        .iter()
        .any(|table| table == "edge_sync_heads_v1"));
    drop(connection);

    drop(EdgeLedger::open(path).expect("v2 reopens and retries migration after rollback"));
}

#[test]
fn exact_v3_schema_validation_rejects_a_same_name_no_op_sync_trigger() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "DROP TRIGGER edge_sync_heads_transition_v1;
             CREATE TRIGGER edge_sync_heads_transition_v1
             BEFORE UPDATE ON edge_sync_heads_v1
             BEGIN
                 SELECT 1;
             END;",
        )
        .unwrap();
    drop(connection);

    assert_schema_version_mismatch(&path);
}

#[test]
fn event_insert_and_outbox_enqueue_succeed_or_roll_back_together() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();

    insert_v1_event(&connection, 3, 3, 30).unwrap();
    let queued: i64 = connection
        .query_row(
            "SELECT count(*) FROM edge_event_outbox_v1 WHERE event_id = ?1",
            [[3_u8; 16]],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(queued, 1);

    connection
        .execute_batch(
            "CREATE TRIGGER test_reject_outbox_insert
             BEFORE INSERT ON edge_event_outbox_v1
             BEGIN
                 SELECT RAISE(ABORT, 'forced outbox failure');
             END;",
        )
        .unwrap();
    assert!(insert_v1_event(&connection, 4, 4, 40).is_err());
    let stored: i64 = connection
        .query_row(
            "SELECT count(*) FROM edge_events_v1 WHERE event_id = ?1",
            [[4_u8; 16]],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored, 0);
}

#[test]
fn event_acknowledgement_is_exact_monotonic_and_never_reclaims_the_outbox_row() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    insert_v1_event(&connection, 20, 20, 20).unwrap();

    connection
        .execute(
            "UPDATE edge_event_outbox_v1
             SET ack_receipt_id = ?1, ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
             WHERE event_id = ?2",
            params![[21_u8; 16], [20_u8; 16]],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE edge_event_outbox_v1
             SET ack_receipt_id = ?1, ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
             WHERE event_id = ?2",
            params![[21_u8; 16], [20_u8; 16]],
        )
        .expect("an exact retry is idempotent");
    assert!(connection
        .execute(
            "UPDATE edge_event_outbox_v1 SET ack_receipt_id = ?1 WHERE event_id = ?2",
            params![[22_u8; 16], [20_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "UPDATE edge_event_outbox_v1 SET event_id = ?1 WHERE event_id = ?2",
            params![[23_u8; 16], [20_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "DELETE FROM edge_event_outbox_v1 WHERE event_id = ?1",
            [[20_u8; 16]],
        )
        .is_err());
}

#[test]
fn evidence_descriptor_constraints_reject_nonportable_or_unknown_values() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());
    let connection = Connection::open(path).unwrap();

    for (id, locator) in [
        (30, "/absolute"),
        (31, "trailing/"),
        (32, "double//slash"),
        (33, "back\\slash"),
        (34, "."),
        (35, ".."),
        (36, "dot/./segment"),
        (37, "parent/../segment"),
        (38, "nul\0segment"),
    ] {
        assert!(
            insert_evidence(&connection, id, locator, "00000000000000000001", 1, 1, 1).is_err(),
            "accepted invalid locator {locator:?}"
        );
    }
    for (id, kind, privacy, retention, size) in [
        (40, 0, 1, 1, "00000000000000000001"),
        (41, 12, 1, 1, "00000000000000000001"),
        (42, 1, 0, 1, "00000000000000000001"),
        (43, 1, 7, 1, "00000000000000000001"),
        (44, 1, 1, 0, "00000000000000000001"),
        (45, 1, 1, 8, "00000000000000000001"),
        (46, 1, 1, 1, "00000000000000000000"),
        (47, 1, 1, 1, "18446744073709551616"),
    ] {
        assert!(insert_evidence(
            &connection,
            id,
            "camera/front.mcap",
            size,
            kind,
            privacy,
            retention
        )
        .is_err());
    }
    insert_evidence(
        &connection,
        48,
        "camera/front.mcap",
        "18446744073709551615",
        1,
        1,
        1,
    )
    .expect("u64::MAX is a valid Evidence byte size");
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one lifecycle test keeps the attempt, upload, acknowledgement, and immutability assertions together"
)]
fn evidence_upload_and_acknowledgement_are_independent_monotonic_facts() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    insert_evidence(
        &connection,
        50,
        "camera/front.mcap",
        "00000000000000001024",
        1,
        4,
        3,
    )
    .unwrap();

    connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET ack_receipt_id = ?1, ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
             WHERE evidence_id = ?2",
            params![[51_u8; 16], [50_u8; 16]],
        )
        .expect("Hub acknowledgement may precede upload after deduplication");
    connection
        .execute(
            "INSERT INTO edge_evidence_upload_attempts_v1 (
                evidence_id, tenant_id, site_id, robot_id, robot_boot_id,
                peer_id, capability_sha256, upload_origin,
                ticket_id, upload_uri, expires_at_seconds, expires_at_nanos,
                completion_message_id, completion_trace_id, scope
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                ?14,
                'LOCAL_DEVELOPMENT_ONLY'
             )",
            params![
                [50_u8; 16],
                [60_u8; 16],
                [61_u8; 16],
                [62_u8; 16],
                [63_u8; 16],
                [64_u8; 16],
                [65_u8; 32],
                "http://127.0.0.1:4000",
                [53_u8; 16],
                "http://127.0.0.1:4000/v1/sync/evidence-uploads/35353535-3535-3535-3535-353535353535",
                2_000_000_000_i64,
                0_i64,
                [54_u8; 16],
                [55_u8; 16],
            ],
        )
        .expect("upload attempt is an independent durable fact");
    connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET upload_receipt_id = ?1, upload_ticket_id = ?2,
                 completion_message_id = ?3, completion_trace_id = ?4
             WHERE evidence_id = ?5",
            params![
                [52_u8; 16],
                [53_u8; 16],
                [54_u8; 16],
                [55_u8; 16],
                [50_u8; 16]
            ],
        )
        .expect("upload is an independent milestone");
    assert!(connection
        .execute(
            "UPDATE edge_evidence_upload_attempts_v1
             SET upload_uri = 'http://127.0.0.1:4001/changed'
             WHERE evidence_id = ?1",
            [[50_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "DELETE FROM edge_evidence_upload_attempts_v1 WHERE evidence_id = ?1",
            [[50_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET upload_receipt_id = ?1 WHERE evidence_id = ?2",
            params![[56_u8; 16], [50_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET ack_receipt_id = ?1 WHERE evidence_id = ?2",
            params![[57_u8; 16], [50_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "UPDATE edge_evidence_queue_items_v1
             SET local_locator = 'changed.mcap' WHERE evidence_id = ?1",
            [[50_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "DELETE FROM edge_evidence_queue_items_v1 WHERE evidence_id = ?1",
            [[50_u8; 16]],
        )
        .is_err());
}

#[test]
fn evidence_retention_decisions_are_ordered_append_only_facts() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("edge.sqlite3");
    drop(EdgeLedger::open(&path).unwrap());
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    insert_evidence(
        &connection,
        50,
        "camera/front.mcap",
        "00000000000000001024",
        1,
        4,
        3,
    )
    .unwrap();

    for (decision_id, epoch, disposition) in [
        (
            55_u8,
            "00000000000000000001",
            "ALLOW_RECLAIM_AFTER_HUB_DURABILITY",
        ),
        (56_u8, "00000000000000000002", "RETAIN"),
    ] {
        connection
            .execute(
                "INSERT INTO edge_evidence_retention_decisions_v1 (
                    decision_id, evidence_id, policy_sha256, policy_epoch,
                    disposition, scope
                 ) VALUES (?1, ?2, ?3, ?4, ?5, 'LOCAL_DEVELOPMENT_ONLY')",
                params![
                    [decision_id; 16],
                    [50_u8; 16],
                    [decision_id.wrapping_add(64); 32],
                    epoch,
                    disposition,
                ],
            )
            .unwrap();
    }
    let latest: String = connection
        .query_row(
            "SELECT disposition
             FROM edge_evidence_retention_decisions_v1
             WHERE evidence_id = ?1
             ORDER BY policy_epoch DESC, decision_order DESC
             LIMIT 1",
            [[50_u8; 16]],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(latest, "RETAIN");
    assert!(connection
        .execute(
            "UPDATE edge_evidence_retention_decisions_v1
             SET disposition = 'ALLOW_RECLAIM_AFTER_HUB_DURABILITY'
             WHERE decision_id = ?1",
            [[56_u8; 16]],
        )
        .is_err());
    assert!(connection
        .execute(
            "DELETE FROM edge_evidence_retention_decisions_v1 WHERE decision_id = ?1",
            [[56_u8; 16]],
        )
        .is_err());

    connection
        .execute(
            "INSERT INTO edge_evidence_retention_decisions_v1 (
                decision_id, evidence_id, policy_sha256, policy_epoch,
                disposition, scope
             ) VALUES (?1, ?2, ?3, '18446744073709551615', 'RETAIN',
                       'LOCAL_DEVELOPMENT_ONLY')",
            params![[57_u8; 16], [50_u8; 16], [57_u8; 32]],
        )
        .expect("u64::MAX is a valid policy epoch");
    assert!(connection
        .execute(
            "INSERT INTO edge_evidence_retention_decisions_v1 (
                decision_id, evidence_id, policy_sha256, policy_epoch,
                disposition, scope
             ) VALUES (?1, ?2, ?3, '18446744073709551616', 'RETAIN',
                       'LOCAL_DEVELOPMENT_ONLY')",
            params![[58_u8; 16], [50_u8; 16], [58_u8; 32]],
        )
        .is_err());
}
