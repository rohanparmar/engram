//! Corrected SAME keeps canonical history, authorization and projection ordering.
use super::super::adversarial::{
    blocked_backend, hostile_entity_projection, prepare_compensation, reverse_same,
};
use super::same::{admitted_same, consume_same};
use super::*;
use engram_core::proto::HomewalkEntityMapping;

async fn corrected_same() -> (PendingCorrection, Uuid, HomewalkEntityMapping) {
    let (mut pending, target) = Box::pin(admitted_same()).await;
    let mapping = consume_same(&mut pending).await.unwrap();
    assert_eq!(
        report(&mut pending.run, &pending.original)
            .await
            .unwrap()
            .identities()[0]
            .current()
            .unwrap()
            .resolved_entity_id(),
        target,
    );
    (pending, target, mapping)
}

async fn denied_without_repair(pending: &mut PendingCorrection) {
    let before = inventory().await;
    assert!(matches!(
        report(&mut pending.run, &pending.original).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    assert!(matches!(
        consume_same(pending).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    assert_eq!(
        inventory().await,
        before,
        "neither read nor retry may repair history"
    );
}

async fn with_verified_catalog_reference(
    pending: &PendingCorrection,
    mut expected: Vec<(String, String)>,
) -> Vec<(String, String)> {
    // The independently committed catalog preflight may publish the already
    // admitted HUMAN Event's exact MCAP selector. It is not an identity effect.
    let admin = crate::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let context = fixture::context(&pending.all);
    let wire = engram_core::proto::EventEnvelope::decode(pending.signed_review.as_slice()).unwrap();
    assert_eq!(wire.evidence_refs.len(), 1);
    let reference = &wire.evidence_refs[0];
    let row = admin
        .query_one(
            "SELECT encode(public.digest(row_to_json(r)::text,'sha256'),'hex')
         FROM engram.event_mcap_evidence_references r
         WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3 AND reference_ordinal=0
           AND evidence_id=$4 AND selector_profile=$5 AND channel_or_topic=$6
           AND time_mode='ALL' AND time_start_ns IS NULL AND time_end_exclusive_ns IS NULL
           AND frame_start::text=$7 AND frame_end_exclusive::text=$8 AND purpose_scope=$9",
            &[
                &context.tenant_id(),
                &context.site_id(),
                &pending.correction_id,
                &Uuid::from_slice(&reference.evidence_id).unwrap(),
                &engram_evidence::MCAP_SELECTOR_PROFILE,
                &reference.channel_or_topic,
                &reference.frame_start.unwrap().to_string(),
                &reference.frame_end.unwrap().to_string(),
                &vec![context.purpose().to_owned()],
            ],
        )
        .await
        .expect("only the exact admitted HUMAN selector may be retained by catalog preflight");
    let table = "event_mcap_evidence_references";
    let (_, count) = expected
        .iter_mut()
        .find(|(name, value)| name == table && value.starts_with("rows:"))
        .unwrap();
    let prior: usize = count.strip_prefix("rows:").unwrap().parse().unwrap();
    *count = format!("rows:{}", prior + 1);
    expected.push((table.into(), row.get(0)));
    expected.sort();
    expected
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_retired_target_rolls_back_compensation() {
    let (mut pending, target) = Box::pin(admitted_same()).await;
    hostile_entity_projection(target, false).await;
    let before = inventory().await;
    assert!(matches!(
        consume_same(&mut pending).await,
        Err(HomewalkAdmissionError::AccessDenied)
    ));
    let expected = with_verified_catalog_reference(&pending, before).await;
    let mut after = inventory().await;
    after.sort();
    assert_eq!(after, expected, "only exact catalog preflight may persist; failed new merge rolls back every identity, Claim and normalization effect");
    let current = report(&mut pending.run, &pending.original).await.unwrap();
    assert_eq!(current.identities()[0].current(), Some(&pending.current));
    let mut after_read = inventory().await;
    after_read.sort();
    assert_eq!(after_read, expected);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_hidden_target_denies_read_and_retry() {
    let (mut pending, target, _) = Box::pin(corrected_same()).await;
    hostile_entity_projection(target, true).await;
    denied_without_repair(&mut pending).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_substituted_model_lineage_denies_read_and_retry() {
    let (mut pending, _, mapping) = Box::pin(corrected_same()).await;
    let admin = crate::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Negative storage fixture: a valid HUMAN actor cannot replace the original MODEL.
    admin
        .batch_execute("BEGIN; ALTER TABLE engram.identity_hypotheses DISABLE TRIGGER USER")
        .await
        .unwrap();
    assert_eq!(admin.execute(
        "UPDATE engram.identity_hypotheses SET proposed_by_actor_id=$1 WHERE hypothesis_id=$2",
        &[&pending.current.human_actor_id(), &Uuid::from_slice(&mapping.identity_hypothesis_id).unwrap()],
    ).await.unwrap(), 1);
    admin
        .batch_execute("ALTER TABLE engram.identity_hypotheses ENABLE TRIGGER USER; COMMIT")
        .await
        .unwrap();
    denied_without_repair(&mut pending).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_missing_human_evidence_denies_read_and_retry() {
    let (mut pending, _, _) = Box::pin(corrected_same()).await;
    let admin = crate::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Negative fixture only. Restore every immutability guard before public operations.
    admin
        .batch_execute("BEGIN; ALTER TABLE engram.event_evidence_segments DISABLE TRIGGER USER")
        .await
        .unwrap();
    assert_eq!(
        admin
            .execute(
                "DELETE FROM engram.event_evidence_segments WHERE event_id=$1",
                &[&pending.correction_id],
            )
            .await
            .unwrap(),
        1
    );
    admin
        .batch_execute("ALTER TABLE engram.event_evidence_segments ENABLE TRIGGER USER; COMMIT")
        .await
        .unwrap();
    denied_without_repair(&mut pending).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_canonical_reversal_keeps_retry_historical() {
    let (mut pending, _, mapping) = Box::pin(corrected_same()).await;
    let context = fixture::context(&pending.all);
    let mut workflow = IdentityWorkflow::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        EntityRegistryContext::new(
            context.tenant_id(),
            context.site_id(),
            context.operator_actor_id(),
            context.purpose(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let case = workflow
        .get_case(
            HypothesisId::from_bytes(
                mapping
                    .identity_hypothesis_id
                    .as_slice()
                    .try_into()
                    .unwrap(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let compensation = prepare_compensation(&pending.all, &mut pending.run, &case).await;
    assert!(reverse_same(&pending.all, &case, compensation)
        .await
        .case()
        .split()
        .is_some());
    let before = inventory().await;
    let checked = report(&mut pending.run, &pending.original).await.unwrap();
    assert_eq!(
        checked.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert!(checked.identities()[0].current().is_none());
    assert!(checked.qualification().candidates()[0]
        .reasons()
        .contains(&Reason::IdentityOwnerUnavailable));
    assert_eq!(
        consume_same(&mut pending).await.unwrap(),
        mapping,
        "retry returns immutable effects without restoring current identity"
    );
    assert_eq!(inventory().await, before);
}

async fn corrected_target_lock_order(already_corrected: bool) {
    let (mut pending, low) = Box::pin(admitted_same()).await;
    if already_corrected {
        consume_same(&mut pending).await.unwrap();
    }
    let high = pending.current.resolved_entity_id();
    let observed = pending.current.observed_entity_id();
    assert!(
        low < high && high < observed,
        "fixture must expose original-pair-before-correction lock ordering"
    );
    let before = inventory().await;
    let mut blocker = crate::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut high_owner = crate::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let observer = crate::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let low_pid: i32 = blocker
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let low_tx = blocker.transaction().await.unwrap();
    low_tx
        .query_one(
            "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE",
            &[&low],
        )
        .await
        .unwrap();
    {
        let operation = async {
            if already_corrected {
                let checked = report(&mut pending.run, &pending.original).await.unwrap();
                assert_eq!(
                    checked.identities()[0]
                        .current()
                        .unwrap()
                        .resolved_entity_id(),
                    low
                );
            } else {
                consume_same(&mut pending).await.unwrap();
            }
        };
        tokio::pin!(operation);
        let blockers = [low_pid];
        tokio::select! {
            () = &mut operation => panic!("owner bypassed corrected target projection lock"),
            _ = blocked_backend(&observer, &blockers, low_pid) => {}
        }
        let high_tx = high_owner.transaction().await.unwrap();
        for id in [high, observed] {
            high_tx
                .query_one(
                    "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE NOWAIT",
                    &[&id],
                )
                .await
                .expect("corrected low target must be locked before either original projection");
        }
        high_tx.commit().await.unwrap();
        low_tx.commit().await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(10), operation)
            .await
            .unwrap();
    }
    if already_corrected {
        assert_eq!(inventory().await, before);
    }
    assert_eq!(
        report(&mut pending.run, &pending.original)
            .await
            .unwrap()
            .identities()[0]
            .current()
            .unwrap()
            .resolved_entity_id(),
        low
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_read_locks_new_target_before_original_pair() {
    Box::pin(corrected_target_lock_order(true)).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
async fn native_identity_corrected_same_write_locks_new_target_before_original_pair() {
    Box::pin(corrected_target_lock_order(false)).await;
}
