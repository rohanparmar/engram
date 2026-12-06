//! Synthetic profile-isolation checks; not producer acceptance or source authority.

use engram_core::event::{SchemaAdmission, DEFAULT_PAYLOAD_RESOURCE_LIMITS};
use engram_core::homewalk_admission::{
    aa9_source_verification_schema_registrations, app_source_verification_schema_registrations,
    source_schema_registrations, source_verification_schema_registration,
};
use engram_core::homewalk_ingest::{
    decode_aa9_source_verification, decode_app_source_verification, decode_source_verification,
};
use engram_core::homewalk_review_inputs::reviewed_source_schema_registrations;
use engram_core::proto::{EventEnvelope, HomewalkSourceVerification};
use prost::Message;

fn verification() -> HomewalkSourceVerification {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    let value = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["kind"] == "verification" && case["name"] == "golden")
        .unwrap()["wire_hex"]
        .as_str()
        .unwrap();
    let bytes = value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect::<Vec<_>>();
    HomewalkSourceVerification::decode(bytes.as_slice()).unwrap()
}

#[test]
fn app_2271d48_requires_its_exact_unsigned_pair_without_widening_older_profiles() {
    use engram_core::homewalk_ingest::decode_app_2271d48_source_verification;
    let mut value = verification();
    value.contract_version = "engram.homewalk-source-verification/v4".into();
    value.native_profile = "homewalk-2271d48-app-verification/v1".into();
    value.authentication = 1;
    let wire = value.encode_to_vec();
    assert_eq!(
        decode_app_2271d48_source_verification(&wire).unwrap(),
        value
    );
    assert!(decode_source_verification(&wire).is_err());
    assert!(decode_aa9_source_verification(&wire).is_err());
    assert!(decode_app_source_verification(&wire).is_err());
    for field in 0..5 {
        let mut changed = value.clone();
        match field {
            0 => changed.contract_version = "engram.homewalk-source-verification/v3".into(),
            1 => changed.native_profile = "homewalk-8f16d1b-app-verification/v1".into(),
            2 => changed.authentication = 2,
            3 => {
                changed.documents.pop().unwrap();
            }
            _ => changed.archive_byte_count = 0,
        }
        assert!(decode_app_2271d48_source_verification(&changed.encode_to_vec()).is_err());
    }
    assert!(decode_app_2271d48_source_verification(&verification().encode_to_vec()).is_err());
    let mut unknown = wire;
    unknown.extend([0xa2, 0x06, 0x00]);
    assert!(decode_app_2271d48_source_verification(&unknown).is_err());
}

#[test]
fn app_2271d48_registration_preserves_original_wire_and_previous_registry_identities() {
    use engram_core::homewalk_admission::app_2271d48_source_verification_schema_registrations;
    let registry = app_2271d48_source_verification_schema_registrations();
    assert_eq!(registry.len(), 1);
    let new = registry[0];
    let old = app_source_verification_schema_registrations()[0];
    assert_eq!(
        new.schema_version,
        "homewalk-source-verification-2271d48-v1"
    );
    assert_eq!(new.event_type, old.event_type);
    assert_eq!(new.payload_type_url, old.payload_type_url);
    assert_eq!(new.descriptor_sha256, old.descriptor_sha256);
    assert_ne!(new.validator_manifest_sha256, old.validator_manifest_sha256);
    let mut value = verification();
    value.contract_version = "engram.homewalk-source-verification/v4".into();
    value.native_profile = "homewalk-2271d48-app-verification/v1".into();
    value.authentication = 1;
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = new.event_type.into();
    event.schema_version = new.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: new.payload_type_url.into(),
        value: value.encode_to_vec(),
    });
    let envelope = event.encode_to_vec();
    let admission = SchemaAdmission::new(registry).unwrap();
    assert_eq!(
        admission.decode(&envelope).unwrap().original_wire(),
        envelope
    );
    for previous in [
        source_schema_registrations(),
        reviewed_source_schema_registrations(),
        aa9_source_verification_schema_registrations(),
        app_source_verification_schema_registrations(),
    ] {
        assert!(SchemaAdmission::new(previous)
            .unwrap()
            .decode(&envelope)
            .is_err());
    }
    event.schema_version = old.schema_version.into();
    assert!(admission.decode(&event.encode_to_vec()).is_err());
    assert!(
        SchemaAdmission::new(app_source_verification_schema_registrations())
            .unwrap()
            .decode(&event.encode_to_vec())
            .is_err()
    );
}

#[test]
fn aa9_profile_is_explicit_and_preserves_old_registry_acceptance() {
    let old = source_verification_schema_registration();
    let registry = aa9_source_verification_schema_registrations();
    assert_eq!(registry.len(), 1);
    let new = registry[0];
    assert_eq!(old.event_type, new.event_type);
    assert_eq!(old.payload_type_url, new.payload_type_url);
    assert_eq!(old.descriptor_sha256, new.descriptor_sha256);
    assert_ne!(old.validator_manifest_sha256, new.validator_manifest_sha256);
    assert_eq!(
        new.schema_version,
        "homewalk-source-verification-aa9aad6-v1"
    );
    assert_eq!(source_schema_registrations().len(), 5);
    assert_eq!(reviewed_source_schema_registrations().len(), 9);

    let mut value = verification();
    let original = value.encode_to_vec();
    assert!(decode_source_verification(&original).is_ok());
    assert!(decode_aa9_source_verification(&original).is_err());
    value.contract_version = "engram.homewalk-source-verification/v2".into();
    value.native_profile = "homewalk-aa9aad6-native-verification/v1".into();
    let wire = value.encode_to_vec();
    assert!(decode_source_verification(&wire).is_err());
    assert!(decode_aa9_source_verification(&wire).is_ok());
    assert!((old.validator)(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    assert!((new.validator)(&wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_ok());

    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = new.event_type.into();
    event.schema_version = new.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: new.payload_type_url.into(),
        value: wire,
    });
    let envelope = event.encode_to_vec();
    let checked = SchemaAdmission::new(registry)
        .unwrap()
        .decode(&envelope)
        .unwrap();
    assert_eq!(checked.original_wire(), envelope);
    for previous in [
        source_schema_registrations(),
        reviewed_source_schema_registrations(),
    ] {
        assert!(SchemaAdmission::new(previous)
            .unwrap()
            .decode(&envelope)
            .is_err());
    }
    event.schema_version = old.schema_version.into();
    assert!(SchemaAdmission::new(registry)
        .unwrap()
        .decode(&event.encode_to_vec())
        .is_err());
}

#[test]
fn aa9_does_not_relax_native_shape_or_profile_pairing() {
    let mut value = verification();
    value.contract_version = "engram.homewalk-source-verification/v2".into();
    value.native_profile = "homewalk-aa9aad6-native-verification/v1".into();
    for field in 0..5 {
        let mut changed = value.clone();
        match field {
            0 => changed.contract_version = "engram.homewalk-source-verification/v1".into(),
            1 => changed.native_profile = "homewalk-fceb11b-native-verification/v1".into(),
            2 => changed.documents.pop().map(|_| ()).unwrap(),
            3 => changed.archive_byte_count = 0,
            _ => changed.verified_aspects.pop().map(|_| ()).unwrap(),
        }
        assert!(decode_aa9_source_verification(&changed.encode_to_vec()).is_err());
    }
    let mut unknown = value.encode_to_vec();
    unknown.extend([0xa2, 0x06, 0x00]);
    assert!(decode_aa9_source_verification(&unknown).is_err());
}

#[test]
fn app_profile_requires_its_exact_registration_and_preserves_previous_receipts() {
    let registry = app_source_verification_schema_registrations();
    assert_eq!(registry.len(), 1);
    let app = registry[0];
    let original = source_verification_schema_registration();
    let aa9 = aa9_source_verification_schema_registrations()[0];
    assert_eq!(
        app.schema_version,
        "homewalk-source-verification-8f16d1b-v1"
    );
    assert_eq!(app.event_type, original.event_type);
    assert_eq!(app.payload_type_url, original.payload_type_url);
    assert_eq!(app.descriptor_sha256, original.descriptor_sha256);
    assert_ne!(
        app.validator_manifest_sha256,
        original.validator_manifest_sha256
    );
    assert_ne!(app.validator_manifest_sha256, aa9.validator_manifest_sha256);
    let mut value = verification();
    value.contract_version = "engram.homewalk-source-verification/v3".into();
    value.native_profile = "homewalk-8f16d1b-app-verification/v1".into();
    value.authentication = 1; // Native NOT_CONFIGURED; installed export provenance is separate.
    let wire = value.encode_to_vec();
    assert!(decode_app_source_verification(&wire).is_ok());
    assert!(decode_source_verification(&wire).is_err());
    assert!(decode_aa9_source_verification(&wire).is_err());
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = app.event_type.into();
    event.schema_version = app.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: app.payload_type_url.into(),
        value: wire,
    });
    let envelope = event.encode_to_vec();
    let checked = SchemaAdmission::new(registry)
        .unwrap()
        .decode(&envelope)
        .unwrap();
    assert_eq!(checked.original_wire(), envelope);
    for old in [
        source_schema_registrations(),
        reviewed_source_schema_registrations(),
        aa9_source_verification_schema_registrations(),
    ] {
        assert!(SchemaAdmission::new(old)
            .unwrap()
            .decode(&envelope)
            .is_err());
    }
    for schema in [original.schema_version, aa9.schema_version] {
        event.schema_version = schema.into();
        assert!(SchemaAdmission::new(registry)
            .unwrap()
            .decode(&event.encode_to_vec())
            .is_err());
    }
}

#[test]
fn app_profile_refuses_hmac_or_incomplete_and_mixed_native_assertions() {
    let mut value = verification();
    value.contract_version = "engram.homewalk-source-verification/v3".into();
    value.native_profile = "homewalk-8f16d1b-app-verification/v1".into();
    value.authentication = 1;
    for field in 0..6 {
        let mut changed = value.clone();
        match field {
            0 => changed.contract_version = "engram.homewalk-source-verification/v2".into(),
            1 => changed.native_profile = "homewalk-aa9aad6-native-verification/v1".into(),
            2 => {
                changed.documents.pop().unwrap();
            }
            3 => changed.archive_byte_count = 0,
            4 => {
                changed.verified_aspects.pop().unwrap();
            }
            _ => changed.authentication = 2,
        }
        assert!(decode_app_source_verification(&changed.encode_to_vec()).is_err());
    }
    let mut unknown = value.encode_to_vec();
    unknown.extend([0xa2, 0x06, 0x00]);
    assert!(decode_app_source_verification(&unknown).is_err());
    assert!(decode_app_source_verification(&verification().encode_to_vec()).is_err());
}
