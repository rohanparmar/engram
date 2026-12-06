//! Actual admission and transaction-owner failures leave no partial Claim effects.

use super::{
    create_endpoint, create_place, effect_counts, fixture, prepare_with, proposal_fixture,
    reconcile,
};
use engram_core::entity::EntityType;
use prost::Message;
use std::sync::atomic::Ordering;

#[test]
fn native_proposed_claim_policy_is_closed_scoped_and_resource_bounded() {
    use engram_hub::homewalk::identities::NativeProposedClaimPolicy;
    let all = proposal_fixture();
    let raw = all["proposal_profile_utf8"].as_str().unwrap();
    let scope = super::receiving_claim_scope(&all);
    let context = fixture::context(&all);
    assert!(
        NativeProposedClaimPolicy::from_trusted_local(&context, scope.clone(), raw.as_bytes())
            .is_ok()
    );
    for (field, value) in [
        ("status", "QUALIFIED"),
        ("source_role", "HUMAN"),
        ("predicate", "owned_by"),
        ("subject_type", "PERSON"),
        ("value_type", "OBJECT_INSTANCE"),
        ("evidence_relation", "SUPPORTS"),
        ("unknown", "true"),
        ("model_binding_event_id", "bad"),
        ("world_profile_sha256", "A"),
    ] {
        let mut changed: serde_json::Value = serde_json::from_str(raw).unwrap();
        changed[field] = value.into();
        assert!(
            NativeProposedClaimPolicy::from_trusted_local(
                &context,
                scope.clone(),
                &serde_json::to_vec(&changed).unwrap()
            )
            .is_err(),
            "{field}"
        );
    }
    let duplicate = raw.replacen('{', "{\"predicate\":\"normal_location\",", 1);
    assert!(NativeProposedClaimPolicy::from_trusted_local(
        &context,
        scope.clone(),
        duplicate.as_bytes()
    )
    .is_err());
    assert!(NativeProposedClaimPolicy::from_trusted_local(
        &context,
        scope.clone(),
        &vec![b' '; 8193]
    )
    .is_err());
    let mut changed = all.clone();
    let mut context_profile: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    context_profile["purpose"] = "other-purpose".into();
    changed["source_profile_utf8"] = serde_json::to_string(&context_profile).unwrap().into();
    assert!(NativeProposedClaimPolicy::from_trusted_local(
        &fixture::context(&changed),
        scope,
        raw.as_bytes()
    )
    .is_err());
}
#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_missing_canonical_place() {
    let mut run = prepare_with(proposal_fixture()).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_wrong_canonical_endpoint_type() {
    let all = proposal_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_endpoint(&all, EntityType::ObjectInstance, "native-fixture-private").await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_wrong_canonical_endpoint_privacy_scope() {
    let all = proposal_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_endpoint(&all, EntityType::Place, "other-private-scope").await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_original_unmapped_external_shelf() {
    let mut all = proposal_fixture();
    all.as_object_mut().unwrap().remove("canonical_place_id");
    let mut run = prepare_with(all).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_post_effect_denial_rolls_back_claim_edges_and_mapping() {
    let all = proposal_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    run.control.deny_after.store(2, Ordering::SeqCst);
    assert!(reconcile(&mut run).await.is_err());
    assert!(run.control.denied.load(Ordering::SeqCst));
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 3);
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
    run.control.deny_after.store(usize::MAX, Ordering::SeqCst);
    let receipt = engram_core::proto::HomewalkImportReceipt::decode(
        reconcile(&mut run).await.unwrap().as_slice(),
    )
    .unwrap();
    super::assert_claim(&all, &run.request, &receipt).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_retry_reopens_original_and_denies_withdrawal() {
    let all = proposal_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let original = reconcile(&mut run).await.unwrap();
    let counts = effect_counts().await;
    let path = run.directory.0.join("ancillary-ar.json");
    let raw = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"{\"changed\":true}").unwrap();
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, counts);
    std::fs::write(&path, raw).unwrap();
    assert_eq!(reconcile(&mut run).await.unwrap(), original);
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
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, counts);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_wrong_current_world_profile_pin() {
    let mut all = proposal_fixture();
    let mut profile: serde_json::Value =
        serde_json::from_str(all["proposal_profile_utf8"].as_str().unwrap()).unwrap();
    profile["world_profile_sha256"] = "00".repeat(32).into();
    all["proposal_profile_utf8"] = serde_json::to_string(&profile).unwrap().into();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_wrong_model_binding_pin() {
    let mut all = proposal_fixture();
    let mut profile: serde_json::Value =
        serde_json::from_str(all["proposal_profile_utf8"].as_str().unwrap()).unwrap();
    profile["model_binding_event_id"] = "01989abc-0000-7000-8000-0000000000ef".into();
    all["proposal_profile_utf8"] = serde_json::to_string(&profile).unwrap().into();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_denies_current_expired_effect_signer() {
    let all = proposal_fixture();
    let mut run = super::super::prepare_configured(
        all.clone(),
        engram_core::signature::KeyValidity::new(1_700_000_000, 0, 1_710_000_000, 0).unwrap(),
        super::super::receiving_policy(),
    )
    .await;
    create_place(&all).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_rejected_identity_retains_mapping_without_claim() {
    no_claim_for_identity_decision(engram_core::proto::HomewalkReviewDecision::Reject).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_unresolved_identity_retains_mapping_without_claim() {
    no_claim_for_identity_decision(engram_core::proto::HomewalkReviewDecision::Unresolved).await;
}

async fn no_claim_for_identity_decision(decision: engram_core::proto::HomewalkReviewDecision) {
    let mut all = proposal_fixture();
    all["review_decision"] = (decision as i32).into();
    let mut run = prepare_with(all.clone()).await;
    // No PLACE is needed because the rejected/unresolved identity does not
    // activate this bounded Claim lane. Existing mapping semantics still run.
    let receipt = engram_core::proto::HomewalkImportReceipt::decode(
        reconcile(&mut run).await.unwrap().as_slice(),
    )
    .unwrap();
    assert!(receipt.claim_ids.is_empty());
    assert_eq!(receipt.entity_mappings.len(), 1);
    super::super::assert_canonical_identity(&run.request, &receipt).await;
    assert_eq!(effect_counts().await, [0; 5]);
}

fn with_exact_budget(delta: u64) -> serde_json::Value {
    let budget: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-budget.json"
    ))
    .unwrap();
    let mut all = proposal_fixture();
    all["mapping_max_input_bytes"] =
        (budget["exact_max_input_bytes"].as_u64().unwrap() - delta).into();
    all
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_exact_aggregate_read_budget_succeeds() {
    let all = with_exact_budget(0);
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let receipt = engram_core::proto::HomewalkImportReceipt::decode(
        reconcile(&mut run).await.unwrap().as_slice(),
    )
    .unwrap();
    super::assert_claim(&all, &run.request, &receipt).await;
    assert_eq!(effect_counts().await, [1, 1, 0, 0, 0]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_one_byte_below_aggregate_read_budget_denies_before_mapping_io() {
    let all = with_exact_budget(1);
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 0);
    assert_eq!(effect_counts().await, [0; 5]);
    assert_eq!(super::super::canonical_counts().await, [0; 6]);
}
