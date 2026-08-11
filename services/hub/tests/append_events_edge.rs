use ed25519_dalek::SigningKey;
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration, immutable_content_projection,
};
use engram_core::proto::{Compression, EventEnvelope, RequestContext};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{
    draft_batch_hash, AppendAdmissionScope, AppendCall, AppendEventResult, AppendEvents,
    AppendReason, AppendStatus, EdgeEventBatchSink, TrustedEventScope,
};
use engram_ledger::EdgeLedger;
use prost::Message;
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const TAMPERED_SIGNATURE_WIRE: &[u8] =
    include_bytes!("../../../tests/fixtures/golden_event_tampered_signature.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const EVENT_ID_2: &str = "01989abc-0000-7000-8000-000000000002";
const EVENT_ID_3: &str = "01989abc-0000-7000-8000-000000000003";
const EVENT_ID_4: &str = "01989abc-0000-7000-8000-000000000004";
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const OTHER_ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000007";
const PURPOSE: &str = "fixture";
const GOLDEN_BATCH_HASH: [u8; 32] = [
    0xa5, 0x95, 0x77, 0xe4, 0x17, 0x5c, 0xa4, 0x11, 0x9b, 0xf4, 0xbe, 0x59, 0x79, 0xbd, 0xdf, 0x5e,
    0x8b, 0x55, 0x47, 0x46, 0xf4, 0x4c, 0xd1, 0x96, 0xd2, 0x93, 0xda, 0x2d, 0xb6, 0x92, 0x0f, 0xfa,
];
const SIGNING_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

#[tokio::test]
async fn edge_append_preserves_exact_event_replay_and_rejects_a_bad_signature() {
    assert_eq!(draft_batch_hash(&[GOLDEN_WIRE.to_vec()]), GOLDEN_BATCH_HASH);

    let database = temporary_database();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let sink = EdgeEventBatchSink::new(ledger, vec![evidence_object_schema_registration()], policy)
        .unwrap();
    let append = AppendEvents::new(sink);
    let scope = trusted_scope();

    let accepted = append
        .append(&scope, call(GOLDEN_WIRE))
        .await
        .expect("golden Event appends through the public seam");
    assert!(matches!(
        accepted.results.as_slice(),
        [result]
            if result.event_id == Some(uuid(EVENT_ID))
                && result.status == AppendStatus::Accepted
                && result.reason.is_none()
                && result.admission_scope == AppendAdmissionScope::LocalDevelopmentOnly
    ));
    assert_eq!(
        accepted.highest_durable_source_sequence,
        EventEnvelope::decode(GOLDEN_WIRE).unwrap().source_sequence
    );
    assert!(accepted.server_time.is_some());

    let duplicate = append
        .append(&scope, call(GOLDEN_WIRE))
        .await
        .expect("exact replay remains a successful call");
    assert!(matches!(
        duplicate.results.as_slice(),
        [result]
            if result.event_id == Some(uuid(EVENT_ID))
                && result.status == AppendStatus::Duplicate
                && result.reason.is_none()
    ));

    let rejected = append
        .append(&scope, call(TAMPERED_SIGNATURE_WIRE))
        .await
        .expect("an invalid signature is a per-Event disposition");
    assert!(matches!(
        rejected.results.as_slice(),
        [result]
            if result.event_id == Some(uuid(EVENT_ID))
                && result.status == AppendStatus::Rejected
                && result.reason == Some(AppendReason::IntegrityOrSourceRejected)
                && result.admission_scope == AppendAdmissionScope::LocalDevelopmentOnly
    ));

    let wrong_scope = TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRINCIPAL_ID),
        uuid(OTHER_ROBOT_ID),
        PURPOSE,
    )
    .unwrap();
    let mut wrong_scope_call = call(TAMPERED_SIGNATURE_WIRE);
    wrong_scope_call.request_context.as_mut().unwrap().robot_id =
        uuid(OTHER_ROBOT_ID).as_bytes().to_vec();
    let rejected_without_scope_disclosure = append
        .append(&wrong_scope, wrong_scope_call)
        .await
        .expect("integrity rejection remains a per-Event disposition");
    assert!(matches!(
        rejected_without_scope_disclosure.results.as_slice(),
        [result]
            if result.status == AppendStatus::Rejected
                && result.reason == Some(AppendReason::IntegrityOrSourceRejected)
    ));

    drop(append);
    remove_database(&database);
}

#[tokio::test]
async fn edge_append_preserves_one_durable_set_across_reorder_delay_replay_and_reopen() {
    let database = temporary_database();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let sink = EdgeEventBatchSink::new(ledger, vec![evidence_object_schema_registration()], policy)
        .unwrap();
    let append = AppendEvents::new(sink);
    let scope = trusted_scope();
    let first = signed_event(1);
    let delayed = signed_event(2);
    let third = signed_event(3);

    let reordered = append
        .append(&scope, call_many(vec![third.clone(), first.clone()]))
        .await
        .expect("the reordered batch reaches durable Edge storage");
    assert_eq!(reordered.results.len(), 2);
    assert_result(
        &reordered.results[0],
        EVENT_ID_3,
        AppendStatus::Accepted,
        None,
    );
    assert_result(
        &reordered.results[1],
        EVENT_ID,
        AppendStatus::Accepted,
        None,
    );
    assert_eq!(reordered.highest_durable_source_sequence, Some(3));

    let replay = append
        .append(&scope, call_many(vec![third.clone(), first.clone()]))
        .await
        .expect("an exact reordered replay is idempotent");
    assert_eq!(replay.results.len(), 2);
    assert_result(
        &replay.results[0],
        EVENT_ID_3,
        AppendStatus::Duplicate,
        None,
    );
    assert_result(&replay.results[1], EVENT_ID, AppendStatus::Duplicate, None);
    assert_eq!(replay.highest_durable_source_sequence, Some(3));

    let delayed_reply = append
        .append(&scope, call_many(vec![delayed.clone()]))
        .await
        .expect("a delayed lower source sequence remains appendable");
    assert_eq!(delayed_reply.results.len(), 1);
    assert_result(
        &delayed_reply.results[0],
        EVENT_ID_2,
        AppendStatus::Accepted,
        None,
    );
    assert_eq!(delayed_reply.highest_durable_source_sequence, Some(2));

    let rejected = append
        .append(&scope, call_many(vec![tampered_signature_wire(4)]))
        .await
        .expect("an invalid signature remains a per-Event disposition");
    assert_eq!(rejected.results.len(), 1);
    assert_result(
        &rejected.results[0],
        EVENT_ID_4,
        AppendStatus::Rejected,
        Some(AppendReason::IntegrityOrSourceRejected),
    );
    assert_eq!(rejected.highest_durable_source_sequence, None);

    drop(append);

    assert_reopened_history(
        &database,
        [first.as_slice(), delayed.as_slice(), third.as_slice()],
    );
    remove_database(&database);
}

fn assert_result(
    result: &AppendEventResult,
    event_id: &str,
    status: AppendStatus,
    reason: Option<AppendReason>,
) {
    assert_eq!(result.event_id, Some(uuid(event_id)));
    assert_eq!(result.status, status);
    assert_eq!(result.reason, reason);
    assert_eq!(
        result.admission_scope,
        AppendAdmissionScope::LocalDevelopmentOnly
    );
}

fn assert_reopened_history(database: &std::path::Path, expected_wires: [&[u8]; 3]) {
    let reopened = EdgeLedger::open(database).expect("the durable ledger reopens");
    let durable = reopened
        .read_boot(
            uuid(ROBOT_ID).as_bytes(),
            uuid(ROBOT_BOOT_ID).as_bytes(),
            None,
        )
        .expect("the reopened ledger exposes its immutable boot history");
    assert_eq!(
        durable
            .events
            .iter()
            .map(|event| event.source_sequence)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(
        durable
            .events
            .iter()
            .map(|event| event.protobuf.as_slice())
            .collect::<Vec<_>>(),
        expected_wires
    );
}

fn trusted_scope() -> TrustedEventScope {
    TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRINCIPAL_ID),
        uuid(ROBOT_ID),
        PURPOSE,
    )
    .unwrap()
}

fn call(wire: &[u8]) -> AppendCall {
    call_many(vec![wire.to_vec()])
}

fn call_many(event_wires: Vec<Vec<u8>>) -> AppendCall {
    AppendCall {
        request_context: Some(RequestContext {
            principal_id: uuid(PRINCIPAL_ID).as_bytes().to_vec(),
            tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
            site_id: uuid(SITE_ID).as_bytes().to_vec(),
            robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
            purpose: PURPOSE.to_owned(),
            ..RequestContext::default()
        }),
        robot_boot_id: uuid(ROBOT_BOOT_ID).as_bytes().to_vec(),
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
        compression: Compression::None as i32,
    }
}

fn signed_event(source_sequence: u64) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    let discriminator = u16::try_from(source_sequence).unwrap().to_be_bytes();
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
    sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity))
        .unwrap()
        .wire()
        .to_vec()
}

fn tampered_signature_wire(source_sequence: u64) -> Vec<u8> {
    let signed = EventEnvelope::decode(signed_event(source_sequence).as_slice()).unwrap();
    let mut tampered = signed.clone();
    *tampered
        .signature
        .as_mut()
        .unwrap()
        .value
        .first_mut()
        .unwrap() ^= 1;

    assert_eq!(
        immutable_content_projection(&tampered),
        immutable_content_projection(&signed)
    );
    assert_eq!(tampered.content_hash, signed.content_hash);
    let original_signature = signed.signature.as_ref().unwrap();
    let tampered_signature = tampered.signature.as_ref().unwrap();
    assert_eq!(tampered_signature.algorithm, original_signature.algorithm);
    assert_eq!(tampered_signature.key_id, original_signature.key_id);
    assert_eq!(tampered_signature.signed_at, original_signature.signed_at);
    assert_ne!(tampered_signature.value, original_signature.value);

    tampered.encode_to_vec()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn temporary_database() -> std::path::PathBuf {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "engram-m1-006-edge-{}-{id}.sqlite",
        std::process::id()
    ))
}

fn remove_database(path: &std::path::Path) {
    for suffix in ["", "-shm", "-wal"] {
        let candidate = std::path::PathBuf::from(format!("{}{suffix}", path.display()));
        let _ = std::fs::remove_file(candidate);
    }
}
