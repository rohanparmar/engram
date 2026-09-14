//! Configured receiver process creates reviewed identities and canonical HUMAN Claims.
use super::super::native_mapping;
use super::*;
use native_mapping::human_teaching_claims::{admit_assertion, create_place, teaching_fixture};

const WRITER_FILE: &str = "ENGRAM_HUB_LOCAL_NATIVE_IDENTITY_WRITER_FILE";
const WRITER_SHA: &str = "ENGRAM_HUB_LOCAL_NATIVE_IDENTITY_WRITER_SHA256";

#[path = "memory/identity_correction.rs"]
mod identity_correction;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn configured_native_receiver_creates_mapping_and_human_teaching_after_restart() {
    let all = teaching_fixture();
    let run = native_mapping::prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let configuration =
        StartupFiles::from_material(&all, &run.directory.0, &run.document_manifest).await;
    let writer = writer(&all, &configuration.root);
    let catalog = catalog(&configuration, &run.request);
    let command = || {
        let mut command = configuration.command();
        command
            .env(WRITER_FILE, writer["path"].as_str().unwrap())
            .env(WRITER_SHA, writer["sha256"].as_str().unwrap())
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST",
                catalog["path"].as_str().unwrap(),
            )
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &configuration.root)
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
                "explicit-synthetic-native-writer-catalog-capability",
            );
        command
    };
    // The configured receiver and mapping stages each permit fifteen seconds.
    // Exercise actual process readiness beyond the former ten-second test wait.
    let initial = command();
    let mut delayed = Command::new("/bin/sh");
    delayed
        .args(["-c", "sleep 11; exec \"$@\"", "engram-startup-delay"])
        .arg(initial.get_program())
        .args(initial.get_args())
        .env_clear()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in initial.get_envs() {
        if let Some(value) = value {
            delayed.env(key, value);
        }
    }
    let mut process = Process::start(delayed);
    let secret = run.grants[2].secret().expose_header();
    let imported = process.post(&secret, &run.request.encode_to_vec()).await;
    assert_eq!(imported.0, StatusCode::OK);
    let receipt = HomewalkImportReceipt::decode(imported.1.as_slice()).unwrap();
    assert_eq!(
        receipt.entity_mappings.len(),
        1,
        "configured receiver must perform canonical reviewed mapping"
    );
    assert!(receipt.claim_ids.is_empty());
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let first = append(&process, &secret, import, assertion).await;
    assert_eq!(first.0, StatusCode::OK);
    let teaching: Value = serde_json::from_slice(&first.1).unwrap();
    assert_eq!(teaching["proposer_type"], "HUMAN");
    assert_eq!(teaching["claim_status"], "PROPOSED");
    configuration.assert_redacted(&process.stop());
    let mut restarted = Process::start(command());
    assert_eq!(
        restarted.post(&secret, &run.request.encode_to_vec()).await,
        imported
    );
    assert_eq!(append(&restarted, &secret, import, assertion).await, first);
    configuration.assert_redacted(&restarted.stop());
}

async fn append(
    process: &Process,
    secret: &str,
    import: Uuid,
    assertion: Uuid,
) -> (StatusCode, Vec<u8>) {
    let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let request = Request::post(format!(
        "http://{}/v1/homewalk/imports/{import}/human-teachings/{assertion}",
        process.address
    ))
    .header("x-engram-import-capability", secret)
    .header(
        "x-engram-homewalk-contract",
        "engram.native-human-normal-location-claim/v1",
    )
    .body(Body::empty())
    .unwrap();
    tokio::time::timeout(Duration::from_secs(35), async {
        let response = client.request(request).await.unwrap();
        let status = response.status();
        (
            status,
            to_bytes(Body::new(response.into_body()), 4096)
                .await
                .unwrap()
                .to_vec(),
        )
    })
    .await
    .unwrap()
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit writer configuration against disposable PostgreSQL"]
async fn configured_native_writer_rejects_unpinned_keys_scope_and_implicit_dependencies() {
    use std::os::unix::fs::PermissionsExt as _;
    let all = teaching_fixture();
    let run = native_mapping::prepare_with(all.clone()).await;
    let configuration =
        StartupFiles::from_material(&all, &run.directory.0, &run.document_manifest).await;
    let pinned = writer(&all, &configuration.root);
    let original: Value =
        serde_json::from_slice(&std::fs::read(pinned["path"].as_str().unwrap()).unwrap()).unwrap();
    let catalog = catalog(&configuration, &run.request);
    let command = |descriptor: &Value| {
        let mut command = configuration.command();
        command
            .env(WRITER_FILE, descriptor["path"].as_str().unwrap())
            .env(WRITER_SHA, descriptor["sha256"].as_str().unwrap())
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST",
                catalog["path"].as_str().unwrap(),
            )
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &configuration.root)
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
                "explicit-synthetic-native-writer-catalog-capability",
            );
        command
    };
    for field in [
        WRITER_SHA,
        RECEIVING_FILE,
        "ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST",
    ] {
        let mut candidate = command(&pinned);
        candidate.env_remove(field);
        configuration.assert_rejected(candidate);
    }
    for (pointer, value) in [
        ("/source_profile_sha256", json!("00".repeat(32))),
        ("/signing_key/sha256", json!("00".repeat(32))),
        (
            "/identity/model_registrar_profile/sha256",
            json!("00".repeat(32)),
        ),
        ("/identity/signer_actor_id", json!("arbitrary-signer")),
        ("/identity/entity_privacy_scope", json!([])),
        ("/identity/privacy_pairs", json!([])),
    ] {
        let mut body = original.clone();
        *body.pointer_mut(pointer).unwrap() = value;
        let pin = pin(
            &configuration.root,
            "invalid-writer.json",
            &serde_json::to_vec(&body).unwrap(),
        );
        configuration.assert_rejected(command(&pin));
    }
    let raw = serde_json::to_string(&original).unwrap();
    for body in [
        raw.replacen('{', "{\"source_profile_sha256\":\"duplicate\",", 1),
        raw.replacen('{', "{\"implicit_registration\":true,", 1),
    ] {
        let pin = pin(&configuration.root, "invalid-writer.json", body.as_bytes());
        configuration.assert_rejected(command(&pin));
    }
    for path in [
        pinned["path"].as_str().unwrap(),
        original["signing_key"]["path"].as_str().unwrap(),
    ] {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
        configuration.assert_rejected(command(&pinned));
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}

fn writer(all: &Value, root: &Path) -> Value {
    let source: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let registrar = json!({
        "contract_version":"engram.local-model-registrar/v1", "admission_scope":"local-development-only",
        "tenant_id":source["tenant_id"], "site_id":source["site_id"],
        "registrar_actor_id":all["source_actors"]["bridge"], "registrar_actor_type":"SERVICE",
        "purpose":source["purpose"], "privacy_class":source["privacy_class"]
    });
    let installation: Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    let bytes = serde_json::to_vec(&json!({
        "contract_version":"engram.local-native-identity-writer/v1",
        "source_profile_sha256":installation["source_profile_sha256"],
        "identity": {
            "signer_actor_id":all["source_actors"]["bridge"],
            "valid_from_seconds":1_700_000_000,"valid_from_nanos":0,
            "valid_until_seconds":1_900_000_000,"valid_until_nanos":0,
            "model_registrar_profile":pin(root,"model-writer.json",&serde_json::to_vec(&registrar).unwrap()),
            "privacy_pairs":[{"native":"RESTRICTED","engram":"PRIVACY_CLASS_SENSITIVE_PERSONAL"}],
            "entity_privacy_scope":["native-fixture-private"],
            "merge_minimum_probability":1.0,"merge_probability_tolerance":0.0
        },
        "signing_key":pin(root,"mapping-signing.private", &fixture::key(fixture::id(&all["source_actors"]["bridge"])).to_bytes())
    })).unwrap();
    pin(root, "mapping-writer.json", &bytes)
}

fn catalog(
    configuration: &StartupFiles,
    request: &engram_core::proto::HomewalkVerifiedImportRequest,
) -> Value {
    let source = &request.import_request.as_ref().unwrap().source_evidence[0];
    let raw = std::fs::read(configuration.root.join("document-10.bin")).unwrap();
    pin(&configuration.root, "mapping-catalog.json", &serde_json::to_vec(&json!({
        "profile":"engram.local-evidence-catalog/v0", "rootId":"native-import-fixture",
        "tenantId":configuration.profile["tenant_id"], "siteId":configuration.profile["site_id"],
        "principalId":configuration.profile["operator_actor_id"], "purpose":configuration.profile["purpose"],
        "entries":[{"evidenceId":Uuid::from_slice(&source.event_id).unwrap().to_string(),
            "relativePath":"document-10.bin", "contentSha256":format!("{:x}",Sha256::digest(raw)),
            "privacyClass":"SENSITIVE_PERSONAL"}]
    })).unwrap())
}
