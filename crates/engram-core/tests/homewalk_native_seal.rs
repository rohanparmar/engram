use engram_core::homewalk_native_archive::NativeArchive;
use engram_core::homewalk_native_archive::{decode_native_archive, NativeArchiveLimits};
use engram_core::homewalk_native_index::decode_package_index;
use engram_core::homewalk_native_seal::{
    verify_package_receipts, NativeAuthenticationConsistency, NativePackageReceiptConsistency,
    NativeSealAuthenticationInput, NativeSealError,
};
use engram_core::homewalk_native_tree::{
    verify_full_hash_tree, NativeTreeConsistency, NativeTreeInputs, NativeTreeLimits,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn decode(encoded: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bits, mut count) = (0u32, 0u8);
    let mut output = Vec::new();
    for c in encoded.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | u32::try_from(alphabet.iter().position(|v| *v == c).unwrap()).unwrap();
        count += 6;
        if count >= 8 {
            count -= 8;
            output.push(u8::try_from((bits >> count) & 255).unwrap());
        }
    }
    output
}

fn fixture() -> Value {
    serde_json::from_str::<Value>(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/native-seal.json"
    ))
    .unwrap()["composition"]
        .clone()
}

fn composition<T>(c: &Value, f: impl FnOnce(&NativeArchive<'_>, &NativeTreeConsistency) -> T) -> T {
    let raw = decode(c["archive_base64"].as_str().unwrap());
    let archive = decode_native_archive(
        &raw,
        NativeArchiveLimits {
            max_archive_bytes: 67_108_864,
            max_decoded_bytes: 67_108_864,
            max_members: 65_536,
        },
    )
    .unwrap();
    let members = archive
        .members()
        .iter()
        .map(|v| (v.path(), v.decoded_bytes()))
        .collect();
    let archive_identity = hex(c["archive_sha256"].as_str().unwrap());
    let tree = verify_full_hash_tree(
        NativeTreeInputs {
            tree_document: c["tree_utf8"].as_str().unwrap().as_bytes(),
            verification_document: c["projection_utf8"].as_str().unwrap().as_bytes(),
            archive_sha256: archive_identity.as_slice().try_into().unwrap(),
            index: archive.index(),
            members: &members,
        },
        NativeTreeLimits {
            max_document_bytes: 1_048_576,
            max_json_nodes: 10000,
            max_json_depth: 64,
            max_leaves: 1000,
            max_tree_nodes: 2000,
            max_parent_digests: 1024,
            max_member_bytes: 67_108_864,
            max_selected_bytes: 67_108_864,
            max_leaf_bytes: 1_073_741_824,
        },
    )
    .unwrap();
    f(&archive, &tree)
}

fn hex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|v| u8::from_str_radix(std::str::from_utf8(v).unwrap(), 16).unwrap())
        .collect()
}
fn check(
    c: &Value,
    receipt: &Value,
    maximum: usize,
) -> Result<NativePackageReceiptConsistency, NativeSealError> {
    let key = receipt["key_hex"].as_str().map(hex);
    let auth = key
        .as_ref()
        .map_or(NativeSealAuthenticationInput::NotConfigured, |secret| {
            NativeSealAuthenticationInput::Hmac {
                expected_key_id: receipt["expected_key_id"].as_str().unwrap(),
                secret,
            }
        });
    composition(c, |archive, tree| {
        verify_package_receipts(
            receipt["seal_utf8"].as_str().unwrap().as_bytes(),
            receipt["verification_utf8"].as_str().unwrap().as_bytes(),
            archive,
            tree,
            auth,
            maximum,
        )
    })
}
fn change(receipt: &Value, target: &str, action: impl FnOnce(&mut Value)) -> Value {
    let mut result = receipt.clone();
    let mut doc: Value = serde_json::from_str(result[target].as_str().unwrap()).unwrap();
    action(&mut doc);
    result[target] = serde_json::to_string(&doc).unwrap().into();
    result
}

#[test]
fn actual_archive_tree_and_independent_receipts_compose_without_authorizing_import() {
    let c = fixture();
    for receipt in c["receipts"].as_array().unwrap() {
        let result = check(&c, receipt, 1_048_576).unwrap();
        assert_eq!(
            result.authentication(),
            if receipt["key_hex"].is_null() {
                NativeAuthenticationConsistency::NotConfigured
            } else {
                NativeAuthenticationConsistency::HmacMatched
            }
        );
        assert_eq!(result.seal_receipt_sha256_hex(), receipt["expected_seal"]);
        assert_eq!(
            result.verification_receipt_sha256_hex(),
            receipt["expected_verification"]
        );
        assert_eq!(
            result.unsigned_receipt_sha256_hex(),
            receipt["expected_unsigned"]
        );
        assert_eq!(
            *result.seal_exact_sha256(),
            <[u8; 32]>::from(Sha256::digest(
                receipt["seal_utf8"].as_str().unwrap().as_bytes()
            ))
        );
        assert_ne!(
            result.seal_exact_sha256().as_slice(),
            hex(result.seal_receipt_sha256_hex())
        );
    }
}

#[test]
fn rehashed_authentication_destination_order_and_collection_counterexamples_fail() {
    let c = fixture();
    for (i, receipt) in c["invalid_receipts"].as_array().unwrap().iter().enumerate() {
        assert!(
            check(&c, receipt, 1_048_576).is_err(),
            "independent counterexample {i}"
        );
    }
}

#[test]
fn every_unhashed_or_copied_receipt_field_is_checked_independently() {
    let c = fixture();
    for target in ["seal_utf8", "verification_utf8"] {
        for (field, value) in [("session_id", json!("hw:v2:session:00112233445566778899aabbccddeeff:20000000000000000000000000000002")), ("privacy_label", json!("PUBLIC")), ("applicability", json!("NOT_APPLICABLE")), ("degraded_state", json!("changed")), ("parent_receipt_sha256", Value::Null), ("status", json!("FAIL")), ("operation_id", json!("changed")), ("schema_version", json!("2.0.0")), ("archive_size_bytes", json!(67_108_864)), ("index_sha256", json!("f".repeat(64))), ("logical_root_sha256", json!("f".repeat(64))), ("hash_tree_root_sha256", json!("f".repeat(64))), ("receipt_sha256", json!("f".repeat(64)))] {
            let r = change(&c["receipts"][0], target, |v| v[field] = value);
            assert!(check(&c, &r, 1_048_576).is_err(), "{target} {field}");
        }
    }
    for value in [0, 1, 135_266_304, 135_266_305] {
        let r = change(&c["receipts"][0], "seal_utf8", |v| {
            v["required_space_bytes"] = value.into();
        });
        assert!(check(&c, &r, 1_048_576).is_err());
    }
    for value in [0, 1, 549_755_813_888u64, 549_755_813_889] {
        let r = change(&c["receipts"][0], "verification_utf8", |v| {
            v["total_uncompressed_bytes"] = value.into();
        });
        assert!(check(&c, &r, 1_048_576).is_err());
    }
}

#[test]
fn missing_unknown_duplicate_and_type_invalid_fields_never_default() {
    let c = fixture();
    let r = &c["receipts"][1];
    for target in ["seal_utf8", "verification_utf8"] {
        let doc: Value = serde_json::from_str(r[target].as_str().unwrap()).unwrap();
        for field in doc.as_object().unwrap().keys() {
            let missing = change(r, target, |v| {
                v.as_object_mut().unwrap().remove(field);
            });
            assert!(
                check(&c, &missing, 1_048_576).is_err(),
                "missing {target} {field}"
            );
            let mut duplicate = r.clone();
            duplicate[target] = format!(
                "{{{}:{},{}",
                serde_json::to_string(field).unwrap(),
                doc[field],
                &r[target].as_str().unwrap()[1..]
            )
            .into();
            assert!(
                check(&c, &duplicate, 1_048_576).is_err(),
                "duplicate {target} {field}"
            );
        }
        let unknown = change(r, target, |v| v["unrecognized-critical"] = true.into());
        assert!(check(&c, &unknown, 1_048_576).is_err());
        let boolean = change(r, target, |v| v["archive_size_bytes"] = true.into());
        assert!(check(&c, &boolean, 1_048_576).is_err());
    }
}

#[test]
fn exact_receipt_byte_budget_and_global_ceiling_are_inclusive() {
    let c = fixture();
    for target in ["seal_utf8", "verification_utf8"] {
        let mut r = c["receipts"][0].clone();
        let mut raw = r[target].as_str().unwrap().to_owned();
        raw.extend(std::iter::repeat_n(' ', 1_048_576 - raw.len()));
        r[target] = raw.clone().into();
        assert!(check(&c, &r, 1_048_576).is_ok());
        assert!(check(&c, &r, 1_048_575).is_err());
        r[target] = (raw + " ").into();
        assert!(check(&c, &r, 1_048_576).is_err());
    }
    for maximum in [0, 1, 1_048_577, usize::MAX] {
        assert!(check(&c, &c["receipts"][0], maximum).is_err());
    }
}

#[test]
fn secret_presence_key_identity_and_secret_value_are_not_receipt_assertions() {
    let c = fixture();
    composition(&c, |archive, tree| {
        let unsigned = &c["receipts"][0];
        let signed = &c["receipts"][1];
        for (r, auth) in [
            (signed, NativeSealAuthenticationInput::NotConfigured),
            (
                unsigned,
                NativeSealAuthenticationInput::Hmac {
                    expected_key_id: "synthetic-receiver-key",
                    secret: &[0; 32],
                },
            ),
            (
                signed,
                NativeSealAuthenticationInput::Hmac {
                    expected_key_id: "wrong-key",
                    secret: &(0..32).collect::<Vec<_>>(),
                },
            ),
            (
                signed,
                NativeSealAuthenticationInput::Hmac {
                    expected_key_id: "synthetic-receiver-key",
                    secret: &[0; 32],
                },
            ),
        ] {
            assert!(verify_package_receipts(
                r["seal_utf8"].as_str().unwrap().as_bytes(),
                r["verification_utf8"].as_str().unwrap().as_bytes(),
                archive,
                tree,
                auth,
                1_048_576
            )
            .is_err());
        }
    });
    let forged_status = change(&c["receipts"][0], "verification_utf8", |v| {
        v["authentication_status"] = "VERIFIED".into();
    });
    assert!(check(&c, &forged_status, 1_048_576).is_err());
}

#[test]
fn full_tree_result_cannot_be_rebound_to_another_archive() {
    let mut c = fixture();
    c["archive_sha256"] = "f".repeat(64).into();
    let mut projection: Value =
        serde_json::from_str(c["projection_utf8"].as_str().unwrap()).unwrap();
    projection["archive_sha256"] = c["archive_sha256"].clone();
    c["projection_utf8"] = serde_json::to_string(&projection).unwrap().into();
    assert_eq!(
        check(&c, &c["receipts"][0], 1_048_576).unwrap_err(),
        NativeSealError::MetadataMismatch
    );
}

#[test]
fn relabelled_archive_digest_cannot_substitute_another_checked_index_and_member_set() {
    let all: Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/native-seal.json"
    ))
    .unwrap();
    let substitute = &all["cross_index_substitution"];
    let other = &substitute["other_tree"];
    let receipt = &substitute["receipt"];
    composition(&all["composition"], |archive, _| {
        let index =
            decode_package_index(other["index_utf8"].as_str().unwrap().as_bytes(), 1_048_576)
                .unwrap();
        assert_ne!(index.exact_sha256(), archive.index().exact_sha256());
        let owned: std::collections::BTreeMap<_, _> = other["members"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(path, bytes)| (path.as_str(), decode(bytes.as_str().unwrap())))
            .collect();
        let members = owned
            .iter()
            .map(|(path, bytes)| (*path, bytes.as_slice()))
            .collect();
        let projection: Value =
            serde_json::from_str(other["projection_utf8"].as_str().unwrap()).unwrap();
        let final_path = projection["leaf_bindings"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["member_path"]
            .as_str()
            .unwrap();
        assert!(archive.member_by_path(final_path).is_none());
        let tree = verify_full_hash_tree(
            NativeTreeInputs {
                tree_document: other["tree_utf8"].as_str().unwrap().as_bytes(),
                verification_document: other["projection_utf8"].as_str().unwrap().as_bytes(),
                archive_sha256: archive.archive_sha256(),
                index: &index,
                members: &members,
            },
            NativeTreeLimits {
                max_document_bytes: 1_048_576,
                max_json_nodes: 10_000,
                max_json_depth: 64,
                max_leaves: 1_000,
                max_tree_nodes: 2_000,
                max_parent_digests: 1024,
                max_member_bytes: 67_108_864,
                max_selected_bytes: 67_108_864,
                max_leaf_bytes: 1_073_741_824,
            },
        )
        .unwrap();
        assert_eq!(tree.archive_sha256(), archive.archive_sha256());
        assert_eq!(tree.index_exact_sha256(), index.exact_sha256());
        assert_eq!(
            verify_package_receipts(
                receipt["seal_utf8"].as_str().unwrap().as_bytes(),
                receipt["verification_utf8"].as_str().unwrap().as_bytes(),
                archive,
                &tree,
                NativeSealAuthenticationInput::NotConfigured,
                1_048_576
            )
            .unwrap_err(),
            NativeSealError::MetadataMismatch
        );
    });
}

#[test]
fn destination_directory_cannot_supply_the_required_nonempty_file_basename() {
    let all: Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/native-seal.json"
    ))
    .unwrap();
    let receipt = &all["empty_basename_receipt"];
    let document: Value = serde_json::from_str(receipt["seal_utf8"].as_str().unwrap()).unwrap();
    assert_eq!(document["destination_path"], "a/.homewalk");
    assert_eq!(
        check(&all["composition"], receipt, 1_048_576).unwrap_err(),
        NativeSealError::InvalidShape
    );
    for positive in all["basename_positive_receipts"].as_array().unwrap() {
        assert!(check(&all["composition"], positive, 1_048_576).is_ok());
    }
}

#[test]
fn diagnostics_and_debug_never_reveal_private_receipts_or_keys() {
    let c = fixture();
    assert_eq!(
        format!("{:?}", check(&c, &c["receipts"][1], 1_048_576).unwrap()),
        "NativePackageReceiptConsistency([REDACTED])"
    );
    let input = NativeSealAuthenticationInput::Hmac {
        expected_key_id: "private-key",
        secret: b"private-secret",
    };
    assert_eq!(
        format!("{input:?}"),
        "NativeSealAuthenticationInput([REDACTED])"
    );
    assert_eq!(
        NativeSealError::AuthenticationMismatch.to_string(),
        "native package receipt consistency: AuthenticationMismatch"
    );
}

#[test]
fn actual_65536_member_receipt_and_complete_65537_member_counterexample() {
    for (name, count) in [("members", 65_536), ("members-over-limit", 65_537)] {
        let output = std::process::Command::new("python3")
            .args([
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../tests/homewalk_demo/generate_native_seal.py"
                ),
                "--boundary",
                name,
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let c: Value = serde_json::from_slice(&output.stdout).unwrap();
        let verification: Value =
            serde_json::from_str(c["receipts"][0]["verification_utf8"].as_str().unwrap()).unwrap();
        assert_eq!(verification["member_count"], count);
        if count == 65_536 {
            assert!(check(&c, &c["receipts"][0], 1_048_576).is_ok());
        } else {
            let raw = decode(c["archive_base64"].as_str().unwrap());
            assert!(decode_native_archive(
                &raw,
                NativeArchiveLimits {
                    max_archive_bytes: 67_108_864,
                    max_decoded_bytes: 67_108_864,
                    max_members: 65_536
                }
            )
            .is_err());
        }
    }
}

#[test]
fn actual_64_mib_archive_receipts_compose_at_native_byte_endpoint() {
    let output = std::process::Command::new("python3")
        .args([
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/homewalk_demo/generate_native_seal.py"
            ),
            "--boundary",
            "archive",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let c: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut raw = decode(c["archive_base64"].as_str().unwrap());
    assert_eq!(raw.len(), 67_108_864);
    assert!(check(&c, &c["receipts"][0], 1_048_576).is_ok());
    raw.push(0);
    assert!(decode_native_archive(
        &raw,
        NativeArchiveLimits {
            max_archive_bytes: 67_108_864,
            max_decoded_bytes: 67_108_864,
            max_members: 65_536
        }
    )
    .is_err());
}
