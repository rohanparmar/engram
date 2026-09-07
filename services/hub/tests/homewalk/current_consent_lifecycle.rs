//! Authenticated journal lifecycle; synthetic delegation is not native authority.

use engram_hub::homewalk::consent::{
    ConsentError, CurrentConsentJournal, InstalledConsentAuthority,
};
use serde_json::Value;

use super::{defaults, setup};

pub async fn source_copy(column: &str) {
    let vectors = defaults::fixture();
    let mut journal = defaults::receiver().await;
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let enrollment = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    let body: Value = serde_json::from_slice(enrollment).unwrap();
    let evidence = uuid::Uuid::parse_str(body["corpus"]["evidence_id"].as_str().unwrap()).unwrap();
    let (changed, restored) = match column {
        "kind" => ("kind='EXTERNAL_RECORD'", "kind='DOCUMENT'"),
        "key_reference" => ("key_reference=decode('55','hex')", "key_reference=NULL"),
        _ => panic!("unknown synthetic corruption column"),
    };
    // Deliberate admin-only corruption of one synthetic row in this disposable
    // DB. The immutable trigger is restored in the same committed transaction;
    // public enrollment runs with all production guards and RLS enabled.
    let signature = setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap());
    for (assignment, accepted) in [(changed, false), (restored, true)] {
        let tx = admin.transaction().await.unwrap();
        tx.batch_execute(
            "ALTER TABLE engram.evidence_objects DISABLE TRIGGER reject_immutable_mutation",
        )
        .await
        .unwrap();
        assert_eq!(
            tx.execute(
                &format!("UPDATE engram.evidence_objects SET {assignment} WHERE evidence_id=$1"),
                &[&evidence]
            )
            .await
            .unwrap(),
            1
        );
        tx.batch_execute(
            "ALTER TABLE engram.evidence_objects ENABLE TRIGGER reject_immutable_mutation",
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let result = journal.enroll(enrollment, &signature).await;
        if accepted {
            assert!(result.is_ok());
        } else {
            assert_eq!(result, Err(ConsentError::AccessDenied));
        }
    }
}

pub async fn suspension() {
    let original = defaults::fixture();
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent-lifecycle.json"
    ))
    .unwrap();
    let cases = &fixtures["suspension"];
    let mut journal = defaults::receiver().await;
    let enrollment = original["enrollment_utf8"].as_str().unwrap().as_bytes();
    let signature = setup::unhex(original["enrollment_signature_hex"].as_str().unwrap());
    let initial = journal.enroll(enrollment, &signature).await.unwrap();
    let request = defaults::request(&original, "fixture", 1);
    journal.check_before_io(&request).await.unwrap();
    let valid = &cases["valid"];
    let exact = valid["command_utf8"].as_str().unwrap().as_bytes();
    let signed = setup::unhex(valid["signature_hex"].as_str().unwrap());
    let head = journal.suspend(exact, &signed).await.unwrap();
    assert_eq!(head.revision(), 2);
    assert_eq!(
        head.sha256().as_slice(),
        setup::unhex(valid["head_sha256"].as_str().unwrap())
    );
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    assert_eq!(journal.suspend(exact, &signed).await.unwrap(), head);
    assert_eq!(
        journal.enroll(enrollment, &signature).await.unwrap(),
        initial
    );
    assert_eq!(
        journal.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    for (name, expected) in [
        ("wrong_signer", ConsentError::AccessDenied),
        ("unknown_reason", ConsentError::InvalidCommand),
        ("unknown_field", ConsentError::InvalidCommand),
        ("changed_retry", ConsentError::Conflict),
    ] {
        let case = &cases[name];
        assert_eq!(
            journal
                .suspend(
                    case["command_utf8"].as_str().unwrap().as_bytes(),
                    &setup::unhex(case["signature_hex"].as_str().unwrap())
                )
                .await,
            Err(expected),
            "{name}"
        );
    }
    assert_eq!(
        journal
            .bind_manifest(
                original["binding_utf8"].as_str().unwrap().as_bytes(),
                &setup::unhex(original["binding_signature_hex"].as_str().unwrap())
            )
            .await,
        Err(ConsentError::AccessDenied)
    );
    drop(journal);
    let mut restarted = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(defaults::PROFILE_WIRE).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(restarted.suspend(exact, &signed).await.unwrap(), head);
    assert_eq!(
        restarted.check_before_io(&request).await,
        Err(ConsentError::AccessDenied)
    );
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.homewalk_consent_heads),(SELECT count(*) FROM engram.homewalk_consent_deletion_outbox),(SELECT count(DISTINCT corpus_sha256) FROM engram.homewalk_consent_heads)", &[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(0), 2);
    assert_eq!(row.get::<_, i64>(1), 0);
    assert_eq!(row.get::<_, i64>(2), 1);
}
