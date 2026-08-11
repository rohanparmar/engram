use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Barrier};
use std::thread;
use std::time::Duration;

use ed25519_dalek::SigningKey;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::EventEnvelope;
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_ledger::{EdgeLedger, LedgerError, LocalCandidateAppendOutcome};
use prost::Message;
use rusqlite::{Connection, OpenFlags};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));
const WORKER_DATABASE: &str = "ENGRAM_M1_003_CRASH_WORKER_DATABASE";
const SIGNING_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

#[test]
fn acknowledged_candidate_append_survives_immediate_process_kill() {
    let database = TestDatabase::new("process-kill");
    let executable = std::env::current_exe().unwrap();
    let mut child = Command::new(executable)
        .args(["--exact", "crash_worker", "--nocapture", "--test-threads=1"])
        .env(WORKER_DATABASE, database.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.contains("M1_003_ACK") {
                let _ = sender.send(());
                return;
            }
        }
    });

    if receiver.recv_timeout(Duration::from_secs(10)).is_err() {
        let _ = child.kill();
        let stderr = child
            .stderr
            .take()
            .map(|mut stderr| {
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut stderr, &mut bytes).unwrap();
                String::from_utf8_lossy(&bytes).into_owned()
            })
            .unwrap_or_default();
        panic!("worker did not acknowledge before timeout: {stderr}");
    }
    child.kill().unwrap();
    child.wait().unwrap();

    let envelope = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let ledger = EdgeLedger::open(database.path()).unwrap();
    let events = ledger
        .read_boot(&envelope.robot_id, &envelope.robot_boot_id, None)
        .unwrap()
        .events;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].protobuf, GOLDEN_WIRE);
    assert_eq!(events[0].receipts.schema.len(), 161);
    assert_eq!(events[0].receipts.integrity.len(), 125);
    assert_eq!(events[0].receipts.source_policy.len(), 42);
}

#[test]
fn crash_worker() {
    let Some(database) = std::env::var_os(WORKER_DATABASE) else {
        return;
    };
    let policy = policy(POLICY);
    let mut ledger = EdgeLedger::open_local_candidate(database, &policy).unwrap();
    assert!(matches!(
        ledger.append_local_candidate(matched(&policy)),
        Ok(LocalCandidateAppendOutcome::Accepted(_))
    ));
    println!("M1_003_ACK");
    std::io::stdout().flush().unwrap();
    loop {
        thread::park_timeout(Duration::from_mins(1));
    }
}

#[test]
fn concurrent_candidate_writers_commit_one_row_and_one_duplicate() {
    let database = TestDatabase::new("concurrent");
    let first_policy = policy(POLICY);
    let first_ledger = EdgeLedger::open_local_candidate(database.path(), &first_policy).unwrap();
    let first_match = matched(&first_policy);
    let second_policy = policy(POLICY);
    let second_ledger = EdgeLedger::open_local_candidate(database.path(), &second_policy).unwrap();
    let second_match = matched(&second_policy);
    let barrier = Arc::new(Barrier::new(2));
    let mut workers = Vec::new();
    for (mut ledger, matched) in [(first_ledger, first_match), (second_ledger, second_match)] {
        let barrier = Arc::clone(&barrier);
        workers.push(thread::spawn(move || {
            barrier.wait();
            ledger.append_local_candidate(matched).unwrap()
        }));
    }
    let outcomes = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| matches!(outcome, LocalCandidateAppendOutcome::Accepted(_)))
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| matches!(outcome, LocalCandidateAppendOutcome::Duplicate(_)))
            .count(),
        1
    );

    let envelope = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let ledger = EdgeLedger::open(database.path()).unwrap();
    assert_eq!(
        ledger
            .read_boot(&envelope.robot_id, &envelope.robot_boot_id, None)
            .unwrap()
            .events
            .len(),
        1
    );
}

#[test]
fn candidate_rotation_makes_an_older_match_stale_without_a_row_or_ack() {
    let database = TestDatabase::new("freshness");
    let first = policy(POLICY);
    let stale_match = matched(&first);
    let mut first_ledger = EdgeLedger::open_local_candidate(database.path(), &first).unwrap();

    let second_bytes = String::from_utf8(POLICY.to_vec())
        .unwrap()
        .replace("\"policy_epoch\": 1", "\"policy_epoch\": 2")
        .into_bytes();
    let second = policy(&second_bytes);
    let _second_ledger = EdgeLedger::open_local_candidate(database.path(), &second).unwrap();

    assert!(matches!(
        first_ledger.append_local_candidate(stale_match),
        Err(LedgerError::StalePolicyMatch)
    ));
    let envelope = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    assert!(first_ledger
        .read_boot(&envelope.robot_id, &envelope.robot_boot_id, None)
        .unwrap()
        .events
        .is_empty());
}

#[test]
fn candidate_digest_and_epoch_guards_are_independent() {
    let digest_database = TestDatabase::new("digest-freshness");
    let first = policy(POLICY);
    let first_match = matched(&first);
    let mut ledger = EdgeLedger::open_local_candidate(digest_database.path(), &first).unwrap();
    let different_bytes = String::from_utf8(POLICY.to_vec())
        .unwrap()
        .replace(
            "\"allowed_event_types\": [\"engram.evidence.image.observed\"]",
            "\"allowed_event_types\": [\"engram.evidence.image.observed\", \"zz\"]",
        )
        .into_bytes();
    let same_epoch_different_digest = policy(&different_bytes);
    let control = Connection::open(digest_database.path()).unwrap();
    control
        .execute(
            "UPDATE edge_local_candidate_policy
             SET policy_snapshot_sha256 = ?1, exact_policy = ?2
             WHERE singleton = 1",
            rusqlite::params![
                same_epoch_different_digest.sha256(),
                same_epoch_different_digest.exact_bytes(),
            ],
        )
        .unwrap();
    assert!(matches!(
        ledger.append_local_candidate(first_match),
        Err(LedgerError::StalePolicyMatch)
    ));

    let collision_database = TestDatabase::new("epoch-collision");
    let _ledger = EdgeLedger::open_local_candidate(collision_database.path(), &first).unwrap();
    assert!(matches!(
        EdgeLedger::open_local_candidate(collision_database.path(), &same_epoch_different_digest),
        Err(LedgerError::LocalCandidatePolicyEpochCollision)
    ));

    let regression_database = TestDatabase::new("epoch-regression");
    let second_bytes = String::from_utf8(POLICY.to_vec())
        .unwrap()
        .replace("\"policy_epoch\": 1", "\"policy_epoch\": 2")
        .into_bytes();
    let second = policy(&second_bytes);
    let _ledger = EdgeLedger::open_local_candidate(regression_database.path(), &second).unwrap();
    assert!(matches!(
        EdgeLedger::open_local_candidate(regression_database.path(), &first),
        Err(LedgerError::LocalCandidatePolicyRegression)
    ));
}

#[test]
fn schema_guards_block_update_delete_replace_and_upsert_mutation() {
    let database = TestDatabase::new("append-only");
    let policy = policy(POLICY);
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();
    ledger.append_local_candidate(matched(&policy)).unwrap();
    drop(ledger);

    let connection = Connection::open(database.path()).unwrap();
    assert!(connection
        .execute("UPDATE edge_events_v1 SET event_type = event_type", [])
        .is_err());
    assert!(connection
        .execute("DELETE FROM edge_events_v1", [])
        .is_err());
    assert!(connection
        .execute(
            "INSERT OR REPLACE INTO edge_events_v1 SELECT * FROM edge_events_v1",
            [],
        )
        .is_err());
    assert!(connection
        .execute(
            "INSERT INTO edge_events_v1
             SELECT * FROM edge_events_v1 WHERE true
             ON CONFLICT(event_id) DO UPDATE SET event_type = excluded.event_type",
            [],
        )
        .is_err());
    let count: u64 = connection
        .query_row("SELECT count(*) FROM edge_events_v1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn sqlite_full_rolls_back_without_ack_and_retry_recovers() {
    let database = TestDatabase::new("disk-full");
    let database_uri = format!("file:{}?cache=shared", database.path().display());
    let policy = policy(POLICY);
    let mut ledger = EdgeLedger::open_local_candidate(&database_uri, &policy).unwrap();
    let control = Connection::open_with_flags(
        &database_uri,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    control
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    let page_count: u32 = control
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .unwrap();
    control
        .pragma_update(None, "max_page_count", page_count + 2)
        .unwrap();

    let mut accepted = 0_usize;
    let failed_sequence = (0_u64..2048)
        .find(|sequence| {
            match ledger.append_local_candidate(matched_sequence(&policy, *sequence)) {
                Ok(LocalCandidateAppendOutcome::Accepted(_)) => {
                    accepted += 1;
                    false
                }
                Ok(LocalCandidateAppendOutcome::Duplicate(_)) => {
                    panic!("generated event identities must be unique")
                }
                Err(LedgerError::DiskFull) => true,
                Err(error) => panic!("unexpected bounded append error: {error}"),
            }
        })
        .expect("the bounded database must reach SQLITE_FULL");

    let envelope = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let before_retry = ledger
        .read_boot(&envelope.robot_id, &envelope.robot_boot_id, None)
        .unwrap();
    assert_eq!(before_retry.events.len(), accepted);
    assert!(before_retry
        .events
        .iter()
        .all(|event| event.source_sequence != failed_sequence));

    control
        .pragma_update(None, "max_page_count", page_count + 1024)
        .unwrap();
    assert!(matches!(
        ledger.append_local_candidate(matched_sequence(&policy, failed_sequence)),
        Ok(LocalCandidateAppendOutcome::Accepted(_))
    ));
    assert_eq!(
        ledger
            .read_boot(&envelope.robot_id, &envelope.robot_boot_id, None)
            .unwrap()
            .events
            .len(),
        accepted + 1
    );
}

fn policy(bytes: &[u8]) -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(bytes.into()).unwrap()
}

fn matched(policy: &SourceAdmissionPolicySnapshot) -> SourcePolicyMatchedEventEnvelope {
    policy
        .evaluate(
            decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap(),
        )
        .unwrap()
}

fn matched_sequence(
    policy: &SourceAdmissionPolicySnapshot,
    source_sequence: u64,
) -> SourcePolicyMatchedEventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let discriminator = (0x8000_u16 | u16::try_from(source_sequence).unwrap()).to_be_bytes();
    let event_id_len = event.event_id.len();
    event.event_id[event_id_len - 2..].copy_from_slice(&discriminator);
    event.source_sequence = Some(source_sequence);
    event.content_hash.clear();
    event.signature = None;
    let unsigned = decode_and_validate(
        &event.encode_to_vec(),
        &[evidence_object_schema_registration()],
    )
    .unwrap();
    let signing_key = SigningKey::from_bytes(&SIGNING_SEED);
    let validity = KeyValidity::new(1_600_000_000, 0, 2_000_000_000, 0).unwrap();
    let signed = sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity)).unwrap();
    let validated =
        decode_and_validate(signed.wire(), &[evidence_object_schema_registration()]).unwrap();
    policy.evaluate(validated).unwrap()
}

struct TestDatabase(PathBuf);

impl TestDatabase {
    fn new(label: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "engram-m1-003-{label}-{}-{id}.sqlite",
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
