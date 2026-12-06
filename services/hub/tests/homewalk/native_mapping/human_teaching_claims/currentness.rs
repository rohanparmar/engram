//! Existing-only composition and actual current policy/identity boundaries.

use super::*;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_with_new_model_opt_in_never_creates_first_model_claim() {
    let mut all = teaching_fixture();
    let overlay: Value = serde_json::from_str(include_str!(
        "../../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-claims.json"
    ))
    .unwrap();
    for (key, value) in overlay.as_object().unwrap() {
        all[key] = value.clone();
    }
    all["disable_proposed_claim_owner"] = json!(true);
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let original = reconcile(&mut run).await.unwrap();
    let import = HomewalkImportReceipt::decode(original.as_slice()).unwrap();
    assert!(import.claim_ids.is_empty());
    assert_eq!(inventory().await[0], 0);
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let binding = super::super::model_binding(&all, &run.request, &inputs(&all).1).await;
    let mapping = engram_hub::homewalk::identities::NativeIdentityMappingOwner::from_trusted_local(
        &fixture::context(&all),
        bridge,
        fixture::key(bridge),
        engram_core::signature::KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        binding,
        super::super::receiving_policy(),
    )
    .unwrap()
    .with_proposed_claims(super::super::proposed_claims::receiving_claim_policy(&all));
    run.owner = run.owner.with_reviewed_mappings(mapping);
    let before = inventory().await;
    let normalized = normalization_inventory().await;
    let identities = super::super::canonical_counts().await;
    let events = exact_event_inventory().await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    assert!(human.claim().provenance().proposer().model().is_none());
    let mut expected = before;
    expected[0] += 1;
    expected[1] += 1;
    assert_eq!(inventory().await, expected);
    assert_eq!(normalization_inventory().await, normalized);
    assert_eq!(super::super::canonical_counts().await, identities);
    assert_eq!(exact_event_inventory().await, events);
    assert_eq!(
        consume(&mut run, &import, assertion).await.unwrap().claim(),
        human.claim()
    );
    assert_eq!(inventory().await, expected);
    assert_eq!(
        run.store
            .get_verified_import(
                run.grants[2].secret(),
                Uuid::from_slice(&import.import_id).unwrap()
            )
            .await
            .unwrap()
            .unwrap(),
        original
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_denies_hidden_current_source_policy_before_native_lookup() {
    let (_, mut run, import, assertion) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin
        .batch_execute(
            "BEGIN; ALTER TABLE engram.site_event_local_policy DISABLE TRIGGER USER;
        UPDATE engram.site_event_local_policy SET purpose_scope=ARRAY['hidden'];
        ALTER TABLE engram.site_event_local_policy ENABLE TRIGGER USER; COMMIT;",
        )
        .await
        .unwrap();
    let before = inventory().await;
    let reads = run
        .control
        .ancillary_checks
        .load(std::sync::atomic::Ordering::SeqCst);
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(
        run.control
            .ancillary_checks
            .load(std::sync::atomic::Ordering::SeqCst),
        reads
    );
    assert_eq!(inventory().await, before);
    assert_eq!(before[0], 0);
}

pub(super) async fn ready() -> (Value, Run, HomewalkImportReceipt, Uuid) {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    (all, run, import, assertion)
}

async fn refuse_review(decision: i32) {
    let mut all = teaching_fixture();
    all["review_decision"] = json!(decision);
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_eq!(import.entity_mappings[0].resolution, decision);
    let before = inventory().await;
    let identities = super::super::canonical_counts().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
    assert_eq!(super::super::canonical_counts().await, identities);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_rejects_actual_reject_mapping() {
    refuse_review(3).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_rejects_actual_unresolved_mapping() {
    refuse_review(4).await;
}
