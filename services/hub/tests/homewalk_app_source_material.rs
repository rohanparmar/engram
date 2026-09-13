//! Exact producer publication, with synthetic outer references and no authority.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_core::homewalk_native_archive::{decode_native_archive, NativeArchiveLimits};
use engram_core::homewalk_native_material::{NativeMaterialInputs, NativeMaterialLimits};
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use engram_hub::homewalk::app_source_material::verify_app_source_material;
use engram_mcap_adapter::IndexLimits;
use sha2::{Digest as _, Sha256};

fn original(name: &str) -> Vec<u8> {
    publication_file("app-source-8f16d1b", name)
}
fn publication_file(profile: &str, name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../specs/homewalk-demo/v1/fixtures")
            .join(profile)
            .join(name),
    )
    .unwrap()
}
fn limits() -> NativeMaterialLimits {
    NativeMaterialLimits {
        max_input_bytes: 268_435_456,
        max_document_bytes: 67_108_864,
        max_corpus_bytes: 1_048_576,
        archive: NativeArchiveLimits {
            max_archive_bytes: 67_108_864,
            max_decoded_bytes: 67_108_864,
            max_members: 4096,
        },
        tree: NativeTreeLimits {
            max_document_bytes: 1_048_576,
            max_json_nodes: 200_000,
            max_json_depth: 64,
            max_leaves: 32_768,
            max_tree_nodes: 65_536,
            max_parent_digests: 128,
            max_member_bytes: 67_108_864,
            max_selected_bytes: 67_108_864,
            max_leaf_bytes: 67_108_864,
        },
    }
}
fn mcap_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 67_108_864,
        max_record_bytes: 67_108_864,
        max_chunks: 65_536,
        max_decoded_chunk_bytes: 67_108_864,
        max_total_decoded_chunk_bytes: 67_108_864,
        max_schema_records: 4096,
        max_schema_bytes: 16_777_216,
        max_channel_records: 65_535,
        max_message_records: 1_000_000,
        max_message_bytes: 67_108_864,
        max_metadata_records: 65_536,
        max_metadata_bytes: 16_777_216,
        max_string_bytes: 4096,
        max_attachment_records: 65_536,
    }
}

#[test]
fn original_2271d48_publication_requires_its_own_source_and_projector_pair() {
    use engram_core::homewalk_native_material::{verify_app_native_material, NativeMaterialError};
    use engram_core::proto::HomewalkSourceVerification;
    use engram_hub::homewalk::app_source_material::verify_app_2271d48_source_material;
    use prost::Message;
    let fixture = |name| publication_file("app-source-2271d48", name);
    let documents = [
        "capture.homewalk",
        "session-manifest.json",
        "package-index.json",
        "package-seal.json",
        "package-verification.json",
        "hash-tree.json",
        "tree-verification.json",
        "manifest-validation.json",
        "consent-export-receipt.json",
        "privacy-export-receipt.json",
    ]
    .map(fixture);
    let archive = decode_native_archive(&documents[0], limits().archive).unwrap();
    let mcap = archive.member_by_path("evidence/streams/9b1679089fe7cb4545c8f4fed5b9482151d6ecbe9cd3de4ebaef671c552a6363.mcap").unwrap().decoded_bytes();
    let assertion = fixture("synthetic-assertion.binpb");
    let corpus = fixture("historical-corpus.json");
    let selected = [mcap];
    let inputs = |wire| NativeMaterialInputs {
        assertion_wire: wire,
        documents: std::array::from_fn(|i| documents[i].as_slice()),
        selected_members: &selected,
        consent_corpus: &corpus,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    let verified =
        verify_app_2271d48_source_material(inputs(&assertion), limits(), &mcap_limits()).unwrap();
    assert_eq!(
        verified.assertion().native_profile,
        "homewalk-2271d48-app-verification/v1"
    );
    assert_eq!(
        verified.manifest().raw_sha256_hex(),
        "be55403de78783d2f6636db7802eec97819093645d25026b85357800347320a0"
    );
    assert_eq!(
        verify_app_source_material(inputs(&assertion), limits(), &mcap_limits()).err(),
        Some(NativeMaterialError::InvalidAssertion)
    );
    let mut relabeled = HomewalkSourceVerification::decode(assertion.as_slice()).unwrap();
    relabeled.contract_version = "engram.homewalk-source-verification/v3".into();
    relabeled.native_profile = "homewalk-8f16d1b-app-verification/v1".into();
    let old_pair = relabeled.encode_to_vec();
    // The manifest input hashes are unchanged; build provenance still is not 8f.
    verify_app_native_material(inputs(&old_pair), limits()).unwrap();
    assert_eq!(
        verify_app_source_material(inputs(&old_pair), limits(), &mcap_limits()).err(),
        Some(NativeMaterialError::InvalidDocument)
    );
}

#[test]
fn original_stopped_app_material_matches_retained_inventory_and_mcap() {
    let documents = [
        "capture.homewalk",
        "session-manifest.json",
        "package-index.json",
        "package-seal.json",
        "package-verification.json",
        "hash-tree.json",
        "tree-verification.json",
        "manifest-validation.json",
        "consent-export-receipt.json",
        "privacy-export-receipt.json",
    ]
    .map(original);
    let archive = decode_native_archive(&documents[0], limits().archive).unwrap();
    let mcap = archive.member_by_path("evidence/streams/fd19269eb698bc6df47447069efdde1f555de1e79634962c9bc738a492000655.mcap").unwrap().decoded_bytes();
    let assertion = original("synthetic-assertion.binpb");
    let corpus = original("historical-corpus.json");
    let checked = verify_app_source_material(
        NativeMaterialInputs {
            assertion_wire: &assertion,
            documents: std::array::from_fn(|i| documents[i].as_slice()),
            selected_members: &[mcap],
            consent_corpus: &corpus,
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        limits(),
        &mcap_limits(),
    )
    .unwrap();
    assert_eq!(
        checked.assertion().native_profile,
        "homewalk-8f16d1b-app-verification/v1"
    );
    assert_eq!(
        checked.manifest().raw_sha256_hex(),
        "62e7c07c9c7b766c5113e5fbe789eb1380130ad44eb11a6920baf29359f76b6a"
    );
}

#[test]
fn resealed_manifest_must_match_original_acquisition_and_privacy() {
    for case in [
        "device",
        "privacy",
        "closed-time",
        "primary-media",
        "sidecar-media",
    ] {
        assert_resealed(case, false);
    }
}

#[test]
fn resealed_controls_require_native_unsigned_numeric_counts() {
    assert_resealed("inventory-control", true);
    assert_resealed("backpressure-operation", false);
    assert_resealed("backpressure-durable", false);
}

#[test]
fn resealed_inventory_diagnostics_and_clocks_must_match_original_messages() {
    assert_resealed("inventory-control", true);
    for case in [
        "inventory-count",
        "inventory-applicable",
        "inventory-source-uncertainty",
        "inventory-session-uncertainty",
        "inventory-first-time",
        "inventory-last-time",
        "inventory-clock-segment",
        "inventory-clock-rate",
    ] {
        assert_resealed(case, false);
    }
}

fn assert_resealed(case: &str, accepted: bool) {
    use engram_core::homewalk_app_inventory::decode_app_source_inventory;
    use engram_core::homewalk_native_material::{verify_app_native_material, NativeMaterialError};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new(root.join(".venv/bin/python"))
        .arg(root.join("tests/homewalk_demo/app_source_material_counterexample.py"))
        .arg(case)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "counterexample generator: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let fixture: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let documents: Vec<_> = fixture["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| STANDARD.decode(row["base64"].as_str().unwrap()).unwrap())
        .collect();
    let encoded = fixture["assertion_hex"].as_str().unwrap();
    let assertion: Vec<_> = (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap())
        .collect();
    let selected = STANDARD
        .decode(fixture["selected_base64"].as_str().unwrap())
        .unwrap();
    let corpus = original("historical-corpus.json");
    let members = [selected.as_slice()];
    let inputs = || NativeMaterialInputs {
        assertion_wire: &assertion,
        documents: std::array::from_fn(|i| documents[i].as_slice()),
        selected_members: &members,
        consent_corpus: &corpus,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    // Each declaration is valid on its own, and the MCAP remains original.
    let manifest: serde_json::Value = serde_json::from_slice(&documents[1]).unwrap();
    let digest = manifest["extensions"]["x-homewalk-source-inventory-sha256"]
        .as_str()
        .unwrap();
    let archive = decode_native_archive(&documents[0], limits().archive).unwrap();
    let inventory = archive
        .member_by_path(&format!("artifacts/sha256/{}/{digest}", &digest[..2]))
        .unwrap()
        .decoded_bytes();
    decode_app_source_inventory(inventory, 1_048_576).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&selected)),
        "fd19269eb698bc6df47447069efdde1f555de1e79634962c9bc738a492000655"
    );
    engram_mcap_adapter::index_bytes(&selected, None, &mcap_limits()).unwrap();
    // Container/index/tree/receipt/manifest/historical-access checks pass.
    // The public composing seam must distinguish the contradictory inputs.
    verify_app_native_material(inputs(), limits()).unwrap();
    let result = verify_app_source_material(inputs(), limits(), &mcap_limits());
    let expected = if accepted {
        Ok(())
    } else {
        Err(NativeMaterialError::InvalidDocument)
    };
    assert_eq!(result.map(|_| ()), expected, "{case}");
}
