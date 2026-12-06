use engram_core::model_binding::{decode_model_binding, BINDING_VERSION};
use engram_core::proto::{HomewalkModelBinding, ModelCapability, ModelManifest, PrivacyClass};
use prost::Message;
use sha2::{Digest, Sha256};

#[test]
fn independent_python_corpus_preserves_exact_manifest_identity_and_denies_negatives() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/model-bindings.json"
    ))
    .unwrap();
    let unhex = |text: &str| {
        text.as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect::<Vec<u8>>()
    };
    for case in corpus["cases"].as_array().unwrap() {
        let wire = unhex(case["wire_hex"].as_str().unwrap());
        match decode_model_binding(&wire) {
            Ok(value) => {
                assert!(case["error"].is_null(), "{}", case["name"]);
                assert_eq!(
                    Sha256::digest(value.manifest.unwrap().encode_to_vec()).as_slice(),
                    unhex(case["manifest_wire_sha256"].as_str().unwrap())
                );
            }
            Err(error) => assert_eq!(
                serde_json::json!(error.to_string()),
                case["error"],
                "{}",
                case["name"]
            ),
        }
    }
}

fn id(last: u8) -> Vec<u8> {
    let mut id = vec![0; 16];
    id[6] = 0x70;
    id[8] = 0x80;
    id[15] = last;
    id
}

fn binding() -> HomewalkModelBinding {
    HomewalkModelBinding {
        contract_version: BINDING_VERSION.into(),
        manifest: Some(ModelManifest {
            model_id: id(1),
            version: "synthetic-fixture-v1".into(),
            provider: "synthetic-test-only".into(),
            capabilities: vec![ModelCapability::ClaimProposal as i32],
            modalities: vec!["image".into()],
            serving_protocol: "recorded-fixture".into(),
            structured_output_supported: true,
            allowed_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
            license: "NOASSERTION-test-metadata-only".into(),
            weight_location: "fixture:non-executable".into(),
            allowed_roles: vec!["proposer".into()],
            content_hash: vec![7; 32],
            ..ModelManifest::default()
        }),
        proposing_actor_id: id(2),
    }
}

#[test]
fn binding_rejects_unknown_or_non_proposal_capabilities_and_opaque_metadata() {
    for capabilities in [
        vec![],
        vec![999],
        vec![ModelCapability::VerificationPlanning as i32],
    ] {
        let mut value = binding();
        value.manifest.as_mut().unwrap().capabilities = capabilities;
        assert!(decode_model_binding(&value.encode_to_vec()).is_err());
    }
    let mut value = binding();
    value.manifest.as_mut().unwrap().context_limits = Some(prost_types::Struct::default());
    assert!(decode_model_binding(&value.encode_to_vec()).is_err());
    let mut wire = binding().encode_to_vec();
    wire.extend([0x20, 1]);
    assert!(decode_model_binding(&wire).is_err());
}

#[test]
fn schema_bounds_nested_and_packed_fields_before_decode() {
    use engram_core::event::{PayloadResource, PayloadResourceLimits, PayloadValidationError};
    let registration = engram_core::model_binding::model_binding_schema_registration();
    let validate = registration.validator;
    let wire = binding().encode_to_vec();
    let defaults = PayloadResourceLimits {
        max_nesting_depth: 32,
        max_collection_items: 4096,
    };
    assert!(validate(&wire, defaults).is_ok());
    assert!(matches!(
        validate(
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
        validate(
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
    // A packed field is one tag but many allocated enum items without preflight.
    let packed = [0x12, 0x0a, 0x22, 0x08, 1, 1, 1, 1, 1, 1, 1, 1];
    assert!(matches!(
        validate(
            &packed,
            PayloadResourceLimits {
                max_nesting_depth: 32,
                max_collection_items: 4
            }
        ),
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            ..
        })
    ));
    // The Struct tag is rejected without visiting a recursively expanding value.
    assert!(matches!(
        validate(&[0x12, 2, 0x32, 0], defaults),
        Err(PayloadValidationError::SchemaViolation(_))
    ));
}

#[test]
fn binding_retains_exact_manifest_identity_without_claiming_activation() {
    let binding = binding();
    let bytes = binding.encode_to_vec();
    let decoded = decode_model_binding(&bytes).unwrap();
    assert_eq!(decoded, binding);
    assert_eq!(decoded.manifest.unwrap().allowed_roles, ["proposer"]);
}
