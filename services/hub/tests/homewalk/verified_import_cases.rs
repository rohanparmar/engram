use super::*;

fn verified_request() -> engram_core::proto::HomewalkVerifiedImportRequest {
    let mut inner = synthetic_import();
    let verification = Uuid::now_v7().as_bytes().to_vec();
    let batch = Uuid::now_v7().as_bytes().to_vec();
    let assessment = Uuid::now_v7().as_bytes().to_vec();
    inner
        .source_event_ids
        .extend([verification.clone(), batch.clone(), assessment.clone()]);
    inner.source_event_ids.sort();
    engram_core::proto::HomewalkVerifiedImportRequest {
        contract_version: engram_core::homewalk_ingest::VERIFIED_IMPORT_VERSION.into(),
        import_request: Some(inner),
        source_verification_event_id: verification,
        candidate_batch_event_id: batch,
        candidate_assessment_event_ids: vec![assessment],
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered public HTTP receipt and cross-version rejection scenario"
)]
async fn verified_import_http_round_trips_and_rejects_implicit_upgrades() {
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use engram_core::homewalk_ingest::{
        decode_verified_import_receipt, decode_verified_import_request,
    };
    use tower::ServiceExt as _;

    let (database, _, bridge) = import_fixture().await;
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let request = verified_request();
    let wire = request.encode_to_vec();
    let expected = decode_verified_import_request(&wire).unwrap();
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    let http_request = |method, path, version, body| {
        Request::builder()
            .method(method)
            .uri(path)
            .header("x-engram-import-capability", grant.secret().expose_header())
            .header("x-engram-homewalk-contract", version)
            .header("idempotency-key", "v2-http")
            .header("content-type", "application/x-protobuf")
            .body(body)
            .unwrap()
    };
    let response = router
        .clone()
        .oneshot(http_request(
            "POST",
            "/v2/homewalk/imports",
            "engram.homewalk-import/v2",
            Body::from(wire.clone()),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["vary"], "X-Engram-Import-Capability");
    let receipt_wire = to_bytes(response.into_body(), 1_048_576).await.unwrap();
    let receipt =
        decode_verified_import_receipt(&receipt_wire, &expected, &import_scope()).unwrap();
    let id = Uuid::from_slice(&receipt.import_id).unwrap();
    let path = format!("/v2/homewalk/imports/{id}");
    let response = router
        .clone()
        .oneshot(http_request(
            "GET",
            &path,
            "engram.homewalk-import/v2",
            Body::empty(),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 1_048_576).await.unwrap(),
        receipt_wire
    );
    // Header mismatch is rejected before body polling even for a valid controller.
    let response = router
        .clone()
        .oneshot(http_request(
            "POST",
            "/v2/homewalk/imports",
            "engram.homewalk-import/v1",
            Body::new(NeverPolledBody),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let failure = engram_core::proto::HomewalkFailure::decode(
        to_bytes(response.into_body(), 1024).await.unwrap(),
    )
    .unwrap();
    assert_eq!(
        failure.reason,
        engram_core::proto::HomewalkFailureReason::UnsupportedContract as i32
    );
    for (path, version, body) in [
        ("/v1/homewalk/imports", "engram.homewalk-import/v1", wire),
        (
            "/v2/homewalk/imports",
            "engram.homewalk-import/v2",
            request.import_request.unwrap().encode_to_vec(),
        ),
    ] {
        let response = router
            .clone()
            .oneshot(http_request("POST", path, version, Body::from(body)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    let legacy_path = format!("/v1/homewalk/imports/{id}");
    let response = router
        .oneshot(http_request(
            "GET",
            &legacy_path,
            "engram.homewalk-import/v1",
            Body::empty(),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(to_bytes(response.into_body(), 1024)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn verified_import_retains_outer_command_across_restart_and_version_collisions() {
    use engram_core::homewalk_ingest::{
        decode_verified_import_receipt, decode_verified_import_request,
    };
    use engram_core::proto::HomewalkImportPhase;

    let (database, admin, bridge) = import_fixture().await;
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let request = verified_request();
    let wire = request.encode_to_vec();
    let expected = decode_verified_import_request(&wire).unwrap();
    let scope = import_scope();
    let receipt = store
        .reconcile_verified_import(grant.secret(), "v2-key", &wire)
        .await
        .unwrap();
    let decoded = decode_verified_import_receipt(&receipt, &expected, &scope).unwrap();
    assert_eq!(decoded.phase, HomewalkImportPhase::EvidencePending as i32);
    assert_eq!(decoded.request_sha256, *expected.request_sha256());
    assert!(decoded.accepted_event_ids.is_empty());
    assert!(decoded.verified_evidence_ids.is_empty());
    assert!(decoded.claim_ids.is_empty());
    assert!(decoded.entity_mappings.is_empty());
    let id = Uuid::from_slice(&decoded.import_id).unwrap();
    drop(store);
    let mut reopened = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    assert_eq!(
        reopened
            .get_verified_import(grant.secret(), id)
            .await
            .unwrap(),
        Some(receipt.clone())
    );
    assert_eq!(reopened.get_import(grant.secret(), id).await.unwrap(), None);
    for key in ["v2-key", "v2-alias"] {
        assert_eq!(
            reopened
                .reconcile_verified_import(grant.secret(), key, &wire)
                .await
                .unwrap(),
            receipt
        );
    }
    // Same permanent key OR logical session/revision may never silently upgrade.
    let inner = request.import_request.as_ref().unwrap().encode_to_vec();
    for key in ["v2-key", "unused-v1-key"] {
        assert_eq!(
            reopened
                .reconcile_import(grant.secret(), key, &inner)
                .await
                .err(),
            Some(HomewalkAdmissionError::Conflict)
        );
    }
    let mut changed = request;
    // Still a valid v2 command and identical inner bytes, but different roles.
    std::mem::swap(
        &mut changed.source_verification_event_id,
        &mut changed.candidate_batch_event_id,
    );
    let changed = changed.encode_to_vec();
    decode_verified_import_request(&changed).unwrap();
    assert_eq!(
        reopened
            .reconcile_verified_import(grant.secret(), "v2-key", &changed)
            .await
            .err(),
        Some(HomewalkAdmissionError::Conflict)
    );
    let count: i64 = admin
        .query_one("SELECT count(*) FROM engram.homewalk_imports", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1);
    reopened.revoke(grant.grant_id()).await.unwrap();
    assert_eq!(
        reopened.get_verified_import(grant.secret(), id).await.err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn verified_import_http_denies_model_before_polling_body() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    let (database, admin, _) = import_fixture().await;
    let model = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'MODEL',ARRAY['fixture'])", &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &model]).await.unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            model,
            SourceRole::Model,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    for (method, path) in [
        ("POST", "/v2/homewalk/imports".to_owned()),
        ("GET", format!("/v2/homewalk/imports/{}", Uuid::now_v7())),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header("x-engram-import-capability", grant.secret().expose_header())
                    .header("x-engram-homewalk-contract", "engram.homewalk-import/v2")
                    .header("idempotency-key", "v2-model-controller")
                    .header("content-type", "application/x-protobuf")
                    .body(Body::new(NeverPolledBody))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["content-type"], "application/x-protobuf");
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let failure = engram_core::proto::HomewalkFailure::decode(body).unwrap();
        assert_eq!(
            failure.reason,
            engram_core::proto::HomewalkFailureReason::UntrustedSource as i32
        );
    }
}
