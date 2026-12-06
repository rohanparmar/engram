use engram_core::homewalk_review_inputs::{
    decode_identity_mapping_effect, decode_observation_measurement,
    decode_observed_identity_declaration, decode_predicate_teaching,
};

fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn independent_observed_identity_assertions_are_closed_not_qualification() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/review-inputs.json"
    ))
    .unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let wire = unhex(case["wire_hex"].as_str().unwrap());
        let result = match case["kind"].as_str().unwrap() {
            "declaration" => decode_observed_identity_declaration(&wire).map(|_| ()),
            "effect" => decode_identity_mapping_effect(&wire).map(|_| ()),
            "teaching" => decode_predicate_teaching(&wire).map(|_| ()),
            "measurement" => decode_observation_measurement(&wire).map(|_| ()),
            other => panic!("unknown fixture kind {other}"),
        };
        if let Some(error) = case["error"].as_str() {
            assert_eq!(result.unwrap_err().to_string(), error, "{}", case["name"]);
        } else {
            result.unwrap_or_else(|error| panic!("{}: {error}", case["name"]));
        }
    }
}

#[test]
fn separate_source_registrations_enforce_closed_profile_and_caller_budgets() {
    use engram_core::event::{
        PayloadResource, PayloadResourceLimits, PayloadValidationError,
        DEFAULT_PAYLOAD_RESOURCE_LIMITS,
    };
    let registrations = engram_core::homewalk_review_inputs::review_input_schema_registrations();
    assert_eq!(registrations.len(), 4);
    assert_eq!(
        engram_core::homewalk_admission::source_schema_registrations().len(),
        5
    );
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/review-inputs.json"
    ))
    .unwrap();
    for (index, kind) in ["declaration", "effect", "teaching", "measurement"]
        .iter()
        .enumerate()
    {
        let case = corpus["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["name"] == format!("{kind}_valid"))
            .unwrap();
        let wire = unhex(case["wire_hex"].as_str().unwrap());
        let validator = registrations[index].validator;
        assert!(validator(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_ok());
        assert!(matches!(
            validator(
                &wire,
                PayloadResourceLimits {
                    max_nesting_depth: 1,
                    max_collection_items: 4096
                }
            ),
            Err(PayloadValidationError::ResourceLimit {
                resource: PayloadResource::NestingDepth,
                ..
            })
        ));
        assert!(matches!(
            validator(
                &wire,
                PayloadResourceLimits {
                    max_nesting_depth: 32,
                    max_collection_items: 2
                }
            ),
            Err(PayloadValidationError::ResourceLimit {
                resource: PayloadResource::CollectionItems,
                ..
            })
        ));
        for (other, registration) in registrations.iter().enumerate() {
            if other != index {
                assert!((registration.validator)(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
            }
        }
        assert!(validator(&vec![0; 1_048_577], DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    }
    let hostile = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "declaration_predecode_field_budget")
        .unwrap();
    let wire = unhex(hostile["wire_hex"].as_str().unwrap());
    assert!(matches!(
        (registrations[0].validator)(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            ..
        })
    ));
}

#[test]
fn composite_v2_registry_preserves_every_original_entry_without_widening_v1() {
    let original = engram_core::homewalk_admission::source_schema_registrations();
    let reviewed = engram_core::homewalk_review_inputs::reviewed_source_schema_registrations();
    assert_eq!((original.len(), reviewed.len()), (5, 9));
    for (before, after) in original.iter().zip(reviewed) {
        assert_eq!(before.event_type, after.event_type);
        assert_eq!(before.payload_type_url, after.payload_type_url);
        assert_eq!(before.schema_version, after.schema_version);
        assert_eq!(before.descriptor_sha256, after.descriptor_sha256);
        assert_eq!(
            before.validator_manifest_sha256,
            after.validator_manifest_sha256
        );
    }
    let wire = include_bytes!("../../../tests/fixtures/golden_event.pb");
    let v1 = engram_core::event::SchemaAdmission::new(original)
        .unwrap()
        .decode(wire)
        .unwrap();
    let v2 = engram_core::event::SchemaAdmission::new(reviewed)
        .unwrap()
        .decode(wire)
        .unwrap();
    assert_eq!(v1.original_wire(), v2.original_wire());
    assert_eq!(
        v1.schema_receipt().schema_entry_sha256(),
        v2.schema_receipt().schema_entry_sha256()
    );
    assert_ne!(
        v1.schema_receipt().registry_snapshot_sha256(),
        v2.schema_receipt().registry_snapshot_sha256()
    );
}
