use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::JoinHandle;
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
const HUB_EVIDENCE_CAPABILITY: &str = "server-owned-hub-evidence-capability-0123456789";
const TIMELINE_CAPABILITY: &str = "local-inspector-timeline-capability-0123456789";
const TIMELINE_CURSOR_SECRET: &str = "local-inspector-timeline-cursor-secret-0123456789";
const TIMELINE_BASE: &str = "/v1/events?robot_id=01989abc-0000-7000-8000-000000000005&boot_id=01989abc-0000-7000-8000-000000000006";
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
    assert_health_append_and_deduplication(&server, &event_wire);
    assert_timeline_authorization_precedes_query_parsing(&server);
    assert_initial_timeline(&server);
    assert_timeline_filters(&server);
    assert_timeline_pagination(&server);
    assert_timeline_causal_conflict(&server);

    let removed_manual_lookup = server.request(
        "GET",
        "/v1/evidence/lookup?file=synthetic-two-channel.mcap&log_time_ns=1700000000000000101",
        &[],
    );
    assert_eq!(removed_manual_lookup.status, 404);

    assert_event_evidence(&server);
    assert_timeline_requires_causal_closure(&server);
    assert_timeline_resource_bound_invalidates_continuation(&server);
}

#[test]
fn sqlite_assessment_adapter_does_not_mutate_the_event_ledger_schema() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let database = TestDatabase::new();
    let assessment_database = TestDatabase::new();
    let manifest = TestManifest::new();

    drop(Server::start_with_assessment_sqlite(
        database.path(),
        assessment_database.path(),
        &repo.join("adapters/mcap/fixtures"),
        manifest.path(),
    ));

    let _restarted = Server::start(
        database.path(),
        &repo.join("adapters/mcap/fixtures"),
        manifest.path(),
    );
}

#[test]
fn sqlite_assessment_adapter_rejects_missing_or_aliased_event_ledger_paths() {
    let missing_database = TestDatabase::new();
    assert_eq!(
        assessment_startup_error(missing_database.path(), None, None),
        "ENGRAM_ASSESSMENT_SQLITE_PATH is required when ENGRAM_ASSESSMENT_STORE=sqlite",
    );

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let database = TestDatabase::new();
    let manifest = TestManifest::new();
    drop(Server::start(
        database.path(),
        &repo.join("adapters/mcap/fixtures"),
        manifest.path(),
    ));

    let alias_error =
        "ENGRAM_ASSESSMENT_SQLITE_PATH must resolve to a different file from --database";
    assert_eq!(
        assessment_startup_error(database.path(), Some(database.path()), None),
        alias_error,
    );

    let relative = PathBuf::from(database.path().file_name().unwrap());
    assert_eq!(
        assessment_startup_error(database.path(), Some(&relative), database.path().parent(),),
        "ENGRAM_ASSESSMENT_SQLITE_PATH must be absolute",
    );

    let symlink = TestDatabase::new();
    std::os::unix::fs::symlink(database.path(), symlink.path()).unwrap();
    assert_eq!(
        assessment_startup_error(database.path(), Some(symlink.path()), None),
        alias_error,
    );

    let hardlink = TestDatabase::new();
    fs::hard_link(database.path(), hardlink.path()).unwrap();
    assert_eq!(
        assessment_startup_error(database.path(), Some(hardlink.path()), None),
        alias_error,
    );
}

fn assessment_startup_error(
    database: &Path,
    assessment_database: Option<&Path>,
    current_dir: Option<&Path>,
) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_engram-http"));
    command
        .env_clear()
        .args(["--listen", "127.0.0.1:0", "--database"])
        .arg(database)
        .env("ENGRAM_ASSESSMENT_STORE", "sqlite");
    if let Some(assessment_database) = assessment_database {
        command.env("ENGRAM_ASSESSMENT_SQLITE_PATH", assessment_database);
    }
    if let Some(current_dir) = current_dir {
        command.current_dir(current_dir);
    }
    let output = command.output().unwrap();
    assert!(
        !output.status.success(),
        "invalid SQLite path unexpectedly started the server"
    );
    String::from_utf8(output.stderr).unwrap().trim().to_owned()
}

#[test]
fn localhost_inspector_proxies_exact_hub_evidence_without_disclosing_hub_capability() {
    let database = TestDatabase::new();
    let hub = FakeHub::start();
    let server = Server::start_hub_proxy(database.path(), hub.address);
    let path = "/v1/events/01989abc-0000-7000-8000-000000000001/evidence/0";
    assert_eq!(server.request("GET", "/healthz", &[]).status, 200);
    assert_eq!(server.request("GET", path, &[]).status, 403);
    assert_eq!(
        server
            .request_with_headers(
                "GET",
                path,
                &[],
                &[(
                    "X-Engram-Evidence-Capability",
                    "wrong-local-evidence-capability-0123456789",
                )],
            )
            .status,
        403
    );
    assert_eq!(
        server
            .request_with_headers(
                "GET",
                path,
                &[],
                &[
                    ("X-Engram-Evidence-Capability", EVIDENCE_CAPABILITY),
                    ("X-Engram-Evidence-Capability", EVIDENCE_CAPABILITY),
                ],
            )
            .status,
        403
    );
    assert_eq!(
        server
            .request_with_evidence_capability("GET", &format!("{path}?locator=forbidden"), &[])
            .status,
        400
    );
    let evidence = server.request_with_evidence_capability("GET", path, &[]);
    assert_eq!(evidence.status, 200);
    assert_eq!(
        evidence.json["event_id"],
        "01989abc-0000-7000-8000-000000000001"
    );
    assert_eq!(evidence.json["reference_ordinal"], "0");
    assert_eq!(
        evidence.json["evidence_id"],
        "01989abc-0000-7000-8000-000000000009"
    );
    assert_eq!(
        evidence.json["selection"]["start_time_ns"],
        MATCH_TIME.to_string()
    );
    assert!(evidence.json["selection"]["end_time_exclusive_ns"].is_null());
    assert!(evidence.headers.contains("cache-control: no-store"));
    assert!(evidence
        .headers
        .contains("vary: x-engram-evidence-capability"));
    let browser_json = evidence.json.to_string();
    assert!(!browser_json.contains(HUB_EVIDENCE_CAPABILITY));
    assert!(!browser_json.contains("locator"));
    assert!(!browser_json.contains("presigned"));

    let upstream_request = hub.finish();
    assert!(upstream_request.starts_with(&format!("GET {path} HTTP/1.1\r\n")));
    assert!(upstream_request.to_ascii_lowercase().contains(&format!(
        "x-engram-evidence-capability: {HUB_EVIDENCE_CAPABILITY}"
    )));
    assert!(!upstream_request.contains(EVIDENCE_CAPABILITY));
}

#[test]
fn localhost_inspector_maps_changed_hub_evidence_without_relaying_upstream_body() {
    let database = TestDatabase::new();
    let hub = FakeHub::changed();
    let server = Server::start_hub_proxy(database.path(), hub.address);
    let response = server.request_with_evidence_capability(
        "GET",
        "/v1/events/01989abc-0000-7000-8000-000000000001/evidence/0",
        &[],
    );
    assert_eq!(response.status, 409);
    assert_eq!(response.json["error"]["code"], "ENGRAM_EVIDENCE_CHANGED");
    assert!(response.headers.contains("cache-control: no-store"));
    let browser_json = response.json.to_string();
    assert!(!browser_json.contains("sentinel-private-upstream-error"));
    assert!(!browser_json.contains(HUB_EVIDENCE_CAPABILITY));
    assert!(!browser_json.contains("locator"));
    let upstream_request = hub.finish();
    assert!(upstream_request.contains(HUB_EVIDENCE_CAPABILITY));
}

#[test]
fn localhost_inspector_rejects_untrusted_hub_success_shapes_without_relaying_them() {
    for hub in [
        FakeHub::wrong_content_type(),
        FakeHub::unknown_success_field(),
    ] {
        let database = TestDatabase::new();
        let server = Server::start_hub_proxy(database.path(), hub.address);
        let response = server.request_with_evidence_capability(
            "GET",
            "/v1/events/01989abc-0000-7000-8000-000000000001/evidence/0",
            &[],
        );
        assert_eq!(response.status, 500);
        assert_eq!(response.json["error"]["code"], "ENGRAM_INTERNAL");
        assert!(response.headers.contains("cache-control: no-store"));
        let browser_json = response.json.to_string();
        assert!(!browser_json.contains("sentinel-private-locator"));
        assert!(!browser_json.contains(HUB_EVIDENCE_CAPABILITY));
        assert!(!browser_json.contains("locator"));
        let upstream_request = hub.finish();
        assert!(upstream_request.contains(HUB_EVIDENCE_CAPABILITY));
    }
}

fn assert_health_append_and_deduplication(server: &Server, event_wire: &[u8]) {
    let health = server.request("GET", "/healthz", &[]);
    assert_eq!(health.status, 200);
    assert_eq!(health.json, serde_json::json!({"status": "ok"}));
    assert!(health.headers.contains("access-control-allow-origin: *"));

    for expected_status in ["ACCEPTED", "DUPLICATE"] {
        let response = server.request("POST", "/v1/events:append", event_wire);
        assert_eq!(response.status, 200);
        assert_eq!(response.json["admission_scope"], "LOCAL_DEVELOPMENT_ONLY");
        assert_eq!(response.json["status"], expected_status);
    }
}

fn assert_timeline_authorization_precedes_query_parsing(server: &Server) {
    let denied = server.request("GET", TIMELINE_BASE, &[]);
    assert_eq!(denied.status, 403);
    assert_eq!(
        denied.json["error"]["code"],
        "ENGRAM_TIMELINE_ACCESS_DENIED"
    );
    assert!(denied.headers.contains("cache-control: no-store"));
    assert!(denied
        .headers
        .contains("vary: x-engram-timeline-capability"));

    for path in [
        "/v1/events?unknown=true".to_owned(),
        format!("/v1/events?event_type={}", "x".repeat(12 * 1_024 + 1)),
    ] {
        let response = server.request("GET", &path, &[]);
        assert_eq!(response.status, 403);
        assert_eq!(response.json["error"], denied.json["error"]);
    }
    for capability in ["short", "wrong-inspector-timeline-capability-0123456789"] {
        let response = server.request_with_headers(
            "GET",
            "/v1/events?from_ns=-0",
            &[],
            &[("X-Engram-Timeline-Capability", capability)],
        );
        assert_eq!(response.status, 403);
        assert_eq!(response.json["error"], denied.json["error"]);
    }
    let duplicate = server.request_with_headers(
        "GET",
        TIMELINE_BASE,
        &[],
        &[
            ("X-Engram-Timeline-Capability", TIMELINE_CAPABILITY),
            ("X-Engram-Timeline-Capability", TIMELINE_CAPABILITY),
        ],
    );
    assert_eq!(duplicate.status, 403);
    assert_eq!(duplicate.json["error"], denied.json["error"]);
    let oversized_path = format!("/v1/events?event_type={}", "x".repeat(12 * 1_024 + 1));
    let rejected = server.request_with_timeline_capability("GET", &oversized_path, &[]);
    assert_eq!(rejected.status, 400);
}

fn assert_initial_timeline(server: &Server) {
    let response = server.request_with_timeline_capability("GET", TIMELINE_BASE, &[]);
    assert_eq!(response.status, 200);
    assert_eq!(response.json["authority_evaluated"], false);
    assert_eq!(
        response.json["authorization_profile"],
        "engram.local-event-timeline-capability/v1"
    );
    let configuration_id = response.json["scope_configuration_id"].as_str().unwrap();
    assert_eq!(configuration_id.len(), 64);
    assert!(configuration_id
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
    assert_eq!(response.json["mode"], "observed");
    assert_eq!(
        response.json["profile"],
        "engram.event-replay/draft-m1-008-v1"
    );
    let event = &response.json["events"][0];
    assert_eq!(event["event_id"], "01989abc-0000-7000-8000-000000000001");
    assert_eq!(event["admission_scope"], "LOCAL_DEVELOPMENT_ONLY");
    assert_eq!(event["source_sequence"], "9007199254740993");
    assert_eq!(event["observed_at_ns"], "1785853800123456789");
    assert_eq!(event["signature"]["algorithm"], "Ed25519");
    assert_eq!(event["causal_parent_ids"], serde_json::json!([]));
    assert_eq!(event["evidence_refs"].as_array().unwrap().len(), 1);
    assert_eq!(response.json["ambiguities"], serde_json::json!([]));
    assert_eq!(
        response.json["causal_time_conflicts"],
        serde_json::json!([])
    );
    assert!(response.json["next_page_cursor"].is_null());
    assert!(response.headers.contains("cache-control: no-store"));
    assert!(response
        .headers
        .contains("vary: x-engram-timeline-capability"));
}

fn assert_timeline_filters(server: &Server) {
    const EVENT_TYPE: &str = "engram.evidence.image.observed";
    const OBSERVED_NS: &str = "1785853800123456789";
    const RECORDED_NS: &str = "1785853802223456789";

    let matching = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&event_type={EVENT_TYPE}&from_ns={OBSERVED_NS}&through_ns={OBSERVED_NS}"),
        &[],
    );
    assert_eq!(matching.status, 200);
    assert_eq!(matching.json["events"].as_array().unwrap().len(), 1);
    let record = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&mode=record&from_ns={RECORDED_NS}&through_ns={RECORDED_NS}"),
        &[],
    );
    assert_eq!(record.status, 200);
    assert_eq!(record.json["events"].as_array().unwrap().len(), 1);
    let excluded = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&from_ns=1785853800123456790"),
        &[],
    );
    assert_eq!(excluded.status, 200);
    assert!(excluded.json["events"].as_array().unwrap().is_empty());
    let wrong_type = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&event_type=engram.other"),
        &[],
    );
    assert_eq!(wrong_type.status, 200);
    assert!(wrong_type.json["events"].as_array().unwrap().is_empty());
    for invalid in [
        format!("{TIMELINE_BASE}&from_ns=2&through_ns=1"),
        format!("{TIMELINE_BASE}&from_ns=-0"),
        format!("{TIMELINE_BASE}&unknown=true"),
    ] {
        let response = server.request_with_timeline_capability("GET", &invalid, &[]);
        assert_eq!(response.status, 400);
    }
}

fn assert_timeline_pagination(server: &Server) {
    for index in 0_u8..16 {
        let wire = candidate_event_wire(
            0x20 + index,
            SOURCE_SEQUENCE + u64::from(index) + 1,
            MCAP_SHA256,
        );
        let response = server.request("POST", "/v1/events:append", &wire);
        assert_eq!(response.status, 200);
        assert_eq!(response.json["status"], "ACCEPTED");
    }
    let first = server.request_with_timeline_capability("GET", TIMELINE_BASE, &[]);
    assert_eq!(first.status, 200);
    assert_eq!(first.json["events"].as_array().unwrap().len(), 16);
    assert_eq!(first.json["ambiguities"].as_array().unwrap().len(), 136);
    let cursor = first.json["next_page_cursor"].as_str().unwrap();
    assert!(cursor.len() <= 8_192);
    assert!(!cursor.contains("01989abc"));

    let late = candidate_event_wire(0x40, 1, MCAP_SHA256);
    let response = server.request("POST", "/v1/events:append", &late);
    assert_eq!(response.status, 200);

    let second = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&page_cursor={cursor}"),
        &[],
    );
    assert_eq!(second.status, 200);
    assert_eq!(second.json["events"].as_array().unwrap().len(), 1);
    assert!(second.json["next_page_cursor"].is_null());
    assert_eq!(second.json["ambiguities"], first.json["ambiguities"]);
    let first_ids = first.json["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["event_id"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    let second_id = second.json["events"][0]["event_id"].as_str().unwrap();
    assert!(!first_ids.contains(second_id));
    assert_ne!(second_id, "01989abc-0000-7000-8000-000000000040");

    let mut tampered = cursor.as_bytes().to_vec();
    let last = tampered.last_mut().unwrap();
    *last = if *last == b'A' { b'B' } else { b'A' };
    let tampered = String::from_utf8(tampered).unwrap();
    let rejected = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&page_cursor={tampered}"),
        &[],
    );
    assert_eq!(rejected.status, 400);
    assert_eq!(
        rejected.json["error"]["code"],
        "ENGRAM_TIMELINE_CURSOR_REJECTED"
    );
    let mismatched = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&mode=record&page_cursor={cursor}"),
        &[],
    );
    assert_eq!(mismatched.status, 400);
    assert_eq!(mismatched.json["error"], rejected.json["error"]);
    let mismatched_filter = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&event_type=engram.other&page_cursor={cursor}"),
        &[],
    );
    assert_eq!(mismatched_filter.status, 400);
    assert_eq!(mismatched_filter.json["error"], rejected.json["error"]);
}

fn assert_timeline_causal_conflict(server: &Server) {
    let child_time = 1_785_853_700_000_000_000;
    let parent = candidate_replay_event_wire(
        0x50,
        SOURCE_SEQUENCE + 200,
        None,
        child_time + 10_000_000_000,
    );
    let child = candidate_replay_event_wire(0x51, SOURCE_SEQUENCE + 201, Some(0x50), child_time);
    for wire in [parent, child] {
        let response = server.request("POST", "/v1/events:append", &wire);
        assert_eq!(response.status, 200);
    }
    let conflict = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&from_ns={child_time}&through_ns={child_time}"),
        &[],
    );
    assert_eq!(conflict.status, 200);
    assert_eq!(conflict.json["events"].as_array().unwrap().len(), 1);
    assert_eq!(
        conflict.json["events"][0]["causal_parent_ids"],
        serde_json::json!(["01989abc-0000-7000-8000-000000000050"])
    );
    assert!(conflict.json["causal_time_conflicts"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |entry| entry["ancestor_event_id"] == "01989abc-0000-7000-8000-000000000050"
                && entry["descendant_event_id"] == "01989abc-0000-7000-8000-000000000051"
        ));
}

fn assert_timeline_requires_causal_closure(server: &Server) {
    let orphan = candidate_replay_event_wire(
        0x60,
        SOURCE_SEQUENCE + 300,
        Some(0x61),
        1_785_853_600_000_000_000,
    );
    let appended = server.request("POST", "/v1/events:append", &orphan);
    assert_eq!(appended.status, 200);
    let unavailable = server.request_with_timeline_capability("GET", TIMELINE_BASE, &[]);
    assert_eq!(unavailable.status, 409);
    assert_eq!(
        unavailable.json["error"]["code"],
        "ENGRAM_TIMELINE_UNAVAILABLE"
    );
    assert_eq!(
        unavailable.json["error"]["related_object_ids"],
        serde_json::json!([])
    );
    let parent =
        candidate_replay_event_wire(0x61, SOURCE_SEQUENCE + 301, None, 1_785_853_500_000_000_000);
    let appended = server.request("POST", "/v1/events:append", &parent);
    assert_eq!(appended.status, 200);
    let recovered = server.request_with_timeline_capability("GET", TIMELINE_BASE, &[]);
    assert_eq!(recovered.status, 200);
}

fn assert_timeline_resource_bound_invalidates_continuation(server: &Server) {
    for index in 0_u8..41 {
        let wire = candidate_event_wire(
            0x70 + index,
            SOURCE_SEQUENCE + 400 + u64::from(index),
            MCAP_SHA256,
        );
        let appended = server.request("POST", "/v1/events:append", &wire);
        assert_eq!(appended.status, 200);
    }
    let first = server.request_with_timeline_capability("GET", TIMELINE_BASE, &[]);
    assert_eq!(first.status, 200);
    let cursor = first.json["next_page_cursor"].as_str().unwrap().to_owned();
    let mut snapshot_event_count = first.json["events"].as_array().unwrap().len();
    let mut page_cursor = Some(cursor.clone());
    while let Some(page_cursor_value) = page_cursor {
        let page = server.request_with_timeline_capability(
            "GET",
            &format!("{TIMELINE_BASE}&page_cursor={page_cursor_value}"),
            &[],
        );
        assert_eq!(page.status, 200);
        snapshot_event_count += page.json["events"].as_array().unwrap().len();
        page_cursor = page.json["next_page_cursor"].as_str().map(str::to_owned);
    }
    assert_eq!(snapshot_event_count, 64);

    let sixty_fifth = candidate_event_wire(0x99, SOURCE_SEQUENCE + 500, MCAP_SHA256);
    let appended = server.request("POST", "/v1/events:append", &sixty_fifth);
    assert_eq!(appended.status, 200);
    let bounded = server.request_with_timeline_capability(
        "GET",
        &format!("{TIMELINE_BASE}&page_cursor={cursor}"),
        &[],
    );
    assert_eq!(bounded.status, 413);
    assert_eq!(bounded.json["error"]["code"], "ENGRAM_RESOURCE_LIMIT");
    assert!(bounded.json["error"]["suggested_recovery"]
        .as_str()
        .unwrap()
        .contains("64 events and 4 MiB"));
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
    assert_eq!(missing_event.json["error"], missing_reference.json["error"]);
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
    candidate_event_wire(0x11, SOURCE_SEQUENCE + 100, [0; 32])
}

fn candidate_event_wire(
    event_id_last_byte: u8,
    source_sequence: u64,
    parent_sha256: [u8; 32],
) -> Vec<u8> {
    candidate_event_wire_with_replay(
        event_id_last_byte,
        source_sequence,
        parent_sha256,
        None,
        None,
    )
}

fn candidate_replay_event_wire(
    event_id_last_byte: u8,
    source_sequence: u64,
    causal_parent_last_byte: Option<u8>,
    observed_at_ns: u64,
) -> Vec<u8> {
    candidate_event_wire_with_replay(
        event_id_last_byte,
        source_sequence,
        MCAP_SHA256,
        causal_parent_last_byte,
        Some(observed_at_ns),
    )
}

fn candidate_event_wire_with_replay(
    event_id_last_byte: u8,
    source_sequence: u64,
    parent_sha256: [u8; 32],
    causal_parent_last_byte: Option<u8>,
    observed_at_ns: Option<u64>,
) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event.event_id[15] = event_id_last_byte;
    event.source_sequence = Some(source_sequence);
    event.causal_parent_ids = causal_parent_last_byte.map_or_else(Vec::new, |last_byte| {
        let mut parent = event.event_id.clone();
        parent[15] = last_byte;
        vec![parent]
    });
    if let Some(observed_at_ns) = observed_at_ns {
        event.observed_at = Some(timestamp(observed_at_ns));
        event.hlc.as_mut().unwrap().physical_time_ms =
            i64::try_from(observed_at_ns / 1_000_000).unwrap();
    }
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
        Self::start_with_optional_assessment_sqlite(database, None, evidence_root, evidence_catalog)
    }

    fn start_with_assessment_sqlite(
        database: &Path,
        assessment_database: &Path,
        evidence_root: &Path,
        evidence_catalog: &Path,
    ) -> Self {
        Self::start_with_optional_assessment_sqlite(
            database,
            Some(assessment_database),
            evidence_root,
            evidence_catalog,
        )
    }

    fn start_with_optional_assessment_sqlite(
        database: &Path,
        assessment_database: Option<&Path>,
        evidence_root: &Path,
        evidence_catalog: &Path,
    ) -> Self {
        let reservation = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = reservation.local_addr().unwrap();
        drop(reservation);

        let mut command = Command::new(env!("CARGO_BIN_EXE_engram-http"));
        command
            .args(["--listen", &address.to_string(), "--database"])
            .arg(database)
            .arg("--evidence-root")
            .arg(evidence_root)
            .arg("--evidence-catalog")
            .arg(evidence_catalog)
            .env("ENGRAM_LOCAL_EVIDENCE_CAPABILITY", EVIDENCE_CAPABILITY)
            .env("ENGRAM_LOCAL_TIMELINE_CAPABILITY", TIMELINE_CAPABILITY)
            .env(
                "ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET",
                TIMELINE_CURSOR_SECRET,
            )
            .env(
                "ENGRAM_LOCAL_TIMELINE_TENANT_ID",
                "01989abc-0000-7000-8000-000000000002",
            )
            .env(
                "ENGRAM_LOCAL_TIMELINE_SITE_ID",
                "01989abc-0000-7000-8000-000000000003",
            )
            .env(
                "ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID",
                "01989abc-0000-7000-8000-000000000004",
            )
            .env("ENGRAM_LOCAL_TIMELINE_PURPOSE", "local-inspection")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(assessment_database) = assessment_database {
            command
                .env("ENGRAM_ASSESSMENT_STORE", "sqlite")
                .env("ENGRAM_ASSESSMENT_SQLITE_PATH", assessment_database);
        }
        let child = command.spawn().unwrap();
        let server = Self { child, address };

        for _ in 0..100 {
            if TcpStream::connect(address).is_ok() {
                return server;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("engram-http did not listen on {address}");
    }

    fn start_hub_proxy(database: &Path, hub_address: SocketAddr) -> Self {
        let reservation = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = reservation.local_addr().unwrap();
        drop(reservation);

        let child = Command::new(env!("CARGO_BIN_EXE_engram-http"))
            .args(["--listen", &address.to_string(), "--database"])
            .arg(database)
            .env("ENGRAM_LOCAL_EVIDENCE_CAPABILITY", EVIDENCE_CAPABILITY)
            .env(
                "ENGRAM_LOCAL_HUB_EVIDENCE_ORIGIN",
                format!("http://{hub_address}"),
            )
            .env(
                "ENGRAM_LOCAL_HUB_EVIDENCE_CAPABILITY",
                HUB_EVIDENCE_CAPABILITY,
            )
            .env(
                "ENGRAM_LOCAL_HUB_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS",
                "2000",
            )
            .env("ENGRAM_LOCAL_TIMELINE_CAPABILITY", TIMELINE_CAPABILITY)
            .env(
                "ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET",
                TIMELINE_CURSOR_SECRET,
            )
            .env(
                "ENGRAM_LOCAL_TIMELINE_TENANT_ID",
                "01989abc-0000-7000-8000-000000000002",
            )
            .env(
                "ENGRAM_LOCAL_TIMELINE_SITE_ID",
                "01989abc-0000-7000-8000-000000000003",
            )
            .env(
                "ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID",
                "01989abc-0000-7000-8000-000000000004",
            )
            .env("ENGRAM_LOCAL_TIMELINE_PURPOSE", "local-inspection")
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

    fn request_with_timeline_capability(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
    ) -> HttpResponse {
        self.request_with_headers(
            method,
            path,
            body,
            &[("X-Engram-Timeline-Capability", TIMELINE_CAPABILITY)],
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

struct FakeHub {
    address: SocketAddr,
    request: Arc<Mutex<Option<String>>>,
    thread: Option<JoinHandle<()>>,
}

impl FakeHub {
    fn start() -> Self {
        Self::start_response("200 OK", "application/json", Self::success_body())
    }

    fn success_body() -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "event_id": "01989abc-0000-7000-8000-000000000001",
            "reference_ordinal": "0",
            "evidence_id": "01989abc-0000-7000-8000-000000000009",
            "selector_profile": "mcap-log-time-channel-order-half-open-v0",
            "content_sha256": "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
            "file_bytes": "857",
            "privacy_class": "SENSITIVE_PERSONAL",
            "topic": "/camera/front/raw",
            "selection": {
                "start_time_ns": MATCH_TIME.to_string(),
                "end_time_exclusive_ns": null,
                "frame_start": null,
                "frame_end_exclusive": null
            },
            "messages": [{
                "message_ordinal": "0",
                "channel_message_ordinal": "0",
                "channel_id": "1",
                "log_time_ns": "1700000000000000101",
                "publish_time_ns": "1700000000000000100"
            }, {
                "message_ordinal": "2",
                "channel_message_ordinal": "1",
                "channel_id": "1",
                "log_time_ns": "1700000000000000101",
                "publish_time_ns": "1700000000000000102"
            }]
        }))
        .unwrap()
    }

    fn changed() -> Self {
        Self::start_response(
            "409 Conflict",
            "application/json",
            serde_json::to_vec(&serde_json::json!({
                "upstream_private_error": "sentinel-private-upstream-error"
            }))
            .unwrap(),
        )
    }

    fn wrong_content_type() -> Self {
        Self::start_response("200 OK", "text/plain", Self::success_body())
    }

    fn unknown_success_field() -> Self {
        let mut body: serde_json::Value = serde_json::from_slice(&Self::success_body()).unwrap();
        body["locator"] = serde_json::json!("sentinel-private-locator");
        Self::start_response(
            "200 OK",
            "application/json",
            serde_json::to_vec(&body).unwrap(),
        )
    }

    fn start_response(status: &'static str, content_type: &'static str, body: Vec<u8>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let request = Arc::new(Mutex::new(None));
        let captured = Arc::clone(&request);
        let thread = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut wire = Vec::new();
            let mut chunk = [0_u8; 4096];
            while !wire.windows(4).any(|part| part == b"\r\n\r\n") {
                let read = stream.read(&mut chunk).unwrap();
                if read == 0 {
                    break;
                }
                wire.extend_from_slice(&chunk[..read]);
            }
            *captured.lock().unwrap() = Some(String::from_utf8(wire).unwrap());
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        });
        Self {
            address,
            request,
            thread: Some(thread),
        }
    }

    fn finish(mut self) -> String {
        self.thread.take().unwrap().join().unwrap();
        self.request.lock().unwrap().take().unwrap()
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
