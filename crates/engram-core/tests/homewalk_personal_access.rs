use engram_core::homewalk_native_access_receipts::personal::{
    decode_personal_policy, verify_personal_export, verify_personal_privacy,
};
use engram_core::homewalk_native_access_receipts::{
    decode_consent_receipt, decode_export_receipt, NativeAccessReceiptError as Error,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

// Engram-authored synthetic scope, not an enrolled participant or device proof.
const POLICY: &[u8] = br#"{"createdAtUTC":"2026-09-13T00:00:00.000Z","operatorID":"hw:v2:participant:11111111111111111111111111111111:33333333333333333333333333333333","participantConsent":"NOT_REQUIRED","retention":"UNTIL_MANUAL_DELETION","schemaVersion":"homewalk.personal-device-policy/v1","sessionID":"hw:v2:session:11111111111111111111111111111111:22222222222222222222222222222222","siteID":"hw:v2:site:00000000000000000000000000000000:11111111111111111111111111111111","tenantID":"tenant:synthetic-unit","transfer":"MANUAL_EXPORT_ONLY"}"#;

// Independently encoded with Python's sorted JSON and the producer's published
// unit-separated access preimage; hashes are literals, not recomputed expectations.
const SOURCE_EXPORT: &[u8] = br#"{"access_receipt_sha256":"66a4a3fa554210d378c872bb640807279f1dae49bd6eacb24977fec25f51e1c4","artifact_sha256":["5555555555555555555555555555555555555555555555555555555555555555"],"authorized":true,"decision_code":"PERSONAL_DEVICE_MANUAL_EXPORT","evaluated_at_utc":"2026-09-13T00:00:05.000Z","operation":"EXPORT","operation_receipt_sha256":"9287ad6c1b1b3ce3d18b752e4ccb5c408a39744a76a7be12c146301de0625a5f","participant_consent":"NOT_REQUIRED","personal_device_policy_sha256":"0540e2fe2659ffb5762abc35ffe0247a51e7badecbcebae4718e3a12389cfa57","purpose":"EXPORT","schema_version":"homewalk.personal-device-export-authorization/v1","session_id":"hw:v2:session:11111111111111111111111111111111:22222222222222222222222222222222"}"#;
const PRIVACY_EXPORT: &[u8] = br#"{"authorized":true,"decision_code":"PERSONAL_DEVICE_MANUAL_EXPORT","evaluated_at_utc":"2026-09-13T00:00:05.000Z","label_sha256":"4444444444444444444444444444444444444444444444444444444444444444","operation":"EXPORT","operation_receipt_sha256":"b2292ea42dc7e47f051fd891bc20e3da35b29ad1e0aa4e65d373b5501b3935da","personal_device_policy_sha256":"0540e2fe2659ffb5762abc35ffe0247a51e7badecbcebae4718e3a12389cfa57","purpose":"EXPORT","schema_version":"1.1.0","site_id":"hw:v2:site:00000000000000000000000000000000:11111111111111111111111111111111","tenant_id":"tenant:synthetic-unit"}"#;

const PERSONAL_PRIVACY: &[u8] = br#"{"allowed_purposes":["CAPTURE","DELETION","EXPORT","REVIEW"],"applicability":"APPLICABLE","authorized_narrowing":null,"consent":{"decided_at_utc":null,"receipt_sha256":null,"state":"NOT_REQUIRED"},"created_at_utc":"2026-09-13T00:00:00.000Z","degraded_state":null,"deidentification":{"method":null,"state":"NONE","transformation_receipt_sha256":null},"label_id":"privacy:917cd228a97cc242fe2e85e14d4b786f4fd442447106d45ef11d2d38df13c157","parent_receipt_sha256":"0540e2fe2659ffb5762abc35ffe0247a51e7badecbcebae4718e3a12389cfa57","personal_device_policy_sha256":"0540e2fe2659ffb5762abc35ffe0247a51e7badecbcebae4718e3a12389cfa57","privacy_label":"RESTRICTED","resource_id":"hw:v2:session:11111111111111111111111111111111:22222222222222222222222222222222","retention":{"action":"MANUAL_DELETE","expires_at_utc":null,"policy_id":"personal-device-until-deleted-v1"},"schema_version":"1.1.0","site_id":"hw:v2:site:00000000000000000000000000000000:11111111111111111111111111111111","source_label_sha256":[],"subject_ids":[],"target_kind":"SESSION","tenant_id":"tenant:synthetic-unit"}"#;

#[test]
fn explicit_personal_policy_needs_no_fabricated_participant_record() {
    let result = decode_personal_policy(POLICY, POLICY.len());
    assert!(result.is_ok(), "valid personal policy refused: {result:?}");
}

#[test]
fn personal_privacy_retains_manual_deletion_and_explicit_purpose_scope() {
    let policy = decode_personal_policy(POLICY, POLICY.len()).unwrap();
    let result = verify_personal_privacy(&policy, PERSONAL_PRIVACY, 4096);
    assert!(result.is_ok(), "valid personal privacy refused: {result:?}");
    assert_eq!(
        hex(&result.unwrap()),
        "e39135323ce81e67f7b08589b2713221c882f794be98d348df20aa50b44afd15"
    );
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

#[test]
fn rehashed_personal_privacy_cannot_change_scope_consent_purposes_or_retention() {
    let policy = decode_personal_policy(POLICY, POLICY.len()).unwrap();
    for (pointer, value) in [
        ("/consent/state", json!("GRANTED")),
        ("/consent/receipt_sha256", json!("0".repeat(64))),
        ("/consent/decided_at_utc", json!("2026-09-13T00:00:00.000Z")),
        ("/retention/action", json!("LEGAL_HOLD")),
        ("/retention/expires_at_utc", json!("2099-01-01T00:00:00Z")),
        ("/tenant_id", json!("tenant:another-unit")),
        ("/subject_ids", json!(["unapproved-participant"])),
        (
            "/allowed_purposes",
            json!(["CAPTURE", "DELETION", "EXPORT", "REVIEW", "SUPPORT"]),
        ),
        ("/privacy_label", json!("PUBLIC")),
        ("/personal_device_policy_sha256", json!("0".repeat(64))),
        ("/parent_receipt_sha256", Value::Null),
        ("/schema_version", json!("1.0.0")),
    ] {
        let mut changed: Value = serde_json::from_slice(PERSONAL_PRIVACY).unwrap();
        *changed.pointer_mut(pointer).unwrap() = value;
        changed.as_object_mut().unwrap().remove("label_id");
        changed["label_id"] = format!(
            "privacy:{:x}",
            Sha256::digest(serde_json::to_vec(&changed).unwrap())
        )
        .into();
        assert_eq!(
            verify_personal_privacy(&policy, &serde_json::to_vec(&changed).unwrap(), 4096),
            Err(Error::InvalidReceipt),
            "{pointer}"
        );
    }
    let duplicate = format!(
        "{{\"schema_version\":\"1.1.0\",{}",
        std::str::from_utf8(&PERSONAL_PRIVACY[1..]).unwrap()
    );
    assert_eq!(
        verify_personal_privacy(&policy, duplicate.as_bytes(), 4096),
        Err(Error::InvalidReceipt)
    );
    for maximum in [0, PERSONAL_PRIVACY.len() - 1, 1_048_577] {
        assert_eq!(
            verify_personal_privacy(&policy, PERSONAL_PRIVACY, maximum),
            Err(Error::ResourceLimit)
        );
    }
}

#[test]
#[ignore = "requires explicit private original Homewalk 3def personal export directory"]
fn original_3def_personal_documents_match_published_source_preimages() {
    let root = std::path::PathBuf::from(
        std::env::var_os("ENGRAM_PERSONAL_DEVICE_EXPORT")
            .expect("explicit original export directory"),
    );
    let read = |name: &str, expected: &str| {
        let bytes = std::fs::read(root.join(name)).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            expected,
            "original {name}"
        );
        bytes
    };
    let policy_wire = read(
        "personal-device-policy.json",
        "1b745ae5adc827b6943e4321f2daa95baa3e9554ec4fced4a54ce312b72b12ca",
    );
    let source = read(
        "personal-device-export-receipt.json",
        "36996065f9e440e5ffc35e535819938d9ebd58284a2e5f3dd3d82255edb23c90",
    );
    let privacy = read(
        "privacy.json",
        "0985376d22fab88e4a0d34865d2de4a0007493bb98cfe566c05e14a9f5712657",
    );
    let exported = read(
        "privacy-export-receipt.json",
        "db955a8f1fc38bb8ade55ba970228dd45654619c9878ac2e9a6dd5956106457c",
    );
    let policy = decode_personal_policy(&policy_wire, 4096).unwrap();
    let privacy_hash = verify_personal_privacy(&policy, &privacy, 4096).unwrap();
    let manifest_wire = read(
        "session-manifest.json",
        "45bbc10943296f8c0d11c01cc0d0157e84009af06c8be2477ab0aa0122c41aa3",
    );
    let manifest = engram_core::homewalk_native_manifest::decode_personal_session_manifest(
        &manifest_wire,
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_000_000, 64).unwrap(),
        &policy,
    )
    .unwrap();
    assert_eq!(manifest.privacy_canonical_bytes(), privacy);
    assert_eq!(manifest.participant_ids().len(), 0);
    let archive_hex = "69c73a0491b03466f0153bc7aaf6a60d26260bdb435e409ac84f21975a250e8b";
    let archive = std::array::from_fn(|index| {
        u8::from_str_radix(&archive_hex[index * 2..index * 2 + 2], 16).unwrap()
    });
    assert_eq!(
        verify_personal_export(&policy, &source, &exported, archive, privacy_hash, 4096),
        Ok(())
    );
}

#[test]
fn personal_export_binds_both_original_decisions_to_policy_archive_and_privacy() {
    let policy = decode_personal_policy(POLICY, POLICY.len()).unwrap();
    assert_eq!(
        verify_personal_export(
            &policy,
            SOURCE_EXPORT,
            PRIVACY_EXPORT,
            [0x55; 32],
            [0x44; 32],
            4096
        ),
        Ok(())
    );
}

#[test]
fn checked_policy_preserves_exact_scope_and_hash_without_debug_disclosure() {
    let policy = decode_personal_policy(POLICY, POLICY.len()).unwrap();
    assert_eq!(policy.tenant_id(), "tenant:synthetic-unit");
    assert_eq!(policy.created_at_utc(), "2026-09-13T00:00:00.000Z");
    let document: Value = serde_json::from_slice(POLICY).unwrap();
    assert_eq!(policy.site_id(), document["siteID"]);
    assert_eq!(policy.session_id(), document["sessionID"]);
    assert_eq!(policy.operator_id(), document["operatorID"]);
    assert_eq!(
        hex(policy.exact_sha256()),
        "0540e2fe2659ffb5762abc35ffe0247a51e7badecbcebae4718e3a12389cfa57"
    );
    assert_eq!(format!("{policy:?}"), "PersonalDevicePolicy([REDACTED])");
}

fn parse(family: &str, bytes: &[u8], maximum: usize) -> Result<(), Error> {
    let policy = decode_personal_policy(POLICY, POLICY.len()).unwrap();
    match family {
        "policy" => decode_personal_policy(bytes, maximum).map(|_| ()),
        "source" => verify_personal_export(
            &policy,
            bytes,
            PRIVACY_EXPORT,
            [0x55; 32],
            [0x44; 32],
            maximum,
        ),
        "privacy" => verify_personal_export(
            &policy,
            SOURCE_EXPORT,
            bytes,
            [0x55; 32],
            [0x44; 32],
            maximum,
        ),
        _ => panic!("unknown test family"),
    }
}

#[test]
fn personal_documents_are_closed_required_typed_and_duplicate_intolerant() {
    for (family, wire) in [
        ("policy", POLICY),
        ("source", SOURCE_EXPORT),
        ("privacy", PRIVACY_EXPORT),
    ] {
        let document: Value = serde_json::from_slice(wire).unwrap();
        for (key, value) in document.as_object().unwrap() {
            let mut omitted = document.clone();
            omitted.as_object_mut().unwrap().remove(key);
            assert_eq!(
                parse(family, &serde_json::to_vec(&omitted).unwrap(), 4096),
                Err(Error::InvalidShape),
                "missing {family}/{key}"
            );
            let duplicate = format!(
                "{{{}:{value},{}",
                serde_json::to_string(key).unwrap(),
                std::str::from_utf8(&wire[1..]).unwrap()
            );
            assert_eq!(
                parse(family, duplicate.as_bytes(), 4096),
                Err(Error::InvalidShape),
                "duplicate {family}/{key}"
            );
            let mut changed = document.clone();
            changed[key] = Value::Null;
            assert_eq!(
                parse(family, &serde_json::to_vec(&changed).unwrap(), 4096),
                Err(Error::InvalidShape),
                "null {family}/{key}"
            );
        }
        for key in [
            "current_consent",
            "capability",
            "qualified",
            "expires_at_utc",
            "participant_ids",
        ] {
            let mut changed = document.clone();
            changed[key] = json!(true);
            assert_eq!(
                parse(family, &serde_json::to_vec(&changed).unwrap(), 4096),
                Err(Error::InvalidShape),
                "extra {family}/{key}"
            );
        }
        for bytes in [b"null".as_slice(), b"[]", b"true", b"{}{}", b"\xff"] {
            assert_eq!(parse(family, bytes, 4096), Err(Error::InvalidShape));
        }
    }
}

fn rehash(mut value: Value) -> Vec<u8> {
    value
        .as_object_mut()
        .unwrap()
        .remove("operation_receipt_sha256");
    value["operation_receipt_sha256"] =
        format!("{:x}", Sha256::digest(serde_json::to_vec(&value).unwrap())).into();
    serde_json::to_vec(&value).unwrap()
}

#[test]
fn personal_policies_reject_changed_scope_and_operating_mode() {
    for (key, value) in [
        ("participantConsent", json!("GRANTED")),
        ("retention", json!("FOREVER")),
        ("transfer", json!("AUTOMATIC_UPLOAD")),
        ("schemaVersion", json!("homewalk.personal-device-policy/v2")),
        ("createdAtUTC", json!("1969-12-31T23:59:59Z")),
        ("tenantID", json!("tenant:private/escape")),
        (
            "sessionID",
            json!(format!(
                "hw:v2:session:{}:{}",
                "4".repeat(32),
                "2".repeat(32)
            )),
        ),
        (
            "operatorID",
            json!(format!(
                "hw:v2:participant:{}:{}",
                "4".repeat(32),
                "3".repeat(32)
            )),
        ),
    ] {
        let mut changed: Value = serde_json::from_slice(POLICY).unwrap();
        changed[key] = value;
        assert_eq!(
            parse("policy", &serde_json::to_vec(&changed).unwrap(), 4096),
            Err(Error::InvalidReceipt),
            "policy/{key}"
        );
    }
}

#[test]
fn rehashed_export_semantics_and_independent_digest_mismatches_refuse() {
    for (family, wire, key, value) in [
        ("source", SOURCE_EXPORT, "authorized", json!(false)),
        (
            "source",
            SOURCE_EXPORT,
            "participant_consent",
            json!("GRANTED"),
        ),
        ("source", SOURCE_EXPORT, "operation", json!("RETRIEVAL")),
        ("source", SOURCE_EXPORT, "purpose", json!("REVIEW")),
        ("source", SOURCE_EXPORT, "artifact_sha256", json!([])),
        (
            "source",
            SOURCE_EXPORT,
            "personal_device_policy_sha256",
            json!("0".repeat(64)),
        ),
        ("privacy", PRIVACY_EXPORT, "authorized", json!(false)),
        (
            "privacy",
            PRIVACY_EXPORT,
            "tenant_id",
            json!("tenant:another-unit"),
        ),
        (
            "privacy",
            PRIVACY_EXPORT,
            "label_sha256",
            json!("0".repeat(64)),
        ),
        ("privacy", PRIVACY_EXPORT, "schema_version", json!("1.0.0")),
        (
            "privacy",
            PRIVACY_EXPORT,
            "decision_code",
            json!("AUTHORIZED"),
        ),
        (
            "privacy",
            PRIVACY_EXPORT,
            "evaluated_at_utc",
            json!("2026-09-13T00:00:06.000Z"),
        ),
    ] {
        let mut changed: Value = serde_json::from_slice(wire).unwrap();
        changed[key] = value;
        assert_eq!(
            parse(family, &rehash(changed), 4096),
            Err(Error::InvalidReceipt),
            "{family}/{key}"
        );
    }
    for (family, wire, key) in [
        ("source", SOURCE_EXPORT, "access_receipt_sha256"),
        ("source", SOURCE_EXPORT, "operation_receipt_sha256"),
        ("privacy", PRIVACY_EXPORT, "operation_receipt_sha256"),
    ] {
        let mut changed: Value = serde_json::from_slice(wire).unwrap();
        changed[key] = json!("0".repeat(64));
        let bytes = if key == "access_receipt_sha256" {
            rehash(changed)
        } else {
            serde_json::to_vec(&changed).unwrap()
        };
        assert_eq!(
            parse(family, &bytes, 4096),
            Err(Error::HashMismatch),
            "{family}/{key}"
        );
    }
}

#[test]
fn personal_budgets_are_checked_before_parse_and_old_consent_contracts_stay_closed() {
    for (family, wire) in [
        ("policy", POLICY),
        ("source", SOURCE_EXPORT),
        ("privacy", PRIVACY_EXPORT),
    ] {
        assert_eq!(parse(family, wire, 0), Err(Error::ResourceLimit));
        assert_eq!(
            parse(family, wire, wire.len() - 1),
            Err(Error::ResourceLimit)
        );
        assert_eq!(parse(family, wire, 1_048_577), Err(Error::ResourceLimit));
        let mut excessive = wire.to_vec();
        excessive.resize(1_048_577, b' ');
        assert_eq!(
            parse(family, &excessive, 1_048_576),
            Err(Error::ResourceLimit)
        );
    }
    let mut changed = POLICY.to_vec();
    changed.push(b'\n');
    assert_eq!(parse("policy", &changed, 4096), Err(Error::HashMismatch));
    assert_eq!(
        decode_consent_receipt(SOURCE_EXPORT, 4096).map(|_| ()),
        Err(Error::InvalidShape)
    );
    assert_eq!(
        decode_export_receipt(PRIVACY_EXPORT, 4096).map(|_| ()),
        Err(Error::InvalidShape)
    );
}
