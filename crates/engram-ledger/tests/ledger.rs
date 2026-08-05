use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use engram_ledger::{AppendOutcome, EdgeLedger, LedgerEvent, Replay, StoredEvent};

const ROBOT_ID: [u8; 16] = [0x11; 16];
const BOOT_ID: [u8; 16] = [0x22; 16];

#[test]
fn accepted_events_survive_reopen_and_read_in_source_sequence_order() {
    let database = TestDatabase::new("reopen");

    {
        let mut ledger = EdgeLedger::open(database.path()).unwrap();
        assert_eq!(
            ledger
                .append(event(&[0x02; 16], 2, b"envelope-two"))
                .unwrap(),
            AppendOutcome::Accepted
        );
        assert_eq!(
            ledger
                .append(event(&[0x01; 16], 1, b"envelope-one"))
                .unwrap(),
            AppendOutcome::Accepted
        );
    }

    let ledger = EdgeLedger::open(database.path()).unwrap();
    assert_eq!(
        ledger.read_boot(&ROBOT_ID, &BOOT_ID, None).unwrap().events,
        vec![
            stored([0x01; 16], 1, b"envelope-one"),
            stored([0x02; 16], 2, b"envelope-two"),
        ]
    );
}

#[test]
fn duplicate_event_id_or_boot_sequence_does_not_add_a_second_row() {
    let database = TestDatabase::new("duplicate");
    let mut ledger = EdgeLedger::open(database.path()).unwrap();

    assert_eq!(
        ledger.append(event(&[0x01; 16], 1, b"original")).unwrap(),
        AppendOutcome::Accepted
    );
    assert_eq!(
        ledger
            .append(event(&[0x01; 16], 2, b"same-event-id"))
            .unwrap(),
        AppendOutcome::Duplicate
    );
    assert_eq!(
        ledger
            .append(event(&[0x02; 16], 1, b"same-source-sequence"))
            .unwrap(),
        AppendOutcome::Duplicate
    );
    assert_eq!(
        ledger.read_boot(&ROBOT_ID, &BOOT_ID, None).unwrap().events,
        vec![stored([0x01; 16], 1, b"original")]
    );
}

#[test]
fn replay_is_deterministic_and_resumes_after_the_checkpoint() {
    let database = TestDatabase::new("replay");
    let mut ledger = EdgeLedger::open(database.path()).unwrap();

    for (event_id, source_sequence, protobuf) in [
        ([0x03; 16], 30, b"envelope-thirty".as_slice()),
        ([0x01; 16], 10, b"envelope-ten".as_slice()),
        ([0x02; 16], 20, b"envelope-twenty".as_slice()),
    ] {
        assert_eq!(
            ledger
                .append(event(&event_id, source_sequence, protobuf))
                .unwrap(),
            AppendOutcome::Accepted
        );
    }

    let expected = Replay {
        events: vec![
            stored([0x01; 16], 10, b"envelope-ten"),
            stored([0x02; 16], 20, b"envelope-twenty"),
            stored([0x03; 16], 30, b"envelope-thirty"),
        ],
        checkpoint: Some(30),
    };
    let first = ledger.read_boot(&ROBOT_ID, &BOOT_ID, None).unwrap();
    let second = ledger.read_boot(&ROBOT_ID, &BOOT_ID, None).unwrap();

    assert_eq!(first, expected);
    assert_eq!(second, first);
    let resumed = ledger.read_boot(&ROBOT_ID, &BOOT_ID, Some(10)).unwrap();
    assert_eq!(
        resumed,
        Replay {
            events: expected.events[1..].to_vec(),
            checkpoint: Some(30),
        }
    );
    assert_eq!(
        ledger
            .read_boot(&ROBOT_ID, &BOOT_ID, resumed.checkpoint)
            .unwrap(),
        Replay {
            events: Vec::new(),
            checkpoint: Some(30),
        }
    );
}

fn event<'a>(event_id: &'a [u8; 16], source_sequence: u64, protobuf: &'a [u8]) -> LedgerEvent<'a> {
    LedgerEvent {
        event_id,
        robot_id: &ROBOT_ID,
        robot_boot_id: &BOOT_ID,
        source_sequence,
        protobuf,
    }
}

fn stored(event_id: [u8; 16], source_sequence: u64, protobuf: &[u8]) -> StoredEvent {
    StoredEvent {
        event_id: event_id.to_vec(),
        robot_id: ROBOT_ID.to_vec(),
        robot_boot_id: BOOT_ID.to_vec(),
        source_sequence,
        protobuf: protobuf.to_vec(),
    }
}

struct TestDatabase(PathBuf);

impl TestDatabase {
    fn new(label: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "engram-ledger-{label}-{}-{id}.sqlite",
            std::process::id()
        )))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        for suffix in ["", "-shm", "-wal"] {
            let path = PathBuf::from(format!("{}{suffix}", self.0.display()));
            let _ = std::fs::remove_file(path);
        }
    }
}
