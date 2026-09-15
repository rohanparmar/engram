use super::*;
use engram_core::homewalk_review_inputs::{
    review_input_schema_registrations, reviewed_source_schema_registrations,
};
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::IssuedCapability;

pub(super) fn reviewed_policy(actors: &[Uuid; 5]) -> SourceAdmissionPolicySnapshot {
    let base = ingest_assertion_policy(actors[0], actors[1], actors[2], actors[3], actors[4]);
    let mut body: serde_json::Value = serde_json::from_slice(base.exact_bytes()).unwrap();
    let mut event_types: Vec<_> = reviewed_source_schema_registrations()
        .iter()
        .map(|r| r.event_type)
        .collect();
    event_types.sort_unstable();
    for source in body["sources"].as_array_mut().unwrap().iter_mut().take(4) {
        source["allowed_event_types"] = serde_json::json!(event_types);
    }
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

pub(super) async fn reviewed_fixture() -> (
    String,
    tokio_postgres::Client,
    [Uuid; 5],
    HomewalkAdmissionStore<'static>,
    Vec<IssuedCapability>,
) {
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    let actors = std::array::from_fn(|_| Uuid::now_v7());
    for (actor, role) in actors
        .iter()
        .zip(["ADAPTER", "MODEL", "SERVICE", "HUMAN", "SERVICE"])
    {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])",
            &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), actor, &role]).await.unwrap();
    }
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        reviewed_policy(&actors),
    )
    .await
    .unwrap();
    let mut grants = Vec::new();
    for (actor, (role, kind)) in actors.iter().zip([
        (SourceRole::Capture, CapabilityKind::Import),
        (SourceRole::Model, CapabilityKind::Import),
        (SourceRole::Bridge, CapabilityKind::Import),
        (SourceRole::Human, CapabilityKind::Review),
        (SourceRole::Bridge, CapabilityKind::Import),
    ]) {
        grants.push(
            store
                .issue(*actor, role, kind, Duration::from_mins(5))
                .await
                .unwrap(),
        );
    }
    (database, admin, actors, store, grants)
}

pub(super) fn signed_review_input(actor: Uuid, index: usize) -> Vec<u8> {
    let kind = ["declaration", "effect", "teaching", "measurement"][index];
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/review-inputs.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == format!("{kind}_valid"))
        .unwrap();
    let payload = case["wire_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let registration = review_input_schema_registrations()[index];
    let mut event = EventEnvelope::decode(signed_candidate(actor).as_slice()).unwrap();
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: payload,
    });
    sign_synthetic_event(event, registration)
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn reviewed_source_admission_preserves_role_ceiling_and_original_receipts() {
    let (database, admin, actors, mut store, grants) = reviewed_fixture().await;
    for (index, actor_index) in [(0, 2), (2, 3), (3, 2)] {
        let kind = if actor_index == 3 {
            CapabilityKind::Review
        } else {
            CapabilityKind::Import
        };
        let wire = signed_review_input(actors[actor_index], index);
        assert_eq!(
            store
                .append_source(grants[actor_index].secret(), kind, &wire)
                .await
                .err(),
            Some(HomewalkAdmissionError::InvalidEnvelope)
        );
        assert!(matches!(
            store
                .append_reviewed_source(grants[actor_index].secret(), kind, &wire)
                .await
                .unwrap()
                .disposition,
            EventAppendDisposition::Accepted(_)
        ));
        assert!(matches!(
            store
                .append_reviewed_source(grants[actor_index].secret(), kind, &wire)
                .await
                .unwrap()
                .disposition,
            EventAppendDisposition::Duplicate(_)
        ));
    }
    for (actor_index, kind) in [
        (0, CapabilityKind::Import),
        (1, CapabilityKind::Import),
        (2, CapabilityKind::Import),
        (3, CapabilityKind::Review),
    ] {
        for index in 0..4 {
            if (actor_index == 2 && matches!(index, 0 | 3)) || (actor_index == 3 && index == 2) {
                continue;
            }
            let wire = signed_review_input(actors[actor_index], index);
            assert_eq!(
                store
                    .append_reviewed_source(grants[actor_index].secret(), kind, &wire)
                    .await
                    .err(),
                Some(HomewalkAdmissionError::AccessDenied)
            );
        }
    }
    let denied_wire = signed_review_input(actors[4], 0);
    assert_eq!(
        store
            .append_reviewed_source(grants[4].secret(), CapabilityKind::Import, &denied_wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::InvalidEnvelope)
    );
    check_cross_profile_retries(&mut store, &admin, &actors, &grants).await;
    drop(store);
    let mut reopened = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        reviewed_policy(&actors),
    )
    .await
    .unwrap();
    let wire = signed_review_input(actors[2], 0);
    assert!(matches!(
        reopened
            .append_reviewed_source(grants[2].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    reopened.revoke(grants[2].grant_id()).await.unwrap();
    assert_eq!(
        reopened
            .append_reviewed_source(grants[2].secret(), CapabilityKind::Import, b"malformed")
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.beliefs_current), (SELECT count(*) FROM engram.homewalk_external_identities)", &[]).await.unwrap();
    for index in 0..3 {
        assert_eq!(row.get::<_, i64>(index), 0);
    }
}

async fn check_cross_profile_retries(
    store: &mut HomewalkAdmissionStore<'_>,
    admin: &tokio_postgres::Client,
    actors: &[Uuid; 5],
    grants: &[IssuedCapability],
) {
    let wire = signed_candidate(actors[1]);
    let id = Uuid::from_slice(&EventEnvelope::decode(wire.as_slice()).unwrap().event_id).unwrap();
    store
        .append_source(grants[1].secret(), CapabilityKind::Import, &wire)
        .await
        .unwrap();
    let before: Vec<u8> = admin
        .query_one(
            "SELECT schema_receipt FROM engram.event_admission_records WHERE event_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert!(matches!(
        store
            .append_reviewed_source(grants[1].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    let after: Vec<u8> = admin
        .query_one(
            "SELECT schema_receipt FROM engram.event_admission_records WHERE event_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        before, after,
        "retry must not rewrite original five-entry receipt"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn retained_reviews_preserve_mixed_source_profiles_and_reject_changed_receipts() {
    let (database, admin, actors, mut store, grants) = reviewed_fixture().await;
    let (request, payloads) = review_cases::correlated_payloads();
    review_cases::admit_profiled_review_sources(
        &mut store, &actors, &grants, &request, &payloads, true,
    )
    .await;
    let command = request.encode_to_vec();
    let profile = review_cases::review_profile();
    assert!(store
        .resolve_reviews(grants[2].secret(), &command, &profile)
        .await
        .is_ok());
    drop(store);
    let mut reopened = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        reviewed_policy(&actors),
    )
    .await
    .unwrap();
    assert!(reopened
        .resolve_reviews(grants[2].secret(), &command, &profile)
        .await
        .is_ok());
    let id = Uuid::from_slice(&request.candidate_batch_event_id).unwrap();
    for column in [
        "schema_receipt",
        "integrity_receipt",
        "source_policy_receipt",
    ] {
        let original: Vec<u8> = admin
            .query_one(
                &format!("SELECT {column} FROM engram.event_admission_records WHERE event_id=$1"),
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        let mut changed = original.clone();
        // Keep the database's policy-hash/shape constraints satisfied so this
        // exercises the owner receipt comparison, not a rejected test setup.
        changed[if column == "source_policy_receipt" {
            33
        } else {
            1
        }] ^= 1;
        admin
            .batch_execute("SET session_replication_role=replica")
            .await
            .unwrap();
        admin
            .execute(
                &format!("UPDATE engram.event_admission_records SET {column}=$1 WHERE event_id=$2"),
                &[&changed, &id],
            )
            .await
            .unwrap();
        admin
            .batch_execute("SET session_replication_role=origin")
            .await
            .unwrap();
        assert_eq!(
            reopened
                .resolve_reviews(grants[2].secret(), &command, &profile)
                .await
                .err(),
            Some(HomewalkAdmissionError::Database),
            "corrupted {column}"
        );
        admin
            .batch_execute("SET session_replication_role=replica")
            .await
            .unwrap();
        admin
            .execute(
                &format!("UPDATE engram.event_admission_records SET {column}=$1 WHERE event_id=$2"),
                &[&original, &id],
            )
            .await
            .unwrap();
        admin
            .batch_execute("SET session_replication_role=origin")
            .await
            .unwrap();
        assert!(reopened
            .resolve_reviews(grants[2].secret(), &command, &profile)
            .await
            .is_ok());
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn reviewed_source_routes_authorize_before_polling_untrusted_body() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    let (database, _, _) = import_fixture().await;
    let store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    for path in ["/v2/homewalk/sources", "/v2/homewalk/reviews"] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(path)
                    .header(
                        "x-engram-homewalk-contract",
                        "engram.homewalk-source-admission/v2",
                    )
                    .header("content-type", "application/x-protobuf")
                    .body(Body::new(NeverPolledBody))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert!(axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap()
            .is_empty());
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn reviewed_source_http_round_trips_exact_v2_and_rejects_implicit_upgrade() {
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    let (_, _, actors, store, grants) = reviewed_fixture().await;
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    for (input, actor, suffix, capability) in [
        (0, 2, "sources", "x-engram-import-capability"),
        (2, 3, "reviews", "x-engram-review-capability"),
        (3, 2, "sources", "x-engram-import-capability"),
    ] {
        let wire = signed_review_input(actors[actor], input);
        let event = EventEnvelope::decode(wire.as_slice()).unwrap();
        for disposition in ["ACCEPTED", "DUPLICATE"] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(format!("/v2/homewalk/{suffix}"))
                        .header(capability, grants[actor].secret().expose_header())
                        .header(
                            "x-engram-homewalk-contract",
                            "engram.homewalk-source-admission/v2",
                        )
                        .header("content-type", "application/x-protobuf")
                        .body(Body::from(wire.clone()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()["cache-control"], "no-store");
            let value: serde_json::Value =
                serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap())
                    .unwrap();
            assert_eq!(
                value,
                serde_json::json!({
                    "contractVersion": "engram.homewalk-source-admission/v2",
                    "eventId": Uuid::from_slice(&event.event_id).unwrap().to_string(),
                    "disposition": disposition,
                    "admissionScope": "local-development-only",
                })
            );
        }
        // Current authorized callers still cannot reinterpret a v2 payload as
        // v1, or get body polling when its version header is already wrong.
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/homewalk/{suffix}"))
                    .header(capability, grants[actor].secret().expose_header())
                    .header(
                        "x-engram-homewalk-contract",
                        "engram.homewalk-source-admission/v1",
                    )
                    .header("content-type", "application/x-protobuf")
                    .body(Body::from(wire))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        for version in ["engram.homewalk-source-admission/v1", "future/v3"] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(format!("/v2/homewalk/{suffix}"))
                        .header(capability, grants[actor].secret().expose_header())
                        .header("x-engram-homewalk-contract", version)
                        .header("content-type", "application/x-protobuf")
                        .body(Body::new(NeverPolledBody))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            assert!(to_bytes(response.into_body(), 4096)
                .await
                .unwrap()
                .is_empty());
        }
    }
}
