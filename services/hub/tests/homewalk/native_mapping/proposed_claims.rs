//! Real MODEL proposals remain distinct from identity review and qualification.

use engram_core::claim::{Claim, ClaimStatus, ScalarValue};
use engram_core::entity::ClaimId;
use engram_core::entity::{Entity, EntityId, EntityStatus, EntityType, SiteId};
use engram_core::proto::HomewalkImportReceipt;
use engram_hub::claims::{CanonicalV1LineageEntry, ClaimStore, ClaimStoreContext, PageLimit};
use engram_hub::entities::{EntityRegistry, EntityRegistryContext};
use prost::Message;
use serde_json::Value;

use super::{fixture, fixture_data, prepare_with, reconcile};

#[path = "proposed_claims/multiselector.rs"]
mod multiselector;
#[path = "proposed_claims/negative.rs"]
mod negative;

fn proposal_fixture() -> Value {
    with_proposal(fixture_data())
}

pub(super) fn with_proposal(mut all: Value) -> Value {
    let overlay: Value = serde_json::from_str(include_str!(
        "../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-proposed-claims.json"
    ))
    .unwrap();
    for (key, value) in overlay.as_object().unwrap() {
        all[key] = value.clone();
    }
    all
}

pub(super) fn receiving_claim_policy(
    all: &Value,
) -> engram_hub::homewalk::identities::NativeProposedClaimPolicy {
    engram_hub::homewalk::identities::NativeProposedClaimPolicy::from_trusted_local(
        &fixture::context(all),
        receiving_claim_scope(all),
        all["proposal_profile_utf8"].as_str().unwrap().as_bytes(),
    )
    .unwrap()
}

fn receiving_claim_scope(all: &Value) -> engram_core::claim::ClaimScope {
    use engram_core::claim::{ClaimScope, PrivacyClass, ScopeDimensions, ScopeId};
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    ClaimScope::new(
        SiteId::from_bytes(*fixture::id(&p["site_id"]).as_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(*fixture::id(&p["tenant_id"]).as_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        engram_core::entity::ScopeValue::new("fixture").unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap()
}

pub(super) async fn create_place(all: &Value) {
    create_endpoint(all, EntityType::Place, "native-fixture-private").await;
}

async fn create_endpoint(all: &Value, kind: EntityType, privacy: &str) {
    let context: Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let registry_context = EntityRegistryContext::new(
        fixture::id(&context["tenant_id"]),
        fixture::id(&context["site_id"]),
        fixture::id(&context["operator_actor_id"]),
        "fixture",
    )
    .unwrap();
    let mut owner = EntityRegistry::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        registry_context,
        engram_core::entity::MergePolicy::new(
            1.0,
            engram_core::entity::ProbabilityTolerance::new(0.0).unwrap(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let place = Entity::new(
        EntityId::from_bytes(*fixture::id(&all["canonical_place_id"]).as_bytes()).unwrap(),
        SiteId::from_bytes(*fixture::id(&context["site_id"]).as_bytes()).unwrap(),
        kind,
        EntityStatus::Active,
        None,
        engram_core::entity::PrivacyScope::new(vec![
            engram_core::entity::ScopeValue::new(privacy).unwrap()
        ])
        .unwrap(),
    )
    .unwrap();
    owner.create_entity(&place).await.unwrap();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_creates_real_proposed_claim_for_explicit_canonical_place() {
    let all = proposal_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_eq!(
        receipt.claim_ids.len(),
        1,
        "actual MODEL proposal must have a canonical PROPOSED Claim"
    );
    assert!(receipt.projection_receipt_ids.is_empty());
    let claim = assert_claim(&all, &run.request, &receipt).await;
    let counts = effect_counts().await;
    let retry = reconcile(&mut run).await.unwrap();
    assert_eq!(
        HomewalkImportReceipt::decode(retry.as_slice()).unwrap(),
        receipt
    );
    assert_eq!(effect_counts().await, counts);
    assert_eq!(assert_claim(&all, &run.request, &receipt).await, claim);
}

fn claim_context(all: &Value) -> ClaimStoreContext {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    ClaimStoreContext::new(
        fixture::id(&p["tenant_id"]),
        fixture::id(&p["site_id"]),
        fixture::id(&p["operator_actor_id"]),
        "fixture",
    )
    .unwrap()
}

async fn effect_counts() -> [i64; 5] {
    let admin = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.claims),
        (SELECT count(*) FROM engram.claim_edges), (SELECT count(*) FROM engram.beliefs_current),
        (SELECT count(*) FROM engram.belief_history), (SELECT count(*) FROM engram.belief_projection_outbox)", &[]).await.unwrap();
    [row.get(0), row.get(1), row.get(2), row.get(3), row.get(4)]
}

async fn assert_claim(
    all: &Value,
    request: &engram_core::proto::HomewalkVerifiedImportRequest,
    receipt: &HomewalkImportReceipt,
) -> Claim {
    let mut store = ClaimStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        claim_context(all),
    )
    .await
    .unwrap();
    let id = ClaimId::from_bytes(receipt.claim_ids[0].as_slice().try_into().unwrap()).unwrap();
    let claim = store
        .get_canonical_claim(id)
        .await
        .unwrap()
        .expect("actual canonical Claim");
    let expected = all["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| {
            fixture::id(&v["assessment_id"]).as_bytes()
                == request.candidate_assessment_event_ids[0].as_slice()
        })
        .unwrap();
    assert_eq!(
        claim.claim_id().as_bytes(),
        fixture::id(&expected["claim_id"]).as_bytes(),
        "independent Python framed Claim ID"
    );
    assert_eq!(claim.status(), ClaimStatus::Proposed);
    assert_eq!(claim.proposition().predicate().as_str(), "normal_location");
    assert_eq!(
        claim.proposition().value(),
        &ScalarValue::Entity(
            EntityId::from_bytes(*fixture::id(&all["canonical_place_id"]).as_bytes()).unwrap()
        )
    );
    assert_eq!(
        claim.provenance().source_event_id().as_bytes(),
        request.candidate_assessment_event_ids[0].as_slice()
    );
    assert_eq!(
        claim.provenance().proposed_by_actor_id().as_bytes(),
        fixture::id(&all["source_actors"]["model"]).as_bytes()
    );
    assert_eq!(
        claim.provenance().proposer().proposer_type().as_str(),
        "MODEL"
    );
    let model = claim.provenance().proposer().model().unwrap();
    assert_eq!(
        model.model_id().as_bytes(),
        &super::super::setup::unhex("00000000000070008000000000000003")[..]
    );
    assert_eq!(model.model_version().as_str(), "v1");
    assert_eq!(model.content_hash().as_bytes(), &[1; 32]);
    assert_eq!(model.input_hash().as_bytes(), &[0x22; 32]);
    assert_eq!(model.prompt_hash().as_bytes(), &[3; 32]);
    assert_eq!(
        claim.valid_time().start(),
        engram_core::claim::ExactTimestamp::new(99, 122).unwrap()
    );
    assert!(claim.valid_time().end().is_none());
    assert_eq!(claim.scope(), &receiving_claim_scope(all));
    assert_eq!(
        claim.initial_confidence().get().to_bits(),
        0.683_219_f64.to_bits()
    );
    assert!(claim.authority_receipt().is_none());
    let lineage = store
        .list_canonical_v1_lineage(id, None, PageLimit::new(16).unwrap())
        .await
        .unwrap();
    assert!(lineage.next_cursor().is_none());
    let selected = &request.import_request.as_ref().unwrap().source_evidence;
    assert_eq!(lineage.entries().len(), selected.len());
    for entry in lineage.entries() {
        let CanonicalV1LineageEntry::Evidence(edge) = entry else {
            panic!("only exact evidence derivation, no support relation")
        };
        assert_eq!(
            edge.kind(),
            engram_core::claim_edge::EvidenceRelationKind::DerivedFrom
        );
        assert_eq!(
            edge.edge_id().as_bytes(),
            expected_edge_id(expected, edge.evidence_reference()).as_bytes(),
            "independent Python framed Edge ID"
        );
        let reference = edge.evidence_reference();
        assert!(selected
            .iter()
            .any(|source| source.event_id == reference.event_id().as_bytes()
                && source.evidence_ref_ordinal == Some(reference.reference_ordinal())));
    }
    claim
}

fn expected_edge_id(
    expected: &Value,
    source: engram_core::claim_edge::EventEvidenceReferenceKey,
) -> uuid::Uuid {
    if let Some(edges) = expected.get("edges") {
        let matching = edges
            .as_array()
            .unwrap()
            .iter()
            .find(|edge| {
                fixture::id(&edge["event_id"]).as_bytes() == source.event_id().as_bytes()
                    && edge["ordinal"].as_u64().unwrap() == u64::from(source.reference_ordinal())
            })
            .unwrap();
        fixture::id(&matching["edge_id"])
    } else {
        fixture::id(&expected["edge_id"])
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_is_refused_by_actual_generic_projection_owner() {
    use engram_projection_engine::{
        PostgresProjectionRepository, ProjectKeyRequest, ProjectionError, ProjectionRepository,
    };
    use engram_state::starter::{StarterProfile, StarterProjectionTarget};
    let all = proposal_fixture();
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let claim = assert_claim(&all, &run.request, &receipt).await;
    let before = effect_counts().await;
    let client = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let mut projection = PostgresProjectionRepository::new(client);
    let request = ProjectKeyRequest::new(
        claim_context(&all),
        StarterProjectionTarget::new(
            claim.proposition().subject(),
            claim.proposition().predicate().clone(),
            claim.scope().clone(),
            StarterProfile::NormalLocationV1,
            claim.valid_time().start(),
        ),
        vec![],
    )
    .unwrap();
    assert!(matches!(
        projection.project_key(request).await,
        Err(ProjectionError::SourceQualificationRequired)
    ));
    assert_eq!(effect_counts().await, before);
    assert_eq!(before[2..], [0; 3]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_proposed_claim_allows_actual_human_same_with_immutable_original_subject() {
    let all = with_proposal(super::second_view::two_anchor_fixture());
    let mut run = prepare_with(all.clone()).await;
    create_place(&all).await;
    let first_request = run.request.clone();
    let first =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let first_claim = assert_claim(&all, &run.request, &first).await;
    let target = uuid::Uuid::from_slice(&first.entity_mappings[0].observed_entity_id).unwrap();
    let second = HomewalkImportReceipt::decode(
        super::second_view::second_view(
            &mut run,
            &all,
            target,
            engram_core::proto::HomewalkReviewDecision::ConfirmSame as i32,
        )
        .await
        .expect("SAME must use the genuine affected Claim, not relax canonical merge semantics")
        .as_slice(),
    )
    .unwrap();
    let second_claim = assert_claim(&all, &run.request, &second).await;
    assert_ne!(second.claim_ids, first.claim_ids);
    assert_ne!(
        second.entity_mappings[0].observed_entity_id,
        first.entity_mappings[0].observed_entity_id
    );
    assert_eq!(
        second_claim.proposition().subject().as_bytes(),
        second.entity_mappings[0].observed_entity_id.as_slice()
    );
    let case = super::assert_canonical_identity(&run.request, &second).await;
    let merge = case.merge().expect("actual canonical human merge");
    assert_eq!(merge.affected_claim_ids, vec![second_claim.claim_id()]);
    assert_eq!(merge.target_entity_id.as_bytes(), target.as_bytes());
    let counts = effect_counts().await;
    let identities = super::canonical_counts().await;
    let second_request = run.request.clone();
    let second_retry = run
        .store
        .reconcile_native_import(
            run.grants[2].secret(),
            "native-second-view",
            &run.request.encode_to_vec(),
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .unwrap();
    assert_eq!(
        HomewalkImportReceipt::decode(second_retry.as_slice()).unwrap(),
        second
    );
    run.request = first_request;
    assert_eq!(
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap(),
        first
    );
    assert_eq!(assert_claim(&all, &run.request, &first).await, first_claim);
    run.request = second_request;
    assert_eq!(
        assert_claim(&all, &run.request, &second).await,
        second_claim
    );
    assert_eq!(effect_counts().await, counts);
    assert_eq!(super::canonical_counts().await, identities);
}
