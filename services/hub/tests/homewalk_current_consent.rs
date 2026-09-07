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
}
