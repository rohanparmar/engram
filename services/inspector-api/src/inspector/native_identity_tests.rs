//! HTTP refusal tests with no canonical data or database owner.
use super::*;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode};
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tower::ServiceExt as _;

const TOKEN: &str = "native-identity-http-test-capability-0123456789";
const IMPORT: &str = "01950000-0000-7000-8000-000000000601";

fn app() -> Router {
    // Isolate the transport boundary: accepted local credential, absent read owner.
    // No successful canonical/native response is fabricated by these tests.
    let mut state = InspectorHttpState::disabled();
    state.capability_hash = Some(blake3::derive_key(
        CAPABILITY_HASH_CONTEXT,
        TOKEN.as_bytes(),
    ));
    router(state)
}
fn path(endpoint: &str) -> String {
    format!("/v1/homewalk/imports/{IMPORT}/{endpoint}")
}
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
async fn assert_error(response: Response, status: StatusCode, code: &str) {
    assert_eq!(response.status(), status);
    assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
    assert_eq!(
        response.headers().get("vary").unwrap(),
        "X-Engram-Memory-Capability"
    );
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(!text.contains(TOKEN));
    assert!(!text.contains(IMPORT));
    assert!(!text.contains("private-query-value"));
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], code);
    assert_eq!(body["error"]["related_object_ids"], serde_json::json!([]));
}

#[tokio::test]
async fn native_source_denies_before_parsing_or_polling_body() {
    for endpoint in ["identity", "measurements"] {
        for credential in [None, Some("wrong-native-identity-capability-0123456789")] {
            let polls = Arc::new(AtomicUsize::new(0));
            let mut request = Request::builder()
                .uri(format!(
                    "/v1/homewalk/imports/not-a-uuid/{endpoint}?private-query-value"
                ))
                .header("content-encoding", "gzip");
            if let Some(value) = credential {
                request = request.header(MEMORY_CAPABILITY_HEADER, value);
            }
            let response = tokio::time::timeout(
                Duration::from_secs(1),
                app().oneshot(
                    request
                        .body(Body::new(PendingBody(Arc::clone(&polls))))
                        .unwrap(),
                ),
            )
            .await
            .expect("unauthorized request must not wait for its body")
            .unwrap();
            assert_eq!(polls.load(Ordering::SeqCst), 0);
            assert_error(
                response,
                StatusCode::FORBIDDEN,
                "ENGRAM_MEMORY_ACCESS_DENIED",
            )
            .await;
        }
    }
}

#[tokio::test]
async fn native_source_rejects_noncanonical_request_shapes() {
    for endpoint in ["identity", "measurements"] {
        let cases = [
        (format!("{}?private-query-value", path(endpoint)), None, ""),
        (format!("{}?", path(endpoint)), None, ""),
        (path(endpoint), Some("identity"), ""),
        (path(endpoint), Some("gzip"), ""),
        (path(endpoint), None, "x"),
        (path(endpoint), None, "too-long"),
        (
            format!("/v1/homewalk/imports/not-a-uuid/{endpoint}"),
            None,
            "",
        ),
        (
            format!("/v1/homewalk/imports/01950000-0000-4000-8000-000000000601/{endpoint}"),
            None,
            "",
        ),
        (
            format!("/v1/homewalk/imports/%30%31%39%35%30%30%30%30-0000-7000-8000-000000000601/{endpoint}"),
            None,
            "",
        ),
    ];
        for (uri, encoding, body) in cases {
            let mut request = Request::builder()
                .uri(uri)
                .header(MEMORY_CAPABILITY_HEADER, TOKEN);
            if let Some(value) = encoding {
                request = request.header("content-encoding", value);
            }
            let response = app()
                .oneshot(request.body(Body::from(body)).unwrap())
                .await
                .unwrap();
            assert_error(response, StatusCode::BAD_REQUEST, "ENGRAM_INVALID_ARGUMENT").await;
        }
    }
}

#[tokio::test]
async fn native_source_authenticated_body_has_a_deadline() {
    for endpoint in ["identity", "measurements"] {
        let polls = Arc::new(AtomicUsize::new(0));
        let response = tokio::time::timeout(
            Duration::from_secs(4),
            app().oneshot(
                Request::builder()
                    .uri(path(endpoint))
                    .header(MEMORY_CAPABILITY_HEADER, TOKEN)
                    .body(Body::new(PendingBody(Arc::clone(&polls))))
                    .unwrap(),
            ),
        )
        .await
        .expect("authenticated body must hit the two-second read deadline")
        .unwrap();
        assert!(polls.load(Ordering::SeqCst) > 0);
        assert_error(response, StatusCode::BAD_REQUEST, "ENGRAM_INVALID_ARGUMENT").await;
    }
}

#[tokio::test]
async fn native_source_missing_owner_is_generic_and_not_cached() {
    for endpoint in ["identity", "measurements"] {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri(path(endpoint))
                    .header(MEMORY_CAPABILITY_HEADER, TOKEN)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_error(
            response,
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
        )
        .await;
    }
}
