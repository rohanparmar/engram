//! Disjoint signed selectors share one real MCAP root, never independence credit.

use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use prost::Message;
use serde_json::Value;
use std::sync::atomic::Ordering;

use super::{assert_claim, create_place, effect_counts, prepare_with, proposal_fixture, reconcile};

#[path = "multiselector/cold_owner.rs"]
mod cold_owner;

fn fixture() -> Value {
    let mut all = proposal_fixture();
    let overlay: Value = serde_json::from_str(include_str!(
        "../../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-multiselector.json"
    ))
    .unwrap();
    for (key, value) in overlay.as_object().unwrap() {
        all[key] = value.clone();
    }
    all
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_retains_two_disjoint_exact_selector_edges() {
    let all = fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let wire = reconcile(&mut run).await.unwrap();
    let receipt = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(
        run.request
            .import_request
            .as_ref()
            .unwrap()
            .source_evidence
            .len(),
        2
    );
    assert_claim(&all, &run.request, &receipt).await;
    assert!(run.control.extra_mapping_checks.load(Ordering::SeqCst) > 0);
    assert_eq!(effect_counts().await, [1, 2, 0, 0, 0]);
    assert_eq!(reconcile(&mut run).await.unwrap(), wire);
    assert_eq!(effect_counts().await, [1, 2, 0, 0, 0]);
}

async fn assert_no_effects() {
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
    let db = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = db
        .query_one(
            "SELECT
        (SELECT count(*) FROM engram.entities WHERE entity_type='OBJECT_INSTANCE'),
        (SELECT count(*) FROM engram.evidence_segments),
        (SELECT count(*) FROM engram.event_evidence_segments)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        [row.get::<_, i64>(0), row.get(1), row.get(2)],
        [0; 3],
        "no identity or Segment orphans"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_multiselector_exact_extra_read_budget_succeeds() {
    let mut all = fixture();
    all["mapping_max_input_bytes"] = all["exact_max_input_bytes"].clone();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_claim(&all, &run.request, &receipt).await;
    assert!(run.control.extra_mapping_checks.load(Ordering::SeqCst) > 0);
    assert_eq!(effect_counts().await, [1, 2, 0, 0, 0]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_multiselector_one_byte_below_extra_read_budget_denies_before_mapping_io() {
    let mut all = fixture();
    all["mapping_max_input_bytes"] = (all["exact_max_input_bytes"].as_u64().unwrap() - 1).into();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 0);
    assert_eq!(run.control.extra_mapping_checks.load(Ordering::SeqCst), 0);
    assert_no_effects().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_multiselector_denied_extra_mapping_source_rolls_back_parent_segment() {
    let all = fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    run.control.deny_extra_mapping.store(true, Ordering::SeqCst);
    assert!(reconcile(&mut run).await.is_err());
    assert!(run.control.extra_mapping_checks.load(Ordering::SeqCst) > 0);
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 2);
    assert_no_effects().await;
    run.control
        .deny_extra_mapping
        .store(false, Ordering::SeqCst);
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_claim(&all, &run.request, &receipt).await;
    assert_eq!(effect_counts().await, [1, 2, 0, 0, 0]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_multiselector_missing_extra_original_has_no_canonical_effects() {
    let all = fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let path = run.directory.0.join("document-11.bin");
    let withheld = run.directory.0.join("document-11.withheld");
    std::fs::rename(&path, &withheld).unwrap();
    let pending =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_eq!(pending.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(pending.claim_ids.is_empty());
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 0);
    assert_no_effects().await;
    std::fs::rename(withheld, path).unwrap();
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_claim(&all, &run.request, &receipt).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_multiselector_tampered_extra_original_has_no_canonical_effects() {
    let all = fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let path = run.directory.0.join("document-11.bin");
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    changed[100] ^= 1;
    std::fs::write(&path, changed).unwrap();
    let wire = reconcile(&mut run).await.unwrap();
    let quarantined = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(quarantined.phase, HomewalkImportPhase::Quarantined as i32);
    assert!(quarantined.claim_ids.is_empty());
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 0);
    assert_no_effects().await;
    std::fs::write(path, original).unwrap();
    assert_eq!(
        reconcile(&mut run).await.unwrap(),
        wire,
        "terminal quarantine cannot be repaired in place"
    );
    assert_no_effects().await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_multiselector_post_effect_denial_rolls_back_claim_identity_and_segments() {
    let all = fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    run.control.deny_after.store(2, Ordering::SeqCst);
    assert!(reconcile(&mut run).await.is_err());
    assert!(run.control.denied.load(Ordering::SeqCst));
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 3);
    assert!(run.control.extra_mapping_checks.load(Ordering::SeqCst) > 0);
    assert_no_effects().await;
    run.control.deny_after.store(usize::MAX, Ordering::SeqCst);
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_claim(&all, &run.request, &receipt).await;
    assert_eq!(effect_counts().await, [1, 2, 0, 0, 0]);
}
