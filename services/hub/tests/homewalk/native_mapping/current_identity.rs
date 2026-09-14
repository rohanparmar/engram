//! Current canonical identities are report evidence, never qualification permission.
use super::*;
use engram_core::claim::ExactTimestamp;
use engram_hub::homewalk::admission::{
    HomewalkAdmissionError, IdentityCheckState, NativeReviewQualification,
};
use engram_validators::homewalk_demo::{Reason, Verdict};

pub(super) async fn ready() -> (Value, Run, HomewalkImportReceipt) {
    let all = fixture_data();
    let mut run = prepare_with(all.clone()).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    (all, run, import)
}

pub(super) async fn report(
    run: &mut Run,
    import: &HomewalkImportReceipt,
) -> Result<NativeReviewQualification, HomewalkAdmissionError> {
    run.store
        .qualify_native_reviews(
            run.grants[2].secret(),
            Uuid::from_slice(&import.import_id).unwrap(),
            &fixture::profile(),
            ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            &mut run.owner,
        )
        .await
}

pub(super) async fn inventory() -> Vec<(String, String)> {
    let admin = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut result = Vec::new();
    // Existing consent owner necessarily records transaction-bound read tickets.
    // Every canonical/application table and all lineage children remain unchanged.
    let tables = admin.query("SELECT tablename FROM pg_tables WHERE schemaname='engram' AND tablename <> 'homewalk_consent_read_requests' ORDER BY tablename", &[]).await.unwrap();
    for table in tables {
        let table: String = table.get(0);
        assert!(table
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        let rows = admin.query(&format!("SELECT encode(public.digest(row_to_json(t)::text,'sha256'),'hex') FROM engram.{table} t ORDER BY 1"), &[]).await.unwrap();
        result.push((table.clone(), format!("rows:{}", rows.len())));
        result.extend(rows.into_iter().map(|row| (table.clone(), row.get(0))));
    }
    result
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_new_identity_report_preserves_sources_and_writes_nothing() {
    let (all, mut run, import) = ready().await;
    let before = inventory().await;
    let checked = report(&mut run, &import).await.unwrap();
    assert_eq!(
        checked.version(),
        "engram.homewalk-current-identity-report/v1"
    );
    assert_eq!(checked.identities().len(), 1);
    let check = &checked.identities()[0];
    assert_eq!(check.state(), IdentityCheckState::Current);
    let current = check.current().unwrap();
    let expected = Uuid::from_slice(&import.entity_mappings[0].observed_entity_id).unwrap();
    assert_eq!(current.observed_entity_id(), expected);
    assert_eq!(current.resolved_entity_id(), expected);
    assert_eq!(current.merge_id(), None);
    assert_eq!(
        current.mapping_event_id().as_bytes(),
        import.entity_mappings[0]
            .mapping_receipt_event_id
            .as_slice()
    );
    assert_eq!(
        check.slot(),
        engram_core::proto::HomewalkIdentitySlot::Subject
    );
    assert_eq!(
        check.identity_kind(),
        engram_core::proto::HomewalkObservedIdentityKind::Object
    );
    assert_eq!(
        check.candidate().candidate_batch_event_id,
        run.request.candidate_batch_event_id
    );
    assert_eq!(
        current.assessment_event_id().as_bytes(),
        run.request.candidate_assessment_event_ids[0].as_slice()
    );
    assert_eq!(
        current.review_event_id().as_bytes(),
        run.request
            .import_request
            .as_ref()
            .unwrap()
            .review_receipt_event_ids[0]
            .as_slice()
    );
    assert_eq!(
        current.model_actor_id(),
        fixture::id(&all["source_actors"]["model"])
    );
    assert_eq!(
        current.human_actor_id(),
        fixture::id(&all["source_actors"]["human"])
    );
    let admin = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mapping_wire: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&current.mapping_event_id()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        current.mapping_wire_sha256().as_slice(),
        Sha256::digest(&mapping_wire).as_slice()
    );
    let case = super::assert_canonical_identity(&run.request, &import).await;
    assert_eq!(
        current.observation_segment_id().as_bytes(),
        case.hypothesis()
            .evidence_segment_ids()
            .next()
            .unwrap()
            .as_bytes()
    );
    let candidate = &checked.qualification().candidates()[0];
    assert_eq!(candidate.candidate_id(), check.candidate_id());
    assert!(candidate
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert!(candidate
        .reasons()
        .contains(&Reason::ModelQualificationUnavailable));
    assert_ne!(candidate.verdict(), Verdict::Support);
    assert_eq!(inventory().await, before);
    let retry = report(&mut run, &import).await.unwrap();
    assert_eq!(retry.identities()[0].current().unwrap(), current);
    assert_eq!(inventory().await, before);
}

pub(in super::super) async fn ready_same() -> (Value, Run, HomewalkImportReceipt) {
    let all = proposed_claims::with_proposal(second_view::two_anchor_fixture());
    ready_same_from(all).await
}

pub(super) async fn ready_same_from(all: Value) -> (Value, Run, HomewalkImportReceipt) {
    let mut run = prepare_with(all.clone()).await;
    proposed_claims::create_place(&all).await;
    let first =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_eq!(first.entity_mappings.len(), 1, "initial import: {first:?}");
    let target = Uuid::from_slice(&first.entity_mappings[0].observed_entity_id).unwrap();
    let second = HomewalkImportReceipt::decode(
        second_view::second_view(
            &mut run,
            &all,
            target,
            engram_core::proto::HomewalkReviewDecision::ConfirmSame as i32,
        )
        .await
        .unwrap()
        .as_slice(),
    )
    .unwrap();
    (all, run, second)
}

#[path = "current_identity/adversarial.rs"]
pub(in super::super) mod adversarial;

#[path = "current_identity/hostile.rs"]
mod hostile;
#[path = "current_identity/retained.rs"]
mod retained;

#[path = "current_identity/corruption.rs"]
mod corruption;

#[path = "current_identity/rechecks.rs"]
mod rechecks;

#[path = "current_identity/correction.rs"]
pub(crate) mod correction;
