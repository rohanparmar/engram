//! Actual producer bytes with a synthetic Engram assertion, never current authority.
#[path = "../../../tests/homewalk_demo/personal_bounded_original.rs"]
mod original;

use engram_core::homewalk_ingest::decode_personal_bounded_source_verification;
use engram_core::homewalk_native_material::personal::{
    verify_personal_b830c82_material, verify_personal_bounded_material, PersonalMaterialInputs,
};
use engram_core::homewalk_native_material::NativeMaterialError as Error;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::proto::HomewalkSourceVerification;
use prost::Message;

#[test]
#[ignore = "requires explicit original 22ba bounded export/MCAP and ba715806 validator receipt"]
fn original_bounded_package_selects_all_native_owners_and_keeps_old_profile_closed() {
    let original = original::Original::load();
    let members = [original.mcap.as_slice()];
    let inputs = |assertion_wire| PersonalMaterialInputs {
        assertion_wire,
        documents: std::array::from_fn(|i| original.documents[i].as_slice()),
        selected_members: &members,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    decode_personal_bounded_source_verification(&original.assertion).unwrap();
    assert_eq!(
        verify_personal_b830c82_material(inputs(&original.assertion), original::limits())
            .unwrap_err(),
        Error::InvalidAssertion
    );
    let mut relabelled = HomewalkSourceVerification::decode(original.assertion.as_slice()).unwrap();
    relabelled.contract_version = "engram.homewalk-source-verification/v6".into();
    relabelled.native_profile = "homewalk-b830c82-personal-verification/v1".into();
    let old_wire = relabelled.encode_to_vec();
    assert_eq!(
        verify_personal_b830c82_material(inputs(&old_wire), original::limits()).unwrap_err(),
        Error::ResourceLimit
    );
    let mut limited = original::limits();
    limited.max_document_bytes = original.documents[5].len() - 1;
    assert_eq!(
        verify_personal_bounded_material(inputs(&original.assertion), limited).unwrap_err(),
        Error::ResourceLimit
    );
    let mut secret = inputs(&original.assertion);
    secret.authentication = NativeSealAuthenticationInput::Hmac {
        expected_key_id: "synthetic",
        secret: b"synthetic-key-that-is-at-least-32-bytes",
    };
    assert_eq!(
        verify_personal_bounded_material(secret, original::limits()).unwrap_err(),
        Error::AuthenticationMismatch
    );
    let checked =
        verify_personal_bounded_material(inputs(&original.assertion), original::limits()).unwrap();
    assert_eq!(
        checked.source_material().manifest().raw_sha256_hex(),
        "58d3771713206bde0e3340e8325085095634a0802f41055cb45b93ac77352907"
    );
    assert_eq!(
        checked.source_material().manifest().artifacts().len(),
        21_805
    );
    assert_eq!(
        checked.source_material().manifest().participant_ids().len(),
        0
    );
    assert_eq!(
        checked.source_material().manifest().session_id(),
        checked.policy().session_id()
    );
    assert_eq!(
        checked.source_material().assertion().members[0].byte_count,
        155_779_484
    );
}

#[test]
fn bounded_assertion_keeps_exact_pair_unsigned_mode_and_all_personal_roles() {
    use engram_core::homewalk_ingest::{
        decode_aa9_source_verification, decode_app_2271d48_source_verification,
        decode_app_source_verification, decode_personal_b830c82_source_verification,
        decode_personal_source_verification, decode_source_verification,
    };
    // Engram-authored shape only, derived from the existing synthetic selector vector.
    let mut value = HomewalkSourceVerification::decode(
        include_bytes!(
            "../../../specs/homewalk-demo/v1/fixtures/app-source-2271d48/synthetic-assertion.binpb"
        )
        .as_slice(),
    )
    .unwrap();
    value.contract_version = "engram.homewalk-source-verification/v7".into();
    value.native_profile = "homewalk-22ba9d8-personal-bounded-verification/v1".into();
    value.documents[8].role = 11;
    value.documents[9].role = 12;
    let mut privacy = value.documents[9].clone();
    privacy.role = 13;
    privacy.source.as_mut().unwrap().event_id =
        vec![0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 3, 132];
    value.documents.push(privacy);
    let wire = value.encode_to_vec();
    assert_eq!(
        decode_personal_bounded_source_verification(&wire).unwrap(),
        value
    );
    for decoder in [
        decode_personal_b830c82_source_verification,
        decode_personal_source_verification,
        decode_source_verification,
        decode_aa9_source_verification,
        decode_app_source_verification,
        decode_app_2271d48_source_verification,
    ] {
        assert!(decoder(&wire).is_err());
    }
    for (version, profile) in [
        (
            "engram.homewalk-source-verification/v6",
            "homewalk-b830c82-personal-verification/v1",
        ),
        (
            "engram.homewalk-source-verification/v5",
            "homewalk-3def75f-personal-verification/v1",
        ),
        ("unknown", "unknown"),
    ] {
        let mut changed = value.clone();
        changed.contract_version = version.into();
        assert!(decode_personal_bounded_source_verification(&changed.encode_to_vec()).is_err());
        changed = value.clone();
        changed.native_profile = profile.into();
        assert!(decode_personal_bounded_source_verification(&changed.encode_to_vec()).is_err());
    }
    for authentication in [0, 2, 3] {
        let mut changed = value.clone();
        changed.authentication = authentication;
        assert!(decode_personal_bounded_source_verification(&changed.encode_to_vec()).is_err());
    }
    for index in 0..value.documents.len() {
        let mut changed = value.clone();
        changed.documents.remove(index);
        assert!(decode_personal_bounded_source_verification(&changed.encode_to_vec()).is_err());
        changed = value.clone();
        changed.documents[index].role = 9;
        assert!(decode_personal_bounded_source_verification(&changed.encode_to_vec()).is_err());
    }
    let mut duplicated = value;
    duplicated.documents[10].source = duplicated.documents[9].source.clone();
    assert!(decode_personal_bounded_source_verification(&duplicated.encode_to_vec()).is_err());
    let mut unknown_field = wire;
    unknown_field.extend_from_slice(&[0xa0, 0x06, 0x01]);
    assert!(decode_personal_bounded_source_verification(&unknown_field).is_err());
}
