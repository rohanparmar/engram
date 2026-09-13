//! Explicit operator commands, not startup-created trust or producer SQL.
use super::*;
use engram_hub::homewalk::admission::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionStore, LocalHomewalkContext,
};

#[tokio::test]
#[ignore = "public operator process against disposable migrated PostgreSQL"]
async fn operator_registers_explicit_local_scope_without_policy_or_consent() {
    let fixture = OperatorFixture::new().await;
    let first = fixture.register_scope().await;
    fixture.refuse_invalid_admin_password().await;
    fixture.refuse_receipt_write_failure().await;
    fixture.refuse_scope_changes(&first).await;
    let policy = fixture.policy();
    let grant = fixture.grant(&policy.pin);
    assert_refusal(
        &execute("issue-capability", &grant.pin).await,
        "ACCESS_DENIED",
    );
    assert!(!grant.file.exists());
    assert_eq!(count(&fixture.admin, "site_event_local_policy").await, 0);
    let changed = fixture.install_policy(&policy).await;
    fixture.refuse_storage_failure_after_preflight(&grant).await;
    let revoke = fixture.issue_and_revoke(&policy, &grant).await;
    fixture
        .refuse_capability_changes(&grant, &changed, &revoke)
        .await;
    fixture.revoke_after_token_write_failure(&grant).await;
    for table in [
        "homewalk_consent_enrollments",
        "events",
        "claims",
        "entities",
    ] {
        assert_eq!(count(&fixture.admin, table).await, 0);
    }
}

struct OperatorFixture {
    directory: fixture::Directory,
    admin: tokio_postgres::Client,
    tenant: Uuid,
    site: Uuid,
    operator: Uuid,
    source: Uuid,
    profile: Value,
    scope: Value,
    scope_pin: Value,
    runtime: Value,
}
struct Policy {
    value: Value,
    command: Value,
    pin: Value,
    bytes: Vec<u8>,
}
struct Grant {
    command: Value,
    pin: Value,
    file: PathBuf,
}

impl OperatorFixture {
    async fn refuse_storage_failure_after_preflight(&self, grant: &Grant) {
        // The read-only credential/policy preflight succeeds. Only the subsequent
        // canonical owner's append-once INSERT is failed in this owned database.
        self.admin.batch_execute(
            "CREATE FUNCTION engram.operator_storage_failure() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture storage unavailable' USING ERRCODE='58000'; END $$;
             CREATE TRIGGER operator_storage_failure BEFORE INSERT ON engram.site_event_local_policy FOR EACH ROW EXECUTE FUNCTION engram.operator_storage_failure();"
        ).await.unwrap();
        let result = execute("issue-capability", &grant.pin).await;
        assert_storage_failure(&result);
        assert!(!grant.file.exists());
        assert_eq!(count(&self.admin, "homewalk_capability_grants").await, 0);
        self.admin
            .batch_execute(
                "DROP TRIGGER operator_storage_failure ON engram.site_event_local_policy;
             DROP FUNCTION engram.operator_storage_failure();",
            )
            .await
            .unwrap();
    }

    async fn refuse_invalid_admin_password(&self) {
        let original = std::env::var("ENGRAM_CURRENT_CONSENT_ADMIN_URL").unwrap();
        let invalid = original.replacen("postgres:postgres@", "postgres:invalid-password@", 1);
        assert_ne!(original, invalid);
        let mut command = self.scope.clone();
        command["database"] = pin(
            &self.directory.0,
            "invalid-admin.private",
            invalid.as_bytes(),
        );
        self.refused_scope(&command, "ACCESS_DENIED").await;
        assert_eq!(self.actor_count().await, 3);
    }

    async fn refuse_receipt_write_failure(&self) {
        let output_file =
            std::fs::File::create(self.directory.0.join("receipt-output.json")).unwrap();
        let result =
            execute_with_file_limit("initialize-scope", &self.scope_pin, Some(output_file)).await;
        assert_refusal(&result, "OUTPUT_UNAVAILABLE");
        assert_eq!(self.actor_count().await, 3);
    }

    async fn revoke_after_token_write_failure(&self, grant: &Grant) {
        let file = self.directory.0.join("failed-token.private");
        let mut command = grant.command.clone();
        command["capability_file"] = json!(file);
        let pin = json_pin(&self.directory.0, "failed-grant.json", &command);
        let result = execute_with_file_limit("issue-capability", &pin, None).await;
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);
        assert_storage_failure(&result);
        assert_eq!(count(&self.admin, "homewalk_capability_grants").await, 2);
        assert_eq!(
            count(&self.admin, "homewalk_capability_revocations").await,
            2
        );
        let usable: i64 = self.admin.query_one(
            "SELECT count(*) FROM engram.homewalk_capability_grants g WHERE NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations r WHERE r.grant_id=g.grant_id)",
            &[],
        ).await.unwrap().get(0);
        assert_eq!(usable, 0);
    }

    async fn new() -> Self {
        let root = std::env::temp_dir().join(format!("engram-operator-{}", Uuid::now_v7()));
        std::fs::create_dir(&root).unwrap();
        let directory = fixture::Directory(root);
        let tenant = Uuid::now_v7();
        let site = Uuid::now_v7();
        let operator = Uuid::now_v7();
        let source = Uuid::now_v7();
        let profile = json!({
            "contract_version": "engram.homewalk-source-profile/v1",
            "admission_scope": "local-development-only", "execution_mode": "SIMULATION_ONLY",
            "tenant_id": tenant, "site_id": site, "operator_actor_id": operator,
            "purpose": "integration-test", "producer_namespace": "arbitrary-producer",
            "privacy_class": "PRIVACY_CLASS_SENSITIVE_PERSONAL", "simulated_robot_ids": []
        });
        let scope = json!({
            "contract_version": "engram.local-homewalk-scope/v1",
            "database": pin(&directory.0, "operator-db.private", std::env::var("ENGRAM_CURRENT_CONSENT_ADMIN_URL").unwrap().as_bytes()),
            "source_profile": json_pin(&directory.0, "scope.json", &profile),
            "tenant_display_name": "Explicit local integration tenant",
            "site_display_name": "Explicit local integration site",
            "site_purposes": ["integration-test", "consent-source"],
            "actors": [
                {"actor_id": operator, "actor_type": "SERVICE", "display_name": "Local operator", "purposes": ["integration-test"]},
                {"actor_id": source, "actor_type": "HUMAN", "display_name": "Explicit source", "purposes": ["integration-test", "consent-source"]},
                {"actor_id": Uuid::now_v7(), "actor_type": "ADAPTER", "display_name": "Explicit capture adapter", "purposes": ["integration-test"]}
            ]
        });
        let scope_pin = json_pin(&directory.0, "initialize.json", &scope);
        let runtime = pin(
            &directory.0,
            "runtime-db.private",
            std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL")
                .unwrap()
                .as_bytes(),
        );
        let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
        Self {
            directory,
            admin,
            tenant,
            site,
            operator,
            source,
            profile,
            scope,
            scope_pin,
            runtime,
        }
    }

    async fn register_scope(&self) -> std::process::Output {
        let result = execute("initialize-scope", &self.scope_pin).await;
        assert_eq!(
            success(&result),
            json!({
                "contract_version": "engram.local-homewalk-scope-receipt/v1",
                "status": "SCOPE_REGISTERED", "tenant_id": self.tenant, "site_id": self.site,
                "operator_actor_id": self.operator, "actor_count": 3
            })
        );
        let actors = self.admin.query(
            "SELECT actor_id,actor_type,purpose_scope FROM engram.actors WHERE tenant_id=$1 AND site_id=$2 ORDER BY actor_id",
            &[&self.tenant, &self.site],
        ).await.unwrap();
        assert_eq!(actors.len(), 3);
        assert!(actors.iter().any(|r| r.get::<_, Uuid>(0) == self.operator
            && r.get::<_, String>(1) == "SERVICE"
            && r.get::<_, Vec<String>>(2) == ["integration-test"]));
        assert!(actors.iter().any(|r| r.get::<_, Uuid>(0) == self.source
            && r.get::<_, String>(1) == "HUMAN"
            && r.get::<_, Vec<String>>(2) == ["consent-source", "integration-test"]));
        for table in [
            "site_event_local_policy",
            "homewalk_capability_grants",
            "homewalk_consent_enrollments",
            "events",
            "claims",
            "entities",
        ] {
            assert_eq!(
                count(&self.admin, table).await,
                0,
                "scope registration must not create {table}"
            );
        }
        let repeated = execute("initialize-scope", &self.scope_pin).await;
        success(&repeated);
        assert_eq!(result.stdout, repeated.stdout);
        assert_eq!(self.actor_count().await, 3);
        result
    }

    async fn refuse_scope_changes(&self, first: &std::process::Output) {
        let mut runtime = self.scope.clone();
        runtime["database"] = self.runtime.clone();
        self.refused_scope(&runtime, "ACCESS_DENIED").await;
        for (field, value) in [
            ("grant_consent", json!(true)),
            ("site_purposes", json!(["*"])),
        ] {
            let mut changed = self.scope.clone();
            changed[field] = value;
            self.refused_scope(&changed, "INVALID_CONFIGURATION").await;
        }
        let mut missing = self.scope.clone();
        missing["actors"].as_array_mut().unwrap().remove(0);
        self.refused_scope(&missing, "INVALID_CONFIGURATION").await;
        let mut duplicate = self.scope.clone();
        duplicate["actors"][1]["actor_id"] = json!(self.operator);
        self.refused_scope(&duplicate, "INVALID_CONFIGURATION")
            .await;
        // A late conflict must roll back the newly inserted actor.
        let added = Uuid::now_v7();
        let mut conflict = self.scope.clone();
        conflict["actors"][1]["display_name"] = json!("Changed existing identity");
        conflict["actors"].as_array_mut().unwrap().insert(0, json!({
            "actor_id": added, "actor_type": "SERVICE", "display_name": "Must roll back", "purposes": ["integration-test"]
        }));
        self.refused_scope(&conflict, "CONFLICT").await;
        assert!(self
            .admin
            .query_opt("SELECT 1 FROM engram.actors WHERE actor_id=$1", &[&added])
            .await
            .unwrap()
            .is_none());
        assert_eq!(self.actor_count().await, 3);
        let repeated = execute("initialize-scope", &self.scope_pin).await;
        success(&repeated);
        assert_eq!(repeated.stdout, first.stdout);
        let mut wrong_pin = self.scope_pin.clone();
        wrong_pin["sha256"] = json!("00".repeat(32));
        assert_refusal(
            &execute("initialize-scope", &wrong_pin).await,
            "INVALID_CONFIGURATION",
        );
    }

    async fn refused_scope(&self, value: &Value, code: &str) {
        let pin = json_pin(&self.directory.0, "refused-scope.json", value);
        assert_refusal(&execute("initialize-scope", &pin).await, code);
    }

    async fn actor_count(&self) -> i64 {
        self.admin
            .query_one(
                "SELECT count(*) FROM engram.actors WHERE tenant_id=$1 AND site_id=$2",
                &[&self.tenant, &self.site],
            )
            .await
            .unwrap()
            .get(0)
    }

    fn policy(&self) -> Policy {
        let mut value: Value = serde_json::from_slice(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../config/event-source-admission/draft-m1-002-source-profile.json"
        )))
        .unwrap();
        value["sources"][0]["tenant_id"] = json!(self.tenant.simple().to_string());
        value["sources"][0]["site_id"] = json!(self.site.simple().to_string());
        value["sources"][0]["source_actor_id"] = json!(self.source.simple().to_string());
        value["sources"][0]
            .as_object_mut()
            .unwrap()
            .remove("robot_id");
        value["sources"][0]["allowed_event_types"] =
            json!([engram_core::event::evidence_object_schema_registration().event_type]);
        let bytes = serde_json::to_vec(&value).unwrap();
        let command = json!({
            "contract_version": "engram.local-homewalk-source-policy/v1",
            "database": self.runtime, "source_profile": self.scope["source_profile"],
            "source_policy": pin(&self.directory.0, "source-policy.json", &bytes)
        });
        let pin = json_pin(&self.directory.0, "install-policy.json", &command);
        Policy {
            value,
            command,
            pin,
            bytes,
        }
    }

    fn grant(&self, source_pin: &Value) -> Grant {
        let file = self.directory.0.join("memory-capability.private");
        let command = json!({
            "contract_version": "engram.local-homewalk-capability-issue/v1",
            "source_configuration": source_pin, "actor_id": self.source,
            "source_role": "HUMAN", "capability_kind": "MEMORY_READ",
            "ttl_ms": 60_000, "capability_file": file
        });
        let pin = json_pin(&self.directory.0, "issue.json", &command);
        Grant { command, pin, file }
    }

    async fn install_policy(&self, policy: &Policy) -> Value {
        let installed = execute("install-source-policy", &policy.pin).await;
        assert_eq!(
            success(&installed),
            json!({
                "contract_version": "engram.local-homewalk-source-policy-receipt/v1",
                "status": "SOURCE_POLICY_REGISTERED", "tenant_id": self.tenant, "site_id": self.site,
                "policy_sha256": format!("{:x}", Sha256::digest(&policy.bytes)), "policy_epoch": "1"
            })
        );
        let repeated = execute("install-source-policy", &policy.pin).await;
        success(&repeated);
        assert_eq!(repeated.stdout, installed.stdout);
        assert_eq!(self.stored_policy().await, policy.bytes);
        let mut replacement = policy.value.clone();
        replacement["policy_epoch"] = json!(2);
        let mut changed = policy.command.clone();
        changed["source_policy"] =
            json_pin(&self.directory.0, "replacement-policy.json", &replacement);
        let changed_pin = json_pin(&self.directory.0, "replacement-command.json", &changed);
        assert_refusal(
            &execute("install-source-policy", &changed_pin).await,
            "CONFLICT",
        );
        assert_eq!(self.stored_policy().await, policy.bytes);
        assert_eq!(count(&self.admin, "homewalk_consent_enrollments").await, 0);
        changed_pin
    }

    async fn stored_policy(&self) -> Vec<u8> {
        self.admin.query_one("SELECT exact_policy FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2", &[&self.tenant,&self.site]).await.unwrap().get(0)
    }

    async fn issue_and_revoke(&self, policy: &Policy, grant: &Grant) -> Value {
        let issued = execute("issue-capability", &grant.pin).await;
        let receipt = success(&issued);
        assert_eq!(
            receipt["contract_version"],
            "engram.local-homewalk-capability-receipt/v1"
        );
        assert_eq!(receipt["status"], "CAPABILITY_ISSUED");
        let token = std::fs::read_to_string(&grant.file).unwrap();
        assert!(!String::from_utf8_lossy(&issued.stdout).contains(&token));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(
                std::fs::metadata(&grant.file).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        let secret = CapabilitySecret::from_header(&token).unwrap();
        let mut admitted = HomewalkAdmissionStore::open_local_candidate(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            LocalHomewalkContext::decode_profile(&serde_json::to_vec(&self.profile).unwrap())
                .unwrap(),
            engram_core::homewalk_review_inputs::reviewed_source_schema_registrations(),
            engram_core::source_admission::SourceAdmissionPolicySnapshot::compile(
                policy.bytes.clone().into_boxed_slice(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
        let current = admitted
            .authorize(&secret, CapabilityKind::MemoryRead)
            .await
            .unwrap();
        assert_eq!(current.actor_id(), self.source);
        assert_eq!(current.grant_id().to_string(), receipt["grant_id"]);
        assert_refusal(&execute("issue-capability", &grant.pin).await, "CONFLICT");
        assert_eq!(count(&self.admin, "homewalk_capability_grants").await, 1);
        let revoke = json!({
            "contract_version": "engram.local-homewalk-capability-revoke/v1",
            "source_configuration": policy.pin, "grant_id": receipt["grant_id"]
        });
        let pin = json_pin(&self.directory.0, "revoke.json", &revoke);
        let revoked = execute("revoke-capability", &pin).await;
        success(&revoked);
        let repeated = execute("revoke-capability", &pin).await;
        success(&repeated);
        assert_eq!(repeated.stdout, revoked.stdout);
        assert!(admitted
            .authorize(&secret, CapabilityKind::MemoryRead)
            .await
            .is_err());
        revoke
    }

    async fn refuse_capability_changes(&self, grant: &Grant, changed: &Value, revoke: &Value) {
        for (field, value, code) in [
            ("ttl_ms", json!(0), "INVALID_CONFIGURATION"),
            ("ttl_ms", json!(86_400_001), "INVALID_CONFIGURATION"),
            ("source_role", json!("SIMULATOR"), "INVALID_CONFIGURATION"),
            (
                "capability_kind",
                json!("SIMULATOR_CONTROL"),
                "INVALID_CONFIGURATION",
            ),
            ("source_role", json!("CAPTURE"), "ACCESS_DENIED"),
            ("actor_id", json!(self.operator), "ACCESS_DENIED"),
            ("source_configuration", changed.clone(), "ACCESS_DENIED"),
            (
                "capability_file",
                json!("relative-token.private"),
                "INVALID_CONFIGURATION",
            ),
            ("implicit_consent", json!(true), "INVALID_CONFIGURATION"),
        ] {
            let mut command = grant.command.clone();
            command["capability_file"] = json!(self
                .directory
                .0
                .join(format!("refused-{}.private", Uuid::now_v7())));
            command[field] = value;
            let pin = json_pin(&self.directory.0, "refused-grant.json", &command);
            assert_refusal(&execute("issue-capability", &pin).await, code);
        }
        let mut unknown = revoke.clone();
        unknown["grant_id"] = json!(Uuid::now_v7());
        let pin = json_pin(&self.directory.0, "unknown-revocation.json", &unknown);
        assert_refusal(&execute("revoke-capability", &pin).await, "ACCESS_DENIED");
        assert_eq!(count(&self.admin, "homewalk_capability_grants").await, 1);
        assert_eq!(
            count(&self.admin, "homewalk_capability_revocations").await,
            1
        );
    }
}

fn json_pin(root: &Path, name: &str, value: &Value) -> Value {
    pin(root, name, &serde_json::to_vec(value).unwrap())
}
async fn count(admin: &tokio_postgres::Client, table: &str) -> i64 {
    admin
        .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
        .await
        .unwrap()
        .get(0)
}
fn success(output: &std::process::Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}
fn assert_refusal(output: &std::process::Output, code: &str) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stderr).unwrap(),
        json!({"error":{"code":code,"retryable":false}})
    );
}
fn assert_storage_failure(output: &std::process::Output) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stderr).unwrap(),
        json!({"error":{"code":"STORAGE_UNAVAILABLE","retryable":true}})
    );
}
pub(super) async fn execute(operation: &str, pin: &Value) -> std::process::Output {
    run(operator_command(operation, pin)).await
}
fn operator_command(operation: &str, pin: &Value) -> tokio::process::Command {
    let binary = Path::new(env!("CARGO_BIN_EXE_engram-hub-local"))
        .with_file_name("engram-homewalk-operator");
    let mut command = tokio::process::Command::new(binary);
    command.args([
        operation,
        "--file",
        pin["path"].as_str().unwrap(),
        "--sha256",
        pin["sha256"].as_str().unwrap(),
    ]);
    command
        .env_clear()
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    command
}
async fn execute_with_file_limit(
    operation: &str,
    pin: &Value,
    stdout: Option<std::fs::File>,
) -> std::process::Output {
    let original = operator_command(operation, pin);
    let mut command = tokio::process::Command::new("/bin/sh");
    command
        .args([
            "-c",
            "trap '' XFSZ; ulimit -f 0; exec \"$@\"",
            "engram-operator-file-limit",
        ])
        .arg(original.as_std().get_program())
        .args(original.as_std().get_args())
        .env_clear()
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(stdout) = stdout {
        command.stdout(stdout);
    }
    run(command).await
}
async fn run(mut command: tokio::process::Command) -> std::process::Output {
    tokio::time::timeout(
        Duration::from_secs(30),
        command.spawn().unwrap().wait_with_output(),
    )
    .await
    .unwrap()
    .unwrap()
}
