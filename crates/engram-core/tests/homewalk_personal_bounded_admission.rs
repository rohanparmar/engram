//! Synthetic public schema/source-command checks, without installed source authority.

use engram_core::event::SchemaAdmission;
use engram_core::homewalk_admission::{
    personal_b830c82_source_verification_schema_registrations,
    personal_bounded_source_verification_schema_registrations,
    personal_source_verification_schema_registrations,
};
use engram_core::homewalk_demo::ContractError;
use engram_core::homewalk_source_import::{
    decode_personal_b830c82_source_import_verification,
    decode_personal_bounded_source_import_verification, decode_personal_source_import_request,
    decode_personal_source_import_verification, decode_source_import_request,
};
use engram_core::proto::{EventEnvelope, HomewalkSourceImportRequest, HomewalkSourceVerification};
use prost::Message;
use serde_json::Value;

fn corpus() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-source-import.json"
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

fn assertion() -> HomewalkSourceVerification {
    let mut value =
        HomewalkSourceVerification::decode(bytes(&corpus()["assertion_hex"]).as_slice()).unwrap();
    value.contract_version = "engram.homewalk-source-verification/v7".into();
    value.native_profile = "homewalk-22ba9d8-personal-bounded-verification/v1".into();
    value
}

#[test]
fn bounded_registration_retains_exact_wire_and_uses_a_separate_validator_identity() {
    let current = personal_bounded_source_verification_schema_registrations();
    assert_eq!(current.len(), 1);
    assert_eq!(
        current[0].schema_version,
        "homewalk-source-verification-personal-bounded-22ba9d8-v1"
    );
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = "engram.homewalk.source.verification.recorded".into();
    event.schema_version = "homewalk-source-verification-personal-bounded-22ba9d8-v1".into();
    event.payload = Some(prost_types::Any {
        type_url: "type.googleapis.com/engram.v1.HomewalkSourceVerification".into(),
        value: assertion().encode_to_vec(),
    });
    let wire = event.encode_to_vec();
    assert_eq!(
        SchemaAdmission::new(current)
            .unwrap()
            .decode(&wire)
            .unwrap()
            .original_wire(),
        wire
    );
    for previous in [
        personal_source_verification_schema_registrations(),
        personal_b830c82_source_verification_schema_registrations(),
    ] {
        assert_eq!(current[0].descriptor_sha256, previous[0].descriptor_sha256);
        assert_ne!(
            current[0].validator_manifest_sha256,
            previous[0].validator_manifest_sha256
        );
        assert!(SchemaAdmission::new(previous)
            .unwrap()
            .decode(&wire)
            .is_err());
        let mut crossed = event.clone();
        crossed.schema_version = previous[0].schema_version.into();
        assert!(SchemaAdmission::new(previous)
            .unwrap()
            .decode(&crossed.encode_to_vec())
            .is_err());
    }
}

#[test]
fn bounded_source_assertion_correlates_only_with_its_exact_personal_command() {
    let wire = bytes(&corpus()["request_hex"]);
    let expected = decode_personal_source_import_request(&wire).unwrap();
    let value = assertion();
    assert_eq!(
        decode_personal_bounded_source_import_verification(&value.encode_to_vec(), &expected)
            .unwrap(),
        value
    );
    assert_eq!(expected.original_wire(), wire);
    for decode in [
        decode_personal_source_import_verification,
        decode_personal_b830c82_source_import_verification,
    ] {
        assert_eq!(
            decode(&value.encode_to_vec(), &expected),
            Err(ContractError::UnsupportedContract)
        );
    }
    let mut participant = HomewalkSourceImportRequest::decode(wire.as_slice()).unwrap();
    participant.contract_version = "engram.homewalk-source-import/v1".into();
    let participant = decode_source_import_request(&participant.encode_to_vec()).unwrap();
    assert_eq!(
        decode_personal_bounded_source_import_verification(&value.encode_to_vec(), &participant),
        Err(ContractError::UnsupportedContract)
    );
    let mut wrong_document = value.clone();
    wrong_document.documents[1].exact_sha256 = vec![b'x'; 32];
    assert_eq!(
        decode_personal_bounded_source_import_verification(
            &wrong_document.encode_to_vec(),
            &expected
        ),
        Err(ContractError::DigestConflict)
    );
    let mut wrong_revision = expected.request().clone();
    wrong_revision.imported_revision += 1;
    let other = decode_personal_source_import_request(&wrong_revision.encode_to_vec()).unwrap();
    assert_eq!(
        decode_personal_bounded_source_import_verification(&value.encode_to_vec(), &other),
        Err(ContractError::DigestConflict)
    );
}
