use super::*;
use engram_core::homewalk_admission::{
    app_2271d48_source_verification_schema_registrations,
    app_source_verification_schema_registrations,
};
use engram_core::proto::HomewalkSourceVerification;

const PATH: &str = "/v1/homewalk/source-verifications/8f16d1b";
const CONTRACT: &str = "engram.homewalk-app-source-admission/v1";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual app-profile configured receiver against disposable PostgreSQL"]
async fn app_source_import_rechecks_exact_profiles_before_missing_original_io() {
    missing_original(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual 2271d48 configured receiver against disposable PostgreSQL"]
async fn app_2271d48_source_import_rechecks_exact_profiles_before_missing_original_io() {
    missing_original(true).await;
}

async fn missing_original(current_2271d48: bool) {
    use engram_core::proto::{
        HomewalkFailureReason, HomewalkSourceImportPhase, HomewalkSourceImportReceipt,
    };
    let all = if current_2271d48 {
        crate::source_import::app_2271d48_inputs()
    } else {
        crate::source_import::app_inputs()
    };
    let mut prepared = fixture::prepare_source_inputs(&all).await;
    let mut files = StartupFiles::new(&all, &prepared).await;
    let original = files.receiving();
    files.assert_rejected(files.command());
    let mut previous = original.clone();
    previous["contract_version"] = "engram.local-homewalk-receiving/v2".into();
    previous["aa9_source_verification"] = false.into();
    files.set_receiving(&previous);
    files.assert_rejected(files.command());
    let mut current = original;
    current["contract_version"] = if current_2271d48 {
        "engram.local-homewalk-receiving/v4"
    } else {
        "engram.local-homewalk-receiving/v3"
    }
    .into();
    current["aa9_source_verification"] = false.into();
    current["app_source_verification"] = true.into();
    if current_2271d48 {
        current["app_2271d48_source_verification"] = true.into();
    }
    files.set_receiving(&current);
    std::fs::rename(
        files.root.join("document-0.bin"),
        files.root.join("withheld-original.bin"),
    )
    .unwrap();
    let wire =
        crate::source_import::request(&all, prepared.request.source_verification_event_id.clone())
            .encode_to_vec();
    let mut import_id = None;
    for revoked in [false, false, true] {
        if revoked {
            prepared
                .store
                .revoke(prepared.grants[2].grant_id())
                .await
                .unwrap();
        }
        let mut process = Process::start(files.command());
        let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let request = Request::post(format!(
            "http://{}/v1/homewalk/source-imports",
            process.address
        ))
        .header(
            "x-engram-import-capability",
            prepared.grants[2].secret().expose_header(),
        )
        .header(
            "x-engram-homewalk-contract",
            "engram.homewalk-source-import/v1",
        )
        .header("idempotency-key", "app-missing-original-retry")
        .header("content-type", "application/x-protobuf")
        .body(Body::from(wire.clone()))
        .unwrap();
        let response = tokio::time::timeout(Duration::from_secs(35), client.request(request))
            .await
            .unwrap()
            .unwrap();
        if revoked {
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
        } else {
            assert_eq!(response.status(), StatusCode::OK);
            let bytes = to_bytes(Body::new(response.into_body()), 1_048_576)
                .await
                .unwrap();
            let receipt = HomewalkSourceImportReceipt::decode(bytes.as_ref()).unwrap();
            assert_eq!(
                receipt.phase,
                HomewalkSourceImportPhase::EvidencePending as i32
            );
            assert_eq!(
                receipt.failure.as_ref().unwrap().reason,
                HomewalkFailureReason::RuntimeUnavailable as i32
            );
            assert!(receipt.failure.unwrap().retryable);
            assert!(receipt.verified_evidence_ids.is_empty());
            if let Some(previous) = &import_id {
                assert_eq!(&receipt.import_id, previous);
            }
            import_id = Some(receipt.import_id);
        }
        files.assert_redacted(&process.stop());
    }
}

async fn append(process: &Process, secret: &str, wire: &[u8], path: &str) -> Value {
    let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let request = Request::post(format!("http://{}{path}", process.address))
        .header("x-engram-import-capability", secret)
        .header("x-engram-homewalk-contract", CONTRACT)
        .header("content-type", "application/x-protobuf")
        .body(Body::from(wire.to_vec()))
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        let response = client.request(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        serde_json::from_slice(
            &to_bytes(Body::new(response.into_body()), 4096)
                .await
                .unwrap(),
        )
        .unwrap()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual configured binary against disposable PostgreSQL"]
async fn app_source_route_requires_its_explicit_receiving_profile() {
    explicit_route(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual configured 2271d48 binary against disposable PostgreSQL"]
async fn app_2271d48_source_route_requires_its_explicit_receiving_profile() {
    explicit_route(true).await;
}

async fn explicit_route(current_2271d48: bool) {
    let path = if current_2271d48 {
        "/v1/homewalk/source-verifications/2271d48"
    } else {
        PATH
    };
    let registration = if current_2271d48 {
        app_2271d48_source_verification_schema_registrations()[0]
    } else {
        app_source_verification_schema_registrations()[0]
    };

    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let mut configuration = StartupFiles::new(&all, &prepared).await;
    let original = configuration.receiving();
    let mut previous = Process::start(configuration.command());
    assert_eq!(
        previous.unauthenticated_post(path).await,
        StatusCode::NOT_FOUND
    );
    configuration.assert_redacted(&previous.stop());

    let mut selected = json!({
        "contract_version":"engram.local-homewalk-receiving/v3",
        "human_teaching_assertions":false,
        "aa9_source_verification":false,
        "app_source_verification":true
    });
    let flag = if current_2271d48 {
        "app_2271d48_source_verification"
    } else {
        "app_source_verification"
    };
    if current_2271d48 {
        selected["contract_version"] = "engram.local-homewalk-receiving/v4".into();
        selected["app_source_verification"] = false.into();
        selected[flag] = true.into();
    }
    configuration.set_receiving(&selected);
    let mut assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    assertion.contract_version = (if current_2271d48 {
        "engram.homewalk-source-verification/v4"
    } else {
        "engram.homewalk-source-verification/v3"
    })
    .into();
    assertion.native_profile = (if current_2271d48 {
        "homewalk-2271d48-app-verification/v1"
    } else {
        "homewalk-8f16d1b-app-verification/v1"
    })
    .into();
    assertion.authentication =
        engram_core::proto::HomewalkNativeAuthentication::NotConfigured as i32;
    let event_id = Uuid::now_v7();
    let wire = fixture::signed(
        &all,
        fixture::id(&all["source_actors"]["bridge"]),
        event_id.as_bytes(),
        registration,
        assertion.encode_to_vec(),
        vec![],
    );
    for disposition in ["ACCEPTED", "DUPLICATE"] {
        let mut current = Process::start(configuration.command());
        assert_eq!(
            current.unauthenticated_post(path).await,
            StatusCode::FORBIDDEN
        );
        let receipt = append(
            &current,
            &prepared.grants[2].secret().expose_header(),
            &wire,
            path,
        )
        .await;
        assert_eq!(
            receipt,
            json!({
                "contractVersion": CONTRACT, "eventId": event_id.to_string(),
                "disposition": disposition, "admissionScope": "local-development-only"
            })
        );
        configuration.assert_redacted(&current.stop());
    }

    let mut widened_original = original;
    widened_original["app_source_verification"] = json!(false);
    let mut missing = selected.clone();
    missing.as_object_mut().unwrap().remove(flag);
    let mut empty = selected.clone();
    empty[flag] = json!(false);
    let mut unknown = selected;
    unknown["implicit_source_upgrade"] = json!(true);
    for refused in [widened_original, missing, empty, unknown] {
        configuration.set_receiving(&refused);
        configuration.assert_rejected(configuration.command());
    }
}
