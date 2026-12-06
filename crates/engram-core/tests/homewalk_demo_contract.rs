use engram_core::homewalk_demo::{
    decode_import_receipt, decode_import_request, decode_review_receipt, ContractError,
    MAX_COMMAND_BYTES,
};
use engram_core::proto::{
    HomewalkImportRequest, HomewalkReviewDecision, HomewalkReviewReceipt, HomewalkSourceSelection,
};
use prost::Message;
use serde::Deserialize;

fn uuid(last: u8) -> Vec<u8> {
    let mut bytes = vec![0; 16];
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    bytes[15] = last;
    bytes
}

fn request() -> HomewalkImportRequest {
    HomewalkImportRequest {
        contract_version: "engram.homewalk-import/v1".into(),
        source_session_id: "hw:v2:session:synthetic-home".into(),
        source_package_sha256: vec![0x11; 32],
        source_manifest_sha256: vec![0x22; 32],
        source_event_ids: vec![uuid(1)],
        source_evidence: vec![HomewalkSourceSelection {
            event_id: uuid(1),
            evidence_ref_ordinal: Some(0),
        }],
        reviewed_candidate_batch_sha256: vec![0x33; 32],
        review_receipt_event_ids: vec![uuid(2)],
        external_identity_mapping_version: "engram.homewalk-identity/v1".into(),
        imported_revision: 1,
    }
}

#[test]
fn stage_receipt_binds_exact_request_scope_and_hash_without_claiming_completion() {
    use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt, PrivacyClass, Scope};
    use sha2::{Digest, Sha256};
    let request = decode_import_request(&request().encode_to_vec()).unwrap();
    let scope = Scope {
        tenant_id: uuid(10),
        site_id: uuid(11),
        purpose: "fixture-contract".into(),
        privacy_class: PrivacyClass::SiteInternal.into(),
        ..Default::default()
    };
    let mut receipt = HomewalkImportReceipt {
        contract_version: "engram.homewalk-import/v1".into(),
        import_id: uuid(12),
        phase: HomewalkImportPhase::Started.into(),
        source_package_sha256: vec![0x11; 32],
        request_sha256: request.request_sha256().to_vec(),
        scope: Some(scope.clone()),
        receipt_revision: 1,
        ..Default::default()
    };
    receipt.receipt_sha256 = Sha256::digest(
        [
            b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V1\0".as_slice(),
            &receipt.encode_to_vec(),
        ]
        .concat(),
    )
    .to_vec();
    let decoded = decode_import_receipt(&receipt.encode_to_vec(), &request, &scope).unwrap();
    assert_eq!(decoded.phase, HomewalkImportPhase::Started as i32);
    receipt.receipt_sha256[0] ^= 1;
    assert_eq!(
        decode_import_receipt(&receipt.encode_to_vec(), &request, &scope),
        Err(ContractError::DigestConflict)
    );
}

#[test]
fn import_preserves_opaque_session_and_present_zero_evidence_ordinal() {
    let wire = request().encode_to_vec();
    let accepted = decode_import_request(&wire).unwrap();
    assert_eq!(
        accepted.request().source_session_id,
        "hw:v2:session:synthetic-home"
    );
    assert_eq!(
        accepted.request().source_evidence[0].evidence_ref_ordinal,
        Some(0)
    );
    assert_eq!(accepted.original_wire(), wire);
}

#[test]
fn review_binds_candidate_source_and_explicit_unresolved_without_granting_authority() {
    let review = HomewalkReviewReceipt {
        contract_version: "engram.homewalk-review/v1".into(),
        source_session_id: request().source_session_id,
        source_package_sha256: vec![0x11; 32],
        reviewed_candidate_batch_sha256: vec![0x33; 32],
        candidate_sha256: vec![0x44; 32],
        external_candidate_id: "hw:v2:candidate:blue-mug".into(),
        imported_revision: 1,
        source_evidence: request().source_evidence,
        decision: HomewalkReviewDecision::Unresolved.into(),
        alternative_entity_ids: vec![uuid(3), uuid(4)],
        ..Default::default()
    };
    let decoded = decode_review_receipt(&review.encode_to_vec()).unwrap();
    assert_eq!(decoded.decision, HomewalkReviewDecision::Unresolved as i32);
    assert!(decoded.target_entity_id.is_empty());
    assert_eq!(decoded.candidate_sha256, vec![0x44; 32]);
}

#[derive(Deserialize)]
struct Corpus {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    kind: String,
    wire_hex: String,
    error: Option<String>,
    request_sha256: Option<String>,
}

fn cases() -> Vec<Case> {
    serde_json::from_str::<Corpus>(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/engram-core/fixtures/homewalk/v1/fixtures/commands.json"
    )))
    .unwrap()
    .cases
}

#[test]
fn response_corpus_rejects_incomplete_effects_even_with_a_valid_receipt_hash() {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/engram-core/fixtures/homewalk/v1/fixtures/responses.json"
    )))
    .unwrap();
    let request =
        decode_import_request(&unhex(corpus["request_wire_hex"].as_str().unwrap())).unwrap();
    let scope = engram_core::proto::Scope::decode(
        unhex(corpus["scope_wire_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let case_scope = case["scope_wire_hex"]
            .as_str()
            .map(|wire| engram_core::proto::Scope::decode(unhex(wire).as_slice()).unwrap());
        let result = decode_import_receipt(
            &unhex(case["wire_hex"].as_str().unwrap()),
            &request,
            case_scope.as_ref().unwrap_or(&scope),
        );
        assert_eq!(
            result.err().map(|error| error.to_string()),
            case["error"].as_str().map(str::to_owned),
            "{}",
            case["name"]
        );
    }
}

fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn shared_positive_and_negative_bytes_match_the_closed_rust_consumer() {
    for case in cases() {
        let wire = unhex(&case.wire_hex);
        let result = match case.kind.as_str() {
            "import" => decode_import_request(&wire).map(|value| {
                assert_eq!(value.original_wire(), wire, "{}", case.name);
                if let Some(digest) = &case.request_sha256 {
                    assert_eq!(
                        value.request_sha256().as_slice(),
                        unhex(digest),
                        "{}",
                        case.name
                    );
                }
                if case.name == "golden" {
                    assert_eq!(wire, request().encode_to_vec());
                }
            }),
            "review" => decode_review_receipt(&wire).map(|_| ()),
            _ => panic!("unknown fixture kind"),
        };
        assert_eq!(
            result.err().map(|error| error.to_string()),
            case.error,
            "{}:{}",
            case.kind,
            case.name
        );
    }
}

#[test]
fn changed_content_under_same_logical_key_conflicts_even_with_new_source_digest() {
    let original = decode_import_request(&request().encode_to_vec()).unwrap();
    let retry = decode_import_request(original.original_wire()).unwrap();
    retry.reconcile_digest(original.request_sha256()).unwrap();
    let changed = cases()
        .into_iter()
        .find(|case| case.name == "changed_package")
        .unwrap();
    let changed = decode_import_request(&unhex(&changed.wire_hex)).unwrap();
    assert_eq!(
        changed.reconcile_digest(original.request_sha256()),
        Err(ContractError::DigestConflict)
    );
}

#[test]
fn oversized_commands_are_rejected_before_decode() {
    let oversized = vec![0; MAX_COMMAND_BYTES + 1];
    assert_eq!(
        decode_import_request(&oversized).unwrap_err(),
        ContractError::InvalidArgument
    );
    assert_eq!(
        decode_review_receipt(&oversized).unwrap_err(),
        ContractError::InvalidArgument
    );
}

#[test]
fn validated_command_debug_does_not_echo_source_or_private_wire() {
    let accepted = decode_import_request(&request().encode_to_vec()).unwrap();
    let debug = format!("{accepted:?}");
    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains("synthetic-home"));
}

#[test]
fn existing_event_integrity_and_opaque_relay_remain_separate_from_closed_commands() {
    use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
    use engram_core::signature::{verify, KeyValidity, VerificationKeyRecord};
    let fixture_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let key = ed25519_dalek::VerifyingKey::from_bytes(
        &unhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
            .try_into()
            .unwrap(),
    )
    .unwrap();
    let key = VerificationKeyRecord::new(
        &key,
        KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
    );
    let registry = [evidence_object_schema_registration()];
    let wire = std::fs::read(fixture_dir.join("golden_event.pb")).unwrap();
    verify(decode_and_validate(&wire, &registry).unwrap(), &key).unwrap();
    assert!(decode_import_request(&wire).is_err());
    for name in [
        "golden_event_unknown_top_level.pb",
        "golden_event_unknown_nested.pb",
    ] {
        let wire = std::fs::read(fixture_dir.join(name)).unwrap();
        let event = decode_and_validate(&wire, &registry).unwrap();
        assert_eq!(
            event.original_wire(),
            wire,
            "opaque forwarding retains unknown bytes"
        );
        assert!(
            verify(event, &key).is_err(),
            "an uncomprehended wire is not re-signed or admitted"
        );
    }
    for name in [
        "golden_event_tampered_signature.pb",
        "golden_event_tampered_payload.pb",
    ] {
        let wire = std::fs::read(fixture_dir.join(name)).unwrap();
        assert!(verify(decode_and_validate(&wire, &registry).unwrap(), &key).is_err());
    }
    let mut event = engram_core::proto::EventEnvelope::decode(wire.as_slice()).unwrap();
    event.schema_version = "unknown/v99".into();
    assert!(decode_and_validate(&event.encode_to_vec(), &registry).is_err());
    let wrong_schema = std::fs::read(fixture_dir.join("golden_event_wrong_any_type.pb")).unwrap();
    assert!(decode_and_validate(&wrong_schema, &registry).is_err());
}
