#![forbid(unsafe_code)]

//! Emits representative live Axum responses for `OpenAPI` conformance checks.

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::Request;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use engram_core::proto::{ArtifactVersion, Compression};
use engram_hub::append::AppendEvents;
use engram_hub::append::{
    draft_batch_hash, AppendAdmissionScope, AppendEventResult, AppendFuture, AppendReply,
    AppendStatus, EventBatchSink, TrustedEventScope,
};
use engram_hub::http::events::router;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const PURPOSE: &str = "fixture";

struct ContractSink;

impl EventBatchSink for ContractSink {
    fn append<'a>(
        &'a self,
        _scope: &'a TrustedEventScope,
        _robot_boot_id: Uuid,
        event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        Box::pin(async move {
            Ok(AppendReply {
                results: event_wires
                    .iter()
                    .map(|_| AppendEventResult {
                        event_id: Some(uuid(EVENT_ID)),
                        status: AppendStatus::Accepted,
                        reason: None,
                        admission_scope: AppendAdmissionScope::LocalDevelopmentOnly,
                    })
                    .collect(),
                highest_durable_source_sequence: Some(7),
                update_hints: vec![ArtifactVersion {
                    name: "schema".to_owned(),
                    version: "draft".to_owned(),
                    content_hash: vec![0x42; 32],
                }],
                server_time: None,
            })
        })
    }
}

#[tokio::main]
async fn main() {
    let scope = TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRINCIPAL_ID),
        uuid(ROBOT_ID),
        PURPOSE,
    )
    .unwrap();
    let app = router(Arc::new(AppendEvents::new(ContractSink)), scope);
    let body = request_body();
    let key = idempotency_key();
    let success = app
        .clone()
        .oneshot(request(&body, Some(&key)))
        .await
        .unwrap();
    let problem = app.oneshot(request(&body, None)).await.unwrap();

    println!(
        "{}",
        json!({
            "success": response_fixture(success).await,
            "problem": response_fixture(problem).await,
        })
    );
}

async fn response_fixture(response: axum::response::Response) -> Value {
    let status = response.status().as_u16();
    let content_type = response.headers()["content-type"]
        .to_str()
        .unwrap()
        .to_owned();
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    json!({
        "status": status,
        "contentType": content_type,
        "body": serde_json::from_slice::<Value>(&body).unwrap(),
    })
}

fn request_body() -> Vec<u8> {
    let event_wires = vec![vec![0x08, 0x01]];
    serde_json::to_vec(&json!({
        "context": RequestContextJson {
            principal_id: STANDARD.encode(uuid(PRINCIPAL_ID).as_bytes()),
            tenant_id: STANDARD.encode(uuid(TENANT_ID).as_bytes()),
            site_id: STANDARD.encode(uuid(SITE_ID).as_bytes()),
            robot_id: STANDARD.encode(uuid(ROBOT_ID).as_bytes()),
            purpose: PURPOSE,
        },
        "robotBootId": STANDARD.encode(uuid(ROBOT_BOOT_ID).as_bytes()),
        "eventWires": event_wires.iter().map(|wire| STANDARD.encode(wire)).collect::<Vec<_>>(),
        "compression": Compression::None.as_str_name(),
        "batchHash": STANDARD.encode(draft_batch_hash(&event_wires)),
    }))
    .unwrap()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RequestContextJson<'a> {
    principal_id: String,
    tenant_id: String,
    site_id: String,
    robot_id: String,
    purpose: &'a str,
}

fn idempotency_key() -> String {
    let event_wires = vec![vec![0x08, 0x01]];
    format!("sha256:{}", STANDARD.encode(draft_batch_hash(&event_wires)))
}

fn request(body: &[u8], key: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/v1/events:append")
        .header("content-type", "application/json");
    if let Some(key) = key {
        builder = builder.header("idempotency-key", key);
    }
    builder.body(Body::from(body.to_vec())).unwrap()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}
