//! A read-only native owner cannot be upgraded by replacing its mapping reader.
use super::super::{
    mapping_owner, model_context, receiving_policy, KeyValidity, NativeIdentityMappingOwner,
};
use super::*;
use engram_hub::homewalk::admission::HomewalkAdmissionError;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL native current owner"]
async fn native_read_only_owner_refuses_import_and_human_claim_mutations() {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    // A real writer consumes these exact inputs successfully before the mode changes.
    consume(&mut run, &import, assertion).await.unwrap();
    let validity = || KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap();
    let read_only = NativeIdentityMappingOwner::from_trusted_local_read_only(
        &fixture::context(&all),
        fixture::id(&all["source_actors"]["bridge"]),
        validity(),
        model_context(&all),
        receiving_policy(),
    )
    .unwrap();
    run.owner = run.owner.with_reviewed_mappings(read_only);
    let before = snapshot().await;
    assert!(matches!(
        reconcile(&mut run).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    assert!(matches!(
        consume(&mut run, &import, assertion).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    assert_eq!(snapshot().await, before);
    // Public immutable builder replacement must not restore mutation authority.
    run.owner = run.owner.with_reviewed_mappings(mapping_owner(
        &all,
        validity(),
        model_context(&all),
        receiving_policy(),
    ));
    assert!(matches!(
        reconcile(&mut run).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    assert!(matches!(
        consume(&mut run, &import, assertion).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    assert_eq!(snapshot().await, before);
}

async fn snapshot() -> Vec<(String, Vec<String>)> {
    let client = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut result = Vec::new();
    for table in [
        "events",
        "event_admission_records",
        "claims",
        "claim_edges",
        "entities",
        "beliefs_current",
        "belief_history",
        "belief_projection_outbox",
        "homewalk_imports",
        "homewalk_import_keys",
        "homewalk_import_receipts",
        "homewalk_external_identities",
        "homewalk_identity_reviews",
        "evidence_segments",
        "homewalk_identity_evidence",
        "event_evidence_segments",
    ] {
        let rows = client.query(&format!("SELECT row_to_json(r)::text FROM engram.{table} r ORDER BY row_to_json(r)::text"), &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
        result.push((table.to_owned(), rows));
    }
    result
}
