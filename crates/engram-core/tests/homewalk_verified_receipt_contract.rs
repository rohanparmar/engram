use engram_core::homewalk_demo::{decode_import_receipt, decode_import_request, ContractError};
use engram_core::homewalk_ingest::{
    decode_verified_import_receipt, decode_verified_import_request,
};
use engram_core::proto::Scope;
use prost::Message;

fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn independent_v2_receipts_bind_outer_request_scope_and_complete_effects() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/verified-responses.json"
    ))
    .unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let request_wire = unhex(
            case.get("request_wire_hex")
                .unwrap_or(&corpus["request_wire_hex"])
                .as_str()
                .unwrap(),
        );
        let expected = decode_verified_import_request(&request_wire).unwrap();
        let scope = Scope::decode(
            unhex(
                case.get("scope_wire_hex")
                    .unwrap_or(&corpus["scope_wire_hex"])
                    .as_str()
                    .unwrap(),
            )
            .as_slice(),
        )
        .unwrap();
        let wire = unhex(case["wire_hex"].as_str().unwrap());
        let result = decode_verified_import_receipt(&wire, &expected, &scope);
        if let Some(error) = case["error"].as_str() {
            assert_eq!(result.unwrap_err().to_string(), error, "{}", case["name"]);
        } else {
            result.unwrap();
            let inner = decode_import_request(
                &expected
                    .request()
                    .import_request
                    .as_ref()
                    .unwrap()
                    .encode_to_vec(),
            )
            .unwrap();
            assert_eq!(
                decode_import_receipt(&wire, &inner, &scope),
                Err(ContractError::UnsupportedContract),
                "v1 must not accept {}",
                case["name"]
            );
        }
    }
}
