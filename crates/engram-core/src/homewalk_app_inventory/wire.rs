//! Required closed native objects. These plain facts are not consistency proof.

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppInventoryDocument {
    pub schema_version: String,
    pub inventory_contract: String,
    pub profile: String,
    pub session_id: String,
    pub mcap_sha256: String,
    pub mcap_artifact_id: String,
    pub mcap_size_bytes: u64,
    pub mcap_privacy_label: String,
    pub catalog_sha256: String,
    pub descriptor_set_sha256: String,
    pub evidence_root_semantics: String,
    #[serde(default, deserialize_with = "present_string")]
    pub lineage_contract: Option<String>,
    #[serde(default, deserialize_with = "present_hashes")]
    pub source_lineage_sha256: Option<Vec<String>>,
    pub original_files: Vec<AppInventoryOriginal>,
    pub channels: Vec<AppInventoryChannel>,
    pub clock_segments: Vec<AppInventoryClock>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppInventoryOriginal {
    pub relative_path: String,
    pub original_sha256: String,
    pub original_size_bytes: u64,
    pub stored_sha256: String,
    pub artifact_id: String,
    pub encoding: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppInventoryChannel {
    pub topic: String,
    pub schema_name: String,
    pub message_encoding: String,
    pub metadata: AppInventoryMetadata,
    #[serde(deserialize_with = "nullable_string")]
    pub sensor_kind: Option<String>,
    #[serde(deserialize_with = "decimal")]
    pub message_count_decimal: u64,
    #[serde(deserialize_with = "decimal")]
    pub applicable_message_count_decimal: u64,
    #[serde(deserialize_with = "nullable_decimal")]
    pub maximum_source_uncertainty_ns_decimal: Option<u64>,
    #[serde(deserialize_with = "nullable_decimal")]
    pub maximum_session_uncertainty_ns_decimal: Option<u64>,
    #[serde(deserialize_with = "nullable_decimal")]
    pub first_session_time_ns_decimal: Option<u64>,
    #[serde(deserialize_with = "nullable_decimal")]
    pub last_session_time_ns_decimal: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppInventoryClock {
    pub clock_id: String,
    pub domain: String,
    #[serde(deserialize_with = "decimal")]
    pub segment_id_decimal: u64,
    #[serde(deserialize_with = "decimal")]
    pub ticks_per_second_decimal: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AppInventoryMetadata {
    pub schema_version: String,
    pub session_id: String,
    pub stream_id: String,
    pub clock_domain: String,
    pub clock_id: String,
    pub applicability: String,
    pub degraded_state: String,
    pub message_encoding: String,
    pub privacy_label: String,
    pub privacy_label_sha256: String,
    pub parent_receipt_sha256: String,
    pub homewalk_capability_receipt_sha256: String,
    pub homewalk_catalog_registration_receipt_sha256: String,
    pub homewalk_catalog_sha256: String,
    pub homewalk_consent_receipt_sha256: String,
    pub homewalk_descriptor_set_sha256: String,
    #[serde(
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub frame_id: Option<String>,
}

fn parsed_decimal<E: serde::de::Error>(text: &str) -> Result<u64, E> {
    if text.is_empty()
        || text.len() > 20
        || !text.bytes().all(|byte| byte.is_ascii_digit())
        || (text.len() > 1 && text.starts_with('0'))
    {
        return Err(E::custom("invalid unsigned decimal"));
    }
    text.parse()
        .map_err(|_| E::custom("unsigned decimal overflow"))
}
fn decimal<'de, D: Deserializer<'de>>(de: D) -> Result<u64, D::Error> {
    parsed_decimal(&String::deserialize(de)?)
}
fn nullable_decimal<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u64>, D::Error> {
    Option::<String>::deserialize(de)?
        .map(|text| parsed_decimal(&text))
        .transpose()
}
fn nullable_string<'de, D: Deserializer<'de>>(de: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(de)
}
fn present_string<'de, D: Deserializer<'de>>(de: D) -> Result<Option<String>, D::Error> {
    String::deserialize(de).map(Some)
}
fn present_hashes<'de, D: Deserializer<'de>>(de: D) -> Result<Option<Vec<String>>, D::Error> {
    Vec::<String>::deserialize(de).map(Some)
}
