use engram_core::homewalk_operations::{decode_operation, decode_reply};
use engram_core::proto::{homewalk_operation, HomewalkEpisodeQuery, HomewalkOperation};
use prost::Message;

#[test]
fn episode_query_is_typed_bounded_and_does_not_accept_a_posted_narrative() {
    let id = [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 1].to_vec();
    let message = HomewalkOperation {
        contract_version: "engram.homewalk-operations/v2".into(),
        body: Some(homewalk_operation::Body::EpisodeQuery(
            HomewalkEpisodeQuery {
                episode_id: id.clone(),
            },
        )),
    };
    let decoded = decode_operation(&message.encode_to_vec()).unwrap();
    assert_eq!(decoded, message);
    let mut malformed = message.encode_to_vec();
    malformed.extend([0xa2, 0x06, 0x00]); // Unrecognized narrative field 100.
    assert!(decode_operation(&malformed).is_err());
}

#[test]
fn shared_operation_requests_responses_and_negatives() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/engram-core/fixtures/homewalk/v1/fixtures/operations.json"
    )))
    .unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let wire: Vec<u8> = case["wire_hex"]
            .as_str()
            .unwrap()
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(
            decode_operation(&wire).err().map(|error| error.to_string()),
            case["error"].as_str().map(str::to_owned),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn replies_bind_the_original_request_and_caller_scope() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/engram-core/fixtures/homewalk/v1/fixtures/operations.json"
    )))
    .unwrap();
    let bytes = |value: &serde_json::Value| -> Vec<u8> {
        value
            .as_str()
            .unwrap()
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    };
    for case in corpus["replies"].as_array().unwrap() {
        let scope =
            engram_core::proto::Scope::decode(bytes(&case["scope_hex"]).as_slice()).unwrap();
        let result = decode_reply(
            &bytes(&case["reply_hex"]),
            &bytes(&case["request_hex"]),
            &scope,
        );
        assert_eq!(
            result.err().map(|error| error.to_string()),
            case["error"].as_str().map(str::to_owned),
            "{}",
            case["name"]
        );
    }
}
