//! Exact b830 originals with an explicitly synthetic Engram wrapper; no source authority.
#[path = "../../../tests/homewalk_demo/personal_b830_original.rs"]
mod original;

use engram_core::homewalk_native_material::personal::PersonalMaterialInputs;
use engram_core::homewalk_native_material::NativeMaterialError;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::proto::HomewalkSourceVerification;
use engram_hub::homewalk::app_source_material::{
    verify_personal_app_source_material, verify_personal_b830c82_app_source_material,
};
use engram_mcap_adapter::IndexLimits;
use prost::Message;

fn mcap_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 8 * 1_048_576,
        max_record_bytes: 8 * 1_048_576,
        max_chunks: 1024,
        max_decoded_chunk_bytes: 8 * 1_048_576,
        max_total_decoded_chunk_bytes: 8 * 1_048_576,
        max_schema_records: 32,
        max_schema_bytes: 1_048_576,
        max_channel_records: 64,
        max_message_records: 1024,
        max_message_bytes: 8 * 1_048_576,
        max_metadata_records: 1024,
        max_metadata_bytes: 1_048_576,
        max_string_bytes: 4096,
        max_attachment_records: 1024,
    }
}

#[test]
#[ignore = "exact b830 producer export/MCAP and original b830 canonical manifest receipt"]
fn original_b830_material_requires_its_exact_projector_and_keeps_limits() {
    let original = original::Original::load();
    let members = [original.mcap.as_slice()];
    let inputs = |assertion_wire| PersonalMaterialInputs {
        assertion_wire,
        documents: std::array::from_fn(|i| original.documents[i].as_slice()),
        selected_members: &members,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    let checked = verify_personal_b830c82_app_source_material(
        inputs(&original.assertion),
        original::limits(),
        &mcap_limits(),
    )
    .unwrap();
    assert_eq!(
        checked.source_material().manifest().raw_sha256_hex(),
        "cb388511b6daa1588cd493a7b30cdbcc7b735025af2ffe93251c9899e31daba5"
    );
    assert_eq!(
        checked.source_material().manifest().participant_ids().len(),
        0
    );
    assert_eq!(
        checked.source_material().assertion().members[0].byte_count,
        1_475_138
    );
    assert_eq!(
        verify_personal_app_source_material(
            inputs(&original.assertion),
            original::limits(),
            &mcap_limits()
        )
        .unwrap_err(),
        NativeMaterialError::InvalidAssertion
    );
    // Relabeling only the test wrapper cannot repair the original b830 STREAM_INDEX build pin.
    let mut old_label = HomewalkSourceVerification::decode(original.assertion.as_slice()).unwrap();
    old_label.contract_version = "engram.homewalk-source-verification/v5".into();
    old_label.native_profile = "homewalk-3def75f-personal-verification/v1".into();
    let old_wire = old_label.encode_to_vec();
    assert_eq!(
        verify_personal_app_source_material(inputs(&old_wire), original::limits(), &mcap_limits())
            .unwrap_err(),
        NativeMaterialError::InvalidDocument
    );
    for limits in [
        IndexLimits {
            max_message_records: 6,
            ..mcap_limits()
        },
        IndexLimits {
            max_file_bytes: 1_475_137,
            ..mcap_limits()
        },
    ] {
        assert_eq!(
            verify_personal_b830c82_app_source_material(
                inputs(&original.assertion),
                original::limits(),
                &limits
            )
            .unwrap_err(),
            NativeMaterialError::ResourceLimit
        );
    }
}
