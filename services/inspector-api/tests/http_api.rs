use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use ed25519_dalek::SigningKey;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, PrivacyClass,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use prost::Message;
use prost_types::Timestamp;
use serde_json::Value;

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const MATCH_TIME: u64 = 1_700_000_000_000_000_101;
const SOURCE_SEQUENCE: u64 = 9_007_199_254_740_993;
const EVIDENCE_CAPABILITY: &str = "local-inspector-evidence-capability-0123456789";
const MCAP_SHA256: [u8; 32] = [
    0x24, 0xca, 0x1e, 0x65, 0xa0, 0x61, 0x64, 0xe3, 0xaf, 0x1b, 0x49, 0xf8, 0x6b, 0xf2, 0xad, 0x85,
    0x18, 0x88, 0x91, 0x58, 0x82, 0xa1, 0x34, 0xb3, 0xfa, 0x3c, 0x14, 0x0d, 0x39, 0x7e, 0x91, 0x87,
];
const TEST_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

#[test]
fn localhost_http_tracer_accepts_deduplicates_lists_and_resolves_exact_evidence() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let database = TestDatabase::new();
    let manifest = TestManifest::new();
    let server = Server::start(
        database.path(),
        &repo.join("adapters/mcap/fixtures"),
        manifest.path(),
    );
    let event_wire = supported_event_wire();

    let health = server.request("GET", "/healthz", &[]);
    assert_eq!(health.status, 200);
    assert_eq!(health.json, serde_json::json!({"status": "ok"}));
    assert!(health.headers.contains("access-control-allow-origin: *"));

    let accepted = server.request("POST", "/v1/events:append", &event_wire);
    assert_eq!(accepted.status, 200);
    assert_eq!(
        accepted.json,
        serde_json::json!({
            "admission_scope": "LOCAL_DEVELOPMENT_ONLY",
            "status": "ACCEPTED"
        })
    );

    let duplicate = server.request("POST", "/v1/events:append", &event_wire);
    assert_eq!(duplicate.status, 200);
    assert_eq!(
        duplicate.json,
        serde_json::json!({
            "admission_scope": "LOCAL_DEVELOPMENT_ONLY",
            "status": "DUPLICATE"
        })
    );

    let events = server.request(
        "GET",
        "/v1/events?robot_id=01989abc-0000-7000-8000-000000000005&boot_id=01989abc-0000-7000-8000-000000000006",
        &[],
    );
    assert_eq!(events.status, 200);
    assert_eq!(
        events.json["events"][0]["event_id"],
        "01989abc-0000-7000-8000-000000000001"
    );
    assert_eq!(
        events.json["events"][0]["admission_scope"],
        "LOCAL_DEVELOPMENT_ONLY"
    );
    assert_eq!(
        events.json["events"][0]["source_sequence"],
        "9007199254740993"
    );
    assert_eq!(
        events.json["events"][0]["observed_at_ns"],
        "1785853800123456789"
    );
    assert_eq!(
        events.json["events"][0]["signature"]["algorithm"],
        "Ed25519"
    );
    assert_eq!(
        events.json["events"][0]["evidence_refs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(events.json["next_after_sequence"], "9007199254740993");

    let after = server.request(
        "GET",
        "/v1/events?robot_id=01989abc-0000-7000-8000-000000000005&boot_id=01989abc-0000-7000-8000-000000000006&after_sequence=9007199254740993",
        &[],
    );
    assert_eq!(after.status, 200);
    assert_eq!(after.json["events"], serde_json::json!([]));
    assert_eq!(after.json["next_after_sequence"], "9007199254740993");

    let removed_manual_lookup = server.request(
        "GET",
        "/v1/evidence/lookup?file=synthetic-two-channel.mcap&log_time_ns=1700000000000000101",
        &[],
    );
    assert_eq!(removed_manual_lookup.status, 404);

    assert_event_evidence(&server);
}

fn assert_event_evidence(server: &Server) {
    let path = "/v1/events/01989abc-0000-7000-8000-000000000001/evidence/0";
    let denied = server.request("GET", path, &[]);
    assert_eq!(denied.status, 403);
    assert_eq!(
        denied.json["error"]["code"],
        "ENGRAM_EVIDENCE_ACCESS_DENIED"
    );
    assert!(denied.headers.contains("cache-control: no-store"));
    assert!(denied
        .headers
        .contains("vary: x-engram-evidence-capability"));
    let denied_unknown = server.request(
        "GET",
        "/v1/events/01989abc-0000-7000-8000-0000000000ff/evidence/0",
        &[],
    );
    assert_eq!(denied_unknown.status, 403);
    assert_eq!(denied_unknown.json["error"], denied.json["error"]);

    let wrong_capability = server.request_with_headers(
        "GET",
        path,
        &[],
        &[(
            "X-Engram-Evidence-Capability",
            "wrong-local-evidence-capability-0123456789",
        )],
    );
    assert_eq!(wrong_capability.status, 403);

    let evidence = server.request_with_evidence_capability("GET", path, &[]);
    assert_eq!(evidence.status, 200);
    assert!(evidence.headers.contains("cache-control: no-store"));
    assert!(evidence
        .headers
        .contains("vary: x-engram-evidence-capability"));
    assert_eq!(
        evidence.json["event_id"],
        "01989abc-0000-7000-8000-000000000001"
    );
    assert_eq!(evidence.json["reference_ordinal"], "0");
    assert_eq!(
        evidence.json["evidence_id"],
        "01989abc-0000-7000-8000-000000000009"
    );
    assert_eq!(evidence.json["file_bytes"], "857");
    assert_eq!(
        evidence.json["content_sha256"],
        "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187"
    );
    assert_eq!(evidence.json["topic"], "/camera/front/raw");
    assert_eq!(
        evidence.json["selection"]["start_time_ns"],
        MATCH_TIME.to_string()
    );
    assert!(evidence.json["selection"]["end_time_exclusive_ns"].is_null());
    assert!(evidence.json["selection"]["frame_start"].is_null());
    assert!(evidence.json["selection"]["frame_end_exclusive"].is_null());
    assert_eq!(evidence.json["messages"].as_array().unwrap().len(), 2);
    assert_eq!(evidence.json["messages"][0]["message_ordinal"], "0");
    assert_eq!(evidence.json["messages"][1]["message_ordinal"], "2");
    assert_eq!(
        evidence.json["messages"][1]["publish_time_ns"],
        "1700000000000000102"
    );

    let missing_event = server.request_with_evidence_capability(
        "GET",
        "/v1/events/01989abc-0000-7000-8000-0000000000ff/evidence/0",
        &[],
    );
    assert_eq!(missing_event.status, 404);
    let missing_reference = server.request_with_evidence_capability(
        "GET",
        "/v1/events/01989abc-0000-7000-8000-000000000001/evidence/1",
        &[],
    );
    assert_eq!(missing_reference.status, 404);
    let invalid_ordinal = server.request_with_evidence_capability(
        "GET",
        "/v1/events/01989abc-0000-7000-8000-000000000001/evidence/00",
        &[],
    );
    assert_eq!(invalid_ordinal.status, 400);

    let conflicting_wire = conflicting_parent_event_wire();
    let accepted = server.request("POST", "/v1/events:append", &conflicting_wire);
    assert_eq!(accepted.status, 200);
    assert_eq!(accepted.json["status"], "ACCEPTED");
    let conflict = server.request_with_evidence_capability(
        "GET",
        "/v1/events/01989abc-0000-7000-8000-000000000011/evidence/0",
        &[],
    );
    assert_eq!(conflict.status, 409);
    assert_eq!(conflict.json["error"]["code"], "ENGRAM_EVIDENCE_CHANGED");
}

fn supported_event_wire() -> Vec<u8> {
    candidate_event_wire(0x01, SOURCE_SEQUENCE, MCAP_SHA256)
}

fn conflicting_parent_event_wire() -> Vec<u8> {
    candidate_event_wire(0x11, SOURCE_SEQUENCE + 1, [0; 32])
}

fn candidate_event_wire(
    event_id_last_byte: u8,
    source_sequence: u64,
    parent_sha256: [u8; 32],
) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event.event_id[15] = event_id_last_byte;
    event.source_sequence = Some(source_sequence);
    let payload = event.payload.as_mut().unwrap();
    let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    object.kind = EvidenceKind::Mcap as i32;
    "application/mcap".clone_into(&mut object.mime_type);
    object.byte_size = 857;
    object.sha256 = parent_sha256.to_vec();
    object.privacy_class = PrivacyClass::SensitivePersonal as i32;
    payload.value = object.encode_to_vec();
    event.evidence_refs = vec![EvidenceReference {
        evidence_id: event.evidence_refs[0].evidence_id.clone(),
        start_time: Some(timestamp(MATCH_TIME)),
        end_time: None,
        frame_start: None,
        frame_end: None,
        region_2d: None,
        region_3d: None,
        coordinate_frame: String::new(),
        channel_or_topic: "/camera/front/raw".to_owned(),
        transcript_span: String::new(),
        metadata: None,
    }];
    event.content_hash.clear();
    event.signature = None;
    let unsigned = decode_and_validate(
        &event.encode_to_vec(),
        &[evidence_object_schema_registration()],
    )
    .unwrap();
    let key = SigningKey::from_bytes(&TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap();
    sign(&unsigned, &SigningKeyRecord::new(&key, validity))
        .unwrap()
        .wire()
        .to_vec()
}

fn timestamp(value: u64) -> Timestamp {
    Timestamp {
        seconds: i64::try_from(value / 1_000_000_000).unwrap(),
        nanos: i32::try_from(value % 1_000_000_000).unwrap(),
    }
}

struct HttpResponse {
    status: u16,
    headers: String,
    json: Value,
}

struct Server {
    child: Child,
    address: SocketAddr,
}

impl Server {
    fn start(database: &Path, evidence_root: &Path, evidence_catalog: &Path) -> Self {
        let reservation = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = reservation.local_addr().unwrap();
        drop(reservation);

        let child = Command::new(env!("CARGO_BIN_EXE_engram-http"))
            .args(["--listen", &address.to_string(), "--database"])
            .arg(database)
            .arg("--evidence-root")
            .arg(evidence_root)
            .arg("--evidence-catalog")
            .arg(evidence_catalog)
            .env("ENGRAM_LOCAL_EVIDENCE_CAPABILITY", EVIDENCE_CAPABILITY)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let server = Self { child, address };

        for _ in 0..100 {
            if TcpStream::connect(address).is_ok() {
                return server;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("engram-http did not listen on {address}");
    }

    fn request(&self, method: &str, path: &str, body: &[u8]) -> HttpResponse {
        self.request_with_headers(method, path, body, &[])
    }

    fn request_with_evidence_capability(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
    ) -> HttpResponse {
        self.request_with_headers(
            method,
            path,
            body,
            &[("X-Engram-Evidence-Capability", EVIDENCE_CAPABILITY)],
        )
    }

    fn request_with_headers(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        extra_headers: &[(&str, &str)],
    ) -> HttpResponse {
        let mut stream = TcpStream::connect(self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-protobuf\r\n",
            self.address
        )
        .unwrap();
        for (name, value) in extra_headers {
            write!(stream, "{name}: {value}\r\n").unwrap();
        }
        write!(
            stream,
            "Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(body).unwrap();

        let mut wire = Vec::new();
        stream.read_to_end(&mut wire).unwrap();
        let split = wire
            .windows(4)
            .position(|part| part == b"\r\n\r\n")
            .unwrap();
        let headers = String::from_utf8(wire[..split].to_vec())
            .unwrap()
            .to_ascii_lowercase();
        let status = headers
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let json = serde_json::from_slice(&wire[split + 4..]).unwrap();
        HttpResponse {
            status,
            headers,
            json,
        }
    }
}

struct TestManifest(PathBuf);

impl TestManifest {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "engram-http-evidence-manifest-{}-{id}.json",
            std::process::id()
        ));
        fs::write(
            &path,
            serde_json::to_vec_pretty(&serde_json::json!({
                "profile": "engram.local-evidence-catalog/v0",
                "root_id": "fixture-root",
                "tenant_id": "01989abc-0000-7000-8000-000000000002",
                "site_id": "01989abc-0000-7000-8000-000000000003",
                "actor_id": "01989abc-0000-7000-8000-000000000004",
                "purpose": "local-inspection",
                "entries": [{
                    "evidence_id": "01989abc-0000-7000-8000-000000000009",
                    "relative_path": "synthetic-two-channel.mcap",
                    "content_sha256": "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
                    "privacy_class": "SENSITIVE_PERSONAL"
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestManifest {
    fn drop(&mut self) {
        if std::env::var_os("ENGRAM_TEST_PRESERVE_ARTIFACTS").is_some() {
            return;
        }
        let _ = fs::remove_file(&self.0);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct TestDatabase(PathBuf);

impl TestDatabase {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("engram-http-{}-{id}.sqlite", std::process::id())))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        if std::env::var_os("ENGRAM_TEST_PRESERVE_ARTIFACTS").is_some() {
            return;
        }
        for suffix in ["", "-shm", "-wal"] {
            let _ = fs::remove_file(format!("{}{suffix}", self.0.display()));
        }
    }
}
