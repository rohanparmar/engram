use engram_hub::homewalk::consent::{ConsentError, ConsentUseRequest, InstalledConsentAuthority};

#[path = "homewalk/current_consent_setup.rs"]
mod setup;

#[test]
fn installed_consent_keys_are_explicit_without_enrolling_authority() {
    let profile =
        include_bytes!("../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json");
    assert!(InstalledConsentAuthority::decode(profile).is_ok());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_receiver() {
    let mut journal = setup::receiver().await;
    let fixture = setup::fixture();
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
    let body: serde_json::Value = serde_json::from_slice(exact).unwrap();
    let request = ConsentUseRequest::new(
        uuid::Uuid::parse_str(setup::profile()["receiver_actor_id"].as_str().unwrap()).unwrap(),
        "fixture",
        body["native_session_id"].as_str().unwrap(),
        1,
        setup::unhex(fixture["manifest_sha256"].as_str().unwrap())
            .try_into()
            .unwrap(),
        [0x31; 32],
    )
    .unwrap();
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
    let second = ConsentUseRequest::new(
        uuid::Uuid::parse_str(
            setup::profile()["enrollment_key"]["actor_id"]
                .as_str()
                .unwrap(),
        )
        .unwrap(),
        "second-purpose",
        body["native_session_id"].as_str().unwrap(),
        2,
        setup::unhex(fixture["second_manifest_sha256"].as_str().unwrap())
            .try_into()
            .unwrap(),
        [0x32; 32],
    )
    .unwrap();
    journal.check_before_io(&second).await.unwrap();
    let update: serde_json::Value =
        serde_json::from_str(fixture["append_after_binding_utf8"].as_str().unwrap()).unwrap();
    setup::admit_source(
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
