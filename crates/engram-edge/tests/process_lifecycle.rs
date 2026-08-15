#![forbid(unsafe_code)]

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use ed25519_dalek::SigningKey;
use engram_append::draft_batch_hash;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    AppendEventsRequest, Compression, EventAppendStatus, EventEnvelope, EvidenceKind,
    EvidenceObject, RequestContext,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_ledger::EdgeLedger;
use prost::Message;
use rusqlite::Connection;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tonic::Request;
use uuid::Uuid;

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PEER_ID: &str = "01989abc-0000-7000-8000-000000000007";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000008";
const PURPOSE: &str = "robot-observation";
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
const EVIDENCE_UPLOAD_CAPABILITY: &str = "local-evidence-upload-capability-0001";
const MCAP_FIXTURE: &[u8] =
    include_bytes!("../../../adapters/mcap/fixtures/synthetic-two-channel.mcap");
const TEST_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];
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
        Self::start_with_adapter(ledger_path, false, None)
    }

    fn start_adapter(ledger_path: &Path) -> Self {
        Self::start_with_adapter(ledger_path, true, None)
    }

    fn start_adapter_with_evidence(ledger_path: &Path, evidence_root: &Path) -> Self {
        Self::start_with_adapter(ledger_path, true, Some(evidence_root))
    }

    fn start_with_adapter(ledger_path: &Path, adapter: bool, evidence_root: Option<&Path>) -> Self {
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
        if let Some(evidence_root) = evidence_root {
            command
                .arg("--hub-endpoint")
                .arg("http://127.0.0.1:9")
                .arg("--sync-peer-id")
                .arg(PEER_ID)
                .arg("--sync-tenant-id")
                .arg(TENANT_ID)
                .arg("--sync-site-id")
                .arg(SITE_ID)
                .arg("--sync-robot-id")
                .arg(ROBOT_ID)
                .arg("--sync-robot-boot-id")
                .arg(ROBOT_BOOT_ID)
                .arg("--sync-evidence-root")
                .arg(evidence_root)
                .arg("--sync-evidence-upload-capability")
                .arg(EVIDENCE_UPLOAD_CAPABILITY)
                .arg("--sync-evidence-upload-origin")
                .arg("http://127.0.0.1:9");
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
async fn local_adapter_atomically_projects_verified_mcap_for_sync() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("edge.sqlite3");
    let evidence_root = directory.path().join("evidence");
    std::fs::create_dir_all(evidence_root.join("objects"))
        .expect("private Evidence object directory is created");
    let object_path = evidence_root.join(format!("objects/{}.mcap", uuid(EVIDENCE_ID)));
    std::fs::write(&object_path, MCAP_FIXTURE)
        .expect("exact local MCAP is written beneath the server-owned root");
    let event_wire = signed_mcap_evidence_event();

    let daemon = RunningDaemon::start_adapter_with_evidence(&ledger_path, &evidence_root);
    let adapter_bind = daemon
        .adapter_bind
        .as_deref()
        .expect("adapter receipt includes bound address");
    assert_eq!(
        append_wire(adapter_bind, &event_wire).await,
        EventAppendStatus::Accepted
    );
    std::fs::remove_file(object_path)
        .expect("accepted local MCAP is removed before exact durable replay");
    assert_eq!(
        append_wire(adapter_bind, &event_wire).await,
        EventAppendStatus::Duplicate
    );
    let (status, _, stderr) = daemon.signal_and_wait("-TERM");
    assert!(status.success(), "stderr: {stderr}");

    let connection = Connection::open(&ledger_path).expect("projected Edge ledger opens");
    let counts = connection
        .query_row(
            "SELECT
                (SELECT count(*) FROM edge_events_v1),
                (SELECT count(*) FROM edge_event_outbox_v1),
                (SELECT count(*) FROM edge_evidence_queue_items_v1)",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .expect("atomic projection counts are readable");
    assert_eq!(counts, (1, 1, 1));
    let descriptor = connection
        .query_row(
            "SELECT local_locator, mime_type, byte_size, sha256
             FROM edge_evidence_queue_items_v1 WHERE evidence_id = ?1",
            [uuid(EVIDENCE_ID).as_bytes()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                ))
            },
        )
        .expect("exact Evidence descriptor is readable");
    assert_eq!(descriptor.0, format!("objects/{}.mcap", uuid(EVIDENCE_ID)));
    assert_eq!(descriptor.1, "application/mcap");
    assert_eq!(descriptor.2, format!("{:020}", MCAP_FIXTURE.len()));
    assert_eq!(descriptor.3, Sha256::digest(MCAP_FIXTURE).as_slice());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_adapter_rejects_unverified_mcap_without_durable_rows() {
    let directory = TempDir::new().expect("temporary directory");
    let ledger_path = directory.path().join("edge.sqlite3");
    let evidence_root = directory.path().join("evidence");
    std::fs::create_dir_all(evidence_root.join("objects"))
        .expect("private Evidence object directory is created");
    let event_wire = signed_mcap_evidence_event();
    let object_path = evidence_root.join(format!("objects/{}.mcap", uuid(EVIDENCE_ID)));

    let daemon = RunningDaemon::start_adapter_with_evidence(&ledger_path, &evidence_root);
    let adapter_bind = daemon
        .adapter_bind
        .as_deref()
        .expect("adapter receipt includes bound address");
    assert_eq!(
        append_wire(adapter_bind, &event_wire).await,
        EventAppendStatus::RetryableError
    );

    std::fs::write(&object_path, b"not the declared MCAP")
        .expect("corrupt local object is written beneath the server-owned root");
    assert_eq!(
        append_wire(adapter_bind, &event_wire).await,
        EventAppendStatus::Rejected
    );
    let (status, _, stderr) = daemon.signal_and_wait("-TERM");
    assert!(status.success(), "stderr: {stderr}");

    let connection = Connection::open(&ledger_path).expect("Edge ledger opens");
    let counts = connection
        .query_row(
            "SELECT
                (SELECT count(*) FROM edge_events_v1),
                (SELECT count(*) FROM edge_event_outbox_v1),
                (SELECT count(*) FROM edge_evidence_queue_items_v1)",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .expect("failed admission counts are readable");
    assert_eq!(counts, (0, 0, 0));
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
    append_wire(address, GOLDEN_WIRE).await
}

#[allow(deprecated)]
async fn append_wire(address: &str, wire: &[u8]) -> EventAppendStatus {
    let mut client = EngramMemoryServiceClient::connect(format!("http://{address}"))
        .await
        .expect("generated client connects to the adapter ingress");
    let event_wires = vec![wire.to_vec()];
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

fn signed_mcap_evidence_event() -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).expect("golden Event decodes");
    event.source_sequence = Some(0);
    let mut evidence = EvidenceObject::decode(
        event
            .payload
            .as_ref()
            .expect("golden payload is present")
            .value
            .as_slice(),
    )
    .expect("golden EvidenceObject decodes");
    evidence.evidence_id = uuid(EVIDENCE_ID).as_bytes().to_vec();
    evidence.site_id.clone_from(&event.site_id);
    evidence.source_actor_id.clone_from(&event.source_actor_id);
    evidence.kind = EvidenceKind::Mcap as i32;
    "engram://fixture/local-mcap".clone_into(&mut evidence.uri);
    "application/mcap".clone_into(&mut evidence.mime_type);
    evidence.byte_size = u64::try_from(MCAP_FIXTURE.len()).expect("fixture size fits u64");
    evidence.sha256 = Sha256::digest(MCAP_FIXTURE).to_vec();
    evidence.encrypted = false;
    evidence.key_reference.clear();
    evidence.privacy_class = event.privacy_class;
    evidence.retention_class = event.retention_class;
    event
        .payload
        .as_mut()
        .expect("golden payload remains present")
        .value = evidence.encode_to_vec();
    event.content_hash.clear();
    event.signature = None;
    let validated = decode_and_validate(
        &event.encode_to_vec(),
        &[evidence_object_schema_registration()],
    )
    .expect("local MCAP EvidenceObject validates before signing");
    let signing_key = SigningKey::from_bytes(&TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)
        .expect("public fixture signing validity is valid");
    sign(&validated, &SigningKeyRecord::new(&signing_key, validity))
        .expect("local MCAP EvidenceObject signs")
        .wire()
        .to_vec()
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
    assert_eq!(health["schema_version"], 3);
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
    assert_eq!(health["artifact_update_hints"]["observed"], false);
    assert_eq!(health["artifact_update_hints"]["generation"], 0);
    assert_eq!(health["artifact_update_hints"]["count"], 0);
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
