//! Real local binary receiving composition; synthetic inputs, actual owners/HTTP.

use std::io::{BufRead, BufReader, Read};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use engram_core::proto::{EvidenceReference, HomewalkImportPhase, HomewalkImportReceipt};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{fixture, setup};

const RECEIVING_FILE: &str = "ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_FILE";
const RECEIVING_SHA: &str = "ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_SHA256";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_process_preserves_review_pending_across_restart() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let mut process = Process::start(configuration.command());
    let wire = prepared.request.encode_to_vec();
    let secret = prepared.grants[2].secret().expose_header();
    let first = process.post(&secret, &wire).await;
    assert_eq!(first.0, StatusCode::OK);
    let receipt = HomewalkImportReceipt::decode(first.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.verified_evidence_ids.len(), 11);
    assert!(receipt.entity_mappings.is_empty());
    assert!(receipt.claim_ids.is_empty());
    assert!(receipt.projection_receipt_ids.is_empty());
    let output = process.stop();
    configuration.assert_redacted(&output);
    let mut restarted = Process::start(configuration.command());
    let repeated = restarted.post(&secret, &wire).await;
    assert_eq!(repeated.0, StatusCode::OK);
    assert_eq!(repeated.1, first.1);
    configuration.assert_redacted(&restarted.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_process_opens_actual_mcap_and_preserves_selector() {
    let all = fixture::fixture();
    let prepared = fixture::prepare_with_member_reference(
        &all,
        Some(EvidenceReference {
            channel_or_topic: "/camera/front/raw".into(),
            ..Default::default()
        }),
    )
    .await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let manifest = configuration.mcap_manifest(&prepared);
    let mut command = configuration.command();
    command
        .env("ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST", manifest)
        .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &configuration.root)
        .env(
            "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
            "startup-browser-explicit-synthetic-capability",
        );
    let mut process = Process::start(command);
    let first = process
        .post(
            &prepared.grants[2].secret().expose_header(),
            &prepared.request.encode_to_vec(),
        )
        .await;
    assert_eq!(first.0, StatusCode::OK);
    let receipt = HomewalkImportReceipt::decode(first.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.verified_evidence_ids.len(), 11);
    assert!(
        receipt.entity_mappings.is_empty()
            && receipt.claim_ids.is_empty()
            && receipt.projection_receipt_ids.is_empty()
    );
    configuration.assert_redacted(&process.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_default_process_keeps_native_owner_uninstalled() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let mut command = configuration.command();
    command.env_remove(RECEIVING_FILE).env_remove(RECEIVING_SHA);
    let mut process = Process::start(command);
    let result = process
        .post(
            &prepared.grants[2].secret().expose_header(),
            &prepared.request.encode_to_vec(),
        )
        .await;
    assert_eq!(result.0, StatusCode::OK);
    let receipt = HomewalkImportReceipt::decode(result.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    configuration.assert_redacted(&process.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_rejects_ambiguous_receiver_endpoint() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let mut configuration = StartupFiles::new(&all, &prepared).await;
    let receiver = configuration
        .receiver_database
        .replace("@127.0.0.1:", "@localhost:");
    let mut body = configuration.receiving();
    body["native_import"]["receiver_connection"] = pin(
        &configuration.root,
        "ambiguous.private",
        receiver.as_bytes(),
    );
    configuration.set_receiving(&body);
    configuration.assert_rejected(configuration.command());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_rejects_changed_closed_or_unbounded_configuration() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let mut configuration = StartupFiles::new(&all, &prepared).await;
    let original = configuration.receiving();
    for path in [
        "/unknown",
        "/native_import/unknown",
        "/native_import/limits/unknown",
    ] {
        let mut body = original.clone();
        let (parent, _) = path.rsplit_once('/').unwrap();
        body.pointer_mut(parent).unwrap()["unknown"] = true.into();
        configuration.set_receiving(&body);
        configuration.assert_rejected(configuration.command());
    }
    for path in [
        "/native_import/limits/max_input_bytes",
        "/native_import/limits/archive/max_members",
        "/native_import/limits/tree/max_json_depth",
        "/native_import/installation/maximum_artifact_bytes",
    ] {
        for value in [0, u64::MAX] {
            let mut body = original.clone();
            *body.pointer_mut(path).unwrap() = value.into();
            configuration.set_receiving(&body);
            configuration.assert_rejected(configuration.command());
        }
    }
    for field in [
        "document_manifest",
        "world_profile",
        "consent_authority",
        "receiver_connection",
    ] {
        let mut body = original.clone();
        body["native_import"][field]["sha256"] = "00".repeat(32).into();
        configuration.set_receiving(&body);
        configuration.assert_rejected(configuration.command());
    }
    configuration.set_receiving(&original);
    let mut partial = configuration.command();
    partial.env_remove(RECEIVING_SHA);
    configuration.assert_rejected(partial);
    let mut changed = configuration.command();
    changed.env(RECEIVING_SHA, "00".repeat(32));
    configuration.assert_rejected(changed);
    let raw = serde_json::to_string(&original).unwrap();
    let duplicate = raw.replacen('{', "{\"human_teaching_assertions\":true,", 1);
    configuration.receiving_pin = pin(&configuration.root, "duplicate.json", duplicate.as_bytes());
    configuration.assert_rejected(configuration.command());
    configuration.receiving_pin = pin(
        &configuration.root,
        "oversized.json",
        &vec![b' '; 1_048_577],
    );
    configuration.assert_rejected(configuration.command());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_rejects_nonregular_or_readable_private_files() {
    use std::os::unix::fs::{symlink, PermissionsExt as _};
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let path = PathBuf::from(configuration.receiving_pin["path"].as_str().unwrap());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    configuration.assert_rejected(configuration.command());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = configuration.root.join("receiving-link.json");
    symlink(&path, &link).unwrap();
    let mut command = configuration.command();
    command.env(RECEIVING_FILE, link);
    configuration.assert_rejected(command);
    let mut command = configuration.command();
    command.env(RECEIVING_FILE, &configuration.root);
    configuration.assert_rejected(command);
    let fifo = configuration.root.join("receiving-fifo");
    assert!(Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    let mut command = configuration.command();
    command.env(RECEIVING_FILE, fifo);
    configuration.assert_rejected(command);
    let body = configuration.receiving();
    let receiver = body["native_import"]["receiver_connection"]["path"]
        .as_str()
        .unwrap();
    std::fs::set_permissions(receiver, std::fs::Permissions::from_mode(0o640)).unwrap();
    configuration.assert_rejected(configuration.command());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_rejects_broad_or_shared_database_credentials() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let receiver: tokio_postgres::Config = configuration.receiver_database.parse().unwrap();
    let login = receiver.get_user().unwrap();
    for (flag, undo) in [
        ("SUPERUSER", "NOSUPERUSER"),
        ("CREATEDB", "NOCREATEDB"),
        ("CREATEROLE", "NOCREATEROLE"),
        ("REPLICATION", "NOREPLICATION"),
        ("BYPASSRLS", "NOBYPASSRLS"),
    ] {
        admin
            .batch_execute(&format!("ALTER ROLE {login} {flag}"))
            .await
            .unwrap();
        configuration.assert_rejected(configuration.command());
        admin
            .batch_execute(&format!("ALTER ROLE {login} {undo}"))
            .await
            .unwrap();
    }
    for role in ["engram_app", "engram_owner", "pg_read_all_data"] {
        admin
            .batch_execute(&format!("GRANT {role} TO {login}"))
            .await
            .unwrap();
        configuration.assert_rejected(configuration.command());
        admin
            .batch_execute(&format!("REVOKE {role} FROM {login}"))
            .await
            .unwrap();
    }
    for database in [
        &configuration.receiver_database,
        &std::env::var("ENGRAM_CURRENT_CONSENT_ADMIN_URL").unwrap(),
    ] {
        let mut command = configuration.command();
        command.env("ENGRAM_HUB_LOCAL_DATABASE_URL", database);
        configuration.assert_rejected(command);
    }
    // Installed policy is append-once: rehashing a different valid JSON encoding
    // is not permission for startup to replace it.
    let policy_path = configuration.policy_pin["path"].as_str().unwrap();
    let mut policy = std::fs::read(policy_path).unwrap();
    policy.push(b'\n');
    let changed = pin(&configuration.root, "changed-policy.json", &policy);
    let mut command = configuration.command();
    command
        .env(
            "ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE",
            changed["path"].as_str().unwrap(),
        )
        .env(
            "ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256",
            changed["sha256"].as_str().unwrap(),
        );
    configuration.assert_rejected(command);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_human_route_requires_separate_explicit_opt_in() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let mut configuration = StartupFiles::new(&all, &prepared).await;
    let path = "/v1/homewalk/human-teaching-assertions";
    let mut process = Process::start(configuration.command());
    assert_eq!(
        process.unauthenticated_post(path).await,
        StatusCode::NOT_FOUND
    );
    configuration.assert_redacted(&process.stop());
    let mut body = configuration.receiving();
    body["human_teaching_assertions"] = true.into();
    configuration.set_receiving(&body);
    let mut process = Process::start(configuration.command());
    assert_eq!(
        process.unauthenticated_post(path).await,
        StatusCode::FORBIDDEN
    );
    configuration.assert_redacted(&process.stop());
    // HUMAN-only composition does not require any native files or receiver login.
    body.as_object_mut().unwrap().remove("native_import");
    configuration.set_receiving(&body);
    let mut process = Process::start(configuration.command());
    assert_eq!(
        process.unauthenticated_post(path).await,
        StatusCode::FORBIDDEN
    );
    let result = process
        .post(
            &prepared.grants[2].secret().expose_header(),
            &prepared.request.encode_to_vec(),
        )
        .await;
    let receipt = HomewalkImportReceipt::decode(result.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    configuration.assert_redacted(&process.stop());
    body["human_teaching_assertions"] = false.into();
    configuration.set_receiving(&body);
    configuration.assert_rejected(configuration.command());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_keeps_current_consent_live_after_configuration_is_loaded() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let mut process = Process::start(configuration.command());
    let secret = prepared.grants[2].secret().expose_header();
    let wire = prepared.request.encode_to_vec();
    let result = process.post(&secret, &wire).await;
    assert_eq!(result.0, StatusCode::OK);
    let receipt = HomewalkImportReceipt::decode(result.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    let mut receiver = fixture::withdrawal_receiver(&all).await;
    receiver
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(process.post(&secret, &wire).await.0, StatusCode::FORBIDDEN);
    configuration.assert_redacted(&process.stop());
    let mut process = Process::start(configuration.command());
    assert_eq!(process.post(&secret, &wire).await.0, StatusCode::FORBIDDEN);
    configuration.assert_redacted(&process.stop());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_startup_never_installs_missing_source_policy() {
    let all = fixture::fixture();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let inventory = "SELECT (SELECT count(*) FROM engram.site_event_local_policy), (SELECT count(*) FROM engram.actors), (SELECT count(*) FROM engram.homewalk_consent_enrollments), (SELECT count(*) FROM engram.homewalk_capability_grants)";
    let before = admin.query_one(inventory, &[]).await.unwrap();
    for index in [0, 2, 3] {
        assert_eq!(before.get::<_, i64>(index), 0);
    }
    let path =
        std::env::temp_dir().join(format!("engram-startup-unprovisioned-{}", Uuid::now_v7()));
    std::fs::create_dir(&path).unwrap();
    let directory = fixture::Directory(path);
    let bytes = serde_json::to_vec(&json!({"contract_version":"engram.local-homewalk-receiving/v1", "human_teaching_assertions":true})).unwrap();
    let file = pin(&directory.0, "receiving.json", &bytes);
    let policy = engram_core::source_admission::SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&setup::source_policy(
            all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
            &all["consent"],
        ))
        .unwrap()
        .into_boxed_slice(),
    )
    .unwrap();
    let result = engram_hub::homewalk::startup::LocalReceivingStartup::from_pinned_file(
        Path::new(file["path"].as_str().unwrap()),
        Sha256::digest(bytes).into(),
        &fixture::context(&all),
        &policy,
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
    )
    .await;
    assert!(result.is_err());
    let row = admin.query_one(inventory, &[]).await.unwrap();
    for index in 0..4 {
        assert_eq!(row.get::<_, i64>(index), before.get::<_, i64>(index));
    }
}

struct StartupFiles {
    app_database: String,
    profile: Value,
    profile_pin: Value,
    policy_pin: Value,
    receiving_pin: Value,
    receiver_database: String,
    root: PathBuf,
}

impl StartupFiles {
    fn receiving(&self) -> Value {
        serde_json::from_slice(
            &std::fs::read(self.receiving_pin["path"].as_str().unwrap()).unwrap(),
        )
        .unwrap()
    }

    fn set_receiving(&mut self, body: &Value) {
        self.receiving_pin = pin(
            &self.root,
            "receiving.json",
            &serde_json::to_vec(body).unwrap(),
        );
    }

    fn assert_rejected(&self, mut command: Command) {
        let mut child = command.spawn().unwrap();
        let mut status = None;
        for _ in 0..1000 {
            status = child.try_wait().unwrap();
            if status.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if status.is_none() {
            let _ = child.kill();
        }
        let output = child.wait_with_output().unwrap();
        let diagnostics = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        self.assert_redacted(&diagnostics);
        assert!(
            !diagnostics.contains("http=http://"),
            "unsafe startup must never open listeners"
        );
        assert!(
            status.is_some_and(|exit| !exit.success()),
            "startup must reject within its deadline"
        );
    }

    async fn new(all: &Value, prepared: &fixture::Prepared) -> Self {
        let root = &prepared.directory.0;
        let raw_profile = all["source_profile_utf8"].as_str().unwrap().as_bytes();
        let profile: Value = serde_json::from_slice(raw_profile).unwrap();
        let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
        let policy: Vec<u8> = admin
            .query_one(
                "SELECT exact_policy FROM engram.site_event_local_policy",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let receiver_database = receiver_only_login(&admin).await;
        let receiver_pin = pin(root, "receiver.private", receiver_database.as_bytes());
        let document_manifest: Value = serde_json::from_slice(&prepared.document_manifest).unwrap();
        let access = document_manifest["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                json!({
                    "evidence_id": entry["evidence_id"],
                    "root_id": document_manifest["root_id"],
                    "relative_path": entry["relative_path"],
                    "privacy_class": "SENSITIVE_PERSONAL"
                })
            })
            .collect::<Vec<_>>();
        let native = json!({
            "document_manifest": pin(root, "documents.json", &prepared.document_manifest),
            "document_root": root,
            "evidence_access": access,
            "world_profile": pin(root, "world.json", fixture::profile().exact_bytes()),
            "installation": installation_files(root, all),
            "consent_authority": pin(root, "authority.json", all["authority_profile_utf8"].as_str().unwrap().as_bytes()),
            "receiver_connection": receiver_pin,
            "limits": material_limits()
        });
        let receiving = serde_json::to_vec(&json!({
            "contract_version": "engram.local-homewalk-receiving/v1",
            "human_teaching_assertions": false,
            "native_import": native
        }))
        .unwrap();
        Self {
            app_database: std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            profile,
            profile_pin: pin(root, "source.json", raw_profile),
            policy_pin: pin(root, "policy.json", &policy),
            receiving_pin: pin(root, "receiving.json", &receiving),
            receiver_database,
            root: root.clone(),
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_engram-hub-local"));
        command
            .env_clear()
            .env("ENGRAM_HUB_LOCAL_DATABASE_URL", &self.app_database)
            .env("ENGRAM_HUB_LOCAL_GRPC_BIND", "127.0.0.1:0")
            .env("ENGRAM_HUB_LOCAL_HTTP_BIND", "127.0.0.1:0")
            .env(
                "ENGRAM_HUB_LOCAL_TENANT_ID",
                self.profile["tenant_id"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_SITE_ID",
                self.profile["site_id"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_PRINCIPAL_ID",
                self.profile["operator_actor_id"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_PURPOSE",
                self.profile["purpose"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_ROBOT_ID",
                "01989abc-0000-7000-8000-000000000005",
            )
            .env(
                "ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID",
                "01989abc-0000-7000-8000-000000000006",
            )
            .env(
                "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_FILE",
                self.profile_pin["path"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256",
                self.profile_pin["sha256"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE",
                self.policy_pin["path"].as_str().unwrap(),
            )
            .env(
                "ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256",
                self.policy_pin["sha256"].as_str().unwrap(),
            )
            .env(RECEIVING_FILE, self.receiving_pin["path"].as_str().unwrap())
            .env(
                RECEIVING_SHA,
                self.receiving_pin["sha256"].as_str().unwrap(),
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn assert_redacted(&self, output: &str) {
        assert!(!output.contains(&self.app_database));
        assert!(!output.contains(&self.receiver_database));
        assert!(!output.contains(self.root.to_str().unwrap()));
    }

    fn mcap_manifest(&self, prepared: &fixture::Prepared) -> PathBuf {
        let source = &prepared
            .request
            .import_request
            .as_ref()
            .unwrap()
            .source_evidence[0];
        let bytes = std::fs::read(self.root.join("document-10.bin")).unwrap();
        let manifest = serde_json::to_vec(&json!({
            "profile": "engram.local-evidence-catalog/v0", "rootId": "native-import-fixture",
            "tenantId": self.profile["tenant_id"], "siteId": self.profile["site_id"],
            "principalId": self.profile["operator_actor_id"], "purpose": self.profile["purpose"],
            "entries": [{"evidenceId": Uuid::from_slice(&source.event_id).unwrap().to_string(),
                "relativePath": "document-10.bin", "contentSha256": format!("{:x}", Sha256::digest(bytes)),
                "privacyClass": "SENSITIVE_PERSONAL"}]
        })).unwrap();
        PathBuf::from(
            pin(&self.root, "mcap-catalog.json", &manifest)["path"]
                .as_str()
                .unwrap(),
        )
    }
}

fn pin(root: &Path, name: &str, bytes: &[u8]) -> Value {
    let path = root.join(name);
    std::fs::write(&path, bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    json!({ "path": path, "sha256": format!("{:x}", Sha256::digest(bytes)) })
}

fn installation_files(root: &Path, all: &Value) -> Value {
    let installation = &all["installation"];
    let descriptor_bytes = installation["descriptor_utf8"].as_str().unwrap().as_bytes();
    let descriptor: Value = serde_json::from_slice(descriptor_bytes).unwrap();
    let artifact = |name: &str, bytes: &[u8], reference: &Value| {
        let mut entry = pin(root, name, bytes);
        entry["name"] = reference["name"].clone();
        entry["version"] = reference["version"].clone();
        entry
    };
    json!({
        "descriptor": artifact("installation.json", descriptor_bytes, &installation["descriptor_reference"]),
        "verifier": artifact("verifier.bin", &setup::unhex(installation["verifier_hex"].as_str().unwrap()), &descriptor["verifier_artifact"]),
        "export_policy": artifact("export.bin", &setup::unhex(installation["export_policy_hex"].as_str().unwrap()), &descriptor["export_policy"]),
        "hmac_secret": null,
        "maximum_artifact_bytes": 1_048_576
    })
}

fn material_limits() -> Value {
    let limits = fixture::limits();
    json!({
        "max_input_bytes": limits.max_input_bytes,
        "max_document_bytes": limits.max_document_bytes,
        "max_corpus_bytes": limits.max_corpus_bytes,
        "archive": {"max_archive_bytes": limits.archive.max_archive_bytes,
            "max_decoded_bytes": limits.archive.max_decoded_bytes, "max_members": limits.archive.max_members},
        "tree": {"max_document_bytes": limits.tree.max_document_bytes, "max_json_nodes": limits.tree.max_json_nodes,
            "max_json_depth": limits.tree.max_json_depth, "max_leaves": limits.tree.max_leaves,
            "max_tree_nodes": limits.tree.max_tree_nodes, "max_parent_digests": limits.tree.max_parent_digests,
            "max_member_bytes": limits.tree.max_member_bytes, "max_selected_bytes": limits.tree.max_selected_bytes,
            "max_leaf_bytes": limits.tree.max_leaf_bytes}
    })
}

async fn receiver_only_login(admin: &tokio_postgres::Client) -> String {
    let name = format!("startup_receiver_{}", Uuid::now_v7().simple());
    let password = Uuid::now_v7().simple().to_string();
    admin.batch_execute(&format!("CREATE ROLE {name} LOGIN PASSWORD '{password}' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS; GRANT engram_consent_receiver TO {name}")).await.unwrap();
    let source: tokio_postgres::Config = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL")
        .unwrap()
        .parse()
        .unwrap();
    format!(
        "postgresql://{name}:{password}@127.0.0.1:{}/{}",
        source.get_ports()[0],
        source.get_dbname().unwrap()
    )
}

struct Process {
    child: Child,
    address: SocketAddr,
    stdout: Option<thread::JoinHandle<String>>,
}

impl Process {
    async fn unauthenticated_post(&self, path: &str) -> StatusCode {
        let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let request = Request::post(format!("http://{}{path}", self.address))
            .body(Body::empty())
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), client.request(request))
            .await
            .unwrap()
            .unwrap()
            .status()
    }

    fn start(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        let output = child.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        let stdout = thread::spawn(move || {
            let mut captured = String::new();
            for line in BufReader::new(output).lines() {
                let line = line.unwrap();
                captured.push_str(&line);
                captured.push('\n');
                let _ = sender.send(line);
            }
            captured
        });
        let mut process = Self {
            child,
            address: "127.0.0.1:0".parse().unwrap(),
            stdout: Some(stdout),
        };
        for _ in 0..500 {
            if let Ok(line) = receiver.recv_timeout(Duration::from_millis(20)) {
                if let Some(address) = line.strip_prefix("http=http://") {
                    process.address = address.parse().unwrap();
                    return process;
                }
            }
            if process.child.try_wait().unwrap().is_some() {
                break;
            }
        }
        let diagnostics = process.stop();
        panic!("local process failed before readiness: {diagnostics}");
    }

    async fn post(&self, secret: &str, wire: &[u8]) -> (StatusCode, Vec<u8>) {
        let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let request = Request::post(format!("http://{}/v2/homewalk/imports", self.address))
            .header("x-engram-import-capability", secret)
            .header("x-engram-homewalk-contract", "engram.homewalk-import/v2")
            .header("idempotency-key", "native-startup-process-tracer")
            .header("content-type", "application/x-protobuf")
            .body(Body::from(wire.to_vec()))
            .unwrap();
        tokio::time::timeout(Duration::from_secs(30), async {
            let response = client.request(request).await.unwrap();
            let status = response.status();
            let bytes = to_bytes(Body::new(response.into_body()), 1_048_576)
                .await
                .unwrap()
                .to_vec();
            (status, bytes)
        })
        .await
        .unwrap()
    }

    fn stop(&mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let mut output = self
            .stdout
            .take()
            .map(|thread| thread.join().unwrap())
            .unwrap_or_default();
        if let Some(mut stderr) = self.child.stderr.take() {
            stderr.read_to_string(&mut output).unwrap();
        }
        output
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.stop();
    }
}
