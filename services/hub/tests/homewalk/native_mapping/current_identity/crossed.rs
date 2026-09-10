//! Multi-candidate source fixture and canonical projection lock-order oracle.

use super::super::super as mapping;
use super::*;
use engram_core::proto::{
    homewalk_identity_probability, EventEnvelope, HomewalkCandidateAssessment,
    HomewalkCandidateBatch, HomewalkCandidateReference, HomewalkIdentityProbability,
    HomewalkObservedIdentityDeclaration, HomewalkReviewDecision, HomewalkReviewReceipt,
    HomewalkSourceSelection, HomewalkSourceVerification,
};
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::CapabilityKind;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

async fn create_target(all: &Value, target: Uuid) {
    use engram_core::entity::{
        Entity, EntityId, EntityStatus, EntityType, MergePolicy, PrivacyScope,
        ProbabilityTolerance, ScopeValue, SiteId,
    };
    use engram_hub::entities::{EntityRegistry, EntityRegistryContext};
    let profile: Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let context = EntityRegistryContext::new(
        fixture::id(&profile["tenant_id"]),
        fixture::id(&profile["site_id"]),
        fixture::id(&profile["operator_actor_id"]),
        "fixture",
    )
    .unwrap();
    let mut owner = EntityRegistry::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        context,
        MergePolicy::new(1.0, ProbabilityTolerance::new(0.0).unwrap()).unwrap(),
    )
    .await
    .unwrap();
    let entity = Entity::new(
        EntityId::from_bytes(*target.as_bytes()).unwrap(),
        SiteId::from_bytes(*fixture::id(&profile["site_id"]).as_bytes()).unwrap(),
        EntityType::ObjectInstance,
        EntityStatus::Active,
        None,
        PrivacyScope::new(vec![ScopeValue::new("native-fixture-private").unwrap()]).unwrap(),
    )
    .unwrap();
    owner.create_entity(&entity).await.unwrap();
}

#[allow(
    clippy::too_many_lines,
    reason = "keep the two candidates, cross-linked signed hashes and ordered public admissions auditable together"
)]
async fn ready_crossed() -> (Run, HomewalkImportReceipt, [Uuid; 2]) {
    let all = mapping::proposed_claims::with_proposal(mapping::second_view::two_anchor_fixture());
    // Prepare actual admitted material/model/consent owners but do not reconcile
    // the single-candidate bootstrap request, so neither anchor is yet mapped.
    let mut run = mapping::prepare_with(all.clone()).await;
    mapping::proposed_claims::create_place(&all).await;
    let low = mapping::id(0xcf0);
    let high = mapping::id(0xcf1);
    create_target(&all, low).await;
    create_target(&all, high).await;

    let (mut request, original) = mapping::inputs(&all);
    let first_source = request.import_request.as_ref().unwrap().source_evidence[0].clone();
    let second_source = HomewalkSourceSelection {
        event_id: mapping::id(0xcf2).as_bytes().to_vec(),
        evidence_ref_ordinal: Some(0),
    };
    let admin =
        super::super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let source_id = Uuid::from_slice(&first_source.event_id).unwrap();
    let raw: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&source_id],
        )
        .await
        .unwrap()
        .get(0);
    let source = EventEnvelope::decode(raw.as_slice()).unwrap();
    let mut reference = source.evidence_refs[0].clone();
    reference.frame_start = Some(1);
    reference.frame_end = Some(2);
    let wire = fixture::signed(
        &all,
        fixture::id(&all["source_actors"]["capture"]),
        &second_source.event_id,
        engram_core::event::evidence_object_schema_registration(),
        source.payload.unwrap().value,
        vec![reference],
    );
    assert!(matches!(
        run.store
            .append_source(run.grants[0].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));

    let mut batch =
        HomewalkCandidateBatch::decode(original[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let assessment = HomewalkCandidateAssessment::decode(
        original[&request.candidate_assessment_event_ids[0]].as_slice(),
    )
    .unwrap();
    let mut verification = HomewalkSourceVerification::decode(
        original[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    let review = HomewalkReviewReceipt::decode(
        original[&request
            .import_request
            .as_ref()
            .unwrap()
            .review_receipt_event_ids[0]]
            .as_slice(),
    )
    .unwrap();
    request.candidate_batch_event_id = mapping::id(0xcf3).as_bytes().to_vec();
    request.candidate_assessment_event_ids = vec![
        mapping::id(0xcf4).as_bytes().to_vec(),
        mapping::id(0xcf5).as_bytes().to_vec(),
    ];
    request.source_verification_event_id = mapping::id(0xcf6).as_bytes().to_vec();
    let inner = request.import_request.as_mut().unwrap();
    inner.review_receipt_event_ids = vec![
        mapping::id(0xcf7).as_bytes().to_vec(),
        mapping::id(0xcf8).as_bytes().to_vec(),
    ];
    inner.source_evidence = vec![first_source.clone(), second_source.clone()];
    inner
        .source_evidence
        .sort_by_key(|s| (s.event_id.clone(), s.evidence_ref_ordinal));
    let mut second_candidate = batch.candidates[0].clone();
    batch.candidates[0].external_candidate_id = "crossed-a-high".into();
    batch.candidates[0].source_evidence = vec![first_source];
    second_candidate.external_candidate_id = "crossed-b-low".into();
    second_candidate.subject_external_id = all["second_native_anchor_id"].as_str().unwrap().into();
    second_candidate.source_evidence = vec![second_source.clone()];
    batch.candidates.push(second_candidate);
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    let mut second_member = verification.members[0].clone();
    second_member.source = Some(second_source);
    verification.members.push(second_member);
    verification.members.sort_by_key(|m| {
        let s = m.source.as_ref().unwrap();
        (s.event_id.clone(), s.evidence_ref_ordinal)
    });
    let declarations = [mapping::id(0xcf9), mapping::id(0xcfa)];
    inner.source_event_ids = verification
        .documents
        .iter()
        .map(|d| d.source.as_ref().unwrap().event_id.clone())
        .chain(inner.source_evidence.iter().map(|s| s.event_id.clone()))
        .chain(request.candidate_assessment_event_ids.iter().cloned())
        .chain([
            request.candidate_batch_event_id.clone(),
            request.source_verification_event_id.clone(),
            mapping::id(0x90).as_bytes().to_vec(),
        ])
        .chain(declarations.iter().map(|id| id.as_bytes().to_vec()))
        .collect();
    inner.source_event_ids.sort();
    inner.source_event_ids.dedup();
    let mut payloads = BTreeMap::from([
        (
            request.candidate_batch_event_id.clone(),
            batch.encode_to_vec(),
        ),
        (
            request.source_verification_event_id.clone(),
            verification.encode_to_vec(),
        ),
    ]);
    for (index, target) in [high, low].into_iter().enumerate() {
        let candidate = &batch.candidates[index];
        let hash = Sha256::digest(candidate.encode_to_vec()).to_vec();
        let mut assessment = assessment.clone();
        assessment
            .external_candidate_id
            .clone_from(&candidate.external_candidate_id);
        assessment
            .candidate_batch_event_id
            .clone_from(&request.candidate_batch_event_id);
        assessment.candidate_batch_sha256.clone_from(&batch_hash);
        assessment.candidate_sha256.clone_from(&hash);
        assessment.identity_distribution = vec![
            HomewalkIdentityProbability {
                candidate: Some(homewalk_identity_probability::Candidate::NewEntity(true)),
                probability_ppm: Some(200_000),
            },
            HomewalkIdentityProbability {
                candidate: Some(homewalk_identity_probability::Candidate::KnownEntityId(
                    target.as_bytes().to_vec(),
                )),
                probability_ppm: Some(800_000),
            },
        ];
        let mut review = review.clone();
        review
            .external_candidate_id
            .clone_from(&candidate.external_candidate_id);
        review
            .reviewed_candidate_batch_sha256
            .clone_from(&batch_hash);
        review.candidate_sha256.clone_from(&hash);
        review
            .source_evidence
            .clone_from(&candidate.source_evidence);
        review.decision = HomewalkReviewDecision::ConfirmSame as i32;
        review.target_entity_id = target.as_bytes().to_vec();
        payloads.insert(
            request.candidate_assessment_event_ids[index].clone(),
            assessment.encode_to_vec(),
        );
        payloads.insert(
            inner.review_receipt_event_ids[index].clone(),
            review.encode_to_vec(),
        );
        let mut sources = vec![
            candidate.source_evidence[0].clone(),
            HomewalkSourceSelection {
                event_id: mapping::id(0x90).as_bytes().to_vec(),
                evidence_ref_ordinal: Some(0),
            },
        ];
        sources.sort_by_key(|s| (s.event_id.clone(), s.evidence_ref_ordinal));
        let declaration = HomewalkObservedIdentityDeclaration {
            contract_version: "engram.homewalk-observed-identity/v1".into(),
            candidate: Some(HomewalkCandidateReference {
                source_session_id: inner.source_session_id.clone(),
                source_package_sha256: inner.source_package_sha256.clone(),
                imported_revision: inner.imported_revision,
                candidate_batch_event_id: request.candidate_batch_event_id.clone(),
                candidate_batch_sha256: batch_hash.clone(),
                external_candidate_id: candidate.external_candidate_id.clone(),
                candidate_sha256: hash,
            }),
            slot: 1,
            identity_kind: 1,
            external_identity_id: candidate.subject_external_id.clone(),
            observed_sources: sources,
        };
        let wire = fixture::signed(
            &all,
            fixture::id(&all["source_actors"]["bridge"]),
            declarations[index].as_bytes(),
            engram_core::homewalk_review_inputs::review_input_schema_registrations()[0],
            declaration.encode_to_vec(),
            vec![],
        );
        assert!(matches!(
            run.store
                .append_reviewed_source(run.grants[2].secret(), CapabilityKind::Import, &wire)
                .await
                .unwrap()
                .disposition,
            EventAppendDisposition::Accepted(_)
        ));
    }
    fixture::admit_payloads(&all, &mut run.store, &run.grants, &request, &payloads).await;
    run.request = request;
    run.store
        .resolve_reviews(
            run.grants[2].secret(),
            &run.request.encode_to_vec(),
            &fixture::profile(),
        )
        .await
        .unwrap();
    let receipt =
        HomewalkImportReceipt::decode(mapping::reconcile(&mut run).await.unwrap().as_slice())
            .unwrap();
    assert_eq!(receipt.entity_mappings.len(), 2);
    (run, receipt, [low, high])
}

fn assert_crossed(report: &NativeReviewQualification, [low, high]: [Uuid; 2]) {
    assert_eq!(report.identities().len(), 2);
    for (index, (name, target)) in [("crossed-a-high", high), ("crossed-b-low", low)]
        .into_iter()
        .enumerate()
    {
        let check = &report.identities()[index];
        assert_eq!(check.candidate_id(), name);
        assert_eq!(check.state(), IdentityCheckState::Current);
        let current = check.current().unwrap();
        assert_eq!(current.resolved_entity_id(), target);
        assert!(
            current.observed_entity_id() > high,
            "fixture must cross candidate and global projection order"
        );
        assert!(current.merge_id().is_some());
        assert_eq!(
            report.qualification().candidates()[index].verdict(),
            Verdict::Unknown
        );
        assert!(report.qualification().candidates()[index]
            .reasons()
            .contains(&Reason::NativeQualificationUnavailable));
        assert!(report.qualification().candidates()[index]
            .reasons()
            .contains(&Reason::ModelQualificationUnavailable));
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_crossed_candidates_lock_all_projections_in_global_order() {
    let (mut run, receipt, targets @ [low, high]) = Box::pin(ready_crossed()).await;
    let initial = report(&mut run, &receipt).await.unwrap();
    assert_crossed(&initial, targets);
    let before = inventory().await;
    let mut low_owner =
        super::super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut high_observer =
        super::super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let observer =
        super::super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let low_pid: i32 = low_owner
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let low_tx = low_owner.transaction().await.unwrap();
    low_tx
        .query_one(
            "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE",
            &[&low],
        )
        .await
        .unwrap();
    let pending = report(&mut run, &receipt);
    tokio::pin!(pending);
    let blockers = [low_pid];
    tokio::select! {
        result = &mut pending => panic!("report bypassed blocked canonical projection: {result:?}"),
        _ = blocked_backend(&observer, &blockers, low_pid) => {}
    }
    // Scheduling locks only, no data mutation: a per-candidate implementation
    // would already own A/high while waiting for B/low, so NOWAIT would fail.
    let high_tx = high_observer.transaction().await.unwrap();
    high_tx
        .query_one(
            "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE NOWAIT",
            &[&high],
        )
        .await
        .expect("report must acquire low before high across all candidates");
    high_tx.commit().await.unwrap();
    low_tx.commit().await.unwrap();
    let checked = tokio::time::timeout(std::time::Duration::from_secs(10), pending)
        .await
        .unwrap()
        .unwrap();
    assert_crossed(&checked, targets);
    assert_eq!(
        inventory().await,
        before,
        "only operational consent read tickets may be added"
    );
}
