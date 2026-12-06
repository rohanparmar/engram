use engram_core::homewalk_ingest::{
    decode_aa9_source_verification, decode_app_2271d48_source_verification,
    decode_app_source_verification, decode_personal_b830c82_source_verification,
    decode_personal_source_verification, decode_source_verification,
};
use engram_core::proto::HomewalkSourceVerification;
use prost::Message;

// Engram-authored synthetic assertion shape. Reusing an existing signed-selector
// vector does not attest to personal capture, execution, ownership or permission.
fn assertion() -> HomewalkSourceVerification {
    let mut value = HomewalkSourceVerification::decode(
        include_bytes!(
            "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/app-source-2271d48/synthetic-assertion.binpb"
        )
        .as_slice(),
    )
    .unwrap();
    value.contract_version = "engram.homewalk-source-verification/v5".into();
    value.native_profile = "homewalk-3def75f-personal-verification/v1".into();
    value.documents[8].role = 11;
    value.documents[9].role = 12;
    let mut privacy_export = value.documents[9].clone();
    privacy_export.role = 13;
    privacy_export.source.as_mut().unwrap().event_id =
        vec![0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 3, 132];
    value.documents.push(privacy_export);
    value
}

#[test]
fn personal_assertion_requires_its_explicit_pair_and_document_roles() {
    let value = assertion();
    assert_eq!(
        decode_personal_source_verification(&value.encode_to_vec()).unwrap(),
        value
    );
}

#[test]
fn personal_assertion_closes_roles_unsigned_mode_and_independent_source_selectors() {
    let value = assertion();
    for index in 0..value.documents.len() {
        let mut changed = value.clone();
        changed.documents.remove(index);
        assert!(decode_personal_source_verification(&changed.encode_to_vec()).is_err());
        for role in [0, 9, 10, 14] {
            let mut changed = value.clone();
            changed.documents[index].role = role;
            assert!(decode_personal_source_verification(&changed.encode_to_vec()).is_err());
        }
    }
    let mut reordered = value.clone();
    reordered.documents.swap(9, 10);
    assert!(decode_personal_source_verification(&reordered.encode_to_vec()).is_err());
    let mut duplicate = value.clone();
    duplicate.documents[10].source = duplicate.documents[9].source.clone();
    assert!(decode_personal_source_verification(&duplicate.encode_to_vec()).is_err());
    for authentication in [0, 2, 3] {
        let mut changed = value.clone();
        changed.authentication = authentication;
        assert!(decode_personal_source_verification(&changed.encode_to_vec()).is_err());
    }
    for (version, profile) in [
        ("v1", "homewalk-fceb11b-native-verification/v1"),
        ("v2", "homewalk-aa9aad6-native-verification/v1"),
        ("v3", "homewalk-8f16d1b-app-verification/v1"),
        ("v4", "homewalk-2271d48-app-verification/v1"),
    ] {
        let mut changed = value.clone();
        changed.contract_version = format!("engram.homewalk-source-verification/{version}");
        assert!(decode_personal_source_verification(&changed.encode_to_vec()).is_err());
        changed = value.clone();
        changed.native_profile = profile.into();
        assert!(decode_personal_source_verification(&changed.encode_to_vec()).is_err());
    }
}

#[test]
fn participant_decoders_never_inherit_personal_document_meanings() {
    let personal = assertion().encode_to_vec();
    for decoder in [
        decode_source_verification,
        decode_aa9_source_verification,
        decode_app_source_verification,
        decode_app_2271d48_source_verification,
    ] {
        assert!(decoder(&personal).is_err());
    }
    let original = include_bytes!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/app-source-2271d48/synthetic-assertion.binpb"
    );
    assert!(decode_app_2271d48_source_verification(original).is_ok());
    assert!(decode_personal_source_verification(original).is_err());
    let mut unknown = personal;
    unknown.extend_from_slice(&[0xa0, 0x06, 0x01]);
    assert!(decode_personal_source_verification(&unknown).is_err());
}

#[test]
fn personal_registration_retains_original_envelope_and_separates_old_receipts() {
    use engram_core::event::SchemaAdmission;
    use engram_core::homewalk_admission::{
        aa9_source_verification_schema_registrations,
        app_2271d48_source_verification_schema_registrations,
        app_source_verification_schema_registrations,
        personal_source_verification_schema_registrations, source_schema_registrations,
    };
    use engram_core::proto::EventEnvelope;
    let registry = personal_source_verification_schema_registrations();
    assert_eq!(registry.len(), 1);
    let entry = registry[0];
    assert_eq!(
        entry.schema_version,
        "homewalk-source-verification-personal-3def75f-v1"
    );
    let old = app_2271d48_source_verification_schema_registrations()[0];
    assert_ne!(entry.descriptor_sha256, old.descriptor_sha256);
    assert_ne!(
        entry.validator_manifest_sha256,
        old.validator_manifest_sha256
    );
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = entry.event_type.into();
    event.schema_version = entry.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: entry.payload_type_url.into(),
        value: assertion().encode_to_vec(),
    });
    let wire = event.encode_to_vec();
    let admission = SchemaAdmission::new(registry).unwrap();
    assert_eq!(admission.decode(&wire).unwrap().original_wire(), wire);
    for previous in [
        source_schema_registrations(),
        aa9_source_verification_schema_registrations(),
        app_source_verification_schema_registrations(),
        app_2271d48_source_verification_schema_registrations(),
    ] {
        assert!(SchemaAdmission::new(previous)
            .unwrap()
            .decode(&wire)
            .is_err());
    }
    event.schema_version = old.schema_version.into();
    assert!(admission.decode(&event.encode_to_vec()).is_err());
    assert!(
        SchemaAdmission::new(app_2271d48_source_verification_schema_registrations())
            .unwrap()
            .decode(&event.encode_to_vec())
            .is_err()
    );
}

#[test]
fn personal_b830_is_a_closed_additive_pair_with_an_independent_receipt() {
    use engram_core::event::SchemaAdmission;
    use engram_core::homewalk_admission::{
        personal_b830c82_source_verification_schema_registrations,
        personal_source_verification_schema_registrations,
    };
    use engram_core::proto::EventEnvelope;
    let old_value = assertion();
    let mut value = old_value.clone();
    value.contract_version = "engram.homewalk-source-verification/v6".into();
    value.native_profile = "homewalk-b830c82-personal-verification/v1".into();
    assert_eq!(
        decode_personal_b830c82_source_verification(&value.encode_to_vec()).unwrap(),
        value
    );
    assert!(decode_personal_source_verification(&value.encode_to_vec()).is_err());
    assert!(decode_personal_b830c82_source_verification(&old_value.encode_to_vec()).is_err());
    for (field, invalid) in [
        ("version", "engram.homewalk-source-verification/v5"),
        ("profile", "homewalk-92632ec-personal-verification/v1"),
        ("profile", "homewalk-3def75f-personal-verification/v1"),
    ] {
        let mut changed = value.clone();
        if field == "version" {
            changed.contract_version = invalid.into();
        } else {
            changed.native_profile = invalid.into();
        }
        assert!(decode_personal_b830c82_source_verification(&changed.encode_to_vec()).is_err());
    }
    for authentication in [0, 2, 3] {
        let mut changed = value.clone();
        changed.authentication = authentication;
        assert!(decode_personal_b830c82_source_verification(&changed.encode_to_vec()).is_err());
    }
    let old = personal_source_verification_schema_registrations();
    let new = personal_b830c82_source_verification_schema_registrations();
    assert_eq!(new.len(), 1);
    assert_eq!(
        new[0].schema_version,
        "homewalk-source-verification-personal-b830c82-v1"
    );
    assert_eq!(new[0].descriptor_sha256, old[0].descriptor_sha256);
    assert_ne!(
        new[0].validator_manifest_sha256,
        old[0].validator_manifest_sha256
    );
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_type = new[0].event_type.into();
    event.schema_version = new[0].schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: new[0].payload_type_url.into(),
        value: value.encode_to_vec(),
    });
    let wire = event.encode_to_vec();
    assert_eq!(
        SchemaAdmission::new(new)
            .unwrap()
            .decode(&wire)
            .unwrap()
            .original_wire(),
        wire
    );
    assert!(SchemaAdmission::new(old).unwrap().decode(&wire).is_err());
    event.schema_version = old[0].schema_version.into();
    assert!(SchemaAdmission::new(old)
        .unwrap()
        .decode(&event.encode_to_vec())
        .is_err());
    event.payload.as_mut().unwrap().value = old_value.encode_to_vec();
    assert!(SchemaAdmission::new(old)
        .unwrap()
        .decode(&event.encode_to_vec())
        .is_ok());
    assert!(SchemaAdmission::new(new)
        .unwrap()
        .decode(&event.encode_to_vec())
        .is_err());
}
