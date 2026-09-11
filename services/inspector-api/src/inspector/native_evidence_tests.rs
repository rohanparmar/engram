//! Public current-evidence route refusal before any source owner is installed.
use super::*;
use axum::body::{Body, Bytes};
use axum::http::Request;
use std::convert::Infallible;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use tower::ServiceExt as _;

const MEMORY: &str = "native-evidence-memory-capability-0123456789";
const EVIDENCE: &str = "native-evidence-separate-capability-0123456789";

struct PendingBody(Arc<AtomicUsize>);
impl hyper::body::Body for PendingBody {
    type Data = Bytes;
    type Error = Infallible;
    fn poll_frame(
        self: Pin<&mut Self>,
        _context: &mut Context<'_>,
    ) -> Poll<Option<Result<hyper::body::Frame<Self::Data>, Self::Error>>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Poll::Pending
    }
}

#[tokio::test]
async fn native_evidence_denies_before_parsing_or_polling_body() {
    for (memory, evidence) in [
        (None, None),
        (Some(MEMORY), None),
        (None, Some(EVIDENCE)),
        (Some(EVIDENCE), Some(MEMORY)),
        (Some(MEMORY), Some("wrong-evidence-capability-0123456789")),
    ] {
        let mut state = InspectorHttpState::disabled();
        state.capability_hash = Some(blake3::derive_key(
            CAPABILITY_HASH_CONTEXT,
            MEMORY.as_bytes(),
        ));
        state = state.with_native_evidence_capability(EVIDENCE).unwrap();
        let polls = Arc::new(AtomicUsize::new(0));
        let mut request = Request::builder()
            .uri("/v1/homewalk/imports/not-an-import/evidence/not-an-event/00?private-query-value")
            .header("content-encoding", "gzip");
        if let Some(value) = memory {
            request = request.header(MEMORY_CAPABILITY_HEADER, value);
        }
        if let Some(value) = evidence {
            request = request.header("X-Engram-Evidence-Capability", value);
        }
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            router(state).oneshot(
                request
                    .body(Body::new(PendingBody(Arc::clone(&polls))))
                    .unwrap(),
            ),
        )
        .await
        .expect("unauthorized source evidence must not await body input")
        .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::FORBIDDEN);
        assert_eq!(polls.load(Ordering::SeqCst), 0);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(
            response.headers()["vary"],
            "X-Engram-Memory-Capability, X-Engram-Evidence-Capability"
        );
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        let text = std::str::from_utf8(&body).unwrap();
        for protected in [
            MEMORY,
            EVIDENCE,
            "private-query-value",
            "not-an-event",
            "not-an-import",
        ] {
            assert!(!text.contains(protected));
        }
        let error: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(error["error"]["related_object_ids"], serde_json::json!([]));
        assert!(error.get("messages").is_none());
    }
}

const IMPORT: &str = "01950000-0000-7000-8000-000000000001";
const EVENT: &str = "01950000-0000-7000-8000-000000000002";
fn path(ordinal: &str) -> String {
    format!("/v1/homewalk/imports/{IMPORT}/evidence/{EVENT}/{ordinal}")
}
fn gated_state() -> InspectorHttpState {
    let mut state = InspectorHttpState::disabled();
    state.capability_hash = Some(blake3::derive_key(
        CAPABILITY_HASH_CONTEXT,
        MEMORY.as_bytes(),
    ));
    state.with_native_evidence_capability(EVIDENCE).unwrap()
}
async fn refusal(response: Response, status: axum::http::StatusCode) {
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(
        response.headers()["vary"],
        "X-Engram-Memory-Capability, X-Engram-Evidence-Capability"
    );
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    for secret in [MEMORY, EVIDENCE, IMPORT, EVENT, "private-query-value"] {
        assert!(!text.contains(secret));
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["related_object_ids"], serde_json::json!([]));
    assert!(body.get("messages").is_none());
}

#[tokio::test]
async fn native_evidence_rejects_noncanonical_requests_after_both_gates() {
    let mut cases = vec![
        (format!("{}?private-query-value", path("0")), None, ""),
        (format!("{}?", path("0")), None, ""),
        (path("0"), Some("identity"), ""),
        (path("0"), Some("gzip"), ""),
        (path("0"), None, "x"),
        (path("0"), None, "xx"),
        (path("0").replace(IMPORT, "not-an-import"), None, ""),
        (
            path("0").replace(EVENT, "01950000-0000-4000-8000-000000000002"),
            None,
            "",
        ),
        (
            path("0").replace(EVENT, "%30%31950000-0000-7000-8000-000000000002"),
            None,
            "",
        ),
    ];
    for ordinal in [
        "00",
        "01",
        "+1",
        "-1",
        "256",
        "1.0",
        "%30",
        " 1",
        "999999999999999999999999",
    ] {
        // Space cannot be represented in an HTTP URI; its encoded form must refuse too.
        cases.push((path(ordinal).replace(' ', "%20"), None, ""));
    }
    for (uri, encoding, body) in cases {
        let mut request = Request::builder()
            .uri(uri)
            .header(MEMORY_CAPABILITY_HEADER, MEMORY)
            .header("X-Engram-Evidence-Capability", EVIDENCE);
        if let Some(value) = encoding {
            request = request.header("content-encoding", value);
        }
        let response = router(gated_state())
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        refusal(response, axum::http::StatusCode::BAD_REQUEST).await;
    }
}

#[tokio::test]
async fn native_evidence_independent_duplicate_and_swapped_headers_refuse() {
    for header in [MEMORY_CAPABILITY_HEADER, "x-engram-evidence-capability"] {
        let request = Request::builder()
            .uri(path("0"))
            .header(MEMORY_CAPABILITY_HEADER, MEMORY)
            .header("x-engram-evidence-capability", EVIDENCE)
            .header(header, "duplicate-private-capability-0123456789")
            .body(Body::empty())
            .unwrap();
        refusal(
            router(gated_state()).oneshot(request).await.unwrap(),
            axum::http::StatusCode::FORBIDDEN,
        )
        .await;
    }
    let request = Request::builder()
        .uri(path("0"))
        .header(MEMORY_CAPABILITY_HEADER, EVIDENCE)
        .header("x-engram-evidence-capability", MEMORY)
        .body(Body::empty())
        .unwrap();
    refusal(
        router(gated_state()).oneshot(request).await.unwrap(),
        axum::http::StatusCode::FORBIDDEN,
    )
    .await;
}

#[tokio::test]
async fn native_evidence_valid_paths_preserve_absent_owner_refusal() {
    for ordinal in ["0", "255"] {
        let request = Request::builder()
            .uri(path(ordinal))
            .header(MEMORY_CAPABILITY_HEADER, MEMORY)
            .header("x-engram-evidence-capability", EVIDENCE)
            .body(Body::empty())
            .unwrap();
        refusal(
            router(gated_state()).oneshot(request).await.unwrap(),
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
        )
        .await;
    }
}

#[tokio::test]
async fn native_evidence_authorized_pending_body_has_deadline() {
    let polls = Arc::new(AtomicUsize::new(0));
    let request = Request::builder()
        .uri(path("0"))
        .header(MEMORY_CAPABILITY_HEADER, MEMORY)
        .header("x-engram-evidence-capability", EVIDENCE)
        .body(Body::new(PendingBody(Arc::clone(&polls))))
        .unwrap();
    let response = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        router(gated_state()).oneshot(request),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(polls.load(Ordering::SeqCst) > 0);
    refusal(response, axum::http::StatusCode::BAD_REQUEST).await;
}

#[test]
fn native_evidence_capability_configuration_rejects_invalid_tokens() {
    for token in [
        "",
        "short",
        "native-evidence-capability-with-newline-0123456789\n",
    ] {
        assert!(InspectorHttpState::disabled()
            .with_native_evidence_capability(token)
            .is_err());
    }
}

#[tokio::test]
async fn native_evidence_uninstalled_gate_refuses_even_both_valid_headers() {
    let mut state = InspectorHttpState::disabled();
    state.capability_hash = Some(blake3::derive_key(
        CAPABILITY_HASH_CONTEXT,
        MEMORY.as_bytes(),
    ));
    let request = Request::builder()
        .uri(path("0"))
        .header(MEMORY_CAPABILITY_HEADER, MEMORY)
        .header("x-engram-evidence-capability", EVIDENCE)
        .body(Body::empty())
        .unwrap();
    refusal(
        router(state).oneshot(request).await.unwrap(),
        axum::http::StatusCode::FORBIDDEN,
    )
    .await;
}
