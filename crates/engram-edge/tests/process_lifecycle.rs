#![forbid(unsafe_code)]

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use engram_append::draft_batch_hash;
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{AppendEventsRequest, Compression, EventAppendStatus, RequestContext};
use engram_ledger::EdgeLedger;
use rusqlite::Connection;
use serde_json::Value;
use tonic::Request;
use uuid::Uuid;

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "robot-observation";
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> io::Result<Self> {
        for _ in 0..1_000 {
            let sequence = NEXT_TEMPORARY_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "engram-edge-process-test-{}-{sequence}",
                std::process::id()
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique test directory",
        ))
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct RunningDaemon {
    child: Child,
    stdout: BufReader<std::process::ChildStdout>,
    health_bind: String,
    adapter_bind: Option<String>,
}

impl RunningDaemon {
    fn start(ledger_path: &Path) -> Self {
        Self::start_with_adapter(ledger_path, false)
    }

    fn start_adapter(ledger_path: &Path) -> Self {
        Self::start_with_adapter(ledger_path, true)
    }

    fn start_with_adapter(ledger_path: &Path, adapter: bool) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_engramd"));
        command
            .arg("--ledger-path")
            .arg(ledger_path)
            .arg("--health-bind")
            .arg("127.0.0.1:0");
        if adapter {
            command
                .arg("--adapter-grpc-bind")
                .arg("127.0.0.1:0")
                .arg("--adapter-tenant-id")
                .arg(TENANT_ID)
                .arg("--adapter-site-id")
                .arg(SITE_ID)
                .arg("--adapter-principal-id")
                .arg(PRINCIPAL_ID)
                .arg("--adapter-robot-id")
                .arg(ROBOT_ID)
                .arg("--adapter-purpose")
                .arg(PURPOSE)
                .arg("--adapter-local-candidate");
        }
        let mut child = command
            .arg("--json")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("engramd starts");
        let mut stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        let startup = read_json_line(&mut stdout);
        assert_eq!(startup["schema_version"], 1);
        assert_eq!(startup["event"], "engramd_started");
        assert_eq!(startup["state"], "OFFLINE_READY");
        assert_eq!(startup["hub"], "DISCONNECTED");
        assert_eq!(startup["ledger"], "READY");
        let health_bind = startup["health_bind"]
            .as_str()
            .expect("startup receipt has a health address")
            .to_owned();
        let adapter_bind = startup["adapter_grpc_bind"].as_str().map(str::to_owned);
        assert_eq!(adapter_bind.is_some(), adapter);
        if adapter {
            assert_eq!(startup["adapter_admission"], "LOCAL_DEVELOPMENT_ONLY");
        }
        Self {
            child,
            stdout,
            health_bind,
            adapter_bind,
        }
    }

    fn signal_and_wait(mut self, signal: &str) -> (ExitStatus, Value, String) {
        self.send_signal(signal);
        let shutdown = read_json_line(&mut self.stdout);
        let (status, remaining_stdout, stderr) = self.finish_after_signal();
        assert!(remaining_stdout.is_empty());
        (status, shutdown, stderr)
    }

    fn send_signal(&mut self, signal: &str) {
        let signal_status = Command::new("kill")
            .arg(signal)
            .arg(self.child.id().to_string())
            .status()
            .expect("signal command runs");
        assert!(signal_status.success());
    }

    fn finish_after_signal(mut self) -> (ExitStatus, String, String) {
        let status = wait_for_exit(&mut self.child);
        let mut remaining_stdout = String::new();
        self.stdout
            .read_to_string(&mut remaining_stdout)
            .expect("remaining stdout can be read");
        let mut stderr = String::new();
        self.child
            .stderr
            .take()
            .expect("stderr is piped")
            .read_to_string(&mut stderr)
            .expect("stderr can be read");
        (status, remaining_stdout, stderr)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_adapter_append_is_idempotent_and_durable_across_restart() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("edge.sqlite3");

    let daemon = RunningDaemon::start_adapter(&ledger_path);
    let adapter_bind = daemon
        .adapter_bind
        .as_deref()
        .expect("adapter receipt includes bound address");
    assert_eq!(
        append_golden(adapter_bind).await,
        EventAppendStatus::Accepted
    );
    assert_eq!(
        append_golden(adapter_bind).await,
        EventAppendStatus::Duplicate
    );
    let (status, shutdown, stderr) = daemon.signal_and_wait("-TERM");
    assert!(status.success(), "stderr: {stderr}");
    assert_eq!(shutdown["checkpoint"]["busy"], false);

    let restarted = RunningDaemon::start_adapter(&ledger_path);
    let restarted_bind = restarted
        .adapter_bind
        .as_deref()
        .expect("restarted adapter receipt includes bound address");
    assert_eq!(
        append_golden(restarted_bind).await,
        EventAppendStatus::Duplicate
    );
    let (status, _, stderr) = restarted.signal_and_wait("-TERM");
    assert!(status.success(), "stderr: {stderr}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn canceled_adapter_write_is_fenced_before_sigterm_checkpoint() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("edge.sqlite3");
    let mut daemon = RunningDaemon::start_adapter(&ledger_path);
    let adapter_bind = daemon
        .adapter_bind
        .as_deref()
        .expect("adapter receipt includes bound address")
        .to_owned();

    let lock = Connection::open(&ledger_path).expect("test lock opens the Edge ledger");
    lock.execute_batch("BEGIN IMMEDIATE")
        .expect("test holds the SQLite writer lock");
    let request = tokio::spawn(async move { append_golden(&adapter_bind).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!request.is_finished(), "the writer lock stalls the append");
    request.abort();
    assert!(request
        .await
        .expect_err("the request waiter is canceled")
        .is_cancelled());

    daemon.send_signal("-TERM");
    let (status, stdout, stderr) = daemon.finish_after_signal();
    assert!(!status.success());
    assert!(stdout.is_empty(), "no clean shutdown receipt is emitted");
    assert!(stderr.contains("\"code\":\"ADAPTER_DRAIN_TIMED_OUT\""));
    lock.execute_batch("ROLLBACK")
        .expect("test releases the SQLite writer lock");
}

#[allow(deprecated)]
async fn append_golden(address: &str) -> EventAppendStatus {
    let mut client = EngramMemoryServiceClient::connect(format!("http://{address}"))
        .await
        .expect("generated client connects to the adapter ingress");
    let event_wires = vec![GOLDEN_WIRE.to_vec()];
    let message = AppendEventsRequest {
        context: Some(RequestContext {
            principal_id: uuid(PRINCIPAL_ID).as_bytes().to_vec(),
            tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
            site_id: uuid(SITE_ID).as_bytes().to_vec(),
            robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
            purpose: PURPOSE.to_owned(),
            ..RequestContext::default()
        }),
        robot_boot_id: uuid(ROBOT_BOOT_ID).as_bytes().to_vec(),
        events: Vec::new(),
        compression: Compression::None as i32,
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
    };
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "traceparent",
        TRACEPARENT.parse().expect("valid traceparent"),
    );
    let response = client
        .append_events(request)
        .await
        .expect("append request succeeds")
        .into_inner();
    EventAppendStatus::try_from(response.results[0].status).expect("known append status")
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("fixture UUID is valid")
}

impl Drop for RunningDaemon {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[test]
fn daemon_is_offline_ready_and_sigterm_checkpoints_before_successful_exit() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("edge.sqlite3");
    let daemon = RunningDaemon::start(&ledger_path);

    assert_eq!(get_json(&daemon.health_bind, "/live")["status"], "LIVE");
    let ready = get_json(&daemon.health_bind, "/ready");
    assert_eq!(ready["status"], "OFFLINE_READY");
    assert_eq!(ready["ledger"], "READY");
    assert_eq!(ready["hub"], "DISCONNECTED");

    let health = get_json(&daemon.health_bind, "/health");
    assert_eq!(health["schema_version"], 2);
    assert_eq!(health["status"], "OFFLINE_READY");
    assert_eq!(health["degraded_mode"], "OFFLINE_READY");
    assert_eq!(health["transition_generation"], 3);
    assert_eq!(health["reasons"][0]["code"], "HUB_DISCONNECTED");
    assert_eq!(
        health["reasons"][0]["recovery_condition"],
        "RESTORE_AUTHENTICATED_HUB"
    );
    assert_eq!(
        health["operational_envelope"]["durable_capture"],
        "NO_ADDITIONAL_RESTRICTION"
    );
    assert_eq!(
        health["operational_envelope"]["protected_actions"],
        "NOT_CONFIGURED"
    );
    assert_eq!(health["components"]["ledger"], "READY");
    assert_eq!(health["components"]["event_outbox"], "READY");
    assert_eq!(health["components"]["evidence_queue"], "READY");
    assert_eq!(health["components"]["hub"], "DISCONNECTED");
    assert_eq!(health["components"]["sync_client"], "UNAVAILABLE");
    assert_eq!(health["components"]["query_cache"], "NOT_REQUIRED");
    assert_eq!(health["components"]["policy_runtime"], "NOT_REQUIRED");
    assert_eq!(health["components"]["authority"], "NOT_REQUIRED");
    assert_eq!(health["components"]["required_models"], "NOT_REQUIRED");
    assert_eq!(health["components"]["calibration"], "NOT_REQUIRED");
    assert_eq!(health["components"]["required_evidence"], "NOT_REQUIRED");
    assert_eq!(health["components"]["clock"], "NOT_REQUIRED");
    assert_eq!(health["components"]["required_sensors"], "NOT_REQUIRED");

    let version = get_json(&daemon.health_bind, "/version");
    assert_eq!(version["release_version"], "0.1.0-dev.0");
    assert_eq!(health["version"], version);
    assert!(health["version"]["model_versions"].is_array());
    assert!(health["version"]["policy_versions"].is_array());

    let (metric_headers, metrics) = get_response(&daemon.health_bind, "/metrics");
    assert!(metric_headers
        .lines()
        .any(|line| line
            .eq_ignore_ascii_case("content-type: text/plain; version=0.0.4; charset=utf-8")));
    assert!(metrics.contains("engram_edge_ready 1\n"));
    assert!(metrics.contains("engram_edge_queues_ready 1\n"));
    assert!(metrics.contains("engram_edge_hub_connected 0\n"));
    assert!(metrics.contains("engram_edge_degraded_transitions_total 3\n"));
    assert!(metrics.contains("engram_edge_degraded_mode{mode=\"OFFLINE_READY\"} 1\n"));
    assert!(metrics.contains("engram_edge_degraded_mode{mode=\"NORMAL\"} 0\n"));
    assert!(metrics.contains("engram_edge_degraded_reason{reason=\"HUB_DISCONNECTED\"} 1\n"));
    assert!(metrics.contains("engram_edge_degraded_reason{reason=\"POLICY_STALE\"} 0\n"));
    assert!(metrics.contains("engram_edge_queue_pressure{level=\"UNKNOWN\"} 1\n"));
    assert!(metrics.contains("engram_edge_storage_pressure{level=\"UNKNOWN\"} 1\n"));

    let (status, shutdown, stderr) = daemon.signal_and_wait("-TERM");
    assert!(status.success(), "stderr: {stderr}");
    assert_eq!(shutdown["schema_version"], 1);
    assert_eq!(shutdown["event"], "engramd_stopped");
    assert_eq!(shutdown["state"], "STOPPED");
    assert_eq!(shutdown["checkpoint"]["mode"], "PASSIVE");
    assert_eq!(shutdown["checkpoint"]["busy"], false);
    assert_eq!(shutdown["health_drain"], "COMPLETE");
    assert!(shutdown["checkpoint"]["log_frames"].is_u64());
    assert!(shutdown["checkpoint"]["checkpointed_frames"].is_u64());
    assert!(stderr.is_empty());
    assert!(ledger_path.is_file());
    let reopened = EdgeLedger::open(&ledger_path).expect("stopped ledger reopens");
    let post_shutdown = reopened
        .checkpoint_passive()
        .expect("reopened ledger checkpoints");
    assert!(!post_shutdown.busy);
    assert_eq!(post_shutdown.checkpointed_frames, post_shutdown.log_frames);
}

#[test]
fn sigterm_bounds_a_long_lived_health_connection_before_checkpointing() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("edge.sqlite3");
    let daemon = RunningDaemon::start(&ledger_path);
    let mut held_connection =
        TcpStream::connect(&daemon.health_bind).expect("health connection opens");
    held_connection
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n")
        .expect("incomplete request is written");

    let started = Instant::now();
    let (status, shutdown, stderr) = daemon.signal_and_wait("-TERM");

    assert!(status.success(), "stderr: {stderr}");
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(shutdown["event"], "engramd_stopped");
    assert_eq!(shutdown["health_drain"], "TIMED_OUT");
    assert_eq!(shutdown["checkpoint"]["busy"], false);
    drop(held_connection);
    let reopened = EdgeLedger::open(&ledger_path).expect("timed-out drain ledger reopens");
    let post_shutdown = reopened
        .checkpoint_passive()
        .expect("timed-out drain ledger checkpoints");
    assert!(!post_shutdown.busy);
    assert_eq!(post_shutdown.checkpointed_frames, post_shutdown.log_frames);
}

#[test]
fn sigint_uses_the_same_graceful_checkpoint_path() {
    let directory = TempDir::new().expect("temporary directory");
    let daemon = RunningDaemon::start(&directory.path().join("edge.sqlite3"));

    let (status, shutdown, stderr) = daemon.signal_and_wait("-INT");

    assert!(status.success(), "stderr: {stderr}");
    assert_eq!(shutdown["event"], "engramd_stopped");
    assert_eq!(shutdown["checkpoint"]["mode"], "PASSIVE");
    assert!(stderr.is_empty());
}

#[test]
fn readiness_exec_probe_accepts_only_the_exact_offline_ready_receipt() {
    let directory = TempDir::new().expect("temporary directory");
    let daemon = RunningDaemon::start(&directory.path().join("edge.sqlite3"));

    let output = Command::new(env!("CARGO_BIN_EXE_engramd"))
        .arg("--check-ready")
        .arg(&daemon.health_bind)
        .arg("--json")
        .output()
        .expect("readiness probe runs");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let receipt: Value = serde_json::from_slice(&output.stdout).expect("JSON probe receipt");
    assert_eq!(receipt["schema_version"], 1);
    assert_eq!(receipt["event"], "engramd_readiness_checked");
    assert_eq!(receipt["status"], "OFFLINE_READY");
    assert_eq!(receipt["ledger"], "READY");
    assert_eq!(receipt["hub"], "DISCONNECTED");

    let (status, _, stderr) = daemon.signal_and_wait("-TERM");
    assert!(status.success(), "stderr: {stderr}");
}

#[test]
fn readiness_exec_probe_rejects_non_loopback_without_echoing_it() {
    let output = Command::new(env!("CARGO_BIN_EXE_engramd"))
        .arg("--check-ready")
        .arg("192.0.2.44:8088")
        .arg("--json")
        .output()
        .expect("readiness probe runs");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let receipt: Value = serde_json::from_slice(&output.stderr).expect("JSON failure receipt");
    assert_eq!(receipt["event"], "engramd_failed");
    assert_eq!(receipt["code"], "READINESS_CHECK_FAILED");
    assert!(!String::from_utf8(output.stderr)
        .expect("UTF-8 stderr")
        .contains("192.0.2.44"));
}

#[test]
fn invalid_or_non_loopback_configuration_fails_closed_without_path_disclosure() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("private-ledger-name.sqlite3");
    let output = Command::new(env!("CARGO_BIN_EXE_engramd"))
        .arg("--ledger-path")
        .arg(&ledger_path)
        .arg("--health-bind")
        .arg("0.0.0.0:8080")
        .arg("--json")
        .output()
        .expect("engramd runs");

    assert!(!output.status.success());
    let stderr: Value = serde_json::from_slice(&output.stderr).expect("JSON failure receipt");
    assert_eq!(stderr["event"], "engramd_failed");
    assert_eq!(stderr["code"], "INVALID_CONFIG");
    let diagnostic = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(!diagnostic.contains("private-ledger-name"));
    assert!(!ledger_path.exists());
}

#[test]
fn ledger_open_failure_is_redacted() {
    let directory = TempDir::new().expect("temporary directory");
    let output = Command::new(env!("CARGO_BIN_EXE_engramd"))
        .arg("--ledger-path")
        .arg(directory.path())
        .arg("--health-bind")
        .arg("127.0.0.1:0")
        .arg("--json")
        .output()
        .expect("engramd runs");

    assert!(!output.status.success());
    let stderr: Value = serde_json::from_slice(&output.stderr).expect("JSON failure receipt");
    assert_eq!(stderr["event"], "engramd_failed");
    assert_eq!(stderr["code"], "LEDGER_OPEN_FAILED");
    assert!(!String::from_utf8(output.stderr)
        .expect("UTF-8 stderr")
        .contains(directory.path().to_string_lossy().as_ref()));
}

fn read_json_line(reader: &mut BufReader<std::process::ChildStdout>) -> Value {
    let mut line = String::new();
    reader.read_line(&mut line).expect("receipt can be read");
    assert!(!line.is_empty(), "daemon closed stdout before a receipt");
    serde_json::from_str(&line).expect("receipt is JSON")
}

fn get_json(address: &str, path: &str) -> Value {
    let (headers, body) = get_response(address, path);
    assert!(headers
        .lines()
        .any(|line| line.eq_ignore_ascii_case("content-type: application/json")));
    serde_json::from_str(&body).expect("response body is JSON")
}

fn get_response(address: &str, path: &str) -> (String, String) {
    let deadline = Instant::now() + WAIT_LIMIT;
    loop {
        match TcpStream::connect(address) {
            Ok(mut stream) => {
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("read timeout is set");
                write!(
                    stream,
                    "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
                )
                .expect("request is written");
                let mut response = String::new();
                stream
                    .read_to_string(&mut response)
                    .expect("response can be read");
                let (headers, body) = response.split_once("\r\n\r\n").expect("HTTP response");
                assert!(headers.starts_with("HTTP/1.1 200 OK"), "{headers}");
                return (headers.to_owned(), body.to_owned());
            }
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Err(error) => panic!("health endpoint unavailable: {error}"),
        }
    }
}

fn wait_for_exit(child: &mut Child) -> ExitStatus {
    let deadline = Instant::now() + WAIT_LIMIT;
    loop {
        if let Some(status) = child.try_wait().expect("daemon status is available") {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "daemon did not stop after signal"
        );
        thread::sleep(Duration::from_millis(20));
    }
}
