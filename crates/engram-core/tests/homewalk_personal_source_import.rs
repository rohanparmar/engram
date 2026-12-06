//! Synthetic independent wire through explicit personal public contract decoders.

use engram_core::homewalk_demo::ContractError;
use engram_core::homewalk_source_import::{
    decode_app_2271d48_source_import_verification, decode_app_source_import_verification,
    decode_personal_source_import_receipt, decode_personal_source_import_request,
    decode_personal_source_import_verification, decode_source_import_receipt,
    decode_source_import_request, decode_source_import_verification,
};
use engram_core::proto::{
    HomewalkSourceImportPhase, HomewalkSourceImportReceipt, HomewalkSourceImportRequest,
    HomewalkSourceVerification, Scope,
};
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn corpus() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-source-import.json"
    ))
    .unwrap()
}

#[test]
fn a_personal_command_cannot_reinterpret_a_participant_assertion_or_receipt() {
    type Decoder = fn(
        &[u8],
        &engram_core::homewalk_source_import::ValidatedSourceImportRequest,
    ) -> Result<HomewalkSourceVerification, ContractError>;
    let previous: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/source-import.json"
    ))
    .unwrap();
    let old_wire = bytes(&previous["request_hex"]);
    assert!(decode_personal_source_import_request(&old_wire).is_err());
    let old = decode_source_import_request(&old_wire).unwrap();
    let mut command = old.request().clone();
    command.contract_version = "engram.homewalk-source-import/v2".into();
    let personal = decode_personal_source_import_request(&command.encode_to_vec()).unwrap();
    let original = bytes(&previous["assertions"][0]["wire_hex"]);
    for (version, profile, decode) in [
        (
            "v2",
            "homewalk-aa9aad6-native-verification/v1",
            decode_source_import_verification as Decoder,
        ),
        (
            "v3",
            "homewalk-8f16d1b-app-verification/v1",
            decode_app_source_import_verification,
        ),
        (
            "v4",
            "homewalk-2271d48-app-verification/v1",
            decode_app_2271d48_source_import_verification,
        ),
    ] {
        let mut source = HomewalkSourceVerification::decode(original.as_slice()).unwrap();
        source.contract_version = format!("engram.homewalk-source-verification/{version}");
        source.native_profile = profile.into();
        let wire = source.encode_to_vec();
        assert!(decode(&wire, &old).is_ok());
        assert_eq!(
            decode(&wire, &personal),
            Err(ContractError::UnsupportedContract)
        );
    }
    let fixture = corpus();
    let mut old_command =
        HomewalkSourceImportRequest::decode(bytes(&fixture["request_hex"]).as_slice()).unwrap();
    old_command.contract_version = "engram.homewalk-source-import/v1".into();
    let old = decode_source_import_request(&old_command.encode_to_vec()).unwrap();
    assert_eq!(
        decode_personal_source_import_verification(&bytes(&fixture["assertion_hex"]), &old),
        Err(ContractError::UnsupportedContract),
    );
    let scope = Scope::decode(bytes(&fixture["scope_hex"]).as_slice()).unwrap();
    assert_eq!(
        decode_personal_source_import_receipt(&bytes(&fixture["receipt_hex"]), &old, &scope),
        Err(ContractError::UnsupportedContract),
    );
}

#[test]
fn personal_receipts_preserve_exact_domains_scope_and_nonsemantic_lifecycle() {
    let fixture = corpus();
    let request = decode_personal_source_import_request(&bytes(&fixture["request_hex"])).unwrap();
    let scope = Scope::decode(bytes(&fixture["scope_hex"]).as_slice()).unwrap();
    let original = bytes(&fixture["receipt_hex"]);
    let receipt = HomewalkSourceImportReceipt::decode(original.as_slice()).unwrap();
    assert!(request.decode_receipt(&original, &scope).is_ok());
    for domain in [
        b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V1\0".as_slice(),
        b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V2\0".as_slice(),
        b"".as_slice(),
    ] {
        let mut changed = receipt.clone();
        changed.receipt_sha256.clear();
        let mut digest = Sha256::new();
        digest.update(domain);
        digest.update(changed.encode_to_vec());
        changed.receipt_sha256 = digest.finalize().to_vec();
        assert_eq!(
            request.decode_receipt(&changed.encode_to_vec(), &scope),
            Err(ContractError::DigestConflict)
        );
    }
    for phase in [0, 4, 5, 8, i32::MAX] {
        let mut changed = receipt.clone();
        changed.phase = phase;
        changed.receipt_sha256.clear();
        let mut digest = Sha256::new();
        digest.update(b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V2\0");
        digest.update(changed.encode_to_vec());
        changed.receipt_sha256 = digest.finalize().to_vec();
        assert_eq!(
            request.decode_receipt(&changed.encode_to_vec(), &scope),
            Err(ContractError::InvalidArgument)
        );
    }
    for extra in [[0x32, 0], [0x3a, 0], [0x42, 0], [0xa0, 6]] {
        let mut changed = original.clone();
        changed.extend_from_slice(&extra);
        assert!(request.decode_receipt(&changed, &scope).is_err());
    }
    let mut other_scope = scope.clone();
    other_scope.purpose = "another-purpose".into();
    assert!(request.decode_receipt(&original, &other_scope).is_err());
    let mut changed = request.request().clone();
    changed.imported_revision += 1;
    let different = decode_personal_source_import_request(&changed.encode_to_vec()).unwrap();
    assert!(different.decode_receipt(&original, &scope).is_err());
    assert!(decode_personal_source_import_verification(
        &bytes(&fixture["assertion_hex"]),
        &different
    )
    .is_err());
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
fn personal_source_import_has_explicit_intent_and_domain_separated_receipt() {
    let fixture = corpus();
    let wire = bytes(&fixture["request_hex"]);
    let request = decode_personal_source_import_request(&wire).unwrap();
    assert!(decode_source_import_request(&wire).is_err());
    assert_eq!(request.original_wire(), wire);
    assert_eq!(
        request.request_sha256().as_slice(),
        bytes(&fixture["request_sha256"])
    );
    let assertion =
        decode_personal_source_import_verification(&bytes(&fixture["assertion_hex"]), &request)
            .unwrap();
    assert_eq!(assertion.documents.len(), 11);
    let scope = Scope::decode(bytes(&fixture["scope_hex"]).as_slice()).unwrap();
    let receipt_wire = bytes(&fixture["receipt_hex"]);
    let receipt = decode_personal_source_import_receipt(&receipt_wire, &request, &scope).unwrap();
    assert_eq!(
        receipt.phase,
        HomewalkSourceImportPhase::SourceVerified as i32
    );
    assert!(decode_source_import_receipt(&receipt_wire, &request, &scope).is_err());
}
