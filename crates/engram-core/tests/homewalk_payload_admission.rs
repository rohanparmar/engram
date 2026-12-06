use engram_core::event::{
    PayloadResource, PayloadResourceLimits, PayloadValidationError, SchemaAdmission,
    DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};
use engram_core::homewalk_admission::{
    candidate_assessment_schema_registration, candidate_batch_schema_registration,
    review_schema_registration, source_verification_schema_registration,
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
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/operations.json"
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
    assert_eq!(
        candidate.descriptor_sha256.as_slice(),
        hex("26ac692be429efcd7d303289ecb674bce8bacc688864bd79a6f008b67576d401")
    );
    assert_eq!(
        candidate.validator_manifest_sha256.as_slice(),
        hex("e95ece77de7308a618242520775d6080677d2efaee4aa140e77582369a0672c4")
    );
    assert_eq!(review.descriptor_sha256, candidate.descriptor_sha256);
    assert_eq!(
        review.validator_manifest_sha256,
        candidate.validator_manifest_sha256
    );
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
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/commands.json"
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
fn native_and_model_assertions_have_separate_closed_registrations() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    for (kind, registration, event_type, payload_type, schema) in [
        (
            "assessment",
            candidate_assessment_schema_registration(),
            "engram.homewalk.candidate.assessed",
            "type.googleapis.com/engram.v1.HomewalkCandidateAssessment",
            "homewalk-assessment-v1",
        ),
        (
            "verification",
            source_verification_schema_registration(),
            "engram.homewalk.source.verification.recorded",
            "type.googleapis.com/engram.v1.HomewalkSourceVerification",
            "homewalk-source-verification-v1",
        ),
    ] {
        assert_eq!(registration.event_type, event_type);
        assert_eq!(registration.payload_type_url, payload_type);
        assert_eq!(registration.schema_version, schema);
        assert_ne!(
            registration.descriptor_sha256,
            candidate_batch_schema_registration().descriptor_sha256
        );
        assert_ne!(
            registration.validator_manifest_sha256,
            candidate_batch_schema_registration().validator_manifest_sha256
        );
        for case in corpus["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["kind"] == kind)
        {
            let wire = hex(case["wire_hex"].as_str().unwrap());
            assert_eq!(
                (registration.validator)(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_ok(),
                case["error"].is_null(),
                "{}: {}",
                kind,
                case["name"]
            );
        }
    }
}

#[test]
fn ingest_assertions_count_nested_fields_before_typed_allocation() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    // Independent counts from the wire generator: assessment has 12 root
    // fields + 2 probability fields. Native verification has 29 root fields,
    // ten documents (4 + 2 selector fields), two 3-field artifacts and one
    // member (4 + 2 selector fields), plus 4 packed scalar items.
    for (kind, registration, depth, count) in [
        (
            "assessment",
            candidate_assessment_schema_registration(),
            2,
            14,
        ),
        (
            "verification",
            source_verification_schema_registration(),
            3,
            105,
        ),
    ] {
        let case = corpus["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == kind && c["name"] == "golden")
            .unwrap();
        let wire = hex(case["wire_hex"].as_str().unwrap());
        let validate = registration.validator;
        assert!(validate(
            &wire,
            PayloadResourceLimits {
                max_nesting_depth: depth,
                max_collection_items: count,
            }
        )
        .is_ok());
        assert_eq!(
            validate(
                &wire,
                PayloadResourceLimits {
                    max_nesting_depth: depth,
                    max_collection_items: count - 1,
                }
            ),
            Err(PayloadValidationError::ResourceLimit {
                resource: PayloadResource::CollectionItems,
                actual: count,
                maximum: count - 1,
            })
        );
        assert_eq!(
            validate(
                &wire,
                PayloadResourceLimits {
                    max_nesting_depth: depth - 1,
                    max_collection_items: count,
                }
            ),
            Err(PayloadValidationError::ResourceLimit {
                resource: PayloadResource::NestingDepth,
                actual: depth,
                maximum: depth - 1,
            })
        );
    }
}

#[test]
fn packed_verification_aspects_are_bounded_before_typed_allocation() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "verification" && c["name"] == "golden")
        .unwrap();
    let wire = hex(case["wire_hex"].as_str().unwrap());
    let mut value =
        engram_core::proto::HomewalkSourceVerification::decode(wire.as_slice()).unwrap();
    value.verified_aspects = vec![1; 4097];
    let validate = source_verification_schema_registration().validator;
    assert_eq!(
        validate(&value.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: 4097,
            maximum: 4096,
        })
    );
    value.verified_aspects.clear();
    let mut malformed = value.encode_to_vec();
    // Field 19, one-byte packed segment, truncated varint. Preflight must
    // diagnose it before the closed typed decoder can allocate repeated items.
    malformed.extend([0x9a, 0x01, 0x01, 0x80]);
    assert_eq!(
        validate(&malformed, DEFAULT_PAYLOAD_RESOURCE_LIMITS),
        Err(PayloadValidationError::Malformed)
    );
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
