//! Closed declared app inventory; original-member and MCAP checks remain separate.

mod checkpoints;
pub(crate) mod header;
mod rgb;
pub(crate) mod validation;
mod wire;

pub use checkpoints::{
    verify_app_checkpoint_journal, verify_bounded_app_checkpoint_journal, AppCheckpointJournal,
};

pub use header::{
    decode_app_frame_dimensions, decode_app_message_header, decode_app_topic_header,
    AppSessionTimestamp, AppSourceTimestamp, AppTopicHeader, AppTopicHeaderDocument,
};
pub use rgb::{decode_app_rgb_frame, AppRgbFrame};

pub use wire::{
    AppInventoryChannel, AppInventoryClock, AppInventoryDocument, AppInventoryMetadata,
    AppInventoryOriginal,
};

use sha2::{Digest, Sha256};
use std::fmt;

/// Pinned Swift app identifier. This is not the generated catalog's self digest.
pub const APP_CATALOG_IDENTIFIER: &str =
    "0da8d72a5c5f51df9e2c502b0c57bb4fa0b1ff19db11bdfd1be5b16fb53d0202";
/// Separately pinned producer3def personal app catalog identifier.
pub const PERSONAL_APP_CATALOG_IDENTIFIER: &str =
    "d0157a049adf53dd46e0d422531637eb1cc2b3893124fc15d090b45800f3300c";
/// Exact descriptor bytes required by the pinned app profile.
pub const APP_DESCRIPTOR_SHA256: &str =
    "d790cb97c0decda739fc2ad335b34cb2469bc0a15cec61a08df021df81d2d583";

/// Value-free failures. None is an authorization or physical-observation verdict.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppInventoryError {
    ResourceLimit,
    InvalidJson,
    UnsupportedProfile,
    InvalidInventory,
    InvalidHeader,
    InvalidRgb,
    InvalidJournal,
}
impl fmt::Display for AppInventoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "app inventory: {self:?}")
    }
}
impl std::error::Error for AppInventoryError {}
type Error = AppInventoryError;

struct InventoryProfile {
    schema_version: &'static str,
    inventory_contract: &'static str,
    source_profile: &'static str,
    lineage_contract: Option<&'static str>,
    maximum_wire_bytes: usize,
    maximum_original_files: usize,
    maximum_original_hashes: usize,
    maximum_source_bytes: u64,
}

const LEGACY_INVENTORY: InventoryProfile = InventoryProfile {
    schema_version: "1.0.0",
    inventory_contract: "homewalk.complete-mcap-source-inventory/v1",
    source_profile: "homewalk.stopped-capture-sensor-views/v1",
    lineage_contract: None,
    maximum_wire_bytes: 1_048_576,
    maximum_original_files: 1000,
    maximum_original_hashes: 128,
    maximum_source_bytes: 64 * 1_048_576,
};

const BOUNDED_PERSONAL_INVENTORY: InventoryProfile = InventoryProfile {
    schema_version: "2.0.0",
    inventory_contract: "homewalk.complete-mcap-source-inventory/v2",
    source_profile: "homewalk.stopped-capture-sensor-views/v2",
    lineage_contract: Some("homewalk.source-lineage-group/v1"),
    maximum_wire_bytes: 256 * 1_048_576,
    maximum_original_files: 24_000,
    maximum_original_hashes: 24_000,
    maximum_source_bytes: 512 * 1_048_576,
};

/// Immutable declared inventory, not proof that originals or messages exist.
/// Only the composing source owner can correlate it with checked original bytes.
///
/// ```compile_fail
/// use engram_core::homewalk_app_inventory::AppSourceInventory;
/// let _: AppSourceInventory = serde_json::from_str("{}").unwrap();
/// ```
pub struct AppSourceInventory {
    document: AppInventoryDocument,
    raw_sha256: [u8; 32],
}
impl fmt::Debug for AppSourceInventory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AppSourceInventory([REDACTED])")
    }
}
impl AppSourceInventory {
    /// Sensitive declared facts; callers must not log this document.
    #[must_use]
    pub const fn document(&self) -> &AppInventoryDocument {
        &self.document
    }
    /// Hash of the exact supplied bytes, without JSON reserialization.
    #[must_use]
    pub const fn raw_sha256(&self) -> &[u8; 32] {
        &self.raw_sha256
    }
}

/// Decode the pinned app's declared complete-source inventory with explicit
/// receiving budgets. Decimal diagnostics remain exact unsigned integers; empty
/// channel nulls remain absent, and zero is never inferred for uncertainty.
/// This performs no I/O, establishes no current consent, and verifies no MCAP.
/// # Errors
/// Rejects oversized input, unknown/duplicate/missing fields, invalid decimal
/// values, unsupported profiles, or inconsistent declared inventory facts.
pub fn decode_app_source_inventory(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<AppSourceInventory, Error> {
    decode_inventory(
        wire,
        maximum_bytes,
        APP_CATALOG_IDENTIFIER,
        &LEGACY_INVENTORY,
    )
}

fn decode_inventory(
    wire: &[u8],
    maximum_bytes: usize,
    catalog: &str,
    profile: &InventoryProfile,
) -> Result<AppSourceInventory, Error> {
    if maximum_bytes == 0 || wire.len() > maximum_bytes.min(profile.maximum_wire_bytes) {
        return Err(Error::ResourceLimit);
    }
    let document: AppInventoryDocument =
        serde_json::from_slice(wire).map_err(|_| Error::InvalidJson)?;
    if document.schema_version != profile.schema_version
        || document.inventory_contract != profile.inventory_contract
        || document.profile != profile.source_profile
        || document.lineage_contract.as_deref() != profile.lineage_contract
        || document.source_lineage_sha256.is_some() != profile.lineage_contract.is_some()
        || document.evidence_root_semantics
            != "ONE_SHARED_ACQUISITION_CONTAINER_NOT_INDEPENDENT_SENSOR_ROOTS"
        || document.catalog_sha256 != catalog
        || document.descriptor_set_sha256 != APP_DESCRIPTOR_SHA256
    {
        return Err(Error::UnsupportedProfile);
    }
    if document.channels.len() != 15
        || !(1..=profile.maximum_original_files).contains(&document.original_files.len())
        || !(1..=32768).contains(&document.clock_segments.len())
    {
        return Err(Error::InvalidInventory);
    }
    validation::validate(&document, profile)?;
    Ok(AppSourceInventory {
        document,
        raw_sha256: Sha256::digest(wire).into(),
    })
}

/// Decode only the separately pinned personal app's inventory declarations.
/// This performs no I/O or current-authorization/physical qualification checks.
/// # Errors
/// Rejects unsupported, malformed, inconsistent or over-budget inventory input.
pub fn decode_personal_app_source_inventory(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<AppSourceInventory, Error> {
    decode_inventory(
        wire,
        maximum_bytes,
        PERSONAL_APP_CATALOG_IDENTIFIER,
        &LEGACY_INVENTORY,
    )
}

/// Decode the explicitly selected bounded personal v2 inventory declarations.
/// Declared lineage roots do not establish original bytes, group closure,
/// current authorization or independent physical evidence.
/// # Errors
/// Rejects legacy or mixed profiles, malformed lineage, inconsistent facts and
/// caller or profile resource-limit excess without truncating originals.
pub fn decode_bounded_personal_app_source_inventory(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<AppSourceInventory, Error> {
    decode_inventory(
        wire,
        maximum_bytes,
        PERSONAL_APP_CATALOG_IDENTIFIER,
        &BOUNDED_PERSONAL_INVENTORY,
    )
}
