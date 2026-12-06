use engram_core::homewalk_native_index::decode_package_index;
use engram_core::homewalk_native_tree::{
    verify_full_hash_tree, NativeTreeConsistency, NativeTreeError, NativeTreeInputs,
    NativeTreeLimits,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn decode(encoded: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut bits, mut count) = (0u32, 0u8);
    for c in encoded.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | u32::try_from(alphabet.iter().position(|v| *v == c).unwrap()).unwrap();
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push(u8::try_from((bits >> count) & 255).unwrap());
        }
    }
    out
}

fn cases() -> Vec<Value> {
    serde_json::from_str::<Value>(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-tree.json"
    ))
    .unwrap()["cases"]
        .as_array()
        .unwrap()
        .clone()
}

fn verify(
    case: &Value,
    limits: NativeTreeLimits,
) -> Result<NativeTreeConsistency, NativeTreeError> {
    let index =
        decode_package_index(case["index_utf8"].as_str().unwrap().as_bytes(), 100_000).unwrap();
    let owned: BTreeMap<_, _> = case["members"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.as_str(), decode(v.as_str().unwrap())))
        .collect();
    let members = owned.iter().map(|(k, v)| (*k, v.as_slice())).collect();
    verify_full_hash_tree(
        NativeTreeInputs {
            tree_document: case["tree_utf8"].as_str().unwrap().as_bytes(),
            verification_document: case["projection_utf8"].as_str().unwrap().as_bytes(),
            archive_sha256: &digest(case["archive_sha256"].as_str().unwrap()),
            index: &index,
            members: &members,
        },
        limits,
    )
}

fn projection(case: &mut Value, change: impl FnOnce(&mut Value)) {
    let mut document: Value =
        serde_json::from_str(case["projection_utf8"].as_str().unwrap()).unwrap();
    change(&mut document);
    case["projection_utf8"] = serde_json::to_string(&document).unwrap().into();
}

fn tree(case: &mut Value, change: impl FnOnce(&mut Value)) {
    let mut document: Value = serde_json::from_str(case["tree_utf8"].as_str().unwrap()).unwrap();
    change(&mut document);
    let raw = serde_json::to_string(&document).unwrap();
    let hash = format!("{:x}", Sha256::digest(raw.as_bytes()));
    case["tree_utf8"] = raw.into();
    projection(case, |v| v["hash_tree_exact_sha256"] = hash.into());
}

#[test]
fn original_request_privacy_is_not_recovered_from_the_strictest_leaf_label() {
    let c = cases();
    let a = verify(&c[0], limits()).unwrap();
    let b = verify(&c[3], limits()).unwrap();
    assert_eq!(a.root_sha256(), b.root_sha256());
    assert_eq!(a.tree_sha256(), b.tree_sha256());
    assert_ne!(a.input_sha256(), b.input_sha256());
    assert_ne!(a.native_receipt_sha256(), b.native_receipt_sha256());
    let mut changed = c[0].clone();
    projection(&mut changed, |v| {
        v["build_request"]["privacy_label"] = "CONFIDENTIAL".into();
    });
    assert_eq!(
        verify(&changed, limits()).unwrap_err(),
        NativeTreeError::ScopeMismatch
    );
}

#[test]
fn every_leaf_class_and_every_node_is_rebuilt_not_selected_proof_or_copied_roots() {
    for leaf in 0..7 {
        for field in ["content_sha256", "leaf_sha256"] {
            let mut c = cases()[0].clone();
            tree(&mut c, |v| v["leaves"][leaf][field] = "f".repeat(64).into());
            assert!(verify(&c, limits()).is_err(), "leaf {leaf} {field}");
        }
    }
    let original: Value = serde_json::from_str(cases()[0]["tree_utf8"].as_str().unwrap()).unwrap();
    for (level, row) in original["levels"].as_array().unwrap().iter().enumerate() {
        for node in 0..row.as_array().unwrap().len() {
            let mut c = cases()[0].clone();
            tree(&mut c, |v| {
                v["levels"][level][node]["node_sha256"] = "f".repeat(64).into();
            });
            assert_eq!(
                verify(&c, limits()).unwrap_err(),
                NativeTreeError::HashMismatch
            );
        }
    }
    for field in ["content_root_sha256", "root_sha256", "tree_sha256"] {
        let mut c = cases()[0].clone();
        tree(&mut c, |v| v[field] = "f".repeat(64).into());
        assert_eq!(
            verify(&c, limits()).unwrap_err(),
            NativeTreeError::HashMismatch
        );
    }
}

#[test]
fn unhashed_native_receipt_metadata_and_all_hash_fields_are_checked() {
    for target in ["native_receipt", "receipt"] {
        for (field, value) in [
            (
                "operation_id",
                json!("hash-tree-verify-ffffffffffffffffffffffff"),
            ),
            ("status", json!("FAIL")),
            ("input_sha256", json!("f".repeat(64))),
            ("receipt_sha256", json!("f".repeat(64))),
            ("privacy_label", json!("PUBLIC")),
            ("parent_receipt_sha256", Value::Null),
            ("applicability", json!("NOT_APPLICABLE")),
            ("degraded_state", json!("changed")),
        ] {
            let mut c = cases()[0].clone();
            if target == "native_receipt" {
                projection(&mut c, |v| v[target][field] = value);
            } else {
                tree(&mut c, |v| v[target][field] = value);
            }
            assert!(verify(&c, limits()).is_err(), "{target}.{field}");
        }
    }
    for field in ["expected_root_sha256", "actual_root_sha256"] {
        let mut c = cases()[0].clone();
        projection(&mut c, |v| {
            v["native_receipt"][field] = "f".repeat(64).into();
        });
        assert_eq!(
            verify(&c, limits()).unwrap_err(),
            NativeTreeError::InvalidReceipt
        );
    }
    let mut c = cases()[0].clone();
    projection(&mut c, |v| {
        v["native_receipt"]["failing_subtree"] = json!({"code":"LEAF_MISMATCH"});
    });
    assert!(verify(&c, limits()).is_err());
}

#[test]
fn bindings_are_exhaustive_ordered_and_checked_original_byte_ranges() {
    for change in 0..7 {
        let mut c = cases()[0].clone();
        projection(&mut c, |v| match change {
            0 => {
                v["leaf_bindings"].as_array_mut().unwrap().pop();
            }
            1 => v["leaf_bindings"][1]["leaf_index"] = 0.into(),
            2 => v["leaf_bindings"][0]["member_path"] = "logical/record".into(),
            3 => v["leaf_bindings"][0]["offset_bytes"] = u64::MAX.into(),
            4 => v["leaf_bindings"][0]["length_bytes"] = 0.into(),
            5 => v["leaf_bindings"][2]["offset_bytes"] = 0.into(),
            _ => v["leaf_bindings"].as_array_mut().unwrap().swap(0, 1),
        });
        assert!(verify(&c, limits()).is_err(), "binding mutation {change}");
    }
    let mut c = cases()[0].clone();
    c["members"]
        .as_object_mut()
        .unwrap()
        .remove("index/package-index.json");
    assert_eq!(
        verify(&c, limits()).unwrap_err(),
        NativeTreeError::MemberMismatch
    );
    let mut c = cases()[0].clone();
    c["members"]["extra"] = "YQ==".into();
    assert_eq!(
        verify(&c, limits()).unwrap_err(),
        NativeTreeError::MemberMismatch
    );
    for path in cases()[0]["members"].as_object().unwrap().keys() {
        let mut c = cases()[0].clone();
        c["members"][path] = "YQ==".into();
        assert_eq!(
            verify(&c, limits()).unwrap_err(),
            NativeTreeError::MemberMismatch
        );
    }
}

#[test]
fn unknown_duplicate_missing_and_noninteger_json_fail_closed() {
    for (pointer, value) in [
        (
            "/contract_version",
            json!("engram.homewalk-tree-verification-document/v2"),
        ),
        ("/final_receipt_payload_profile", json!("autodetect")),
        ("/build_request/schema_version", json!("2.0.0")),
        (
            "/build_request/session_id",
            json!(
                "hw:v2:session:00112233445566778899aabbccddeeff:20000000000000000000000000000002"
            ),
        ),
        ("/leaf_bindings/0/offset_bytes", json!(1.0)),
    ] {
        let mut c = cases()[0].clone();
        projection(&mut c, |v| *v.pointer_mut(pointer).unwrap() = value);
        assert!(verify(&c, limits()).is_err(), "{pointer}");
    }
    for field in ["parent_receipt_sha256", "degraded_state"] {
        let mut c = cases()[0].clone();
        projection(&mut c, |v| {
            v["build_request"].as_object_mut().unwrap().remove(field);
        });
        assert!(verify(&c, limits()).is_err(), "missing {field}");
    }
    let mut c = cases()[0].clone();
    projection(&mut c, |v| {
        v["native_receipt"]
            .as_object_mut()
            .unwrap()
            .remove("failing_subtree");
    });
    assert!(verify(&c, limits()).is_err());
    let mut c = cases()[0].clone();
    projection(&mut c, |v| v["qualified"] = true.into());
    assert!(verify(&c, limits()).is_err());
    let mut c = cases()[0].clone();
    let raw = c["projection_utf8"].as_str().unwrap();
    c["projection_utf8"] = format!("{{\"contract_version\":\"ignored\",{}", &raw[1..]).into();
    assert_eq!(
        verify(&c, limits()).unwrap_err(),
        NativeTreeError::InvalidJson
    );
    let mut c = cases()[0].clone();
    c["projection_utf8"] = c["projection_utf8"]
        .as_str()
        .unwrap()
        .replace("\"offset_bytes\":0", "\"offset_bytes\":-0")
        .into();
    assert_eq!(
        verify(&c, limits()).unwrap_err(),
        NativeTreeError::InvalidJson
    );
}

#[test]
fn final_payload_is_checked_even_when_all_native_hashes_and_receipts_agree() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-tree.json"
    ))
    .unwrap();
    for c in vectors["invalid_final_payload_cases"].as_array().unwrap() {
        assert!(matches!(
            verify(c, limits()),
            Err(NativeTreeError::InvalidReceipt | NativeTreeError::InvalidJson)
        ));
    }
}

#[test]
fn actual_eighth_leaf_and_1025th_parent_do_not_bypass_collection_limits() {
    let c = &cases()[5];
    let mut budget = limits();
    budget.max_leaves = 8;
    assert_eq!(verify(c, budget).unwrap().leaf_count(), 8);
    budget.max_leaves = 7;
    assert_eq!(
        verify(c, budget).unwrap_err(),
        NativeTreeError::ResourceLimit
    );
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-tree.json"
    ))
    .unwrap();
    for c in vectors["invalid_collection_cases"].as_array().unwrap() {
        assert_eq!(
            verify(c, limits()).unwrap_err(),
            NativeTreeError::ResourceLimit
        );
    }
}

#[test]
fn native_json_format_and_exact_source_json_digest_are_different_identities() {
    let mut c = cases()[0].clone();
    let before = verify(&c, limits()).unwrap();
    let parsed: Value = serde_json::from_str(c["tree_utf8"].as_str().unwrap()).unwrap();
    let pretty = serde_json::to_string_pretty(&parsed).unwrap();
    c["tree_utf8"] = pretty.clone().into();
    assert_eq!(
        verify(&c, limits()).unwrap_err(),
        NativeTreeError::HashMismatch
    );
    projection(&mut c, |v| {
        v["hash_tree_exact_sha256"] = format!("{:x}", Sha256::digest(pretty.as_bytes())).into();
    });
    let after = verify(&c, limits()).unwrap();
    assert_eq!(before.root_sha256(), after.root_sha256());
    assert_eq!(before.tree_sha256(), after.tree_sha256());
    assert_ne!(
        before.projection_exact_sha256(),
        after.projection_exact_sha256()
    );
}

#[test]
fn exact_and_one_over_trusted_limits_count_real_repeated_work() {
    let c = &cases()[0];
    let document: Value = serde_json::from_str(c["tree_utf8"].as_str().unwrap()).unwrap();
    let leaf_bytes = document["leaves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["length_bytes"].as_u64().unwrap())
        .max()
        .unwrap();
    for (which, exact) in [
        (0, c["selected_bytes"].as_u64().unwrap()),
        (1, c["member_bytes"].as_u64().unwrap()),
        (2, c["tree_nodes"].as_u64().unwrap()),
        (3, 7),
        (4, leaf_bytes),
        (
            5,
            c["tree_utf8"]
                .as_str()
                .unwrap()
                .len()
                .max(c["projection_utf8"].as_str().unwrap().len()) as u64,
        ),
    ] {
        let set = |l: &mut NativeTreeLimits, n: u64| match which {
            0 => l.max_selected_bytes = n,
            1 => l.max_member_bytes = n,
            2 => l.max_tree_nodes = usize::try_from(n).unwrap(),
            3 => l.max_leaves = usize::try_from(n).unwrap(),
            4 => l.max_leaf_bytes = n,
            _ => l.max_document_bytes = usize::try_from(n).unwrap(),
        };
        let mut l = limits();
        set(&mut l, exact);
        assert!(verify(c, l).is_ok(), "exact limit {which}");
        set(&mut l, exact - 1);
        assert_eq!(
            verify(c, l).unwrap_err(),
            NativeTreeError::ResourceLimit,
            "over limit {which}"
        );
    }
    let c = &cases()[4];
    let mut l = limits();
    l.max_parent_digests = 1024;
    assert!(verify(c, l).is_ok());
    l.max_parent_digests = 1023;
    assert_eq!(verify(c, l).unwrap_err(), NativeTreeError::ResourceLimit);
    for which in 0..2 {
        let mut l = limits();
        let mut first_success = None;
        for n in 1..10_000 {
            if which == 0 {
                l.max_json_nodes = n;
            } else {
                l.max_json_depth = n;
            }
            if verify(&cases()[0], l).is_ok() {
                first_success = Some(n);
                break;
            }
        }
        let exact = first_success.unwrap();
        if which == 0 {
            l.max_json_nodes = exact - 1;
        } else {
            l.max_json_depth = exact - 1;
        }
        assert_eq!(
            verify(&cases()[0], l).unwrap_err(),
            NativeTreeError::ResourceLimit
        );
    }
}

fn digest(s: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
}

fn limits() -> NativeTreeLimits {
    NativeTreeLimits {
        max_document_bytes: 1_000_000,
        max_json_nodes: 100_000,
        max_json_depth: 32,
        max_leaves: 1000,
        max_tree_nodes: 5000,
        max_parent_digests: 1024,
        max_member_bytes: 1_000_000,
        max_selected_bytes: 1_000_000,
        max_leaf_bytes: 1_000_000,
    }
}

#[test]
fn independently_rebuilds_all_leaf_classes_and_all_three_final_payload_profiles() {
    let vectors: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-tree.json"
    ))
    .unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let index =
            decode_package_index(case["index_utf8"].as_str().unwrap().as_bytes(), 100_000).unwrap();
        let owned: BTreeMap<_, _> = case["members"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.as_str(), decode(v.as_str().unwrap())))
            .collect();
        let members = owned.iter().map(|(k, v)| (*k, v.as_slice())).collect();
        let result = verify_full_hash_tree(
            NativeTreeInputs {
                tree_document: case["tree_utf8"].as_str().unwrap().as_bytes(),
                verification_document: case["projection_utf8"].as_str().unwrap().as_bytes(),
                archive_sha256: &digest(case["archive_sha256"].as_str().unwrap()),
                index: &index,
                members: &members,
            },
            limits(),
        )
        .unwrap();
        assert_eq!(
            result.root_sha256(),
            &digest(case["expected_root"].as_str().unwrap())
        );
        assert_eq!(
            result.tree_sha256(),
            &digest(case["expected_tree"].as_str().unwrap())
        );
    }
}
