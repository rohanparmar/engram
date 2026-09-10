//! Canonical append fingerprint, unique source Claim and complete lineage retry.

use super::currentness::ready;
use super::multiselector::exact_state;
use super::*;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_retry_refuses_changed_canonical_append_content() {
    let (_, mut run, import, assertion) = ready().await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    let id = Uuid::from_bytes(*human.claim().claim_id().as_bytes());
    let mut admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("ALTER TABLE engram.claims DISABLE TRIGGER USER")
        .await
        .unwrap();
    assert_eq!(
        tx.execute(
            "UPDATE engram.claims SET initial_confidence=0.75 WHERE claim_id=$1",
            &[&id]
        )
        .await
        .unwrap(),
        1
    );
    tx.batch_execute("ALTER TABLE engram.claims ENABLE TRIGGER USER")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let before = exact_state().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(exact_state().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_retry_refuses_missing_derived_from_without_repair() {
    let (_, mut run, import, assertion) = ready().await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    let id = Uuid::from_bytes(*human.claim().claim_id().as_bytes());
    let mut admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("ALTER TABLE engram.claim_edges DISABLE TRIGGER USER")
        .await
        .unwrap();
    assert_eq!(
        tx.execute(
            "DELETE FROM engram.claim_edges WHERE from_claim_id=$1",
            &[&id]
        )
        .await
        .unwrap(),
        1
    );
    tx.batch_execute("ALTER TABLE engram.claim_edges ENABLE TRIGGER USER")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let before = exact_state().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(exact_state().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_retry_refuses_multiple_canonical_claims_for_one_assertion() {
    let (all, mut run, import, assertion) = ready().await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    let claim = human.claim();
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let id: Uuid = admin
        .query_one("SELECT uuidv7()", &[])
        .await
        .unwrap()
        .get(0);
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let mut other_owner = ClaimStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        ClaimStoreContext::new(
            fixture::id(&p["tenant_id"]),
            fixture::id(&p["site_id"]),
            fixture::id(&all["source_actors"]["human"]),
            "fixture",
        )
        .unwrap(),
    )
    .await
    .unwrap();
    // A separate trusted canonical owner can retain another append from the
    // same original Event. This operation must not choose either by latest-wins.
    let other = engram_core::claim::NewClaim::new(
        engram_core::entity::ClaimId::from_bytes(*id.as_bytes()).unwrap(),
        claim.proposition().clone(),
        claim.valid_time(),
        claim.provenance().clone(),
        claim.scope().clone(),
        claim.embodiment_constraints().clone(),
        claim.authority_receipt(),
        engram_core::entity::Probability::new(0.5).unwrap(),
        ClaimStatus::Proposed,
        claim.metadata().clone(),
    )
    .unwrap();
    other_owner.append_claim(&other).await.unwrap();
    let before = exact_state().await;
    assert_eq!(before["claims"].len(), 2);
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(exact_state().await, before);
}
