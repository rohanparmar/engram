use engram_hub::homewalk::consent::{ConsentError, InstalledConsentAuthority};

#[path = "homewalk/current_consent_authority.rs"]
mod authority;
#[path = "homewalk/current_consent_fixture.rs"]
mod defaults;
#[path = "homewalk/current_consent_expiry.rs"]
mod expiry;
#[path = "homewalk/current_consent_history.rs"]
mod history;
#[path = "homewalk/current_consent_lifecycle.rs"]
mod lifecycle;
#[path = "homewalk/current_consent_limits.rs"]
mod limits;
#[path = "homewalk/current_consent_operator.rs"]
mod operator;
#[path = "homewalk/current_consent_original.rs"]
mod original;
#[path = "homewalk/current_consent_races.rs"]
mod races;
#[path = "homewalk/current_consent_setup.rs"]
mod setup;
#[path = "homewalk/current_consent_source_scope.rs"]
mod source_scope;
#[path = "homewalk/current_consent_tickets.rs"]
mod tickets;
#[path = "homewalk/current_consent_transactions.rs"]
mod transactions;

#[test]
fn installed_consent_keys_are_explicit_without_enrolling_authority() {
    let profile =
        include_bytes!("../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json");
    assert!(InstalledConsentAuthority::decode(profile).is_ok());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_original_history_requires_independent_current_grant() {
    original::original_history().await;
}

#[tokio::test]
#[ignore = "independently signed original-history inputs through disposable PostgreSQL"]
async fn current_consent_original_attestations_are_closed_and_bound() {
    original::closed_attestations().await;
}

#[tokio::test]
#[ignore = "synthetic historical withdrawal through the public consent owner"]
async fn current_consent_historical_withdrawal_survives_new_current_grant() {
    original::historical_withdrawal().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_original_resealed_substitutions_are_denied() {
    original::resealed_substitutions().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_historical_selection_cannot_authorize_current_use() {
    original::historical_selection().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_original_current_withdrawal_survives_retry_and_reopen() {
    original::withdrawal().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_receiver() {
    let receiver = setup::connect("ENGRAM_CURRENT_CONSENT_OWNER_URL").await;
    let roles = receiver.query_one("SELECT pg_has_role(session_user,'engram_app','MEMBER'),pg_has_role(session_user,'engram_consent_receiver','MEMBER')", &[]).await.unwrap();
    assert!(!roles.get::<_, bool>(0));
    assert!(roles.get::<_, bool>(1));
    let mut journal = defaults::receiver().await;
    let fixture = defaults::fixture();
    let head = journal
        .enroll(
            fixture["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(fixture["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(head.revision(), 1);
    assert_eq!(
        head.sha256().as_slice(),
        setup::unhex(fixture["enrollment_head_sha256"].as_str().unwrap())
    );
    let exact = fixture["enrollment_utf8"].as_str().unwrap().as_bytes();
    let signature = setup::unhex(fixture["enrollment_signature_hex"].as_str().unwrap());
    assert_eq!(journal.enroll(exact, &signature).await.unwrap(), head);
    let mut bad_signature = signature.clone();
    bad_signature[0] ^= 1;
    assert_eq!(
        journal.enroll(exact, &bad_signature).await,
        Err(ConsentError::AccessDenied)
    );
    let request = defaults::request(&fixture, "fixture", 1);
    journal.check_before_io(&request).await.unwrap();
    let manifest = engram_core::homewalk_native_manifest::decode_session_manifest(
        fixture["manifest_utf8"].as_str().unwrap().as_bytes(),
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let mut effects = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let result = journal.with_current_use(&mut effects, &request, &manifest, |tx| Box::pin(async move {
        let row = tx.query_one("SELECT current_user,current_setting('transaction_isolation'),current_setting('engram.purpose')", &[]).await.map_err(|_| ConsentError::Database)?;
        assert_eq!(row.get::<_, String>(0), "engram_app");
        assert_eq!(row.get::<_, String>(1), "read committed");
        assert_eq!(row.get::<_, String>(2), "fixture");
        Ok(7_u64)
    })).await.unwrap();
    assert_eq!(result, 7);
    let binding = fixture["binding_utf8"].as_str().unwrap().as_bytes();
    let bound = journal
        .bind_manifest(
            binding,
            &setup::unhex(fixture["binding_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(bound.revision(), 2);
    assert_eq!(
        bound.sha256().as_slice(),
        setup::unhex(fixture["binding_head_sha256"].as_str().unwrap())
    );
    let second = defaults::request(&fixture, "second-purpose", 2);
    journal.check_before_io(&second).await.unwrap();
    let update: serde_json::Value =
        serde_json::from_str(fixture["append_after_binding_utf8"].as_str().unwrap()).unwrap();
    defaults::admit_source(
        include_bytes!("../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json"),
        &fixture,
        &update["corpus"],
        "participant",
        update["signer_actor_id"].as_str().unwrap(),
    )
    .await;
    let withdrawn = journal
        .append(
            fixture["append_after_binding_utf8"]
                .as_str()
                .unwrap()
                .as_bytes(),
            &setup::unhex(
                fixture["append_after_binding_signature_hex"]
                    .as_str()
                    .unwrap(),
            ),
        )
        .await
        .unwrap();
    assert_eq!(withdrawn.revision(), 3);
    assert_eq!(
        withdrawn.sha256().as_slice(),
        setup::unhex(
            fixture["append_after_binding_head_sha256"]
                .as_str()
                .unwrap()
        )
    );
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    assert_eq!(
        journal.check_before_io(&second).await,
        Err(ConsentError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_manifest_scope() {
    let negatives: serde_json::Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/current-consent-negatives.json"
    ))
    .unwrap();
    let vectors = &negatives["wrong_manifest_tenant"];
    let mut journal = defaults::receiver_from(defaults::PROFILE_WIRE, vectors).await;
    journal
        .enroll(
            vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let request = defaults::request(vectors, "fixture", 1);
    journal.check_before_io(&request).await.unwrap();
    let manifest = engram_core::homewalk_native_manifest::decode_session_manifest(
        vectors["manifest_utf8"].as_str().unwrap().as_bytes(),
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let mut effects = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    assert_eq!(
        journal
            .with_current_use(&mut effects, &request, &manifest, |_| Box::pin(async {
                Ok(())
            }))
            .await,
        Err(ConsentError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_transaction_controls() {
    transactions::controls().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_suspension() {
    lifecycle::suspension().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_source_kind() {
    lifecycle::source_copy("kind").await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_source_key_reference() {
    lifecycle::source_copy("key_reference").await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_enrollment_expiry() {
    expiry::enrollment().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_effect_expiry() {
    expiry::effects().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_ticket_binding() {
    tickets::binding().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_effect_wins_lock() {
    races::effect_first().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_withdrawal_wins_lock() {
    races::withdrawal_first().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_append_history() {
    history::durable().await;
}

#[test]
fn current_consent_public_input_limits() {
    limits::inputs();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_exact_corpus_limit() {
    limits::corpus().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_authority_bindings() {
    authority::bindings().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_empty_baseline() {
    authority::empty_baseline("valid", true).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_empty_baseline_unknown_basis() {
    authority::empty_baseline("unknown_basis", false).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_empty_baseline_unknown_method() {
    authority::empty_baseline("unknown_method", false).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_empty_baseline_malformed_authority() {
    authority::empty_baseline("malformed_authority", false).await;
}
