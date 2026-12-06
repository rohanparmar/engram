//! Existing normalization corruption is an access/storage error, not absence.
use super::*;

async fn corrupted_normalization(change: &str) {
    let (_, mut run, receipt) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Deliberate negative storage setup only. Restore guards before the public read.
    admin.batch_execute(change).await.unwrap();
    let before = inventory().await;
    assert!(
        report(&mut run, &receipt).await.is_err(),
        "existing inconsistent normalization must not become epistemic UNKNOWN"
    );
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_existing_segment_metadata_corruption_is_not_absence() {
    Box::pin(corrupted_normalization(
        "BEGIN; ALTER TABLE engram.evidence_segments DISABLE TRIGGER USER;
        UPDATE engram.evidence_segments SET metadata=metadata || '{\"adversarial\":true}'::jsonb;
        ALTER TABLE engram.evidence_segments ENABLE TRIGGER USER; COMMIT;",
    ))
    .await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_existing_segment_selector_corruption_is_not_absence() {
    Box::pin(corrupted_normalization(
        "BEGIN; ALTER TABLE engram.evidence_segments DISABLE TRIGGER USER;
        UPDATE engram.evidence_segments SET frame_start=0,frame_end=1;
        ALTER TABLE engram.evidence_segments ENABLE TRIGGER USER; COMMIT;",
    ))
    .await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_existing_normalization_without_association_is_not_absence() {
    Box::pin(corrupted_normalization(
        "BEGIN; ALTER TABLE engram.event_evidence_segments DISABLE TRIGGER USER;
        DELETE FROM engram.event_evidence_segments;
        ALTER TABLE engram.event_evidence_segments ENABLE TRIGGER USER; COMMIT;",
    ))
    .await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_subject_only_scalar_covers_identity_without_qualifying_source() {
    let mut all = fixture_data();
    all["subject_only_traversable"] = json!(true);
    let (request, payloads) = inputs(&all);
    let batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    assert_eq!(batch.candidates[0].predicate, "traversable");
    assert!(matches!(batch.candidates[0].proposed_value.as_ref(),
        Some(engram_core::proto::homewalk_world_candidate::ProposedValue::CanonicalValue(v))
            if v.value == Some(engram_core::proto::scalar_value::Value::BooleanValue(true))));
    let mut run = prepare_with(all).await;
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(result.identities()[0].state(), IdentityCheckState::Current);
    let candidate = &result.qualification().candidates()[0];
    assert!(candidate.reasons().contains(&Reason::CandidateTypeValid));
    assert!(!candidate
        .reasons()
        .contains(&Reason::IdentityOwnerUnavailable));
    assert!(candidate
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert!(candidate
        .reasons()
        .contains(&Reason::ModelQualificationUnavailable));
    assert_eq!(candidate.verdict(), Verdict::Unknown);
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_missing_first_normalization_does_not_hide_later_corruption() {
    let mut all = proposed_claims::with_proposal(fixture_data());
    let overlay: Value = serde_json::from_str(include_str!(
        "../../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-multiselector.json"
    ))
    .unwrap();
    for (key, value) in overlay.as_object().unwrap() {
        all[key] = value.clone();
    }
    let mut run = prepare_with(all.clone()).await;
    proposed_claims::create_place(&all).await;
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_eq!(
        run.request
            .import_request
            .as_ref()
            .unwrap()
            .source_evidence
            .len(),
        2
    );
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities()[0].state(),
        IdentityCheckState::Current
    );
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let rows = admin.query("SELECT source_event_id,reference_ordinal,evidence_segment_id FROM engram.homewalk_identity_evidence ORDER BY source_event_id,reference_ordinal",&[]).await.unwrap();
    assert_eq!(rows.len(), 2);
    let first_event: Uuid = rows[0].get(0);
    let first_ordinal: i32 = rows[0].get(1);
    let later_segment: Uuid = rows[1].get(2);
    // Negative fixture removes only the first scoped normalization index. All
    // positive Segments/mappings above were created by the actual import owner.
    admin
        .batch_execute("ALTER TABLE engram.homewalk_identity_evidence DISABLE TRIGGER USER")
        .await
        .unwrap();
    admin.execute("DELETE FROM engram.homewalk_identity_evidence WHERE source_event_id=$1 AND reference_ordinal=$2",&[&first_event,&first_ordinal]).await.unwrap();
    admin
        .batch_execute("ALTER TABLE engram.homewalk_identity_evidence ENABLE TRIGGER USER")
        .await
        .unwrap();
    let missing_before = inventory().await;
    let absent = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        absent.identities()[0].state(),
        IdentityCheckState::Unavailable
    );
    assert!(absent.qualification().candidates()[0]
        .reasons()
        .contains(&Reason::SourceEvidenceUnavailable));
    assert_eq!(inventory().await, missing_before);
    admin
        .batch_execute("ALTER TABLE engram.evidence_segments DISABLE TRIGGER USER")
        .await
        .unwrap();
    admin.execute("UPDATE engram.evidence_segments SET metadata=metadata || '{\"adversarial\":true}'::jsonb WHERE evidence_segment_id=$1",&[&later_segment]).await.unwrap();
    admin
        .batch_execute("ALTER TABLE engram.evidence_segments ENABLE TRIGGER USER")
        .await
        .unwrap();
    let corrupt_before = inventory().await;
    assert!(
        report(&mut run, &receipt).await.is_err(),
        "first absent normalization must not mask later existing corruption"
    );
    assert_eq!(inventory().await, corrupt_before);
}
