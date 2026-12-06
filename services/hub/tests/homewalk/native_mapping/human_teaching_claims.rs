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

#[path = "human_teaching_claims/currentness.rs"]
mod currentness;
#[path = "human_teaching_claims/hostile.rs"]
mod hostile;
#[path = "human_teaching_claims/http.rs"]
mod http;
#[path = "human_teaching_claims/multiselector.rs"]
mod multiselector;
#[path = "human_teaching_claims/races.rs"]
mod races;
#[path = "human_teaching_claims/retry_state.rs"]
mod retry_state;
#[path = "human_teaching_claims/transactions.rs"]
mod transactions;

pub(crate) fn teaching_fixture() -> Value {
    let mut all = fixture_data();
    all["canonical_place_id"] = json!(Uuid::now_v7());
    all["extra_human_event_types"] = json!([human_teaching_schema_registrations()[0].event_type]);
    all
}

pub(crate) async fn create_place(all: &Value) {
    create_endpoint(all, EntityType::Place, "native-fixture-private").await;
}

async fn create_endpoint(all: &Value, kind: EntityType, privacy: &str) {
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
        kind,
        EntityStatus::Active,
        None,
        engram_core::entity::PrivacyScope::new(vec![
            engram_core::entity::ScopeValue::new(privacy).unwrap()
        ])
        .unwrap(),
    )
    .unwrap();
    registry.create_entity(&entity).await.unwrap();
}

pub(crate) async fn admit_assertion(all: &Value, run: &Run) -> Uuid {
    admit_changed_assertion(all, run, |_| {}).await
}

async fn admit_changed_assertion(
    all: &Value,
    run: &Run,
    change: fn(&mut HomewalkHumanTeachingAssertion),
) -> Uuid {
    try_admit_changed_assertion(all, run, change).await.unwrap()
}

async fn try_admit_changed_assertion(
    all: &Value,
    run: &Run,
    change: fn(&mut HomewalkHumanTeachingAssertion),
) -> Result<Uuid, engram_hub::homewalk::admission::HomewalkAdmissionError> {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    // Reopen the actual admitted batch so the same fixture also supports later
    // genuinely signed import revisions without fabricating first-view payloads.
    let reader = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let batch_id = Uuid::from_slice(&run.request.candidate_batch_event_id).unwrap();
    let raw: Vec<u8> = reader
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&batch_id],
        )
        .await
        .unwrap()
        .get(0);
    let envelope = engram_core::proto::EventEnvelope::decode(raw.as_slice()).unwrap();
    let batch = HomewalkCandidateBatch::decode(envelope.payload.unwrap().value.as_slice()).unwrap();
    let candidate = &batch.candidates[0];
    let inner = run.request.import_request.as_ref().unwrap();
    let mut assertion = HomewalkHumanTeachingAssertion {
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
    change(&mut assertion);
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
            .await?
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    Ok(id)
}

pub(super) async fn consume(
    run: &mut Run,
    import: &HomewalkImportReceipt,
    assertion: Uuid,
) -> Result<
    engram_hub::claims::ClaimAppendReceipt,
    engram_hub::homewalk::admission::HomewalkAdmissionError,
> {
    run.store
        .append_native_human_teaching_claim(
            run.grants[2].secret(),
            Uuid::from_slice(&import.import_id).unwrap(),
            assertion,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
}

async fn claim_store(all: &Value) -> ClaimStore {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    ClaimStore::open_local_candidate(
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
    .unwrap()
}

async fn inventory() -> [i64; 7] {
    let client = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = client.query_one("SELECT (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.claim_edges),
        (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.homewalk_identity_reviews),
        (SELECT count(*) FROM engram.beliefs_current), (SELECT count(*) FROM engram.belief_history),
        (SELECT count(*) FROM engram.belief_projection_outbox)", &[]).await.unwrap();
    std::array::from_fn(|i| row.get(i))
}

async fn exact_event_inventory() -> Vec<String> {
    let client = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    client
        .query(
            "SELECT row_to_json(e)::text FROM engram.events e ORDER BY event_id",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn normalization_inventory() -> [i64; 3] {
    let client = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = client.query_one("SELECT (SELECT count(*) FROM engram.evidence_segments),
        (SELECT count(*) FROM engram.homewalk_identity_evidence), (SELECT count(*) FROM engram.event_evidence_segments)", &[])
        .await.unwrap();
    std::array::from_fn(|i| row.get(i))
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_claim_with_model_opt_in_preserves_model_and_mapping_on_exact_retry() {
    let mut all = teaching_fixture();
    let overlay: Value = serde_json::from_str(include_str!(
        "../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-claims.json"
    ))
    .unwrap();
    for (key, value) in overlay.as_object().unwrap() {
        all[key] = value.clone();
    }
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let original = reconcile(&mut run).await.unwrap();
    let import = HomewalkImportReceipt::decode(original.as_slice()).unwrap();
    assert_eq!(import.claim_ids.len(), 1);
    let mut store = claim_store(&all).await;
    let model_id = engram_core::entity::ClaimId::from_bytes(
        import.claim_ids[0].as_slice().try_into().unwrap(),
    )
    .unwrap();
    let model = store.get_canonical_claim(model_id).await.unwrap().unwrap();
    assert!(model.provenance().proposer().model().is_some());
    assert!(model.initial_confidence().get() > 0.0);
    let before = inventory().await;
    let identities = super::canonical_counts().await;
    let events = exact_event_inventory().await;
    let human = consume(&mut run, &import, assertion).await.unwrap();
    assert_ne!(human.claim().claim_id(), model_id);
    assert_eq!(
        human.claim().initial_confidence().get().to_bits(),
        0.0_f64.to_bits()
    );
    assert_eq!(
        human
            .claim()
            .provenance()
            .proposer()
            .proposer_type()
            .as_str(),
        "HUMAN"
    );
    let evidence = assert_derivations(&mut store, human.claim(), &run.request, &all).await;
    let mut expected = before;
    expected[0] += 1;
    expected[1] += i64::try_from(evidence).unwrap();
    assert_eq!(inventory().await, expected);
    assert_eq!(super::canonical_counts().await, identities);
    assert_eq!(exact_event_inventory().await, events);
    assert_eq!(
        store.get_canonical_claim(model_id).await.unwrap().unwrap(),
        model
    );
    let retry = consume(&mut run, &import, assertion).await.unwrap();
    assert_eq!(retry.claim(), human.claim());
    assert_eq!(inventory().await, expected);
    assert_eq!(exact_event_inventory().await, events);
    assert_eq!(
        run.store
            .get_verified_import(
                run.grants[2].secret(),
                Uuid::from_slice(&import.import_id).unwrap()
            )
            .await
            .unwrap()
            .unwrap(),
        original
    );
}

async fn assert_derivations(
    store: &mut ClaimStore,
    claim: &engram_core::claim::Claim,
    request: &engram_core::proto::HomewalkVerifiedImportRequest,
    all: &Value,
) -> usize {
    let (_, payloads) = inputs(all);
    let batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let selected = &batch.candidates[0].source_evidence;
    let page = store
        .list_canonical_v1_lineage(
            claim.claim_id(),
            None,
            engram_hub::claims::PageLimit::new(16).unwrap(),
        )
        .await
        .unwrap();
    assert!(page.next_cursor().is_none());
    assert_eq!(page.entries().len(), selected.len());
    for entry in page.entries() {
        let engram_hub::claims::CanonicalV1LineageEntry::Evidence(edge) = entry else {
            panic!("not DERIVED_FROM evidence")
        };
        assert_eq!(
            edge.kind(),
            engram_core::claim_edge::EvidenceRelationKind::DerivedFrom
        );
        assert_eq!(edge.provenance().claim_provenance(), claim.provenance());
        assert!(selected.iter().any(|source| source.event_id
            == edge.evidence_reference().event_id().as_bytes()
            && source.evidence_ref_ordinal == Some(edge.evidence_reference().reference_ordinal())));
    }
    selected.len()
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn human_negative_zero_is_preserved_by_canonical_postgres_and_retry() {
    let all = teaching_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion =
        admit_changed_assertion(&all, &run, |a| a.initial_confidence = Some(-0.0)).await;
    let import =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let claim = consume(&mut run, &import, assertion).await.unwrap();
    assert_eq!(
        claim.claim().initial_confidence().get().to_bits(),
        (-0.0_f64).to_bits()
    );
    let stored = claim_store(&all)
        .await
        .get_canonical_claim(claim.claim().claim_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored, *claim.claim());
    assert_eq!(
        consume(&mut run, &import, assertion).await.unwrap().claim(),
        &stored
    );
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
    assert_eq!(claim.status(), ClaimStatus::Proposed);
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
    assert_eq!(
        claim.proposition().value(),
        &ScalarValue::Entity(
            EntityId::from_bytes(*fixture::id(&all["canonical_place_id"]).as_bytes()).unwrap(),
        )
    );
}

#[path = "human_teaching_claims/read_only.rs"]
mod read_only;
