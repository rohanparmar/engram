use engram_core::claim::{
    ClaimStatus, ExactTimestamp, Predicate, PrivacyClass, ScalarValue, ScopeId, Sha256Digest,
    WorldValidInterval,
};
use engram_core::entity::{ActorId, EntityId, EventId, ScopeValue, SiteId};
use engram_hub::proposals::{
    prepare_proposal_batch, ProposalIngestContext, ProposalRequestContract,
};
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
fn deterministic_claim_identity_changes_with_each_immutable_provenance_axis() {
    let context = proposal_context();
    let original: serde_json::Value = serde_json::from_slice(RECORDED_SMOLVLM_RESPONSE).unwrap();
    let baseline =
        prepare_proposal_batch(&context, RECORDED_SMOLVLM_RESPONSE).unwrap()[0].claim_id();
    let mut variants = Vec::new();

    let mut prompt = original.clone();
    prompt["prompt_sha256"] = ("33".repeat(32)).into();
    variants.push(("prompt", prompt));

    let mut evidence = original.clone();
    evidence["evidence_reference_ordinal"] = 1.into();
    variants.push(("evidence ordinal", evidence));

    let mut registry = original.clone();
    registry["model_registry_id"] = "019c8f20-0000-7000-8000-000000000011".into();
    variants.push(("model registry", registry));

    let mut version = original.clone();
    version["model_version"] = "another-pinned-version".into();
    variants.push(("model version", version));

    let mut model_name = original;
    model_name["model_id"] = "another-local-model".into();
    variants.push(("model name", model_name));

    for (name, value) in variants {
        let input = serde_json::to_vec(&value).unwrap();
        let variant_context = if name == "evidence ordinal" {
            proposal_context_with_ordinal(1)
        } else {
            context.clone()
        };
        let changed = prepare_proposal_batch(&variant_context, &input).unwrap()[0].claim_id();
        assert_ne!(baseline, changed, "identity omitted {name}");
    }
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
        )
        .unwrap(),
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
