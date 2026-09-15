//! Public correction consumes the already signed review and returns canonical IDs.
use super::*;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use engram_core::proto::HomewalkEntityMapping;
use std::sync::Arc;
use tokio::sync::Mutex;
use tower::ServiceExt;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
#[allow(
    clippy::too_many_lines,
    reason = "keep public HTTP correction, canonical history, exact retry and current controller denial in one journey"
)]
async fn native_identity_correction_http_preserves_history_retry_and_revocation() {
    let PendingCorrection {
        all,
        mut run,
        original,
        current,
        correction_id,
        ..
    } = pending_correction().await;
    let import_id = Uuid::from_slice(&original.import_id).unwrap();
    let before = run
        .store
        .get_verified_import(run.grants[2].secret(), import_id)
        .await
        .unwrap()
        .unwrap();
    let secret = run.grants[2].secret().expose_header();
    let store = Arc::new(Mutex::new(run.store));
    let router = engram_hub::http::homewalk::router_with_native_import(
        Arc::clone(&store),
        fixture::profile(),
        run.owner,
    );
    let request = || {
        Request::builder()
            .method("POST")
            .uri(format!(
                "/v2/homewalk/imports/{import_id}/identity-reviews/{correction_id}"
            ))
            .header("X-Engram-Import-Capability", &secret)
            .header("X-Engram-Homewalk-Contract", "engram.homewalk-identity/v1")
            .body(Body::empty())
            .unwrap()
    };
    let response = router.clone().oneshot(request()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["content-type"], "application/x-protobuf");
    assert_eq!(
        response.headers()["x-engram-homewalk-contract"],
        "engram.homewalk-identity/v1"
    );
    let wire = to_bytes(response.into_body(), 65_536).await.unwrap();
    let mapping = HomewalkEntityMapping::decode(wire.as_ref()).unwrap();
    assert_eq!(
        mapping.observed_entity_id,
        original.entity_mappings[0].observed_entity_id
    );
    assert_eq!(
        mapping.resolution,
        HomewalkReviewDecision::Unresolved as i32
    );
    assert_eq!(
        mapping.review_event_ids,
        vec![correction_id.as_bytes().to_vec()]
    );
    assert_eq!(
        mapping.supersedes_mapping_receipt_event_id,
        original.entity_mappings[0].mapping_receipt_event_id
    );
    let context = fixture::context(&all);
    let mut workflow = IdentityWorkflow::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        EntityRegistryContext::new(
            context.tenant_id(),
            context.site_id(),
            context.operator_actor_id(),
            context.purpose(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let old = workflow
        .get_case(HypothesisId::from_bytes(*current.hypothesis_id().as_bytes()).unwrap())
        .await
        .unwrap();
    assert_eq!(
        old.split().unwrap().source_event_id.as_bytes(),
        correction_id.as_bytes()
    );
    let corrected = workflow
        .get_case(
            HypothesisId::from_bytes(
                mapping
                    .identity_hypothesis_id
                    .as_slice()
                    .try_into()
                    .unwrap(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        corrected.resolution().unwrap().outcome,
        HumanIdentityOutcome::RemainUnresolved
    );
    assert_eq!(
        corrected.hypothesis().observed_entity_id(),
        old.hypothesis().observed_entity_id()
    );
    let before_retry = inventory().await;
    let retry = router.clone().oneshot(request()).await.unwrap();
    assert_eq!(retry.status(), StatusCode::OK);
    assert_eq!(to_bytes(retry.into_body(), 65_536).await.unwrap(), wire);
    assert_eq!(inventory().await, before_retry);
    assert_eq!(
        store
            .lock()
            .await
            .get_verified_import(run.grants[2].secret(), import_id)
            .await
            .unwrap()
            .unwrap(),
        before,
    );
    store
        .lock()
        .await
        .revoke(run.grants[2].grant_id())
        .await
        .unwrap();
    assert_eq!(
        router.oneshot(request()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
}
