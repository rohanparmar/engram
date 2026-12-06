use engram_core::homewalk_native_archive::NativeArchiveLimits;
use engram_core::homewalk_native_material::observed_binding::NativeObservedBindingError as Error;
use engram_core::homewalk_native_material::{
    verify_native_material, NativeMaterialConsistency, NativeMaterialInputs, NativeMaterialLimits,
};
use engram_core::homewalk_native_observations::NativeAnchorKind;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use engram_core::proto::HomewalkObservedIdentityKind;
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-observed-binding.json"
    ))
    .unwrap()
}

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

fn material(fixture: &Value) -> NativeMaterialConsistency {
    let documents: Vec<_> = fixture["documents_hex"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| unhex(d.as_str().unwrap()))
        .collect();
    let assertion = unhex(fixture["assertion_hex"].as_str().unwrap());
    let selected = unhex(fixture["selected_hex"].as_str().unwrap());
    verify_native_material(
        NativeMaterialInputs {
            assertion_wire: &assertion,
            documents: std::array::from_fn(|i| documents[i].as_slice()),
            selected_members: &[selected.as_slice()],
            consent_corpus: fixture["corpus_utf8"].as_str().unwrap().as_bytes(),
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        NativeMaterialLimits {
            max_input_bytes: 10 * 1_048_576,
            max_document_bytes: 1_048_576,
            max_corpus_bytes: 1_048_576,
            archive: NativeArchiveLimits {
                max_archive_bytes: 1_048_576,
                max_decoded_bytes: 1_048_576,
                max_members: 64,
            },
            tree: NativeTreeLimits {
                max_document_bytes: 1_048_576,
                max_json_nodes: 10_000,
                max_json_depth: 64,
                max_leaves: 64,
                max_tree_nodes: 128,
                max_parent_digests: 128,
                max_member_bytes: 1_048_576,
                max_selected_bytes: 1_048_576,
                max_leaf_bytes: 1_048_576,
            },
        },
    )
    .unwrap()
}

#[test]
fn indexed_ancillary_anchor_binds_without_becoming_an_imported_manifest_artifact() {
    let fixture = vectors();
    let material = material(&fixture);
    let case = &fixture["cases"][0];
    let wire = case["anchor_utf8"].as_str().unwrap().as_bytes();
    let parent = material.assertion().members[0].source.as_ref().unwrap();
    assert!(material
        .bind_ar_anchor_consistency(
            wire,
            parent,
            case["anchor_id"].as_str().unwrap(),
            HomewalkObservedIdentityKind::ObservedAnchor,
            wire.len(),
        )
        .is_ok());
    assert_eq!(material.assertion().members.len(), 1);
    assert_eq!(material.manifest().artifacts().len(), 1);
}

#[test]
fn fully_rehashed_native_artifact_cannot_substitute_its_selected_capture_parent_hash() {
    let fixture = vectors();
    let case = &fixture["cases"][1];
    let mut inputs = fixture.clone();
    inputs["assertion_hex"] = case["assertion_hex"].clone();
    for (i, raw) in case["document_overrides_hex"].as_object().unwrap() {
        inputs["documents_hex"][i.parse::<usize>().unwrap()] = raw.clone();
    }
    let material = material(&inputs);
    let wire = case["anchor_utf8"].as_str().unwrap().as_bytes();
    let parent = material.assertion().members[0].source.as_ref().unwrap();
    let result = material.bind_ar_anchor_consistency(
        wire,
        parent,
        case["anchor_id"].as_str().unwrap(),
        HomewalkObservedIdentityKind::ObservedAnchor,
        wire.len(),
    );
    assert_eq!(format!("{:?}", result.unwrap_err()), "ParentMismatch");
}

fn assert_case(fixture: &Value, name: &str) {
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap();
    let mut inputs = fixture.clone();
    if case["assertion_hex"].is_string() {
        inputs["assertion_hex"] = case["assertion_hex"].clone();
    }
    if let Some(overrides) = case["document_overrides_hex"].as_object() {
        for (i, raw) in overrides {
            inputs["documents_hex"][i.parse::<usize>().unwrap()] = raw.clone();
        }
    }
    let material = material(&inputs);
    let wire = case["anchor_utf8"].as_str().unwrap().as_bytes();
    let parent = material.assertion().members[0].source.as_ref().unwrap();
    let kind = if case["declared_kind"] == "OBJECT" {
        HomewalkObservedIdentityKind::Object
    } else {
        HomewalkObservedIdentityKind::ObservedAnchor
    };
    let result = material.bind_ar_anchor_consistency(
        wire,
        parent,
        case["anchor_id"].as_str().unwrap(),
        kind,
        wire.len(),
    );
    if let Some(expected) = case["expected_error"].as_str() {
        assert_eq!(format!("{:?}", result.unwrap_err()), expected, "{name}");
    } else {
        let result = result.unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(result.anchor().anchor_id(), case["anchor_id"]);
        assert_eq!(result.indexed_member().content_sha256(), case["raw_sha256"]);
        assert_eq!(result.selected_parent().source.as_ref(), Some(parent));
        assert_eq!(
            result.material().assertion_sha256(),
            material.assertion_sha256()
        );
        assert_eq!(result.identity_kind(), kind);
        assert_eq!(
            result.anchor().kind(),
            match case["native_kind"].as_str().unwrap() {
                "PLANE" => NativeAnchorKind::Plane,
                "IMAGE" => NativeAnchorKind::Image,
                "OBJECT" => NativeAnchorKind::Object,
                "BODY" => NativeAnchorKind::Body,
                "WORLD_MAP" => NativeAnchorKind::WorldMap,
                "UNKNOWN" => NativeAnchorKind::Unknown,
                name => panic!("unsupported fixture kind {name}"),
            }
        );
        assert!(!format!("{result:?}").contains("hw:v2:"));
    }
}

#[test]
fn original_ancillary_session_must_equal_the_verified_manifest() {
    assert_case(&vectors(), "same-site-foreign-session");
}

#[test]
fn native_body_does_not_become_an_object_or_person() {
    let fixture = vectors();
    assert_case(&fixture, "body-remains-observed-anchor");
    assert_case(&fixture, "body-cannot-be-object");
}

#[test]
fn original_artifact_and_index_must_not_downgrade_native_parent_privacy() {
    let fixture = vectors();
    assert_case(&fixture, "artifact-privacy-downgrade");
    assert_case(&fixture, "indexed-privacy-downgrade");
}

#[test]
fn intrinsically_valid_non_applicable_artifact_is_not_an_observed_binding() {
    assert_case(&vectors(), "artifact-not-applicable");
}

#[test]
fn all_independent_native_rebuilds_reach_the_public_binding_seam() {
    let fixture = vectors();
    for case in fixture["cases"].as_array().unwrap() {
        assert_case(&fixture, case["name"].as_str().unwrap());
    }
}

#[test]
fn parent_selection_anchor_identity_and_kind_are_exact_not_guessed() {
    let fixture = vectors();
    let material = material(&fixture);
    let case = &fixture["cases"][0];
    let wire = case["anchor_utf8"].as_str().unwrap().as_bytes();
    let parent = material.assertion().members[0].source.as_ref().unwrap();
    let mut other = parent.clone();
    other.evidence_ref_ordinal = Some(1);
    let kind = HomewalkObservedIdentityKind::ObservedAnchor;
    let anchor = case["anchor_id"].as_str().unwrap();
    assert_eq!(
        material
            .bind_ar_anchor_consistency(wire, &other, anchor, kind, wire.len())
            .unwrap_err(),
        Error::ParentMismatch
    );
    for id in ["synthetic-plane", "candidate-1", "", "person-1"] {
        assert_eq!(
            material
                .bind_ar_anchor_consistency(wire, parent, id, kind, wire.len())
                .unwrap_err(),
            Error::AnchorNotFound
        );
    }
    for kind in [
        HomewalkObservedIdentityKind::Object,
        HomewalkObservedIdentityKind::Unspecified,
    ] {
        assert_eq!(
            material
                .bind_ar_anchor_consistency(wire, parent, anchor, kind, wire.len())
                .unwrap_err(),
            Error::KindMismatch
        );
    }
}

#[test]
fn explicit_and_retained_archive_budgets_precede_ancillary_parsing() {
    let fixture = vectors();
    let material = material(&fixture);
    let case = &fixture["cases"][0];
    let wire = case["anchor_utf8"].as_str().unwrap().as_bytes();
    let parent = material.assertion().members[0].source.as_ref().unwrap();
    let anchor = case["anchor_id"].as_str().unwrap();
    let kind = HomewalkObservedIdentityKind::ObservedAnchor;
    for budget in [0, wire.len() - 1] {
        assert_eq!(
            material
                .bind_ar_anchor_consistency(wire, parent, anchor, kind, budget)
                .unwrap_err(),
            Error::ResourceLimit
        );
    }
    assert_eq!(
        material
            .bind_ar_anchor_consistency(&vec![b'!'; 1_048_577], parent, anchor, kind, usize::MAX)
            .unwrap_err(),
        Error::ResourceLimit
    );
    assert_eq!(
        material
            .bind_ar_anchor_consistency(b"{", parent, anchor, kind, 1)
            .unwrap_err(),
        Error::InvalidObservation
    );
    for _ in 0..3 {
        let bound = material
            .bind_ar_anchor_consistency(wire, parent, anchor, kind, wire.len())
            .unwrap();
        assert_eq!(bound.selected_parent().source.as_ref(), Some(parent));
    }
}
