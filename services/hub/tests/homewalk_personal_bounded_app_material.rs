//! Original bounded producer bytes with synthetic selectors; no current authority.
#[path = "../../../tests/homewalk_demo/personal_bounded_original.rs"]
mod original;

use engram_core::homewalk_native_material::personal::PersonalMaterialInputs;
use engram_core::homewalk_native_material::NativeMaterialError;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_hub::homewalk::app_source_material::{
    verify_personal_b830c82_app_source_material, verify_personal_bounded_app_source_material,
};
use engram_mcap_adapter::IndexLimits;
use sha2::{Digest as _, Sha256};

fn mcap_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 512 * 1_048_576,
        max_record_bytes: 64 * 1_048_576,
        max_chunks: 65_536,
        max_decoded_chunk_bytes: 64 * 1_048_576,
        max_total_decoded_chunk_bytes: 512 * 1_048_576,
        max_schema_records: 32,
        max_schema_bytes: 1_048_576,
        max_channel_records: 64,
        max_message_records: 1_000_000,
        max_message_bytes: 512 * 1_048_576,
        max_metadata_records: 65_536,
        max_metadata_bytes: 1_048_576,
        max_string_bytes: 4096,
        max_attachment_records: 65_536,
    }
}

#[test]
#[ignore = "requires the pinned complete original 22ba MCAP"]
fn original_bounded_mcap_fits_selected_structural_limits() {
    let path = std::env::var_os("ENGRAM_PERSONAL_BOUNDED_ORIGINAL_MCAP").unwrap();
    let wire = std::fs::read(path).unwrap();
    let digest = Sha256::digest(&wire);
    assert_eq!(
        format!("{digest:x}"),
        "4a927558c139511e7178ea436a1d836b56b5ef5b05285464b5904720de2516ef"
    );
    let hash = engram_mcap_adapter::AdapterByteSha256::from_bytes(digest.into());
    let mut small_aggregate = mcap_limits();
    small_aggregate.max_message_bytes = 64 * 1_048_576;
    assert_eq!(
        engram_mcap_adapter::index_bytes(&wire, Some(hash), &small_aggregate).unwrap_err(),
        engram_mcap_adapter::IndexError::LimitExceeded(
            engram_mcap_adapter::LimitKind::MessageBytes
        )
    );
    let index = engram_mcap_adapter::index_bytes(&wire, Some(hash), &mcap_limits()).unwrap();
    assert_eq!(index.messages.len(), 147);
}

#[test]
#[ignore = "requires original 22ba bounded export/MCAP and ba715806 validator receipt"]
fn original_bounded_capture_checks_complete_group_closure_context_and_all_mcap_messages() {
    let original = original::Original::load();
    let members = [original.mcap.as_slice()];
    let inputs = || PersonalMaterialInputs {
        assertion_wire: &original.assertion,
        documents: std::array::from_fn(|i| original.documents[i].as_slice()),
        selected_members: &members,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    assert_eq!(
        verify_personal_b830c82_app_source_material(inputs(), original::limits(), &mcap_limits())
            .unwrap_err(),
        NativeMaterialError::InvalidAssertion
    );
    let checked =
        verify_personal_bounded_app_source_material(inputs(), original::limits(), &mcap_limits())
            .unwrap();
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
        checked.source_material().assertion().members[0].byte_count,
        155_779_484
    );
}
