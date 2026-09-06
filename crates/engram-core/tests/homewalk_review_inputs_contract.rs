use engram_core::homewalk_review_inputs::decode_observed_identity_declaration;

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
        "../../../specs/homewalk-demo/v1/fixtures/review-inputs.json"
    ))
    .unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let wire = unhex(case["wire_hex"].as_str().unwrap());
        let result = decode_observed_identity_declaration(&wire);
        if let Some(error) = case["error"].as_str() {
            assert_eq!(result.unwrap_err().to_string(), error, "{}", case["name"]);
        } else {
            let value = result.unwrap();
            assert_eq!(value.external_identity_id, "object-1");
        }
    }
}
