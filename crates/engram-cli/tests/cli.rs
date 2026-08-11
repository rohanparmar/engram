use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const SEQUENCE: &str = "9007199254740993";
const CONTENT_HASH: &str = "7c06023974bbe1e608ccb416fd7374547f11843ad2e08726f77c84a6ee5cc27a";

#[test]
fn signed_event_can_be_verified_ingested_found_and_replayed_idempotently() {
    let database = TemporaryPath::new("ledger", "sqlite");
    let event = fixture("golden_event.pb");

    let observed = [
        run(&["event", "verify", "--event", path(&event)]),
        run(&[
            "ingest",
            "--db",
            path(database.path()),
            "--event",
            path(&event),
        ]),
        run(&[
            "ingest",
            "--db",
            path(database.path()),
            "--event",
            path(&event),
        ]),
        run(&[
            "event",
            "get",
            "--db",
            path(database.path()),
            "--robot-id",
            ROBOT_ID,
            "--boot-id",
            BOOT_ID,
            "--sequence",
            SEQUENCE,
        ]),
        run(&[
            "replay",
            "--db",
            path(database.path()),
            "--robot-id",
            ROBOT_ID,
            "--boot-id",
            BOOT_ID,
        ]),
        run(&[
            "replay",
            "--db",
            path(database.path()),
            "--robot-id",
            ROBOT_ID,
            "--boot-id",
            BOOT_ID,
            "--after-sequence",
            SEQUENCE,
        ]),
    ];

    assert_eq!(
        observed,
        [
            format!(
                "{{\"command\":\"event.verify\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"status\":\"VERIFIED\"}}\n"
            ),
            format!(
                "{{\"accepted\":\"1\",\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"command\":\"ingest\",\"duplicate\":\"0\",\"event_id\":\"{EVENT_ID}\",\"rejected\":\"0\",\"status\":\"ACCEPTED\"}}\n"
            ),
            format!(
                "{{\"accepted\":\"0\",\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"command\":\"ingest\",\"duplicate\":\"1\",\"event_id\":\"{EVENT_ID}\",\"rejected\":\"0\",\"status\":\"DUPLICATE\"}}\n"
            ),
            format!(
                "{{\"command\":\"event.get\",\"event\":{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"event_type\":\"engram.evidence.image.observed\",\"observed_at\":{{\"nanos\":\"123456789\",\"seconds\":\"1785853800\"}},\"recorded_at\":{{\"nanos\":\"223456789\",\"seconds\":\"1785853802\"}},\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"schema_version\":\"draft-0001\",\"source_sequence\":\"{SEQUENCE}\"}},\"status\":\"FOUND\"}}\n"
            ),
            format!(
                "{{\"checkpoint\":\"{SEQUENCE}\",\"command\":\"replay\",\"count\":\"1\",\"events\":[{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"event_type\":\"engram.evidence.image.observed\",\"observed_at\":{{\"nanos\":\"123456789\",\"seconds\":\"1785853800\"}},\"recorded_at\":{{\"nanos\":\"223456789\",\"seconds\":\"1785853802\"}},\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"schema_version\":\"draft-0001\",\"source_sequence\":\"{SEQUENCE}\"}}],\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"status\":\"OK\"}}\n"
            ),
            format!(
                "{{\"checkpoint\":\"{SEQUENCE}\",\"command\":\"replay\",\"count\":\"0\",\"events\":[],\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"status\":\"OK\"}}\n"
            ),
        ]
    );
}

#[test]
fn malformed_uuid_returns_a_stable_error_instead_of_panicking() {
    let output = Command::new(env!("CARGO_BIN_EXE_engram"))
        .args([
            "replay",
            "--db",
            "unused.sqlite",
            "--robot-id",
            "01989abc-0000-7000-8000-00000000000-",
            "--boot-id",
            BOOT_ID,
        ])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "{\"error\":{\"code\":\"INVALID_ARGUMENT\",\"message\":\"ID must be a canonical UUID\"}}\n"
    );
}

#[test]
fn oversized_event_is_rejected_at_the_file_boundary() {
    let event = TemporaryPath::new("oversized", "pb");
    std::fs::write(event.path(), vec![0_u8; 1024 * 1024 + 1]).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_engram"))
        .args(["event", "verify", "--event", path(event.path())])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "{\"error\":{\"code\":\"EVENT_TOO_LARGE\",\"message\":\"event exceeds maximum size\"}}\n"
    );
}

fn run(arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_engram"))
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "engram {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn path(value: &Path) -> &str {
    value.to_str().unwrap()
}

struct TemporaryPath(PathBuf);

impl TemporaryPath {
    fn new(label: &str, extension: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "engram-cli-{label}-{}-{id}.{extension}",
            std::process::id()
        )))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryPath {
    fn drop(&mut self) {
        for suffix in ["", "-shm", "-wal"] {
            let path = PathBuf::from(format!("{}{suffix}", self.0.display()));
            let _ = std::fs::remove_file(path);
        }
    }
}
