use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::{Compression, RequestContext};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{
    draft_batch_hash, validate_append_call, AppendCall, AppendError, AppendEvents, AppendStatus,
    EdgeEventBatchSink, TrustedEventScope,
};
use engram_ledger::EdgeLedger;
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "fixture";

#[tokio::test]
async fn malformed_payload_fuzz_corpus_never_panics_or_admits() {
    let database = temporary_database();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let sink = EdgeEventBatchSink::new(ledger, vec![evidence_object_schema_registration()], policy)
        .unwrap();
    let append = AppendEvents::new(sink);
    let scope = trusted_scope();

    assert_eq!(
        validate_append_call(&scope, &call(vec![GOLDEN_WIRE.to_vec()])),
        Ok(uuid(ROBOT_BOOT_ID))
    );

    let mut corpus = vec![Vec::new(), vec![0], vec![0x0a, 0xff]];
    corpus.extend((0..GOLDEN_WIRE.len()).map(|end| GOLDEN_WIRE[..end].to_vec()));
    corpus.extend((0..GOLDEN_WIRE.len()).map(|position| {
        let mut wire = GOLDEN_WIRE.to_vec();
        wire[position] ^= 0xff;
        wire
    }));

    for wire in corpus {
        let reply = append
            .append(&scope, call(vec![wire]))
            .await
            .expect("malformed event bytes remain a bounded per-event result");
        assert_eq!(reply.results.len(), 1);
        assert!(matches!(
            reply.results[0].status,
            AppendStatus::Rejected | AppendStatus::Quarantined
        ));
    }

    drop(append);
    remove_database(&database);
}

#[tokio::test]
async fn malformed_batch_fuzz_seeds_fail_at_the_public_boundary() {
    let database = temporary_database();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let sink = EdgeEventBatchSink::new(ledger, vec![evidence_object_schema_registration()], policy)
        .unwrap();
    let append = AppendEvents::new(sink);
    let scope = trusted_scope();

    let cases = [
        (
            AppendCall {
                event_wires: Vec::new(),
                ..call(vec![GOLDEN_WIRE.to_vec()])
            },
            AppendError::EmptyBatch,
        ),
        (call(vec![Vec::new(); 65]), AppendError::TooManyEvents),
        (
            call(vec![vec![0; 1024 * 1024 + 1]]),
            AppendError::EventTooLarge,
        ),
        (
            call(vec![vec![0; 1024 * 1024]; 5]),
            AppendError::BatchTooLarge,
        ),
        (
            AppendCall {
                compression: Compression::Gzip as i32,
                ..call(vec![GOLDEN_WIRE.to_vec()])
            },
            AppendError::UnsupportedCompression,
        ),
        (
            AppendCall {
                batch_hash: vec![0; 32],
                ..call(vec![GOLDEN_WIRE.to_vec()])
            },
            AppendError::BatchHashMismatch,
        ),
        (
            AppendCall {
                request_context: Some(RequestContext {
                    on_behalf_of_id: uuid(PRINCIPAL_ID).as_bytes().to_vec(),
                    ..context()
                }),
                ..call(vec![GOLDEN_WIRE.to_vec()])
            },
            AppendError::ContextMismatch,
        ),
        (
            AppendCall {
                robot_boot_id: Uuid::nil().as_bytes().to_vec(),
                ..call(vec![GOLDEN_WIRE.to_vec()])
            },
            AppendError::InvalidRobotBootId,
        ),
        (
            AppendCall {
                robot_boot_id: invalid_variant_uuid(uuid(ROBOT_BOOT_ID))
                    .as_bytes()
                    .to_vec(),
                ..call(vec![GOLDEN_WIRE.to_vec()])
            },
            AppendError::InvalidRobotBootId,
        ),
    ];

    for (candidate, expected) in cases {
        assert_eq!(validate_append_call(&scope, &candidate), Err(expected));
        assert_eq!(append.append(&scope, candidate).await, Err(expected));
    }

    drop(append);
    remove_database(&database);

    assert_eq!(
        TrustedEventScope::new(
            Uuid::nil(),
            uuid(SITE_ID),
            uuid(PRINCIPAL_ID),
            uuid(ROBOT_ID),
            PURPOSE,
        ),
        Err(AppendError::InvalidTrustedScope)
    );
    assert_eq!(
        TrustedEventScope::new(
            invalid_variant_uuid(uuid(TENANT_ID)),
            uuid(SITE_ID),
            uuid(PRINCIPAL_ID),
            uuid(ROBOT_ID),
            PURPOSE,
        ),
        Err(AppendError::InvalidTrustedScope)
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

fn call(event_wires: Vec<Vec<u8>>) -> AppendCall {
    AppendCall {
        request_context: Some(context()),
        robot_boot_id: uuid(ROBOT_BOOT_ID).as_bytes().to_vec(),
        compression: Compression::None as i32,
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
    }
}

fn context() -> RequestContext {
    RequestContext {
        principal_id: uuid(PRINCIPAL_ID).as_bytes().to_vec(),
        tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
        site_id: uuid(SITE_ID).as_bytes().to_vec(),
        robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
        purpose: PURPOSE.to_owned(),
        ..RequestContext::default()
    }
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn invalid_variant_uuid(value: Uuid) -> Uuid {
    let mut bytes = *value.as_bytes();
    bytes[8] = (bytes[8] & 0x3f) | 0xc0;
    Uuid::from_bytes(bytes)
}

fn temporary_database() -> std::path::PathBuf {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "engram-m1-006-malformed-{}-{id}.sqlite",
        std::process::id(),
    ))
}

fn remove_database(path: &std::path::Path) {
    for suffix in ["", "-shm", "-wal"] {
        let candidate = std::path::PathBuf::from(format!("{}{suffix}", path.display()));
        let _ = std::fs::remove_file(candidate);
    }
}
