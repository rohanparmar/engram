//! Public operator creates and reconciles actual distinct runtime credentials.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

struct Files(PathBuf);
impl Drop for Files {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn pin(root: &Path, name: &str, bytes: &[u8]) -> Value {
    let path = root.join(name);
    std::fs::write(&path, bytes).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    json!({"path":path,"sha256":format!("{:x}",Sha256::digest(bytes))})
}

async fn connect(dsn: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(dsn, NoTls).await.unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    client
}

fn invoke(command: &Value, secrets: &[&str]) -> std::process::Output {
    execute(operator_command(command), secrets)
}

fn operator_command(command: &Value) -> Command {
    let mut process = Command::new(env!("CARGO_BIN_EXE_engram-homewalk-operator"));
    process.env_clear().args([
        "provision-runtime-logins",
        "--file",
        command["path"].as_str().unwrap(),
        "--sha256",
        command["sha256"].as_str().unwrap(),
    ]);
    process.stdout(Stdio::piped()).stderr(Stdio::piped());
    process
}

fn execute(mut command: Command, secrets: &[&str]) -> std::process::Output {
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(35);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("public operator exceeded bounded deadline");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    for secret in secrets {
        assert!(!String::from_utf8_lossy(&output.stdout).contains(secret));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(secret));
    }
    output
}

fn refusal(output: &std::process::Output, code: &str, retryable: bool) {
    assert!(!output.status.success() && output.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stderr).unwrap(),
        json!({"error":{"code":code,"retryable":retryable}})
    );
}

async fn empty_logins(admin: &Client) {
    assert_eq!(admin.query_one("SELECT count(*) FROM pg_roles WHERE rolname IN ('engram_runtime_fixture_app','engram_runtime_fixture_consent')",&[]).await.unwrap().get::<_,i64>(0),0);
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram_meta.homewalk_runtime_logins",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual public operator through owned disposable PostgreSQL"]
async fn public_runtime_logins_roll_back_both_roles_before_commit_and_reconcile_lost_output() {
    let (files, admin, command, secrets) = credential_pair().await;
    let secrets: Vec<&str> = secrets.iter().map(String::as_str).collect();
    // Reject at the final database boundary, after both transactional role DDLs.
    admin.batch_execute("CREATE FUNCTION engram_meta.fixture_abort_runtime_audit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'synthetic audit write refusal'; END $$;
      CREATE TRIGGER fixture_abort_runtime_audit BEFORE INSERT ON engram_meta.homewalk_runtime_logins FOR EACH STATEMENT EXECUTE FUNCTION engram_meta.fixture_abort_runtime_audit()").await.unwrap();
    refusal(&invoke(&command, &secrets), "STORAGE_UNAVAILABLE", true);
    empty_logins(&admin).await;
    admin.batch_execute("DROP TRIGGER fixture_abort_runtime_audit ON engram_meta.homewalk_runtime_logins; DROP FUNCTION engram_meta.fixture_abort_runtime_audit()").await.unwrap();
    // The child can commit and verify the credentials; only its final regular
    // stdout file write is forbidden. Keep the real configured output sink.
    let sink = files.0.join("lost-receipt.json");
    let stdout = std::fs::File::create(&sink).unwrap();
    let mut lost = Command::new("/bin/sh");
    lost.env_clear()
        .args([
            "-c",
            "trap '' XFSZ; ulimit -f 0; exec \"$@\"",
            "engram-runtime-output-loss",
        ])
        .arg(env!("CARGO_BIN_EXE_engram-homewalk-operator"))
        .args([
            "provision-runtime-logins",
            "--file",
            command["path"].as_str().unwrap(),
            "--sha256",
            command["sha256"].as_str().unwrap(),
        ])
        .stdout(stdout)
        .stderr(Stdio::piped());
    refusal(&execute(lost, &secrets), "OUTCOME_UNKNOWN", true);
    assert!(std::fs::read(sink).unwrap().is_empty());
    let id = admin
        .query_one(
            "SELECT provisioning_id FROM engram_meta.homewalk_runtime_logins",
            &[],
        )
        .await
        .unwrap()
        .get::<_, Uuid>(0);
    let recovered = invoke(&command, &secrets);
    assert!(recovered.status.success() && recovered.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&recovered.stdout).unwrap()["provisioning_id"],
        id.to_string()
    );
    assert_eq!(invoke(&command, &secrets).stdout, recovered.stdout);
    let logs = Command::new("docker")
        .args([
            "logs",
            &std::env::var("ENGRAM_RUNTIME_LOGINS_CONTAINER").unwrap(),
        ])
        .output()
        .unwrap();
    assert!(logs.status.success());
    let logs = String::from_utf8([logs.stdout, logs.stderr].concat()).unwrap();
    for secret in &secrets {
        assert!(
            !logs.contains(secret),
            "verbose server logs disclosed private credential material"
        );
    }
    for row in admin.query("SELECT rolpassword FROM pg_authid WHERE rolname IN ('engram_runtime_fixture_app','engram_runtime_fixture_consent')",&[]).await.unwrap() {
        assert!(!logs.contains(&row.get::<_,String>(0)),"verbose server logs disclosed a verifier");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual public operator through owned disposable PostgreSQL"]
async fn public_runtime_logins_provision_reconnect_and_reconcile_without_bootstrapping_memory() {
    let (_files, admin, command, secrets) = credential_pair().await;
    let [app_password, consent_password, admin_dsn, app_dsn, consent_dsn] = secrets;
    let first = invoke(
        &command,
        &[
            &app_password,
            &consent_password,
            &admin_dsn,
            &app_dsn,
            &consent_dsn,
        ],
    );
    assert!(
        first.status.success(),
        "public runtime provisioning failed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(first.stderr.is_empty());
    let receipt: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(
        receipt["contract_version"],
        "engram.local-homewalk-runtime-logins-receipt/v1"
    );
    assert_eq!(receipt["status"], "PROVISIONED");
    for (dsn, expected, forbidden) in [
        (&app_dsn, "engram_app", "engram_consent_receiver"),
        (&consent_dsn, "engram_consent_receiver", "engram_app"),
    ] {
        let client = connect(dsn).await;
        let row = client.query_one("SELECT current_user=session_user, pg_has_role(session_user,$1,'MEMBER'),pg_has_role(session_user,$2,'MEMBER'),r.rolsuper OR r.rolinherit OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls FROM pg_roles r WHERE rolname=session_user",&[&expected,&forbidden]).await.unwrap();
        assert!(row.get::<_, bool>(0) && row.get::<_, bool>(1));
        assert!(!row.get::<_, bool>(2) && !row.get::<_, bool>(3));
        client
            .batch_execute(&format!("SET ROLE {expected}"))
            .await
            .unwrap();
        assert!(client
            .batch_execute(&format!("SET ROLE {forbidden}"))
            .await
            .is_err());
    }
    for (dsn, own_password, other_password) in [
        (&app_dsn, &app_password, &consent_password),
        (&consent_dsn, &consent_password, &app_password),
    ] {
        let cross_credential = dsn.replace(own_password, other_password);
        let error = tokio_postgres::connect(&cross_credential, NoTls)
            .await
            .err()
            .expect("a runtime login accepted the other role's password");
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::INVALID_PASSWORD)
        );
    }
    let repeated = invoke(&command, &[&app_password, &consent_password, &admin_dsn]);
    assert!(repeated.status.success() && repeated.stderr.is_empty());
    assert_eq!(repeated.stdout, first.stdout);
    let health = Command::new("bash")
        .args(["scripts/db.sh", "health"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .unwrap();
    assert!(
        health.status.success(),
        "canonical db-health refused audited runtime logins: {}",
        String::from_utf8_lossy(&health.stderr)
    );
    assert!(String::from_utf8_lossy(&health.stdout).contains("healthy"));
    for table in [
        "tenants",
        "sites",
        "actors",
        "events",
        "homewalk_capability_grants",
        "claims",
        "beliefs_current",
        "belief_history",
        "homewalk_consent_enrollments",
    ] {
        assert_eq!(
            admin
                .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0,
            "credential provisioning must not populate {table}"
        );
    }
}

async fn credential_pair() -> (Files, Client, Value, [String; 5]) {
    let admin_dsn = std::env::var("ENGRAM_RUNTIME_LOGINS_ADMIN_URL").unwrap();
    let admin = connect(&admin_dsn).await;
    let endpoint = admin_dsn
        .strip_prefix("postgresql://postgres:postgres@")
        .unwrap();
    let app_password = format!("synthetic-app-{}", Uuid::now_v7().simple());
    let consent_password = format!("synthetic-consent-{}", Uuid::now_v7().simple());
    let app_dsn = format!("postgresql://engram_runtime_fixture_app:{app_password}@{endpoint}");
    let consent_dsn =
        format!("postgresql://engram_runtime_fixture_consent:{consent_password}@{endpoint}");
    assert_eq!(admin.query_one("SELECT count(*) FROM pg_roles WHERE rolname IN ('engram_runtime_fixture_app','engram_runtime_fixture_consent')",&[]).await.unwrap().get::<_,i64>(0),0);
    let files =
        Files(std::env::temp_dir().join(format!("engram-runtime-logins-{}", Uuid::now_v7())));
    std::fs::create_dir(&files.0).unwrap();
    let command = json!({
        "contract_version":"engram.local-homewalk-runtime-logins/v1",
        "database":pin(&files.0,"admin.private",admin_dsn.as_bytes()),
        "app_database":pin(&files.0,"app.private",app_dsn.as_bytes()),
        "consent_database":pin(&files.0,"consent.private",consent_dsn.as_bytes())
    });
    let command = pin(
        &files.0,
        "command.private.json",
        &serde_json::to_vec(&command).unwrap(),
    );
    (
        files,
        admin,
        command,
        [
            app_password,
            consent_password,
            admin_dsn,
            app_dsn,
            consent_dsn,
        ],
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual public operator through owned disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered no-effects refusals before creating the role-collision fixture"
)]
async fn public_runtime_logins_refuse_unsafe_inputs_non_superuser_and_role_collisions() {
    let (files, admin, command, secrets) = credential_pair().await;
    let private: Vec<&str> = secrets.iter().map(String::as_str).collect();
    let original: Value =
        serde_json::from_slice(&std::fs::read(command["path"].as_str().unwrap()).unwrap()).unwrap();
    let mut changed = original.clone();
    changed["grant_consent"] = true.into();
    let bad = pin(
        &files.0,
        "bad-command.json",
        &serde_json::to_vec(&changed).unwrap(),
    );
    refusal(&invoke(&bad, &private), "INVALID_CONFIGURATION", false);
    for wrong_app in [
        secrets[2].clone(),
        secrets[4].clone(),
        secrets[3].replace("engram_runtime_fixture_app", "engram_app"),
        secrets[3].replace("engram_runtime_fixture_app", "bad%27identifier"),
        secrets[3].replace("/engram", "/different_database"),
        secrets[3].replace(&secrets[0], ""),
        secrets[3].replace(&secrets[0], &secrets[1]),
    ] {
        let mut changed = original.clone();
        changed["app_database"] = pin(&files.0, "wrong-app.private", wrong_app.as_bytes());
        let bad = pin(
            &files.0,
            "bad-command.json",
            &serde_json::to_vec(&changed).unwrap(),
        );
        refusal(&invoke(&bad, &private), "INVALID_CONFIGURATION", false);
        empty_logins(&admin).await;
    }
    // Different input bytes may be the same effective PostgreSQL SCRAM password.
    for (app_password, consent_password) in [("pass", "pa%C2%ADss"), ("pass", "%EF%BD%90ass")] {
        let mut changed = original.clone();
        changed["app_database"] = pin(
            &files.0,
            "equivalent-app.private",
            secrets[3].replace(&secrets[0], app_password).as_bytes(),
        );
        changed["consent_database"] = pin(
            &files.0,
            "equivalent-consent.private",
            secrets[4].replace(&secrets[1], consent_password).as_bytes(),
        );
        let bad = pin(
            &files.0,
            "equivalent-command.json",
            &serde_json::to_vec(&changed).unwrap(),
        );
        refusal(&invoke(&bad, &private), "INVALID_CONFIGURATION", false);
        empty_logins(&admin).await;
    }
    let duplicate = serde_json::to_string(&original).unwrap().replacen(
        '{',
        "{\"contract_version\":\"engram.local-homewalk-runtime-logins/v1\",",
        1,
    );
    let bad = pin(&files.0, "duplicate.json", duplicate.as_bytes());
    refusal(&invoke(&bad, &private), "INVALID_CONFIGURATION", false);
    std::fs::set_permissions(
        command["path"].as_str().unwrap(),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    refusal(&invoke(&command, &private), "INVALID_CONFIGURATION", false);
    std::fs::set_permissions(
        command["path"].as_str().unwrap(),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    admin.batch_execute("CREATE ROLE fixture_runtime_nonadmin LOGIN CREATEROLE PASSWORD 'synthetic-nonadmin-only'").await.unwrap();
    let nonadmin = secrets[2].replacen(
        "postgres:postgres@",
        "fixture_runtime_nonadmin:synthetic-nonadmin-only@",
        1,
    );
    let mut changed = original.clone();
    changed["database"] = pin(&files.0, "nonadmin.private", nonadmin.as_bytes());
    let bad = pin(
        &files.0,
        "nonadmin.json",
        &serde_json::to_vec(&changed).unwrap(),
    );
    refusal(&invoke(&bad, &private), "ACCESS_DENIED", false);
    empty_logins(&admin).await;
    admin
        .batch_execute("CREATE ROLE engram_runtime_fixture_consent NOLOGIN NOSUPERUSER NOINHERIT")
        .await
        .unwrap();
    refusal(&invoke(&command, &private), "CONFLICT", false);
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM pg_roles WHERE rolname='engram_runtime_fixture_app'",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert!(!admin
        .query_one(
            "SELECT rolcanlogin FROM pg_roles WHERE rolname='engram_runtime_fixture_consent'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, bool>(0));
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram_meta.homewalk_runtime_logins",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual public operator through owned disposable PostgreSQL"]
async fn public_runtime_logins_refuse_current_role_grant_acl_setting_and_foreign_database_drift() {
    let (_files, admin, command, secrets) = credential_pair().await;
    let private: Vec<&str> = secrets.iter().map(String::as_str).collect();
    let first = invoke(&command, &private);
    assert!(first.status.success() && first.stderr.is_empty());
    for (change, restore) in [
        (
            "ALTER ROLE engram_runtime_fixture_app INHERIT",
            "ALTER ROLE engram_runtime_fixture_app NOINHERIT",
        ),
        (
            "GRANT engram_app TO engram_runtime_fixture_app WITH ADMIN TRUE",
            "GRANT engram_app TO engram_runtime_fixture_app WITH ADMIN FALSE",
        ),
        (
            "GRANT engram_app TO engram_runtime_fixture_app WITH INHERIT TRUE",
            "GRANT engram_app TO engram_runtime_fixture_app WITH INHERIT FALSE",
        ),
        (
            "GRANT engram_app TO engram_runtime_fixture_app WITH SET FALSE",
            "GRANT engram_app TO engram_runtime_fixture_app WITH SET TRUE",
        ),
        (
            "GRANT engram_readonly TO engram_runtime_fixture_app",
            "REVOKE engram_readonly FROM engram_runtime_fixture_app",
        ),
        (
            "GRANT SELECT ON engram.tenants TO engram_runtime_fixture_app",
            "REVOKE SELECT ON engram.tenants FROM engram_runtime_fixture_app",
        ),
        (
            "ALTER ROLE engram_runtime_fixture_app SET work_mem='4MB'",
            "ALTER ROLE engram_runtime_fixture_app RESET ALL",
        ),
        (
            "GRANT CONNECT ON DATABASE postgres TO engram_app",
            "REVOKE CONNECT ON DATABASE postgres FROM engram_app",
        ),
    ] {
        admin.batch_execute(change).await.unwrap();
        let result = invoke(&command, &private);
        let valid = admin
            .query_one("SELECT engram_meta.homewalk_runtime_logins_valid()", &[])
            .await
            .unwrap()
            .get::<_, bool>(0);
        admin.batch_execute(restore).await.unwrap();
        refusal(&result, "CONFLICT", false);
        assert!(!valid, "health must refuse drift: {change}");
        assert_eq!(
            invoke(&command, &private).stdout,
            first.stdout,
            "exact restoration should restore the retained identity: {restore}"
        );
    }
    let other = connect(&secrets[2].replace("/engram", "/postgres")).await;
    other.batch_execute("CREATE TABLE public.fixture_runtime_foreign(id integer); ALTER TABLE public.fixture_runtime_foreign OWNER TO engram_app").await.unwrap();
    let foreign = invoke(&command, &private);
    other
        .batch_execute("DROP TABLE public.fixture_runtime_foreign")
        .await
        .unwrap();
    refusal(&foreign, "CONFLICT", false);
    assert_eq!(invoke(&command, &private).stdout, first.stdout);
    let app = connect(&secrets[3]).await;
    let receiver = connect(&secrets[4]).await;
    for runtime in [&app, &receiver] {
        assert!(runtime
            .query("SELECT * FROM engram_meta.homewalk_runtime_logins", &[])
            .await
            .is_err());
        assert!(runtime
            .query("SELECT engram_meta.homewalk_runtime_logins_valid()", &[])
            .await
            .is_err());
    }
    assert!(admin
        .batch_execute(
            "UPDATE engram_meta.homewalk_runtime_logins SET request_sha256=request_sha256"
        )
        .await
        .is_err());
    assert!(admin
        .batch_execute("DELETE FROM engram_meta.homewalk_runtime_logins")
        .await
        .is_err());
    assert!(admin
        .batch_execute("TRUNCATE engram_meta.homewalk_runtime_logins")
        .await
        .is_err());
    admin
        .batch_execute(
            "ALTER ROLE engram_runtime_fixture_app PASSWORD 'synthetic-different-password'",
        )
        .await
        .unwrap();
    refusal(&invoke(&command, &private), "CONFLICT", false);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual public operator through owned disposable PostgreSQL"]
async fn public_runtime_logins_refuse_replaced_membership_identity() {
    let (_files, admin, command, secrets) = credential_pair().await;
    let private: Vec<&str> = secrets.iter().map(String::as_str).collect();
    assert!(invoke(&command, &private).status.success());
    admin
        .batch_execute(
            "REVOKE engram_app FROM engram_runtime_fixture_app;
        GRANT engram_app TO engram_runtime_fixture_app WITH ADMIN FALSE,INHERIT FALSE,SET TRUE",
        )
        .await
        .unwrap();
    refusal(&invoke(&command, &private), "CONFLICT", false);
    assert!(!admin
        .query_one("SELECT engram_meta.homewalk_runtime_logins_valid()", &[])
        .await
        .unwrap()
        .get::<_, bool>(0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual public operator through owned disposable PostgreSQL with trust HBA"]
async fn public_runtime_logins_never_report_success_when_loaded_hba_accepts_wrong_passwords() {
    let (_files, admin, command, secrets) = credential_pair().await;
    let private: Vec<&str> = secrets.iter().map(String::as_str).collect();
    refusal(&invoke(&command, &private), "OUTCOME_UNKNOWN", true);
    let id = admin
        .query_one(
            "SELECT provisioning_id FROM engram_meta.homewalk_runtime_logins",
            &[],
        )
        .await
        .unwrap()
        .get::<_, Uuid>(0);
    // Commit has happened; repeats remain ambiguous until the administrator
    // configures actual password authentication. No password rotation occurs.
    refusal(&invoke(&command, &private), "OUTCOME_UNKNOWN", true);
    assert_eq!(
        admin
            .query_one(
                "SELECT provisioning_id FROM engram_meta.homewalk_runtime_logins",
                &[]
            )
            .await
            .unwrap()
            .get::<_, Uuid>(0),
        id
    );
    let mut wrong: tokio_postgres::Config = secrets[3].parse().unwrap();
    wrong.password("deliberately-wrong-synthetic-password");
    let (client, connection) = wrong.connect(NoTls).await.unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    assert!(client
        .query_one("SELECT current_user=session_user", &[])
        .await
        .unwrap()
        .get::<_, bool>(0));
}
