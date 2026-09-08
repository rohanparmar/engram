//! Public-owner current-use, atomicity and existing-state refusals.

use super::*;

async fn ready() -> (Value, Run, HomewalkImportReceipt, Uuid) {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    (all, run, import, assertion)
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_review_source_does_not_authorize_import_controller() {
    let (_, mut run, import, assertion) = ready().await;
    let before = inventory().await;
    let reads = run
        .control
        .ancillary_checks
        .load(std::sync::atomic::Ordering::SeqCst);
    assert!(run
        .store
        .append_native_human_teaching_claim(
            run.grants[3].secret(),
            Uuid::from_slice(&import.import_id).unwrap(),
            assertion,
            &fixture::profile(),
            &mut run.owner
        )
        .await
        .is_err());
    assert_eq!(
        run.control
            .ancillary_checks
            .load(std::sync::atomic::Ordering::SeqCst),
        reads
    );
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_requires_current_import_grant_after_source_admission() {
    let (_, mut run, import, assertion) = ready().await;
    run.store.revoke(run.grants[2].grant_id()).await.unwrap();
    let before = inventory().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_source_prior_must_be_present_finite_and_in_range() {
    let (all, run, _, assertion) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let original: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&assertion],
        )
        .await
        .unwrap()
        .get(0);
    let mut receiver = HumanTeachingAdmissionStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        fixture::context(&all),
        fixture::source_policy(&all),
    )
    .await
    .unwrap();
    let before = inventory().await;
    for prior in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(-0.1),
        Some(1.1),
    ] {
        // The legitimate signer refuses schema-invalid payloads. Send a damaged
        // retained envelope to the actual receiver: this proves the closed-schema
        // admission boundary, not a valid signature or native consumer attempt.
        let mut event = engram_core::proto::EventEnvelope::decode(original.as_slice()).unwrap();
        let payload = event.payload.as_mut().unwrap();
        let mut source = HomewalkHumanTeachingAssertion::decode(payload.value.as_slice()).unwrap();
        source.initial_confidence = prior;
        payload.value = source.encode_to_vec();
        assert_eq!(
            receiver
                .append_human_teaching_assertion(run.grants[3].secret(), &event.encode_to_vec())
                .await
                .unwrap_err(),
            engram_hub::homewalk::admission::HomewalkAdmissionError::InvalidEnvelope
        );
        assert_eq!(inventory().await, before);
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_denies_ambiguous_separate_assertion_without_rewriting_prior_claim() {
    let (all, mut run, import, assertion) = ready().await;
    let claim = consume(&mut run, &import, assertion).await.unwrap();
    let other = admit_changed_assertion(&all, &run, |a| a.initial_confidence = Some(0.91)).await;
    let before = inventory().await;
    assert!(consume(&mut run, &import, other).await.is_err());
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
    assert_eq!(
        claim_store(&all)
            .await
            .get_canonical_claim(claim.claim().claim_id())
            .await
            .unwrap()
            .unwrap(),
        *claim.claim()
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_retry_reopens_original_bytes_and_current_consent() {
    let (all, mut run, import, assertion) = ready().await;
    let claim = consume(&mut run, &import, assertion).await.unwrap();
    let before = inventory().await;
    let path = run.directory.0.join("ancillary-ar.json");
    let original = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"{\"changed\":true}").unwrap();
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
    std::fs::write(path, original).unwrap();
    assert_eq!(
        consume(&mut run, &import, assertion).await.unwrap().claim(),
        claim.claim()
    );
    let mut receiver = fixture::withdrawal_receiver(&all).await;
    receiver
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::super::super::setup::unhex(
                all["consent"]["append_signature_hex"].as_str().unwrap(),
            ),
        )
        .await
        .unwrap();
    let mut after_withdrawal = before;
    after_withdrawal[2] += 1; // Actual separately admitted consent-authority Event.
    assert_eq!(inventory().await, after_withdrawal);
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, after_withdrawal);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_post_claim_policy_denial_rolls_back_and_allows_clean_retry() {
    use std::sync::atomic::Ordering::SeqCst;
    let (_, mut run, import, assertion) = ready().await;
    let before = inventory().await;
    let reads = run.control.ancillary_checks.load(SeqCst);
    run.control.deny_after.store(reads + 2, SeqCst);
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert!(run.control.denied.load(SeqCst));
    assert_eq!(run.control.ancillary_checks.load(SeqCst), reads + 3);
    assert_eq!(inventory().await, before);
    run.control.deny_after.store(usize::MAX, SeqCst);
    assert!(consume(&mut run, &import, assertion).await.is_ok());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_edge_failure_rolls_back_real_claim_without_orphan_id() {
    let (_, mut run, import, assertion) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("CREATE FUNCTION public.human_edge_failure() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN RAISE EXCEPTION 'human edge failure after real Claim'; END; $$;
        CREATE TRIGGER human_edge_failure BEFORE INSERT ON engram.claim_edges FOR EACH ROW EXECUTE FUNCTION public.human_edge_failure();").await.unwrap();
    let before = inventory().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
    admin.batch_execute("DROP TRIGGER human_edge_failure ON engram.claim_edges; DROP FUNCTION public.human_edge_failure();").await.unwrap();
    assert!(consume(&mut run, &import, assertion).await.is_ok());
}

async fn missing_normalization(table: &str) {
    let (_, mut run, import, assertion) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    assert!(matches!(
        table,
        "homewalk_identity_evidence" | "event_evidence_segments"
    ));
    // Corrupt only this disposable fixture as admin, then restore every USER
    // trigger before the real least-privilege consumer runs. Production is immutable.
    admin
        .batch_execute(&format!(
            "BEGIN; ALTER TABLE engram.{table} DISABLE TRIGGER USER;
            DELETE FROM engram.{table}; ALTER TABLE engram.{table} ENABLE TRIGGER USER; COMMIT;"
        ))
        .await
        .unwrap();
    let before = inventory().await;
    let normalized = normalization_inventory().await;
    let identities = super::super::canonical_counts().await;
    let events = exact_event_inventory().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
    assert_eq!(normalization_inventory().await, normalized);
    assert_eq!(super::super::canonical_counts().await, identities);
    assert_eq!(exact_event_inventory().await, events);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_missing_evidence_index_is_not_repaired() {
    Box::pin(missing_normalization("homewalk_identity_evidence")).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_missing_event_segment_association_is_not_repaired() {
    Box::pin(missing_normalization("event_evidence_segments")).await;
}

async fn refused_endpoint(kind: Option<EntityType>, privacy: &str) {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    if let Some(kind) = kind {
        create_endpoint(&all, kind, privacy).await;
    }
    let assertion = admit_assertion(&all, &run).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let before = inventory().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_requires_actual_place() {
    refused_endpoint(None, "native-fixture-private").await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_rejects_object_in_place_slot() {
    refused_endpoint(Some(EntityType::ObjectInstance), "native-fixture-private").await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_rejects_other_place_privacy_scope() {
    refused_endpoint(Some(EntityType::Place), "other-private").await;
}
