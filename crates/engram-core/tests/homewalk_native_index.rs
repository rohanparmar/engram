use engram_core::homewalk_native_index::{decode_package_index, EntryKind, NativeIndexError};
use sha2::{Digest, Sha256};

fn golden() -> Vec<u8> {
    decode_fixture(include_bytes!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-package-index.base64"
    ))
}

fn decode_fixture(encoded: &[u8]) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let mut bits = 0u32;
    let mut count = 0u8;
    for byte in encoded {
        if *byte == b'=' || byte.is_ascii_whitespace() {
            continue;
        }
        let value = alphabet.iter().position(|value| value == byte).unwrap();
        bits = (bits << 6) | u32::try_from(value).unwrap();
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push(((bits >> count) & 255) as u8);
        }
    }
    bytes
}

#[test]
fn independent_vectors_preserve_native_metadata_without_inventing_artifact_uniqueness() {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-index-vectors.json"
    ))
    .unwrap();
    for case in cases["cases"].as_array().unwrap() {
        let wire = decode_fixture(case["wire_base64"].as_str().unwrap().as_bytes());
        let index = decode_package_index(&wire, wire.len()).unwrap();
        assert_eq!(
            index.exact_sha256(),
            &digest(case["exact_sha256"].as_str().unwrap())
        );
        assert_eq!(
            index.index_sha256(),
            &digest(case["index_sha256"].as_str().unwrap())
        );
        assert_eq!(
            index.content_sha256(),
            &digest(case["content_sha256"].as_str().unwrap())
        );
        let artifact =
            "hw:v2:artifact:00112233445566778899aabbccddeeff:40000000000000000000000000000001";
        if case["name"] == "duplicate_artifact_identity_is_ambiguous" {
            assert!(matches!(
                index.entry_by_artifact_id(artifact),
                Err(NativeIndexError::AmbiguousArtifact)
            ));
        } else {
            assert!(index.entry_by_artifact_id(artifact).unwrap().is_some());
        }
        assert!(index.entry_by_artifact_id("absent").unwrap().is_none());
        if case["name"] == "not_applicable_preserved" {
            assert_eq!(index.applicability(), "NOT_APPLICABLE");
        }
    }
}

fn digest(value: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).unwrap())
}

fn reseal_index(value: &mut serde_json::Value) -> Vec<u8> {
    value.as_object_mut().unwrap().remove("index_sha256");
    value.sort_all_objects();
    let hash = format!("{:x}", Sha256::digest(serde_json::to_vec(value).unwrap()));
    value["index_sha256"] = hash.into();
    value.sort_all_objects();
    serde_json::to_vec(value).unwrap()
}

#[test]
fn both_native_hashes_are_verified_independently_of_raw_document_hash() {
    let mut value: serde_json::Value = serde_json::from_slice(&golden()).unwrap();
    value["index_sha256"] = "f".repeat(64).into();
    assert_eq!(
        decode_package_index(&serde_json::to_vec(&value).unwrap(), 100_000).unwrap_err(),
        NativeIndexError::HashMismatch
    );
    let mut value: serde_json::Value = serde_json::from_slice(&golden()).unwrap();
    value["entries"][0]["media_type"] = "application/octet-stream".into();
    let changed = reseal_index(&mut value);
    assert_eq!(
        decode_package_index(&changed, changed.len()).unwrap_err(),
        NativeIndexError::HashMismatch
    );
}

#[test]
fn native_constants_members_scope_compression_and_order_are_not_just_hashes() {
    for (pointer, replacement) in [
        ("/archive_format", serde_json::json!("ZIP")),
        ("/canonicalization", serde_json::json!("JCS")),
        ("/compression_profile", serde_json::json!("OTHER")),
        ("/schema_version", serde_json::json!("1.0.1")),
        ("/package_format_version", serde_json::json!("2.0.0")),
        ("/limits/max_entries", serde_json::json!(65535)),
        ("/session_id", serde_json::json!("hw:v2:session:00000000000000000000000000000000:20000000000000000000000000000001")),
        ("/parent_receipt_sha256", serde_json::json!("G".repeat(64))),
        ("/entries/0/path", serde_json::json!("../escape")),
        ("/entries/0/path", serde_json::json!("artifacts/sha256/00/99337c40e4784701272a6217dc5d6a33bc59beb743ed12a72e976495fbb8da9c")),
        ("/entries/0/artifact_id", serde_json::json!("hw:v2:artifact:11112233445566778899aabbccddeeff:40000000000000000000000000000001")),
        ("/entries/0/artifact_id", serde_json::Value::Null),
        ("/entries/0/media_type", serde_json::json!("Application/JSON")),
        ("/entries/0/privacy_label", serde_json::json!("PRIVATE")),
        ("/privacy_label", serde_json::json!("RESTRICTED")),
        ("/entries/0/applicability", serde_json::json!("DEGRADED")),
        ("/entries/0/degraded_state", serde_json::json!("unrequested")),
        ("/entries/0/stored_size_bytes", serde_json::json!(6827)),
        ("/entries/2/compression", serde_json::json!("STORE")),
        ("/entries/2/stored_size_bytes", serde_json::json!(0)),
        ("/entries/2/stored_size_bytes", serde_json::json!(7)),
        ("/entries/2/uncompressed_size_bytes", serde_json::json!(0)),
        ("/entries/4/content_sha256", serde_json::json!("a".repeat(64))),
        ("/entries/0/parent_sha256", serde_json::json!(["b".repeat(64), "a".repeat(64)])),
        ("/entries/0/parent_sha256", serde_json::json!(["a".repeat(64), "a".repeat(64)])),
    ] {
        let mut value: serde_json::Value = serde_json::from_slice(&golden()).unwrap();
        *value.pointer_mut(pointer).unwrap() = replacement;
        let wire = reseal_index(&mut value);
        assert_eq!(decode_package_index(&wire, wire.len()).unwrap_err(), NativeIndexError::InvalidIndex, "{pointer}");
    }
    let mut value: serde_json::Value = serde_json::from_slice(&golden()).unwrap();
    value["entries"].as_array_mut().unwrap().swap(0, 1);
    let wire = reseal_index(&mut value);
    assert_eq!(
        decode_package_index(&wire, wire.len()).unwrap_err(),
        NativeIndexError::InvalidIndex
    );
}

#[test]
fn exact_closed_json_and_explicit_preparse_budget_are_required() {
    let wire = golden();
    for budget in [0, wire.len() - 1] {
        assert_eq!(
            decode_package_index(&wire, budget).unwrap_err(),
            NativeIndexError::ResourceLimit
        );
    }
    for changed in [
        [wire.clone(), b"\n".to_vec()].concat(),
        String::from_utf8(wire.clone()).unwrap().replacen('{', "{\"extra\":null,", 1).into_bytes(),
        String::from_utf8(wire.clone()).unwrap().replacen('{', "{\"schema_version\":\"1.0.0\",", 1).into_bytes(),
        String::from_utf8(wire.clone()).unwrap().replacen("\"extensions\":{", "\"extensions\":{\"x-fixture-license\":\"6e237c55b0583cb7bba05562316c54b0a105aba04775017e2253237b9a64613c\",", 1).into_bytes(),
        String::from_utf8(wire.clone()).unwrap().replacen("\"degraded_state\":null,", "", 1).into_bytes(),
        String::from_utf8(wire.clone()).unwrap().replacen("7324", "7324.0", 1).into_bytes(),
        String::from_utf8(wire.clone()).unwrap().replacen("65536", "6.5536e4", 1).into_bytes(),
        String::from_utf8(wire.clone()).unwrap().replacen("7324", "18446744073709551616", 1).into_bytes(),
    ] {
        assert!(decode_package_index(&changed, changed.len()).is_err());
    }
    let mut value: serde_json::Value = serde_json::from_slice(&wire).unwrap();
    value["entries"][0]["uncompressed_size_bytes"] = u64::MAX.into();
    let changed = reseal_index(&mut value);
    assert_eq!(
        decode_package_index(&changed, changed.len()).unwrap_err(),
        NativeIndexError::ResourceLimit
    );
}

fn changed_error(value: &mut serde_json::Value) -> NativeIndexError {
    let wire = reseal_index(value);
    decode_package_index(&wire, wire.len()).unwrap_err()
}

#[test]
fn resource_checks_are_isolated_from_hash_failure_with_exact_endpoint_controls() {
    let source: serde_json::Value = serde_json::from_slice(&golden()).unwrap();
    let mut value = source.clone();
    value["entries"][0]["parent_sha256"] =
        serde_json::json!((0..128).map(|i| format!("{i:064x}")).collect::<Vec<_>>());
    assert_eq!(changed_error(&mut value), NativeIndexError::HashMismatch);
    value["entries"][0]["parent_sha256"]
        .as_array_mut()
        .unwrap()
        .push(format!("{:064x}", 128).into());
    assert_eq!(changed_error(&mut value), NativeIndexError::ResourceLimit);
    let mut value = source.clone();
    value["extensions"] = (0..32)
        .map(|i| (format!("x-key{i}"), serde_json::json!("a".repeat(64))))
        .collect::<serde_json::Map<_, _>>()
        .into();
    assert_eq!(changed_error(&mut value), NativeIndexError::HashMismatch);
    value["extensions"]["x-next"] = "a".repeat(64).into();
    assert_eq!(changed_error(&mut value), NativeIndexError::ResourceLimit);
    let mut value = source.clone();
    value["applicability"] = "DEGRADED".into();
    value["degraded_state"] = "é".repeat(128).into();
    assert_eq!(changed_error(&mut value), NativeIndexError::HashMismatch);
    value["degraded_state"] = ("é".repeat(128) + "x").into();
    assert_eq!(changed_error(&mut value), NativeIndexError::InvalidIndex);
    let mut value = source;
    let mut manifest = value["entries"][4].clone();
    manifest["uncompressed_size_bytes"] = 0.into();
    manifest["stored_size_bytes"] = 0.into();
    let artifact = value["entries"][0].clone();
    let mut entries = Vec::new();
    for i in 0..8 {
        let mut entry = artifact.clone();
        entry["content_sha256"] = format!("{i:064x}").into();
        entry["path"] = format!("artifacts/sha256/00/{i:064x}").into();
        entry["stored_size_bytes"] = 68_719_476_736u64.into();
        entry["uncompressed_size_bytes"] = 68_719_476_736u64.into();
        entries.push(entry);
    }
    entries.push(manifest);
    value["entries"] = entries.into();
    assert_eq!(changed_error(&mut value), NativeIndexError::HashMismatch);
    value["entries"][8]["stored_size_bytes"] = 1.into();
    value["entries"][8]["uncompressed_size_bytes"] = 1.into();
    assert_eq!(changed_error(&mut value), NativeIndexError::ResourceLimit);
}

#[test]
fn entry_count_limit_is_inclusive_and_does_not_normalize_duplicate_paths() {
    let mut value: serde_json::Value = serde_json::from_slice(&golden()).unwrap();
    let mut prototype = value["entries"][5].clone();
    prototype["parent_sha256"] = serde_json::json!([]);
    prototype["stored_size_bytes"] = 0.into();
    prototype["uncompressed_size_bytes"] = 0.into();
    let mut entries = vec![value["entries"][4].clone()];
    for i in 0..65_535 {
        let mut entry = prototype.clone();
        entry["content_sha256"] = format!("{i:064x}").into();
        entry["path"] = format!("receipts/{i:064x}.json").into();
        entries.push(entry);
    }
    value["entries"] = entries.into();
    assert_eq!(changed_error(&mut value), NativeIndexError::HashMismatch);
    let mut extra = prototype;
    extra["content_sha256"] = format!("{:064x}", 65_535).into();
    extra["path"] = format!("receipts/{:064x}.json", 65_535).into();
    value["entries"].as_array_mut().unwrap().push(extra);
    assert_eq!(changed_error(&mut value), NativeIndexError::ResourceLimit);
    value["entries"].as_array_mut().unwrap().truncate(3);
    value["entries"][2] = value["entries"][1].clone();
    assert_eq!(changed_error(&mut value), NativeIndexError::InvalidIndex);
}

#[test]
fn pinned_native_index_preserves_three_distinct_hash_domains_and_exact_members() {
    let wire = golden();
    let index = decode_package_index(&wire, wire.len()).unwrap();
    assert_eq!(format!("{index:?}"), "PackageIndex([REDACTED])");
    assert_eq!(index.exact_bytes(), wire);
    assert_eq!(
        index.exact_sha256(),
        &digest("fec86d65b92ec14089581f0cdd51e0f532082bd38fd3e1bab9b3a7cb42e7e947")
    );
    assert_eq!(
        index.index_sha256(),
        &digest("15e1488cdaeec1531442a0b316db49c2d5c17eeff6351ce07f9dac515550be9e")
    );
    assert_eq!(
        index.content_sha256(),
        &digest("29f724bd2337e54a803e8d8d1e7b5ec4f90391b35b07300cad881f6a2283a9ae")
    );
    assert_eq!(index.entries().len(), 8);
    assert_eq!(
        index.session_id(),
        "hw:v2:session:00112233445566778899aabbccddeeff:20000000000000000000000000000001"
    );
    let manifest = index.entry_by_path("manifest/session.json").unwrap();
    assert_eq!(manifest.kind(), EntryKind::SessionManifest);
    assert_eq!(manifest.uncompressed_size_bytes(), 7324);
    assert_eq!(manifest.stored_size_bytes(), 7326);
    assert_eq!(
        manifest.content_sha256(),
        "9e52d332034272ef7c8d9021ee4df21e5acf37dbf2d198920a8b409f88051820"
    );
    assert!(manifest.artifact_id().is_none());
}
