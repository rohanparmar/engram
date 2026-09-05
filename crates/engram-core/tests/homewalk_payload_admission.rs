use engram_core::event::{
    PayloadResource, PayloadResourceLimits, PayloadValidationError, SchemaAdmission,
    DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};
use engram_core::homewalk_admission::{
    candidate_batch_schema_registration, review_schema_registration,
};
use engram_core::proto::{homewalk_operation, EventEnvelope, HomewalkOperation};
use prost::Message;

fn hex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn batch() -> Vec<u8> {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/operations.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "candidate_batch")
        .unwrap();
    let root =
        HomewalkOperation::decode(hex(case["wire_hex"].as_str().unwrap()).as_slice()).unwrap();
    let Some(homewalk_operation::Body::CandidateBatch(batch)) = root.body else {
        panic!("wrong fixture");
    };
    batch.encode_to_vec()
}

#[test]
fn typed_candidate_and_review_registrations_preserve_exact_envelope_wire() {
    let candidate = candidate_batch_schema_registration();
    let review = review_schema_registration();
    assert_eq!(candidate.event_type, "engram.homewalk.candidates.proposed");
    assert_eq!(
        candidate.payload_type_url,
        "type.googleapis.com/engram.v1.HomewalkCandidateBatch"
    );
    assert_eq!(candidate.schema_version, "homewalk-candidates-v1");
    assert_eq!(review.event_type, "engram.homewalk.review.recorded");
    assert_eq!(
        review.payload_type_url,
        "type.googleapis.com/engram.v1.HomewalkReviewReceipt"
    );
    assert_eq!(review.schema_version, "homewalk-review-v1");
    let registry = [candidate, review];
    let admission = SchemaAdmission::new(&registry).unwrap();
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = candidate.event_type.into();
    event.schema_version = candidate.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: candidate.payload_type_url.into(),
        value: batch(),
    });
    let wire = event.encode_to_vec();
    // Schema validity deliberately does not claim this modified synthetic
    // envelope has a valid signature, admitted actor or accepted Claims.
    let validated = admission.decode(&wire).unwrap();
    assert_eq!(validated.original_wire(), wire);
    let mut payload = batch();
    payload.extend([0xa2, 0x06, 0x00]);
    assert!((candidate.validator)(&payload, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
}

#[test]
fn registered_review_reuses_the_existing_closed_contract_vectors() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/commands.json"
    ))
    .unwrap();
    let registration = review_schema_registration();
    for case in corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["kind"] == "review")
    {
        let wire = hex(case["wire_hex"].as_str().unwrap());
        assert_eq!(
            (registration.validator)(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_ok(),
            case["error"].is_null(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn descriptor_preflight_honors_exact_supplied_depth_and_aggregate_field_budgets() {
    let validate = candidate_batch_schema_registration().validator;
    let wire = batch();
    // Independent fixture count: 10 root + 19 nested candidate + 30 model
    // artifact fields. Deepest path: batch/candidate/interval/timestamp.
    assert!(validate(
        &wire,
        PayloadResourceLimits {
            max_nesting_depth: 4,
            max_collection_items: 59
        }
    )
    .is_ok());
    assert_eq!(
        validate(
            &wire,
            PayloadResourceLimits {
                max_nesting_depth: 4,
                max_collection_items: 58
            }
        ),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: 59,
            maximum: 58
        })
    );
    assert_eq!(
        validate(
            &wire,
            PayloadResourceLimits {
                max_nesting_depth: 3,
                max_collection_items: 59
            }
        ),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::NestingDepth,
            actual: 4,
            maximum: 3
        })
    );
    let mut value = engram_core::homewalk_operations::decode_candidate_batch(&wire).unwrap();
    let prototype = value.candidates[0].clone();
    value.candidates = (0..256)
        .map(|i| {
            let mut candidate = prototype.clone();
            candidate.external_candidate_id = format!("synthetic-candidate-{i:03}");
            candidate
        })
        .collect();
    let wire = value.encode_to_vec();
    assert!(engram_core::homewalk_operations::decode_candidate_batch(&wire).is_ok());
    assert_eq!(
        validate(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: 4097,
            maximum: 4096
        })
    );
}
