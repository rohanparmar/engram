//! Source-only selected-message output. No original locator or unselected bytes.
use super::{NativeImportFailure, NativeSourceEvidence, PreparedEvidence};
use crate::evidence::EvidenceCatalogError;
use engram_core::proto::Scope;
use engram_mcap_adapter::projection::{
    project_exact_messages, ExactMcapProjection, ExactMessageCoordinate, ProjectionError,
    ProjectionLimits,
};
use engram_mcap_adapter::{index_bytes, AdapterByteSha256, IndexLimits};

// Shared ceiling for source-only material and selected-message composition.
// Installed catalog and native-input limits must independently pass first.
pub(in crate::homewalk::admission) const SOURCE_INDEX_LIMITS: IndexLimits = IndexLimits {
    max_file_bytes: 67_108_864,
    max_record_bytes: 67_108_864,
    max_chunks: 65_536,
    max_decoded_chunk_bytes: 67_108_864,
    max_total_decoded_chunk_bytes: 67_108_864,
    max_schema_records: 4096,
    max_schema_bytes: 16_777_216,
    max_channel_records: 65_535,
    max_message_records: 1_000_000,
    max_message_bytes: 67_108_864,
    max_metadata_records: 65_536,
    max_metadata_bytes: 16_777_216,
    max_string_bytes: 4096,
    max_attachment_records: 65_536,
};

/// Buffered derived MCAP with original selected messages and exact source lineage.
/// Only the current source-import owner can construct this result.
pub struct SourceImportEvidence {
    source: NativeSourceEvidence,
    receipt_revision: u64,
    receipt_sha256: [u8; 32],
    scope: Scope,
    projection: ExactMcapProjection,
}
impl SourceImportEvidence {
    pub(in crate::homewalk::admission) const fn new(
        source: NativeSourceEvidence,
        receipt_revision: u64,
        receipt_sha256: [u8; 32],
        scope: Scope,
        projection: ExactMcapProjection,
    ) -> Self {
        Self {
            source,
            receipt_revision,
            receipt_sha256,
            scope,
            projection,
        }
    }
    #[must_use]
    pub const fn source(&self) -> &NativeSourceEvidence {
        &self.source
    }
    #[must_use]
    pub const fn receipt_revision(&self) -> u64 {
        self.receipt_revision
    }
    #[must_use]
    pub const fn receipt_sha256(&self) -> &[u8; 32] {
        &self.receipt_sha256
    }
    #[must_use]
    pub const fn scope(&self) -> &Scope {
        &self.scope
    }
    #[must_use]
    pub const fn projection(&self) -> &ExactMcapProjection {
        &self.projection
    }
    /// Consume the checked buffer without copying the selected evidence bytes.
    #[must_use]
    pub fn into_mcap_bytes(self) -> Vec<u8> {
        self.projection.bytes
    }
}

impl PreparedEvidence {
    pub(in crate::homewalk::admission) fn project(
        &self,
        bytes: &[u8],
    ) -> Result<ExactMcapProjection, NativeImportFailure> {
        // Explicit ceiling for this unreleased local representation. The catalog's
        // installed policy and its own limits must already have passed as well.
        let limits = SOURCE_INDEX_LIMITS;
        let expected = AdapterByteSha256::from_bytes(self.content);
        let index = index_bytes(bytes, Some(expected), &limits)
            .map_err(|error| projection_error(&ProjectionError::SourceRejected(error)))?;
        let coordinates = self
            .messages
            .iter()
            .map(|selected| {
                let ordinal = usize::try_from(selected.message_order())
                    .map_err(|_| projection_error(&ProjectionError::CoordinateMismatch))?;
                let raw = index
                    .messages
                    .get(ordinal)
                    .filter(|raw| {
                        raw.message_ordinal == selected.message_order()
                            && raw.channel_message_ordinal == selected.channel_message_order()
                            && raw.channel_id == selected.channel_id().get()
                            && raw.log_time_ns == selected.log_time_ns()
                            && raw.publish_time_ns == selected.publish_time_ns()
                    })
                    .ok_or_else(|| projection_error(&ProjectionError::CoordinateMismatch))?;
                Ok(ExactMessageCoordinate {
                    record_ordinal: raw.record_ordinal,
                    message_ordinal: raw.message_ordinal,
                    channel_message_ordinal: raw.channel_message_ordinal,
                    channel_id: raw.channel_id,
                    sequence: raw.sequence,
                    log_time_ns: raw.log_time_ns,
                    publish_time_ns: raw.publish_time_ns,
                    data_bytes: raw.data_bytes,
                    data_byte_sha256: raw.data_byte_sha256,
                })
            })
            .collect::<Result<Vec<_>, NativeImportFailure>>()?;
        project_exact_messages(
            bytes,
            expected,
            &coordinates,
            &limits,
            &ProjectionLimits {
                max_selected_messages: 256,
                max_output_bytes: 67_108_864,
            },
        )
        .map_err(|error| projection_error(&error))
    }
}

fn projection_error(error: &ProjectionError) -> NativeImportFailure {
    use engram_mcap_adapter::IndexError;
    NativeImportFailure::Evidence(match error {
        ProjectionError::SelectionLimitExceeded
        | ProjectionError::OutputLimitExceeded
        | ProjectionError::SourceRejected(IndexError::LimitExceeded(_)) => {
            EvidenceCatalogError::LimitExceeded
        }
        _ => EvidenceCatalogError::ContentChanged,
    })
}
