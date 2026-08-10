use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use serde_json::Value;

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));

#[test]
fn localhost_http_tracer_accepts_deduplicates_lists_and_resolves_exact_evidence() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let database = TestDatabase::new();
    let server = Server::start(database.path(), &repo.join("adapters/mcap/fixtures"));

    let health = server.request("GET", "/healthz", &[]);
    assert_eq!(health.status, 200);
    assert_eq!(health.json, serde_json::json!({"status": "ok"}));
    assert!(health.headers.contains("access-control-allow-origin: *"));

    let accepted = server.request("POST", "/v1/events:append", GOLDEN_WIRE);
    assert_eq!(accepted.status, 200);
    assert_eq!(
        accepted.json,
        serde_json::json!({
            "admission_scope": "LOCAL_DEVELOPMENT_ONLY",
            "status": "ACCEPTED"
        })
    );

    let duplicate = server.request("POST", "/v1/events:append", GOLDEN_WIRE);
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
        2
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

    let evidence = server.request(
        "GET",
        "/v1/evidence/lookup?file=synthetic-two-channel.mcap&log_time_ns=1700000000000000101",
        &[],
    );
    assert_eq!(evidence.status, 200);
    assert_eq!(evidence.json["file"]["file_bytes"], "857");
    assert_eq!(
        evidence.json["file"]["byte_integrity_sha256"],
        "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187"
    );
    assert_eq!(evidence.json["messages"].as_array().unwrap().len(), 2);
    assert_eq!(evidence.json["messages"][1]["sequence"], "11");
    assert_eq!(
        evidence.json["messages"][1]["publish_time_ns"],
        "1700000000000000102"
    );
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
    fn start(database: &Path, evidence_root: &Path) -> Self {
        let reservation = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = reservation.local_addr().unwrap();
        drop(reservation);

        let child = Command::new(env!("CARGO_BIN_EXE_engram-http"))
            .args(["--listen", &address.to_string(), "--database"])
            .arg(database)
            .arg("--evidence-root")
            .arg(evidence_root)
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
        let mut stream = TcpStream::connect(self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-protobuf\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.address,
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
        for suffix in ["", "-shm", "-wal"] {
            let _ = fs::remove_file(format!("{}{suffix}", self.0.display()));
        }
    }
}
