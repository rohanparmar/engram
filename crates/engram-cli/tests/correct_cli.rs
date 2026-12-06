use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use ed25519_dalek::SigningKey;
use engram_cli::correction::{
    correct_memory_help, parse_correct_memory, run_correct_memory, CorrectionCommandOperationError,
    CorrectionOutputMode, CorrectionReceipt,
};
use engram_core::event::{
    correction_schema_registration, decode_and_validate, CORRECTION_EVENT_TYPE,
    CORRECTION_SCHEMA_VERSION, CORRECTION_TYPE_URL,
};
use engram_core::proto::{
    scalar_value, CorrectMemoryRequest, CorrectionAssertion, EventEnvelope, RequestContext,
    ScalarValue, Scope, TimeInterval,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use prost::Message as _;
use prost_types::{Any, Timestamp};

const DATABASE_ENV: &str = "ENGRAM_CORRECTION_DATABASE_URL";
const DATABASE_URL: &str = "postgresql://correction:secret@127.0.0.1/engram";
const ACTOR_ID: &str = "01890f47-e7c1-7cc6-8000-000000000003";
const TARGET_CLAIM_ID: &str = "01890f47-e7c1-7cc6-8000-000000000004";
const CORRECTION_EVENT_ID: &str = "01890f47-e7c1-7cc6-8000-000000000005";
const NEW_CLAIM_ID: &str = "01890f47-e7c1-7cc6-8000-000000000006";
const CORRECTS_EDGE_ID: &str = "01890f47-e7c1-7cc6-8000-000000000007";
const EVIDENCE_EVENT_ID: &str = "01890f47-e7c1-7cc6-8000-000000000008";
const EVIDENCE_EDGE_ID: &str = "01890f47-e7c1-7cc6-8000-000000000009";
const SUBJECT_ENTITY_ID: &str = "01890f47-e7c1-7cc6-8000-00000000000a";
const CORRECTED_OWNER_ID: &str = "01890f47-e7c1-7cc6-8000-00000000000b";
const TENANT_ID: &str = "01890f47-e7c1-7cc6-8000-00000000000c";
const SITE_ID: &str = "01890f47-e7c1-7cc6-8000-00000000000d";
const OTHER_ACTOR_ID: &str = "01890f47-e7c1-7cc6-8000-00000000000f";

fn valid_arguments() -> Vec<String> {
    arguments_with_event_file(write_input(
        "correction-event",
        &correction_event_wire(ACTOR_ID),
    ))
}

fn arguments_with_event_file(event_file: impl AsRef<Path>) -> Vec<String> {
    [
        "--event-file",
        event_file.as_ref().to_str().expect("UTF-8 test path"),
        "--actor-id",
        ACTOR_ID,
        "--new-claim-id",
        NEW_CLAIM_ID,
        "--corrects-edge-id",
        CORRECTS_EDGE_ID,
        "--database-url-env",
        DATABASE_ENV,
    ]
    .map(str::to_owned)
    .to_vec()
}

fn database_environment(name: &OsStr) -> Option<OsString> {
    (name == OsStr::new(DATABASE_ENV)).then(|| OsString::from(DATABASE_URL))
}

#[test]
fn exact_correction_inputs_are_parsed_and_database_secret_is_redacted() {
    let arguments = valid_arguments();
    let request = parse_correct_memory(&arguments, database_environment)
        .expect("valid bounded correction request");

    assert_eq!(request.actor_id().to_string(), ACTOR_ID);
    assert_eq!(request.event_file(), Path::new(&arguments[1]));
    assert_eq!(request.new_claim_id().to_string(), NEW_CLAIM_ID);
    assert_eq!(request.corrects_edge_id().to_string(), CORRECTS_EDGE_ID);
    assert!(request.evidence().is_none());
    assert_eq!(request.database_url(), DATABASE_URL);
    assert!(!format!("{request:?}").contains(DATABASE_URL));
    assert!(!format!("{request:?}").contains("secret"));
    assert!(!format!("{request:?}").contains(ACTOR_ID));
    assert!(!format!("{request:?}").contains(NEW_CLAIM_ID));
    assert!(!format!("{request:?}").contains(&arguments[1]));
}

#[tokio::test]
async fn unreadable_or_malformed_event_never_reaches_the_correction_runner() {
    let malformed = write_input("malformed-correction-event", b"not an EventEnvelope");
    let arguments = arguments_with_event_file(malformed);
    let called = AtomicBool::new(false);

    let result = run_correct_memory(
        &arguments,
        CorrectionOutputMode::Json,
        database_environment,
        |_, _| async {
            called.store(true, Ordering::Relaxed);
            Err(CorrectionCommandOperationError::AuthorityUnavailable)
        },
    )
    .await;

    assert!(!called.load(Ordering::Relaxed));
    assert_eq!(result.exit_code(), 1);
    assert_eq!(
        result.stderr(),
        Some("{\"error\":{\"code\":\"CORRECTION_EVENT_INVALID\",\"message\":\"correction Event is invalid\"}}")
    );
}

#[tokio::test]
async fn exact_event_is_hub_bound_before_runner_and_cli_actor_cannot_override_it() {
    let exact_event_wire = correction_event_wire(ACTOR_ID);
    let event_file = write_input("bound-correction-event", &exact_event_wire);
    let arguments = arguments_with_event_file(&event_file);
    let result = run_correct_memory(
        &arguments,
        CorrectionOutputMode::Json,
        database_environment,
        |request, candidate| async move {
            assert_eq!(candidate.exact_event_wire(), exact_event_wire);
            assert_eq!(
                uuid::Uuid::from_bytes(candidate.correction_event_id().into_bytes()).to_string(),
                CORRECTION_EVENT_ID
            );
            assert_eq!(
                uuid::Uuid::from_bytes(candidate.target_claim_id().into_bytes()).to_string(),
                TARGET_CLAIM_ID
            );
            assert_eq!(candidate.rationale(), "corrected after direct inspection");
            assert_eq!(request.event_file(), event_file);
            CorrectionReceipt::projected(
                uuid(CORRECTION_EVENT_ID),
                request.new_claim_id(),
                uuid(TARGET_CLAIM_ID),
                request.corrects_edge_id(),
            )
        },
    )
    .await;

    assert_eq!(result.exit_code(), 0);

    let mismatched_event = write_input(
        "actor-mismatched-correction-event",
        &correction_event_wire(OTHER_ACTOR_ID),
    );
    let mismatched_arguments = arguments_with_event_file(mismatched_event);
    let called = AtomicBool::new(false);
    let rejected = run_correct_memory(
        &mismatched_arguments,
        CorrectionOutputMode::Json,
        database_environment,
        |_, _| async {
            called.store(true, Ordering::Relaxed);
            Err(CorrectionCommandOperationError::AuthorityUnavailable)
        },
    )
    .await;

    assert!(!called.load(Ordering::Relaxed));
    assert_eq!(rejected.exit_code(), 1);
    assert_eq!(
        rejected.stderr(),
        Some("{\"error\":{\"code\":\"CORRECTION_INVALID_REQUEST\",\"message\":\"correction request is invalid\"}}")
    );
}

#[tokio::test]
async fn projected_correction_renders_stable_json_bound_to_exact_request_ids() {
    let result = run_correct_memory(
        &valid_arguments(),
        CorrectionOutputMode::Json,
        database_environment,
        |request, _| async move {
            CorrectionReceipt::projected(
                uuid(CORRECTION_EVENT_ID),
                request.new_claim_id(),
                uuid(TARGET_CLAIM_ID),
                request.corrects_edge_id(),
            )
        },
    )
    .await;

    assert_eq!(result.exit_code(), 0);
    assert!(result.stderr().is_none());
    assert_eq!(
        result.stdout(),
        Some(concat!(
            "{\"command\":\"correct.memory\",",
            "\"correction_event_id\":\"01890f47-e7c1-7cc6-8000-000000000005\",",
            "\"corrects_edge_id\":\"01890f47-e7c1-7cc6-8000-000000000007\",",
            "\"new_claim_id\":\"01890f47-e7c1-7cc6-8000-000000000006\",",
            "\"new_claim_validation_status\":\"REVALIDATED_AND_PROJECTED\",",
            "\"original_claim_preserved\":true,",
            "\"relation\":\"CORRECTS\",",
            "\"status\":\"PROJECTED\",",
            "\"target_claim_id\":\"01890f47-e7c1-7cc6-8000-000000000004\"}"
        ))
    );
}

fn uuid(value: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(value).expect("fixture UUIDv7")
}

#[test]
fn optional_evidence_requires_and_retains_one_exact_retry_identity_triple() {
    let mut arguments = valid_arguments();
    arguments.extend(
        [
            "--evidence-event-id",
            EVIDENCE_EVENT_ID,
            "--evidence-ordinal",
            "17",
            "--evidence-edge-id",
            EVIDENCE_EDGE_ID,
        ]
        .map(str::to_owned),
    );

    let request = parse_correct_memory(&arguments, database_environment)
        .expect("complete evidence identity is accepted");
    let evidence = request.evidence().expect("evidence was supplied");
    assert_eq!(evidence.event_id().to_string(), EVIDENCE_EVENT_ID);
    assert_eq!(evidence.reference_ordinal(), 17);
    assert_eq!(evidence.edge_id().to_string(), EVIDENCE_EDGE_ID);

    arguments.truncate(arguments.len() - 2);
    let error = parse_correct_memory(&arguments, database_environment)
        .expect_err("partial evidence identity must fail");
    assert_eq!(error.code(), "INVALID_ARGUMENT");
    assert_eq!(error.exit_code(), 2);
}

#[tokio::test]
async fn optional_evidence_is_bound_into_the_hub_candidate_before_execution() {
    let mut arguments = valid_arguments();
    arguments.extend(
        [
            "--evidence-event-id",
            EVIDENCE_EVENT_ID,
            "--evidence-ordinal",
            "17",
            "--evidence-edge-id",
            EVIDENCE_EDGE_ID,
        ]
        .map(str::to_owned),
    );

    let result = run_correct_memory(
        &arguments,
        CorrectionOutputMode::Json,
        database_environment,
        |request, candidate| async move {
            let evidence = candidate.ids().evidence().expect("Hub evidence identity");
            assert_eq!(
                uuid::Uuid::from_bytes(evidence.edge_id().into_bytes()).to_string(),
                EVIDENCE_EDGE_ID
            );
            assert_eq!(
                uuid::Uuid::from_bytes(evidence.reference().event_id().into_bytes()).to_string(),
                EVIDENCE_EVENT_ID
            );
            assert_eq!(evidence.reference().reference_ordinal(), 17);
            CorrectionReceipt::projected(
                uuid(CORRECTION_EVENT_ID),
                request.new_claim_id(),
                uuid(TARGET_CLAIM_ID),
                request.corrects_edge_id(),
            )
        },
    )
    .await;

    assert_eq!(result.exit_code(), 0);

    let ordinal_value = arguments.len() - 3;
    arguments[ordinal_value] = "256".to_owned();
    let called = AtomicBool::new(false);
    let rejected = run_correct_memory(
        &arguments,
        CorrectionOutputMode::Json,
        database_environment,
        |_, _| async {
            called.store(true, Ordering::Relaxed);
            Err(CorrectionCommandOperationError::AuthorityUnavailable)
        },
    )
    .await;
    assert!(!called.load(Ordering::Relaxed));
    assert_eq!(rejected.exit_code(), 2);
    assert_eq!(
        rejected.stderr(),
        Some("{\"error\":{\"code\":\"INVALID_ARGUMENT\",\"message\":\"evidence ordinal must be between 0 and 255\"}}")
    );
}

#[test]
fn raw_database_urls_non_v7_ids_and_missing_environment_fail_closed() {
    let raw_url = vec![
        "--database-url".to_owned(),
        "postgresql://user:secret@example.invalid/engram".to_owned(),
    ];
    let error = parse_correct_memory(&raw_url, |_| None)
        .expect_err("raw database URL options must never be accepted");
    assert_eq!(error.code(), "INVALID_ARGUMENT");

    let mut invalid_id = valid_arguments();
    invalid_id[3] = "550e8400-e29b-41d4-a716-446655440000".to_owned();
    let error = parse_correct_memory(&invalid_id, database_environment)
        .expect_err("UUIDv4 actors must fail");
    assert_eq!(error.code(), "INVALID_ARGUMENT");

    let error = parse_correct_memory(&valid_arguments(), |_| None)
        .expect_err("missing named database URL must fail");
    assert_eq!(error.code(), "CORRECTION_DATABASE_URL_UNAVAILABLE");
    assert_eq!(error.exit_code(), 1);
    assert!(!error.message().contains("secret"));
}

#[test]
fn control_bearing_event_paths_are_rejected_but_cross_domain_uuid_bytes_are_allowed() {
    let mut arguments = valid_arguments();
    arguments[1] = "signed-event\n.pb".to_owned();
    let error = parse_correct_memory(&arguments, database_environment)
        .expect_err("control-bearing paths must fail");
    assert_eq!(error.code(), "INVALID_ARGUMENT");

    arguments = valid_arguments();
    arguments[7] = NEW_CLAIM_ID.to_owned();
    parse_correct_memory(&arguments, database_environment)
        .expect("Claim and Edge identities occupy typed domains");
}

#[tokio::test]
async fn new_claim_identity_cannot_reuse_the_event_target_claim() {
    let mut arguments = valid_arguments();
    arguments[5] = TARGET_CLAIM_ID.to_owned();
    let called = AtomicBool::new(false);

    let result = run_correct_memory(
        &arguments,
        CorrectionOutputMode::Json,
        database_environment,
        |_, _| async {
            called.store(true, Ordering::Relaxed);
            Err(CorrectionCommandOperationError::AuthorityUnavailable)
        },
    )
    .await;

    assert!(!called.load(Ordering::Relaxed));
    assert_eq!(result.exit_code(), 1);
    assert!(result
        .stderr()
        .expect("same-domain Claim collision error")
        .contains("CORRECTION_INVALID_REQUEST"));
}

#[test]
fn receipt_allows_equal_uuid_bytes_across_typed_domains_only() {
    CorrectionReceipt::projected(
        uuid(CORRECTION_EVENT_ID),
        uuid(CORRECTION_EVENT_ID),
        uuid(TARGET_CLAIM_ID),
        uuid(CORRECTION_EVENT_ID),
    )
    .expect("Event, Claim, and Edge identities occupy typed domains");

    assert_eq!(
        CorrectionReceipt::projected(
            uuid(CORRECTION_EVENT_ID),
            uuid(TARGET_CLAIM_ID),
            uuid(TARGET_CLAIM_ID),
            uuid(CORRECTS_EDGE_ID),
        ),
        Err(CorrectionCommandOperationError::InvalidResult)
    );
}

#[tokio::test]
async fn runner_failures_and_mismatched_retry_receipts_are_stable_and_redacted() {
    let unauthorized = run_correct_memory(
        &valid_arguments(),
        CorrectionOutputMode::Json,
        database_environment,
        |_, _| async { Err(CorrectionCommandOperationError::Unauthorized) },
    )
    .await;
    assert_eq!(unauthorized.exit_code(), 1);
    assert!(unauthorized.stdout().is_none());
    assert_eq!(
        unauthorized.stderr(),
        Some("{\"error\":{\"code\":\"CORRECTION_UNAUTHORIZED\",\"message\":\"correction is not authorized\"}}")
    );
    assert!(!unauthorized
        .stderr()
        .expect("error output")
        .contains("secret"));

    let mismatch = run_correct_memory(
        &valid_arguments(),
        CorrectionOutputMode::Json,
        database_environment,
        |_, _| async {
            CorrectionReceipt::projected(
                uuid(CORRECTION_EVENT_ID),
                uuid("01890f47-e7c1-7cc6-8000-00000000000a"),
                uuid(TARGET_CLAIM_ID),
                uuid(CORRECTS_EDGE_ID),
            )
        },
    )
    .await;
    assert_eq!(mismatch.exit_code(), 1);
    assert!(mismatch
        .stderr()
        .expect("mismatched receipt error")
        .contains("CORRECTION_RESULT_INVALID"));
}

#[tokio::test]
async fn runner_receipt_cannot_substitute_a_different_event_or_target() {
    let substituted = run_correct_memory(
        &valid_arguments(),
        CorrectionOutputMode::Json,
        database_environment,
        |request, _| async move {
            CorrectionReceipt::projected(
                uuid("01890f47-e7c1-7cc6-8000-000000000010"),
                request.new_claim_id(),
                uuid("01890f47-e7c1-7cc6-8000-000000000011"),
                request.corrects_edge_id(),
            )
        },
    )
    .await;

    assert_eq!(substituted.exit_code(), 1);
    assert_eq!(
        substituted.stderr(),
        Some("{\"error\":{\"code\":\"CORRECTION_RESULT_INVALID\",\"message\":\"correction result is invalid\"}}")
    );
}

#[tokio::test]
async fn accepted_history_can_report_pending_projection_without_claiming_projected() {
    let result = run_correct_memory(
        &valid_arguments(),
        CorrectionOutputMode::Human,
        database_environment,
        |request, _| async move {
            CorrectionReceipt::accepted_pending_projection(
                uuid(CORRECTION_EVENT_ID),
                request.new_claim_id(),
                uuid(TARGET_CLAIM_ID),
                request.corrects_edge_id(),
            )
        },
    )
    .await;

    assert_eq!(result.exit_code(), 0);
    let output = result.stdout().expect("accepted result has stdout");
    assert!(output.contains("ACCEPTED_PENDING_PROJECTION"));
    assert!(output.contains("original claim"));
    assert!(output.contains("remains preserved"));
    assert!(output.contains("REVALIDATION_NOT_PROVEN"));
    assert!(!output.contains(" PROJECTED:"));
}

#[test]
fn binary_refuses_correction_without_an_installed_authority_grant() {
    let output = Command::new(env!("CARGO_BIN_EXE_engram"))
        .args(["correct", "memory"])
        .args(valid_arguments())
        .arg("--json")
        .env(DATABASE_ENV, DATABASE_URL)
        .env_remove("ENGRAM_CORRECTION_GRANT")
        .env_remove("ENGRAM_CORRECTION_TRUST_KEY_HEX")
        .output()
        .expect("run correction CLI");

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).expect("UTF-8 stderr"),
        "{\"error\":{\"code\":\"CORRECTION_AUTHORITY_UNAVAILABLE\",\"message\":\"correction authority is unavailable\"}}\n"
    );
}

#[test]
fn only_an_exact_independently_signed_grant_reaches_storage() {
    check_signed_grant(None);
}

#[test]
#[ignore = "disposable PostgreSQL via crates/engram-cli/tests/live_authority.py"]
fn signed_grant_is_checked_before_discovering_a_live_target() {
    check_signed_grant(Some(
        &std::env::var("ENGRAM_CLI_AUTHORITY_TEST_DSN").unwrap(),
    ));
}

fn check_signed_grant(live_dsn: Option<&str>) {
    use ed25519_dalek::Signer as _;
    use serde_json::{json, Value};

    let wire = correction_event_wire(ACTOR_ID);
    let event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let event_path = write_input("bound-authority-event", &wire);
    let anchor = SigningKey::from_bytes(&[0x73; 32]);
    let mut policy: Value = serde_json::from_slice(include_bytes!(
        "../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    let src = &mut policy["sources"][0];
    src["tenant_id"] = json!(hex::encode(event.tenant_id));
    src["site_id"] = json!(hex::encode(event.site_id));
    src["source_actor_id"] = json!(hex::encode(event.source_actor_id));
    src["robot_id"] = json!(hex::encode(event.robot_id));
    src["allowed_event_types"] = json!([CORRECTION_EVENT_TYPE]);
    src["keys"][0]["public_key"] = json!(hex::encode(
        SigningKey::from_bytes(&[0x42; 32])
            .verifying_key()
            .to_bytes()
    ));
    let grant = json!({
        "authority_id": ACTOR_ID, "epoch": 1, "expires_at_unix_seconds": chrono::Utc::now().timestamp()+600,
        "event_content_hash": hex::encode(event.content_hash), "new_claim_id": NEW_CLAIM_ID,
        "corrects_edge_id": CORRECTS_EDGE_ID, "source_policy": policy.to_string()
    }).to_string();
    let message = [
        b"engram.local-correction-grant/v1\0".as_slice(),
        grant.as_bytes(),
    ]
    .concat();
    let grant_path = write_input(
        "authority-grant",
        &serde_json::to_vec(&json!({
            "grant_json": grant, "signature_hex": hex::encode(anchor.sign(&message).to_bytes())
        }))
        .unwrap(),
    );
    let missing_socket = format!("host={} dbname=engram user=fixture", event_path.display());
    let invoke = |key: &SigningKey| {
        let out = Command::new(env!("CARGO_BIN_EXE_engram"))
            .args(["correct", "memory"])
            .args(arguments_with_event_file(&event_path))
            .arg("--json")
            .env(DATABASE_ENV, live_dsn.unwrap_or(&missing_socket))
            .env("ENGRAM_CORRECTION_GRANT", &grant_path)
            .env(
                "ENGRAM_CORRECTION_TRUST_KEY_HEX",
                hex::encode(key.verifying_key().to_bytes()),
            )
            .output()
            .unwrap();
        serde_json::from_slice::<Value>(&out.stderr).unwrap()["error"]["code"].clone()
    };
    assert_eq!(
        invoke(&SigningKey::from_bytes(&[0x74; 32])),
        "CORRECTION_UNAUTHORIZED"
    );
    if let Some(dsn) = live_dsn {
        // This fixture deliberately has no claims or policy tables. A revoked
        // signed grant must be rejected before either can be read or written.
        let install = format!("INSERT INTO engram_local_authority.authority VALUES ('{TENANT_ID}','{SITE_ID}','{ACTOR_ID}',decode('{}','hex'),2,true);
            INSERT INTO engram_local_authority.correction_scope VALUES ('{TENANT_ID}','{SITE_ID}','{ACTOR_ID}','{ACTOR_ID}','memory-correction','{SUBJECT_ENTITY_ID}','owned_by');",
            hex::encode(anchor.verifying_key().to_bytes()));
        let sql = |query: &str| {
            assert!(Command::new("psql")
                .args(["-Xq", "-v", "ON_ERROR_STOP=1", "-d", dsn, "-c", query])
                .status()
                .unwrap()
                .success());
        };
        sql(&install);
        assert_eq!(invoke(&anchor), "CORRECTION_UNAUTHORIZED");
        sql(&format!(
            "UPDATE engram_local_authority.authority SET epoch=1 WHERE authority_id='{ACTOR_ID}'"
        ));
        assert_eq!(invoke(&anchor), "CORRECTION_DATABASE_FAILED");
        sql(&format!(
            "DELETE FROM engram_local_authority.correction_scope WHERE authority_id='{ACTOR_ID}'"
        ));
        assert_eq!(invoke(&anchor), "CORRECTION_UNAUTHORIZED");
    } else {
        assert_eq!(invoke(&anchor), "CORRECTION_DATABASE_FAILED");
    }
    std::fs::remove_file(grant_path).unwrap();
    std::fs::remove_file(event_path).unwrap();
}

#[test]
fn correction_help_names_only_the_signed_event_and_retry_identity_surface() {
    let help = correct_memory_help();
    assert!(help.starts_with("Usage: engram correct memory"));
    assert!(help.contains("--event-file"));
    assert!(help.contains("--database-url-env"));
    assert!(!help.contains("--correction-event-id"));
    assert!(!help.contains("--rationale"));
    assert!(!help.contains("--database-url <"));
}

fn correction_event_wire(actor_id: &str) -> Vec<u8> {
    let mut payload = CorrectMemoryRequest {
        context: Some(RequestContext {
            request_id: uuid("01890f47-e7c1-7cc6-8000-00000000000e")
                .into_bytes()
                .to_vec(),
            principal_id: uuid(actor_id).into_bytes().to_vec(),
            tenant_id: uuid(TENANT_ID).into_bytes().to_vec(),
            site_id: uuid(SITE_ID).into_bytes().to_vec(),
            purpose: "memory-correction".to_owned(),
            ..RequestContext::default()
        }),
        target_claim_ids: vec![uuid(TARGET_CLAIM_ID).into_bytes().to_vec()],
        target_belief_ids: vec![],
        correction: Some(CorrectionAssertion {
            subject_entity_id: uuid(SUBJECT_ENTITY_ID).into_bytes().to_vec(),
            predicate: "owned_by".to_owned(),
            corrected_value: Some(ScalarValue {
                value: Some(scalar_value::Value::EntityId(
                    uuid(CORRECTED_OWNER_ID).into_bytes().to_vec(),
                )),
            }),
        }),
        scope: Some(Scope {
            tenant_id: uuid(TENANT_ID).into_bytes().to_vec(),
            site_id: uuid(SITE_ID).into_bytes().to_vec(),
            purpose: "memory-correction".to_owned(),
            privacy_class: engram_core::proto::PrivacyClass::RestrictedOperational as i32,
            ..Scope::default()
        }),
        valid_time: Some(TimeInterval {
            start: Some(Timestamp {
                seconds: 1_700_000_000,
                nanos: 123,
            }),
            end: None,
        }),
        evidence_refs: vec![],
        reason: "corrected after direct inspection".to_owned(),
    };
    let mut envelope = EventEnvelope::decode(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/golden_event.pb"
        ))
        .as_slice(),
    )
    .expect("golden EventEnvelope");
    payload
        .context
        .as_mut()
        .unwrap()
        .trace_id
        .clone_from(&envelope.trace_id);
    payload.context.as_mut().unwrap().span_id = vec![0x22; 8];
    envelope.event_id = uuid(CORRECTION_EVENT_ID).into_bytes().to_vec();
    envelope.tenant_id = uuid(TENANT_ID).into_bytes().to_vec();
    envelope.site_id = uuid(SITE_ID).into_bytes().to_vec();
    envelope.source_actor_id = uuid(actor_id).into_bytes().to_vec();
    CORRECTION_EVENT_TYPE.clone_into(&mut envelope.event_type);
    CORRECTION_SCHEMA_VERSION.clone_into(&mut envelope.schema_version);
    envelope.payload = Some(Any {
        type_url: CORRECTION_TYPE_URL.to_owned(),
        value: payload.encode_to_vec(),
    });
    envelope.evidence_refs.clear();
    envelope.content_hash.clear();
    envelope.signature = None;
    let registrations = [correction_schema_registration()];
    let unsigned = decode_and_validate(&envelope.encode_to_vec(), &registrations)
        .expect("schema-valid correction Event");
    let signing_key = SigningKey::from_bytes(&[0x42; 32]);
    let validity =
        KeyValidity::new(1_600_000_000, 0, 2_000_000_000, 0).expect("fixture key validity");
    sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity))
        .expect("signed correction Event")
        .wire()
        .to_vec()
}

fn write_input(label: &str, bytes: &[u8]) -> std::path::PathBuf {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "engram-correction-cli-{label}-{}-{id}.pb",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("write correction test input");
    path
}
