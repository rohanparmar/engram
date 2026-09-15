//! Public journal over original history and independently signed current intent.

use super::{defaults, setup, ConsentError, InstalledConsentAuthority};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::homewalk::consent::CurrentConsentJournal;
use serde_json::Value;

#[path = "current_consent_original_fixture.rs"]
pub(super) mod fixture;

async fn receiver(profile: &[u8], vectors: &Value) -> CurrentConsentJournal {
    let authority = InstalledConsentAuthority::decode_app_2271d48(profile).unwrap();
    let policy = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&setup::source_policy(profile, vectors))
            .unwrap()
            .into_boxed_slice(),
    )
    .unwrap();
    setup::receiver_with_installed_authority(profile, vectors, policy, authority).await
}

pub async fn original_history() {
    let (profile, vectors) = fixture::fixture();
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let current = fixture::bytes(&body["corpus"]);
    engram_core::homewalk_native_consent::decode_consent_corpus(&current, 1_048_576).unwrap();
    assert_eq!(
        fixture::sha(fixture::ORIGINAL.as_bytes()),
        "ba4358b15651c09f8b96f74b36c508b98dd3eb8f7f15e964120e68db1aaf80a9"
    );
    assert_eq!(
        fixture::bytes(&body["historical_corpus"]),
        fixture::ORIGINAL.as_bytes()
    );
    let original: Value = serde_json::from_str(fixture::ORIGINAL).unwrap();
    let corpus: Value = serde_json::from_slice(&current).unwrap();
    assert_eq!(corpus["participants"], original["participants"]);
    assert_eq!(corpus["consents"][0], original["consents"][0]);
    assert_eq!(corpus["revocations"], original["revocations"]);
    let mut journal = receiver(&profile, &vectors).await;
    let wire = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    let signature = setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap());
    let head = journal.enroll(wire, &signature).await.unwrap();
    assert_eq!(head.revision(), 1);
    assert_eq!(journal.enroll(wire, &signature).await.unwrap(), head);
    let request = fixture::request(&profile, &body);
    journal.check_before_io(&request).await.unwrap();
    drop(journal);
    let mut reopened = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode_app_2271d48(&profile).unwrap(),
    )
    .await
    .unwrap();
    reopened.check_before_io(&request).await.unwrap();
    let manifest = engram_core::homewalk_native_manifest::decode_session_manifest(
        fixture::MANIFEST.as_bytes(),
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let mut effects = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    assert_eq!(
        reopened
            .with_current_use(&mut effects, &request, &manifest, |_| Box::pin(async {
                Ok(71_u64)
            }))
            .await
            .unwrap(),
        71
    );
    let mut changed = body.clone();
    changed["contract_version"] = "engram.current-consent-enrollment/v1".into();
    let (wire, signature) = fixture::signed(&profile, &vectors, &changed, "enrollment");
    assert_eq!(
        reopened.enroll(&wire, &signature).await,
        Err(ConsentError::InvalidCommand)
    );
    changed.as_object_mut().unwrap().remove("historical_corpus");
    for (name, value) in [
        ("historical_corpus", Value::Null),
        ("current_grants", serde_json::json!([])),
    ] {
        let mut legacy = changed.clone();
        legacy[name] = value;
        let (wire, signature) = fixture::signed(&profile, &vectors, &legacy, "enrollment");
        assert_eq!(
            reopened.enroll(&wire, &signature).await,
            Err(ConsentError::InvalidCommand)
        );
    }
}

pub async fn resealed_substitutions() {
    let (profile, original) = fixture::fixture();
    let baseline: Value =
        serde_json::from_str(original["enrollment_utf8"].as_str().unwrap()).unwrap();
    for (index, case) in [
        "grant_expiry",
        "grant_purpose",
        "grant_modality",
        "grant_authority_time",
        "historical_omitted",
        "historical_changed",
        "historical_only",
        "unlisted_grant",
        "coverage_history",
    ]
    .iter()
    .enumerate()
    {
        let mut body = baseline.clone();
        let mut corpus: Value = serde_json::from_slice(&fixture::bytes(&body["corpus"])).unwrap();
        change(&mut corpus, case);
        body["corpus"] = fixture::source(0x41, &serde_json::to_vec(&corpus).unwrap());
        fixture::rebind_coverage(&mut body);
        if *case == "coverage_history" {
            let mut coverage: Value =
                serde_json::from_slice(&fixture::bytes(&body["coverage"])).unwrap();
            coverage["historical_corpus_sha256"] = "ab".repeat(32).into();
            body["coverage"] = fixture::source(0x42, &serde_json::to_vec(&coverage).unwrap());
        }
        fixture::renumber(&mut body, 0x1000 + u64::try_from(index).unwrap() * 16);
        // Every negative remains a native-valid corpus and has real, exact,
        // independently admitted signed sources. A missing source is no oracle.
        engram_core::homewalk_native_consent::decode_consent_corpus(
            &fixture::bytes(&body["corpus"]),
            1_048_576,
        )
        .unwrap();
        let vectors = fixture::vectors_for(&profile, &original, &body);
        let mut journal = receiver(&profile, &vectors).await;
        let result = journal
            .enroll(
                vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
                &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
            )
            .await;
        assert_eq!(result, Err(ConsentError::AccessDenied), "{case}");
    }
    // The same scope, signers, public source and journal owners accept the valid
    // control after every denied attempt; no unsuccessful enrollment persists.
    let mut valid = baseline;
    fixture::renumber(&mut valid, 0x2000);
    let vectors = fixture::vectors_for(&profile, &original, &valid);
    let mut journal = receiver(&profile, &vectors).await;
    assert_eq!(
        journal
            .enroll(
                vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
                &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap())
            )
            .await
            .unwrap()
            .revision(),
        1
    );
    journal
        .check_before_io(&fixture::request(&profile, &valid))
        .await
        .unwrap();
}

fn change(corpus: &mut Value, case: &str) {
    let grant = &mut corpus["consents"][1];
    match case {
        "grant_expiry" => {
            grant["expires_at_utc"] = "2027-01-01T00:00:00Z".into();
            grant["retention"]["expires_at_utc"] = "2027-01-01T00:00:00Z".into();
        }
        "grant_purpose" => {
            grant["allowed_purposes"] = serde_json::json!(["REVIEW"]);
        }
        "grant_modality" => {
            grant["recording_modalities"] = serde_json::json!(["RGB_VIDEO"]);
        }
        "grant_authority_time" => {
            grant["authority"]["asserted_at_utc"] = "2026-09-13T03:00:00Z".into();
        }
        _ => {}
    }
    fixture::rehash_grant(grant);
    match case {
        "historical_omitted" => {
            corpus["consents"].as_array_mut().unwrap().remove(0);
        }
        "historical_changed" => {
            corpus["consents"][0]["allowed_purposes"] = serde_json::json!(["REVIEW"]);
            fixture::rehash_grant(&mut corpus["consents"][0]);
        }
        "historical_only" => {
            corpus["consents"].as_array_mut().unwrap().pop();
        }
        "unlisted_grant" => {
            let mut extra = corpus["consents"][1].clone();
            extra["consent_id"] = "consent:engram-unlisted-test".into();
            fixture::rehash_grant(&mut extra);
            corpus["consents"].as_array_mut().unwrap().push(extra);
        }
        _ => {}
    }
}

pub async fn historical_selection() {
    use engram_core::homewalk_native_consent::{
        decode_consent_corpus, evaluate_consistency, ConsentRequest,
    };
    // A explicitly resealed synthetic negative keeps a historical grant active
    // at test time. The original file remains untouched; this is not its receipt.
    let mut historical: Value = serde_json::from_str(fixture::ORIGINAL).unwrap();
    let expires = (chrono::Utc::now() + chrono::Duration::hours(3))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    historical["consents"][0]["expires_at_utc"] = expires.clone().into();
    historical["consents"][0]["retention"]["expires_at_utc"] = expires.into();
    fixture::rehash_grant(&mut historical["consents"][0]);
    let (profile, vectors) = fixture::fixture_with_history(
        &serde_json::to_string(&historical).unwrap(),
        chrono::Duration::hours(1),
    );
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let corpus_wire = fixture::bytes(&body["corpus"]);
    let corpus = decode_consent_corpus(&corpus_wire, 1_048_576).unwrap();
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let native = evaluate_consistency(
        &corpus,
        &ConsentRequest {
            tenant_id: body["native_tenant_id"].as_str().unwrap().into(),
            site_id: body["native_site_id"].as_str().unwrap().into(),
            session_id: body["native_session_id"].as_str().unwrap().into(),
            participant_ids: vec![body["participant_authorities"][0]["participant_id"]
                .as_str()
                .unwrap()
                .into()],
            operation: "PROCESSING".into(),
            purpose: "REVIEW".into(),
            zone_id: "zone:test".into(),
            planned_at_utc: now.clone(),
            commit_at_utc: now,
        },
    )
    .unwrap();
    assert_eq!(
        native.selected_consent_sha256(),
        &[historical["consents"][0]["consent_record_sha256"]
            .as_str()
            .unwrap()]
    );
    let mut journal = receiver(&profile, &vectors).await;
    journal
        .enroll(
            vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let request = fixture::request(&profile, &body);
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    let manifest = engram_core::homewalk_native_manifest::decode_session_manifest(
        fixture::MANIFEST.as_bytes(),
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let mut effects = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let result: Result<(), ConsentError> = journal
        .with_current_use(&mut effects, &request, &manifest, |_| {
            Box::pin(async { panic!("historical grant must not authorize effects") })
        })
        .await;
    assert_eq!(result, Err(ConsentError::AccessDenied));
}

pub async fn closed_attestations() {
    let (profile, original) = fixture::fixture();
    let baseline: Value =
        serde_json::from_str(original["enrollment_utf8"].as_str().unwrap()).unwrap();
    let assertion: Value = serde_json::from_slice(&fixture::bytes(
        &baseline["participant_authorities"][0]["attestation"],
    ))
    .unwrap();
    let mut cases = Vec::new();
    for field in [
        "authority_profile_sha256",
        "manifest_sha256",
        "historical_corpus_sha256",
    ] {
        let mut altered = assertion.clone();
        altered[field] = "ab".repeat(32).into();
        cases.push((
            serde_json::to_vec(&altered).unwrap(),
            ConsentError::AccessDenied,
        ));
    }
    let mut altered = assertion.clone();
    altered["controller_key"]["not_after_utc"] = "2028-01-01T00:00:00Z".into();
    cases.push((
        serde_json::to_vec(&altered).unwrap(),
        ConsentError::AccessDenied,
    ));
    let mut altered = assertion.clone();
    altered["current_grant_intent"]["allowed_purposes"] = serde_json::json!(["REVIEW"]);
    cases.push((
        serde_json::to_vec(&altered).unwrap(),
        ConsentError::AccessDenied,
    ));
    let mut altered = assertion.clone();
    altered["current_grant_intent"]["authority"]["implicit_approval"] = true.into();
    cases.push((
        serde_json::to_vec(&altered).unwrap(),
        ConsentError::InvalidCommand,
    ));
    let original_wire = serde_json::to_string(&assertion).unwrap();
    for (needle, replacement) in [
        (
            "\"basis\":\"SELF\"",
            "\"basis\":\"SELF\",\"basis\":\"SELF\"",
        ),
        (
            "\"training_permission\":\"DENIED\"",
            "\"training_permission\":\"DENIED\",\"training_permission\":\"DENIED\"",
        ),
    ] {
        assert!(original_wire.contains(needle));
        cases.push((
            original_wire.replacen(needle, replacement, 1).into_bytes(),
            ConsentError::InvalidCommand,
        ));
    }
    for (index, (exact, expected)) in cases.into_iter().enumerate() {
        let mut body = baseline.clone();
        fixture::replace_attestation(&mut body, &exact);
        fixture::renumber(&mut body, 0x3000 + u64::try_from(index).unwrap() * 16);
        engram_core::homewalk_native_consent::decode_consent_corpus(
            &fixture::bytes(&body["corpus"]),
            1_048_576,
        )
        .unwrap();
        let vectors = fixture::vectors_for(&profile, &original, &body);
        let mut journal = receiver(&profile, &vectors).await;
        assert_eq!(
            journal
                .enroll(
                    vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
                    &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap())
                )
                .await,
            Err(expected),
            "attestation case {index}"
        );
    }
    let mut valid = baseline;
    fixture::renumber(&mut valid, 0x4000);
    let vectors = fixture::vectors_for(&profile, &original, &valid);
    let mut journal = receiver(&profile, &vectors).await;
    journal
        .enroll(
            vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    journal
        .check_before_io(&fixture::request(&profile, &valid))
        .await
        .unwrap();
}

pub async fn historical_withdrawal() {
    // A separately authored synthetic historical withdrawal tests preservation.
    // The producer-original file itself has no withdrawal and is never changed.
    let (_, seed) = fixture::fixture();
    let mut historical: Value = serde_json::from_str(fixture::ORIGINAL).unwrap();
    let withdrawal = fixture::withdrawal(&historical["consents"][0], &seed);
    historical["revocations"]
        .as_array_mut()
        .unwrap()
        .push(withdrawal);
    let (profile, original) = fixture::fixture_with_history(
        &serde_json::to_string(&historical).unwrap(),
        chrono::Duration::zero(),
    );
    let baseline: Value =
        serde_json::from_str(original["enrollment_utf8"].as_str().unwrap()).unwrap();
    for (index, remove) in [true, false].into_iter().enumerate() {
        let mut body = baseline.clone();
        let mut corpus: Value = serde_json::from_slice(&fixture::bytes(&body["corpus"])).unwrap();
        if remove {
            corpus["revocations"] = serde_json::json!([]);
        } else {
            corpus["revocations"][0]["reason"] = "Altered historical withdrawal".into();
            fixture::rehash_withdrawal(&mut corpus["revocations"][0]);
        }
        body["corpus"] = fixture::source(0x41, &serde_json::to_vec(&corpus).unwrap());
        fixture::rebind_coverage(&mut body);
        fixture::renumber(&mut body, 0x5000 + u64::try_from(index).unwrap() * 16);
        engram_core::homewalk_native_consent::decode_consent_corpus(
            &fixture::bytes(&body["corpus"]),
            1_048_576,
        )
        .unwrap();
        let vectors = fixture::vectors_for(&profile, &original, &body);
        let mut journal = receiver(&profile, &vectors).await;
        assert_eq!(
            journal
                .enroll(
                    vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
                    &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap())
                )
                .await,
            Err(ConsentError::AccessDenied)
        );
    }
    let mut body = baseline;
    fixture::renumber(&mut body, 0x6000);
    let vectors = fixture::vectors_for(&profile, &original, &body);
    let mut journal = receiver(&profile, &vectors).await;
    journal
        .enroll(
            vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(
        journal
            .check_before_io(&fixture::request(&profile, &body))
            .await,
        Err(ConsentError::AccessDenied)
    );
}

pub async fn withdrawal() {
    let (profile, vectors) = fixture::fixture();
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let mut journal = receiver(&profile, &vectors).await;
    let wire = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    let signature = setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap());
    let initial = journal.enroll(wire, &signature).await.unwrap();
    let request = fixture::request(&profile, &body);
    journal.check_before_io(&request).await.unwrap();
    let mut corpus: Value = serde_json::from_slice(&fixture::bytes(&body["corpus"])).unwrap();
    let withdrawal = fixture::withdrawal(&corpus["consents"][1], &vectors);
    corpus["revocations"]
        .as_array_mut()
        .unwrap()
        .push(withdrawal);
    let corpus_wire = serde_json::to_vec(&corpus).unwrap();
    engram_core::homewalk_native_consent::decode_consent_corpus(&corpus_wire, 1_048_576).unwrap();
    let signer = body["participant_authorities"][0]["key"]["actor_id"]
        .as_str()
        .unwrap();
    let update = serde_json::json!({"contract_version":"engram.current-consent-append/v1",
        "enrollment_id":body["enrollment_id"],"request_id":"current-original-withdrawal",
        "expected_revision":initial.revision(),"expected_head_sha256":fixture::hex(initial.sha256()),
        "signer_actor_id":signer,"corpus":fixture::source(0x48,&corpus_wire)});
    defaults::admit_source(&profile, &vectors, &update["corpus"], "participant", signer).await;
    let (update_wire, update_signature) =
        fixture::signed(&profile, &vectors, &update, "participant");
    let withdrawn = journal
        .append(&update_wire, &update_signature)
        .await
        .unwrap();
    assert_eq!(withdrawn.revision(), 2);
    assert_eq!(
        journal
            .append(&update_wire, &update_signature)
            .await
            .unwrap(),
        withdrawn
    );
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    assert_eq!(journal.enroll(wire, &signature).await.unwrap(), initial);
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    let mut omitted = update.clone();
    omitted["expected_revision"] = withdrawn.revision().into();
    omitted["expected_head_sha256"] = fixture::hex(withdrawn.sha256()).into();
    omitted["request_id"] = "cannot-remove-withdrawal".into();
    omitted["corpus"] = fixture::source(0x49, &fixture::bytes(&body["corpus"]));
    defaults::admit_source(
        &profile,
        &vectors,
        &omitted["corpus"],
        "participant",
        signer,
    )
    .await;
    let (wire, signature) = fixture::signed(&profile, &vectors, &omitted, "participant");
    assert_eq!(
        journal.append(&wire, &signature).await,
        Err(ConsentError::Conflict)
    );
    drop(journal);
    let mut reopened = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode_app_2271d48(&profile).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        reopened.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
}
