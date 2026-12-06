use engram_core::homewalk_native_access_receipts::personal::decode_personal_policy;
use engram_core::homewalk_native_manifest::{
    decode_bounded_personal_manifest_validation_receipt, decode_bounded_personal_session_manifest,
    decode_personal_manifest_validation_receipt, decode_personal_session_manifest,
    decode_session_manifest, ManifestParseLimits, NativeManifestError as Error,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-device-bounded-manifest.json"
    ))
    .unwrap()
}

// An independent Python encoder preserves the producer's floating-point and
// Unicode canonicalization. Invalid mutations below carry fresh self hashes.
fn rehash(value: &Value, field: &str) -> Vec<u8> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3")
        .args(["-c", "import sys,json,hashlib; v=json.load(sys.stdin); f=sys.argv[1]; v.pop(f,None); c=lambda x:json.dumps(x,sort_keys=True,separators=(',',':'),allow_nan=False).encode(); v[f]=hashlib.sha256(c(v)).hexdigest(); sys.stdout.buffer.write(c(v))", field])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(value).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output.stdout
}

fn reset_operation(value: &mut Value) {
    // Receipt identity fields contain ASCII strings and integers only.
    let mut identity = json!({"version":value["contract_version"], "manifest_sha256":value["manifest_sha256"], "inputs":value["input_sha256"]});
    // Workspace feature unification can enable serde_json's preserve_order.
    identity.sort_all_objects();
    value["operation_id"] = format!(
        "session-manifest-{}",
        &format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&identity).unwrap())
        )[..24]
    )
    .into();
}

#[test]
fn bounded_manifest_requires_explicit_source_profile_and_preserves_personal_invariants() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let source: Value = serde_json::from_str(fixture["manifest_json"].as_str().unwrap()).unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    for (pointer, replacement, expected) in [
        ("/schema_version", json!("1.1.0"), Error::UnsupportedVersion),
        (
            "/package_format_version",
            json!("1.1.0"),
            Error::UnsupportedVersion,
        ),
        (
            "/extensions/x-homewalk-source-profile",
            json!("homewalk.stopped-capture-sensor-views/v1"),
            Error::UnsupportedVersion,
        ),
        (
            "/extensions/x-homewalk-source-profile",
            Value::Null,
            Error::UnsupportedVersion,
        ),
        (
            "/participant_ids",
            json!([policy.operator_id()]),
            Error::InvalidShape,
        ),
        (
            "/privacy/subject_ids",
            json!([policy.operator_id()]),
            Error::InvalidShape,
        ),
        (
            "/privacy/consent/state",
            json!("GRANTED"),
            Error::InvalidShape,
        ),
        (
            "/privacy/retention/action",
            json!("DELETE"),
            Error::InvalidShape,
        ),
        (
            "/privacy/allowed_purposes",
            json!(["CAPTURE", "EXPORT", "RECONSTRUCTION", "REVIEW"]),
            Error::InvalidShape,
        ),
        (
            "/artifacts/0/privacy_label",
            json!("INTERNAL"),
            Error::InvalidShape,
        ),
        (
            "/clocks/0/segments/0/ticks_per_second",
            json!(0),
            Error::InvalidShape,
        ),
        (
            "/closed_at_utc",
            json!("2026-09-12T23:59:59Z"),
            Error::InvalidTemporal,
        ),
    ] {
        let mut changed = source.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        assert_eq!(
            decode_bounded_personal_session_manifest(
                &rehash(&changed, "manifest_sha256"),
                limits,
                &policy
            )
            .unwrap_err(),
            expected,
            "{pointer}"
        );
    }
}

#[test]
fn bounded_manifest_refuses_missing_source_profile_and_wrong_personal_scope() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let mut missing: Value =
        serde_json::from_str(fixture["manifest_json"].as_str().unwrap()).unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    missing["extensions"]
        .as_object_mut()
        .unwrap()
        .remove("x-homewalk-source-profile");
    assert_eq!(
        decode_bounded_personal_session_manifest(
            &rehash(&missing, "manifest_sha256"),
            limits,
            &policy
        )
        .unwrap_err(),
        Error::UnsupportedVersion
    );
    let another_policy = decode_personal_policy(
        fixture["policy_json"]
            .as_str()
            .unwrap()
            .replace("tenant:synthetic-unit", "tenant:another-unit")
            .as_bytes(),
        4096,
    )
    .unwrap();
    assert_eq!(
        decode_bounded_personal_session_manifest(
            fixture["manifest_json"].as_str().unwrap().as_bytes(),
            limits,
            &another_policy
        )
        .unwrap_err(),
        Error::InvalidShape
    );
}

#[test]
fn actual_bounded_artifact_endpoint_and_receipt_count_keep_legacy_ceiling() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let source: Value = serde_json::from_str(fixture["manifest_json"].as_str().unwrap()).unwrap();
    let limits = ManifestParseLimits::new(32 * 1024 * 1024, 16).unwrap();
    for (bounded, count, accepted) in [
        (false, 4096, true),
        (false, 4097, false),
        (true, 32768, true),
        (true, 32769, false),
    ] {
        let mut changed = source.clone();
        if !bounded {
            changed["schema_version"] = json!("1.1.0");
            changed["extensions"]["x-homewalk-source-profile"] =
                json!("homewalk.stopped-capture-sensor-views/v1");
        }
        changed["artifacts"] = Value::Array(
            (0..count)
                .map(|index| {
                    let mut artifact = source["artifacts"][0].clone();
                    artifact["artifact_id"] = format!(
                        "hw:v2:artifact:11111111111111111111111111111111:{:032x}",
                        index + 4
                    )
                    .into();
                    if index != 0 {
                        artifact["stream_id"] = Value::Null;
                    }
                    artifact
                })
                .collect(),
        );
        let wire = rehash(&changed, "manifest_sha256");
        let decoded = if bounded {
            decode_bounded_personal_session_manifest(&wire, limits, &policy)
        } else {
            decode_personal_session_manifest(&wire, limits, &policy)
        };
        if !accepted {
            assert_eq!(
                decoded.unwrap_err(),
                Error::InvalidShape,
                "bounded={bounded} count={count}"
            );
            continue;
        }
        let manifest = decoded.unwrap();
        assert_eq!(manifest.artifacts().len(), count);
        if bounded {
            let mut receipt: Value =
                serde_json::from_str(fixture["receipt_json"].as_str().unwrap()).unwrap();
            receipt["manifest_sha256"] = manifest.manifest_sha256_hex().into();
            receipt["input_sha256"]["session-manifest.json"] = manifest.raw_sha256_hex().into();
            receipt["artifact_count"] = count.into();
            reset_operation(&mut receipt);
            decode_bounded_personal_manifest_validation_receipt(
                &rehash(&receipt, "receipt_sha256"),
                &manifest,
                limits,
            )
            .unwrap();
            receipt["artifact_count"] = (count - 1).into();
            assert_eq!(
                decode_bounded_personal_manifest_validation_receipt(
                    &rehash(&receipt, "receipt_sha256"),
                    &manifest,
                    limits
                )
                .unwrap_err(),
                Error::ReceiptMismatch
            );
        }
    }
}

#[test]
fn bounded_receipt_refuses_rehashed_profile_scope_counts_and_pin_substitutions() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let manifest = decode_bounded_personal_session_manifest(
        fixture["manifest_json"].as_str().unwrap().as_bytes(),
        limits,
        &policy,
    )
    .unwrap();
    let source: Value = serde_json::from_str(fixture["receipt_json"].as_str().unwrap()).unwrap();
    let decode = |value: &Value| {
        decode_bounded_personal_manifest_validation_receipt(
            &rehash(value, "receipt_sha256"),
            &manifest,
            limits,
        )
        .map(|_| ())
    };
    for (key, replacement, expected) in [
        ("schema_version", json!("1.1.0"), Error::UnsupportedVersion),
        (
            "contract_version",
            json!("1.1.0"),
            Error::UnsupportedVersion,
        ),
        (
            "validation_profile",
            json!("PERSONAL_DEVICE_1_1"),
            Error::UnsupportedVersion,
        ),
        ("status", json!("FAIL"), Error::ReceiptMismatch),
        ("exit_code", json!(1), Error::ReceiptMismatch),
        ("media_payload_reads", json!(1), Error::ReceiptMismatch),
        ("privacy_label", json!("PUBLIC"), Error::ReceiptMismatch),
        ("session_id", json!("unrelated"), Error::ReceiptMismatch),
        (
            "manifest_sha256",
            json!("0".repeat(64)),
            Error::ReceiptMismatch,
        ),
    ] {
        let mut changed = source.clone();
        changed[key] = replacement;
        assert_eq!(decode(&changed), Err(expected), "{key}");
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
        assert_eq!(decode(&changed), Err(Error::ReceiptMismatch), "{key}");
    }
    for path in source["input_sha256"].as_object().unwrap().keys() {
        for replacement in [None, Some(json!("0".repeat(64)))] {
            let mut changed = source.clone();
            let inputs = changed["input_sha256"].as_object_mut().unwrap();
            if let Some(value) = replacement {
                inputs.insert(path.clone(), value);
            } else {
                inputs.remove(path);
            }
            reset_operation(&mut changed);
            assert_eq!(decode(&changed), Err(Error::InputPinMismatch), "{path}");
        }
    }
    let mut extra = source.clone();
    extra["input_sha256"]["invented-proof.json"] = json!("1".repeat(64));
    reset_operation(&mut extra);
    assert_eq!(decode(&extra), Err(Error::InputPinMismatch));
    let mut collision = source;
    collision["manifest_path"] = json!("tools/privacy_contract.py");
    collision["input_sha256"]["tools/privacy_contract.py"] = manifest.raw_sha256_hex().into();
    reset_operation(&mut collision);
    assert_eq!(decode(&collision), Err(Error::InputPinMismatch));
}

#[test]
fn bounded_receipt_binds_checked_manifest_and_seven_immutable_validator_inputs() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let manifest = decode_bounded_personal_session_manifest(
        fixture["manifest_json"].as_str().unwrap().as_bytes(),
        limits,
        &policy,
    )
    .unwrap();
    let wire = fixture["receipt_json"].as_str().unwrap().as_bytes();
    assert_eq!(
        decode_personal_manifest_validation_receipt(wire, &manifest, limits).unwrap_err(),
        Error::UnsupportedVersion
    );
    let receipt =
        decode_bounded_personal_manifest_validation_receipt(wire, &manifest, limits).unwrap();
    assert_eq!(receipt.raw_sha256_hex(), fixture["receipt_raw_sha256"]);
    assert_eq!(receipt.receipt_sha256_hex(), fixture["receipt_sha256"]);
    assert_eq!(receipt.operation_id(), fixture["operation_id"]);
    assert_eq!(receipt.session_id(), manifest.session_id());
}

#[test]
#[ignore = "requires explicit original 22ba bounded export and ba715806 validator receipt"]
fn original_bounded_manifest_and_receipt_verify_all_21805_artifact_references() {
    let root = std::path::PathBuf::from(
        std::env::var_os("ENGRAM_PERSONAL_BOUNDED_EXPORT")
            .expect("explicit original bounded export"),
    );
    let report = std::env::var_os("ENGRAM_PERSONAL_BOUNDED_MANIFEST_VALIDATION")
        .expect("explicit original bounded validation receipt");
    let read = |path: &std::path::Path, expected: &str| {
        let wire = std::fs::read(path).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&wire)), expected);
        wire
    };
    let policy_wire = read(
        &root.join("personal-device-policy.json"),
        "2db95a7e0c141ff7b44d17be6fd642040f2a6883f30e5357dee3fa0937828a9d",
    );
    let manifest_wire = read(
        &root.join("session-manifest.json"),
        "58d3771713206bde0e3340e8325085095634a0802f41055cb45b93ac77352907",
    );
    let receipt_wire = read(
        std::path::Path::new(&report),
        "fa3fe71318b86d89d6af41b53c31fd31b0dc2c3386777aba7f7a8c2d48264c54",
    );
    let policy = decode_personal_policy(&policy_wire, 4096).unwrap();
    let limits = ManifestParseLimits::new(manifest_wire.len(), 64).unwrap();
    assert_eq!(
        decode_personal_session_manifest(&manifest_wire, limits, &policy).unwrap_err(),
        Error::UnsupportedVersion
    );
    let manifest =
        decode_bounded_personal_session_manifest(&manifest_wire, limits, &policy).unwrap();
    assert_eq!(manifest.artifacts().len(), 21_805);
    assert_eq!(manifest.session_id(), policy.session_id());
    assert_eq!(manifest.participant_ids().len(), 0);
    let receipt = decode_bounded_personal_manifest_validation_receipt(
        &receipt_wire,
        &manifest,
        ManifestParseLimits::new(receipt_wire.len(), 64).unwrap(),
    )
    .unwrap();
    assert_eq!(
        receipt.receipt_sha256_hex(),
        "adb35639d0323d0b5b85820206e7882b6b25171217820edb5a0e061979204b8a"
    );
    assert_eq!(
        receipt.operation_id(),
        "session-manifest-f02f1670b418653c0c72bdbe"
    );
    assert_eq!(receipt.session_id(), manifest.session_id());
}

#[test]
fn explicit_bounded_manifest_preserves_native_hashes_and_checked_personal_scope() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let wire = fixture["manifest_json"].as_str().unwrap().as_bytes();
    let limits = ManifestParseLimits::new(wire.len(), 16).unwrap();
    assert_eq!(
        decode_session_manifest(wire, limits).unwrap_err(),
        Error::UnsupportedVersion
    );
    assert_eq!(
        decode_personal_session_manifest(wire, limits, &policy).unwrap_err(),
        Error::UnsupportedVersion
    );
    let manifest = decode_bounded_personal_session_manifest(wire, limits, &policy).unwrap();
    assert_eq!(manifest.raw_sha256_hex(), fixture["raw_sha256"]);
    assert_eq!(manifest.manifest_sha256_hex(), fixture["manifest_sha256"]);
    assert_eq!(manifest.site_id(), policy.site_id());
    assert_eq!(manifest.session_id(), policy.session_id());
    assert_eq!(manifest.participant_ids().len(), 0);
    assert_eq!(manifest.privacy_label(), "RESTRICTED");
}

#[test]
fn bounded_decoders_keep_closed_shapes_exact_budgets_and_self_hashes() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let manifest_wire = fixture["manifest_json"].as_str().unwrap();
    let receipt_wire = fixture["receipt_json"].as_str().unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    let manifest =
        decode_bounded_personal_session_manifest(manifest_wire.as_bytes(), limits, &policy)
            .unwrap();
    for receipt in [false, true] {
        let wire = if receipt { receipt_wire } else { manifest_wire };
        let decode = |wire: &[u8], limits| {
            if receipt {
                decode_bounded_personal_manifest_validation_receipt(wire, &manifest, limits)
                    .map(|_| ())
            } else {
                decode_bounded_personal_session_manifest(wire, limits, &policy).map(|_| ())
            }
        };
        assert_eq!(
            decode(
                wire.as_bytes(),
                ManifestParseLimits::new(wire.len(), 16).unwrap()
            ),
            Ok(())
        );
        for limits in [
            ManifestParseLimits::new(wire.len() - 1, 16).unwrap(),
            ManifestParseLimits::new(wire.len(), 1).unwrap(),
        ] {
            assert_eq!(decode(wire.as_bytes(), limits), Err(Error::InputLimit));
        }
        let duplicate = wire.replacen('{', "{\"schema_version\":\"1.2.0\",", 1);
        assert_eq!(
            decode(duplicate.as_bytes(), limits),
            Err(Error::InvalidJson)
        );
        let source: Value = serde_json::from_str(wire).unwrap();
        let field = if receipt {
            "receipt_sha256"
        } else {
            "manifest_sha256"
        };
        let mut extra = source.clone();
        extra["consent_granted"] = json!(true);
        assert_eq!(
            decode(&rehash(&extra, field), limits),
            Err(Error::InvalidShape)
        );
        let mut missing = source.clone();
        missing.as_object_mut().unwrap().remove(if receipt {
            "validation_profile"
        } else {
            "participant_ids"
        });
        assert_eq!(
            decode(&rehash(&missing, field), limits),
            Err(Error::InvalidShape)
        );
        let mut wrong_hash = source;
        wrong_hash[field] = json!("0".repeat(64));
        assert_eq!(
            decode(&serde_json::to_vec(&wrong_hash).unwrap(), limits),
            Err(Error::HashMismatch)
        );
    }
    let legacy: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-device-manifest.json"
    ))
    .unwrap();
    let legacy_manifest = decode_personal_session_manifest(
        legacy["manifest_json"].as_str().unwrap().as_bytes(),
        limits,
        &policy,
    )
    .unwrap();
    assert_eq!(
        decode_bounded_personal_manifest_validation_receipt(
            receipt_wire.as_bytes(),
            &legacy_manifest,
            limits
        )
        .unwrap_err(),
        Error::UnsupportedVersion
    );
}
