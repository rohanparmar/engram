use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use engram_edge::{EdgeUploadQueues, ScheduledUpload};
use engram_ledger::EdgeLedger;
use rusqlite::{params, Connection};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let unique = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "engram-edge-queue-scheduler-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("unique temporary directory is created");
        Self(path)
    }

    fn ledger_path(&self) -> PathBuf {
        self.0.join("edge.sqlite")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn insert_evidence(path: &Path) {
    let connection = Connection::open(path).expect("test database opens");
    connection
        .execute(
            "INSERT INTO edge_evidence_queue_items_v1 (
                 evidence_id, site_id, kind, local_locator, mime_type, sha256,
                 byte_size, created_at_seconds, created_at_nanos, encrypted,
                 key_reference, privacy_class, retention_class,
                 source_actor_id, scope
             ) VALUES (
                 ?1, ?2, 1, 'captures/front.mcap', 'application/mcap', ?3,
                 '00000000000000000016', 1700000000, 123456789, 0, X'',
                 1, 2, ?4, 'LOCAL_DEVELOPMENT_ONLY'
             )",
            params![uuid_v7(0x31), uuid_v7(0x32), [0x33_u8; 32], uuid_v7(0x34)],
        )
        .expect("valid local-development Evidence fixture inserts");
}

fn uuid_v7(id: u8) -> [u8; 16] {
    let mut bytes = [id; 16];
    bytes[6] = 0x70 | (id & 0x0f);
    bytes[8] = 0x80 | (id & 0x3f);
    bytes
}

fn insert_event(path: &Path) {
    let connection = Connection::open(path).expect("test database opens");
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
                 integrity_receipt, source_policy_profile,
                 source_policy_receipt, admission_scope,
                 policy_snapshot_sha256, policy_epoch
             ) VALUES (
                 ?1, ?2, ?3, ?4, ?5, ?6, '00000000000000000001',
                 1, 0, 1, 0, 0, 1, 0, X'01', 0, 'engram.test.event',
                 '1.0.0', 'type.engram.test/Event', ?7, ?8, 1, 2, ?9, ?10,
                 'engram.schema-admission-receipt/1', ?11,
                 'engram.integrity-receipt/1', ?12, 'local-development-only',
                 ?13, '00000000000000000001'
             )",
            params![
                [0x41_u8; 16],
                [0x42_u8; 16],
                [0x43_u8; 16],
                [0x44_u8; 16],
                [0x45_u8; 16],
                [0x46_u8; 16],
                [0x47_u8; 16],
                [0x48_u8; 32],
                [0x49_u8; 2],
                [0x4A_u8; 161],
                [0x4B_u8; 125],
                [0x4C_u8; 42],
                [0x4D_u8; 32],
            ],
        )
        .expect("valid immutable event fixture inserts");
}

#[test]
fn scheduler_persists_event_before_evidence_priority() {
    let temporary = TempDir::new();
    let path = temporary.ledger_path();
    drop(EdgeLedger::open(&path).expect("shared ledger migration succeeds"));
    insert_evidence(&path);

    let mut queues = EdgeUploadQueues::open(&path).expect("shared queues open");
    match queues
        .next_upload(8, 1_024)
        .expect("Evidence-only selection succeeds")
    {
        ScheduledUpload::Evidence(candidate) => {
            assert_eq!(candidate.identity().evidence_id(), uuid_v7(0x31));
        }
        other => panic!("expected pending Evidence, got {other:?}"),
    }

    insert_event(&path);
    match queues
        .next_upload(8, 1_024)
        .expect("event-priority selection succeeds")
    {
        ScheduledUpload::Events(events) => {
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].event_id, [0x41; 16]);
        }
        other => panic!("expected Events ahead of pending Evidence, got {other:?}"),
    }
    drop(queues);

    let mut reopened = EdgeUploadQueues::open(&path).expect("shared queues reopen");
    match reopened
        .next_upload(8, 1_024)
        .expect("priority survives reopen")
    {
        ScheduledUpload::Events(events) => {
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].event_id, [0x41; 16]);
        }
        other => panic!("expected durable Events priority after reopen, got {other:?}"),
    }
}
