use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::signature::INTEGRITY_PROFILE;
use engram_core::source_admission::{SourceAdmissionPolicySnapshot, SOURCE_ADMISSION_PROFILE};
use engram_ledger::{AdmissionScope, EdgeLedger, LedgerError, LocalCandidateAppendOutcome};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

#[test]
fn local_candidate_event_is_committed_with_every_receipt_before_acknowledgement() {
    let database = tempfile("receipts");
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let matched = policy
        .evaluate(
            decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap(),
        )
        .unwrap();
    let expected_schema = schema_receipt_bytes(matched.schema_receipt());
    let expected_integrity = integrity_receipt_bytes(matched.integrity_receipt());
    let expected_source = source_receipt_bytes(matched.source_policy_match_receipt());
    let event_id: [u8; 16] = matched.event().event_id.as_slice().try_into().unwrap();
    let robot_id: [u8; 16] = matched.event().robot_id.as_slice().try_into().unwrap();
    let robot_boot_id: [u8; 16] = matched.event().robot_boot_id.as_slice().try_into().unwrap();
    let source_sequence = matched.event().source_sequence.unwrap();

    let mut ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let acknowledgement = match ledger.append_local_candidate(matched).unwrap() {
        LocalCandidateAppendOutcome::Accepted(acknowledgement) => acknowledgement,
        LocalCandidateAppendOutcome::Duplicate(_) => panic!("fresh event must be accepted"),
    };
    assert_eq!(acknowledgement.event_id, event_id);
    assert_eq!(acknowledgement.robot_id, robot_id);
    assert_eq!(acknowledgement.robot_boot_id, robot_boot_id);
    assert_eq!(acknowledgement.source_sequence, source_sequence);

    drop(ledger);
    let ledger = EdgeLedger::open(&database).unwrap();
    let stored = ledger
        .read_boot(&robot_id, &robot_boot_id, None)
        .unwrap()
        .events
        .pop()
        .unwrap();
    assert_eq!(stored.event_id, event_id);
    assert_eq!(stored.protobuf, GOLDEN_WIRE);
    assert_eq!(stored.receipts.schema, expected_schema);
    assert_eq!(stored.receipts.integrity_profile, INTEGRITY_PROFILE);
    assert_eq!(stored.receipts.integrity, expected_integrity);
    assert_eq!(
        stored.receipts.source_policy_profile,
        SOURCE_ADMISSION_PROFILE
    );
    assert_eq!(stored.receipts.source_policy, expected_source);
    assert_eq!(stored.admission_scope, AdmissionScope::LocalDevelopmentOnly);
    assert_eq!(stored.policy_snapshot_sha256, *policy.sha256());
    assert_eq!(stored.policy_epoch, 1);

    let stored_by_id = ledger.read_event(&event_id).unwrap().unwrap();
    assert_eq!(stored_by_id, stored);
    assert_eq!(stored_by_id.protobuf, GOLDEN_WIRE);
    assert!(ledger.read_event(&[0xff; 16]).unwrap().is_none());

    let checkpoint = ledger.checkpoint_passive().unwrap();
    assert!(!checkpoint.busy);
    assert!(checkpoint.checkpointed_frames <= checkpoint.log_frames);

    remove_database(&database);
}

#[test]
fn draft_match_cannot_append_through_the_production_shaped_open() {
    let database = tempfile("unapproved");
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let matched = policy
        .evaluate(
            decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap(),
        )
        .unwrap();
    let robot_id = matched.event().robot_id.clone();
    let robot_boot_id = matched.event().robot_boot_id.clone();
    let mut ledger = EdgeLedger::open(&database).unwrap();

    assert!(matches!(
        ledger.append(matched),
        Err(LedgerError::PolicyAuthorityUnavailable)
    ));
    assert!(ledger
        .read_boot(&robot_id, &robot_boot_id, None)
        .unwrap()
        .events
        .is_empty());

    remove_database(&database);
}

fn schema_receipt_bytes(receipt: &engram_core::event::SchemaAdmissionReceipt) -> Vec<u8> {
    let mut encoded = vec![receipt.format_version()];
    encoded.extend_from_slice(receipt.admission_profile_sha256());
    encoded.extend_from_slice(receipt.registry_snapshot_sha256());
    encoded.extend_from_slice(receipt.schema_entry_sha256());
    encoded.extend_from_slice(receipt.descriptor_sha256());
    encoded.extend_from_slice(receipt.validator_manifest_sha256());
    encoded
}

fn integrity_receipt_bytes(receipt: &engram_core::signature::IntegrityReceipt) -> Vec<u8> {
    let mut encoded = vec![receipt.format_version()];
    encoded.extend_from_slice(receipt.integrity_profile_sha256());
    encoded.extend_from_slice(receipt.exact_wire_sha256());
    encoded.extend_from_slice(receipt.content_hash());
    encoded.extend_from_slice(receipt.key_id());
    encoded.extend_from_slice(&receipt.signed_at_seconds().to_be_bytes());
    encoded.extend_from_slice(&receipt.signed_at_nanos().to_be_bytes());
    encoded
}

fn source_receipt_bytes(
    receipt: &engram_core::source_admission::SourcePolicyMatchReceipt,
) -> Vec<u8> {
    let mut encoded = vec![receipt.format_version()];
    encoded.extend_from_slice(receipt.policy_snapshot_sha256());
    encoded.extend_from_slice(&receipt.policy_epoch().to_be_bytes());
    encoded.push(1);
    encoded
}

fn tempfile(label: &str) -> std::path::PathBuf {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "engram-m1-003-{label}-{}-{id}.sqlite",
        std::process::id()
    ))
}

fn remove_database(path: &std::path::Path) {
    for suffix in ["", "-shm", "-wal"] {
        let candidate = std::path::PathBuf::from(format!("{}{suffix}", path.display()));
        let _ = std::fs::remove_file(candidate);
    }
}

#[test]
fn only_the_pinned_authority_can_grant_local_append() {
    use ed25519_dalek::{Signer, SigningKey};
    use engram_ledger::{AppendOutcome, LocalAuthorityGrant};
    let database = tempfile("grant");
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let key = SigningKey::from_bytes(&[42; 32]);
    let grant = LocalAuthorityGrant::new(&policy, 0, i64::MAX);
    let signature = key.sign(&grant.signing_bytes());
    assert!(EdgeLedger::open_with_local_grant(
        &database,
        &policy,
        grant,
        &signature,
        &SigningKey::from_bytes(&[41; 32]).verifying_key()
    )
    .is_err());
    let mut ledger = EdgeLedger::open_with_local_grant(
        &database,
        &policy,
        grant,
        &signature,
        &key.verifying_key(),
    )
    .unwrap();
    let matched = || {
        policy
            .evaluate(
                decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap(),
            )
            .unwrap()
    };
    assert!(matches!(
        ledger.append(matched()).unwrap(),
        AppendOutcome::Accepted(_)
    ));
    assert!(matches!(
        ledger.append(matched()).unwrap(),
        AppendOutcome::Duplicate(_)
    ));
    remove_database(&database);
}
