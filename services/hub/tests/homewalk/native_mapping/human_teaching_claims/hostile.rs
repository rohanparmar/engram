//! Each adversarial newly signed source executes through the public consuming owner.

use super::*;

async fn refuse_changed_source(change: fn(&mut HomewalkHumanTeachingAssertion)) {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_changed_assertion(&all, &run, change).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let before = inventory().await;
    assert!(consume(&mut run, &import, assertion).await.is_err());
    assert_eq!(inventory().await, before);
}

macro_rules! source_refusal {
    ($name:ident, $change:expr) => {
        #[tokio::test]
        #[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
        async fn $name() {
            refuse_changed_source($change).await;
        }
    };
}

source_refusal!(human_rejects_other_session, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .source_session_id
    .push_str("-other"));
source_refusal!(human_rejects_other_package, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .source_package_sha256[0] ^=
    1);
source_refusal!(human_rejects_other_revision, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .imported_revision +=
    1);
source_refusal!(human_rejects_other_batch_event, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .candidate_batch_event_id =
    Uuid::now_v7().as_bytes().to_vec());
source_refusal!(human_rejects_other_batch_hash, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .candidate_batch_sha256[0] ^=
    1);
source_refusal!(human_rejects_other_candidate_id, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .external_candidate_id
    .push_str("-other"));
source_refusal!(human_rejects_other_candidate_hash, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .candidate
    .as_mut()
    .unwrap()
    .candidate_sha256[0] ^=
    1);
source_refusal!(human_rejects_rewritten_subject, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .subject_external_id =
    Uuid::now_v7().to_string());
source_refusal!(human_rejects_other_predicate, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .predicate =
    "owned_by".into());
source_refusal!(human_rejects_other_value, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .taught_value = Some(
    TaughtValue::CanonicalEntityId(Uuid::now_v7().as_bytes().to_vec())
));
source_refusal!(human_rejects_other_valid_time, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .world_valid_time
    .as_mut()
    .unwrap()
    .start
    .as_mut()
    .unwrap()
    .nanos += 1);
source_refusal!(human_rejects_other_event_selection, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .source_evidence[0]
    .event_id =
    Uuid::now_v7().as_bytes().to_vec());
source_refusal!(human_rejects_other_ordinal, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .source_evidence[0]
    .evidence_ref_ordinal =
    Some(1));
source_refusal!(human_rejects_scope_dimension, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .scope
    .as_mut()
    .unwrap()
    .household_id =
    Uuid::now_v7().as_bytes().to_vec());
source_refusal!(human_rejects_superseding_source, |a| a
    .teaching
    .as_mut()
    .unwrap()
    .supersedes_teaching_event_id =
    Uuid::now_v7().as_bytes().to_vec());
