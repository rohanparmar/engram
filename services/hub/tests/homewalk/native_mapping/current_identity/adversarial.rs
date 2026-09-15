//! Current identity is a read-only point-in-time fact, never source qualification.

use engram_core::proto::HomewalkImportPhase;
use engram_hub::homewalk::admission::IdentityCheckState;
use engram_validators::homewalk_demo::{Reason, Verdict};
use uuid::Uuid;

use super::*;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_same_preserves_distinct_observation_and_never_writes() {
    let (_all, mut run, receipt) = ready_same().await;
    let case = super::super::assert_canonical_identity(&run.request, &receipt).await;
    let merge = case.merge().expect("real canonical HUMAN merge fixture");
    let before = inventory().await;
    let first = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        inventory().await,
        before,
        "qualification must not repair or append state"
    );
    let check = &first.identities()[0];
    assert_eq!(check.state(), IdentityCheckState::Current);
    let current = check.current().expect("active SAME has current lineage");
    assert_eq!(
        current.observed_entity_id(),
        Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap()
    );
    assert_eq!(
        current.resolved_entity_id().as_bytes(),
        merge.target_entity_id.as_bytes()
    );
    assert_ne!(current.observed_entity_id(), current.resolved_entity_id());
    assert_eq!(
        current.merge_id().unwrap().as_bytes(),
        merge.merge_id.as_bytes()
    );
    assert_eq!(
        current.hypothesis_id().as_bytes(),
        case.hypothesis().hypothesis_id().as_bytes()
    );
    assert_eq!(
        current.resolution_id().as_bytes(),
        case.resolution().unwrap().resolution_id.as_bytes()
    );
    for candidate in first.qualification().candidates() {
        assert!(candidate
            .reasons()
            .contains(&Reason::NativeQualificationUnavailable));
        assert!(candidate
            .reasons()
            .contains(&Reason::ModelQualificationUnavailable));
        assert_eq!(candidate.verdict(), Verdict::Unknown);
    }
    let repeated = report(&mut run, &receipt).await.unwrap();
    let repeated_current = repeated.identities()[0].current().unwrap();
    assert_eq!(
        repeated_current.mapping_event_id(),
        current.mapping_event_id()
    );
    assert_eq!(
        repeated_current.observed_entity_id(),
        current.observed_entity_id()
    );
    assert_eq!(
        repeated_current.resolved_entity_id(),
        current.resolved_entity_id()
    );
    assert_eq!(inventory().await, before, "retry is equally read-only");
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
}

/// Build separate signed synthetic HUMAN compensation provenance through the
/// admitted source and catalog qualification owners. No canonical rows are seeded.
#[allow(
    clippy::too_many_lines,
    reason = "keep signed compensation lineage and its public admission/normalization sequence together"
)]
pub(in super::super::super) async fn prepare_compensation(
    all: &Value,
    run: &mut Run,
    case: &engram_hub::identity::IdentityCase,
) -> engram_core::entity::EventId {
    use engram_core::proto::{
        EventEnvelope, HomewalkCandidateAssessment, HomewalkCandidateBatch, HomewalkReviewReceipt,
        HomewalkSourceVerification,
    };
    use engram_hub::homewalk::admission::CapabilityKind;
    use sha2::{Digest, Sha256};
    let compensation = super::super::id(0xe60);
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let (mut request, original) = fixture::request_and_payloads(all);
    let parent = request.import_request.as_ref().unwrap().source_evidence[0]
        .event_id
        .clone();
    let parent_id = Uuid::from_slice(&parent).unwrap();
    let source: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&parent_id],
        )
        .await
        .unwrap()
        .get(0);
    let source = EventEnvelope::decode(source.as_slice()).unwrap();
    let resolution = Uuid::from_bytes(case.resolution().unwrap().resolution_event_id.into_bytes());
    let human: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&resolution],
        )
        .await
        .unwrap()
        .get(0);
    let human = EventEnvelope::decode(human.as_slice()).unwrap();
    let wire = fixture::signed(
        all,
        fixture::id(&all["source_actors"]["human"]),
        compensation.as_bytes(),
        engram_core::homewalk_admission::review_schema_registration(),
        human.payload.unwrap().value,
        vec![source.evidence_refs[0].clone()],
    );
    run.store
        .append_source(run.grants[3].secret(), CapabilityKind::Review, &wire)
        .await
        .unwrap();

    // This separate legacy batch reviews the exact source selection; its HUMAN
    // review is a different Event, preserving the source/reviewer separation.
    let old_batch = request.candidate_batch_event_id.clone();
    let old_assessment = request.candidate_assessment_event_ids[0].clone();
    let old_verification = request.source_verification_event_id.clone();
    let old_review = request
        .import_request
        .as_ref()
        .unwrap()
        .review_receipt_event_ids[0]
        .clone();
    let mut batch = HomewalkCandidateBatch::decode(original[&old_batch].as_slice()).unwrap();
    let mut assessment =
        HomewalkCandidateAssessment::decode(original[&old_assessment].as_slice()).unwrap();
    let mut verification =
        HomewalkSourceVerification::decode(original[&old_verification].as_slice()).unwrap();
    let mut review = HomewalkReviewReceipt::decode(original[&old_review].as_slice()).unwrap();
    request.candidate_batch_event_id = super::super::id(0xe61).as_bytes().to_vec();
    request.candidate_assessment_event_ids = vec![super::super::id(0xe62).as_bytes().to_vec()];
    request.source_verification_event_id = super::super::id(0xe63).as_bytes().to_vec();
    let inner = request.import_request.as_mut().unwrap();
    inner.review_receipt_event_ids = vec![super::super::id(0xe64).as_bytes().to_vec()];
    inner.source_evidence[0].event_id = compensation.as_bytes().to_vec();
    batch.candidates[0]
        .source_evidence
        .clone_from(&inner.source_evidence);
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let candidate_hash = Sha256::digest(batch.candidates[0].encode_to_vec()).to_vec();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    assessment
        .candidate_batch_event_id
        .clone_from(&request.candidate_batch_event_id);
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    review.reviewed_candidate_batch_sha256 = batch_hash;
    review.candidate_sha256 = candidate_hash;
    review.source_evidence.clone_from(&inner.source_evidence);
    verification.members[0].source = Some(inner.source_evidence[0].clone());
    inner.source_event_ids = verification
        .documents
        .iter()
        .map(|d| d.source.as_ref().unwrap().event_id.clone())
        .chain(
            verification
                .members
                .iter()
                .map(|m| m.source.as_ref().unwrap().event_id.clone()),
        )
        .chain([
            request.candidate_batch_event_id.clone(),
            request.source_verification_event_id.clone(),
        ])
        .chain(request.candidate_assessment_event_ids.iter().cloned())
        .collect();
    inner.source_event_ids.sort();
    inner.source_event_ids.dedup();
    let payloads = std::collections::BTreeMap::from([
        (
            request.candidate_batch_event_id.clone(),
            batch.encode_to_vec(),
        ),
        (
            request.candidate_assessment_event_ids[0].clone(),
            assessment.encode_to_vec(),
        ),
        (
            request.source_verification_event_id.clone(),
            verification.encode_to_vec(),
        ),
        (
            inner.review_receipt_event_ids[0].clone(),
            review.encode_to_vec(),
        ),
    ]);
    fixture::admit_payloads(all, &mut run.store, &run.grants, &request, &payloads).await;
    let qualified = run
        .store
        .qualify_reviews(
            run.grants[2].secret(),
            &request.encode_to_vec(),
            &fixture::profile(),
            ExactTimestamp::new(1_700_000_000, 101).unwrap(),
        )
        .await
        .unwrap();
    assert!(
        qualified
            .normalized_evidence()
            .unwrap()
            .get(&request.import_request.as_ref().unwrap().source_evidence[0])
            .is_some(),
        "real catalog owner must retain compensation evidence association"
    );
    engram_core::entity::EventId::from_bytes(*compensation.as_bytes()).unwrap()
}

pub(in super::super::super) async fn reverse_same(
    all: &serde_json::Value,
    case: &engram_hub::identity::IdentityCase,
    compensation: engram_core::entity::EventId,
) -> engram_hub::identity::IdentityReceipt {
    use engram_core::entity::SplitId;
    use engram_hub::entities::EntityRegistryContext;
    use engram_hub::identity::{IdentityReverseMergeCommand, IdentityWorkflow};
    let profile: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let context = EntityRegistryContext::new(
        fixture::id(&profile["tenant_id"]),
        fixture::id(&profile["site_id"]),
        fixture::id(&all["source_actors"]["human"]),
        "fixture",
    )
    .unwrap();
    let mut workflow = IdentityWorkflow::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        context,
    )
    .await
    .unwrap();
    // Fresh signed synthetic HUMAN provenance was normalized by the public
    // catalog qualifier; no real human authorization is inferred from fixtures.
    workflow
        .reverse_merge(IdentityReverseMergeCommand::new(
            SplitId::from_bytes(*super::super::id(0xe51).as_bytes()).unwrap(),
            case.merge().unwrap().merge_id,
            compensation,
        ))
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_canonical_reversal_removes_support_without_rewriting_history() {
    let (all, mut run, receipt) = ready_same().await;
    let case = super::super::assert_canonical_identity(&run.request, &receipt).await;
    let historical = report(&mut run, &receipt).await.unwrap();
    let original_lineage = historical.identities()[0].current().unwrap().clone();
    let compensation = prepare_compensation(&all, &mut run, &case).await;
    let reversed = reverse_same(&all, &case, compensation).await;
    assert!(
        reversed.case().split().is_some(),
        "real compensation was committed"
    );
    let before = inventory().await;
    let fresh = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        fresh.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert!(fresh.identities()[0].current().is_none());
    assert!(fresh.qualification().candidates()[0]
        .reasons()
        .contains(&Reason::IdentityOwnerUnavailable));
    assert_eq!(
        historical.identities()[0].current().unwrap(),
        &original_lineage
    );
    assert_eq!(
        inventory().await,
        before,
        "reading a reversal must not compensate twice"
    );
    let repeated = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        repeated.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_revoked_controller_cannot_reuse_previous_positive_report() {
    let (_all, mut run, receipt) = ready().await;
    let historical = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        historical.identities()[0].state(),
        IdentityCheckState::Current
    );
    run.store.revoke(run.grants[2].grant_id()).await.unwrap();
    let before = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(
        inventory().await,
        before,
        "denial cannot append or repair state"
    );
    assert_eq!(
        historical.identities()[0].state(),
        IdentityCheckState::Current,
        "the old report remains historical, never a reusable permit"
    );
}

pub(super) async fn blocked_backend(
    observer: &tokio_postgres::Client,
    blockers: &[i32],
    exclude: i32,
) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if let Some(row) = observer
                .query_opt(
                    "SELECT pid FROM pg_stat_activity WHERE pid <> $2
                 AND pg_blocking_pids(pid) && $1::integer[] ORDER BY pid LIMIT 1",
                    &[&blockers, &exclude],
                )
                .await
                .unwrap()
            {
                return row.get(0);
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("actual owner must reach the controlled projection-lock wait")
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_waiting_behind_canonical_reversal_cannot_return_stale_same() {
    let (all, mut run, receipt) = ready_same().await;
    let case = super::super::assert_canonical_identity(&run.request, &receipt).await;
    let historical = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        historical.identities()[0].state(),
        IdentityCheckState::Current
    );
    let compensation = prepare_compensation(&all, &mut run, &case).await;
    let mut blocker = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let observer = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let blocking_pid: i32 = blocker
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let transaction = blocker.transaction().await.unwrap();
    let merge = case.merge().unwrap();
    let target = Uuid::from_bytes(merge.target_entity_id.into_bytes());
    let source = Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap();
    let ids = vec![target, source];
    assert_eq!(transaction.query(
        "SELECT entity_id FROM engram.entities WHERE entity_id=ANY($1) ORDER BY entity_id FOR UPDATE",
        &[&ids],
    ).await.unwrap().len(), 2);
    let reversal = tokio::spawn(async move { reverse_same(&all, &case, compensation).await });
    let reversing_pid = blocked_backend(&observer, &[blocking_pid], blocking_pid).await;
    let pending_report = report(&mut run, &receipt);
    tokio::pin!(pending_report);
    let report_blockers = [blocking_pid, reversing_pid];
    tokio::select! {
        result = &mut pending_report => panic!("report escaped before canonical projection ordering: {result:?}"),
        _ = blocked_backend(&observer, &report_blockers, reversing_pid) => {}
    }
    transaction.commit().await.unwrap();
    let compensated = reversal.await.unwrap();
    assert!(compensated.case().split().is_some());
    let before_report_commit = inventory().await;
    let fresh = pending_report.await.unwrap();
    assert_eq!(inventory().await, before_report_commit);
    assert_eq!(
        fresh.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert!(fresh.identities()[0].current().is_none());
    assert_eq!(
        historical.identities()[0].state(),
        IdentityCheckState::Current
    );
}

pub(super) async fn hostile_entity_projection(entity: Uuid, hidden: bool) {
    // Negative storage controls only: never create an accepted qualification row.
    // Restore all user triggers before the real least-privilege Hub read.
    let mut admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("ALTER TABLE engram.entities DISABLE TRIGGER USER")
        .await
        .unwrap();
    let changed = if hidden {
        tx.execute(
            "UPDATE engram.entities SET purpose_scope=ARRAY['hidden'] WHERE entity_id=$1",
            &[&entity],
        )
        .await
        .unwrap()
    } else {
        tx.execute(
            "UPDATE engram.entities SET status='RETIRED' WHERE entity_id=$1",
            &[&entity],
        )
        .await
        .unwrap()
    };
    assert_eq!(changed, 1);
    tx.batch_execute("ALTER TABLE engram.entities ENABLE TRIGGER USER")
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_new_retired_projection_is_no_longer_current() {
    let (_, mut run, receipt) = ready().await;
    let current = report(&mut run, &receipt).await.unwrap();
    let observed = current.identities()[0]
        .current()
        .unwrap()
        .observed_entity_id();
    hostile_entity_projection(observed, false).await;
    let before = inventory().await;
    let fresh = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        fresh.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert!(fresh.identities()[0].current().is_none());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_same_retired_target_does_not_follow_stale_merge() {
    let (_, mut run, receipt) = ready_same().await;
    let current = report(&mut run, &receipt).await.unwrap();
    let target = current.identities()[0]
        .current()
        .unwrap()
        .resolved_entity_id();
    hostile_entity_projection(target, false).await;
    let before = inventory().await;
    let fresh = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        fresh.identities()[0].state(),
        IdentityCheckState::NoLongerCurrent
    );
    assert!(fresh.identities()[0].current().is_none());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_hidden_entity_is_access_failure_not_epistemic_unknown() {
    let (_, mut run, receipt) = ready().await;
    let current = report(&mut run, &receipt).await.unwrap();
    hostile_entity_projection(
        current.identities()[0]
            .current()
            .unwrap()
            .observed_entity_id(),
        true,
    )
    .await;
    let before = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_hidden_source_policy_denies_before_original_byte_read() {
    let (_, mut run, receipt) = ready().await;
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities()[0].state(),
        IdentityCheckState::Current
    );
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
    assert!(report(&mut run, &receipt).await.is_err());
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
async fn native_current_identity_changed_model_binding_cannot_borrow_previous_check() {
    let (_, mut run, receipt) = ready().await;
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities()[0].state(),
        IdentityCheckState::Current
    );
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("BEGIN; ALTER TABLE engram.homewalk_model_bindings DISABLE TRIGGER USER;
        UPDATE engram.homewalk_model_bindings SET manifest_wire_sha256=decode(repeat('00',32),'hex');
        ALTER TABLE engram.homewalk_model_bindings ENABLE TRIGGER USER; COMMIT;").await.unwrap();
    let before = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_real_consent_withdrawal_denies_even_with_historical_current() {
    let (all, mut run, receipt) = ready().await;
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities()[0].state(),
        IdentityCheckState::Current
    );
    let mut receiver = fixture::withdrawal_receiver(&all).await;
    let withdrawn = receiver
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::super::super::setup::unhex(
                all["consent"]["append_signature_hex"].as_str().unwrap(),
            ),
        )
        .await
        .unwrap();
    assert_eq!(withdrawn.revision(), 2);
    let before = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_original_ancillary_substitution_is_not_repaired() {
    let (_, mut run, receipt) = ready().await;
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities()[0].state(),
        IdentityCheckState::Current
    );
    let original = run.directory.0.join("ancillary-ar.json");
    std::fs::write(original, b"{\"substituted\":true}").unwrap();
    let before = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_read_holds_consent_until_point_in_time_report_commits() {
    let (all, mut run, receipt) = ready().await;
    let observed = Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap();
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    let mut blocker = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let lock_monitor =
        super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let blocking_pid: i32 = blocker
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let tx = blocker.transaction().await.unwrap();
    tx.query_one(
        "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE",
        &[&observed],
    )
    .await
    .unwrap();
    let checking = tokio::spawn(async move {
        let result = report(&mut run, &receipt).await;
        (run, receipt, result)
    });
    let checking_pid = blocked_backend(&lock_monitor, &[blocking_pid], blocking_pid).await;
    let mut withdrawing = tokio::spawn(async move {
        withdrawal
            .append(
                all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
                &super::super::super::setup::unhex(
                    all["consent"]["append_signature_hex"].as_str().unwrap(),
                ),
            )
            .await
            .unwrap()
    });
    let withdrawal_blockers = [checking_pid];
    tokio::select! {
        result = &mut withdrawing => panic!("withdrawal escaped checked-source serialization: {result:?}"),
        _ = blocked_backend(&lock_monitor, &withdrawal_blockers, checking_pid) => {}
    }
    tx.commit().await.unwrap();
    let (mut run, receipt, result) =
        tokio::time::timeout(std::time::Duration::from_secs(10), checking)
            .await
            .unwrap()
            .unwrap();
    let historical = result.unwrap();
    assert_eq!(
        historical.identities()[0].state(),
        IdentityCheckState::Current
    );
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(10), withdrawing)
            .await
            .unwrap()
            .unwrap()
            .revision(),
        2
    );
    let before = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, before);
}

#[path = "crossed.rs"]
mod crossed;
