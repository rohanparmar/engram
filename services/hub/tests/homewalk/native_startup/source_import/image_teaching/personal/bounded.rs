//! Configured public refusals for the separately installed bounded original.
use super::*;
use axum::http::StatusCode;
use engram_core::proto::{EngramErrorCode, HomewalkFailureReason, HomewalkSourceImportPhase};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals, installed public SDK and dedicated owned PostgreSQL restart"]
async fn personal_bounded_teaching_survives_database_process_restart() {
    exercise(true, FixtureProfile::Bounded22ba9d8).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals, HUMAN correction/history and dedicated owned PostgreSQL restart"]
async fn personal_bounded_history_survives_database_process_restart() {
    correction::exercise_profile(
        correction::Journey::DatabaseRestart,
        FixtureProfile::Bounded22ba9d8,
    )
    .await;
}

pub(super) async fn assert_evidence_contract(
    fixture: &PersonalFixture,
    process: &Process,
    item: &Value,
) {
    use axum::{body::Body, http::Request};
    use hyper_util::{client::legacy::Client, rt::TokioExecutor};

    let bounded = fixture.fixture_profile == FixtureProfile::Bounded22ba9d8;
    let rejected = if bounded { vec![1, 2] } else { vec![3] };
    let path = item["image"]["evidence_path"]
        .as_str()
        .unwrap()
        .strip_suffix("/mcap")
        .unwrap();
    let client = Client::builder(TokioExecutor::new()).build_http::<Body>();
    for version in rejected {
        let request = Request::get(format!("http://{}{path}", process.address))
            .header(
                "x-engram-memory-capability",
                &fixture.capabilities["memory"],
            )
            .header(
                "x-engram-evidence-capability",
                &fixture.capabilities["evidence"],
            )
            .header(
                "x-engram-homewalk-contract",
                format!("engram.homewalk-source-evidence/v{version}"),
            )
            .body(Body::empty())
            .unwrap();
        let response = client.request(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(response.headers()["cache-control"], "no-store");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals and disposable PostgreSQL for closed startup profiles"]
async fn personal_bounded_receiver_rejects_mixed_profiles_without_writes() {
    let mut f = PersonalFixture::with_profile(FixtureProfile::Bounded22ba9d8, false).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before = client::inventory(&admin).await;
    let original = f.files.receiving();
    for version in [6, 7, 8] {
        let mut changed = original.clone();
        changed["contract_version"] = format!("engram.local-homewalk-receiving/v{version}").into();
        if version == 6 {
            changed
                .as_object_mut()
                .unwrap()
                .remove("image_history_contract");
        }
        f.files.set_receiving(&changed);
        f.files.assert_rejected(f.files.command());
        assert_eq!(client::inventory(&admin).await, before);
    }
    for field in ["consent_authority", "receiver_connection"] {
        let mut changed = original.clone();
        changed["native_import"][field] = original["native_import"]["document_manifest"].clone();
        f.files.set_receiving(&changed);
        f.files.assert_rejected(f.files.command());
        assert_eq!(client::inventory(&admin).await, before);
    }
    let path = PathBuf::from(
        original["native_import"]["document_manifest"]["path"]
            .as_str()
            .unwrap(),
    );
    let exact = std::fs::read(&path).unwrap();
    let mut document: Value = serde_json::from_slice(&exact).unwrap();
    document["profile"] = "engram.local-native-documents/v1".into();
    document["maximum_document_bytes"] = 1_048_576.into();
    let mut changed = original.clone();
    changed["native_import"]["document_manifest"] = material::pin(
        &f.directory.0,
        "documents.json",
        &serde_json::to_vec(&document).unwrap(),
    );
    f.files.set_receiving(&changed);
    f.files.assert_rejected(f.files.command());
    assert_eq!(client::inventory(&admin).await, before);
    std::fs::write(path, exact).unwrap();
    f.files.set_receiving(&original);
    let mut process = Process::start(f.files.command());
    let mut assertion = f.assertion.clone();
    assertion.contract_version = "engram.homewalk-source-verification/v6".into();
    assertion.native_profile = "homewalk-b830c82-personal-verification/v1".into();
    let wrong = fixture::signed(
        &f.all,
        fixture::id(&f.all["source_actors"]["bridge"]),
        Uuid::now_v7().as_bytes(),
        personal_b830c82_source_verification_schema_registrations()[0],
        assertion.encode_to_vec(),
        vec![],
    );
    for (route, expected) in [
        (FixtureProfile::B830c82.route(), StatusCode::NOT_FOUND),
        (
            FixtureProfile::Bounded22ba9d8.route(),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(
            post(
                process.address,
                route,
                "engram.homewalk-personal-source-admission/v1",
                &f.capabilities["import"],
                wrong.clone(),
                None
            )
            .await
            .0,
            expected
        );
        assert_eq!(client::inventory(&admin).await, before);
    }
    f.files.assert_redacted(&process.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals and configured public declaration/operator limit refusals"]
async fn personal_bounded_receiver_preserves_declared_and_operator_byte_limits() {
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let mut f = PersonalFixture::with_profile(FixtureProfile::Bounded22ba9d8, false).await;
    let original = f.assertion.clone();
    let mut process = Process::start(f.files.command());
    for (index, (archive, bytes, over)) in [
        (true, 1_073_741_824, false),
        (true, 1_073_741_825, true),
        (false, 536_870_912, false),
        (false, 536_870_913, true),
    ]
    .into_iter()
    .enumerate()
    {
        f.assertion = original.clone();
        f.assertion.imported_revision = 100 + index as u64;
        if archive {
            f.assertion.archive_byte_count = bytes;
            f.assertion.documents[0].byte_count = bytes;
        } else {
            f.assertion.members[0].byte_count = bytes;
        }
        let command = f.admit(&cli, &process).await;
        let key = format!("bounded-byte-limit-{index}");
        let response = post(
            process.address,
            "/v2/homewalk/source-imports",
            IMPORT,
            &f.capabilities["import"],
            command.encode_to_vec(),
            Some(&key),
        )
        .await;
        assert_eq!(response.0, StatusCode::OK);
        let receipt = HomewalkSourceImportReceipt::decode(response.1.as_slice()).unwrap();
        assert!(receipt.verified_evidence_ids.is_empty());
        let failure = receipt.failure.unwrap();
        // Exact ceilings pass preflight and reach the deliberately mismatched
        // original EvidenceObject size. Over-limit declarations stop before I/O.
        assert_eq!(
            receipt.phase,
            if over {
                HomewalkSourceImportPhase::EvidencePending
            } else {
                HomewalkSourceImportPhase::Quarantined
            } as i32
        );
        assert_eq!(
            failure.reason,
            if over {
                HomewalkFailureReason::RuntimeUnavailable
            } else {
                HomewalkFailureReason::InvalidArgument
            } as i32
        );
        assert_eq!(failure.retryable, over);
    }
    f.files.assert_redacted(&process.stop());
    f.assertion = original;
    f.assertion.imported_revision = 200;
    let mut receiving = f.files.receiving();
    let path = PathBuf::from(
        receiving["native_import"]["document_manifest"]["path"]
            .as_str()
            .unwrap(),
    );
    let mut document: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    document["maximum_document_bytes"] = 8_388_608.into();
    receiving["native_import"]["document_manifest"] = material::pin(
        &f.directory.0,
        "documents.json",
        &serde_json::to_vec(&document).unwrap(),
    );
    f.files.set_receiving(&receiving);
    let mut process = Process::start(f.files.command());
    let command = f.admit(&cli, &process).await;
    let response = post(
        process.address,
        "/v2/homewalk/source-imports",
        IMPORT,
        &f.capabilities["import"],
        command.encode_to_vec(),
        Some("bounded-operator-limit"),
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    let receipt = HomewalkSourceImportReceipt::decode(response.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, 2);
    assert!(receipt.verified_evidence_ids.is_empty());
    let failure = receipt.failure.unwrap();
    assert_eq!(failure.code, EngramErrorCode::Retryable as i32);
    assert_eq!(
        failure.reason,
        HomewalkFailureReason::RuntimeUnavailable as i32
    );
    assert!(failure.retryable);
    f.files.assert_redacted(&process.stop());
}
