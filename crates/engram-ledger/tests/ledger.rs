use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ed25519_dalek::SigningKey;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::{EventEnvelope, EvidenceKind, EvidenceObject};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_ledger::{
    EdgeLedger, LedgerError, LocalCandidateAppendOutcome, Replay, MAX_BOUNDED_REPLAY_EVENTS,
    MAX_BOUNDED_REPLAY_PROTOBUF_BYTES,
};
use prost::Message;
use rusqlite::{params, Connection};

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
        if index + 1 == MAX_BOUNDED_REPLAY_EVENTS {
            assert_eq!(
                ledger
                    .read_scoped_boot_bounded(
                        &base.tenant_id,
                        &base.site_id,
                        &base.robot_id,
                        &base.robot_boot_id,
                    )
                    .unwrap()
                    .len(),
                MAX_BOUNDED_REPLAY_EVENTS
            );
        }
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
    assert!(matches!(
        ledger.read_scoped_boot_bounded(
            &base.tenant_id,
            &base.site_id,
            &base.robot_id,
            &base.robot_boot_id,
        ),
        Err(LedgerError::ReplayLimitExceeded)
    ));
}

#[test]
fn scoped_boot_read_excludes_cross_scope_rows_without_disclosing_them() {
    let database = TestDatabase::new("scoped-replay");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();
    let event_id = match ledger
        .append_local_candidate(matched(&policy, 1, 1, None, None))
        .unwrap()
    {
        LocalCandidateAppendOutcome::Accepted(acknowledgement) => acknowledgement.event_id,
        LocalCandidateAppendOutcome::Duplicate(_) => panic!("fresh event must be accepted"),
    };

    let expected = ledger.read_event(&event_id).unwrap().unwrap();
    assert_eq!(
        ledger
            .read_scoped_boot_bounded(
                &base.tenant_id,
                &base.site_id,
                &base.robot_id,
                &base.robot_boot_id,
            )
            .unwrap(),
        vec![expected]
    );

    let wrong_tenant = ledger
        .read_scoped_boot_bounded(
            &[0xfe; 16],
            &base.site_id,
            &base.robot_id,
            &base.robot_boot_id,
        )
        .unwrap();
    let wrong_site = ledger
        .read_scoped_boot_bounded(
            &base.tenant_id,
            &[0xfd; 16],
            &base.robot_id,
            &base.robot_boot_id,
        )
        .unwrap();
    let absent_boot = ledger
        .read_scoped_boot_bounded(&base.tenant_id, &base.site_id, &base.robot_id, &[0xfc; 16])
        .unwrap();
    assert_eq!(wrong_tenant, absent_boot);
    assert_eq!(wrong_site, absent_boot);
    assert!(absent_boot.is_empty());
}

#[test]
fn scoped_boot_read_keeps_late_lower_sequences_queryable() {
    let database = TestDatabase::new("late-lower-sequence");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    ledger
        .append_local_candidate(matched(&policy, 1, 10, None, None))
        .unwrap();
    assert_eq!(
        scoped_sequences(&ledger, &base),
        [10],
        "the first complete boot read sees the initial high sequence"
    );

    ledger
        .append_local_candidate(matched(&policy, 2, 5, None, None))
        .unwrap();
    assert_eq!(
        scoped_sequences(&ledger, &base),
        [5, 10],
        "a later lower sequence remains visible to snapshot-digest callers"
    );
}

#[test]
fn scoped_boot_read_enforces_the_aggregate_protobuf_byte_boundary() {
    let database = TestDatabase::new("scoped-protobuf-limit");
    let policy = policy();
    let base = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();
    let per_event_bytes = MAX_BOUNDED_REPLAY_PROTOBUF_BYTES / 8;

    for index in 0..8 {
        let event_discriminator = u8::try_from(index + 1).unwrap();
        let event_discriminator = if event_discriminator >= 7 {
            event_discriminator + 2
        } else {
            event_discriminator
        };
        let matched = matched_with_wire_len(
            &policy,
            event_discriminator,
            u64::try_from(index).unwrap(),
            per_event_bytes,
        );
        assert_eq!(matched.original_wire().len(), per_event_bytes);
        ledger.append_local_candidate(matched).unwrap();
    }

    let at_limit = ledger
        .read_scoped_boot_bounded(
            &base.tenant_id,
            &base.site_id,
            &base.robot_id,
            &base.robot_boot_id,
        )
        .unwrap();
    assert_eq!(
        at_limit
            .iter()
            .map(|event| event.protobuf.len())
            .sum::<usize>(),
        MAX_BOUNDED_REPLAY_PROTOBUF_BYTES
    );

    ledger
        .append_local_candidate(matched(&policy, 11, 8, None, None))
        .unwrap();
    assert!(matches!(
        ledger.read_scoped_boot_bounded(
            &base.tenant_id,
            &base.site_id,
            &base.robot_id,
            &base.robot_boot_id,
        ),
        Err(LedgerError::ReplayLimitExceeded)
    ));
}

#[test]
fn local_evidence_append_is_atomic_idempotent_and_conflict_safe() {
    let database = TestDatabase::new("local-evidence-atomic");
    let policy = policy();
    let matched = matched_local_mcap(&policy, 0x31, 41);
    let event_id = matched.event().event_id.clone();
    let evidence =
        EvidenceObject::decode(matched.event().payload.as_ref().unwrap().value.as_slice()).unwrap();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    let LocalCandidateAppendOutcome::Accepted(accepted) = ledger
        .append_local_evidence_candidate(matched, "captures/front.mcap")
        .unwrap()
    else {
        panic!("first exact Event and descriptor append is accepted");
    };
    let replay = matched_local_mcap(&policy, 0x31, 41);
    assert_eq!(
        ledger
            .read_exact_local_evidence_replay(&replay, "captures/front.mcap")
            .unwrap(),
        Some(accepted)
    );
    assert!(matches!(
        ledger.append_local_evidence_candidate(replay, "captures/front.mcap"),
        Ok(LocalCandidateAppendOutcome::Duplicate(_))
    ));
    drop(ledger);

    let connection = Connection::open(database.path()).unwrap();
    assert_queue_counts(&connection, (1, 1, 1));
    assert_local_evidence_descriptor(&connection, &evidence, &event_id);
    drop(connection);

    let conflict_database = TestDatabase::new("local-evidence-conflict");
    let mut conflict_ledger =
        EdgeLedger::open_local_candidate(conflict_database.path(), &policy).unwrap();
    let conflict = Connection::open(conflict_database.path()).unwrap();
    insert_conflicting_local_evidence(&conflict, &evidence);
    drop(conflict);

    let conflicting_replay = matched_local_mcap(&policy, 0x32, 42);
    assert!(matches!(
        conflict_ledger
            .read_exact_local_evidence_replay(&conflicting_replay, "captures/front.mcap"),
        Err(LedgerError::DuplicateIdentityConflict)
    ));
    assert!(matches!(
        conflict_ledger.append_local_evidence_candidate(conflicting_replay, "captures/front.mcap"),
        Err(LedgerError::DuplicateIdentityConflict)
    ));
    drop(conflict_ledger);
    let conflict = Connection::open(conflict_database.path()).unwrap();
    assert_queue_counts(&conflict, (0, 0, 1));
}

#[test]
fn local_evidence_replay_waits_for_missing_descriptor_repair() {
    let database = TestDatabase::new("local-evidence-replay-repair");
    let policy = policy();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    assert!(matches!(
        ledger.append_local_candidate(matched_local_mcap(&policy, 0x38, 48)),
        Ok(LocalCandidateAppendOutcome::Accepted(_))
    ));
    let replay = matched_local_mcap(&policy, 0x38, 48);
    assert_eq!(
        ledger
            .read_exact_local_evidence_replay(&replay, "captures/front.mcap")
            .unwrap(),
        None
    );
    assert!(matches!(
        ledger.append_local_evidence_candidate(replay, "captures/front.mcap"),
        Ok(LocalCandidateAppendOutcome::Duplicate(_))
    ));
    drop(ledger);

    let connection = Connection::open(database.path()).unwrap();
    assert_queue_counts(&connection, (1, 1, 1));
}

#[test]
fn local_evidence_append_event_conflict_cannot_create_a_descriptor() {
    let database = TestDatabase::new("local-evidence-event-conflict");
    let policy = policy();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    assert!(matches!(
        ledger.append_local_candidate(matched_local_mcap(&policy, 0x37, 47)),
        Ok(LocalCandidateAppendOutcome::Accepted(_))
    ));
    assert!(matches!(
        ledger.append_local_evidence_candidate(
            matched_local_mcap(&policy, 0x37, 48),
            "captures/front.mcap"
        ),
        Err(LedgerError::DuplicateIdentityConflict)
    ));
    drop(ledger);

    let connection = Connection::open(database.path()).unwrap();
    assert_queue_counts(&connection, (1, 1, 0));
}

#[test]
fn local_evidence_append_rejects_unsafe_or_incoherent_descriptors_without_writes() {
    let database = TestDatabase::new("local-evidence-invalid");
    let policy = policy();
    let mut ledger = EdgeLedger::open_local_candidate(database.path(), &policy).unwrap();

    assert!(matches!(
        ledger.append_local_evidence_candidate(
            matched_local_mcap(&policy, 0x33, 43),
            "../captures/front.mcap"
        ),
        Err(LedgerError::InvalidIndexedEvent)
    ));
    assert!(matches!(
        ledger.append_local_evidence_candidate(
            matched_local_mcap_with(&policy, 0x34, 44, |evidence| {
                *evidence.site_id.last_mut().unwrap() ^= 1;
            }),
            "captures/front.mcap"
        ),
        Err(LedgerError::InvalidIndexedEvent)
    ));
    assert!(matches!(
        ledger.append_local_evidence_candidate(
            matched_local_mcap_with(&policy, 0x35, 45, |evidence| {
                evidence.kind = EvidenceKind::Image as i32;
                "image/jpeg".clone_into(&mut evidence.mime_type);
            }),
            "captures/front.mcap"
        ),
        Err(LedgerError::InvalidIndexedEvent)
    ));
    assert!(matches!(
        ledger.append_local_evidence_candidate(
            matched_local_mcap_with(&policy, 0x36, 46, |evidence| {
                evidence.encrypted = true;
                evidence.key_reference = vec![0x5a; 16];
            }),
            "captures/front.mcap"
        ),
        Err(LedgerError::InvalidIndexedEvent)
    ));
    drop(ledger);

    let connection = Connection::open(database.path()).unwrap();
    assert_queue_counts(&connection, (0, 0, 0));
}

fn assert_queue_counts(connection: &Connection, expected: (i64, i64, i64)) {
    let actual = connection
        .query_row(
            "SELECT
                (SELECT count(*) FROM edge_events_v1),
                (SELECT count(*) FROM edge_event_outbox_v1),
                (SELECT count(*) FROM edge_evidence_queue_items_v1)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(actual, expected);
}

fn insert_conflicting_local_evidence(connection: &Connection, evidence: &EvidenceObject) {
    connection
        .execute(
            "INSERT INTO edge_evidence_queue_items_v1 (
                 evidence_id, site_id, kind, local_locator, mime_type, sha256,
                 byte_size, created_at_seconds, created_at_nanos, encrypted,
                 key_reference, privacy_class, retention_class, source_actor_id, scope
             ) VALUES (
                 ?1, ?2, 1, 'captures/other.mcap', 'application/mcap', ?3,
                 '00000000000000000857', 1785853800, 123456789, 0, X'', ?4, ?5,
                 ?6, 'LOCAL_DEVELOPMENT_ONLY'
             )",
            params![
                evidence.evidence_id,
                evidence.site_id,
                [0xa5_u8; 32],
                evidence.privacy_class,
                evidence.retention_class,
                evidence.source_actor_id,
            ],
        )
        .unwrap();
}

fn assert_local_evidence_descriptor(
    connection: &Connection,
    evidence: &EvidenceObject,
    event_id: &[u8],
) {
    let descriptor = connection
        .query_row(
            "SELECT evidence_id, site_id, kind, local_locator, mime_type, sha256,
                    byte_size, created_at_seconds, created_at_nanos, encrypted,
                    key_reference, privacy_class, retention_class, source_actor_id,
                    scope, upload_receipt_id, ack_receipt_id
             FROM edge_evidence_queue_items_v1",
            [],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, i32>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Vec<u8>>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i32>(8)?,
                    row.get::<_, bool>(9)?,
                    row.get::<_, Vec<u8>>(10)?,
                    row.get::<_, i32>(11)?,
                    row.get::<_, i32>(12)?,
                    row.get::<_, Vec<u8>>(13)?,
                    row.get::<_, String>(14)?,
                    row.get::<_, Option<Vec<u8>>>(15)?,
                    row.get::<_, Option<Vec<u8>>>(16)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(descriptor.0, evidence.evidence_id);
    assert_eq!(descriptor.1, evidence.site_id);
    assert_eq!(descriptor.2, EvidenceKind::Mcap as i32);
    assert_eq!(descriptor.3, "captures/front.mcap");
    assert_eq!(descriptor.4, "application/mcap");
    assert_eq!(descriptor.5, vec![0xa5; 32]);
    assert_eq!(descriptor.6, "00000000000000000857");
    assert_eq!(descriptor.7, 1_785_853_800);
    assert_eq!(descriptor.8, 123_456_789);
    assert!(!descriptor.9);
    assert!(descriptor.10.is_empty());
    assert_eq!(descriptor.11, evidence.privacy_class);
    assert_eq!(descriptor.12, evidence.retention_class);
    assert_eq!(descriptor.13, evidence.source_actor_id);
    assert_eq!(descriptor.14, "LOCAL_DEVELOPMENT_ONLY");
    assert_eq!(descriptor.15, None);
    assert_eq!(descriptor.16, None);
    let stored_event_id: Vec<u8> = connection
        .query_row("SELECT event_id FROM edge_events_v1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(stored_event_id, event_id);
}

fn scoped_sequences(ledger: &EdgeLedger, base: &EventEnvelope) -> Vec<u64> {
    ledger
        .read_scoped_boot_bounded(
            &base.tenant_id,
            &base.site_id,
            &base.robot_id,
            &base.robot_boot_id,
        )
        .unwrap()
        .into_iter()
        .map(|event| event.source_sequence)
        .collect()
}

fn policy() -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap()
}

fn matched_local_mcap(
    policy: &SourceAdmissionPolicySnapshot,
    event_discriminator: u8,
    source_sequence: u64,
) -> SourcePolicyMatchedEventEnvelope {
    matched_local_mcap_with(policy, event_discriminator, source_sequence, |_| {})
}

fn matched_local_mcap_with(
    policy: &SourceAdmissionPolicySnapshot,
    event_discriminator: u8,
    source_sequence: u64,
    mutate: impl FnOnce(&mut EvidenceObject),
) -> SourcePolicyMatchedEventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    *event.event_id.last_mut().unwrap() = event_discriminator;
    event.source_sequence = Some(source_sequence);
    event.content_hash.clear();
    event.signature = None;
    let mut evidence =
        EvidenceObject::decode(event.payload.as_ref().unwrap().value.as_slice()).unwrap();
    evidence.kind = EvidenceKind::Mcap as i32;
    "engram://site/evidence/front".clone_into(&mut evidence.uri);
    "application/mcap".clone_into(&mut evidence.mime_type);
    evidence.byte_size = 857;
    evidence.sha256 = vec![0xa5; 32];
    evidence.created_at.as_mut().unwrap().seconds = 1_785_853_800;
    evidence.created_at.as_mut().unwrap().nanos = 123_456_789;
    evidence.encrypted = false;
    evidence.key_reference.clear();
    mutate(&mut evidence);
    event.payload.as_mut().unwrap().value = evidence.encode_to_vec();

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

fn matched_with_wire_len(
    policy: &SourceAdmissionPolicySnapshot,
    event_discriminator: u8,
    source_sequence: u64,
    target: usize,
) -> SourcePolicyMatchedEventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    *event.event_id.last_mut().unwrap() = event_discriminator;
    event.source_sequence = Some(source_sequence);
    event.content_hash.clear();
    event.signature = None;
    let mut payload =
        EvidenceObject::decode(event.payload.as_ref().unwrap().value.as_slice()).unwrap();
    let signing_key = SigningKey::from_bytes(&SIGNING_SEED);
    let validity = KeyValidity::new(1_600_000_000, 0, 2_000_000_000, 0).unwrap();

    for _ in 0..16 {
        event.payload.as_mut().unwrap().value = payload.encode_to_vec();
        let unsigned = decode_and_validate(
            &event.encode_to_vec(),
            &[evidence_object_schema_registration()],
        )
        .unwrap();
        let signed = sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity)).unwrap();
        let actual = signed.wire().len();
        if actual == target {
            let validated =
                decode_and_validate(signed.wire(), &[evidence_object_schema_registration()])
                    .unwrap();
            return policy.evaluate(validated).unwrap();
        }
        if actual < target {
            payload.uri.push_str(&"x".repeat(target - actual));
        } else {
            payload.uri.truncate(
                payload
                    .uri
                    .len()
                    .checked_sub(actual - target)
                    .expect("target exceeds the fixed-size event fields"),
            );
        }
    }
    panic!("could not construct a signed event with encoded length {target}");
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
