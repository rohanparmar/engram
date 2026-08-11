use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::{Compression, EventEnvelope, RequestContext};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{
    draft_batch_hash, AppendAdmissionScope, AppendCall, AppendEvents, AppendReason, AppendStatus,
    EdgeEventBatchSink, TrustedEventScope,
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
    let event_wires = vec![wire.to_vec()];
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
