//! Current canonical identity through the actual consuming `MemoryRead` owner.
use super::*;
use engram_hub::homewalk::admission::IdentityCheckState;
use engram_validators::homewalk_demo::{Reason, Verdict};

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual reviewed native mapping owners"]
async fn inspector_world_native_identity_consumes_current_mapping_without_measurement_config() {
    Box::pin(current_mapping_case(false, 1, false)).await;
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual reviewed native mapping owners"]
async fn inspector_world_native_identity_hidden_declaration_cannot_bypass_retained_mapping() {
    Box::pin(current_mapping_case(true, 1, false)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "preserve ordered native setup, exact current mapping, visibility denial and no-write checks"
)]
async fn current_mapping_case(hide_declaration: bool, decision: i32, lookalike: bool) {
    let mut all = if lookalike {
        native_mapping::second_view::two_anchor_fixture()
    } else {
        native_mapping::fixture_data()
    };
    if !lookalike {
        all["review_decision"] = serde_json::json!(decision);
    }
    let expected_state = match decision {
        3 => IdentityCheckState::Rejected,
        4 => IdentityCheckState::Unresolved,
        _ => IdentityCheckState::Current,
    };
    let expected_status = match decision {
        3 => "REJECTED",
        4 => "UNRESOLVED",
        _ => "CURRENT",
    };
    let mut run = native_mapping::prepare_with(all.clone()).await;
    let mut receipt = HomewalkImportReceipt::decode(
        native_mapping::reconcile(&mut run)
            .await
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    if lookalike {
        let first = Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap();
        let first_hypothesis = receipt.entity_mappings[0].identity_hypothesis_id.clone();
        receipt = HomewalkImportReceipt::decode(
            native_mapping::second_view::second_view(&mut run, &all, first, decision)
                .await
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        assert_ne!(
            receipt.entity_mappings[0].observed_entity_id,
            first.as_bytes()
        );
        assert_ne!(
            receipt.entity_mappings[0].identity_hypothesis_id,
            first_hypothesis
        );
    }
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(receipt.claim_ids.is_empty());
    assert_eq!(receipt.entity_mappings.len(), 1);
    let import_id = Uuid::from_slice(&receipt.import_id).unwrap();
    let observed = Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap();
    // Setup control uses the actual existing Import report, never borrowed by MemoryRead.
    let setup_report = run
        .store
        .qualify_native_reviews(
            run.grants[2].secret(),
            import_id,
            &fixture::profile(),
            ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            &mut run.owner,
        )
        .await
        .unwrap();
    assert_eq!(setup_report.identities().len(), 1);
    assert_eq!(setup_report.identities()[0].state(), expected_state);
    if decision == 1 {
        assert_eq!(
            setup_report.identities()[0]
                .current()
                .unwrap()
                .resolved_entity_id(),
            observed
        );
    } else {
        assert!(setup_report.identities()[0].current().is_none());
    }
    let installed: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let tenant = fixture::id(&installed["tenant_id"]);
    let site = fixture::id(&installed["site_id"]);
    let operator = fixture::id(&installed["operator_actor_id"]);
    let subject = fixture::id(&all["source_actors"]["model"]);
    let purpose = installed["purpose"].as_str().unwrap();
    assert_ne!(subject, operator);
    let grant = run
        .store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let request = run.request.clone();
    let owner = InstalledWorldReadOwner::new(
        run.store,
        CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap(),
        subject,
        fixture::profile(),
        Some(run.owner),
    );
    let scope = ClaimScope::new(
        SiteId::from_bytes(site.into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(tenant.into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(purpose).unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap();
    let inspector = Arc::new(
        PostgresInspectorData::with_world_owner(
            Arc::new(OwnershipStore::test_candidate(
                &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
                tenant,
                site,
                operator,
                purpose,
            )),
            scope,
            owner,
        )
        .unwrap(),
    );
    let query = || {
        InspectorWorldRequest::new(
            vec![InspectorWorldKey::new(
                EntityId::from_bytes(observed.into_bytes()).unwrap(),
                StarterProfile::TraversableV1,
            )],
            ExactTimestamp::new(1_700_000_005, 1).unwrap(),
            InspectorWorldMode::Current,
            32,
            1_048_576,
            vec![import_id],
        )
        .unwrap()
    };
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let baseline = canonical_and_import_rows(&admin).await;
    let start: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    // Actual installed MemoryRead owner must be reachable through the public consumer seam.
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use tower::ServiceExt;
    let capability = "native-identity-inspector-capability-0123456789";
    let http = crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(capability, inspector.clone()).unwrap(),
    );
    let response = http
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/homewalk/imports/{import_id}/identity"))
                .header(crate::inspector::MEMORY_CAPABILITY_HEADER, capability)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        response.status(),
        axum::http::StatusCode::OK,
        "current native identity must reach the actual Inspector HTTP consumer"
    );
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65_536).await.unwrap()).unwrap();
    assert_eq!(body["identity_checks"][0]["status"], expected_status);
    if decision == 1 {
        assert_eq!(
            body["identity_checks"][0]["resolved_entity_id"],
            observed.to_string()
        );
        assert_eq!(
            body["identity_checks"][0]["review_hypothesis_id"],
            body["identity_checks"][0]["hypothesis_id"]
        );
    } else {
        assert!(body["identity_checks"][0]["resolved_entity_id"].is_null());
        let hypothesis =
            Uuid::from_slice(&receipt.entity_mappings[0].identity_hypothesis_id).unwrap();
        assert_eq!(body["identity_checks"][0]["review_hypothesis_id"], hypothesis.to_string(),
            "unresolved/rejected source reviews must navigate their retained hypothesis without selecting an Entity");
    }
    assert_eq!(body["canonical_observations_available"], false);
    let view = inspector.read_world(query()).await.unwrap();
    let end: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    assert!(view.entries()[0].revision().is_none());
    assert_eq!(
        view.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    assert_eq!(
        view.native_qualifications().len(),
        1,
        "actual MemoryRead must consume the current mapping even without numerical configuration"
    );
    let report = &view.native_qualifications()[0];
    assert_eq!(report.import_id(), import_id);
    let start = ExactTimestamp::new(start.timestamp(), start.timestamp_subsec_nanos()).unwrap();
    let end = ExactTimestamp::new(end.timestamp(), end.timestamp_subsec_nanos()).unwrap();
    assert!(start <= report.identity_checked_at() && report.identity_checked_at() <= end);
    assert_eq!(report.identities().len(), 1);
    let check = &report.identities()[0];
    assert_eq!(check.state(), expected_state);
    assert_eq!(
        check.candidate().candidate_batch_event_id,
        request.candidate_batch_event_id
    );
    assert_eq!(
        check.slot(),
        engram_core::proto::HomewalkIdentitySlot::Subject
    );
    assert_eq!(
        check.identity_kind(),
        engram_core::proto::HomewalkObservedIdentityKind::Object
    );
    if decision != 1 {
        assert!(check.current().is_none());
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
        return;
    }
    let current = check.current().unwrap();
    assert_eq!(current.observed_entity_id(), observed);
    assert_eq!(current.resolved_entity_id(), observed);
    assert_eq!(
        current.mapping_event_id().as_bytes(),
        receipt.entity_mappings[0]
            .mapping_receipt_event_id
            .as_slice()
    );
    assert_eq!(
        current.review_event_id().as_bytes(),
        request
            .import_request
            .as_ref()
            .unwrap()
            .review_receipt_event_ids[0]
            .as_slice()
    );
    assert_eq!(current.model_actor_id(), subject);
    assert_eq!(
        current.human_actor_id(),
        fixture::id(&all["source_actors"]["human"])
    );
    assert_eq!(current, setup_report.identities()[0].current().unwrap());
    let candidate = &report.qualification().candidates()[0];
    assert!(candidate
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert!(candidate
        .reasons()
        .contains(&Reason::ModelQualificationUnavailable));
    assert_eq!(candidate.verdict(), Verdict::Unknown);
    assert_eq!(canonical_and_import_rows(&admin).await, baseline);
    if hide_declaration {
        let declaration = current.declaration_event_id();
        // Actual retained signed declaration remains intact. Restrict only its
        // visibility, preserving receipt/source rows and all immutable guards.
        admin.batch_execute(&format!("CREATE POLICY inspector_hidden_identity_declaration ON engram.event_admission_records AS RESTRICTIVE FOR SELECT USING (event_id <> '{declaration}'::uuid)"))
            .await.unwrap();
        let denied = inspector.read_world(query()).await;
        let http_denied = http
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/homewalk/imports/{import_id}/identity"))
                    .header(crate::inspector::MEMORY_CAPABILITY_HEADER, capability)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(http_denied.status(), axum::http::StatusCode::FORBIDDEN);
        let denied_rows = canonical_and_import_rows(&admin).await;
        admin.batch_execute("DROP POLICY inspector_hidden_identity_declaration ON engram.event_admission_records")
            .await.unwrap();
        assert!(matches!(denied, Err(InspectorWorldError::AccessDenied)),
            "canonical mapping receipt cannot turn hidden declared identity into identity-free success");
        assert_eq!(
            denied_rows, baseline,
            "read must preserve the mapping receipt and every signed source"
        );
        let restored = inspector.read_world(query()).await.unwrap();
        assert_eq!(
            restored.native_qualifications()[0].identities()[0].current(),
            Some(current)
        );
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
    }
    drop(run.directory);
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual reviewed native mapping owners"]
#[allow(
    clippy::too_many_lines,
    reason = "preserve the actual canonical reversal and before-after current identity read oracle"
)]
async fn inspector_world_native_identity_reversal_is_current_at_historical_cut() {
    use native_mapping::current_identity::{adversarial, ready_same};
    let (all, mut run, receipt) = ready_same().await;
    let case = native_mapping::assert_canonical_identity(&run.request, &receipt).await;
    let compensation = adversarial::prepare_compensation(&all, &mut run, &case).await;
    let merge = case.merge().unwrap();
    let observed = Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap();
    let resolved = Uuid::from_bytes(merge.target_entity_id.into_bytes());
    assert_ne!(observed, resolved);
    let installed: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let tenant = fixture::id(&installed["tenant_id"]);
    let site = fixture::id(&installed["site_id"]);
    let operator = fixture::id(&installed["operator_actor_id"]);
    let subject = fixture::id(&all["source_actors"]["model"]);
    let purpose = installed["purpose"].as_str().unwrap();
    assert_ne!(subject, operator);
    let grant = run
        .store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let owner = InstalledWorldReadOwner::new(
        run.store,
        CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap(),
        subject,
        fixture::profile(),
        Some(run.owner),
    );
    let scope = ClaimScope::new(
        SiteId::from_bytes(site.into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(tenant.into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(purpose).unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap();
    let inspector = PostgresInspectorData::with_world_owner(
        Arc::new(OwnershipStore::test_candidate(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            tenant,
            site,
            operator,
            purpose,
        )),
        scope,
        owner,
    )
    .unwrap();
    let inspector = Arc::new(inspector);
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let cut: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let cut = ExactTimestamp::new(cut.timestamp(), cut.timestamp_subsec_nanos()).unwrap();
    let import_id = Uuid::from_slice(&receipt.import_id).unwrap();
    let query = || {
        InspectorWorldRequest::new(
            vec![InspectorWorldKey::new(
                EntityId::from_bytes(observed.into_bytes()).unwrap(),
                StarterProfile::TraversableV1,
            )],
            ExactTimestamp::new(1_700_000_005, 1).unwrap(),
            InspectorWorldMode::RecordedThrough(cut),
            32,
            1_048_576,
            vec![import_id],
        )
        .unwrap()
    };
    let before = canonical_and_import_rows(&admin).await;
    let historical = inspector.read_world(query()).await.unwrap();
    let first = &historical.native_qualifications()[0].identities()[0];
    assert_eq!(first.state(), IdentityCheckState::Current);
    assert_eq!(first.current().unwrap().observed_entity_id(), observed);
    assert_eq!(first.current().unwrap().resolved_entity_id(), resolved);
    assert_eq!(
        first.current().unwrap().merge_id().unwrap().as_bytes(),
        merge.merge_id.as_bytes()
    );
    assert_eq!(canonical_and_import_rows(&admin).await, before);
    let reversed = adversarial::reverse_same(&all, &case, compensation).await;
    assert!(
        reversed.case().split().is_some(),
        "actual canonical owner committed compensation"
    );
    let after_reversal = canonical_and_import_rows(&admin).await;
    let start: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let fresh = inspector.read_world(query()).await.unwrap();
    let end: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    assert!(fresh.entries()[0].revision().is_none());
    assert_eq!(fresh.native_qualifications().len(), 1);
    let report = &fresh.native_qualifications()[0];
    assert_eq!(report.import_id(), import_id);
    assert_eq!(report.identities()[0].candidate(), first.candidate());
    assert_eq!(
        report.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert!(report.identities()[0].current().is_none());
    let retained_hypothesis =
        Uuid::from_slice(&receipt.entity_mappings[0].identity_hypothesis_id).unwrap();
    assert_eq!(
        report.identities()[0].review_hypothesis_id(),
        Some(retained_hypothesis)
    );
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use tower::ServiceExt;
    let capability = "native-identity-inspector-capability-0123456789";
    let http = crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(capability, inspector.clone()).unwrap(),
    );
    let response = http
        .oneshot(
            Request::builder()
                .uri(format!("/v1/homewalk/imports/{import_id}/identity"))
                .header(crate::inspector::MEMORY_CAPABILITY_HEADER, capability)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65_536).await.unwrap()).unwrap();
    assert_eq!(body["identity_checks"][0]["status"], "NO_LONGER_CURRENT");
    assert_eq!(
        body["identity_checks"][0]["review_hypothesis_id"],
        retained_hypothesis.to_string()
    );
    assert!(body["identity_checks"][0]["hypothesis_id"].is_null());
    assert!(body["identity_checks"][0]["resolved_entity_id"].is_null());
    let start = ExactTimestamp::new(start.timestamp(), start.timestamp_subsec_nanos()).unwrap();
    let end = ExactTimestamp::new(end.timestamp(), end.timestamp_subsec_nanos()).unwrap();
    assert!(
        cut < start && start <= report.identity_checked_at() && report.identity_checked_at() <= end
    );
    let candidate = &report.qualification().candidates()[0];
    assert!(candidate
        .reasons()
        .contains(&Reason::IdentityOwnerUnavailable));
    assert!(candidate
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert_eq!(candidate.verdict(), Verdict::Unknown);
    assert_eq!(
        first.state(),
        IdentityCheckState::Current,
        "retained earlier result stays immutable"
    );
    assert_eq!(
        canonical_and_import_rows(&admin).await,
        after_reversal,
        "read must not compensate twice or rewrite historical evidence"
    );
    drop(run.directory);
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual reviewed native mapping owners"]
async fn inspector_native_identity_unresolved_retains_review_navigation() {
    Box::pin(current_mapping_case(false, 4, false)).await;
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual reviewed native mapping owners"]
async fn inspector_native_identity_rejected_retains_review_navigation() {
    Box::pin(current_mapping_case(false, 3, false)).await;
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual reviewed native mapping owners"]
async fn inspector_native_identity_lookalike_second_view_preserves_distinct_review() {
    Box::pin(current_mapping_case(false, 4, true)).await;
}
