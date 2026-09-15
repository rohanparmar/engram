//! Real router denial order, closed input and immutable response correlations.
use super::*;
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use engram_core::proto::{EngramErrorCode, HomewalkFailure};
use tokio::sync::Mutex;
use tower::ServiceExt as _;

const CONTRACT: &str = "engram.homewalk-source-evidence/v1";

async fn denied_without_body(router: &Router, memory: &str, evidence: &str) {
    let polled = Arc::new(AtomicBool::new(false));
    let observed = polled.clone();
    let body = Body::from_stream(tokio_stream::iter(std::iter::once_with(move || {
        observed.store(true, Ordering::SeqCst);
        Ok::<_, std::io::Error>(axum::body::Bytes::from_static(b"private-input"))
    })));
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/homewalk/source-imports/invalid/evidence/invalid/00/mcap?invalid=true")
                .header("x-engram-memory-capability", memory)
                .header("x-engram-evidence-capability", evidence)
                .header("x-engram-homewalk-contract", "unsupported")
                .body(body)
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(
        response.headers()["vary"],
        "X-Engram-Memory-Capability, X-Engram-Evidence-Capability"
    );
    assert!(!polled.load(Ordering::SeqCst));
    let failure =
        HomewalkFailure::decode(to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
    assert_eq!(failure.code, EngramErrorCode::Unauthorized as i32);
    assert!(!failure.retryable);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_http_checks_both_current_grants_and_policy_before_input() {
    let Admitted {
        mut run,
        memory,
        evidence,
        ..
    } = Box::pin(admitted()).await;
    let other_actor = run
        .store
        .issue(
            fixture::id(&run.all["source_actors"]["human"]),
            SourceRole::Human,
            CapabilityKind::EvidenceRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let store = Arc::new(Mutex::new(run.store));
    let router = engram_hub::http::homewalk::router_with_native_import(
        store.clone(),
        fixture::profile(),
        run.owner,
    );
    let before = run.control.native_lookups.load(Ordering::SeqCst);
    let memory_header = memory.secret().expose_header();
    let evidence_header = evidence.secret().expose_header();
    let other_header = other_actor.secret().expose_header();
    for (m, e) in [
        ("", evidence_header.as_str()),
        (memory_header.as_str(), ""),
        (evidence_header.as_str(), memory_header.as_str()),
        (memory_header.as_str(), memory_header.as_str()),
        (memory_header.as_str(), other_header.as_str()),
    ] {
        denied_without_body(&router, m, e).await;
    }
    store
        .lock()
        .await
        .revoke(evidence.grant_id())
        .await
        .unwrap();
    denied_without_body(&router, &memory_header, &evidence_header).await;
    let replacement = store
        .lock()
        .await
        .issue(
            fixture::id(&run.all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::EvidenceRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("CREATE POLICY evidence_hide_current_policy ON engram.site_event_local_policy AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    denied_without_body(
        &router,
        &memory_header,
        &replacement.secret().expose_header(),
    )
    .await;
    assert_eq!(run.control.native_lookups.load(Ordering::SeqCst), before);
    drop(run.directory);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered public HTTP input and nonmember refusal matrix"
)]
async fn source_only_evidence_http_rejects_unsupported_or_unbounded_input_and_nonmembers() {
    let Admitted {
        run,
        memory,
        evidence,
        selection,
        ..
    } = Box::pin(admitted()).await;
    let path = format!(
        "/v1/homewalk/source-imports/{}/evidence/{}/0",
        selection.import_id(),
        selection.event_id()
    );
    let router = engram_hub::http::homewalk::router_with_native_import(
        Arc::new(Mutex::new(run.store)),
        fixture::profile(),
        run.owner,
    );
    let cases = [
        (
            format!("{path}?unexpected=1"),
            CONTRACT,
            "",
            "",
            StatusCode::BAD_REQUEST,
        ),
        (
            path.clone(),
            "engram.native-source-evidence/draft-v1",
            "",
            "",
            StatusCode::BAD_REQUEST,
        ),
        (path.clone(), "", "", "", StatusCode::BAD_REQUEST),
        (
            path.clone(),
            CONTRACT,
            "gzip",
            "",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (path.clone(), CONTRACT, "", "x", StatusCode::BAD_REQUEST),
        (path.clone(), CONTRACT, "", "xx", StatusCode::BAD_REQUEST),
        (
            format!("{}00", &path[..path.len() - 1]),
            CONTRACT,
            "",
            "",
            StatusCode::BAD_REQUEST,
        ),
        (
            format!("{}256", &path[..path.len() - 1]),
            CONTRACT,
            "",
            "",
            StatusCode::BAD_REQUEST,
        ),
        (
            format!(
                "/v1/homewalk/source-imports/{}/evidence/{}/0",
                Uuid::now_v7(),
                selection.event_id()
            ),
            CONTRACT,
            "",
            "",
            StatusCode::FORBIDDEN,
        ),
        (
            format!(
                "/v1/homewalk/source-imports/{}/evidence/{}/0",
                selection.import_id(),
                Uuid::now_v7()
            ),
            CONTRACT,
            "",
            "",
            StatusCode::FORBIDDEN,
        ),
        (
            format!("{}1", &path[..path.len() - 1]),
            CONTRACT,
            "",
            "",
            StatusCode::FORBIDDEN,
        ),
    ];
    for (path, contract, encoding, body, expected) in cases {
        let mut request = Request::builder()
            .uri(path)
            .header(
                "x-engram-memory-capability",
                memory.secret().expose_header(),
            )
            .header(
                "x-engram-evidence-capability",
                evidence.secret().expose_header(),
            );
        if !contract.is_empty() {
            request = request.header("x-engram-homewalk-contract", contract);
        }
        if !encoding.is_empty() {
            request = request.header("content-encoding", encoding);
        }
        let response = router
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let failure =
            HomewalkFailure::decode(to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
        assert!(!failure.retryable);
        if contract == "engram.native-source-evidence/draft-v1" {
            assert_eq!(
                failure.reason,
                HomewalkFailureReason::UnsupportedContract as i32
            );
        }
    }
    let request = Request::builder()
        .uri(path)
        .header(
            "x-engram-memory-capability",
            memory.secret().expose_header(),
        )
        .header(
            "x-engram-evidence-capability",
            evidence.secret().expose_header(),
        )
        .header("x-engram-homewalk-contract", CONTRACT)
        .body(Body::from_stream(tokio_stream::pending::<
            Result<axum::body::Bytes, std::io::Error>,
        >()))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
    let failure =
        HomewalkFailure::decode(to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
    assert!(failure.retryable);
    drop(run.directory);
}
