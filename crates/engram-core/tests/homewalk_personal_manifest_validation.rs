use engram_core::homewalk_native_access_receipts::personal::decode_personal_policy;
use engram_core::homewalk_native_manifest::{
    decode_manifest_validation_receipt, decode_personal_manifest_validation_receipt,
    decode_personal_session_manifest, decode_session_manifest, ManifestParseLimits,
    ManifestValidationInputs, NativeManifestError as Error, NativeSessionManifest,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-device-manifest-validation.json"
    ))
    .unwrap()
}

fn manifest() -> NativeSessionManifest {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-device-manifest.json"
    ))
    .unwrap();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    decode_personal_session_manifest(
        fixture["manifest_json"].as_str().unwrap().as_bytes(),
        ManifestParseLimits::new(1_000_000, 16).unwrap(),
        &policy,
    )
    .unwrap()
}

#[test]
fn personal_receipt_binds_exact_manifest_and_seven_validator_inputs() {
    let fixture = fixture();
    let wire = fixture["receipt_json"].as_str().unwrap().as_bytes();
    let receipt = decode_personal_manifest_validation_receipt(
        wire,
        &manifest(),
        ManifestParseLimits::new(4096, 16).unwrap(),
    )
    .unwrap();
    assert_eq!(receipt.raw_sha256_hex(), fixture["raw_sha256"]);
    assert_eq!(receipt.receipt_sha256_hex(), fixture["receipt_sha256"]);
    assert_eq!(receipt.operation_id(), fixture["operation_id"]);
    assert_eq!(receipt.session_id(), manifest().session_id());
    assert_eq!(receipt.manifest_path(), "session-manifest.json");
    assert_eq!(
        receipt.repository_root(),
        "/synthetic/not-a-local-authority"
    );
}

// Negative mutations carry fresh self hashes. These ASCII-only receipt values
// use an independent test encoder; positive expectations are Python literals.
fn rehash(mut value: Value) -> Vec<u8> {
    value.as_object_mut().unwrap().remove("receipt_sha256");
    value["receipt_sha256"] =
        format!("{:x}", Sha256::digest(serde_json::to_vec(&value).unwrap())).into();
    serde_json::to_vec(&value).unwrap()
}

fn reset_operation(value: &mut Value) {
    let identity = json!({"version":value["contract_version"], "manifest_sha256":value["manifest_sha256"], "inputs":value["input_sha256"]});
    value["operation_id"] = format!(
        "session-manifest-{}",
        &format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&identity).unwrap())
        )[..24]
    )
    .into();
}

fn decode(wire: &[u8]) -> Result<(), Error> {
    decode_personal_manifest_validation_receipt(
        wire,
        &manifest(),
        ManifestParseLimits::new(8192, 16).unwrap(),
    )
    .map(|_| ())
}

#[test]
fn personal_receipt_rejects_rehashed_scope_counts_and_false_validation() {
    let source: Value = serde_json::from_str(fixture()["receipt_json"].as_str().unwrap()).unwrap();
    for (key, replacement) in [
        ("status", json!("FAIL")),
        ("exit_code", json!(1)),
        ("media_payload_reads", json!(1)),
        ("privacy_label", json!("PUBLIC")),
        ("manifest_sha256", json!("0".repeat(64))),
        (
            "session_id",
            json!(
                "hw:v2:session:11111111111111111111111111111111:44444444444444444444444444444444"
            ),
        ),
        ("parent_receipt_sha256", json!("1".repeat(64))),
        ("applicability", json!("DEGRADED")),
        ("degraded_state", json!("unexpected")),
        (
            "operation_id",
            json!("session-manifest-000000000000000000000000"),
        ),
    ] {
        let mut changed = source.clone();
        changed[key] = replacement;
        assert_eq!(
            decode(&rehash(changed)),
            Err(Error::ReceiptMismatch),
            "{key}"
        );
    }
    for key in [
        "capability_count",
        "clock_count",
        "stream_count",
        "participant_count",
        "artifact_count",
        "model_count",
        "interruption_count",
    ] {
        let mut changed = source.clone();
        changed[key] = json!(source[key].as_u64().unwrap() + 1);
        assert_eq!(
            decode(&rehash(changed)),
            Err(Error::ReceiptMismatch),
            "{key}"
        );
    }
}

#[test]
fn personal_receipt_closes_input_pin_set_even_with_new_operation_and_self_hashes() {
    let source: Value = serde_json::from_str(fixture()["receipt_json"].as_str().unwrap()).unwrap();
    let paths = source["input_sha256"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(paths.len(), 8);
    for path in paths {
        for replacement in [None, Some(json!("0".repeat(64)))] {
            let mut changed = source.clone();
            let inputs = changed["input_sha256"].as_object_mut().unwrap();
            if let Some(value) = replacement {
                inputs.insert(path.clone(), value);
            } else {
                inputs.remove(&path);
            }
            reset_operation(&mut changed);
            assert_eq!(
                decode(&rehash(changed)),
                Err(Error::InputPinMismatch),
                "{path}"
            );
        }
    }
    let mut extra = source.clone();
    extra["input_sha256"]["invented-proof.json"] = json!("1".repeat(64));
    reset_operation(&mut extra);
    assert_eq!(decode(&rehash(extra)), Err(Error::InputPinMismatch));
    let mut collision = source;
    collision["manifest_path"] = json!("tools/privacy_contract.py");
    collision["input_sha256"]["tools/privacy_contract.py"] = json!(manifest().raw_sha256_hex());
    reset_operation(&mut collision);
    assert_eq!(decode(&rehash(collision)), Err(Error::InputPinMismatch));
}

#[test]
fn personal_receipt_requires_explicit_profile_and_cannot_cross_participant_boundary() {
    let source: Value = serde_json::from_str(fixture()["receipt_json"].as_str().unwrap()).unwrap();
    for key in ["validation_profile", "schema_version", "contract_version"] {
        let mut changed = source.clone();
        changed[key] = json!("1.0.0");
        assert_eq!(
            decode(&rehash(changed)),
            Err(Error::UnsupportedVersion),
            "{key}"
        );
    }
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    assert!(decode_manifest_validation_receipt(
        &rehash(source.clone()),
        &manifest(),
        &ManifestValidationInputs::pinned_2271d48(),
        limits
    )
    .is_err());
    let mut downgraded = source;
    downgraded
        .as_object_mut()
        .unwrap()
        .remove("validation_profile");
    downgraded["schema_version"] = json!("1.0.0");
    downgraded["contract_version"] = json!("1.0.0");
    reset_operation(&mut downgraded);
    assert_eq!(
        decode_manifest_validation_receipt(
            &rehash(downgraded),
            &manifest(),
            &ManifestValidationInputs::pinned_2271d48(),
            limits
        )
        .unwrap_err(),
        Error::UnsupportedVersion
    );
    let legacy: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-manifest.json"
    ))
    .unwrap();
    let legacy = &legacy["vectors"][0];
    let old_manifest =
        decode_session_manifest(legacy["raw_json"].as_str().unwrap().as_bytes(), limits).unwrap();
    assert!(decode(legacy["receipt_json"].as_str().unwrap().as_bytes()).is_err());
    assert_eq!(
        decode_personal_manifest_validation_receipt(
            fixture()["receipt_json"].as_str().unwrap().as_bytes(),
            &old_manifest,
            limits
        )
        .unwrap_err(),
        Error::UnsupportedVersion
    );
}

#[test]
fn personal_receipt_rejects_missing_extra_duplicate_paths_budgets_and_bad_hash() {
    let fixture = fixture();
    let wire = fixture["receipt_json"].as_str().unwrap();
    let source: Value = serde_json::from_str(wire).unwrap();
    for field in source.as_object().unwrap().keys() {
        let mut changed = source.clone();
        changed.as_object_mut().unwrap().remove(field);
        assert_eq!(
            decode(&serde_json::to_vec(&changed).unwrap()),
            Err(Error::InvalidShape),
            "{field}"
        );
    }
    let mut extra = source.clone();
    extra["consent_granted"] = json!(true);
    assert_eq!(decode(&rehash(extra)), Err(Error::InvalidShape));
    for (field, path) in [
        ("repository_root", "relative/root"),
        ("repository_root", "/nul\0root"),
        ("manifest_path", "/absolute.json"),
        ("manifest_path", "../escape.json"),
        ("manifest_path", "dir//file"),
        ("manifest_path", "dir/./file"),
        ("manifest_path", "nul\0file"),
    ] {
        let mut changed = source.clone();
        changed[field] = json!(path);
        assert_eq!(
            decode(&rehash(changed)),
            Err(Error::InvalidShape),
            "{field}"
        );
    }
    for duplicate in [
        wire.replacen('{', "{\"validation_profile\":\"PERSONAL_DEVICE_1_1\",", 1),
        wire.replacen(
            "\"input_sha256\":{",
            "\"input_sha256\":{\"tools/privacy_contract.py\":\"duplicate\",",
            1,
        ),
    ] {
        assert_ne!(duplicate, wire);
        assert_eq!(decode(duplicate.as_bytes()), Err(Error::InvalidJson));
    }
    for limits in [
        ManifestParseLimits::new(wire.len() - 1, 16).unwrap(),
        ManifestParseLimits::new(wire.len(), 1).unwrap(),
    ] {
        assert_eq!(
            decode_personal_manifest_validation_receipt(wire.as_bytes(), &manifest(), limits)
                .unwrap_err(),
            Error::InputLimit
        );
    }
    let bad_hash = wire.replace(fixture["receipt_sha256"].as_str().unwrap(), &"0".repeat(64));
    assert_eq!(decode(bad_hash.as_bytes()), Err(Error::HashMismatch));
}

#[test]
#[ignore = "requires explicit private original producer3def export and validator29ff receipt"]
fn original_29ff_personal_receipt_matches_original_3def_manifest() {
    let root = std::path::PathBuf::from(
        std::env::var_os("ENGRAM_PERSONAL_DEVICE_EXPORT")
            .expect("explicit original export directory"),
    );
    let receipt_path = std::env::var_os("ENGRAM_PERSONAL_MANIFEST_VALIDATION")
        .expect("explicit original published receipt");
    let read = |path: &std::path::Path, hash: &str| {
        let wire = std::fs::read(path).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&wire)), hash);
        wire
    };
    let policy_wire = read(
        &root.join("personal-device-policy.json"),
        "1b745ae5adc827b6943e4321f2daa95baa3e9554ec4fced4a54ce312b72b12ca",
    );
    let manifest_wire = read(
        &root.join("session-manifest.json"),
        "45bbc10943296f8c0d11c01cc0d0157e84009af06c8be2477ab0aa0122c41aa3",
    );
    let receipt_wire = read(
        std::path::Path::new(&receipt_path),
        "dcac7411d4315e4d8ca785364c5962937ec6c3e67c903bc5143bb079652a6cdb",
    );
    let policy = decode_personal_policy(&policy_wire, 4096).unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 64).unwrap();
    let manifest = decode_personal_session_manifest(&manifest_wire, limits, &policy).unwrap();
    let receipt =
        decode_personal_manifest_validation_receipt(&receipt_wire, &manifest, limits).unwrap();
    assert_eq!(
        receipt.receipt_sha256_hex(),
        "af3af8445dcd35a8e5057218b27230d6e3d307d4a453febe0f02a295bd53ac74"
    );
    assert_eq!(
        receipt.operation_id(),
        "session-manifest-ad704cd9e312186c22a4f279"
    );
    assert_eq!(receipt.session_id(), policy.session_id());
}
