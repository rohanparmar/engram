//! One HUMAN corrected SAME retains source history and selects another known object.

use super::*;
use engram_core::entity::{
    Entity, EntityId, EntityStatus, EntityType, MergePolicy, PrivacyScope, ProbabilityTolerance,
    ScopeValue, SiteId,
};
use engram_core::proto::HomewalkEntityMapping;
use engram_hub::entities::EntityRegistry;

async fn create_target(all: &Value, target: Uuid) {
    let context = fixture::context(all);
    let mut owner = EntityRegistry::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        EntityRegistryContext::new(
            context.tenant_id(),
            context.site_id(),
            context.operator_actor_id(),
            context.purpose(),
        )
        .unwrap(),
        MergePolicy::new(1.0, ProbabilityTolerance::new(0.0).unwrap()).unwrap(),
    )
    .await
    .unwrap();
    owner
        .create_entity(
            &Entity::new(
                EntityId::from_bytes(*target.as_bytes()).unwrap(),
                SiteId::from_bytes(*context.site_id().as_bytes()).unwrap(),
                EntityType::ObjectInstance,
                EntityStatus::Active,
                None,
                PrivacyScope::new(vec![ScopeValue::new("native-fixture-private").unwrap()])
                    .unwrap(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
}

pub(crate) async fn prepared_same() -> (PendingCorrection, Uuid) {
    let mut all = super::super::super::proposed_claims::with_proposal(
        super::super::super::second_view::two_anchor_fixture(),
    );
    let mut run = prepare_with(all.clone()).await;
    super::super::super::proposed_claims::create_place(&all).await;
    let first =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let original_target = Uuid::from_slice(&first.entity_mappings[0].observed_entity_id).unwrap();
    let alternative = super::super::super::id(0x1d0);
    create_target(&all, alternative).await;
    all["second_identity_alternative"] = serde_json::json!(alternative.to_string());
    let original = HomewalkImportReceipt::decode(
        super::super::super::second_view::second_view(
            &mut run,
            &all,
            original_target,
            HomewalkReviewDecision::ConfirmSame as i32,
        )
        .await
        .unwrap()
        .as_slice(),
    )
    .unwrap();
    (
        Box::pin(prepare_correction_review(
            all,
            run,
            original,
            HomewalkReviewDecision::ConfirmSame,
            Some(alternative),
        ))
        .await,
        alternative,
    )
}

pub(super) async fn admitted_same() -> (PendingCorrection, Uuid) {
    let (mut pending, target) = Box::pin(prepared_same()).await;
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
    (pending, target)
}

pub(super) async fn consume_same(
    pending: &mut PendingCorrection,
) -> Result<HomewalkEntityMapping, HomewalkAdmissionError> {
    pending
        .run
        .store
        .consume_native_identity_review(
            pending.run.grants[2].secret(),
            Uuid::from_slice(&pending.original.import_id).unwrap(),
            pending.correction_id,
            &fixture::profile(),
            &mut pending.run.owner,
        )
        .await
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/site-ledger/postgres.sh"]
#[allow(
    clippy::too_many_lines,
    reason = "keep corrected SAME, current read, retained probability/Claim history and exact retry in one acceptance journey"
)]
async fn native_identity_corrected_same_selects_other_known_object_without_rewriting_history() {
    let (mut pending, target) = Box::pin(admitted_same()).await;
    let import_id = Uuid::from_slice(&pending.original.import_id).unwrap();
    let original_wire = pending
        .run
        .store
        .get_verified_import(pending.run.grants[2].secret(), import_id)
        .await
        .unwrap()
        .unwrap();
    let claims_before = inventory()
        .await
        .into_iter()
        .filter(|(table, _)| table == "claims")
        .collect::<Vec<_>>();
    assert!(
        claims_before.len() > 1,
        "the fixture must contain an existing canonical Claim"
    );

    let corrected = pending
        .run
        .store
        .consume_native_identity_review(
            pending.run.grants[2].secret(),
            import_id,
            pending.correction_id,
            &fixture::profile(),
            &mut pending.run.owner,
        )
        .await
        .unwrap();
    assert_eq!(
        corrected.observed_entity_id,
        pending.original.entity_mappings[0].observed_entity_id
    );
    assert_eq!(
        corrected.resolution,
        HomewalkReviewDecision::ConfirmSame as i32
    );
    assert_eq!(
        corrected.review_event_ids,
        vec![pending.correction_id.as_bytes().to_vec()]
    );
    assert_eq!(
        corrected.supersedes_mapping_receipt_event_id,
        pending.original.entity_mappings[0].mapping_receipt_event_id
    );

    let checked = report(&mut pending.run, &pending.original).await.unwrap();
    assert_eq!(checked.identities()[0].state(), IdentityCheckState::Current);
    let current = checked.identities()[0].current().unwrap();
    assert_eq!(current.resolved_entity_id(), target);
    assert_ne!(
        current.resolved_entity_id(),
        pending.current.resolved_entity_id()
    );
    assert_eq!(
        current.observed_entity_id(),
        pending.current.observed_entity_id()
    );
    assert_eq!(current.review_event_id(), pending.correction_id);
    assert_eq!(
        current.mapping_event_id().as_bytes(),
        corrected.mapping_receipt_event_id.as_slice()
    );
    assert_eq!(
        current.hypothesis_id().as_bytes(),
        corrected.identity_hypothesis_id.as_slice()
    );
    let qualification = &checked.qualification().candidates()[0];
    assert!(qualification
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert!(qualification
        .reasons()
        .contains(&Reason::ModelQualificationUnavailable));
    assert_ne!(qualification.verdict(), Verdict::Support);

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
    let old = workflow
        .get_case(HypothesisId::from_bytes(*pending.current.hypothesis_id().as_bytes()).unwrap())
        .await
        .unwrap();
    let new = workflow
        .get_case(HypothesisId::from_bytes(*current.hypothesis_id().as_bytes()).unwrap())
        .await
        .unwrap();
    assert_eq!(
        old.split().unwrap().source_event_id.as_bytes(),
        pending.correction_id.as_bytes()
    );
    assert_eq!(
        old.split().unwrap().compensates_merge_id.as_bytes(),
        pending.current.merge_id().unwrap().as_bytes()
    );
    assert_eq!(
        new.merge().unwrap().target_entity_id.as_bytes(),
        target.as_bytes()
    );
    assert_eq!(new.resolution().unwrap().selected_probability, Some(0.3));
    assert_eq!(old.resolution().unwrap().selected_probability, Some(0.5));
    assert_eq!(
        new.hypothesis().candidates().collect::<Vec<_>>(),
        old.hypothesis().candidates().collect::<Vec<_>>()
    );
    assert_eq!(
        new.hypothesis().evidence_segment_ids().collect::<Vec<_>>(),
        old.hypothesis().evidence_segment_ids().collect::<Vec<_>>()
    );
    assert_eq!(
        inventory()
            .await
            .into_iter()
            .filter(|(table, _)| table == "claims")
            .collect::<Vec<_>>(),
        claims_before
    );
    let before_retry = inventory().await;
    assert_eq!(
        pending
            .run
            .store
            .consume_native_identity_review(
                pending.run.grants[2].secret(),
                import_id,
                pending.correction_id,
                &fixture::profile(),
                &mut pending.run.owner,
            )
            .await
            .unwrap(),
        corrected
    );
    assert_eq!(inventory().await, before_retry);
    assert_eq!(
        pending
            .run
            .store
            .get_verified_import(pending.run.grants[2].secret(), import_id,)
            .await
            .unwrap()
            .unwrap(),
        original_wire
    );
}
