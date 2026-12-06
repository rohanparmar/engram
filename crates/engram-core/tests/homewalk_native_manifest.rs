use engram_core::homewalk_native_manifest::NativeManifestError;
use engram_core::homewalk_native_manifest::{
    decode_manifest_validation_receipt, decode_session_manifest, ManifestParseLimits,
    ManifestValidationInputs,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-manifest.json"
    ))
    .unwrap()
}

#[test]
fn native_receipt_checks_actual_manifest_and_installed_input_pins_without_source_filesystem() {
    let fixture = fixture();
    let vector = &fixture["vectors"][0];
    let raw = vector["raw_json"].as_str().unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let manifest = decode_session_manifest(raw.as_bytes(), limits).unwrap();
    let receipt = decode_manifest_validation_receipt(
        vector["receipt_json"].as_str().unwrap().as_bytes(),
        &manifest,
        &ManifestValidationInputs::pinned_fceb11b(),
        limits,
    )
    .unwrap();
    assert_eq!(receipt.receipt_sha256_hex(), vector["receipt_sha256"]);
    assert_eq!(receipt.manifest_path(), "sessions/synthetic.json");
    assert_eq!(
        receipt.repository_root(),
        "/source/does-not-exist-on-receiver/é"
    );
    assert_eq!(receipt.session_id(), manifest.session_id());
}

#[test]
fn native_manifest_intrinsic_cases_and_python_microsecond_oracle() {
    let fixtures = fixture();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    for vector in fixtures["vectors"].as_array().unwrap() {
        let manifest =
            decode_session_manifest(vector["raw_json"].as_str().unwrap().as_bytes(), limits)
                .unwrap_or_else(|error| panic!("{}: {error}", vector["name"]));
        assert_eq!(manifest.raw_sha256_hex(), vector["raw_sha256"]);
        assert_eq!(manifest.manifest_sha256_hex(), vector["manifest_sha256"]);
        if let Some(expected) = vector.get("created_at_micros") {
            assert_eq!(
                manifest.created_at_micros(),
                expected.as_i64().unwrap(),
                "{}",
                vector["name"]
            );
        }
    }
    for vector in fixtures["invalid"].as_array().unwrap() {
        assert!(
            decode_session_manifest(vector["raw_json"].as_str().unwrap().as_bytes(), limits)
                .is_err(),
            "{}",
            vector["name"]
        );
    }
}

#[test]
fn native_receipt_rejects_hash_valid_but_uncorrelated_fields_and_input_pins() {
    let fixtures = fixture();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let manifest = decode_session_manifest(
        fixtures["vectors"][0]["raw_json"]
            .as_str()
            .unwrap()
            .as_bytes(),
        limits,
    )
    .unwrap();
    let inputs = ManifestValidationInputs::pinned_fceb11b();
    for vector in fixtures["invalid_receipts"].as_array().unwrap() {
        assert!(
            decode_manifest_validation_receipt(
                vector["raw_json"].as_str().unwrap().as_bytes(),
                &manifest,
                &inputs,
                limits
            )
            .is_err(),
            "{}",
            vector["name"]
        );
    }
    let receipt = fixtures["vectors"][0]["receipt_json"].as_str().unwrap();
    let duplicate = receipt.replacen('}', ", \"schemas/privacy-label.schema.json\": \"bad\"}", 1);
    assert!(matches!(
        decode_manifest_validation_receipt(duplicate.as_bytes(), &manifest, &inputs, limits),
        Err(NativeManifestError::InvalidJson)
    ));
    let mut missing: Value = serde_json::from_str(receipt).unwrap();
    missing.as_object_mut().unwrap().remove("degraded_state");
    assert!(matches!(
        decode_manifest_validation_receipt(
            &serde_json::to_vec(&missing).unwrap(),
            &manifest,
            &inputs,
            limits
        ),
        Err(NativeManifestError::InvalidShape)
    ));
}

fn collection(family: &str, count: usize) -> Value {
    let mut value: Value =
        serde_json::from_str(fixture()["vectors"][0]["raw_json"].as_str().unwrap()).unwrap();
    let id = |kind: &str, number: usize| {
        format!("hw:v2:{kind}:cafecafecafecafecafecafecafecafe:{number:032x}")
    };
    match family {
        "participants" => {
            value["participant_ids"] = serde_json::json!((0..count).map(|index| id("participant", index + 2)).collect::<Vec<_>>());
            value["privacy"]["subject_ids"] = value["participant_ids"].clone();
        }
        "clocks" => {
            let source = value["clocks"][0].clone();
            value["clocks"] = Value::Array((0..count).map(|index| { let mut clock = source.clone(); clock["clock_id"] = format!("clock:c{index:04}").into(); clock }).collect());
            value["streams"][0]["clock_id"] = "clock:c0000".into();
        }
        "segments" => {
            let source = value["clocks"][0]["segments"][0].clone();
            value["clocks"][0]["segments"] = Value::Array((0..count).map(|index| { let mut segment = source.clone(); segment["segment_id"] = index.into(); segment }).collect());
        }
        "streams" => {
            let source = value["streams"][0].clone();
            value["streams"] = Value::Array((0..count).map(|index| { let mut stream = source.clone(); stream["stream_id"] = id("stream", 100 + index).into(); stream["artifact_id"] = if index == 0 { id("artifact", 4).into() } else { Value::Null }; stream }).collect());
            value["artifacts"][0]["stream_id"] = id("stream", 100).into();
        }
        "artifacts" => {
            let source = value["artifacts"][0].clone();
            value["artifacts"] = Value::Array((0..count).map(|index| { let mut artifact = source.clone(); artifact["artifact_id"] = id("artifact", 4 + index).into(); artifact["stream_id"] = if index == 0 { id("stream", 3).into() } else { Value::Null }; artifact }).collect());
            if count == 0 { value["streams"][0]["artifact_id"] = Value::Null; }
        }
        "models" => value["models"] = Value::Array((0..count).map(|index| serde_json::json!({"role":"CAPTURE_ASSIST", "model_manifest_sha256":format!("{index:064x}"), "runtime_manifest_sha256":"12".repeat(32), "applicability":"APPLICABLE", "degraded_state":null})).collect()),
        "interruptions" => value["interruptions"] = Value::Array((0..count).map(|index| serde_json::json!({"started_session_time_ns":index * 2, "ended_session_time_ns":index * 2 + 1, "reason":"UNKNOWN", "affected_stream_ids":[id("stream",3)], "operation_receipt_sha256":"12".repeat(32)})).collect()),
        "artifact-lineage" => value["artifacts"][0]["parent_artifact_sha256"] = serde_json::json!((0..count).map(|index| format!("{index:064x}")).collect::<Vec<_>>()),
        "privacy-lineage" => value["privacy"]["source_label_sha256"] = serde_json::json!((0..count).map(|index| format!("{index:064x}")).collect::<Vec<_>>()),
        "extensions" => value["extensions"] = Value::Object((0..count).map(|index| (format!("x-{index:04}"), index.into())).collect()),
        _ => panic!("unknown recipe"),
    }
    value
}

#[test]
fn actual_collection_endpoints_match_independent_hashes() {
    let fixtures = fixture();
    for recipe in fixtures["collection_boundaries"].as_array().unwrap() {
        let family = recipe["family"].as_str().unwrap();
        let count = usize::try_from(recipe["count"].as_u64().unwrap()).unwrap();
        let mut document = collection(family, count);
        document["privacy"]["label_id"] = recipe["privacy_label_id"].clone();
        document["manifest_sha256"] = recipe["manifest_sha256"].clone();
        document.sort_all_objects();
        let wire = serde_json::to_vec(&document).unwrap();
        assert_eq!(
            wire.len(),
            usize::try_from(recipe["raw_bytes"].as_u64().unwrap()).unwrap()
        );
        assert_eq!(
            format!("{:x}", Sha256::digest(&wire)),
            recipe["raw_sha256"],
            "{family}-{count}"
        );
        let result =
            decode_session_manifest(&wire, ManifestParseLimits::new(wire.len(), 16).unwrap());
        assert_eq!(
            result.is_ok(),
            recipe["valid"].as_bool().unwrap(),
            "{family}-{count}: {result:?}"
        );
    }
}

#[test]
fn explicit_byte_depth_duplicate_and_number_representation_limits() {
    let fixtures = fixture();
    let wire = fixtures["vectors"][0]["raw_json"].as_str().unwrap();
    assert!(ManifestParseLimits::new(0, 16).is_err());
    assert!(ManifestParseLimits::new(1, 0).is_err());
    assert!(ManifestParseLimits::new(1, 65).is_err());
    assert!(decode_session_manifest(
        wire.as_bytes(),
        ManifestParseLimits::new(wire.len(), 16).unwrap()
    )
    .is_ok());
    assert!(matches!(
        decode_session_manifest(
            wire.as_bytes(),
            ManifestParseLimits::new(wire.len() - 1, 16).unwrap()
        ),
        Err(NativeManifestError::InputLimit)
    ));
    assert!(matches!(
        decode_session_manifest(
            wire.as_bytes(),
            ManifestParseLimits::new(wire.len(), 1).unwrap()
        ),
        Err(NativeManifestError::InputLimit)
    ));
    let limits = ManifestParseLimits::new(wire.len() * 2, 16).unwrap();
    for duplicate in [
        wire.replacen('{', "{\"schema_version\":\"1.0.0\",", 1),
        wire.replace(
            "\"x-number\": -0.0",
            "\"x-number\": 0, \"x-\\u006eumber\": -0.0",
        ),
    ] {
        assert!(matches!(
            decode_session_manifest(duplicate.as_bytes(), limits),
            Err(NativeManifestError::InvalidJson)
        ));
    }
    for token in ["NaN", "Infinity", "1e9999"] {
        let malformed = wire.replace("\"x-number\": -0.0", &format!("\"x-number\": {token}"));
        assert!(matches!(
            decode_session_manifest(malformed.as_bytes(), limits),
            Err(NativeManifestError::InvalidJson)
        ));
    }
    for token in ["18446744073709551616", "-9223372036854775809"] {
        let malformed = wire.replace("\"x-number\": -0.0", &format!("\"x-number\": {token}"));
        assert!(matches!(
            decode_session_manifest(malformed.as_bytes(), limits),
            Err(NativeManifestError::UnsupportedNumber)
        ));
    }
    let missing = wire.replace("\"closed_at_utc\": \"2026-01-01T00:01:00Z\",", "");
    assert!(matches!(
        decode_session_manifest(missing.as_bytes(), limits),
        Err(NativeManifestError::InvalidShape)
    ));
}

#[test]
fn independent_privacy_and_manifest_selfhash_guards_cannot_substitute_for_each_other() {
    let fixture = fixture();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let invalid_privacy = fixture["invalid_privacy_hash"]["raw_json"]
        .as_str()
        .unwrap();
    assert!(matches!(
        decode_session_manifest(invalid_privacy.as_bytes(), limits),
        Err(NativeManifestError::HashMismatch)
    ));
    let ordinary = &fixture["vectors"][0];
    let bad_manifest = ordinary["raw_json"].as_str().unwrap().replace(
        ordinary["manifest_sha256"].as_str().unwrap(),
        &"0".repeat(64),
    );
    assert!(matches!(
        decode_session_manifest(bad_manifest.as_bytes(), limits),
        Err(NativeManifestError::HashMismatch)
    ));
    let manifest =
        decode_session_manifest(ordinary["raw_json"].as_str().unwrap().as_bytes(), limits).unwrap();
    let bad_receipt = ordinary["receipt_json"].as_str().unwrap().replace(
        ordinary["receipt_sha256"].as_str().unwrap(),
        &"0".repeat(64),
    );
    assert!(matches!(
        decode_manifest_validation_receipt(
            bad_receipt.as_bytes(),
            &manifest,
            &ManifestValidationInputs::pinned_fceb11b(),
            limits
        ),
        Err(NativeManifestError::HashMismatch)
    ));
}

#[test]
#[ignore = "explicit read-only pinned source bytes; unlicensed upstream example is never vendored"]
fn pinned_original_example_allows_same_byte_input_path_collision() {
    let path = std::env::var("ENGRAM_NATIVE_MANIFEST_SOURCE_JSON").expect("explicit source file");
    let receipt_path = std::env::var("ENGRAM_NATIVE_MANIFEST_SOURCE_RECEIPT_JSON")
        .expect("explicit Python oracle receipt");
    let wire = std::fs::read(path).unwrap();
    let receipt_wire = std::fs::read(receipt_path).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&wire)),
        "5551dc29cff399f01d229043938f06cbe5425b5cde1d7529be1b083ad887b32a"
    );
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let manifest = decode_session_manifest(&wire, limits).unwrap();
    let receipt = decode_manifest_validation_receipt(
        &receipt_wire,
        &manifest,
        &ManifestValidationInputs::pinned_fceb11b(),
        limits,
    )
    .unwrap();
    assert_eq!(receipt.manifest_path(), "examples/session-manifest.json");
}

#[test]
fn native_manifest_preserves_original_ids_and_distinct_hashes() {
    let fixture = fixture();
    let vector = &fixture["vectors"][0];
    let raw = vector["raw_json"].as_str().unwrap();
    let decoded = decode_session_manifest(
        raw.as_bytes(),
        ManifestParseLimits::new(raw.len(), 16).unwrap(),
    )
    .unwrap();
    assert_eq!(
        decoded.session_id(),
        "hw:v2:session:cafecafecafecafecafecafecafecafe:00000000000000000000000000000001"
    );
    assert_eq!(decoded.raw_sha256_hex(), vector["raw_sha256"]);
    assert_eq!(decoded.manifest_sha256_hex(), vector["manifest_sha256"]);
    assert_eq!(decoded.privacy_label_id(), vector["privacy_label_id"]);
    assert_eq!(decoded.privacy_label(), "INTERNAL");
    assert_eq!(decoded.artifacts().len(), 1);
    assert_eq!(decoded.artifacts()[0].byte_count(), 20);
}
