//! Real source, model, native-consent and canonical identity owner composition.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use engram_core::homewalk_review_inputs::review_input_schema_registrations;
use engram_core::model_binding::model_binding_schema_registration;
use engram_core::proto::{
    homewalk_identity_probability, EvidenceKind, EvidenceObject, EvidenceReference,
    HomewalkCandidateAssessment, HomewalkCandidateBatch, HomewalkCandidateReference,
    HomewalkIdentityProbability, HomewalkImportPhase, HomewalkImportReceipt, HomewalkModelBinding,
    HomewalkObservedIdentityDeclaration, HomewalkSourceSelection, HomewalkVerifiedImportRequest,
    ModelCapability, ModelManifest, PrivacyClass, RetentionClass,
};
use engram_core::signature::KeyValidity;
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, StableLocator};
use engram_hub::events::EventAppendDisposition;
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation, IndexMcap, LocalMcapSource,
    ReadCapability, SiteMcapCatalog,
};
use engram_hub::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionStore, IssuedCapability, NativeImportOwner,
};
use engram_hub::homewalk::identities::{
    NativeIdentityMappingOwner, NativeMappingPolicy, NativePrivacyPair,
};
use engram_hub::homewalk::model_bindings::{LocalModelBindingContext, LocalModelBindingStore};
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::fixture;

#[path = "native_mapping/proposed_claims.rs"]
mod proposed_claims;
#[path = "native_mapping/second_view.rs"]
pub(crate) mod second_view;

#[path = "native_mapping/human_teaching_claims.rs"]
pub(crate) mod human_teaching_claims;

fn id(number: u64) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{number:012x}")).unwrap()
}
pub(super) fn fixture_data() -> Value {
    serde_json::from_str(include_str!(
        "../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-mapping.json"
    ))
    .unwrap()
}
fn inputs(all: &Value) -> (HomewalkVerifiedImportRequest, BTreeMap<Vec<u8>, Vec<u8>>) {
    let (mut request, mut payloads) = fixture::request_and_payloads(all);
    let mut batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    batch.candidates[0].subject_external_id = all["native_anchor_id"].as_str().unwrap().into();
    if all.get("subject_only_traversable").and_then(Value::as_bool) == Some(true) {
        batch.candidates[0].predicate = "traversable".into();
        batch.candidates[0].source_frame = "synthetic-unqualified-frame".into();
        let validity = batch.candidates[0].world_valid_time.as_mut().unwrap();
        let mut end = validity.start.unwrap();
        end.seconds += 1;
        validity.end = Some(end);
        batch.candidates[0].proposed_value = Some(
            engram_core::proto::homewalk_world_candidate::ProposedValue::CanonicalValue(
                engram_core::proto::ScalarValue {
                    value: Some(engram_core::proto::scalar_value::Value::BooleanValue(true)),
                },
            ),
        );
    }
    if let Some(place) = all.get("canonical_place_id") {
        batch.candidates[0].proposed_value = Some(
            engram_core::proto::homewalk_world_candidate::ProposedValue::CanonicalValue(
                engram_core::proto::ScalarValue {
                    value: Some(engram_core::proto::scalar_value::Value::EntityId(
                        fixture::id(place).as_bytes().to_vec(),
                    )),
                },
            ),
        );
    }
    if let Some(raw) = all.get("proposal_profile_utf8") {
        batch.candidates[0]
            .quality_profile
            .as_mut()
            .unwrap()
            .artifact = Some(engram_core::proto::ArtifactVersion {
            name: "engram.native-proposed-normal-location".into(),
            version: "1".into(),
            content_hash: Sha256::digest(raw.as_str().unwrap().as_bytes()).to_vec(),
        });
    }
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let candidate_hash = Sha256::digest(batch.candidates[0].encode_to_vec()).to_vec();
    let inner = request.import_request.as_mut().unwrap();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    payloads.insert(
        request.candidate_batch_event_id.clone(),
        batch.encode_to_vec(),
    );
    let review_id = &inner.review_receipt_event_ids[0];
    let mut review =
        engram_core::proto::HomewalkReviewReceipt::decode(payloads[review_id].as_slice()).unwrap();
    review
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    review.candidate_sha256.clone_from(&candidate_hash);
    payloads.insert(review_id.clone(), review.encode_to_vec());
    let event = &request.candidate_assessment_event_ids[0];
    let mut assessment = HomewalkCandidateAssessment::decode(payloads[event].as_slice()).unwrap();
    assessment.candidate_batch_sha256 = batch_hash;
    assessment.candidate_sha256 = candidate_hash;
    // The old ingest-only binding identifier collides with this joined fixture's
    // signed consent history. Allocate a distinct, genuinely signed binding Event.
    assessment.model_binding_event_id = id(0x92).as_bytes().to_vec();
    assessment
        .proposer_version
        .clone_from(&batch.model_artifacts[0].artifact.as_ref().unwrap().version);
    assessment.identity_distribution = vec![HomewalkIdentityProbability {
        candidate: Some(homewalk_identity_probability::Candidate::NewEntity(true)),
        probability_ppm: Some(1_000_000),
    }];
    assessment.probability_tolerance_ppm = Some(0);
    if let Some(confidence) = all.get("proposed_confidence_ppm") {
        assessment.initial_confidence_ppm =
            Some(u32::try_from(confidence.as_u64().unwrap()).unwrap());
    }
    payloads.insert(event.clone(), assessment.encode_to_vec());
    (request, payloads)
}

#[derive(Clone)]
struct Policy {
    base: fixture::DocumentPolicy,
    context: EvidenceAccessContext,
    parents: Vec<EvidenceId>,
    control: Arc<Control>,
}

struct Control {
    ancillary_checks: AtomicUsize,
    deny_after: AtomicUsize,
    denied: AtomicBool,
    extra_mapping_checks: AtomicUsize,
    deny_extra_mapping: AtomicBool,
}
impl Default for Control {
    fn default() -> Self {
        Self {
            ancillary_checks: AtomicUsize::new(0),
            deny_after: AtomicUsize::new(usize::MAX),
            denied: AtomicBool::new(false),
            extra_mapping_checks: AtomicUsize::new(0),
            deny_extra_mapping: AtomicBool::new(false),
        }
    }
}
impl EvidenceAccessPolicy for Policy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        if self.parents.get(1) == Some(&evidence)
            && self.control.ancillary_checks.load(Ordering::SeqCst) >= 2
            && operation == EvidenceOperation::OpenEventReference
        {
            self.control
                .extra_mapping_checks
                .fetch_add(1, Ordering::SeqCst);
            if self.control.deny_extra_mapping.load(Ordering::SeqCst) {
                return false;
            }
        }
        self.base
            .authorize_catalog_lookup(context, operation, evidence)
            || (operation == EvidenceOperation::Index
                && self.parents.contains(&evidence)
                && self.base.authorize_catalog_lookup(
                    context,
                    EvidenceOperation::OpenEventReference,
                    evidence,
                ))
            || (context == &self.context
                && operation == EvidenceOperation::OpenEventReference
                && evidence.as_bytes() == id(0x90).as_bytes())
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: engram_evidence::PrivacyClass,
    ) -> bool {
        if evidence.as_bytes() == id(0x90).as_bytes()
            && self.control.ancillary_checks.fetch_add(1, Ordering::SeqCst)
                >= self.control.deny_after.load(Ordering::SeqCst)
        {
            self.control.denied.store(true, Ordering::SeqCst);
            return false;
        }
        self.authorize_catalog_lookup(context, operation, evidence)
            && privacy == engram_evidence::PrivacyClass::SensitivePersonal
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.base
            .authorize_source(context, operation, evidence, locator)
            || (operation == EvidenceOperation::Index
                && self.parents.contains(&evidence)
                && self.base.authorize_source(
                    context,
                    EvidenceOperation::OpenEventReference,
                    evidence,
                    locator,
                ))
            || (self.authorize_catalog_lookup(context, operation, evidence)
                && evidence.as_bytes() == id(0x90).as_bytes()
                && *locator
                    == StableLocator::Local(
                        LocalLocator::new("native-import-fixture", "ancillary-ar.json").unwrap(),
                    ))
    }
}

pub(super) struct Run {
    pub(super) store: HomewalkAdmissionStore<'static>,
    pub(super) owner: NativeImportOwner,
    pub(super) grants: Vec<IssuedCapability>,
    pub(super) request: HomewalkVerifiedImportRequest,
    control: Arc<Control>,
    pub(super) directory: fixture::Directory,
    pub(super) document_manifest: Vec<u8>,
}

pub(super) async fn model_binding(
    all: &Value,
    request: &HomewalkVerifiedImportRequest,
    payloads: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> LocalModelBindingContext {
    let model = fixture::id(&all["source_actors"]["model"]);
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let context = model_context(all);
    let assessment = HomewalkCandidateAssessment::decode(
        payloads[&request.candidate_assessment_event_ids[0]].as_slice(),
    )
    .unwrap();
    let batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let binding = HomewalkModelBinding {
        contract_version: "engram.homewalk-model-binding/v1".into(),
        proposing_actor_id: model.as_bytes().to_vec(),
        manifest: Some(ModelManifest {
            model_id: assessment.canonical_model_id.clone(),
            version: assessment.proposer_version.clone(),
            provider: "synthetic-test-only".into(),
            capabilities: vec![ModelCapability::ClaimProposal as i32],
            modalities: vec!["image".into()],
            serving_protocol: "recorded-fixture".into(),
            structured_output_supported: true,
            allowed_privacy_classes: vec![PrivacyClass::SensitivePersonal as i32],
            license: "NOASSERTION-fixture".into(),
            weight_location: "fixture:non-executable".into(),
            allowed_roles: vec!["proposer".into()],
            content_hash: batch.model_artifacts[0]
                .artifact
                .as_ref()
                .unwrap()
                .content_hash
                .clone(),
            ..Default::default()
        }),
    };
    let mut owner = LocalModelBindingStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        context.clone(),
        fixture::source_policy(all),
    )
    .await
    .unwrap();
    let signed = fixture::signed(
        all,
        bridge,
        &assessment.model_binding_event_id,
        model_binding_schema_registration(),
        binding.encode_to_vec(),
        vec![],
    );
    let registrations = [model_binding_schema_registration()];
    let admission = engram_core::event::SchemaAdmission::new(&registrations).unwrap();
    fixture::source_policy(all)
        .evaluate(admission.decode(&signed).unwrap())
        .expect("synthetic binding signature policy");
    assert!(
        !request
            .import_request
            .as_ref()
            .unwrap()
            .source_event_ids
            .contains(&assessment.model_binding_event_id),
        "binding Event must not collide with admitted source Events"
    );
    owner.register_exact(&signed).await.unwrap();
    owner
        .resolve(Uuid::from_slice(&request.candidate_assessment_event_ids[0]).unwrap())
        .await
        .unwrap();
    context
}

fn model_context(all: &Value) -> LocalModelBindingContext {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    LocalModelBindingContext::decode_profile(&serde_json::to_vec(&json!({
        "contract_version":"engram.local-model-registrar/v1", "admission_scope":"local-development-only",
        "tenant_id":p["tenant_id"], "site_id":p["site_id"], "registrar_actor_id":bridge,
        "registrar_actor_type":"SERVICE", "purpose":"fixture", "privacy_class":"PRIVACY_CLASS_SENSITIVE_PERSONAL"
    })).unwrap()).unwrap()
}

async fn ancillary(
    all: &Value,
    store: &mut HomewalkAdmissionStore<'_>,
    grants: &[IssuedCapability],
    request: &mut HomewalkVerifiedImportRequest,
    payloads: &BTreeMap<Vec<u8>, Vec<u8>>,
    directory: &fixture::Directory,
) {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let raw = fixture::bytes(&all["ancillary_ar_base64"]);
    std::fs::write(directory.0.join("ancillary-ar.json"), &raw).unwrap();
    let capture = fixture::id(&all["source_actors"]["capture"]);
    let object = EvidenceObject {
        evidence_id: id(0x90).as_bytes().to_vec(),
        site_id: fixture::id(&p["site_id"]).as_bytes().to_vec(),
        kind: EvidenceKind::Document as i32,
        uri: "fixture-native:ancillary-ar".into(),
        mime_type: "application/json".into(),
        byte_size: raw.len() as u64,
        sha256: Sha256::digest(&raw).to_vec(),
        source_actor_id: capture.as_bytes().to_vec(),
        created_at: Some(prost_types::Timestamp {
            seconds: 1_767_225_600,
            nanos: 0,
        }),
        privacy_class: PrivacyClass::SensitivePersonal as i32,
        retention_class: RetentionClass::AuditRequired as i32,
        ..Default::default()
    };
    let wire = fixture::signed(
        all,
        capture,
        id(0x90).as_bytes(),
        engram_core::event::evidence_object_schema_registration(),
        object.encode_to_vec(),
        vec![EvidenceReference {
            evidence_id: id(0x90).as_bytes().to_vec(),
            ..Default::default()
        }],
    );
    assert!(matches!(
        store
            .append_source(grants[0].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    let batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let candidate = &batch.candidates[0];
    let inner = request.import_request.as_mut().unwrap();
    let mut observed_sources = vec![
        inner.source_evidence[0].clone(),
        HomewalkSourceSelection {
            event_id: id(0x90).as_bytes().to_vec(),
            evidence_ref_ordinal: Some(0),
        },
    ];
    observed_sources.sort_by_key(|s| (s.event_id.clone(), s.evidence_ref_ordinal));
    let declaration = HomewalkObservedIdentityDeclaration {
        contract_version: "engram.homewalk-observed-identity/v1".into(),
        candidate: Some(HomewalkCandidateReference {
            source_session_id: inner.source_session_id.clone(),
            source_package_sha256: inner.source_package_sha256.clone(),
            imported_revision: inner.imported_revision,
            candidate_batch_event_id: request.candidate_batch_event_id.clone(),
            candidate_batch_sha256: inner.reviewed_candidate_batch_sha256.clone(),
            external_candidate_id: candidate.external_candidate_id.clone(),
            candidate_sha256: Sha256::digest(candidate.encode_to_vec()).to_vec(),
        }),
        slot: 1,
        identity_kind: 1,
        external_identity_id: candidate.subject_external_id.clone(),
        observed_sources,
    };
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let signed = fixture::signed(
        all,
        bridge,
        id(0x91).as_bytes(),
        review_input_schema_registrations()[0],
        declaration.encode_to_vec(),
        vec![],
    );
    assert!(matches!(
        store
            .append_reviewed_source(grants[2].secret(), CapabilityKind::Import, &signed)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    inner
        .source_event_ids
        .extend([id(0x90).as_bytes().to_vec(), id(0x91).as_bytes().to_vec()]);
    inner.source_event_ids.sort();
}

async fn prepare() -> Run {
    prepare_with(fixture_data()).await
}

pub(super) async fn prepare_with(all: Value) -> Run {
    prepare_configured(
        all,
        KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        receiving_policy(),
    )
    .await
}

async fn prepare_configured(
    all: Value,
    validity: KeyValidity,
    receiving: NativeMappingPolicy,
) -> Run {
    let inputs = inputs(&all);
    let payloads = inputs.1.clone();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        mut request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_explicit_inputs(
        &all,
        Some(EvidenceReference {
            channel_or_topic: "/camera/front/raw".into(),
            frame_start: all.get("selected_frame").map(|v| v.as_u64().unwrap()),
            frame_end: all.get("selected_frame").map(|v| v.as_u64().unwrap() + 1),
            ..Default::default()
        }),
        inputs,
    )
    .await;
    let model_context = model_binding(&all, &request, &payloads).await;
    ancillary(
        &all,
        &mut store,
        &grants,
        &mut request,
        &payloads,
        &directory,
    )
    .await;
    let (manifest, evidence_context) = mapping_manifest(&document_manifest);
    let evidence = request
        .import_request
        .as_ref()
        .unwrap()
        .source_evidence
        .iter()
        .map(|source| EvidenceId::new(Uuid::from_slice(&source.event_id).unwrap().into_bytes()))
        .collect::<Vec<_>>();
    let control = Arc::new(Control::default());
    let policy = Policy {
        base: document_policy,
        context: evidence_context.clone(),
        parents: evidence.clone(),
        control: control.clone(),
    };
    let catalog = indexed_catalog(
        &all,
        &directory,
        evidence_context,
        policy.clone(),
        &evidence,
    )
    .await;
    store = store.with_mcap_catalog(catalog).unwrap();
    store
        .resolve_reviews(
            grants[2].secret(),
            &request.encode_to_vec(),
            &fixture::profile(),
        )
        .await
        .unwrap();
    let mapping = mapping_owner(&all, validity, model_context, receiving);
    let owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &serde_json::to_vec(&manifest).unwrap(),
        &directory.0,
        policy,
        fixture::installation(&all),
        journal,
        mapping_limits(&all),
    )
    .unwrap()
    .with_reviewed_mappings(mapping);
    Run {
        store,
        owner,
        grants,
        request,
        control,
        document_manifest: serde_json::to_vec(&manifest).unwrap(),
        directory,
    }
}

fn mapping_owner(
    all: &Value,
    validity: KeyValidity,
    model_context: LocalModelBindingContext,
    receiving: NativeMappingPolicy,
) -> NativeIdentityMappingOwner {
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let mapping = NativeIdentityMappingOwner::from_trusted_local(
        &fixture::context(all),
        bridge,
        fixture::key(bridge),
        validity,
        model_context,
        receiving,
    )
    .unwrap();
    if all.get("proposal_profile_utf8").is_some()
        && all.get("disable_proposed_claim_owner") != Some(&Value::Bool(true))
    {
        mapping.with_proposed_claims(proposed_claims::receiving_claim_policy(all))
    } else {
        mapping
    }
}

fn receiving_policy() -> NativeMappingPolicy {
    NativeMappingPolicy::new(
        vec![NativePrivacyPair::new("RESTRICTED", PrivacyClass::SensitivePersonal).unwrap()],
        engram_core::entity::PrivacyScope::new(vec![engram_core::entity::ScopeValue::new(
            "native-fixture-private",
        )
        .unwrap()])
        .unwrap(),
        engram_core::entity::MergePolicy::new(
            1.0,
            engram_core::entity::ProbabilityTolerance::new(0.0).unwrap(),
        )
        .unwrap(),
    )
    .unwrap()
}

fn mapping_manifest(raw: &[u8]) -> (Value, EvidenceAccessContext) {
    let mut manifest: Value = serde_json::from_slice(raw).unwrap();
    manifest["entries"]
        .as_array_mut()
        .unwrap()
        .push(json!({"evidence_id":id(0x90),"relative_path":"ancillary-ar.json"}));
    let context = EvidenceAccessContext::new(
        *fixture::id(&manifest["tenant_id"]).as_bytes(),
        *fixture::id(&manifest["site_id"]).as_bytes(),
        *fixture::id(&manifest["actor_id"]).as_bytes(),
        "fixture",
    )
    .unwrap();
    (manifest, context)
}

fn mapping_limits(all: &Value) -> engram_core::homewalk_native_material::NativeMaterialLimits {
    let mut limits = fixture::limits();
    if let Some(maximum) = all.get("mapping_max_input_bytes") {
        limits.max_input_bytes = usize::try_from(maximum.as_u64().unwrap()).unwrap();
    }
    limits
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_confirm_new_writes_real_source_bound_identity_effect() {
    let mut run = prepare().await;
    let wire = run.request.encode_to_vec();
    let bytes = run
        .store
        .reconcile_native_import(
            run.grants[2].secret(),
            "native-subject-mapping",
            &wire,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .unwrap();
    let receipt = HomewalkImportReceipt::decode(bytes.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(
        receipt.entity_mappings.len(),
        1,
        "actual reviewed SUBJECT must have one canonical mapping"
    );
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    assert_eq!(receipt.entity_mappings[0].resolution, 1);
    assert_canonical_identity(&run.request, &receipt).await;
    assert_signed_effect(&receipt).await;
    let before_retry = canonical_counts().await;
    assert_eq!(
        run.store
            .reconcile_native_import(
                run.grants[2].secret(),
                "native-subject-mapping",
                &wire,
                &fixture::profile(),
                &mut run.owner
            )
            .await
            .unwrap(),
        bytes
    );
    assert_eq!(canonical_counts().await, before_retry);
}

pub(super) async fn assert_canonical_identity(
    request: &HomewalkVerifiedImportRequest,
    receipt: &HomewalkImportReceipt,
) -> engram_hub::identity::IdentityCase {
    use engram_core::entity::{ActorId, EntityId, EntityStatus, EntityType, HypothesisId};
    use engram_hub::entities::{EntityRegistry, EntityRegistryContext};
    use engram_hub::identity::IdentityWorkflow;
    let all = fixture_data();
    let profile: Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let context = EntityRegistryContext::new(
        fixture::id(&profile["tenant_id"]),
        fixture::id(&profile["site_id"]),
        fixture::id(&all["source_actors"]["human"]),
        "fixture",
    )
    .unwrap();
    let database = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
    let mut workflow = IdentityWorkflow::open_local_candidate(&database, context.clone())
        .await
        .unwrap();
    let mapping = &receipt.entity_mappings[0];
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
    assert_identity_state(&case, mapping.resolution);
    assert_eq!(
        case.hypothesis().proposed_by_actor_id(),
        ActorId::from_bytes(*fixture::id(&all["source_actors"]["model"]).as_bytes()).unwrap()
    );
    let inner = request.import_request.as_ref().unwrap();
    assert_eq!(case.hypothesis().observation_event_id().into_bytes().as_slice(),inner.source_evidence[0].event_id,
        "canonical hypothesis observation must retain actual native CAPTURE Event, not its MODEL assessment");
    assert_eq!(case.hypothesis().evidence_segment_ids().len(), 1);
    if mapping.resolution == 3 {
        assert!(case.resolution().is_none());
    } else {
        let resolution = case.resolution().unwrap();
        assert_eq!(
            resolution.actor_id.into_bytes(),
            *fixture::id(&all["source_actors"]["human"]).as_bytes()
        );
        assert_eq!(
            resolution.resolution_event_id.into_bytes().as_slice(),
            inner.review_receipt_event_ids[0]
        );
    }
    let mut registry = EntityRegistry::open_local_candidate(
        &database,
        context,
        engram_core::entity::MergePolicy::new(
            1.0,
            engram_core::entity::ProbabilityTolerance::new(0.0).unwrap(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let entity = registry
        .get_entity(
            EntityId::from_bytes(mapping.observed_entity_id.as_slice().try_into().unwrap())
                .unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(entity.entity_type(), EntityType::ObjectInstance);
    assert_eq!(
        entity.status(),
        if mapping.resolution == 1 {
            EntityStatus::Active
        } else if mapping.resolution == 2 {
            EntityStatus::Merged
        } else {
            EntityStatus::Unresolved
        }
    );
    case
}

fn assert_identity_state(case: &engram_hub::identity::IdentityCase, resolution: i32) {
    use engram_core::proto::HomewalkReviewDecision;
    use engram_hub::identity::IdentityCaseState;
    match HomewalkReviewDecision::try_from(resolution).unwrap() {
        HomewalkReviewDecision::ConfirmNew => assert!(matches!(
            case.state(),
            IdentityCaseState::ConfirmedNew { .. }
        )),
        HomewalkReviewDecision::ConfirmSame => assert!(matches!(
            case.state(),
            IdentityCaseState::Merged {
                reversed_by: None,
                ..
            }
        )),
        HomewalkReviewDecision::Reject => assert!(matches!(case.state(), IdentityCaseState::Open)),
        HomewalkReviewDecision::Unresolved => assert!(matches!(
            case.state(),
            IdentityCaseState::RemainUnresolved { .. }
        )),
        HomewalkReviewDecision::Unspecified => panic!("unsupported assertion decision"),
    }
}

pub(super) async fn reconcile(
    run: &mut Run,
) -> Result<Vec<u8>, engram_hub::homewalk::admission::HomewalkAdmissionError> {
    run.store
        .reconcile_native_import(
            run.grants[2].secret(),
            "native-subject-mapping",
            &run.request.encode_to_vec(),
            &fixture::profile(),
            &mut run.owner,
        )
        .await
}

async fn decision_case(decision: i32) {
    let mut all = fixture_data();
    all["review_decision"] = json!(decision);
    let mut run = prepare_with(all).await;
    let wire = reconcile(&mut run).await.unwrap();
    let receipt = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.entity_mappings.len(), 1);
    assert_eq!(receipt.entity_mappings[0].resolution, decision);
    assert_canonical_identity(&run.request, &receipt).await;
    assert_eq!(reconcile(&mut run).await.unwrap(), wire);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_reject_retains_open_hypothesis_without_resolution() {
    decision_case(3).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_unresolved_records_only_canonical_unresolved_review() {
    decision_case(4).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_retry_reopens_ancillary_original() {
    let mut run = prepare().await;
    let receipt = reconcile(&mut run).await.unwrap();
    let path = run.directory.0.join("ancillary-ar.json");
    let original = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"{\"changed\":true}").unwrap();
    assert!(reconcile(&mut run).await.is_err());
    std::fs::write(&path, original).unwrap();
    assert_eq!(reconcile(&mut run).await.unwrap(), receipt);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_retry_denies_current_native_withdrawal() {
    let mut run = prepare().await;
    reconcile(&mut run).await.unwrap();
    let all = fixture_data();
    let mut receiver = fixture::withdrawal_receiver(&all).await;
    receiver
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert!(reconcile(&mut run).await.is_err());
}

async fn canonical_counts() -> [i64; 6] {
    let client = super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = client.query_one("SELECT
        (SELECT count(*) FROM engram.homewalk_external_identities),
        (SELECT count(*) FROM engram.homewalk_identity_reviews),
        (SELECT count(*) FROM engram.identity_hypotheses),
        (SELECT count(*) FROM engram.identity_resolution_outcomes),
        (SELECT count(*) FROM engram.homewalk_identity_evidence),
        (SELECT count(*) FROM engram.events WHERE event_type='engram.homewalk.identity.mapping.recorded')",&[]).await.unwrap();
    std::array::from_fn(|i| row.get(i))
}

async fn assert_signed_effect(receipt: &HomewalkImportReceipt) {
    let client = super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mapping = &receipt.entity_mappings[0];
    let event_id = Uuid::from_slice(&mapping.mapping_receipt_event_id).unwrap();
    let row = client.query_one("SELECT a.protobuf FROM engram.homewalk_identity_reviews h
        JOIN engram.event_admission_records a ON (a.tenant_id,a.site_id,a.event_id)=(h.tenant_id,h.site_id,h.mapping_event_id)
        WHERE h.mapping_event_id=$1",&[&event_id]).await.unwrap();
    let wire: Vec<u8> = row.get(0);
    let admission = engram_core::event::SchemaAdmission::new(
        engram_core::homewalk_review_inputs::reviewed_source_schema_registrations(),
    )
    .unwrap();
    let matched = fixture::source_policy(&fixture_data())
        .evaluate(admission.decode(&wire).unwrap())
        .unwrap();
    let event = matched.event();
    assert_eq!(event.event_id, mapping.mapping_receipt_event_id);
    let effect = engram_core::homewalk_review_inputs::decode_identity_mapping_effect(
        &event.payload.as_ref().unwrap().value,
    )
    .unwrap();
    assert_eq!(
        effect.identity_hypothesis_id,
        mapping.identity_hypothesis_id
    );
    assert_eq!(effect.observed_entity_id, mapping.observed_entity_id);
    assert_eq!(effect.decision, mapping.resolution);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_post_effect_policy_denial_rolls_back_every_canonical_effect() {
    let mut run = prepare().await;
    assert_eq!(canonical_counts().await, [0; 6]);
    // Two actual original-byte policy checks precede the canonical writes;
    // the next check is the mandatory post-effect check in the same transaction.
    run.control.deny_after.store(2, Ordering::SeqCst);
    assert!(reconcile(&mut run).await.is_err());
    assert!(run.control.denied.load(Ordering::SeqCst));
    assert_eq!(run.control.ancillary_checks.load(Ordering::SeqCst), 3);
    assert_eq!(canonical_counts().await, [0; 6]);
    run.control.deny_after.store(usize::MAX, Ordering::SeqCst);
    let wire = reconcile(&mut run).await.unwrap();
    assert_signed_effect(&HomewalkImportReceipt::decode(wire.as_slice()).unwrap()).await;
    assert_eq!(canonical_counts().await, [1; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_denies_current_expired_signer_despite_historical_inputs() {
    let mut run = prepare_configured(
        fixture_data(),
        KeyValidity::new(1_700_000_000, 0, 1_710_000_000, 0).unwrap(),
        receiving_policy(),
    )
    .await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(canonical_counts().await, [0; 6]);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_denies_unconfigured_native_privacy_pair() {
    let receiving = NativeMappingPolicy::new(
        vec![NativePrivacyPair::new("INTERNAL", PrivacyClass::SensitivePersonal).unwrap()],
        engram_core::entity::PrivacyScope::new(vec![engram_core::entity::ScopeValue::new(
            "native-fixture-private",
        )
        .unwrap()])
        .unwrap(),
        engram_core::entity::MergePolicy::new(
            1.0,
            engram_core::entity::ProbabilityTolerance::new(0.0).unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut run = prepare_configured(
        fixture_data(),
        KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        receiving,
    )
    .await;
    assert!(reconcile(&mut run).await.is_err());
    assert_eq!(canonical_counts().await, [0; 6]);
}

async fn indexed_catalog(
    all: &Value,
    directory: &fixture::Directory,
    evidence_context: EvidenceAccessContext,
    policy: Policy,
    evidence: &[EvidenceId],
) -> Arc<SiteMcapCatalog<LocalMcapSource, Policy>> {
    let source = LocalMcapSource::new(
        "native-import-fixture",
        directory.0.clone(),
        mcap_index_limits(),
    )
    .unwrap();
    let catalog = Arc::new(
        SiteMcapCatalog::with_source(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            evidence_context,
            source,
            ReadCapability::CatalogLocator,
            policy.clone(),
        )
        .unwrap(),
    );
    for (index, evidence) in evidence.iter().enumerate() {
        catalog
            .index_mcap(&IndexMcap {
                evidence_id: *evidence,
                locator: StableLocator::Local(
                    LocalLocator::new(
                        "native-import-fixture",
                        &format!("document-{}.bin", index + 10),
                    )
                    .unwrap(),
                ),
                expected_content: Some(ContentSha256::from_bytes(
                    Sha256::digest(fixture::bytes(&all["selected_member_base64"])).into(),
                )),
                privacy: engram_evidence::PrivacyClass::SensitivePersonal,
            })
            .await
            .unwrap();
    }
    catalog
}

fn mcap_index_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 65_536,
        max_record_bytes: 65_536,
        max_chunks: 16,
        max_decoded_chunk_bytes: 65_536,
        max_total_decoded_chunk_bytes: 65_536,
        max_schema_records: 16,
        max_schema_bytes: 65_536,
        max_channel_records: 16,
        max_message_records: 256,
        max_message_bytes: 65_536,
        max_metadata_records: 16,
        max_metadata_bytes: 65_536,
        max_string_bytes: 4096,
        max_attachment_records: 16,
    }
}

#[path = "native_mapping/current_identity.rs"]
pub(super) mod current_identity;
