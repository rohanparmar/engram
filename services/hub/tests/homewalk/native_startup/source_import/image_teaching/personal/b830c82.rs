//! Exact b830 producer bytes, explicit synthetic current actors, configured public receiver.
//! These tests do not establish phone capture or model/measurement qualification.
use super::*;
use axum::http::StatusCode;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "separately pinned b830 originals, installed public SDK and dedicated owned PostgreSQL restart"]
async fn personal_b830_original_teaching_survives_database_process_restart() {
    exercise(true, FixtureProfile::B830c82).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "separately pinned b830 originals, HUMAN correction/history and dedicated owned PostgreSQL restart"]
async fn personal_b830_history_survives_database_process_restart() {
    correction::exercise_profile(
        correction::Journey::DatabaseRestart,
        FixtureProfile::B830c82,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "b830 configured receiver rejects mismatched installation/source pairs without canonical writes"]
async fn personal_b830_receiver_rejects_old_pair_and_participant_configuration() {
    let mut f = PersonalFixture::with_profile(FixtureProfile::B830c82, false).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before = client::inventory(&admin).await;
    let original = f.files.receiving();
    for version in [
        "engram.local-homewalk-receiving/v6",
        "engram.local-homewalk-receiving/v7",
    ] {
        let mut changed = original.clone();
        changed["contract_version"] = version.into();
        if version.ends_with("/v6") {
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
    f.files.set_receiving(&original);
    let mut process = Process::start(f.files.command());
    let actor = fixture::id(&f.all["source_actors"]["bridge"]);
    let mut assertion = f.assertion.clone();
    assertion.contract_version = "engram.homewalk-source-verification/v5".into();
    assertion.native_profile = "homewalk-3def75f-personal-verification/v1".into();
    let old = fixture::signed(
        &f.all,
        actor,
        Uuid::now_v7().as_bytes(),
        personal_source_verification_schema_registrations()[0],
        assertion.encode_to_vec(),
        vec![],
    );
    for (route, expected) in [
        (
            FixtureProfile::Original3def75f.route(),
            StatusCode::NOT_FOUND,
        ),
        (FixtureProfile::B830c82.route(), StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(
            post(
                process.address,
                route,
                "engram.homewalk-personal-source-admission/v1",
                &f.capabilities["import"],
                old.clone(),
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
