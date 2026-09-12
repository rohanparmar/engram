//! Independent wire corpus: shape/correlation only, never source trust.

use engram_core::homewalk_source_import::{
    decode_source_import_receipt, decode_source_import_request, decode_source_import_verification,
};
use engram_core::proto::Scope;
use prost::Message;
use serde_json::Value;

fn corpus() -> Value {
    serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/source-import.json"
    ))
    .unwrap()
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn independent_source_commands_retain_exact_intent_without_model_inputs() {
    for case in corpus()["requests"].as_array().unwrap() {
        let wire = bytes(&case["wire_hex"]);
        match decode_source_import_request(&wire) {
            Ok(request) => {
                assert!(case["error"].is_null(), "{}", case["name"]);
                assert_eq!(request.original_wire(), wire);
                assert_eq!(
                    request.request_sha256().as_slice(),
                    bytes(&case["request_sha256"])
                );
            }
            Err(error) => assert_eq!(error.to_string(), case["error"], "{}", case["name"]),
        }
    }
}

#[test]
fn source_assertion_requires_exact_members_documents_and_request_identity() {
    for case in corpus()["assertions"].as_array().unwrap() {
        let request = decode_source_import_request(&bytes(&case["request_hex"])).unwrap();
        match decode_source_import_verification(&bytes(&case["wire_hex"]), &request) {
            Ok(_) => assert!(case["error"].is_null(), "{}", case["name"]),
            Err(error) => assert_eq!(error.to_string(), case["error"], "{}", case["name"]),
        }
    }
}

#[test]
fn source_receipt_cannot_advertise_complete_or_semantic_effects() {
    let all = corpus();
    let request = decode_source_import_request(&bytes(&all["request_hex"])).unwrap();
    let scope = Scope::decode(bytes(&all["scope_hex"]).as_slice()).unwrap();
    for case in all["receipts"].as_array().unwrap() {
        match decode_source_import_receipt(&bytes(&case["wire_hex"]), &request, &scope) {
            Ok(_) => assert!(case["error"].is_null(), "{}", case["name"]),
            Err(error) => assert_eq!(error.to_string(), case["error"], "{}", case["name"]),
        }
    }
}
