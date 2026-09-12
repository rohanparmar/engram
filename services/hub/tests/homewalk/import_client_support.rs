//! Shared installed public CLI and persistence oracles; no receiving implementation.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use engram_core::proto::{EngramErrorCode, HomewalkFailureReason};
use uuid::Uuid;

use super::fixture;

pub(super) const KEY: &str = "fresh-python-native-import-permanent-key";

struct OwnedChild(Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(super) struct Cli {
    pub(super) installation: fixture::Directory,
    executable: PathBuf,
    pub(super) command: PathBuf,
    pub(super) scope: PathBuf,
}
impl Cli {
    #[allow(
        dead_code,
        reason = "default key is retained by the sibling installed-client acceptance"
    )]
    pub(super) async fn invoke(
        &self,
        base: &str,
        secret: &str,
        import: Option<Uuid>,
    ) -> (bool, Vec<u8>, Vec<u8>) {
        self.invoke_with_key(base, secret, import, KEY).await
    }

    pub(super) async fn invoke_with_key(
        &self,
        base: &str,
        secret: &str,
        import: Option<Uuid>,
        key: &str,
    ) -> (bool, Vec<u8>, Vec<u8>) {
        self.invoke_operation(
            base,
            secret,
            import,
            key,
            if import.is_some() {
                "receipt"
            } else {
                "submit"
            },
        )
        .await
    }

    pub(super) async fn status(
        &self,
        base: &str,
        secret: &str,
        import: Uuid,
    ) -> (bool, Vec<u8>, Vec<u8>) {
        self.invoke_operation(base, secret, Some(import), KEY, "status")
            .await
    }

    pub(super) async fn invoke_operation(
        &self,
        base: &str,
        secret: &str,
        import: Option<Uuid>,
        key: &str,
        operation: &'static str,
    ) -> (bool, Vec<u8>, Vec<u8>) {
        let (base, secret, key) = (base.to_owned(), secret.to_owned(), key.to_owned());
        let (directory, executable, command, scope) = (
            self.installation.0.clone(),
            self.executable.clone(),
            self.command.clone(),
            self.scope.clone(),
        );
        tokio::task::spawn_blocking(move || {
            run_cli(
                &directory,
                &executable,
                &command,
                &scope,
                &base,
                &secret,
                import,
                &key,
                operation,
            )
        })
        .await
        .unwrap()
    }
}
pub(super) fn install_cli() -> Cli {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory =
        std::env::temp_dir().join(format!("engram-installed-import-cli-{}", Uuid::now_v7()));
    std::fs::create_dir(&directory).unwrap();
    let installation = fixture::Directory(directory);
    let python = std::env::var_os("ENGRAM_IMPORT_CLIENT_PYTHON")
        .unwrap_or_else(|| root.join(".venv/bin/python").into_os_string());
    let uv = std::env::var_os("ENGRAM_NATIVE_IMPORT_UV").unwrap_or_else(|| "uv".into());
    let output = installation.0.join("package");
    checked_setup(
        Command::new(&python)
            .arg(root.join("scripts/build_native_import_client.py"))
            .arg("--output")
            .arg(&output)
            .arg("--uv")
            .arg(&uv),
    );
    let environment = installation.0.join("venv");
    checked_setup(
        Command::new(&uv)
            .args(["venv", "--offline", "--no-config", "--python"])
            .arg(&python)
            .arg(&environment),
    );
    let wheels = std::fs::read_dir(output.join("dist"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "whl"))
        .collect::<Vec<_>>();
    assert_eq!(wheels.len(), 1);
    let mut install = Command::new(&uv);
    install
        .args(["pip", "install", "--offline", "--no-config", "--python"])
        .arg(environment.join("bin/python"));
    if let Some(wheelhouse) = std::env::var_os("ENGRAM_NATIVE_IMPORT_WHEELHOUSE") {
        install.arg("--find-links").arg(wheelhouse);
    }
    install.arg(&wheels[0]);
    checked_setup(&mut install);
    Cli {
        executable: environment.join("bin/engram-import"),
        command: installation.0.join("command.pb"),
        scope: installation.0.join("scope.pb"),
        installation,
    }
}
fn checked_setup(command: &mut Command) {
    let mut child = OwnedChild(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_mins(1);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(
                status.success(),
                "offline isolated package setup must succeed before owner acceptance"
            );
            return;
        }
        assert!(
            Instant::now() < deadline,
            "offline package setup exceeded deadline"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn bounded(reader: impl Read, limit: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes).unwrap();
    assert!(u64::try_from(bytes.len()).unwrap() <= limit);
    bytes
}
#[allow(
    clippy::too_many_arguments,
    reason = "exact installed process inputs and caller-owned command files remain explicit"
)]
fn run_cli(
    directory: &Path,
    executable: &Path,
    command_file: &Path,
    scope: &Path,
    base: &str,
    secret: &str,
    import: Option<Uuid>,
    key: &str,
    operation: &str,
) -> (bool, Vec<u8>, Vec<u8>) {
    let mut command = Command::new(executable);
    command
        .current_dir(directory)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env_remove("ENGRAM_NATIVE_DB_RESTART_DESCRIPTOR")
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .args([operation, "--api", base, "--command"])
        .arg(command_file)
        .arg("--scope")
        .arg(scope);
    if let Some(id) = import {
        command.args(["--import", &id.to_string()]);
    } else {
        command.args(["--key", key]);
    }
    run_private_command(command, secret.as_bytes(), &[secret])
}

pub(super) fn run_private_command(
    mut command: Command,
    input: &[u8],
    secrets: &[&str],
) -> (bool, Vec<u8>, Vec<u8>) {
    let mut child = OwnedChild(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut stdin = child.0.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    stdin.write_all(b"\n").unwrap();
    drop(stdin);
    let stdout = child.0.stdout.take().unwrap();
    let stderr = child.0.stderr.take().unwrap();
    let output = std::thread::spawn(move || bounded(stdout, 1_048_576));
    let errors = std::thread::spawn(move || bounded(stderr, 4096));
    let deadline = Instant::now() + Duration::from_secs(45);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            child.0.kill().unwrap();
            child.0.wait().unwrap();
            let _ = output.join();
            let _ = errors.join();
            panic!("fresh import CLI exceeded bounded deadline");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = output.join().unwrap();
    let stderr = errors.join().unwrap();
    for secret in secrets {
        for bytes in [&stdout, &stderr] {
            assert!(
                !bytes
                    .windows(secret.len())
                    .any(|part| part == secret.as_bytes()),
                "capability must never appear in CLI output"
            );
        }
    }
    (status.success(), stdout, stderr)
}
pub(super) fn remote_refusal(output: &(bool, Vec<u8>, Vec<u8>), status: u16) {
    assert!(!output.0);
    assert!(output.1.is_empty());
    let (code, reason) = match status {
        403 => (
            EngramErrorCode::Unauthorized,
            HomewalkFailureReason::UntrustedSource,
        ),
        409 => (
            EngramErrorCode::HashMismatch,
            HomewalkFailureReason::DigestConflict,
        ),
        _ => panic!("this acceptance oracle only supplies authority/conflict refusals"),
    };
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.2).unwrap(),
        serde_json::json!({"error":{"code":"REMOTE_FAILURE","outcome_unknown":false,"status":status,"failure":{"code":code as i32,"reason":reason as i32,"retryable":false}}})
    );
}
pub(super) async fn inventory(admin: &tokio_postgres::Client) -> Vec<(String, Vec<String>)> {
    let tables = admin.query("SELECT tablename FROM pg_tables WHERE schemaname='engram' AND tablename<>'homewalk_consent_read_requests' ORDER BY tablename", &[]).await.unwrap();
    let mut result = Vec::new();
    for row in tables {
        let table: String = row.get(0);
        assert!(table
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'));
        let rows = admin.query(&format!("SELECT encode(public.digest(row_to_json(t)::text,'sha256'),'hex') FROM engram.{table} t ORDER BY 1"), &[]).await.unwrap();
        result.push((table, rows.into_iter().map(|row| row.get(0)).collect()));
    }
    result
}

pub(super) async fn assert_status(
    cli: &Cli,
    base: &str,
    secret: &str,
    receipt: &engram_core::proto::HomewalkImportReceipt,
) {
    let output = cli
        .status(base, secret, Uuid::from_slice(&receipt.import_id).unwrap())
        .await;
    assert!(output.0 && output.2.is_empty());
    let actual: serde_json::Value = serde_json::from_slice(&output.1).unwrap();
    assert_eq!(
        actual,
        serde_json::json!({
            "import_id": Uuid::from_slice(&receipt.import_id).unwrap().to_string(),
            "phase": engram_core::proto::HomewalkImportPhase::try_from(receipt.phase).unwrap().as_str_name(),
            "receipt_revision": receipt.receipt_revision.to_string(),
            "counts": {"accepted_event_ids": receipt.accepted_event_ids.len(), "verified_evidence_ids": receipt.verified_evidence_ids.len(), "entity_mappings": receipt.entity_mappings.len(), "claim_ids": receipt.claim_ids.len(), "projection_receipt_ids": receipt.projection_receipt_ids.len()},
            "failure": receipt.failure.as_ref().map(|failure| serde_json::json!({"code": failure.code, "reason": failure.reason, "retryable": failure.retryable})),
        })
    );
}
