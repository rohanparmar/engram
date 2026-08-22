use engram_core::claim::{
    ClaimStatus, ExactTimestamp, ModelId, Predicate, PrivacyClass, ProposerVersion, ScalarValue,
    ScopeId, Sha256Digest, WorldValidInterval,
};
use engram_core::claim_edge::EvidenceRelationKind;
use engram_core::entity::{ActorId, EntityId, EventId, ScopeValue, SiteId};
use engram_core::proto::{
    EventEnvelope, HybridLogicalClock, PrivacyClass as ProtoPrivacyClass,
    RetentionClass as ProtoRetentionClass,
};
use engram_hub::proposals::{
    prepare_proposal_batch, ExpectedModelRun, ProposalDomainPolicy, ProposalIngestContext,
    ProposalRequestContract, ProposalRunCandidate, ProposalRunDisposition,
};
use prost::Message;
use prost_types::{value::Kind, Any, Struct, Timestamp, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const RECORDED_SMOLVLM_RESPONSE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/model/smolvlm-red-mug-proposal.json"
));

#[test]
fn recorded_local_model_response_prepares_only_a_proposed_canonical_claim() {
    let context = proposal_context();

    let first = prepare_proposal_batch(&context, RECORDED_SMOLVLM_RESPONSE).unwrap();
    let replay = prepare_proposal_batch(&context, RECORDED_SMOLVLM_RESPONSE).unwrap();

    assert_eq!(first.len(), 1);
    let claim = &first[0];
    assert_eq!(claim.status(), ClaimStatus::Proposed);
    assert!((claim.initial_confidence().get() - 0.000_001).abs() < f64::EPSILON);
    assert!(claim.authority_receipt().is_none());
    assert_eq!(claim.claim_id(), replay[0].claim_id());
    assert_eq!(
        Uuid::from_bytes(claim.proposition().subject().into_bytes()).to_string(),
        "019c8f20-0000-7000-8000-000000000002"
    );
    assert_eq!(claim.proposition().predicate().as_str(), "supports");
    assert_eq!(
        claim.proposition().value().kind(),
        engram_core::claim::ScalarKind::Entity
    );
    let ScalarValue::Entity(object) = claim.proposition().value() else {
        panic!("expected entity object");
    };
    assert_eq!(
        Uuid::from_bytes(object.into_bytes()).to_string(),
        "019c8f20-0000-7000-8000-000000000001"
    );
    assert_eq!(
        Uuid::from_bytes(claim.provenance().source_event_id().into_bytes()).to_string(),
        "019c8f20-0000-7000-8000-000000000020"
    );
    let model = claim
        .provenance()
        .proposer()
        .model()
        .expect("model provenance");
    assert_eq!(
        Uuid::from_bytes(model.model_id().into_bytes()).to_string(),
        "019c8f20-0000-7000-8000-000000000010"
    );
    assert_eq!(
        hex(model.content_hash().as_bytes()),
        "639bc0add778b4e962c208683ef890347c46340687b2dcae8076aaebdb878e1d"
    );
    assert_eq!(
        hex(model.input_hash().as_bytes()),
        "bae0f351abe07886e863f27200dd5a97fd33b444c17ef228662579462db52adb"
    );
    assert_eq!(
        hex(model.prompt_hash().as_bytes()),
        "7f6cba5c162894fbc015ee0095fdb1833ad66d4f2f87df865ede0d1d15076a59"
    );
    let metadata = &claim.metadata().as_struct().fields;
    assert_eq!(
        string_field(metadata, "schema_sha256"),
        "5bf166ae90f19b88c42c995280d2c290d3452eef854d4e3e6929196a218edcf5"
    );
    assert_eq!(
        string_field(metadata, "output_sha256"),
        "26d7235e1f1ca4d25decb01538b44d5f808a6a482c0d047ff42fa487fff2050f"
    );
    assert!(number_field(metadata, "evidence_reference_ordinal").abs() < f64::EPSILON);
}

#[test]
fn rust_boundary_rejects_output_outside_the_specialized_request_contract() {
    let context = proposal_context();
    let original: serde_json::Value = serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    let mut cases = Vec::new();

    let mut multiple_claims = original.clone();
    let mut second = multiple_claims["claims"][0].clone();
    second["subject_entity_id"] = "019c8f20-0000-7000-8000-000000000003".into();
    multiple_claims["claims"]
        .as_array_mut()
        .unwrap()
        .push(second);
    cases.push(("multiple claims", multiple_claims));

    let mut alternative = original.clone();
    alternative["claims"][0]["alternatives"] = serde_json::json!([{
        "object_entity_id": "019c8f20-0000-7000-8000-000000000003",
        "confidence_ppm": 1
    }]);
    cases.push(("alternative", alternative));

    let mut partial_region = original.clone();
    partial_region["claims"][0]["evidence_region"]["x_min_ppm"] = 1.into();
    cases.push(("partial region", partial_region));

    let mut unknown_entity = original.clone();
    unknown_entity["claims"][0]["object_entity_id"] = "019c8f20-0000-7000-8000-000000000003".into();
    cases.push(("unknown entity", unknown_entity));

    let mut unknown_predicate = original.clone();
    unknown_predicate["claims"][0]["predicate"] = "touches".into();
    cases.push(("unknown predicate", unknown_predicate));

    let mut unknown_schema = original;
    unknown_schema["schema_sha256"] = ("33".repeat(32)).into();
    cases.push(("unknown schema", unknown_schema));

    for (name, value) in cases {
        let input = serde_json::to_vec(&value).unwrap();
        assert!(
            prepare_proposal_batch(&context, &input).is_err(),
            "accepted {name}"
        );
    }
}

#[test]
fn rust_boundary_rejects_self_attested_provenance_and_binds_output_identity() {
    let context = proposal_context();
    let original: serde_json::Value = serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    let baseline =
        prepare_proposal_batch(&context, RECORDED_SMOLVLM_RESPONSE).unwrap()[0].claim_id();
    let mut variants = Vec::new();

    let mut prompt = original.clone();
    prompt["prompt_sha256"] = ("33".repeat(32)).into();
    variants.push(("prompt", prompt));

    let mut registry = original.clone();
    registry["model_registry_id"] = "019c8f20-0000-7000-8000-000000000011".into();
    variants.push(("model registry", registry));

    let mut version = original.clone();
    version["model_version"] = "another-pinned-version".into();
    variants.push(("model version", version));

    let mut model_name = original;
    model_name["model_id"] = "another-local-model".into();
    variants.push(("model name", model_name));

    let mut input: serde_json::Value = serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    input["input_sha256"] = ("44".repeat(32)).into();
    variants.push(("input", input));

    let mut model: serde_json::Value = serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    model["model_sha256"] = ("55".repeat(32)).into();
    model["model_content_sha256"] = artifact_sha256(&model).into();
    variants.push(("model artifact", model));

    let mut projector: serde_json::Value =
        serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    projector["vision_projector_sha256"] = ("66".repeat(32)).into();
    projector["model_content_sha256"] = artifact_sha256(&projector).into();
    variants.push(("vision projector", projector));

    for (name, value) in variants {
        let input = serde_json::to_vec(&value).unwrap();
        assert!(
            prepare_proposal_batch(&context, &input).is_err(),
            "accepted self-attested {name}"
        );
    }

    let mut changed_output: serde_json::Value =
        serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    changed_output["claims"][0]["confidence_ppm"] = 2.into();
    changed_output["output_sha256"] = output_sha256(&changed_output["claims"]).into();
    let changed = prepare_proposal_batch(&context, &serde_json::to_vec(&changed_output).unwrap())
        .unwrap()[0]
        .claim_id();
    assert_ne!(baseline, changed, "identity omitted canonical model output");
}

#[test]
fn model_run_event_prepares_proposed_claim_and_exact_evidence_lineage() {
    let candidate = ProposalRunCandidate::decode(
        model_run_event("PROPOSED", "visual-relation-demo"),
        proposal_context(),
        &proposal_policy(),
    )
    .expect("in-domain model run");

    assert_eq!(candidate.disposition(), ProposalRunDisposition::Proposed);
    assert_eq!(candidate.claims().len(), 1);
    assert_eq!(candidate.evidence_relations().len(), 1);
    let claim = &candidate.claims()[0];
    assert_eq!(claim.status(), ClaimStatus::Proposed);
    assert_eq!(
        claim.provenance().source_event_id(),
        event_id("019c8f20-0000-7000-8000-000000000021")
    );
    let relation = &candidate.evidence_relations()[0];
    assert_eq!(relation.claim_id(), claim.claim_id());
    assert_eq!(relation.kind(), EvidenceRelationKind::DerivedFrom);
    assert_eq!(
        relation.evidence_reference().event_id(),
        event_id("019c8f20-0000-7000-8000-000000000020")
    );
    assert_eq!(relation.evidence_reference().reference_ordinal(), 0);
    let metadata = &claim.metadata().as_struct().fields;
    assert_eq!(string_field(metadata, "latency_us"), "125000");
    assert_eq!(string_field(metadata, "cost_microusd"), "0");
    assert_eq!(string_field(metadata, "prompt_tokens"), "128");
    assert_eq!(string_field(metadata, "completion_tokens"), "32");
    assert_eq!(string_field(metadata, "media_units"), "1");
    assert_eq!(
        string_field(metadata, "serving_runtime"),
        "llama.cpp-b10567"
    );
    assert_eq!(string_field(metadata, "proposal_disposition"), "PROPOSED");
    let policy = proposal_policy();
    assert_eq!(string_field(metadata, "domain_policy_epoch"), "1");
    assert_eq!(
        string_field(metadata, "domain_policy_sha256"),
        hex(policy.sha256())
    );
}

#[test]
fn out_of_domain_model_run_is_quarantined_without_claim_or_belief_content() {
    let candidate = ProposalRunCandidate::decode(
        model_run_event("QUARANTINED_CALIBRATION_DOMAIN", "unknown-domain"),
        proposal_context(),
        &proposal_policy(),
    )
    .expect("well-formed out-of-domain model run");

    assert_eq!(
        candidate.disposition(),
        ProposalRunDisposition::QuarantinedCalibrationDomain
    );
    assert!(candidate.claims().is_empty());
    assert!(candidate.evidence_relations().is_empty());

    assert!(ProposalRunCandidate::decode(
        model_run_event("PROPOSED", "unknown-domain"),
        proposal_context(),
        &proposal_policy(),
    )
    .is_err());
}

#[test]
fn privacy_domain_mismatch_is_quarantined_without_claim_or_belief_content() {
    let policy = ProposalDomainPolicy::compile(
        br#"{
          "profile":"engram.model-proposal-domain-policy/v1",
          "status":"draft-candidate-not-approved",
          "policy_epoch":2,
          "calibration_domains":["visual-relation-demo"],
          "privacy_classes":["PUBLIC"]
        }"#
        .to_vec()
        .into_boxed_slice(),
    )
    .expect("privacy-restricted domain policy");
    let candidate = ProposalRunCandidate::decode(
        model_run_event_for_policy(
            "QUARANTINED_PRIVACY_DOMAIN",
            "visual-relation-demo",
            &policy,
        ),
        proposal_context(),
        &policy,
    )
    .expect("well-formed privacy-domain quarantine");

    assert_eq!(
        candidate.disposition(),
        ProposalRunDisposition::QuarantinedPrivacyDomain
    );
    assert!(candidate.claims().is_empty());
    assert!(candidate.evidence_relations().is_empty());
}

#[test]
fn domain_policy_snapshot_binds_exact_bytes_and_rejects_unregistered_values() {
    let policy = proposal_policy();
    assert_eq!(policy.policy_epoch(), 1);
    assert!(!policy.exact_bytes().is_empty());
    assert_eq!(policy.sha256().len(), 32);
    assert!(ProposalDomainPolicy::compile(
        br#"{
          "profile":"engram.model-proposal-domain-policy/v1",
          "status":"draft-candidate-not-approved",
          "policy_epoch":1,
          "calibration_domains":["visual-relation-demo"],
          "privacy_classes":["UNKNOWN"]
        }"#
        .to_vec()
        .into_boxed_slice(),
    )
    .is_err());
}

fn proposal_context() -> ProposalIngestContext {
    proposal_context_with_ordinal(0)
}

fn proposal_context_with_ordinal(evidence_reference_ordinal: u8) -> ProposalIngestContext {
    ProposalIngestContext::new(
        scope_id("019c8f20-0000-7000-8000-000000000030"),
        site_id("019c8f20-0000-7000-8000-000000000031"),
        actor_id("019c8f20-0000-7000-8000-000000000032"),
        ScopeValue::new("visual-relation-demo").expect("purpose"),
        PrivacyClass::SiteInternal,
        WorldValidInterval::new(ExactTimestamp::new(1_787_321_600, 0).unwrap(), None).unwrap(),
        ProposalRequestContract::new(
            event_id("019c8f20-0000-7000-8000-000000000020"),
            evidence_reference_ordinal,
            Sha256Digest::from_bytes(hex_bytes(
                "5bf166ae90f19b88c42c995280d2c290d3452eef854d4e3e6929196a218edcf5",
            )),
            vec![
                entity_id("019c8f20-0000-7000-8000-000000000001"),
                entity_id("019c8f20-0000-7000-8000-000000000002"),
            ],
            vec![Predicate::new("supports").unwrap()],
            ExpectedModelRun::new(
                model_id("019c8f20-0000-7000-8000-000000000010"),
                "smolvlm-local".to_owned(),
                ProposerVersion::new("72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567")
                    .unwrap(),
                Sha256Digest::from_bytes(hex_bytes(
                    "9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4",
                )),
                Sha256Digest::from_bytes(hex_bytes(
                    "d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150",
                )),
                Sha256Digest::from_bytes(hex_bytes(
                    "bae0f351abe07886e863f27200dd5a97fd33b444c17ef228662579462db52adb",
                )),
                Sha256Digest::from_bytes(hex_bytes(
                    "7f6cba5c162894fbc015ee0095fdb1833ad66d4f2f87df865ede0d1d15076a59",
                )),
            )
            .unwrap(),
        )
        .unwrap(),
    )
}

fn proposal_policy() -> ProposalDomainPolicy {
    ProposalDomainPolicy::compile(
        br#"{
          "profile":"engram.model-proposal-domain-policy/v1",
          "status":"draft-candidate-not-approved",
          "policy_epoch":1,
          "calibration_domains":["visual-relation-demo"],
          "privacy_classes":["SITE_INTERNAL"]
        }"#
        .to_vec()
        .into_boxed_slice(),
    )
    .expect("bounded domain-policy snapshot")
}

fn model_run_event(disposition: &str, calibration_domain: &str) -> Vec<u8> {
    let policy = proposal_policy();
    model_run_event_for_policy(disposition, calibration_domain, &policy)
}

fn model_run_event_for_policy(
    disposition: &str,
    calibration_domain: &str,
    policy: &ProposalDomainPolicy,
) -> Vec<u8> {
    let batch_json = std::str::from_utf8(RECORDED_SMOLVLM_RESPONSE).expect("UTF-8 fixture");
    let policy_epoch = policy.policy_epoch().to_string();
    let policy_sha256 = hex(policy.sha256());
    let payload = Struct {
        fields: std::collections::BTreeMap::from([
            string_value("contract_version", "engram.model-proposal-run/v1"),
            string_value("proposal_batch_json", batch_json),
            string_value("calibration_domain", calibration_domain),
            string_value("domain_policy_epoch", &policy_epoch),
            string_value("domain_policy_sha256", &policy_sha256),
            string_value("serving_runtime", "llama.cpp-b10567"),
            string_value("prompt_template_id", "vlm-claim-proposals-v1"),
            string_value("sampling_parameters_json", r#"{"temperature":0}"#),
            string_value("latency_us", "125000"),
            string_value("cost_microusd", "0"),
            string_value("prompt_tokens", "128"),
            string_value("completion_tokens", "32"),
            string_value("media_units", "1"),
            string_value("cache_status", "MISS"),
            string_value("safety_filters_json", r#"{"enabled":true}"#),
            string_value("disposition", disposition),
        ]),
    };
    EventEnvelope {
        event_id: bytes("019c8f20-0000-7000-8000-000000000021").to_vec(),
        tenant_id: bytes("019c8f20-0000-7000-8000-000000000030").to_vec(),
        site_id: bytes("019c8f20-0000-7000-8000-000000000031").to_vec(),
        source_actor_id: bytes("019c8f20-0000-7000-8000-000000000032").to_vec(),
        robot_id: vec![],
        robot_boot_id: vec![],
        source_sequence: None,
        observed_at: Some(Timestamp {
            seconds: 1_787_321_600,
            nanos: 0,
        }),
        recorded_at: Some(Timestamp {
            seconds: 1_787_321_600,
            nanos: 0,
        }),
        clock_uncertainty_ms: 0,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: 1_787_321_600_000,
            logical_counter: 0,
            node_id: b"model-proposer".to_vec(),
            source_clock_uncertainty_ms: 0,
        }),
        event_type: "engram.model.proposal.recorded".to_owned(),
        schema_version: "draft-0001".to_owned(),
        payload: Some(Any {
            type_url: "type.googleapis.com/google.protobuf.Struct".to_owned(),
            value: payload.encode_to_vec(),
        }),
        causal_parent_ids: vec![bytes("019c8f20-0000-7000-8000-000000000020").to_vec()],
        evidence_refs: vec![],
        trace_id: vec![0x44; 16],
        content_hash: vec![0x55; 32],
        signature: None,
        privacy_class: ProtoPrivacyClass::SiteInternal as i32,
        retention_class: ProtoRetentionClass::AuditRequired as i32,
    }
    .encode_to_vec()
}

fn string_value(key: &str, value: &str) -> (String, Value) {
    (
        key.to_owned(),
        Value {
            kind: Some(Kind::StringValue(value.to_owned())),
        },
    )
}

fn bytes(value: &str) -> [u8; 16] {
    *Uuid::parse_str(value).expect("UUID").as_bytes()
}

fn scope_id(value: &str) -> ScopeId {
    ScopeId::from_bytes(bytes(value)).expect("scope UUIDv7")
}

fn site_id(value: &str) -> SiteId {
    SiteId::from_bytes(bytes(value)).expect("site UUIDv7")
}

fn actor_id(value: &str) -> ActorId {
    ActorId::from_bytes(bytes(value)).expect("actor UUIDv7")
}

fn event_id(value: &str) -> EventId {
    EventId::from_bytes(bytes(value)).expect("event UUIDv7")
}

fn entity_id(value: &str) -> EntityId {
    EntityId::from_bytes(bytes(value)).expect("entity UUIDv7")
}

fn model_id(value: &str) -> ModelId {
    ModelId::from_bytes(bytes(value)).expect("model UUIDv7")
}

fn output_sha256(claims: &serde_json::Value) -> String {
    let claims = claims.as_array().unwrap();
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-output/v1\0");
    hasher.update(u64::try_from(claims.len()).unwrap().to_be_bytes());
    for claim in claims {
        hasher.update(bytes(claim["subject_entity_id"].as_str().unwrap()));
        let predicate = claim["predicate"].as_str().unwrap();
        hasher.update(u64::try_from(predicate.len()).unwrap().to_be_bytes());
        hasher.update(predicate.as_bytes());
        hasher.update(bytes(claim["object_entity_id"].as_str().unwrap()));
        hasher.update(
            u32::try_from(claim["confidence_ppm"].as_u64().unwrap())
                .unwrap()
                .to_be_bytes(),
        );
        hasher.update(
            u64::try_from(claim["alternatives"].as_array().unwrap().len())
                .unwrap()
                .to_be_bytes(),
        );
        for axis in ["x_min_ppm", "y_min_ppm", "x_max_ppm", "y_max_ppm"] {
            hasher.update(
                u32::try_from(claim["evidence_region"][axis].as_u64().unwrap())
                    .unwrap()
                    .to_be_bytes(),
            );
        }
    }
    hex(&hasher.finalize())
}

fn artifact_sha256(batch: &serde_json::Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-artifact-set/v1\0");
    hasher.update(hex_bytes(batch["model_sha256"].as_str().unwrap()));
    hasher.update(hex_bytes(
        batch["vision_projector_sha256"].as_str().unwrap(),
    ));
    hex(&hasher.finalize())
}

fn hex_bytes(value: &str) -> [u8; 32] {
    let mut output = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        output[index] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), 16).unwrap();
    }
    output
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

fn string_field<'a>(
    fields: &'a std::collections::BTreeMap<String, prost_types::Value>,
    key: &str,
) -> &'a str {
    match fields.get(key).and_then(|value| value.kind.as_ref()) {
        Some(prost_types::value::Kind::StringValue(value)) => value,
        _ => panic!("missing string field {key}"),
    }
}

fn number_field(fields: &std::collections::BTreeMap<String, prost_types::Value>, key: &str) -> f64 {
    match fields.get(key).and_then(|value| value.kind.as_ref()) {
        Some(prost_types::value::Kind::NumberValue(value)) => *value,
        _ => panic!("missing number field {key}"),
    }
}
use std::fmt::Write as _;
