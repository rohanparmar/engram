use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ed25519_dalek::SigningKey;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::EventEnvelope;
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_ledger::{
    EdgeLedger, LedgerError, LocalCandidateAppendOutcome, Replay, MAX_BOUNDED_REPLAY_EVENTS,
};
use prost::Message;

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));
const SIGNING_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

#[test]
fn accepted_events_survive_reopen_and_cover_the_full_u64_order() {
    let database = TestDatabase::new("reopen-order");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let robot_id = base.robot_id.clone();
    let robot_boot_id = base.robot_boot_id.clone();

    {
        let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();
        for (index, sequence) in [u64::MAX, 10, 2, 0, 9].into_iter().enumerate() {
            assert!(matches!(
                ledger.append_local_candidate(matched(
                    &policy,
                    u8::try_from(index).unwrap() + 1,
                    sequence,
                    None,
                    None,
                )),
                Ok(LocalCandidateAppendOutcome::Accepted(_))
            ));
        }
    }

    let ledger = EdgeLedger::open(database.path()).unwrap();
    let replay = ledger.read_boot(&robot_id, &robot_boot_id, None).unwrap();
    assert_eq!(
        replay
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [0, 2, 9, 10, u64::MAX]
    );
    assert_eq!(replay.checkpoint, Some(u64::MAX));
    assert_eq!(
        ledger
            .read_boot(&robot_id, &robot_boot_id, Some(9))
            .unwrap()
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [10, u64::MAX]
    );
    let through_ten = ledger
        .read_boot_bounded(&robot_id, &robot_boot_id, None, Some(10), None)
        .unwrap();
    assert_eq!(
        through_ten
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [0, 2, 9, 10]
    );
    assert_eq!(through_ten.checkpoint, Some(10));
    assert_eq!(
        ledger
            .read_boot_bounded(&robot_id, &robot_boot_id, Some(10), Some(u64::MAX), None)
            .unwrap()
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [u64::MAX]
    );
}

#[test]
fn conflicting_identities_are_rejected_without_replacement_or_acknowledgement() {
    let database = TestDatabase::new("duplicate");
    let policy = policy();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    let accepted = match ledger
        .append_local_candidate(matched(&policy, 1, 1, None, None))
        .unwrap()
    {
        LocalCandidateAppendOutcome::Accepted(acknowledgement) => acknowledgement,
        LocalCandidateAppendOutcome::Duplicate(_) => panic!("fresh event must be accepted"),
    };
    assert!(matches!(
        ledger.append_local_candidate(matched(&policy, 1, 2, None, None)),
        Err(LedgerError::DuplicateIdentityConflict)
    ));

    assert!(matches!(
        ledger.append_local_candidate(matched(&policy, 2, 1, None, None)),
        Err(LedgerError::DuplicateIdentityConflict)
    ));

    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let events = ledger
        .read_boot(&base.robot_id, &base.robot_boot_id, None)
        .unwrap()
        .events;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].source_sequence, 1);
    assert_eq!(accepted.source_sequence, 1);
}

#[test]
fn replay_is_deterministic_and_resumes_exclusively() {
    let database = TestDatabase::new("replay");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    for (index, sequence) in [(3, 30), (1, 10), (2, 20)] {
        assert!(matches!(
            ledger.append_local_candidate(matched(&policy, index, sequence, None, None)),
            Ok(LocalCandidateAppendOutcome::Accepted(_))
        ));
    }
    let first = ledger
        .read_boot(&base.robot_id, &base.robot_boot_id, None)
        .unwrap();
    let second = ledger
        .read_boot(&base.robot_id, &base.robot_boot_id, None)
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(first.checkpoint, Some(30));
    assert_eq!(
        ledger
            .read_boot(&base.robot_id, &base.robot_boot_id, Some(10))
            .unwrap()
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [20, 30]
    );
    assert_eq!(
        ledger
            .read_boot(&base.robot_id, &base.robot_boot_id, Some(30))
            .unwrap(),
        Replay {
            events: Vec::new(),
            checkpoint: Some(30),
        }
    );
}

#[test]
fn bounded_replay_includes_the_exact_recorded_time_nanosecond() {
    let database = TestDatabase::new("recorded-through");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();
    let seconds = 1_785_853_802;

    for (event_discriminator, source_sequence, nanos) in [
        (1, 10, 223_456_788),
        (2, 20, 223_456_789),
        (3, 30, 223_456_790),
    ] {
        assert!(matches!(
            ledger.append_local_candidate(matched(
                &policy,
                event_discriminator,
                source_sequence,
                None,
                Some((seconds, nanos)),
            )),
            Ok(LocalCandidateAppendOutcome::Accepted(_))
        ));
    }

    let replay = ledger
        .read_boot_bounded(
            &base.robot_id,
            &base.robot_boot_id,
            None,
            None,
            Some((seconds, 223_456_789)),
        )
        .unwrap();
    assert_eq!(
        replay
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [10, 20]
    );
    assert_eq!(replay.checkpoint, Some(20));
}

#[test]
fn bounded_replay_rejects_one_more_than_the_limit_without_truncation() {
    let database = TestDatabase::new("replay-limit");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    for index in 0..=MAX_BOUNDED_REPLAY_EVENTS {
        let event_discriminator = u8::try_from(index + 1).unwrap();
        let event_discriminator = if event_discriminator >= 7 {
            event_discriminator + 2
        } else {
            event_discriminator
        };
        assert!(matches!(
            ledger.append_local_candidate(matched(
                &policy,
                event_discriminator,
                u64::try_from(index).unwrap(),
                None,
                None,
            )),
            Ok(LocalCandidateAppendOutcome::Accepted(_))
        ));
    }

    assert!(matches!(
        ledger.read_boot_bounded(&base.robot_id, &base.robot_boot_id, None, None, None,),
        Err(LedgerError::ReplayLimitExceeded)
    ));
    assert_eq!(
        ledger
            .read_boot(&base.robot_id, &base.robot_boot_id, None)
            .unwrap()
            .events
            .len(),
        MAX_BOUNDED_REPLAY_EVENTS + 1
    );
}

fn policy() -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap()
}

fn matched(
    policy: &SourceAdmissionPolicySnapshot,
    event_discriminator: u8,
    source_sequence: u64,
    boot_discriminator: Option<u8>,
    recorded_at: Option<(i64, u32)>,
) -> SourcePolicyMatchedEventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    *event.event_id.last_mut().unwrap() = event_discriminator;
    if let Some(discriminator) = boot_discriminator {
        *event.robot_boot_id.last_mut().unwrap() = discriminator;
    }
    if let Some((seconds, nanos)) = recorded_at {
        let timestamp = event.recorded_at.as_mut().unwrap();
        timestamp.seconds = seconds;
        timestamp.nanos = i32::try_from(nanos).unwrap();
    }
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
