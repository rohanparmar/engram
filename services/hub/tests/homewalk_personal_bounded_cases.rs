//! Engram-authored grouped-lineage counterexamples over exact small source bodies.
#[path = "../../../tests/homewalk_demo/personal_b830_original.rs"]
mod small;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_core::homewalk_native_material::personal::{
    verify_personal_bounded_material, PersonalMaterialInputs,
};
use engram_core::homewalk_native_material::NativeMaterialError;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_hub::homewalk::app_source_material::{
    verify_personal_b830c82_app_source_material, verify_personal_bounded_app_source_material,
};
use engram_mcap_adapter::IndexLimits;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Write as _;
use std::process::{Command, Stdio};

#[test]
#[ignore = "requires pinned original b830 capture as the independent small-source substrate"]
fn grouped_lineage_accepts_reassembled_129_distinct_originals() {
    let original = small::Original::load();
    verify_personal_b830c82_app_source_material(
        PersonalMaterialInputs {
            assertion_wire: &original.assertion,
            documents: std::array::from_fn(|i| original.documents[i].as_slice()),
            selected_members: &[original.mcap.as_slice()],
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        small::limits(),
        &mcap_limits(),
    )
    .unwrap();
    check_case(&original, 129, "control", true);
}

#[test]
#[ignore = "requires pinned original b830 capture as the independent small-source substrate"]
fn grouped_lineage_keeps_128_distinct_originals_ungrouped() {
    check_case(&small::Original::load(), 128, "control", true);
}

#[test]
#[ignore = "requires pinned original b830 capture as the independent small-source substrate"]
fn resealed_grouped_lineage_refuses_incomplete_extra_or_false_derivations() {
    let original = small::Original::load();
    for case in [
        "missing-group",
        "extra-group",
        "independent-root",
        "wrong-level",
        "group-parent",
        "group-runtime",
        "group-size",
        "inventory-root",
    ] {
        check_case(&original, 129, case, false);
    }
}

fn check_case(original: &small::Original, count: usize, case: &str, accepted: bool) {
    let roles = [
        "ARCHIVE",
        "SESSION_MANIFEST",
        "PACKAGE_INDEX",
        "SEAL_RECEIPT",
        "PACKAGE_VERIFICATION_RECEIPT",
        "HASH_TREE",
        "TREE_VERIFICATION_RECEIPT",
        "MANIFEST_VALIDATION_RECEIPT",
        "PERSONAL_DEVICE_POLICY",
        "PERSONAL_DEVICE_EXPORT",
        "PERSONAL_DEVICE_PRIVACY_EXPORT",
    ];
    let documents = roles
        .iter()
        .zip(&original.documents)
        .map(|(role, wire)| {
            json!({
                "role":role, "base64":STANDARD.encode(wire), "byte_count":wire.len(),
                "exact_sha256":format!("{:x}",Sha256::digest(wire))
            })
        })
        .collect::<Vec<_>>();
    let bundle = json!({"documents":documents,"member_paths":{
        "evidence":format!("evidence/streams/{:x}.mcap",Sha256::digest(&original.mcap))
    }});
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new(root.join(".venv/bin/python"))
        .arg("-B")
        .arg(root.join("tests/homewalk_demo/personal_bounded_counterexample.py"))
        .arg(count.to_string())
        .arg(case)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&bundle).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "rebuilder {case}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rebuilt: Value = serde_json::from_slice(&output.stdout).unwrap();
    let assertion = unhex(rebuilt["assertion_hex"].as_str().unwrap());
    let documents = rebuilt["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| STANDARD.decode(r["base64"].as_str().unwrap()).unwrap())
        .collect::<Vec<_>>();
    let selected = STANDARD
        .decode(rebuilt["selected_base64"].as_str().unwrap())
        .unwrap();
    assert!(
        selected == original.mcap,
        "original MCAP changed for {case}"
    );
    let members = [selected.as_slice()];
    let inputs = || PersonalMaterialInputs {
        assertion_wire: &assertion,
        documents: std::array::from_fn(|i| documents[i].as_slice()),
        selected_members: &members,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    // Resealed archive, tree, manifest, receipts and personal policy must first
    // pass their existing owner. A stale outer hash cannot explain a refusal.
    verify_personal_bounded_material(inputs(), small::limits()).unwrap();
    let actual =
        verify_personal_bounded_app_source_material(inputs(), small::limits(), &mcap_limits());
    if accepted {
        let expected_artifacts = match count {
            128 => 134,
            129 => 137,
            _ => panic!("unworked control count"),
        };
        assert_eq!(
            actual
                .as_ref()
                .unwrap()
                .source_material()
                .manifest()
                .artifacts()
                .len(),
            expected_artifacts
        );
    }
    assert_eq!(
        actual.map(|_| ()),
        if accepted {
            Ok(())
        } else {
            Err(NativeMaterialError::InvalidDocument)
        },
        "{count} originals / {case}"
    );
}

fn mcap_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 8 * 1_048_576,
        max_record_bytes: 8 * 1_048_576,
        max_chunks: 65_536,
        max_decoded_chunk_bytes: 8 * 1_048_576,
        max_total_decoded_chunk_bytes: 8 * 1_048_576,
        max_schema_records: 32,
        max_schema_bytes: 1_048_576,
        max_channel_records: 64,
        max_message_records: 1_000_000,
        max_message_bytes: 8 * 1_048_576,
        max_metadata_records: 65_536,
        max_metadata_bytes: 1_048_576,
        max_string_bytes: 4096,
        max_attachment_records: 65_536,
    }
}

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}
