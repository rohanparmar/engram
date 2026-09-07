//! Append retries and native old-revocation semantics across imported revisions.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_hub::homewalk::consent::{
    ConsentError, CurrentConsentJournal, InstalledConsentAuthority,
};
use serde_json::Value;

use super::{defaults, setup};

async fn admit(vectors: &Value, command: &str) {
    let body: Value = serde_json::from_str(command).unwrap();
    defaults::admit_source(
        defaults::PROFILE_WIRE,
        vectors,
        &body["corpus"],
        "participant",
        body["signer_actor_id"].as_str().unwrap(),
    )
    .await;
}

pub async fn durable() {
    let vectors = defaults::fixture();
    let lifecycle: Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent-lifecycle.json"
    ))
    .unwrap();
    let cases = &lifecycle["append"];
    let mut journal = defaults::receiver().await;
    let enrollment = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    let enrolled_signature = setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap());
    let enrolled = journal
        .enroll(enrollment, &enrolled_signature)
        .await
        .unwrap();
    let binding = vectors["binding_utf8"].as_str().unwrap().as_bytes();
    let bound_signature = setup::unhex(vectors["binding_signature_hex"].as_str().unwrap());
    let bound = journal
        .bind_manifest(binding, &bound_signature)
        .await
        .unwrap();
    second_manifest_positive(&mut journal, &vectors).await;
    let update = vectors["append_after_binding_utf8"].as_str().unwrap();
    admit(&vectors, update).await;
    let signed = setup::unhex(
        vectors["append_after_binding_signature_hex"]
            .as_str()
            .unwrap(),
    );
    let withdrawn = journal.append(update.as_bytes(), &signed).await.unwrap();
    assert_eq!(withdrawn.revision(), 3);
    drop(journal);
    let mut journal = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(defaults::PROFILE_WIRE).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        journal.append(update.as_bytes(), &signed).await.unwrap(),
        withdrawn
    );
    assert_eq!(
        journal
            .enroll(enrollment, &enrolled_signature)
            .await
            .unwrap(),
        enrolled
    );
    assert_eq!(
        journal
            .bind_manifest(binding, &bound_signature)
            .await
            .unwrap(),
        bound
    );
    for name in ["changed_retry", "removed_revocation", "altered_prior"] {
        let case = &cases[name];
        let wire = case["command_utf8"].as_str().unwrap();
        admit(&vectors, wire).await;
        assert_eq!(
            journal
                .append(
                    wire.as_bytes(),
                    &setup::unhex(case["signature_hex"].as_str().unwrap())
                )
                .await,
            Err(ConsentError::Conflict),
            "{name}"
        );
    }
    let later = &cases["later_grant"];
    admit(&vectors, later["command_utf8"].as_str().unwrap()).await;
    let head = journal
        .append(
            later["command_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(later["signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(head.revision(), 4);
    assert_eq!(
        head.sha256().as_slice(),
        setup::unhex(later["head_sha256"].as_str().unwrap())
    );
    for (purpose, revision) in [("fixture", 1), ("second-purpose", 2)] {
        assert_eq!(
            journal
                .check_before_io(&defaults::request(&vectors, purpose, revision))
                .await,
            Err(ConsentError::AccessDenied)
        );
    }
    assert_durable_rows(&vectors).await;
}

async fn second_manifest_positive(journal: &mut CurrentConsentJournal, vectors: &Value) {
    let request = defaults::request(vectors, "second-purpose", 2);
    journal.check_before_io(&request).await.unwrap();
    let manifest = engram_core::homewalk_native_manifest::decode_session_manifest(
        vectors["second_manifest_utf8"].as_str().unwrap().as_bytes(),
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    journal
        .with_current_use(&mut client, &request, &manifest, |_| {
            Box::pin(async { Ok(()) })
        })
        .await
        .unwrap();
}

async fn assert_durable_rows(vectors: &Value) {
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.homewalk_consent_heads),(SELECT count(*) FROM engram.homewalk_consent_deletion_outbox),(SELECT count(*) FROM engram.homewalk_consent_manifest_bindings)", &[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(0), 4);
    assert_eq!(row.get::<_, i64>(1), 1);
    assert_eq!(row.get::<_, i64>(2), 2);
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let original = STANDARD
        .decode(body["corpus"]["bytes_base64"].as_str().unwrap())
        .unwrap();
    for row in admin
        .query(
            "SELECT historical_corpus_wire FROM engram.homewalk_consent_manifest_bindings",
            &[],
        )
        .await
        .unwrap()
    {
        assert_eq!(row.get::<_, Vec<u8>>(0), original);
    }
    let outbox = admin.query_one("SELECT deletion_request_id,revision,state FROM engram.homewalk_consent_deletion_outbox", &[]).await.unwrap();
    assert_eq!(
        outbox.get::<_, String>(0),
        vectors["native_deletion_request_id"].as_str().unwrap()
    );
    assert_eq!(outbox.get::<_, i64>(1), 3);
    assert_eq!(outbox.get::<_, String>(2), "QUEUED");
}
