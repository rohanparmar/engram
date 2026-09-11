//! Fresh public Python processes against real configured native Hub admission.
//! The dropped response is injected only after the actual router has committed.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    middleware::{self, Next},
    response::Response,
    Router,
};
use engram_core::proto::{
    EngramErrorCode, HomewalkFailureReason, HomewalkImportPhase, HomewalkImportReceipt, Scope,
};
use engram_hub::{homewalk::admission::NativeImportOwner, http::homewalk};
use prost::Message;
use tokio::sync::Mutex;
use uuid::Uuid;

// Shared setup modules intentionally expose helpers used by several independent
// integration targets; this target uses only the real native import composition.
#[allow(
    dead_code,
    reason = "shared native fixture also serves other integration targets"
)]
#[path = "homewalk/native_import_fixture.rs"]
mod fixture;
#[allow(
    dead_code,
    reason = "shared consent fixture also serves other integration targets"
)]
#[path = "homewalk/current_consent_setup.rs"]
mod setup;

const KEY: &str = "fresh-python-native-import-permanent-key";
#[derive(Default)]
struct Observed {
    posts: Vec<(String, Vec<u8>)>,
    committed_receipt: Option<Vec<u8>>,
}
#[derive(Clone)]
struct Boundary {
    drop_first_success: Arc<AtomicBool>,
    observed: Arc<Mutex<Observed>>,
}
async fn observe(State(boundary): State<Boundary>, request: Request, next: Next) -> Response {
    let is_post = request.method() == axum::http::Method::POST;
    let request = if is_post {
        let (parts, body) = request.into_parts();
        let key = parts.headers["idempotency-key"]
            .to_str()
            .unwrap()
            .to_owned();
        let bytes = to_bytes(body, 1_048_576).await.unwrap();
        boundary
            .observed
            .lock()
            .await
            .posts
            .push((key, bytes.to_vec()));
        Request::from_parts(parts, Body::from(bytes))
    } else {
        request
    };
    let response = next.run(request).await;
    if is_post
        && response.status() == 200
        && boundary.drop_first_success.swap(false, Ordering::SeqCst)
    {
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, 1_048_576).await.unwrap();
        assert!(!bytes.is_empty());
        boundary.observed.lock().await.committed_receipt = Some(bytes.to_vec());
        // A real owner response exists, but none of its receipt bytes reach the client.
        Response::from_parts(
            parts,
            Body::from_stream(tokio_stream::iter([Err::<axum::body::Bytes, _>(
                std::io::Error::other("injected lost response"),
            )])),
        )
    } else {
        response
    }
}
struct Server {
    base: String,
    task: tokio::task::JoinHandle<()>,
}
impl Server {
    async fn start(app: Router) -> Self {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { base, task }
    }
    async fn stop(mut self) {
        self.task.abort();
        assert!((&mut self.task).await.unwrap_err().is_cancelled());
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct OwnedChild(Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Cli {
    installation: fixture::Directory,
    executable: PathBuf,
    command: PathBuf,
    scope: PathBuf,
}
impl Cli {
    async fn invoke(
        &self,
        base: &str,
        secret: &str,
        import: Option<Uuid>,
    ) -> (bool, Vec<u8>, Vec<u8>) {
        let (base, secret) = (base.to_owned(), secret.to_owned());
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
            )
        })
        .await
        .unwrap()
    }
}
fn install_cli() -> Cli {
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
) -> (bool, Vec<u8>, Vec<u8>) {
    let mut command = Command::new(executable);
    command
        .current_dir(directory)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .args([
            if import.is_some() {
                "receipt"
            } else {
                "submit"
            },
            "--api",
            base,
            "--command",
        ])
        .arg(command_file)
        .arg("--scope")
        .arg(scope);
    if let Some(id) = import {
        command.args(["--import", &id.to_string()]);
    } else {
        command.args(["--key", KEY]);
    }
    let mut child = OwnedChild(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut input = child.0.stdin.take().unwrap();
    input.write_all(secret.as_bytes()).unwrap();
    input.write_all(b"\n").unwrap();
    drop(input);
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
    for bytes in [&stdout, &stderr] {
        assert!(
            !bytes
                .windows(secret.len())
                .any(|part| part == secret.as_bytes()),
            "capability must never appear in CLI output"
        );
    }
    (status.success(), stdout, stderr)
}
fn remote_refusal(output: &(bool, Vec<u8>, Vec<u8>), status: u16) {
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
async fn inventory(admin: &tokio_postgres::Client) -> Vec<(String, Vec<String>)> {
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

#[allow(
    clippy::too_many_lines,
    reason = "keep committed lost-response replay, exact receipts and actual authority transitions in one ordered fixture"
)]
#[tokio::test]
#[ignore = "actual configured Hub and fresh Python CLI through disposable PostgreSQL"]
async fn native_import_python_cli_reconciles_lost_response_and_current_authority() {
    let cli = tokio::task::spawn_blocking(install_cli).await.unwrap();
    let all = fixture::fixture();
    let fixture::Prepared {
        store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare(&all).await;
    let context = fixture::context(&all);
    let owner = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let store = Arc::new(Mutex::new(store));
    let boundary = Boundary {
        drop_first_success: Arc::new(AtomicBool::new(true)),
        observed: Arc::new(Mutex::new(Observed::default())),
    };
    let app = homewalk::router_with_native_import(Arc::clone(&store), fixture::profile(), owner)
        .layer(middleware::from_fn_with_state(boundary.clone(), observe));
    let server = Server::start(app.clone()).await;
    let wire = request.encode_to_vec();
    std::fs::write(&cli.command, &wire).unwrap();
    std::fs::write(
        &cli.scope,
        Scope {
            tenant_id: context.tenant_id().as_bytes().to_vec(),
            site_id: context.site_id().as_bytes().to_vec(),
            purpose: context.purpose().into(),
            privacy_class: context.privacy_class() as i32,
            ..Scope::default()
        }
        .encode_to_vec(),
    )
    .unwrap();
    let secret = grants[2].secret().expose_header();
    let lost = cli.invoke(&server.base, &secret, None).await;
    assert!(!lost.0);
    assert!(lost.1.is_empty());
    let error: serde_json::Value = serde_json::from_slice(&lost.2).unwrap();
    assert_eq!(error["error"]["outcome_unknown"], true);
    assert!(
        ["INVALID_RESPONSE", "NETWORK_ERROR"].contains(&error["error"]["code"].as_str().unwrap())
    );
    let exact = boundary
        .observed
        .lock()
        .await
        .committed_receipt
        .clone()
        .expect("actual owner committed before injected loss");
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.verified_evidence_ids.len(), 11);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let committed = inventory(&admin).await;
    // Restart the TCP listener; keep actual configured owner state. This is not a DB/process restart.
    server.stop().await;
    let server = Server::start(app).await;
    for selected in [None, Some(import), None] {
        let output = cli.invoke(&server.base, &secret, selected).await;
        assert!(output.0, "fresh client must recover exact retained receipt");
        assert!(output.2.is_empty());
        assert_eq!(output.1, exact);
        assert_eq!(inventory(&admin).await, committed);
    }
    {
        let observed = boundary.observed.lock().await;
        assert_eq!(
            observed.posts.len(),
            3,
            "client must not silently retry an ambiguous request"
        );
        assert!(observed
            .posts
            .iter()
            .all(|(key, body)| key == KEY && body == &wire));
    }
    let mut changed = request.clone();
    changed
        .import_request
        .as_mut()
        .unwrap()
        .source_session_id
        .push_str("-changed");
    std::fs::write(&cli.command, changed.encode_to_vec()).unwrap();
    remote_refusal(&cli.invoke(&server.base, &secret, None).await, 409);
    std::fs::write(&cli.command, &wire).unwrap();
    remote_refusal(
        &cli.invoke(&server.base, &grants[1].secret().expose_header(), None)
            .await,
        403,
    );
    assert_eq!(inventory(&admin).await, committed);
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    withdrawal
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let withdrawn = inventory(&admin).await;
    remote_refusal(&cli.invoke(&server.base, &secret, None).await, 403);
    let historical = cli.invoke(&server.base, &secret, Some(import)).await;
    assert!(historical.0);
    assert!(historical.2.is_empty());
    assert_eq!(historical.1, exact);
    assert_eq!(inventory(&admin).await, withdrawn);
    store
        .lock()
        .await
        .revoke(grants[2].grant_id())
        .await
        .unwrap();
    let revoked = inventory(&admin).await;
    remote_refusal(&cli.invoke(&server.base, &secret, Some(import)).await, 403);
    assert_eq!(inventory(&admin).await, revoked);
    server.stop().await;
}
