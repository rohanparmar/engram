//! Public mutation consumes the retained HUMAN assertion through canonical owners.
use super::*;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use std::sync::Arc;
use tokio::sync::Mutex;
use tower::ServiceExt;

const CONTRACT: &str = "engram.native-human-normal-location-claim/v1";

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_human_teaching_public_append_preserves_attribution_and_exact_retry() {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let original = reconcile(&mut run).await.unwrap();
    let import = HomewalkImportReceipt::decode(original.as_slice()).unwrap();
    let import_id = Uuid::from_slice(&import.import_id).unwrap();
    let secret = run.grants[2].secret().expose_header();
    let store = Arc::new(Mutex::new(run.store));
    let router = engram_hub::http::homewalk::router_with_native_import(
        store.clone(),
        fixture::profile(),
        run.owner,
    );
    let request = || {
        Request::builder()
            .method("POST")
            .uri(format!(
                "/v1/homewalk/imports/{import_id}/human-teachings/{assertion}"
            ))
            .header("X-Engram-Import-Capability", &secret)
            .header("X-Engram-Homewalk-Contract", CONTRACT)
            .body(Body::empty())
            .unwrap()
    };
    let response = router.clone().oneshot(request()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let first = to_bytes(response.into_body(), 4096).await.unwrap();
    let receipt: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(receipt["contract_version"], CONTRACT);
    assert_eq!(receipt["import_id"], import_id.to_string());
    assert_eq!(receipt["assertion_event_id"], assertion.to_string());
    assert_eq!(receipt["claim_status"], "PROPOSED");
    assert_eq!(receipt["proposer_type"], "HUMAN");
    let id =
        engram_core::entity::ClaimId::from_bytes(*fixture::id(&receipt["claim_id"]).as_bytes())
            .unwrap();
    let claim = claim_store(&all)
        .await
        .get_canonical_claim(id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claim.status(), ClaimStatus::Proposed);
    assert_eq!(
        claim.provenance().source_event_id().as_bytes(),
        assertion.as_bytes()
    );
    assert_eq!(
        claim.provenance().proposer().proposer_type().as_str(),
        "HUMAN"
    );
    assert_eq!(
        claim.initial_confidence().get().to_bits(),
        0.0_f64.to_bits()
    );
    let inventory_before_retry = inventory().await;
    let retry = router.clone().oneshot(request()).await.unwrap();
    assert_eq!(retry.status(), StatusCode::OK);
    assert_eq!(to_bytes(retry.into_body(), 4096).await.unwrap(), first);
    assert_eq!(inventory().await, inventory_before_retry);
    assert_eq!(
        store
            .lock()
            .await
            .get_verified_import(run.grants[2].secret(), import_id)
            .await
            .unwrap()
            .unwrap(),
        original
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
