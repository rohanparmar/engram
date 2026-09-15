//! Real operator processes over explicitly provisioned synthetic authority.
use super::{defaults, setup};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::homewalk::consent::InstalledConsentAuthority;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{os::unix::fs::PermissionsExt as _, path::PathBuf, process::Output, time::Duration};
use tokio::process::Command;
use uuid::Uuid;

struct Files {
    directory: PathBuf,
    profile: Value,
    vectors: Value,
    authority: Value,
    database: Value,
    source: Value,
}
impl Drop for Files {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.directory).unwrap();
    }
}
impl Files {
    async fn new(profile: Value, vectors: Value, versioned: bool) -> Self {
        let wire = if versioned {
            serde_json::to_vec(&profile).unwrap()
        } else {
            defaults::PROFILE_WIRE.to_vec()
        };
        let authority = if versioned {
            match profile["contract_version"].as_str().unwrap() {
                "engram.current-consent-authority/v2" => {
                    InstalledConsentAuthority::decode_aa9(&wire)
                }
                "engram.current-consent-authority/v3" => {
                    InstalledConsentAuthority::decode_app(&wire)
                }
                "engram.current-consent-authority/v4" => {
                    InstalledConsentAuthority::decode_app_2271d48(&wire)
                }
                _ => panic!("unexpected synthetic authority"),
            }
        } else {
            InstalledConsentAuthority::decode(&wire)
        }
        .unwrap();
        let policy = setup::source_policy(&wire, &vectors);
        let installed = SourceAdmissionPolicySnapshot::compile(
            serde_json::to_vec(&policy).unwrap().into_boxed_slice(),
        )
        .unwrap();
        // Scope/policy and original source Events only; no journal enrollment.
        drop(setup::receiver_with_installed_authority(&wire, &vectors, installed, authority).await);
        let directory =
            std::env::temp_dir().join(format!("engram-consent-operator-{}", Uuid::now_v7()));
        std::fs::create_dir(&directory).unwrap();
        let mut files = Self {
            directory,
            profile,
            vectors,
            authority: Value::Null,
            database: Value::Null,
            source: Value::Null,
        };
        files.authority = files.pin(&wire);
        files.database = files.pin(
            std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL")
                .unwrap()
                .as_bytes(),
        );
        let context = json!({
            "contract_version":"engram.homewalk-source-profile/v1", "admission_scope":"local-development-only",
            "execution_mode":"SIMULATION_ONLY", "tenant_id":files.profile["tenant_id"], "site_id":files.profile["site_id"],
            "operator_actor_id":files.profile["receiver_actor_id"], "purpose":files.profile["source_purpose"],
            "producer_namespace":"synthetic-consent-operator", "privacy_class":"PRIVACY_CLASS_SENSITIVE_PERSONAL", "simulated_robot_ids":[]
        });
        files.source = files.json_pin(&json!({"contract_version":"engram.local-homewalk-source-policy/v1",
            "database":files.pin(std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap().as_bytes()),
            "source_profile":files.json_pin(&context),"source_policy":files.json_pin(&policy)}));
        files
    }
    fn pin(&self, bytes: &[u8]) -> Value {
        let path = self.directory.join(Uuid::now_v7().to_string());
        std::fs::write(&path, bytes).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        json!({"path":path,"sha256":format!("{:x}",Sha256::digest(bytes))})
    }
    fn json_pin(&self, value: &Value) -> Value {
        self.pin(&serde_json::to_vec(value).unwrap())
    }
    fn wrapper(&self, kind: &str) -> String {
        let version = match self.profile["contract_version"].as_str().unwrap() {
            "engram.current-consent-authority/v4" => 3,
            "engram.current-consent-authority/v3" => 2,
            _ => 1,
        };
        format!("engram.local-homewalk-consent-{kind}/v{version}")
    }
    fn journal(&self, operation: &str, command: &[u8], signature: &[u8]) -> Value {
        json!({"contract_version":self.wrapper("command"),"operation":operation,
            "database":self.database,"authority_contract":self.profile["contract_version"],"authority_profile":self.authority,
            "command":self.pin(command),"signature":self.pin(signature)})
    }
    fn fixture_command(&self, operation: &str, prefix: &str) -> Value {
        self.journal(
            operation,
            self.vectors[format!("{prefix}_utf8")]
                .as_str()
                .unwrap()
                .as_bytes(),
            &setup::unhex(
                self.vectors[format!("{prefix}_signature_hex")]
                    .as_str()
                    .unwrap(),
            ),
        )
    }
    fn source_command(&self, source: &Value, signer: &str, actor: &str) -> Value {
        let wire = setup::signed_source(&self.profile, &self.vectors, source, signer, actor);
        json!({"contract_version":self.wrapper("source"),"source_configuration":self.source,
            "authority_contract":self.profile["contract_version"],"authority_profile":self.authority,"event":self.pin(&wire)})
    }
    fn process(&self, operation: &str, command: &Value) -> Command {
        let pin = self.json_pin(command);
        let mut process = Command::new(env!("CARGO_BIN_EXE_engram-homewalk-operator"));
        process
            .args([
                operation,
                "--file",
                pin["path"].as_str().unwrap(),
                "--sha256",
                pin["sha256"].as_str().unwrap(),
            ])
            .env_clear()
            .kill_on_drop(true)
            .stdout(std::process::Stdio::piped());
        process
    }
    async fn run(&self, operation: &str, command: &Value) -> Output {
        run(self.process(operation, command)).await
    }
    async fn lose_output(&self, operation: &str, command: &Value) {
        let original = self.process(operation, command);
        let mut process = Command::new("/bin/sh");
        process
            .args([
                "-c",
                "trap '' XFSZ; ulimit -f 0; exec \"$@\"",
                "engram-consent-output-limit",
            ])
            .arg(original.as_std().get_program())
            .args(original.as_std().get_args())
            .env_clear()
            .kill_on_drop(true)
            .stdout(std::fs::File::create(self.directory.join("lost-receipt")).unwrap());
        let result = run(process).await;
        assert!(!result.status.success());
        let error: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert_eq!(error["error"]["code"], "OUTCOME_UNKNOWN");
        assert_eq!(error["error"]["retryable"], true);
        assert_eq!(
            std::fs::metadata(self.directory.join("lost-receipt"))
                .unwrap()
                .len(),
            0
        );
    }
    async fn committed(&self, operation: &str, command: &Value, revision: &str) -> Value {
        let first = self.run(operation, command).await;
        assert!(
            first.status.success(),
            "{}",
            String::from_utf8_lossy(&first.stderr)
        );
        let value: Value = serde_json::from_slice(&first.stdout).unwrap();
        assert_eq!(value["status"], "COMMITTED");
        assert_eq!(value["journal_revision"], revision);
        assert_eq!(
            value["authority_sha256"],
            command["authority_profile"]["sha256"]
        );
        assert_eq!(value["command_sha256"], command["command"]["sha256"]);
        // Each call is a new process/connection; exact retries reproduce the head.
        let retry = self.run(operation, command).await;
        assert!(
            retry.status.success(),
            "{}",
            String::from_utf8_lossy(&retry.stderr)
        );
        assert_eq!(retry.stdout, first.stdout);
        // Replay must still authenticate the original command before returning a head.
        let mut forged = command.clone();
        forged["signature"] = self.pin(&[0; 64]);
        let denied = self.run(operation, &forged).await;
        assert!(!denied.status.success());
        assert_eq!(
            serde_json::from_slice::<Value>(&denied.stderr).unwrap()["error"]["code"],
            "ACCESS_DENIED"
        );
        value
    }
}

async fn run(mut process: Command) -> Output {
    process.stderr(std::process::Stdio::piped());
    tokio::time::timeout(
        Duration::from_secs(35),
        process.spawn().unwrap().wait_with_output(),
    )
    .await
    .unwrap()
    .unwrap()
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_public_operator() {
    let files = Files::new(defaults::profile(), defaults::fixture(), false).await;
    let enrollment: Value =
        serde_json::from_str(files.vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let source = files.source_command(
        &enrollment["corpus"],
        "enrollment",
        files.profile["enrollment_key"]["actor_id"]
            .as_str()
            .unwrap(),
    );
    let result = files.run("consent-admit-source", &source).await;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["status"],
        "DUPLICATE"
    );
    let command = files.fixture_command("ENROLL", "enrollment");
    let mut wrong = command.clone();
    wrong["operation"] = "APPEND".into();
    assert!(!files.run("consent-enroll", &wrong).await.status.success());
    let mut wrong = command.clone();
    wrong["database"] = files.pin(
        std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL")
            .unwrap()
            .as_bytes(),
    );
    let denied = files.run("consent-enroll", &wrong).await;
    assert_eq!(
        serde_json::from_slice::<Value>(&denied.stderr).unwrap()["error"]["code"],
        "ACCESS_DENIED"
    );
    files.lose_output("consent-enroll", &command).await;
    let head = files.committed("consent-enroll", &command, "1").await;
    assert_eq!(
        head["journal_head_sha256"],
        files.vectors["enrollment_head_sha256"]
    );
    files
        .committed(
            "consent-bind-manifest",
            &files.fixture_command("BIND_MANIFEST", "binding"),
            "2",
        )
        .await;
    let update: Value =
        serde_json::from_str(files.vectors["append_after_binding_utf8"].as_str().unwrap()).unwrap();
    let source = files.source_command(
        &update["corpus"],
        "participant",
        update["signer_actor_id"].as_str().unwrap(),
    );
    let result = files.run("consent-admit-source", &source).await;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["status"],
        "ACCEPTED"
    );
    let head = files
        .committed(
            "consent-append",
            &files.fixture_command("APPEND", "append_after_binding"),
            "3",
        )
        .await;
    let (wire, signature) = defaults::sign_command(
        &json!({"contract_version":"engram.current-consent-suspension/v1",
        "enrollment_id":enrollment["enrollment_id"],"request_id":"public-operator-suspend","expected_revision":3,
        "expected_head_sha256":head["journal_head_sha256"],"reason":"COVERAGE_INTERRUPTED"}),
        "enrollment",
    );
    files
        .committed(
            "consent-suspend",
            &files.journal("SUSPEND", &wire, &signature),
            "4",
        )
        .await;
    let mut journal = defaults::receiver().await;
    assert!(journal
        .check_before_io(&defaults::request(&files.vectors, "fixture", 1))
        .await
        .is_err());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_public_operator_aa9() {
    use ed25519_dalek::Signer as _;
    use std::fmt::Write as _;
    let mut profile = defaults::profile();
    profile["contract_version"] = "engram.current-consent-authority/v2".into();
    profile["native_revision"] = "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f".into();
    let mut vectors = defaults::fixture();
    let exact = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    let mut framed = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    framed.extend(Sha256::digest(serde_json::to_vec(&profile).unwrap()));
    framed.extend((exact.len() as u64).to_be_bytes());
    framed.extend(exact);
    let key: [u8; 32] = setup::unhex(
        vectors["public_test_seeds_hex"]["enrollment"]
            .as_str()
            .unwrap(),
    )
    .try_into()
    .unwrap();
    let signature = ed25519_dalek::SigningKey::from_bytes(&key).sign(&framed);
    let mut signature_hex = String::with_capacity(128);
    for byte in signature.to_bytes() {
        write!(signature_hex, "{byte:02x}").unwrap();
    }
    vectors["enrollment_signature_hex"] = signature_hex.into();
    let files = Files::new(profile, vectors, true).await;
    let command = files.fixture_command("ENROLL", "enrollment");
    let mut mixed = command.clone();
    mixed["authority_contract"] = "engram.current-consent-authority/v1".into();
    assert!(!files.run("consent-enroll", &mixed).await.status.success());
    let head = files.committed("consent-enroll", &command, "1").await;
    assert_ne!(
        head["journal_head_sha256"],
        files.vectors["enrollment_head_sha256"]
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_public_operator_app() {
    app_operator(false).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_public_operator_app_2271d48() {
    app_operator(true).await;
}

#[tokio::test]
#[ignore = "original history and synthetic current authority through public operator processes"]
async fn current_consent_original_public_operator() {
    use super::original::fixture;
    use engram_hub::homewalk::consent::{ConsentError, CurrentConsentJournal};
    let (profile, vectors) = fixture::fixture();
    let mut files = Files::new(
        serde_json::from_slice(&profile).unwrap(),
        vectors.clone(),
        true,
    )
    .await;
    let mut enrollment: Value =
        serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    // Admit a distinct canonical historical source through the actual CLI,
    // preserving its unchanged original bytes and raw hash bindings.
    enrollment["historical_corpus"] = fixture::source(0x4a, fixture::ORIGINAL.as_bytes());
    files.vectors = fixture::vectors_for(&profile, &vectors, &enrollment);
    let source = files.source_command(
        &enrollment["historical_corpus"],
        "enrollment",
        files.profile["enrollment_key"]["actor_id"]
            .as_str()
            .unwrap(),
    );
    let admitted = files.run("consent-admit-source", &source).await;
    assert!(
        admitted.status.success(),
        "{}",
        String::from_utf8_lossy(&admitted.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&admitted.stdout).unwrap()["status"],
        "ACCEPTED"
    );
    let command = files.fixture_command("ENROLL", "enrollment");
    files.lose_output("consent-enroll", &command).await;
    let head = files.committed("consent-enroll", &command, "1").await;
    let mut journal = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode_app_2271d48(&profile).unwrap(),
    )
    .await
    .unwrap();
    let request = fixture::request(&profile, &enrollment);
    journal.check_before_io(&request).await.unwrap();
    let mut corpus: Value = serde_json::from_slice(&fixture::bytes(&enrollment["corpus"])).unwrap();
    let withdrawal = fixture::withdrawal(&corpus["consents"][1], &vectors);
    corpus["revocations"]
        .as_array_mut()
        .unwrap()
        .push(withdrawal);
    let mut update: Value = serde_json::from_str(vectors["append_utf8"].as_str().unwrap()).unwrap();
    update["enrollment_id"] = enrollment["enrollment_id"].clone();
    update["request_id"] = "original-public-withdrawal".into();
    update["expected_revision"] = 1.into();
    update["expected_head_sha256"] = head["journal_head_sha256"].clone();
    update["corpus"] = fixture::source(0x4b, &serde_json::to_vec(&corpus).unwrap());
    let source = files.source_command(
        &update["corpus"],
        "participant",
        update["signer_actor_id"].as_str().unwrap(),
    );
    let admitted = files.run("consent-admit-source", &source).await;
    assert!(
        admitted.status.success(),
        "{}",
        String::from_utf8_lossy(&admitted.stderr)
    );
    let (wire, signature) = fixture::signed(&profile, &vectors, &update, "participant");
    files
        .committed(
            "consent-append",
            &files.journal("APPEND", &wire, &signature),
            "2",
        )
        .await;
    files.committed("consent-enroll", &command, "1").await;
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
}

async fn app_operator(current_2271d48: bool) {
    use ed25519_dalek::Signer as _;
    use std::fmt::Write as _;
    let mut profile = defaults::profile();
    profile["contract_version"] = (if current_2271d48 {
        "engram.current-consent-authority/v4"
    } else {
        "engram.current-consent-authority/v3"
    })
    .into();
    profile["native_revision"] = (if current_2271d48 {
        "2271d4846bd3dd2ddcad544d68ef7118fefadfe2"
    } else {
        "8f16d1ba6fe126491ec7607e3101cafb6a4f423d"
    })
    .into();
    let mut vectors = defaults::fixture();
    let exact = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    let mut framed = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    framed.extend(Sha256::digest(serde_json::to_vec(&profile).unwrap()));
    framed.extend((exact.len() as u64).to_be_bytes());
    framed.extend(exact);
    let key: [u8; 32] = setup::unhex(
        vectors["public_test_seeds_hex"]["enrollment"]
            .as_str()
            .unwrap(),
    )
    .try_into()
    .unwrap();
    let signature = ed25519_dalek::SigningKey::from_bytes(&key).sign(&framed);
    let mut signature_hex = String::with_capacity(128);
    for byte in signature.to_bytes() {
        write!(signature_hex, "{byte:02x}").unwrap();
    }
    vectors["enrollment_signature_hex"] = signature_hex.into();
    let files = Files::new(profile, vectors, true).await;
    let command = files.fixture_command("ENROLL", "enrollment");
    let mut mixed = command.clone();
    mixed["authority_contract"] = "engram.current-consent-authority/v1".into();
    assert!(!files.run("consent-enroll", &mixed).await.status.success());
    let mut old_wrapper = command.clone();
    old_wrapper["contract_version"] = "engram.local-homewalk-consent-command/v1".into();
    assert!(!files
        .run("consent-enroll", &old_wrapper)
        .await
        .status
        .success());
    let enrollment: Value =
        serde_json::from_str(files.vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let source = files.source_command(
        &enrollment["corpus"],
        "enrollment",
        files.profile["enrollment_key"]["actor_id"]
            .as_str()
            .unwrap(),
    );
    let result = files.run("consent-admit-source", &source).await;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["status"],
        "DUPLICATE"
    );
    let mut old_wrapper = source.clone();
    old_wrapper["contract_version"] = "engram.local-homewalk-consent-source/v1".into();
    assert!(!files
        .run("consent-admit-source", &old_wrapper)
        .await
        .status
        .success());
    let head = files.committed("consent-enroll", &command, "1").await;
    assert_ne!(
        head["journal_head_sha256"],
        files.vectors["enrollment_head_sha256"]
    );
}
