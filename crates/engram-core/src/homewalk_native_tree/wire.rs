use serde::Deserialize;

// Newtypes require the field to occur, while preserving explicit JSON null.
#[derive(Eq, PartialEq)]
pub(super) struct Nullable(pub Option<String>);
impl Nullable {
    pub fn text(&self) -> &str {
        self.0.as_deref().unwrap_or("")
    }
}
pub(super) struct Null(pub Option<()>);
impl<'de> Deserialize<'de> for Nullable {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct NullableVisitor;
        impl serde::de::Visitor<'_> for NullableVisitor {
            type Value = Nullable;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("required nullable string")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Nullable, E> {
                Ok(Nullable(None))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Nullable, E> {
                Ok(Nullable(Some(v.to_owned())))
            }
        }
        d.deserialize_any(NullableVisitor)
    }
}
impl<'de> Deserialize<'de> for Null {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct NullVisitor;
        impl serde::de::Visitor<'_> for NullVisitor {
            type Value = Null;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("required null")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Null, E> {
                Ok(Null(None))
            }
        }
        d.deserialize_any(NullVisitor)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BuildRequest {
    pub schema_version: String,
    pub algorithm: String,
    pub canonicalization: String,
    pub session_id: String,
    pub parent_receipt_sha256: Nullable,
    pub privacy_label: String,
    pub applicability: String,
    pub degraded_state: Nullable,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binding {
    pub leaf_index: usize,
    pub member_path: String,
    pub offset_bytes: u64,
    pub length_bytes: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Projection {
    pub contract_version: String,
    pub archive_sha256: String,
    pub hash_tree_exact_sha256: String,
    pub build_request: BuildRequest,
    pub leaf_bindings: Vec<Binding>,
    pub final_receipt_payload_profile: String,
    pub native_receipt: VerificationReceipt,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HashLeaf {
    pub kind: String,
    pub logical_id: String,
    pub content_sha256: String,
    pub length_bytes: u64,
    pub parent_sha256: Vec<String>,
    pub binds_content_root_sha256: Nullable,
    pub leaf_sha256: String,
    pub privacy_label: String,
    pub applicability: String,
    pub degraded_state: Nullable,
}
#[derive(Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct HashNode {
    pub level: usize,
    pub index: usize,
    pub start_leaf: usize,
    pub end_leaf_exclusive: usize,
    pub node_sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BuildReceipt {
    pub operation_id: String,
    pub status: String,
    pub input_sha256: String,
    pub content_root_sha256: String,
    pub root_sha256: String,
    pub tree_sha256: String,
    pub receipt_sha256: String,
    pub leaf_count: usize,
    pub parent_receipt_sha256: Nullable,
    pub privacy_label: String,
    pub applicability: String,
    pub degraded_state: Nullable,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VerificationReceipt {
    pub operation_id: String,
    pub status: String,
    pub input_sha256: String,
    pub expected_root_sha256: String,
    pub actual_root_sha256: Nullable,
    pub failing_subtree: Null,
    pub receipt_sha256: String,
    pub parent_receipt_sha256: Nullable,
    pub privacy_label: String,
    pub applicability: String,
    pub degraded_state: Nullable,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TreeLimits {
    pub max_leaves: usize,
    pub max_leaf_bytes: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HashTree {
    pub schema_version: String,
    pub algorithm: String,
    pub canonicalization: String,
    pub session_id: String,
    pub content_root_sha256: String,
    pub root_sha256: String,
    pub tree_sha256: String,
    pub leaves: Vec<HashLeaf>,
    pub levels: Vec<Vec<HashNode>>,
    pub receipt: BuildReceipt,
    pub leaf_count: usize,
    pub limits: TreeLimits,
    pub parent_receipt_sha256: Nullable,
    pub privacy_label: String,
    pub applicability: String,
    pub degraded_state: Nullable,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FinalReceipt {
    pub content_root_sha256: String,
    pub status: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GoldenFinalReceipt {
    pub content_root_sha256: String,
    pub status: String,
    pub fixture_id: String,
}
