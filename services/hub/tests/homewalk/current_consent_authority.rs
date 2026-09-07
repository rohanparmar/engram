//! Valid outer signatures cannot authorize altered or incomplete authority facts.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_hub::homewalk::consent::ConsentError;
use serde_json::Value;

use super::{defaults, setup};

pub async fn empty_baseline(name: &str, accepted: bool) {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent-empty-baseline.json"
    ))
    .unwrap();
    let fixture = &vectors["cases"][name];
    let body: Value = serde_json::from_str(fixture["enrollment_utf8"].as_str().unwrap()).unwrap();
    let corpus_bytes = STANDARD
        .decode(body["corpus"]["bytes_base64"].as_str().unwrap())
        .unwrap();
    let corpus =
        engram_core::homewalk_native_consent::decode_consent_corpus(&corpus_bytes, 1_048_576)
            .unwrap();
    assert_eq!(corpus.participant_count(), 1);
    assert_eq!(corpus.consent_count(), 0);
    assert_eq!(corpus.revocation_count(), 0);
    // Public setup admits all four exact EvidenceObject Events using their real
    // installed enrollment, participant and verifier source keys before enrollment.
    let mut journal = defaults::receiver_from(defaults::PROFILE_WIRE, fixture).await;
    let request = defaults::request(fixture, "fixture", 1);
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    let result = journal
        .enroll(
            fixture["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(fixture["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await;
    if accepted {
        let head = result.unwrap();
        assert_eq!(head.revision(), 1);
        assert_eq!(
            head.sha256().as_slice(),
            setup::unhex(fixture["enrollment_head_sha256"].as_str().unwrap())
        );
    } else {
        assert_eq!(result, Err(ConsentError::InvalidCommand), "{name}");
    }
    // Enrollment of a valid empty baseline delegates no native protected use.
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
}

pub async fn bindings() {
    let original = defaults::fixture();
    let mut journal = defaults::receiver().await;
    let body: Value = serde_json::from_str(original["enrollment_utf8"].as_str().unwrap()).unwrap();
    let request = defaults::request(&original, "fixture", 1);
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    for name in [
        "unknown_field",
        "wrong_version",
        "missing_authority",
        "duplicate_authority",
        "wrong_native_scope",
        "attestation_bytes",
        "verification_bytes",
        "coverage_boolean",
        "coverage_manifest",
        "coverage_participants",
        "missing_event",
        "wrong_evidence",
    ] {
        let mut changed = body.clone();
        alter(&mut changed, name);
        let (wire, signature) = defaults::sign_command(&changed, "enrollment");
        assert!(journal.enroll(&wire, &signature).await.is_err(), "{name}");
    }
    let (wire, wrong_signature) = defaults::sign_command(&body, "verifier");
    assert_eq!(
        journal.enroll(&wire, &wrong_signature).await,
        Err(ConsentError::AccessDenied)
    );
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.homewalk_consent_enrollments",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    journal
        .enroll(
            original["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(original["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    journal.check_before_io(&request).await.unwrap();
    assert_eq!(format!("{journal:?}"), "CurrentConsentJournal(REDACTED)");
    assert_eq!(format!("{request:?}"), "ConsentUseRequest(REDACTED)");
}

fn alter(body: &mut Value, name: &str) {
    match name {
        "unknown_field" => body["complete"] = true.into(),
        "wrong_version" => body["contract_version"] = "engram.current-consent-enrollment/v2".into(),
        "missing_authority" => body["participant_authorities"] = serde_json::json!([]),
        "duplicate_authority" => {
            let first = body["participant_authorities"][0].clone();
            body["participant_authorities"]
                .as_array_mut()
                .unwrap()
                .push(first);
        }
        "wrong_native_scope" => body["native_tenant_id"] = "tenant:other".into(),
        "attestation_bytes" => {
            body["participant_authorities"][0]["attestation"]["bytes_base64"] = STANDARD
                .encode(b"ALTERED PUBLIC SYNTHETIC ATTESTATION")
                .into();
        }
        "verification_bytes" => {
            body["participant_authorities"][0]["verification"]["bytes_base64"] =
                STANDARD.encode(b"{}").into();
        }
        "coverage_boolean" | "coverage_manifest" | "coverage_participants" => {
            let bytes = STANDARD
                .decode(body["coverage"]["bytes_base64"].as_str().unwrap())
                .unwrap();
            let mut coverage: Value = serde_json::from_slice(&bytes).unwrap();
            match name {
                "coverage_boolean" => coverage["complete"] = true.into(),
                "coverage_manifest" => coverage["manifest_sha256"] = "0".repeat(64).into(),
                _ => coverage["participant_ids"] = serde_json::json!([]),
            }
            body["coverage"]["bytes_base64"] = STANDARD
                .encode(serde_json::to_vec(&coverage).unwrap())
                .into();
        }
        "missing_event" => {
            body["corpus"]["event_id"] = "01989abc-0000-7000-8000-000000000999".into();
        }
        "wrong_evidence" => body["corpus"]["evidence_id"] = body["coverage"]["evidence_id"].clone(),
        _ => panic!("unknown negative input"),
    }
}
