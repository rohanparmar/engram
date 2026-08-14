//! Exact, bounded MCAP projections for already-admitted Evidence coordinates.
//!
//! The module accepts bytes, never a source path, object URI, or bearer
//! capability. It emits an uncompressed MCAP containing only selected messages
//! and their required schema and channel definitions.

use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Cursor, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mcap::records::MessageHeader;
use mcap::{Message, MessageStream, WriteOptions};

use crate::{
    adapter_byte_sha256, index_bytes, AdapterByteSha256, IndexError, IndexLimits, RawMessageFact,
};

const PROJECTION_PROFILE: &str = "engram.exact-evidence-projection/draft-v0";
const PROJECTION_LIBRARY: &str = "engram-mcap-adapter";

/// One source-physical message coordinate admitted before projection.
#[derive(Clone, Eq, PartialEq)]
pub struct ExactMessageCoordinate {
    pub record_ordinal: u64,
    pub message_ordinal: u64,
    pub channel_message_ordinal: u64,
    pub channel_id: u16,
    pub sequence: u32,
    pub log_time_ns: u64,
    pub publish_time_ns: u64,
    pub data_bytes: u64,
    pub data_byte_sha256: AdapterByteSha256,
}

/// Explicit caps for one derived MCAP.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectionLimits {
    pub max_selected_messages: u64,
    pub max_output_bytes: u64,
}

/// Exact projection bytes and a path-free provenance receipt.
pub struct ExactMcapProjection {
    pub bytes: Vec<u8>,
    pub source_byte_integrity_sha256: AdapterByteSha256,
    pub byte_integrity_sha256: AdapterByteSha256,
    pub source_coordinates: Vec<ExactMessageCoordinate>,
}

/// Value-free projection failures safe for status mapping and logs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectionError {
    SourceRejected(IndexError),
    EmptySelection,
    SelectionLimitExceeded,
    DuplicateCoordinate,
    CoordinateMismatch,
    OutputLimitExceeded,
    OutputRejected,
    VerificationFailed,
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceRejected(error) => {
                write!(formatter, "MCAP projection source rejected: {error}")
            }
            Self::EmptySelection => formatter.write_str("MCAP projection selection is empty"),
            Self::SelectionLimitExceeded => {
                formatter.write_str("MCAP projection selection limit exceeded")
            }
            Self::DuplicateCoordinate => {
                formatter.write_str("MCAP projection coordinate is duplicated")
            }
            Self::CoordinateMismatch => {
                formatter.write_str("MCAP projection coordinate does not match the source")
            }
            Self::OutputLimitExceeded => {
                formatter.write_str("MCAP projection output limit exceeded")
            }
            Self::OutputRejected => formatter.write_str("MCAP projection output rejected"),
            Self::VerificationFailed => formatter.write_str("MCAP projection verification failed"),
        }
    }
}

impl std::error::Error for ProjectionError {}

/// Materializes an exact, deterministic subset of an authenticated MCAP.
///
/// Coordinates are sorted by source physical message ordinal. Every coordinate
/// must match the authenticated source index exactly; omitted coordinates are
/// never inferred from topic or time. The derived file is re-indexed and read
/// back before its bytes are released.
///
/// # Errors
///
/// Returns a value-free [`ProjectionError`] when the source, coordinates,
/// resource limits, serialization, or independent output verification fails.
pub fn project_exact_messages(
    source_bytes: &[u8],
    expected_source_sha256: AdapterByteSha256,
    coordinates: &[ExactMessageCoordinate],
    index_limits: &IndexLimits,
    projection_limits: &ProjectionLimits,
) -> Result<ExactMcapProjection, ProjectionError> {
    if coordinates.is_empty() {
        return Err(ProjectionError::EmptySelection);
    }
    let selected_count =
        u64::try_from(coordinates.len()).map_err(|_| ProjectionError::SelectionLimitExceeded)?;
    if selected_count > projection_limits.max_selected_messages {
        return Err(ProjectionError::SelectionLimitExceeded);
    }

    let source_index = index_bytes(source_bytes, Some(expected_source_sha256), index_limits)
        .map_err(ProjectionError::SourceRejected)?;
    let mut sorted_coordinates = coordinates.to_vec();
    sorted_coordinates.sort_unstable_by_key(|coordinate| coordinate.message_ordinal);
    if sorted_coordinates
        .windows(2)
        .any(|pair| pair[0].message_ordinal == pair[1].message_ordinal)
    {
        return Err(ProjectionError::DuplicateCoordinate);
    }
    for coordinate in &sorted_coordinates {
        let index = usize::try_from(coordinate.message_ordinal)
            .map_err(|_| ProjectionError::CoordinateMismatch)?;
        if source_index
            .messages
            .get(index)
            .is_none_or(|message| !coordinate.matches(message))
        {
            return Err(ProjectionError::CoordinateMismatch);
        }
    }

    let selected_messages = select_messages(source_bytes, &sorted_coordinates)?;
    let output_bytes = write_projection(&selected_messages, projection_limits.max_output_bytes)?;

    let verification_limits = IndexLimits {
        max_file_bytes: projection_limits.max_output_bytes,
        max_metadata_records: 0,
        max_attachment_records: 0,
        ..index_limits.clone()
    };
    let output_index = index_bytes(&output_bytes, None, &verification_limits)
        .map_err(|_| ProjectionError::VerificationFailed)?;
    let verified_messages = MessageStream::new(&output_bytes)
        .map_err(|_| ProjectionError::VerificationFailed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ProjectionError::VerificationFailed)?;
    if output_index.messages.len() != sorted_coordinates.len()
        || verified_messages != selected_messages
    {
        return Err(ProjectionError::VerificationFailed);
    }

    Ok(ExactMcapProjection {
        source_byte_integrity_sha256: source_index.byte_integrity_sha256,
        byte_integrity_sha256: output_index.byte_integrity_sha256,
        bytes: output_bytes,
        source_coordinates: sorted_coordinates,
    })
}

impl ExactMessageCoordinate {
    fn matches(&self, message: &RawMessageFact) -> bool {
        self.record_ordinal == message.record_ordinal
            && self.message_ordinal == message.message_ordinal
            && self.channel_message_ordinal == message.channel_message_ordinal
            && self.channel_id == message.channel_id
            && self.sequence == message.sequence
            && self.log_time_ns == message.log_time_ns
            && self.publish_time_ns == message.publish_time_ns
            && self.data_bytes == message.data_bytes
            && self.data_byte_sha256 == message.data_byte_sha256
    }
}

fn select_messages(
    source_bytes: &[u8],
    coordinates: &[ExactMessageCoordinate],
) -> Result<Vec<Message<'static>>, ProjectionError> {
    let mut selected = Vec::with_capacity(coordinates.len());
    let mut next = 0_usize;
    let stream = MessageStream::new(source_bytes).map_err(|_| ProjectionError::OutputRejected)?;
    for (ordinal, message) in stream.enumerate() {
        if next == coordinates.len() {
            break;
        }
        if u64::try_from(ordinal).ok() != Some(coordinates[next].message_ordinal) {
            continue;
        }
        let message = message.map_err(|_| ProjectionError::OutputRejected)?;
        if !coordinates[next].matches_streamed(&message) {
            return Err(ProjectionError::CoordinateMismatch);
        }
        selected.push(message);
        next += 1;
    }
    if next != coordinates.len() {
        return Err(ProjectionError::CoordinateMismatch);
    }
    Ok(selected)
}

impl ExactMessageCoordinate {
    fn matches_streamed(&self, message: &Message<'_>) -> bool {
        self.channel_id == message.channel.id
            && self.sequence == message.sequence
            && self.log_time_ns == message.log_time
            && self.publish_time_ns == message.publish_time
            && self.data_bytes == message.data.len() as u64
            && self.data_byte_sha256 == adapter_byte_sha256(&message.data)
    }
}

fn write_projection(
    messages: &[Message<'static>],
    max_output_bytes: u64,
) -> Result<Vec<u8>, ProjectionError> {
    let limit_hit = Arc::new(AtomicBool::new(false));
    let output = BoundedCursor::new(max_output_bytes, Arc::clone(&limit_hit));
    let mut writer = WriteOptions::new()
        .profile(PROJECTION_PROFILE)
        .library(PROJECTION_LIBRARY)
        .use_chunks(true)
        .compression(None)
        .emit_summary_records(true)
        .emit_summary_offsets(true)
        .repeat_schemas(false)
        .repeat_channels(false)
        .calculate_data_section_crc(true)
        .calculate_summary_section_crc(true)
        .create(output)
        .map_err(|_| output_error(&limit_hit))?;
    let mut schema_ids = BTreeSet::new();
    let mut channel_ids = BTreeSet::new();

    for message in messages {
        if let Some(schema) = &message.channel.schema {
            if schema_ids.insert(schema.id) {
                writer
                    .add_schema_with_id(schema.id, &schema.name, &schema.encoding, &schema.data)
                    .map_err(|_| output_error(&limit_hit))?;
            }
        }
        if channel_ids.insert(message.channel.id) {
            writer
                .add_channel_with_id(
                    message.channel.id,
                    message
                        .channel
                        .schema
                        .as_ref()
                        .map_or(0, |schema| schema.id),
                    &message.channel.topic,
                    &message.channel.message_encoding,
                    &message.channel.metadata,
                )
                .map_err(|_| output_error(&limit_hit))?;
        }
        writer
            .write_to_known_channel(
                &MessageHeader {
                    channel_id: message.channel.id,
                    sequence: message.sequence,
                    log_time: message.log_time,
                    publish_time: message.publish_time,
                },
                &message.data,
            )
            .map_err(|_| output_error(&limit_hit))?;
    }
    writer.finish().map_err(|_| output_error(&limit_hit))?;
    Ok(writer.into_inner().into_bytes())
}

fn output_error(limit_hit: &AtomicBool) -> ProjectionError {
    if limit_hit.load(Ordering::Relaxed) {
        ProjectionError::OutputLimitExceeded
    } else {
        ProjectionError::OutputRejected
    }
}

struct BoundedCursor {
    inner: Cursor<Vec<u8>>,
    max_bytes: u64,
    limit_hit: Arc<AtomicBool>,
}

impl BoundedCursor {
    fn new(max_bytes: u64, limit_hit: Arc<AtomicBool>) -> Self {
        Self {
            inner: Cursor::new(Vec::new()),
            max_bytes,
            limit_hit,
        }
    }

    fn into_bytes(self) -> Vec<u8> {
        self.inner.into_inner()
    }

    fn reject_limit(&self) -> io::Error {
        self.limit_hit.store(true, Ordering::Relaxed);
        io::Error::other("MCAP projection output limit exceeded")
    }
}

impl Write for BoundedCursor {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let added = u64::try_from(bytes.len()).map_err(|_| self.reject_limit())?;
        let end = self
            .inner
            .position()
            .checked_add(added)
            .ok_or_else(|| self.reject_limit())?;
        if end > self.max_bytes {
            return Err(self.reject_limit());
        }
        self.inner.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl Seek for BoundedCursor {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let original = self.inner.position();
        let next = self.inner.seek(position)?;
        if next > self.max_bytes {
            self.inner.set_position(original);
            return Err(self.reject_limit());
        }
        Ok(next)
    }
}
