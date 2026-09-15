//! Private producer originals; wrapper selectors remain synthetic and unauthenticated.

#[path = "../../../tests/homewalk_demo/personal_original.rs"]
mod personal_original;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_core::homewalk_native_material::personal::verify_personal_material;
use engram_core::homewalk_native_material::personal::PersonalMaterialInputs;
use engram_core::homewalk_native_material::NativeMaterialError;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_hub::homewalk::app_source_material::verify_personal_app_source_material;
use engram_mcap_adapter::IndexLimits;
use personal_original::{limits, Original};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use std::io::Write as _;
use std::process::{Command, Stdio};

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
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn original_personal_stopped_app_retains_full_context_inventory_and_mcap() {
    let original = Original::load();
    let checked = verify_personal_app_source_material(
        PersonalMaterialInputs {
            assertion_wire: &original.assertion,
            documents: std::array::from_fn(|i| original.documents[i].as_slice()),
            selected_members: &[original.mcap.as_slice()],
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        limits(),
        &mcap_limits(),
    )
    .unwrap();
    assert_eq!(
        checked.source_material().manifest().participant_ids().len(),
        0
    );
    assert_eq!(
        checked.source_material().manifest().raw_sha256_hex(),
        "45bbc10943296f8c0d11c01cc0d0157e84009af06c8be2477ab0aa0122c41aa3"
    );
    assert_eq!(
        checked.source_material().assertion().members[0].byte_count,
        1_475_138
    );
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn rebuilt_personal_control_preserves_original_mcap_and_all_source_correlations() {
    assert_counterexample("control", true);
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn personal_stopped_app_honors_message_and_complete_file_budgets() {
    let original = Original::load();
    let members = [original.mcap.as_slice()];
    let inputs = || PersonalMaterialInputs {
        assertion_wire: &original.assertion,
        documents: std::array::from_fn(|i| original.documents[i].as_slice()),
        selected_members: &members,
        authentication: NativeSealAuthenticationInput::NotConfigured,
    };
    for bounded in [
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
            verify_personal_app_source_material(inputs(), limits(), &bounded).unwrap_err(),
            NativeMaterialError::ResourceLimit
        );
    }
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn resealed_personal_context_requires_exact_policy_shape_preimages_and_attachments() {
    for case in [
        "expiry-null",
        "legacy-source",
        "phantom-participant",
        "policy-operator",
        "wrapper-schema",
        "acquisition-binding",
        "policy-base64",
        "context-session",
        "policy-attachment",
        "inventory-count",
    ] {
        assert_counterexample(case, false);
    }
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn rebound_personal_authorization_requires_all_live_producer_modalities() {
    assert_counterexample("modality-subset", false);
}

fn assert_counterexample(case: &str, accepted: bool) {
    let original = Original::load();
    let rebuilt = counterexample(&original, case);
    let documents: Vec<_> = rebuilt["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| STANDARD.decode(row["base64"].as_str().unwrap()).unwrap())
        .collect();
    let encoded = rebuilt["assertion_hex"].as_str().unwrap();
    let assertion: Vec<_> = (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap())
        .collect();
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
    // Complete archive/tree/manifest/receipt/policy checks accept the rebuilt
    // native package. Only the composing stopped-app boundary can reject its
    // contradictory context, sidecar or declared MCAP facts.
    verify_personal_material(inputs(), limits()).unwrap();
    let result = verify_personal_app_source_material(inputs(), limits(), &mcap_limits());
    assert_eq!(
        result.map(|_| ()),
        if accepted {
            Ok(())
        } else {
            Err(NativeMaterialError::InvalidDocument)
        },
        "{case}"
    );
}

fn counterexample(original: &Original, case: &str) -> Value {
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
    let documents: Vec<_> = roles
        .iter()
        .zip(&original.documents)
        .map(|(role, wire)| {
            json!({
                "role": role, "base64": STANDARD.encode(wire), "byte_count": wire.len(),
                "exact_sha256": format!("{:x}", Sha256::digest(wire)),
            })
        })
        .collect();
    let bundle = json!({"documents": documents, "member_paths": {
        "evidence": format!("evidence/streams/{:x}.mcap", Sha256::digest(&original.mcap))
    }});
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new(root.join(".venv/bin/python"))
        .arg("-B")
        .arg(root.join("tests/homewalk_demo/personal_app_counterexample.py"))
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
        "test-only rebuilder: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
