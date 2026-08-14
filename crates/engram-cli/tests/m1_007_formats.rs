use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use engram_core::proto::{AppendEventsRequest, Compression, RequestContext};
use prost::Message;
use rusqlite::Connection;
use serde_json::Value;

const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const OTHER_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000007";
const PURPOSE: &str = "fixture";
const SEQUENCE: &str = "9007199254740993";
const CONTENT_HASH: &str = "7c06023974bbe1e608ccb416fd7374547f11843ad2e08726f77c84a6ee5cc27a";
const RECORDED_AT: &str = "2026-08-04T14:30:02.223456789Z";
const ONE_NANOSECOND_BEFORE: &str = "2026-08-04T14:30:02.223456788Z";
const BATCH_HASH: &str = "cfa4cbc4559e7f78bb83ea14e68ed518c3ac41863519f1947779cbf0678f5351";

#[test]
fn protobuf_jsonl_and_mcap_ingest_preserve_ordered_dispositions_and_idempotency() {
    let fixtures = RuntimeFixtures::new();

    for (name, selector, session) in [
        ("protobuf", "--protobuf-batch", fixtures.protobuf_batch()),
        ("jsonl", "--jsonl", fixtures.jsonl()),
        ("mcap", "--mcap", fixtures.mcap()),
    ] {
        let database = fixtures.path(&format!("{name}.sqlite"));
        assert_eq!(
            run_json(&ingest_arguments(
                &database,
                fixtures.scope(),
                selector,
                session,
            )),
            ingest_snapshot("1", "0", "ACCEPTED")
        );
        assert_eq!(
            run_json(&ingest_arguments(
                &database,
                fixtures.scope(),
                selector,
                session,
            )),
            ingest_snapshot("0", "1", "DUPLICATE")
        );
    }
}

#[test]
fn exact_event_wires_are_idempotent_across_session_formats() {
    let fixtures = RuntimeFixtures::new();
    let database = fixtures.path("cross-format.sqlite");

    assert_eq!(
        run_json(&ingest_arguments(
            &database,
            fixtures.scope(),
            "--protobuf-batch",
            fixtures.protobuf_batch(),
        )),
        ingest_snapshot("1", "0", "ACCEPTED")
    );
    for (selector, session) in [("--jsonl", fixtures.jsonl()), ("--mcap", fixtures.mcap())] {
        assert_eq!(
            run_json(&ingest_arguments(
                &database,
                fixtures.scope(),
                selector,
                session,
            )),
            ingest_snapshot("0", "1", "DUPLICATE")
        );
    }
}

#[test]
fn protobuf_batch_cannot_override_the_trusted_local_boot_scope() {
    let fixtures = RuntimeFixtures::new();
    let mut request =
        AppendEventsRequest::decode(std::fs::read(fixtures.protobuf_batch()).unwrap().as_slice())
            .unwrap();
    request.robot_boot_id = uuid_bytes(OTHER_BOOT_ID);
    let mismatched = fixtures.path("mismatched-boot.pb");
    std::fs::write(&mismatched, request.encode_to_vec()).unwrap();
    let database = fixtures.path("mismatched-boot.sqlite");

    let output = run(&ingest_arguments(
        &database,
        fixtures.scope(),
        "--protobuf-batch",
        &mismatched,
    ));

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "{\"error\":{\"code\":\"BATCH_SCOPE_MISMATCH\",\"message\":\"Protobuf batch does not match local scope\"}}\n"
    );
    assert!(
        !database.exists(),
        "invalid append must not create a ledger"
    );
}

#[test]
fn event_get_rejects_recorded_time_projection_that_disagrees_with_signed_wire() {
    let fixtures = RuntimeFixtures::new();
    let database = fixtures.path("tampered-recorded-time.sqlite");
    run_json(&ingest_arguments(
        &database,
        fixtures.scope(),
        "--protobuf-batch",
        fixtures.protobuf_batch(),
    ));
    let connection = Connection::open(&database).unwrap();
    connection
        .execute_batch(concat!(
            "DROP TRIGGER edge_events_v1_reject_update;\n",
            "UPDATE edge_events_v1\n",
            "SET recorded_at_nanos = recorded_at_nanos + 1;\n",
            "CREATE TRIGGER edge_events_v1_reject_update\n",
            "BEFORE UPDATE ON edge_events_v1\n",
            "BEGIN\n",
            "    SELECT RAISE(ABORT, 'edge event ledger is append-only');\n",
            "END;",
        ))
        .unwrap();
    drop(connection);

    let output = run(&[
        "event",
        "get",
        "--db",
        path(&database),
        "--event-id",
        EVENT_ID,
        "--json",
    ]);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "{\"error\":{\"code\":\"LEDGER_IDENTITY_MISMATCH\",\"message\":\"stored index does not match event envelope\"}}\n"
    );
}

#[test]
fn event_get_and_replay_honor_inclusive_sequence_and_recorded_time_stops() {
    let fixtures = RuntimeFixtures::new();
    let database = fixtures.path("replay.sqlite");
    run_json(&ingest_arguments(
        &database,
        fixtures.scope(),
        "--protobuf-batch",
        fixtures.protobuf_batch(),
    ));

    assert_eq!(
        run_json(&[
            "event",
            "get",
            "--db",
            path(&database),
            "--event-id",
            EVENT_ID,
            "--json",
        ]),
        event_get_snapshot()
    );

    let through_sequence = run_json(&[
        "replay",
        "--db",
        path(&database),
        "--robot-id",
        ROBOT_ID,
        "--boot-id",
        BOOT_ID,
        "--through-sequence",
        SEQUENCE,
        "--json",
    ]);
    assert_eq!(through_sequence, sequence_replay_snapshot());

    assert_eq!(
        run_json(&[
            "replay",
            "--db",
            path(&database),
            "--robot-id",
            ROBOT_ID,
            "--boot-id",
            BOOT_ID,
            "--at",
            RECORDED_AT,
            "--json",
        ]),
        time_replay_snapshot()
    );

    let before = run_json(&[
        "replay",
        "--db",
        path(&database),
        "--robot-id",
        ROBOT_ID,
        "--boot-id",
        BOOT_ID,
        "--at",
        ONE_NANOSECOND_BEFORE,
        "--json",
    ]);
    let before: Value = serde_json::from_str(&before).unwrap();
    assert_eq!(before["checkpoint"], Value::Null);
    assert_eq!(before["count"], "0");
    assert_eq!(before["events"], serde_json::json!([]));
    assert_eq!(before["ordering"], "SOURCE_SEQUENCE");
    assert_eq!(before["time_mode"], "RECORD_TIME");
}

#[test]
fn json_mode_is_compact_and_default_success_output_is_human_readable() {
    let fixtures = RuntimeFixtures::new();
    let database = fixtures.path("human.sqlite");
    let golden = fixture("golden_event.pb");

    assert_eq!(
        run_json(&[
            "event",
            "verify",
            "--event",
            path(&golden),
            "--json",
        ]),
        format!(
            "{{\"command\":\"event.verify\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"status\":\"VERIFIED\"}}\n"
        )
    );

    assert_human_success(&["event", "verify", "--event", path(&golden)]);
    assert_human_success(&[
        "ingest",
        "--db",
        path(&database),
        "--scope",
        path(fixtures.scope()),
        "--event",
        path(&golden),
    ]);
    assert_human_success(&[
        "event",
        "get",
        "--db",
        path(&database),
        "--event-id",
        EVENT_ID,
    ]);
    assert_human_success(&[
        "replay",
        "--db",
        path(&database),
        "--robot-id",
        ROBOT_ID,
        "--boot-id",
        BOOT_ID,
    ]);
}

#[test]
fn every_m1_007_command_has_json_help() {
    for arguments in [
        ["--help", "--json"].as_slice(),
        ["ingest", "--help", "--json"].as_slice(),
        ["event", "verify", "--help", "--json"].as_slice(),
        ["event", "get", "--help", "--json"].as_slice(),
        ["replay", "--help", "--json"].as_slice(),
    ] {
        let output = run(arguments);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 1);
        let value: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(value["command"], "help");
        assert!(!value["text"].as_str().unwrap().is_empty());
    }
}

fn ingest_arguments<'a>(
    database: &'a Path,
    scope: &'a Path,
    selector: &'a str,
    session: &'a Path,
) -> [&'a str; 8] {
    [
        "ingest",
        "--db",
        path(database),
        "--scope",
        path(scope),
        selector,
        path(session),
        "--json",
    ]
}

fn ingest_snapshot(accepted: &str, duplicate: &str, durable_status: &str) -> String {
    format!(
        "{{\"accepted\":\"{accepted}\",\"command\":\"ingest\",\"duplicate\":\"{duplicate}\",\"highest_durable_source_sequence\":\"{SEQUENCE}\",\"quarantined\":\"0\",\"rejected\":\"1\",\"results\":[{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"event_id\":\"{EVENT_ID}\",\"reason\":null,\"status\":\"{durable_status}\"}},{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"event_id\":\"{EVENT_ID}\",\"reason\":\"INTEGRITY_OR_SOURCE_REJECTED\",\"status\":\"REJECTED\"}}],\"retryable_error\":\"0\",\"status\":\"OK\"}}\n"
    )
}

fn event_get_snapshot() -> String {
    format!(
        "{{\"command\":\"event.get\",\"event\":{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"event_type\":\"engram.evidence.image.observed\",\"observed_at\":{{\"nanos\":\"123456789\",\"seconds\":\"1785853800\"}},\"recorded_at\":{{\"nanos\":\"223456789\",\"seconds\":\"1785853802\"}},\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"schema_version\":\"draft-0001\",\"source_sequence\":\"{SEQUENCE}\"}},\"status\":\"FOUND\"}}\n"
    )
}

fn sequence_replay_snapshot() -> String {
    format!(
        "{{\"checkpoint\":\"{SEQUENCE}\",\"command\":\"replay\",\"count\":\"1\",\"events\":[{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"event_type\":\"engram.evidence.image.observed\",\"observed_at\":{{\"nanos\":\"123456789\",\"seconds\":\"1785853800\"}},\"recorded_at\":{{\"nanos\":\"223456789\",\"seconds\":\"1785853802\"}},\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"schema_version\":\"draft-0001\",\"source_sequence\":\"{SEQUENCE}\"}}],\"ordering\":\"SOURCE_SEQUENCE\",\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"status\":\"OK\",\"time_mode\":\"RECORD_TIME\"}}\n"
    )
}

fn time_replay_snapshot() -> String {
    format!(
        "{{\"checkpoint\":null,\"command\":\"replay\",\"count\":\"1\",\"events\":[{{\"admission_scope\":\"LOCAL_DEVELOPMENT_ONLY\",\"content_hash\":\"{CONTENT_HASH}\",\"event_id\":\"{EVENT_ID}\",\"event_type\":\"engram.evidence.image.observed\",\"observed_at\":{{\"nanos\":\"123456789\",\"seconds\":\"1785853800\"}},\"recorded_at\":{{\"nanos\":\"223456789\",\"seconds\":\"1785853802\"}},\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"schema_version\":\"draft-0001\",\"source_sequence\":\"{SEQUENCE}\"}}],\"ordering\":\"SOURCE_SEQUENCE\",\"robot_boot_id\":\"{BOOT_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"status\":\"OK\",\"time_mode\":\"RECORD_TIME\"}}\n"
    )
}

fn run_json(arguments: &[&str]) -> String {
    let output = run(arguments);
    assert!(
        output.status.success(),
        "engram {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1);
    assert!(stdout.ends_with('\n'));
    assert!(!stdout.trim_end().contains('\n'));
    assert!(!stdout.trim_end().contains(": "));
    serde_json::from_str::<Value>(&stdout).expect("--json emits one valid JSON value");
    stdout
}

fn assert_human_success(arguments: &[&str]) {
    let output = run(arguments);
    assert!(
        output.status.success(),
        "engram {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.trim().is_empty());
    assert!(
        serde_json::from_str::<Value>(&stdout).is_err(),
        "default output must be human-readable, got {stdout:?}"
    );
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_engram"))
        .args(arguments)
        .output()
        .unwrap()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn path(value: &Path) -> &str {
    value.to_str().unwrap()
}

struct RuntimeFixtures {
    root: TemporaryDirectory,
    scope: PathBuf,
    protobuf_batch: PathBuf,
    jsonl: PathBuf,
    mcap: PathBuf,
}

impl RuntimeFixtures {
    fn new() -> Self {
        let root = TemporaryDirectory::new();
        let scope = root.path().join("scope.json");
        let protobuf_batch = root.path().join("session.pb");
        let jsonl = root.path().join("session.jsonl");
        let mcap = root.path().join("session.mcap");
        let event_wires = [
            std::fs::read(fixture("golden_event.pb")).unwrap(),
            std::fs::read(fixture("golden_event_tampered_signature.pb")).unwrap(),
        ];

        std::fs::write(
            &scope,
            format!(
                "{{\"profile\":\"engram.local-event-cli-scope/v0\",\"tenant_id\":\"{TENANT_ID}\",\"site_id\":\"{SITE_ID}\",\"principal_id\":\"{PRINCIPAL_ID}\",\"robot_id\":\"{ROBOT_ID}\",\"robot_boot_id\":\"{BOOT_ID}\",\"purpose\":\"{PURPOSE}\"}}\n"
            ),
        )
        .unwrap();

        let request = AppendEventsRequest {
            context: Some(RequestContext {
                principal_id: uuid_bytes(PRINCIPAL_ID),
                tenant_id: uuid_bytes(TENANT_ID),
                site_id: uuid_bytes(SITE_ID),
                robot_id: uuid_bytes(ROBOT_ID),
                purpose: PURPOSE.to_owned(),
                ..RequestContext::default()
            }),
            robot_boot_id: uuid_bytes(BOOT_ID),
            compression: Compression::None as i32,
            batch_hash: hex_bytes(BATCH_HASH),
            event_wires: event_wires.to_vec(),
            ..AppendEventsRequest::default()
        };
        std::fs::write(&protobuf_batch, request.encode_to_vec()).unwrap();

        let json_lines = event_wires
            .iter()
            .map(|wire| format!("{{\"eventWire\":\"{}\"}}", padded_base64(wire)))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&jsonl, format!("{json_lines}\n")).unwrap();
        std::fs::write(&mcap, event_mcap(&event_wires)).unwrap();

        Self {
            root,
            scope,
            protobuf_batch,
            jsonl,
            mcap,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn scope(&self) -> &Path {
        &self.scope
    }

    fn protobuf_batch(&self) -> &Path {
        &self.protobuf_batch
    }

    fn jsonl(&self) -> &Path {
        &self.jsonl
    }

    fn mcap(&self) -> &Path {
        &self.mcap
    }
}

fn uuid_bytes(value: &str) -> Vec<u8> {
    hex_bytes(&value.replace('-', ""))
}

fn hex_bytes(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn padded_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        encoded.push(char::from(ALPHABET[usize::from(first >> 2)]));
        encoded.push(char::from(
            ALPHABET[usize::from(((first & 0x03) << 4) | (second >> 4))],
        ));
        encoded.push(if chunk.len() > 1 {
            char::from(ALPHABET[usize::from(((second & 0x0f) << 2) | (third >> 6))])
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            char::from(ALPHABET[usize::from(third & 0x3f)])
        } else {
            '='
        });
    }
    encoded
}

fn event_mcap(event_wires: &[Vec<u8>]) -> Vec<u8> {
    const MAGIC: &[u8] = b"\x89MCAP0\r\n";
    let mut output = MAGIC.to_vec();

    let mut header = Vec::new();
    mcap_string(&mut header, "engram.event-session/v0");
    mcap_string(&mut header, "engram-cli-tests");
    mcap_record(&mut output, 0x01, &header);

    let mut schema = Vec::new();
    schema.extend_from_slice(&1_u16.to_le_bytes());
    mcap_string(&mut schema, "engram.v1.EventEnvelope");
    mcap_string(&mut schema, "protobuf");
    mcap_bytes(&mut schema, &[]);
    mcap_record(&mut output, 0x03, &schema);

    let mut channel = Vec::new();
    channel.extend_from_slice(&1_u16.to_le_bytes());
    channel.extend_from_slice(&1_u16.to_le_bytes());
    mcap_string(&mut channel, "/engram/events");
    mcap_string(&mut channel, "protobuf");
    channel.extend_from_slice(&0_u32.to_le_bytes());
    mcap_record(&mut output, 0x04, &channel);

    for (index, wire) in event_wires.iter().enumerate() {
        let mut message = Vec::new();
        message.extend_from_slice(&1_u16.to_le_bytes());
        message.extend_from_slice(&u32::try_from(index).unwrap().to_le_bytes());
        message.extend_from_slice(&1_785_853_802_223_456_789_u64.to_le_bytes());
        message.extend_from_slice(&1_785_853_802_223_456_789_u64.to_le_bytes());
        message.extend_from_slice(wire);
        mcap_record(&mut output, 0x05, &message);
    }

    mcap_record(&mut output, 0x0f, &0_u32.to_le_bytes());
    mcap_record(&mut output, 0x02, &[0_u8; 20]);
    output.extend_from_slice(MAGIC);
    output
}

fn mcap_record(output: &mut Vec<u8>, opcode: u8, body: &[u8]) {
    output.push(opcode);
    output.extend_from_slice(&u64::try_from(body.len()).unwrap().to_le_bytes());
    output.extend_from_slice(body);
}

fn mcap_string(output: &mut Vec<u8>, value: &str) {
    mcap_bytes(output, value.as_bytes());
}

fn mcap_bytes(output: &mut Vec<u8>, value: &[u8]) {
    output.extend_from_slice(&u32::try_from(value.len()).unwrap().to_le_bytes());
    output.extend_from_slice(value);
}

struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("engram-cli-m1-007-{}-{id}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
