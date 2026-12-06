//! Genuine disjoint selectors, read-only existing indexes and exact reread budgets.

use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering::SeqCst;

fn two_sources() -> Value {
    let mut all = teaching_fixture();
    for bytes in [
        include_str!(
            "../../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-claims.json"
        ),
        include_str!(
            "../../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-multiselector.json"
        ),
    ] {
        let overlay: Value = serde_json::from_str(bytes).unwrap();
        for (key, value) in overlay.as_object().unwrap() {
            all[key] = value.clone();
        }
    }
    all
}

async fn ready(all: &Value) -> (Run, HomewalkImportReceipt, Uuid) {
    let mut run = prepare_with(all.clone()).await;
    create_place(all).await;
    let assertion = admit_assertion(all, &run).await;
    let import =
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
    (run, import, assertion)
}

pub(super) async fn exact_state() -> BTreeMap<String, Vec<String>> {
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut state = BTreeMap::new();
    for table in [
        "claims",
        "claim_edges",
        "events",
        "event_admission_records",
        "event_projection_outbox",
        "homewalk_external_identities",
        "homewalk_identity_reviews",
        "identity_hypotheses",
        "identity_resolution_outcomes",
        "entities",
        "evidence_segments",
        "homewalk_identity_evidence",
        "event_evidence_segments",
        "beliefs_current",
        "belief_history",
        "belief_projection_outbox",
    ] {
        let mut rows = admin
            .query(
                &format!("SELECT row_to_json(row)::text FROM engram.{table} row"),
                &[],
            )
            .await
            .unwrap()
            .iter()
            .map(|row| row.get(0))
            .collect::<Vec<String>>();
        rows.sort();
        state.insert(table.into(), rows);
    }
    state
}

fn only_claim_edges_added(
    mut before: BTreeMap<String, Vec<String>>,
    after: &BTreeMap<String, Vec<String>>,
) {
    for (table, added) in [("claims", 1), ("claim_edges", 2)] {
        assert_eq!(after[table].len(), before[table].len() + added);
        assert!(before[table].iter().all(|row| after[table].contains(row)));
        before.insert(table.into(), after[table].clone());
    }
    assert_eq!(&before, after);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_multiselector_exact_budget_appends_two_edges_without_other_effects() {
    let mut all = two_sources();
    all["mapping_max_input_bytes"] = all["exact_max_input_bytes"].clone();
    let (mut run, import, assertion) = ready(&all).await;
    let before = exact_state().await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    assert_eq!(
        assert_derivations(
            &mut claim_store(&all).await,
            human.claim(),
            &run.request,
            &all
        )
        .await,
        2
    );
    let after = exact_state().await;
    only_claim_edges_added(before, &after);
    assert_eq!(
        consume(&mut run, &import, assertion).await.unwrap().claim(),
        human.claim()
    );
    assert_eq!(exact_state().await, after);
}

async fn missing_extra(index: bool) {
    let all = two_sources();
    let (mut run, import, assertion) = ready(&all).await;
    let extra =
        Uuid::from_slice(&run.request.import_request.as_ref().unwrap().source_evidence[1].event_id)
            .unwrap();
    let (table, column) = if index {
        ("homewalk_identity_evidence", "source_event_id")
    } else {
        ("event_evidence_segments", "event_id")
    };
    let mut admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute(&format!("ALTER TABLE engram.{table} DISABLE TRIGGER USER"))
        .await
        .unwrap();
    assert_eq!(
        tx.execute(
            &format!("DELETE FROM engram.{table} WHERE {column}=$1"),
            &[&extra]
        )
        .await
        .unwrap(),
        1
    );
    tx.batch_execute(&format!("ALTER TABLE engram.{table} ENABLE TRIGGER USER"))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let before = exact_state().await;
    assert_eq!(before["claims"].len(), 1, "actual MODEL Claim is retained");
    assert_eq!(
        before["evidence_segments"].len(),
        2,
        "both original normalized segments remain"
    );
    assert_eq!(
        before[table].len(),
        1,
        "only the extra selector index/association is missing"
    );
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(exact_state().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_missing_extra_normalization_index_is_not_repaired() {
    Box::pin(missing_extra(true)).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_missing_extra_event_association_is_not_repaired() {
    Box::pin(missing_extra(false)).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_multiselector_one_byte_below_budget_denies_before_ancillary_io() {
    let mut all = two_sources();
    all["disable_proposed_claim_owner"] = json!(true);
    all["mapping_max_input_bytes"] = json!(all["exact_max_input_bytes"].as_u64().unwrap() - 1);
    // Old non-MODEL mapping reopens/normalizes only its identity parent. HUMAN
    // consumption must charge the genuine second reread even without MODEL opt-in.
    let (mut run, import, assertion) = ready(&all).await;
    let before = exact_state().await;
    let reads = run.control.ancillary_checks.load(SeqCst);
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(run.control.ancillary_checks.load(SeqCst), reads);
    assert_eq!(exact_state().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_multiselector_denied_extra_source_has_no_side_effects() {
    let all = two_sources();
    let (mut run, import, assertion) = ready(&all).await;
    run.control.deny_extra_mapping.store(true, SeqCst);
    let before = exact_state().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(exact_state().await, before);
    run.control.deny_extra_mapping.store(false, SeqCst);
    assert!(consume(&mut run, &import, assertion).await.is_ok());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_multiselector_retry_reopens_exact_extra_original() {
    let all = two_sources();
    let (mut run, import, assertion) = ready(&all).await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    let before = exact_state().await;
    let path = run.directory.0.join("document-11.bin");
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    changed[100] ^= 1;
    std::fs::write(&path, changed).unwrap();
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(exact_state().await, before);
    std::fs::write(path, original).unwrap();
    assert_eq!(
        consume(&mut run, &import, assertion).await.unwrap().claim(),
        human.claim()
    );
    assert_eq!(exact_state().await, before);
}
