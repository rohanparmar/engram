use engram_core::homewalk_human_teaching::{
    decode_human_teaching_assertion, human_teaching_schema_registrations,
};
use prost::Message;
use sha2::{Digest, Sha256};

fn corpus() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/human-teaching.json"
    ))
    .unwrap()
}

fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn wire(name: &str) -> Vec<u8> {
    let fixtures = corpus();
    let case = fixtures["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap();
    unhex(case["wire_hex"].as_str().unwrap())
}

#[test]
fn separate_single_entry_registry_does_not_activate_or_rewrite_old_profiles() {
    use engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS;
    let registrations = human_teaching_schema_registrations();
    assert_eq!(registrations.len(), 1);
    let registration = &registrations[0];
    let manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../config/schema-registry/homewalk-human-teaching-v1-validator.json"
    ))
    .unwrap();
    assert_eq!(manifest["registrations"].as_array().unwrap().len(), 1);
    assert_eq!(
        manifest["registrations"][0]["required_source_role"],
        "HUMAN"
    );
    assert_eq!(
        registration.event_type,
        manifest["registrations"][0]["event_type"]
    );
    assert_eq!(
        registration.schema_version,
        manifest["registrations"][0]["schema_version"]
    );
    assert_eq!(
        registration.payload_type_url,
        manifest["registrations"][0]["payload_type_url"]
    );
    assert_eq!(
        registration.descriptor_sha256.as_slice(),
        unhex(manifest["descriptor_sha256"].as_str().unwrap())
    );
    assert_eq!(
        registration.validator_manifest_sha256.as_slice(),
        Sha256::digest(include_bytes!(
            "../../../config/schema-registry/homewalk-human-teaching-v1-validator.json"
        ))
        .as_slice()
    );
    assert!((registration.validator)(&wire("zero"), DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_ok());
    let original = unhex(corpus()["original_teaching_hex"].as_str().unwrap());
    assert!(decode_human_teaching_assertion(&original).is_err());
    assert!((registration.validator)(&original, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    assert_eq!(
        engram_core::homewalk_admission::source_schema_registrations().len(),
        5
    );
    let reviewed = engram_core::homewalk_review_inputs::reviewed_source_schema_registrations();
    assert_eq!(reviewed.len(), 9);
    for old in reviewed {
        assert!((old.validator)(&wire("zero"), DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    }
    assert!(engram_core::homewalk_review_inputs::decode_predicate_teaching(&wire("zero")).is_err());
}

#[test]
fn independent_closed_wire_corpus_preserves_explicit_human_confidence_bits() {
    for case in corpus()["cases"].as_array().unwrap() {
        let wire = unhex(case["wire_hex"].as_str().unwrap());
        assert_eq!(format!("{:x}", Sha256::digest(&wire)), case["sha256"]);
        let result = decode_human_teaching_assertion(&wire);
        let validation = (human_teaching_schema_registrations()[0].validator)(
            &wire,
            engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS,
        );
        if let Some(error) = case["error"].as_str() {
            assert_eq!(result.unwrap_err().to_string(), error, "{}", case["name"]);
            assert!(validation.is_err(), "{}", case["name"]);
        } else {
            validation.unwrap_or_else(|error| panic!("{}: {error:?}", case["name"]));
            let assertion = result.unwrap_or_else(|error| panic!("{}: {error}", case["name"]));
            assert_eq!(
                assertion
                    .initial_confidence
                    .unwrap()
                    .to_le_bytes()
                    .as_slice(),
                unhex(case["confidence_bits_le"].as_str().unwrap()),
                "{}",
                case["name"]
            );
            assert_eq!(assertion.encode_to_vec(), wire);
        }
    }
}

#[test]
fn wrapper_and_nested_teaching_share_the_callers_depth_budget() {
    use engram_core::event::{PayloadResource, PayloadResourceLimits, PayloadValidationError};
    let validator = human_teaching_schema_registrations()[0].validator;
    let limits = |depth| PayloadResourceLimits {
        max_nesting_depth: depth,
        max_collection_items: 4_096,
    };
    let original = unhex(corpus()["original_teaching_hex"].as_str().unwrap());
    let old = engram_core::homewalk_review_inputs::review_input_schema_registrations()[2].validator;
    assert!(old(&original, limits(3)).is_ok());
    for (name, minimum_depth) in [("zero", 4), ("depth_five", 5)] {
        assert!(validator(&wire(name), limits(minimum_depth)).is_ok());
        assert!(
            matches!(validator(&wire(name), limits(minimum_depth - 1)),
            Err(PayloadValidationError::ResourceLimit {resource: PayloadResource::NestingDepth, actual, maximum})
                if actual == minimum_depth && maximum == minimum_depth - 1),
            "{name}"
        );
    }
}

#[test]
fn wrapper_and_nested_teaching_share_the_callers_aggregate_field_budget() {
    use engram_core::event::{PayloadResource, PayloadResourceLimits, PayloadValidationError};
    let validator = human_teaching_schema_registrations()[0].validator;
    let limits = |count| PayloadResourceLimits {
        max_nesting_depth: 8,
        max_collection_items: count,
    };
    let original = unhex(corpus()["original_teaching_hex"].as_str().unwrap());
    let old = engram_core::homewalk_review_inputs::review_input_schema_registrations()[2].validator;
    assert!(old(&original, limits(25)).is_ok());
    assert!(validator(&wire("zero"), limits(28)).is_ok());
    assert!(matches!(
        validator(&wire("zero"), limits(27)),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: 28,
            maximum: 27
        })
    ));
}

#[test]
fn oversized_caller_limits_never_expand_absolute_field_or_byte_caps() {
    use engram_core::event::{PayloadResource, PayloadResourceLimits, PayloadValidationError};
    let validator = human_teaching_schema_registrations()[0].validator;
    let large = PayloadResourceLimits {
        max_nesting_depth: usize::MAX,
        max_collection_items: usize::MAX,
    };
    assert!(matches!(
        validator(&wire("aggregate_4097"), large),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: 4_097,
            maximum: 4_096
        })
    ));
    for wire in [Vec::new(), vec![0; 1_048_577]] {
        assert!(validator(&wire, large).is_err());
        assert!(decode_human_teaching_assertion(&wire).is_err());
    }
}
