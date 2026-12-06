use engram_core::homewalk_native_access_receipts::personal::decode_personal_policy;
use engram_core::homewalk_native_manifest::{
    decode_personal_session_manifest, decode_session_manifest, ManifestParseLimits,
    NativeManifestError,
};
use serde_json::{json, Value};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/personal-device-manifest.json"
    ))
    .unwrap()
}

#[test]
fn explicit_personal_manifest_preserves_original_native_hashes_and_scope() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let wire = fixture["manifest_json"].as_str().unwrap().as_bytes();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    assert!(matches!(
        decode_session_manifest(wire, limits),
        Err(NativeManifestError::UnsupportedVersion)
    ));
    let manifest = decode_personal_session_manifest(wire, limits, &policy).unwrap();
    assert_eq!(manifest.raw_sha256_hex(), fixture["raw_sha256"]);
    assert_eq!(manifest.manifest_sha256_hex(), fixture["manifest_sha256"]);
    assert_eq!(manifest.session_id(), policy.session_id());
    assert_eq!(manifest.site_id(), policy.site_id());
    assert_eq!(manifest.participant_ids().len(), 0);
    assert_eq!(manifest.privacy_label(), "RESTRICTED");
}

#[test]
fn personal_manifest_keeps_privacy_reference_and_clock_invariants() {
    use NativeManifestError::{InvalidShape, InvalidTemporal, UnsupportedVersion};
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let source: Value = serde_json::from_str(fixture["manifest_json"].as_str().unwrap()).unwrap();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    for (pointer, replacement, expected) in [
        ("/schema_version", json!("1.0.0"), UnsupportedVersion),
        (
            "/package_format_version",
            json!("1.1.0"),
            UnsupportedVersion,
        ),
        (
            "/participant_ids",
            json!([policy.operator_id()]),
            InvalidShape,
        ),
        (
            "/privacy/subject_ids",
            json!([policy.operator_id()]),
            InvalidShape,
        ),
        ("/privacy/consent/state", json!("GRANTED"), InvalidShape),
        ("/privacy/retention/action", json!("DELETE"), InvalidShape),
        (
            "/privacy/allowed_purposes",
            json!(["CAPTURE", "EXPORT", "RECONSTRUCTION", "REVIEW"]),
            InvalidShape,
        ),
        (
            "/artifacts/0/privacy_label",
            json!("INTERNAL"),
            InvalidShape,
        ),
        (
            "/clocks/0/segments/0/ticks_per_second",
            json!(0),
            InvalidShape,
        ),
        (
            "/closed_at_utc",
            json!("2026-09-12T23:59:59Z"),
            InvalidTemporal,
        ),
    ] {
        let mut changed = source.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        // Intrinsic checks precede self-hash verification. Requiring the precise
        // intrinsic error prevents a stale self-hash from making this test pass.
        assert_eq!(
            decode_personal_session_manifest(
                &serde_json::to_vec(&changed).unwrap(),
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
fn personal_manifest_rejects_another_policy_and_participant_mode() {
    let fixture = fixture();
    let policy_wire = fixture["policy_json"].as_str().unwrap();
    let wire = fixture["manifest_json"].as_str().unwrap().as_bytes();
    let limits = ManifestParseLimits::new(1_000_000, 16).unwrap();
    for (old, new) in [
        ("tenant:synthetic-unit", "tenant:another-unit"),
        (
            "11111111111111111111111111111111",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ),
        (
            "22222222222222222222222222222222",
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        ),
        (
            "33333333333333333333333333333333",
            "cccccccccccccccccccccccccccccccc",
        ),
    ] {
        let changed = policy_wire.replace(old, new);
        assert_ne!(changed, policy_wire);
        let policy = decode_personal_policy(changed.as_bytes(), 4096).unwrap();
        assert_eq!(
            decode_personal_session_manifest(wire, limits, &policy).unwrap_err(),
            NativeManifestError::InvalidShape
        );
    }
    let legacy: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-manifest.json"
    ))
    .unwrap();
    let legacy_wire = legacy["vectors"][0]["raw_json"]
        .as_str()
        .unwrap()
        .as_bytes();
    assert!(decode_session_manifest(legacy_wire, limits).is_ok());
    let policy = decode_personal_policy(policy_wire.as_bytes(), 4096).unwrap();
    assert_eq!(
        decode_personal_session_manifest(legacy_wire, limits, &policy).unwrap_err(),
        NativeManifestError::UnsupportedVersion
    );
}

#[test]
fn personal_manifest_rejects_over_budget_duplicate_missing_and_bad_hash_inputs() {
    let fixture = fixture();
    let policy =
        decode_personal_policy(fixture["policy_json"].as_str().unwrap().as_bytes(), 4096).unwrap();
    let wire = fixture["manifest_json"].as_str().unwrap();
    for limits in [
        ManifestParseLimits::new(wire.len() - 1, 16).unwrap(),
        ManifestParseLimits::new(wire.len(), 1).unwrap(),
    ] {
        assert_eq!(
            decode_personal_session_manifest(wire.as_bytes(), limits, &policy).unwrap_err(),
            NativeManifestError::InputLimit
        );
    }
    let limits = ManifestParseLimits::new(wire.len() * 2, 16).unwrap();
    for duplicate in [
        wire.replacen('{', "{\"schema_version\":\"1.1.0\",", 1),
        wire.replace(
            "\"state\":\"NOT_REQUIRED\"",
            "\"state\":\"NOT_REQUIRED\",\"st\\u0061te\":\"NOT_REQUIRED\"",
        ),
    ] {
        assert_ne!(duplicate, wire);
        assert_eq!(
            decode_personal_session_manifest(duplicate.as_bytes(), limits, &policy).unwrap_err(),
            NativeManifestError::InvalidJson
        );
    }
    let mut missing: Value = serde_json::from_str(wire).unwrap();
    missing.as_object_mut().unwrap().remove("participant_ids");
    assert_eq!(
        decode_personal_session_manifest(&serde_json::to_vec(&missing).unwrap(), limits, &policy)
            .unwrap_err(),
        NativeManifestError::InvalidShape
    );
    let bad_hash = wire.replace(
        fixture["manifest_sha256"].as_str().unwrap(),
        &"0".repeat(64),
    );
    assert_eq!(
        decode_personal_session_manifest(bad_hash.as_bytes(), limits, &policy).unwrap_err(),
        NativeManifestError::HashMismatch
    );
}
