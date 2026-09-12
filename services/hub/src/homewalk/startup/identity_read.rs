//! Separately pinned read-only identity dependencies; no registration or indexing.
use std::path::{Path, PathBuf};

use crate::evidence::EvidenceAccessContext;
use engram_mcap_adapter::IndexLimits;
use serde::Deserialize;

use super::identity::{IdentityConfiguration, PrivacyPair};
use super::{
    pins::{self, Pin},
    Error,
};
use crate::evidence::{
    open_existing_local_site_mcap_catalog, LocalManifestEvidencePolicy, ManifestMcapSource,
    SiteMcapCatalog,
};
use crate::homewalk::admission::LocalHomewalkContext;
use crate::homewalk::identities::mapping::NativeIdentityMappingOwner;

pub(super) type Catalog = SiteMcapCatalog<ManifestMcapSource, LocalManifestEvidencePolicy>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    contract_version: String,
    source_profile_sha256: String,
    signer_actor_id: String,
    valid_from_seconds: i64,
    valid_from_nanos: u32,
    valid_until_seconds: i64,
    valid_until_nanos: u32,
    model_registrar_profile: Pin,
    privacy_pairs: Vec<PrivacyPair>,
    entity_privacy_scope: Vec<String>,
    merge_minimum_probability: f64,
    merge_probability_tolerance: f64,
    catalog_manifest: Pin,
    evidence_root: PathBuf,
    mcap_limits: McapLimits,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(
    clippy::struct_field_names,
    reason = "wire fields mirror canonical IndexLimits names for explicit MCAP budgets"
)]
struct McapLimits {
    max_file_bytes: u64,
    max_record_bytes: u64,
    max_chunks: u64,
    max_decoded_chunk_bytes: u64,
    max_total_decoded_chunk_bytes: u64,
    max_schema_records: u64,
    max_schema_bytes: u64,
    max_channel_records: u64,
    max_message_records: u64,
    max_message_bytes: u64,
    max_metadata_records: u64,
    max_metadata_bytes: u64,
    max_string_bytes: u64,
    max_attachment_records: u64,
}
impl McapLimits {
    fn checked(self) -> Result<IndexLimits, Error> {
        // Explicit input budgets, bounded by the existing local Hub prototype ceilings.
        for (value, ceiling) in [
            (self.max_file_bytes, 67_108_864),
            (self.max_record_bytes, 16_777_216),
            (self.max_chunks, 1_024),
            (self.max_decoded_chunk_bytes, 67_108_864),
            (self.max_total_decoded_chunk_bytes, 268_435_456),
            (self.max_schema_records, 4_096),
            (self.max_schema_bytes, 33_554_432),
            (self.max_channel_records, 4_096),
            (self.max_message_records, 1_000_000),
            (self.max_message_bytes, 268_435_456),
            (self.max_metadata_records, 4_096),
            (self.max_metadata_bytes, 33_554_432),
            (self.max_string_bytes, 65_536),
            (self.max_attachment_records, 1_024),
        ] {
            if value == 0 || value > ceiling {
                return Err(Error);
            }
        }
        Ok(IndexLimits {
            max_file_bytes: self.max_file_bytes,
            max_record_bytes: self.max_record_bytes,
            max_chunks: self.max_chunks,
            max_decoded_chunk_bytes: self.max_decoded_chunk_bytes,
            max_total_decoded_chunk_bytes: self.max_total_decoded_chunk_bytes,
            max_schema_records: self.max_schema_records,
            max_schema_bytes: self.max_schema_bytes,
            max_channel_records: self.max_channel_records,
            max_message_records: self.max_message_records,
            max_message_bytes: self.max_message_bytes,
            max_metadata_records: self.max_metadata_records,
            max_metadata_bytes: self.max_metadata_bytes,
            max_string_bytes: self.max_string_bytes,
            max_attachment_records: self.max_attachment_records,
        })
    }
}

pub(super) async fn load(
    path: &Path,
    sha256: &str,
    context: &LocalHomewalkContext,
    database: &str,
) -> Result<(NativeIdentityMappingOwner, Catalog), Error> {
    let bytes = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(65_536, false)
    .await?;
    let config: Configuration = serde_json::from_slice(&bytes).map_err(|_| Error)?;
    if config.contract_version != "engram.local-native-identity-reader/v1"
        || pins::digest(&config.source_profile_sha256)? != *context.profile_sha256()
    {
        return Err(Error);
    }
    let owner = IdentityConfiguration {
        signer_actor_id: config.signer_actor_id,
        valid_from_seconds: config.valid_from_seconds,
        valid_from_nanos: config.valid_from_nanos,
        valid_until_seconds: config.valid_until_seconds,
        valid_until_nanos: config.valid_until_nanos,
        model_registrar_profile: config.model_registrar_profile,
        privacy_pairs: config.privacy_pairs,
        entity_privacy_scope: config.entity_privacy_scope,
        merge_minimum_probability: config.merge_minimum_probability,
        merge_probability_tolerance: config.merge_probability_tolerance,
    }
    .build(context, None)
    .await?;
    let access = EvidenceAccessContext::new(
        *context.tenant_id().as_bytes(),
        *context.site_id().as_bytes(),
        *context.operator_actor_id().as_bytes(),
        context.purpose(),
    )
    .map_err(|_| Error)?;
    let manifest = config.catalog_manifest.read(1_048_576, false).await?;
    pins::path(&config.evidence_root)?;
    let catalog = open_existing_local_site_mcap_catalog(
        database,
        &access,
        &manifest,
        &config.evidence_root,
        config.mcap_limits.checked()?,
    )
    .map_err(|_| Error)?;
    Ok((owner, catalog))
}
