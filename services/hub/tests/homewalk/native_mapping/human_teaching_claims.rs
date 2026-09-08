//! Separate HUMAN testimony consumes exact native input through the actual owner.

use engram_core::claim::{ClaimStatus, ScalarValue};
use engram_core::entity::{Entity, EntityId, EntityStatus, EntityType, SiteId};
use engram_core::homewalk_human_teaching::human_teaching_schema_registrations;
use engram_core::proto::{
    homewalk_predicate_teaching::TaughtValue, HomewalkCandidateBatch, HomewalkCandidateReference,
    HomewalkHumanTeachingAssertion, HomewalkImportPhase, HomewalkImportReceipt,
    HomewalkPredicateTeaching, Scope,
};
use engram_hub::claims::{ClaimStore, ClaimStoreContext};
use engram_hub::entities::{EntityRegistry, EntityRegistryContext};
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::HumanTeachingAdmissionStore;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{fixture, fixture_data, inputs, prepare_with, reconcile, Run};

fn teaching_fixture() -> Value {
    let mut all = fixture_data();
    all["canonical_place_id"] = json!(Uuid::now_v7());
    all["extra_human_event_types"] = json!([human_teaching_schema_registrations()[0].event_type]);
    all
}

async fn create_place(all: &Value) {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let mut registry = EntityRegistry::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        EntityRegistryContext::new(
            fixture::id(&p["tenant_id"]),
            fixture::id(&p["site_id"]),
            fixture::id(&p["operator_actor_id"]),
            "fixture",
        )
        .unwrap(),
        engram_core::entity::MergePolicy::new(
            1.0,
            engram_core::entity::ProbabilityTolerance::new(0.0).unwrap(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let entity = Entity::new(
        EntityId::from_bytes(*fixture::id(&all["canonical_place_id"]).as_bytes()).unwrap(),
        SiteId::from_bytes(*fixture::id(&p["site_id"]).as_bytes()).unwrap(),
        EntityType::Place,
        EntityStatus::Active,
        None,
        engram_core::entity::PrivacyScope::new(vec![engram_core::entity::ScopeValue::new(
            "native-fixture-private",
        )
        .unwrap()])
        .unwrap(),
    )
    .unwrap();
    registry.create_entity(&entity).await.unwrap();
}

async fn admit_assertion(all: &Value, run: &Run) -> Uuid {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let (_, payloads) = inputs(all);
    let batch =
        HomewalkCandidateBatch::decode(payloads[&run.request.candidate_batch_event_id].as_slice())
            .unwrap();
    let candidate = &batch.candidates[0];
    let inner = run.request.import_request.as_ref().unwrap();
    let assertion = HomewalkHumanTeachingAssertion {
        contract_version: engram_core::homewalk_human_teaching::VERSION.into(),
        initial_confidence: Some(0.0),
        teaching: Some(HomewalkPredicateTeaching {
            contract_version: "engram.homewalk-predicate-teaching/v1".into(),
            candidate: Some(HomewalkCandidateReference {
                source_session_id: inner.source_session_id.clone(),
                source_package_sha256: inner.source_package_sha256.clone(),
                imported_revision: inner.imported_revision,
                candidate_batch_event_id: run.request.candidate_batch_event_id.clone(),
                candidate_batch_sha256: inner.reviewed_candidate_batch_sha256.clone(),
                external_candidate_id: candidate.external_candidate_id.clone(),
                candidate_sha256: Sha256::digest(candidate.encode_to_vec()).to_vec(),
            }),
            scope: Some(Scope {
                tenant_id: fixture::id(&p["tenant_id"]).as_bytes().to_vec(),
                site_id: fixture::id(&p["site_id"]).as_bytes().to_vec(),
                purpose: "fixture".into(),
                privacy_class: engram_core::proto::PrivacyClass::SensitivePersonal as i32,
                ..Default::default()
            }),
            subject_external_id: candidate.subject_external_id.clone(),
            predicate: candidate.predicate.clone(),
            taught_value: Some(TaughtValue::CanonicalEntityId(
                fixture::id(&all["canonical_place_id"]).as_bytes().to_vec(),
            )),
            world_valid_time: candidate.world_valid_time,
            source_evidence: candidate.source_evidence.clone(),
            supersedes_teaching_event_id: vec![],
        }),
    };
    let id = Uuid::now_v7();
    let wire = fixture::signed(
        all,
        fixture::id(&all["source_actors"]["human"]),
        id.as_bytes(),
        human_teaching_schema_registrations()[0],
        assertion.encode_to_vec(),
        vec![],
    );
    let mut receiver = HumanTeachingAdmissionStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        fixture::context(all),
        fixture::source_policy(all),
    )
    .await
    .unwrap();
    assert!(matches!(
        receiver
            .append_human_teaching_assertion(run.grants[3].secret(), &wire,)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    id
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn exact_human_zero_prior_creates_independent_proposed_claim() {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion_id = admit_assertion(&all, &run).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_eq!(import.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(import.entity_mappings.len(), 1);
    assert!(import.claim_ids.is_empty() && import.projection_receipt_ids.is_empty());

    let appended = run
        .store
        .append_native_human_teaching_claim(
            run.grants[2].secret(),
            Uuid::from_slice(&import.import_id).unwrap(),
            assertion_id,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .expect("exact separately signed HUMAN source must append its own PROPOSED Claim");
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let mut claims = ClaimStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        ClaimStoreContext::new(
            fixture::id(&p["tenant_id"]),
            fixture::id(&p["site_id"]),
            fixture::id(&p["operator_actor_id"]),
            "fixture",
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let claim = claims
        .get_canonical_claim(appended.claim().claim_id())
        .await
        .unwrap()
        .unwrap();
    assert!(claim.status() == ClaimStatus::Proposed);
    assert_eq!(
        claim.initial_confidence().get().to_bits(),
        0.0_f64.to_bits()
    );
    assert_eq!(
        claim.provenance().source_event_id().as_bytes(),
        assertion_id.as_bytes()
    );
    assert_eq!(
        claim.provenance().proposer().proposer_type().as_str(),
        "HUMAN"
    );
    assert!(claim.provenance().proposer().model().is_none());
    assert_eq!(
        claim.provenance().proposed_by_actor_id().as_bytes(),
        fixture::id(&all["source_actors"]["human"]).as_bytes()
    );
    assert_eq!(claim.proposition().predicate().as_str(), "normal_location");
    assert!(
        claim.proposition().value()
            == &ScalarValue::Entity(
                EntityId::from_bytes(*fixture::id(&all["canonical_place_id"]).as_bytes()).unwrap(),
            )
    );
}
