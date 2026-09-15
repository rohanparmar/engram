//! Later signed identity reviews consume retained imports without rewriting them.

use engram_core::entity::{HumanIdentityOutcome, HypothesisId};
use engram_core::homewalk_admission::review_schema_registration;
use engram_core::proto::{EvidenceReference, HomewalkReviewDecision, HomewalkReviewReceipt};
use engram_hub::entities::EntityRegistryContext;
use engram_hub::identity::IdentityWorkflow;

use super::*;

pub(crate) struct PendingCorrection {
    pub(crate) all: Value,
    pub(crate) run: Run,
    pub(crate) original: HomewalkImportReceipt,
    current: engram_hub::homewalk::admission::CurrentNativeIdentity,
    pub(crate) correction_id: Uuid,
    pub(crate) review: HomewalkReviewReceipt,
    pub(crate) signed_review: Vec<u8>,
}

async fn pending_correction() -> PendingCorrection {
    let mut pending = Box::pin(prepared_correction()).await;
    pending
        .run
        .store
        .append_source(
            pending.run.grants[3].secret(),
            CapabilityKind::Review,
            &pending.signed_review,
        )
        .await
        .unwrap();
    pending
}

pub(crate) async fn prepared_correction() -> PendingCorrection {
    let (all, run, original) = ready_same().await;
    Box::pin(prepare_correction_review(
        all,
        run,
        original,
        HomewalkReviewDecision::Unresolved,
        None,
    ))
    .await
}

async fn prepare_correction_review(
    all: Value,
    mut run: Run,
    original: HomewalkImportReceipt,
    decision: HomewalkReviewDecision,
    target: Option<Uuid>,
) -> PendingCorrection {
    let original_identity = report(&mut run, &original).await.unwrap();
    let current = original_identity.identities()[0].current().unwrap().clone();
    let (request, payloads) = super::super::second_view::second_inputs(
        &all,
        current.resolved_entity_id(),
        HomewalkReviewDecision::ConfirmSame as i32,
    );
    assert_eq!(request, run.request);
    let prior_review = &request
        .import_request
        .as_ref()
        .unwrap()
        .review_receipt_event_ids[0];
    let mut correction = HomewalkReviewReceipt::decode(payloads[prior_review].as_slice()).unwrap();
    correction.decision = decision as i32;
    correction.target_entity_id = target.map_or_else(Vec::new, |id| id.as_bytes().to_vec());
    correction.alternative_entity_ids = vec![current.resolved_entity_id().as_bytes().to_vec()];
    correction
        .supersedes_review_event_id
        .clone_from(prior_review);
    let correction_id = super::super::id(0x1c0);
    let (first_request, _) = fixture::request_and_payloads(&all);
    let source_evidence_id = first_request.import_request.unwrap().source_evidence[0]
        .event_id
        .clone();
    let signed = fixture::signed(
        &all,
        fixture::id(&all["source_actors"]["human"]),
        correction_id.as_bytes(),
        review_schema_registration(),
        correction.encode_to_vec(),
        vec![EvidenceReference {
            evidence_id: source_evidence_id,
            channel_or_topic: "/camera/front/raw".into(),
            frame_start: Some(1),
            frame_end: Some(2),
            ..Default::default()
        }],
    );
    PendingCorrection {
        all,
        run,
        original,
        current,
        correction_id,
        review: correction,
        signed_review: signed,
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
#[allow(
    clippy::too_many_lines,
    reason = "keep the public correction, canonical compensation history, immutable import and exact retry assertions together"
)]
async fn native_identity_correction_reverses_same_without_rewriting_import_or_evidence() {
    let PendingCorrection {
        all,
        mut run,
        original,
        current,
        correction_id,
        ..
    } = pending_correction().await;
    let import_id = Uuid::from_slice(&original.import_id).unwrap();
    let before = run
        .store
        .get_verified_import(run.grants[2].secret(), import_id)
        .await
        .unwrap()
        .unwrap();
    // The consuming seam is deliberately separate from immutable import replay.
    // No caller supplies canonical Entity, Hypothesis, Resolution or Split IDs.
    let corrected = run
        .store
        .consume_native_identity_review(
            run.grants[2].secret(),
            import_id,
            correction_id,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .unwrap();
    assert_eq!(
        corrected.observed_entity_id,
        original.entity_mappings[0].observed_entity_id
    );
    assert_eq!(
        corrected.resolution,
        HomewalkReviewDecision::Unresolved as i32
    );
    assert_eq!(
        corrected.review_event_ids,
        vec![correction_id.as_bytes().to_vec()]
    );
    assert_eq!(
        corrected.supersedes_mapping_receipt_event_id,
        original.entity_mappings[0].mapping_receipt_event_id
    );
    let context = fixture::context(&all);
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
    let old = workflow
        .get_case(HypothesisId::from_bytes(*current.hypothesis_id().as_bytes()).unwrap())
        .await
        .unwrap();
    let split = old
        .split()
        .expect("a canonical compensation must reverse the original merge");
    assert_eq!(
        split.compensates_merge_id.as_bytes(),
        current.merge_id().unwrap().as_bytes()
    );
    assert_eq!(split.source_event_id.as_bytes(), correction_id.as_bytes());
    assert_eq!(
        split.actor_id.as_bytes(),
        current.human_actor_id().as_bytes()
    );
    assert!(!split.evidence_segment_ids.is_empty());
    let new = workflow
        .get_case(
            HypothesisId::from_bytes(
                corrected
                    .identity_hypothesis_id
                    .as_slice()
                    .try_into()
                    .unwrap(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        new.resolution().unwrap().outcome,
        HumanIdentityOutcome::RemainUnresolved
    );
    assert_eq!(
        new.hypothesis().observed_entity_id(),
        old.hypothesis().observed_entity_id()
    );
    assert_eq!(
        new.hypothesis().evidence_segment_ids().collect::<Vec<_>>(),
        old.hypothesis().evidence_segment_ids().collect::<Vec<_>>()
    );
    assert_eq!(
        run.store
            .get_verified_import(run.grants[2].secret(), import_id)
            .await
            .unwrap()
            .unwrap(),
        before,
        "the original import command and receipt remain immutable"
    );
    assert_eq!(
        run.store
            .consume_native_identity_review(
                run.grants[2].secret(),
                import_id,
                correction_id,
                &fixture::profile(),
                &mut run.owner,
            )
            .await
            .unwrap(),
        corrected,
        "an exact retry returns the same canonical correction effects"
    );
    let checked = report(&mut run, &original).await.unwrap();
    assert_eq!(
        checked.identities()[0].state(),
        IdentityCheckState::Unresolved
    );
    assert!(checked.identities()[0].current().is_none());
}

#[path = "correction/http.rs"]
mod http;

#[path = "correction/evidence.rs"]
mod evidence;

#[path = "correction/same.rs"]
pub(crate) mod same;

#[path = "correction/same_adversarial.rs"]
mod same_adversarial;
