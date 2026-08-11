use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::EventEnvelope;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::append::{draft_batch_hash, AppendEvents, EdgeEventBatchSink, TrustedEventScope};
use engram_hub::http::events::router;
use engram_ledger::EdgeLedger;
use prost::Message;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const PURPOSE: &str = "fixture";

#[tokio::test]
#[allow(clippy::too_many_lines, reason = "one ordered HTTP contract scenario")]
async fn http_append_requires_event_batch_bound_idempotency_and_replays_without_effects() {
    let database = temporary_database();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let ledger = EdgeLedger::open_local_candidate(&database, &policy).unwrap();
    let sink = EdgeEventBatchSink::new(ledger, vec![evidence_object_schema_registration()], policy)
        .unwrap();
    let app = router(
        Arc::new(AppendEvents::new(sink)),
        TrustedEventScope::new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(PRINCIPAL_ID),
            uuid(ROBOT_ID),
            PURPOSE,
        )
        .unwrap(),
    );
    let body = request_body();
    let key = idempotency_key();

    let accepted = app
        .clone()
        .oneshot(request(&body, Some(&key)))
        .await
        .unwrap();
    assert_eq!(accepted.status(), StatusCode::OK);
    let accepted = response_json(accepted).await;
    assert_eq!(
        accepted["results"][0]["status"],
        "EVENT_APPEND_STATUS_ACCEPTED"
    );
    assert_eq!(
        accepted["highestDurableSourceSequence"],
        EventEnvelope::decode(GOLDEN_WIRE)
            .unwrap()
            .source_sequence
            .unwrap()
            .to_string()
    );

    let duplicate = app
        .clone()
        .oneshot(request(&body, Some(&key)))
        .await
        .unwrap();
    assert_eq!(duplicate.status(), StatusCode::OK);
    assert_eq!(
        response_json(duplicate).await["results"][0]["status"],
        "EVENT_APPEND_STATUS_DUPLICATE"
    );

    let missing = app.clone().oneshot(request(&body, None)).await.unwrap();
    assert_eq!(missing.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        missing.headers()["content-type"],
        "application/problem+json"
    );
    assert!(response_json(missing).await["humanSafeMessage"].is_string());

    let conflict = app
        .clone()
        .oneshot(request(
            &body,
            Some("sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
        ))
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(
        response_json(conflict).await["reasonCode"],
        "EVENT_APPEND_REASON_CODE_IDEMPOTENCY_CONFLICT"
    );

    let conflicting_key = "sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    for keys in [
        [key.as_str(), conflicting_key],
        [conflicting_key, key.as_str()],
    ] {
        let duplicate_headers = app
            .clone()
            .oneshot(request_with_keys(&body, &keys))
            .await
            .unwrap();
        assert_eq!(duplicate_headers.status(), StatusCode::CONFLICT);
        assert_eq!(
            response_json(duplicate_headers).await["reasonCode"],
            "EVENT_APPEND_REASON_CODE_IDEMPOTENCY_CONFLICT"
        );
    }

    let mut too_many_empty_wires: Value = serde_json::from_slice(&body).unwrap();
    too_many_empty_wires["eventWires"] = Value::Array(vec![Value::String(String::new()); 65]);
    let too_many_empty_wires = serde_json::to_vec(&too_many_empty_wires).unwrap();
    let bounded = app
        .clone()
        .oneshot(request(&too_many_empty_wires, Some(&key)))
        .await
        .unwrap();
    assert_eq!(bounded.status(), StatusCode::BAD_REQUEST);

    let mut oversized_encoded_wire: Value = serde_json::from_slice(&body).unwrap();
    let maximum_encoded_wire = (1024_usize * 1024).div_ceil(3) * 4;
    oversized_encoded_wire["eventWires"] = json!(["A".repeat(maximum_encoded_wire + 1)]);
    let oversized_encoded_wire = serde_json::to_vec(&oversized_encoded_wire).unwrap();
    let bounded = app
        .clone()
        .oneshot(request(&oversized_encoded_wire, Some(&key)))
        .await
        .unwrap();
    assert_eq!(bounded.status(), StatusCode::PAYLOAD_TOO_LARGE);

    let mut spoofed_limit_error: Value = serde_json::from_slice(&body).unwrap();
    spoofed_limit_error["an encoded eventWires entry exceeds 1 MiB"] = json!(true);
    let spoofed_limit_error = serde_json::to_vec(&spoofed_limit_error).unwrap();
    let malformed = app
        .clone()
        .oneshot(request(&spoofed_limit_error, Some(&key)))
        .await
        .unwrap();
    assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);

    let mut bad_hash_body: Value = serde_json::from_slice(&body).unwrap();
    bad_hash_body["batchHash"] = json!(STANDARD.encode([0; 32]));
    let bad_hash_body = serde_json::to_vec(&bad_hash_body).unwrap();
    let bad_hash = app
        .clone()
        .oneshot(request(
            &bad_hash_body,
            Some("sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
        ))
        .await
        .unwrap();
    assert_eq!(bad_hash.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        response_json(bad_hash).await["reasonCode"],
        "EVENT_APPEND_REASON_CODE_BATCH_HASH_MISMATCH"
    );

    let mut delegated_body: Value = serde_json::from_slice(&body).unwrap();
    delegated_body["context"]["onBehalfOfId"] =
        json!(STANDARD.encode(uuid(PRINCIPAL_ID).as_bytes()));
    let delegated_body = serde_json::to_vec(&delegated_body).unwrap();
    let forbidden = app
        .clone()
        .oneshot(request(&delegated_body, Some(&key)))
        .await
        .unwrap();
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let mut compressed_body: Value = serde_json::from_slice(&body).unwrap();
    compressed_body["compression"] = json!("COMPRESSION_GZIP");
    let compressed_body = serde_json::to_vec(&compressed_body).unwrap();
    let unsupported = app
        .clone()
        .oneshot(request(&compressed_body, Some(&key)))
        .await
        .unwrap();
    assert_eq!(unsupported.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        response_json(unsupported).await["reasonCode"],
        "EVENT_APPEND_REASON_CODE_UNSUPPORTED_COMPRESSION"
    );

    let oversized = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/events:append")
                .header("content-type", "application/json")
                .body(Body::from(vec![b' '; 6 * 1024 * 1024 + 1]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(oversized.status(), StatusCode::PAYLOAD_TOO_LARGE);

    remove_database(&database);
}

fn request_body() -> Vec<u8> {
    let wires = vec![GOLDEN_WIRE.to_vec()];
    serde_json::to_vec(&json!({
        "context": {
            "principalId": STANDARD.encode(uuid(PRINCIPAL_ID).as_bytes()),
            "tenantId": STANDARD.encode(uuid(TENANT_ID).as_bytes()),
            "siteId": STANDARD.encode(uuid(SITE_ID).as_bytes()),
            "robotId": STANDARD.encode(uuid(ROBOT_ID).as_bytes()),
            "purpose": PURPOSE
        },
        "robotBootId": STANDARD.encode(uuid(ROBOT_BOOT_ID).as_bytes()),
        "eventWires": [STANDARD.encode(GOLDEN_WIRE)],
        "compression": "COMPRESSION_NONE",
        "batchHash": STANDARD.encode(draft_batch_hash(&wires))
    }))
    .unwrap()
}

fn idempotency_key() -> String {
    let wires = vec![GOLDEN_WIRE.to_vec()];
    format!("sha256:{}", STANDARD.encode(draft_batch_hash(&wires)))
}

fn request(body: &[u8], key: Option<&str>) -> Request<Body> {
    request_with_keys(body, key.as_slice())
}

fn request_with_keys(body: &[u8], keys: &[&str]) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/v1/events:append")
        .header("content-type", "application/json");
    for key in keys {
        builder = builder.header("idempotency-key", *key);
    }
    builder.body(Body::from(body.to_vec())).unwrap()
}

async fn response_json(response: axum::response::Response) -> Value {
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn temporary_database() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("engram-m1-006-http-{}.sqlite", std::process::id()))
}

fn remove_database(path: &std::path::Path) {
    for suffix in ["", "-shm", "-wal"] {
        let candidate = std::path::PathBuf::from(format!("{}{suffix}", path.display()));
        let _ = std::fs::remove_file(candidate);
    }
}
