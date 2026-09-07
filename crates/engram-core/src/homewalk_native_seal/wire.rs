use serde::{Deserialize, Deserializer};

// deserialize_with deliberately distinguishes a required null from absence.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seal {
    pub applicability: String,
    pub archive_profile: String,
    pub archive_sha256: String,
    pub archive_size_bytes: u64,
    #[serde(deserialize_with = "nullable")]
    pub authentication: Option<Authentication>,
    pub container_metadata_differences: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub degraded_state: Option<String>,
    pub destination_path: String,
    pub hash_tree_root_sha256: String,
    pub index_sha256: String,
    pub logical_root_sha256: String,
    pub operation_id: String,
    #[serde(deserialize_with = "nullable")]
    pub parent_receipt_sha256: Option<String>,
    pub privacy_label: String,
    pub publish_disposition: String,
    pub receipt_sha256: String,
    pub required_space_bytes: u64,
    pub schema_version: String,
    pub session_id: String,
    pub status: String,
    pub unsigned_receipt_sha256: String,
    pub working_directory_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Authentication {
    pub algorithm: String,
    pub key_id: String,
    pub signature_hex: String,
    pub signed_receipt_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Verification {
    pub applicability: String,
    pub archive_sha256: String,
    pub archive_size_bytes: u64,
    pub authentication_status: String,
    #[serde(deserialize_with = "nullable")]
    pub degraded_state: Option<String>,
    pub hash_tree_root_sha256: String,
    pub index_sha256: String,
    pub logical_root_sha256: String,
    pub member_count: u64,
    pub operation_id: String,
    #[serde(deserialize_with = "nullable")]
    pub parent_receipt_sha256: Option<String>,
    pub privacy_label: String,
    pub receipt_sha256: String,
    pub schema_version: String,
    pub seal_receipt_sha256: String,
    pub session_id: String,
    pub status: String,
    pub total_uncompressed_bytes: u64,
}
