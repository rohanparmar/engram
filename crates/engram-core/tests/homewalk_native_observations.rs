use engram_core::homewalk_native_observations::{
    decode_ar_anchor, NativeAnchor, NativeAnchorKind, NativeObservationError as Error,
};
use sha2::{Digest, Sha256};

fn vectors() -> serde_json::Value {
    serde_json::from_slice(include_bytes!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-observations.json"
    ))
    .unwrap()
}

#[test]
fn native_anchor_preserves_python_integer_and_floating_negative_zero() {
    let fixture = vectors();
    for vector in fixture["signed_zero_vectors"].as_array().unwrap() {
        let wire = vector["raw_json"].as_str().unwrap().as_bytes();
        let parsed = decode_ar_anchor(wire, wire.len())
            .unwrap_or_else(|error| panic!("{}: {error}", vector["name"]));
        assert_eq!(hex(parsed.raw_sha256()), vector["raw_sha256"]);
        assert_eq!(hex(parsed.artifact_sha256()), vector["artifact_sha256"]);
    }
}

#[test]
fn native_anchor_rejects_integer_negative_zero_with_floating_self_hash() {
    let fixture = vectors();
    let integer = &fixture["signed_zero_vectors"][0];
    let float = &fixture["signed_zero_vectors"][1];
    let changed = integer["raw_json"].as_str().unwrap().replace(
        integer["artifact_sha256"].as_str().unwrap(),
        float["artifact_sha256"].as_str().unwrap(),
    );
    assert_eq!(
        decode_ar_anchor(changed.as_bytes(), changed.len()).unwrap_err(),
        Error::HashMismatch
    );
}

fn collection_endpoint(vector: &serde_json::Value) {
    let mut document: serde_json::Value = serde_json::from_str(&ordinary()).unwrap();
    let count = usize::try_from(vector["anchors"].as_u64().unwrap()).unwrap();
    let lineage = vector["lineage"].as_u64().unwrap();
    let source = document["anchors"][0].clone();
    document["anchors"] = (0..count)
        .map(|index| {
            let mut anchor = source.clone();
            anchor["anchor_id"] = format!("engram-boundary-{index}").into();
            anchor
        })
        .collect::<Vec<_>>()
        .into();
    document["parent_lineage_sha256"] = (0..lineage)
        .map(|index| format!("{index:064x}"))
        .collect::<Vec<_>>()
        .into();
    document["artifact_sha256"] = vector["artifact_sha256"].clone();
    document.sort_all_objects();
    let wire = serde_json::to_vec(&document).unwrap();
    assert_eq!(
        wire.len(),
        usize::try_from(vector["raw_bytes"].as_u64().unwrap()).unwrap()
    );
    assert_eq!(hex(&Sha256::digest(&wire)), vector["raw_sha256"]);
    if (1..=65_536).contains(&count) && (1..=128).contains(&lineage) {
        let decoded = decode_ar_anchor(&wire, wire.len()).unwrap();
        assert_eq!(decoded.anchors().len(), count);
        assert_eq!(hex(decoded.artifact_sha256()), vector["artifact_sha256"]);
    } else {
        assert_eq!(
            decode_ar_anchor(&wire, wire.len()).unwrap_err(),
            Error::InvalidShape
        );
    }
}

#[test]
fn native_anchor_enforces_actual_anchor_collection_endpoints() {
    for vector in vectors()["collection_boundaries"].as_array().unwrap() {
        if vector["name"].as_str().unwrap().starts_with("anchors-") {
            collection_endpoint(vector);
        }
    }
}

#[test]
fn native_anchor_enforces_actual_lineage_collection_endpoints() {
    for vector in vectors()["collection_boundaries"].as_array().unwrap() {
        if vector["name"].as_str().unwrap().starts_with("lineage-") {
            collection_endpoint(vector);
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut output, byte| {
        write!(output, "{byte:02x}").unwrap();
        output
    })
}

#[test]
fn native_anchor_preserves_original_ids_and_independent_python_hashes() {
    for vector in vectors()["vectors"].as_array().unwrap() {
        let wire = vector["raw_json"].as_str().unwrap().as_bytes();
        let parsed = decode_ar_anchor(wire, wire.len()).unwrap();
        assert_eq!(hex(parsed.raw_sha256()), vector["raw_sha256"]);
        assert_eq!(hex(parsed.artifact_sha256()), vector["artifact_sha256"]);
        assert_eq!(parsed.anchors()[0].anchor_id(), vector["anchor_ids"][0]);
        assert_eq!(parsed.anchors()[0].kind(), NativeAnchorKind::Plane);
        assert_eq!(parsed.anchors()[0].classification_source(), "APPLE_ARKIT");
        assert_eq!(parsed.anchors()[0].semantic_role(), "SOURCE_OBSERVATION");
        assert_eq!(
            parsed.session_id(),
            "hw:v2:session:abababababababababababababababab:00000000000000000000000000000069"
        );
        assert_eq!(parsed.privacy_label(), "INTERNAL");
        assert_eq!(
            parsed.applicability(),
            if vector["name"] == "native-kinds" {
                "DEGRADED"
            } else {
                "APPLICABLE"
            }
        );
    }
}

#[test]
fn native_anchor_preserves_body_and_unknown_kinds_without_identity_coercion() {
    let fixture = vectors();
    let wire = fixture["vectors"][4]["raw_json"]
        .as_str()
        .unwrap()
        .as_bytes();
    let parsed = decode_ar_anchor(wire, wire.len()).unwrap();
    let kinds: Vec<_> = parsed.anchors().iter().map(NativeAnchor::kind).collect();
    assert_eq!(
        kinds,
        [
            NativeAnchorKind::Plane,
            NativeAnchorKind::Image,
            NativeAnchorKind::Object,
            NativeAnchorKind::Body,
            NativeAnchorKind::WorldMap,
            NativeAnchorKind::Unknown
        ]
    );
    assert_eq!(parsed.anchors()[3].anchor_id(), "engram-kind-fixture-3");
    assert_eq!(parsed.anchors()[3].semantic_role(), "SOURCE_OBSERVATION");
}

fn ordinary() -> String {
    vectors()["vectors"][0]["raw_json"].as_str().unwrap().into()
}

fn rejected(document: &serde_json::Value, expected: Error) {
    let wire = serde_json::to_vec(document).unwrap();
    assert_eq!(decode_ar_anchor(&wire, wire.len()).unwrap_err(), expected);
}

#[test]
fn native_anchor_rejects_unknown_duplicate_missing_and_over_budget_inputs() {
    let wire = ordinary();
    assert_eq!(
        decode_ar_anchor(wire.as_bytes(), wire.len() - 1).unwrap_err(),
        Error::InputLimit
    );
    for changed in [
        wire.replacen(
            "\"schema_version\":",
            "\"schema_version\":\"1.0.0\",\"schema_version\":",
            1,
        ),
        wire.replacen(
            "\"anchor_id\":",
            "\"anchor_id\":\"other-anchor\",\"anchor_id\":",
            1,
        ),
        wire.replacen(
            "\"source\": \"APPLE_ARKIT\"",
            "\"source\":\"APPLE_ARKIT\",\"source\":\"APPLE_ARKIT\"",
            1,
        ),
        wire.replacen(
            "\"schema_version\":",
            "\"belief\":true,\"schema_version\":",
            1,
        ),
        wire.replacen("\"confidence\": 0.875", "\"confidence\": NaN", 1),
        format!("{wire}{{}}"),
    ] {
        assert_eq!(
            decode_ar_anchor(changed.as_bytes(), changed.len()).unwrap_err(),
            Error::InvalidJson
        );
    }
    let mut document: serde_json::Value = serde_json::from_str(&wire).unwrap();
    document.as_object_mut().unwrap().remove("degraded_state");
    rejected(&document, Error::InvalidJson);
    for value in ["6.5", "-1", "true", "\"6\"", "18446744073709551616"] {
        let changed = wire.replacen(
            "\"captured_at_session_ns\": 6",
            &format!("\"captured_at_session_ns\": {value}"),
            1,
        );
        assert_ne!(changed, wire);
        assert_eq!(
            decode_ar_anchor(changed.as_bytes(), changed.len()).unwrap_err(),
            Error::InvalidJson
        );
    }
}

#[test]
fn native_anchor_rejects_promoted_classifications_and_ambiguous_identity() {
    let original: serde_json::Value = serde_json::from_str(&ordinary()).unwrap();
    for (field, value) in [("source", "MODEL"), ("semantic_role", "ENGRAM_BELIEF")] {
        let mut changed = original.clone();
        changed["anchors"][0]["classification"][field] = value.into();
        rejected(&changed, Error::InvalidShape);
    }
    for id in [
        "a",
        "",
        " anchor-a ",
        "simulator/private/person",
        "anchor_A",
    ] {
        let mut changed = original.clone();
        changed["anchors"][0]["anchor_id"] = id.into();
        rejected(&changed, Error::InvalidShape);
    }
    let mut changed = original.clone();
    let anchor = changed["anchors"][0].clone();
    changed["anchors"].as_array_mut().unwrap().push(anchor);
    rejected(&changed, Error::AmbiguousIdentity);
    let mut changed = original;
    changed["anchors"][0]["classification"]["authority"] = true.into();
    rejected(&changed, Error::InvalidJson);
}

#[test]
fn native_anchor_rejects_intrinsic_scope_geometry_time_and_version_drift() {
    let original: serde_json::Value = serde_json::from_str(&ordinary()).unwrap();
    for (pointer, value, expected) in [
        (
            "/schema_version",
            serde_json::json!("2.0.0"),
            Error::UnsupportedVersion,
        ),
        (
            "/artifact_type",
            serde_json::json!("ROOMPLAN"),
            Error::UnsupportedVersion,
        ),
        (
            "/captured_at_session_ns",
            serde_json::json!(9_223_372_036_854_775_001_u64),
            Error::InvalidShape,
        ),
        (
            "/transform_graph/graph_revision",
            serde_json::json!(18_446_744_073_709_550_001_u64),
            Error::InvalidShape,
        ),
        (
            "/anchors/0/extent_m/0",
            serde_json::json!(-1),
            Error::InvalidShape,
        ),
        (
            "/anchors/0/confidence",
            serde_json::json!(1.1),
            Error::InvalidShape,
        ),
        (
            "/anchors/0/source_from_item/0",
            serde_json::json!(-1),
            Error::InvalidTransform,
        ),
        (
            "/anchors/0/transform_ref/graph_revision",
            serde_json::json!(4),
            Error::InvalidTransform,
        ),
        (
            "/anchors/0/last_updated_session_ns",
            serde_json::json!(1),
            Error::InvalidTemporal,
        ),
        (
            "/anchors/0/valid_until_session_ns",
            serde_json::json!(5),
            Error::InvalidTemporal,
        ),
        (
            "/limits/max_anchors",
            serde_json::json!(65537),
            Error::InvalidShape,
        ),
        (
            "/degraded_state",
            serde_json::json!("not-null"),
            Error::InvalidShape,
        ),
    ] {
        let mut changed = original.clone();
        *changed.pointer_mut(pointer).unwrap() = value;
        rejected(&changed, expected);
    }
    let mut changed = original.clone();
    changed["source_artifact_id"] = changed["source_artifact_id"]
        .as_str()
        .unwrap()
        .replace("abababab", "cdcdcdcd")
        .into();
    rejected(&changed, Error::InvalidShape);
    let mut changed = original;
    changed["parent_lineage_sha256"]
        .as_array_mut()
        .unwrap()
        .reverse();
    rejected(&changed, Error::InvalidShape);
}

#[test]
fn native_anchor_distinguishes_raw_bytes_self_hash_and_numeric_token_kind() {
    let wire = ordinary();
    let parsed = decode_ar_anchor(wire.as_bytes(), wire.len()).unwrap();
    let whitespace = format!(" \n{wire}\n");
    let reformatted = decode_ar_anchor(whitespace.as_bytes(), whitespace.len()).unwrap();
    assert_eq!(parsed.artifact_sha256(), reformatted.artifact_sha256());
    assert_ne!(parsed.raw_sha256(), reformatted.raw_sha256());
    assert_eq!(format!("{parsed:?}"), "NativeAnchorArtifact([REDACTED])");
    assert_eq!(
        format!("{:?}", parsed.anchors()[0]),
        "NativeAnchor([REDACTED])"
    );
    for changed in [
        wire.replace("synthetic-plane", "another-label"),
        wire.replacen("[\n        1,", "[\n        1.0,", 1),
    ] {
        assert_ne!(changed, wire, "mutation must affect exact native material");
        assert_eq!(
            decode_ar_anchor(changed.as_bytes(), changed.len()).unwrap_err(),
            Error::HashMismatch
        );
    }
}
