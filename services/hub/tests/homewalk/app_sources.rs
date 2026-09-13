//! Public unsigned-app assertion admission; no native or semantic qualification.
use super::*;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use engram_core::homewalk_admission::app_source_verification_schema_registrations;
use engram_core::proto::HomewalkSourceVerification;
use engram_hub::homewalk::admission::{AppSourceAdmissionStore, CapabilitySecret};
use std::sync::Arc;
use tokio::sync::Mutex;
use tower::ServiceExt as _;

const PATH: &str = "/v1/homewalk/source-verifications/8f16d1b";
const CONTRACT: &str = "engram.homewalk-app-source-admission/v1";

fn signed_verification(actor: Uuid) -> Vec<u8> {
    let mut event =
        EventEnvelope::decode(signed_ingest_assertion(actor, "verification").as_slice()).unwrap();
    let registration = app_source_verification_schema_registrations()[0];
    let payload = event.payload.as_mut().unwrap();
    let mut assertion = HomewalkSourceVerification::decode(payload.value.as_slice()).unwrap();
    assertion.contract_version = "engram.homewalk-source-verification/v3".into();
    assertion.native_profile = "homewalk-8f16d1b-app-verification/v1".into();
    assertion.authentication = 1; // Native NOT_CONFIGURED, separately signed bridge Event.
    payload.value = assertion.encode_to_vec();
    event.schema_version = registration.schema_version.into();
    sign_synthetic_event(event, registration)
}

async fn receiver(database: &str, actors: &[Uuid; 5]) -> axum::Router {
    let store = AppSourceAdmissionStore::open_local_candidate(
        database,
        context(),
        reviewed_source_cases::reviewed_policy(actors),
    )
    .await
    .unwrap();
    engram_hub::http::homewalk::app_source_router(Arc::new(Mutex::new(store)))
}

fn request(secret: &CapabilitySecret, body: Body) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(PATH)
        .header("x-engram-import-capability", secret.expose_header())
        .header("x-engram-homewalk-contract", CONTRACT)
        .header("content-type", "application/x-protobuf")
        .body(body)
        .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn app_source_admission_retains_exact_signed_bytes_and_rechecks_current_authorization() {
    let (database, admin, actors, mut old, grants) =
        reviewed_source_cases::reviewed_fixture().await;
    let wire = signed_verification(actors[2]);
    let event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let id = Uuid::from_slice(&event.event_id).unwrap();
    assert!(old
        .append_source(grants[2].secret(), CapabilityKind::Import, &wire)
        .await
        .is_err());
    assert!(old
        .append_reviewed_source(grants[2].secret(), CapabilityKind::Import, &wire)
        .await
        .is_err());
    let mut receipt = None;
    for disposition in ["ACCEPTED", "DUPLICATE"] {
        let response = receiver(&database, &actors)
            .await
            .oneshot(request(grants[2].secret(), Body::from(wire.clone())))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let value: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"contractVersion":CONTRACT,"eventId":id.to_string(),"disposition":disposition,"admissionScope":"local-development-only"})
        );
        let stored: Vec<u8> = admin
            .query_one(
                "SELECT schema_receipt FROM engram.event_admission_records WHERE event_id=$1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        if let Some(expected) = &receipt {
            assert_eq!(&stored, expected);
        } else {
            receipt = Some(stored);
        }
    }
    assert_retained_source_wire(&admin, &wire).await;
    let router = receiver(&database, &actors).await;
    let original = signed_ingest_assertion(actors[2], "verification");
    let response = router
        .clone()
        .oneshot(request(grants[2].secret(), Body::from(original)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    for grant in &grants[..2] {
        let response = router
            .clone()
            .oneshot(request(grant.secret(), Body::new(NeverPolledBody)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    old.revoke(grants[2].grant_id()).await.unwrap();
    let response = router
        .oneshot(request(grants[2].secret(), Body::new(NeverPolledBody)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}
