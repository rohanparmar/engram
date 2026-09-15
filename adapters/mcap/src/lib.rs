//! Bounded, event-independent indexing of raw MCAP evidence.
//!
//! This crate intentionally stops at raw MCAP facts. It does not define frame,
//! selector, `EventEnvelope`, database, object-store, or viewer semantics.

#![forbid(unsafe_code)]

mod message_visit;
pub mod projection;
pub use message_visit::{visit_indexed_messages, MessageVisitError};

use std::cmp;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};

use mcap::records::Record;
use sha2::{Digest, Sha256};

/// Resource budgets applied before or while raw facts are materialized.
///
/// There is deliberately no production default while the M1 resource-policy
/// decision remains open. Callers must supply every budget explicitly.
///
/// ```compile_fail
/// use engram_mcap_adapter::IndexLimits;
/// let _silently_normative = IndexLimits::default();
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexLimits {
    pub max_file_bytes: u64,
    pub max_record_bytes: u64,
    pub max_chunks: u64,
    pub max_decoded_chunk_bytes: u64,
    pub max_total_decoded_chunk_bytes: u64,
    pub max_schema_records: u64,
    pub max_schema_bytes: u64,
    pub max_channel_records: u64,
    pub max_message_records: u64,
    pub max_message_bytes: u64,
    pub max_metadata_records: u64,
    pub max_metadata_bytes: u64,
    pub max_string_bytes: u64,
    pub max_attachment_records: u64,
}

/// Adapter-local SHA-256 byte-integrity receipt.
///
/// This is not Engram's authoritative product content-hash type; that algorithm
/// and authority remain an open M1 decision.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AdapterByteSha256([u8; 32]);

impl AdapterByteSha256 {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// One schema definition encountered in the flattened MCAP data section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawSchemaFact {
    pub record_ordinal: u64,
    pub id: u16,
    pub name: String,
    pub encoding: String,
    pub data_bytes: u64,
    pub data_byte_sha256: AdapterByteSha256,
}

/// One channel definition encountered in the flattened MCAP data section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawChannelFact {
    pub record_ordinal: u64,
    pub id: u16,
    pub schema_id: u16,
    pub topic: String,
    pub message_encoding: String,
    pub metadata: BTreeMap<String, String>,
}

/// One message encountered in file order, with both MCAP clocks unchanged.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawMessageFact {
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

/// One standalone MCAP Metadata record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawMetadataFact {
    pub record_ordinal: u64,
    pub name: String,
    pub fields: BTreeMap<String, String>,
}

/// Raw, deterministic catalog facts for one opened MCAP file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawMcapIndex {
    pub byte_integrity_sha256: AdapterByteSha256,
    pub file_bytes: u64,
    /// Physical chunk count checked against structure and any retained summary.
    pub chunk_count: u64,
    pub schemas: Vec<RawSchemaFact>,
    pub channels: Vec<RawChannelFact>,
    pub messages: Vec<RawMessageFact>,
    pub metadata: Vec<RawMetadataFact>,
}

/// One securely opened, bounded MCAP together with its authenticated index.
///
/// The source path is deliberately not retained. Callers that must derive an
/// exact private projection can use the bytes and index without reopening the
/// source through a weaker path API.
pub struct IndexedMcapFile {
    _file: File,
    bytes: Vec<u8>,
    index: RawMcapIndex,
}

impl IndexedMcapFile {
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[must_use]
    pub const fn index(&self) -> &RawMcapIndex {
        &self.index
    }
}

/// Path-opening failure categories. No variant carries a path or OS message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathErrorKind {
    Invalid,
    Missing,
    UnsafeResolution,
    NotRegular,
    PermissionDenied,
    Unavailable,
}

/// The budget that rejected an input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LimitKind {
    FileBytes,
    RecordBytes,
    Chunks,
    DecodedChunkBytes,
    TotalDecodedChunkBytes,
    SchemaRecords,
    SchemaBytes,
    ChannelRecords,
    MessageRecords,
    MessageBytes,
    MetadataRecords,
    MetadataBytes,
    StringBytes,
    AttachmentRecords,
}

/// Stable corruption categories which do not include parser-controlled text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorruptionKind {
    Truncated,
    Structure,
    Checksum,
    Summary,
    Index,
    Reference,
    Compression,
}

/// A definition ID whose conflicting reuse was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DefinitionKind {
    Schema,
    Channel,
}

/// Value-free failure reasons safe for logs and RPC status mapping.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IndexError {
    Path(PathErrorKind),
    ReadFailed,
    SourceChanged,
    HashMismatch,
    SizeMismatch,
    LimitExceeded(LimitKind),
    Corrupt(CorruptionKind),
    DuplicateDefinition(DefinitionKind),
    UnsupportedCompression,
    UnsupportedPlatform,
}

impl fmt::Display for IndexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path(kind) => write!(formatter, "MCAP path rejected: {kind:?}"),
            Self::ReadFailed => formatter.write_str("MCAP read failed"),
            Self::SourceChanged => formatter.write_str("MCAP source changed during read"),
            Self::HashMismatch => {
                formatter.write_str("MCAP adapter byte-integrity receipt mismatch")
            }
            Self::SizeMismatch => formatter.write_str("MCAP object byte size mismatch"),
            Self::LimitExceeded(kind) => write!(formatter, "MCAP limit exceeded: {kind:?}"),
            Self::Corrupt(kind) => write!(formatter, "MCAP content rejected: {kind:?}"),
            Self::DuplicateDefinition(kind) => {
                write!(formatter, "MCAP definition ID conflict: {kind:?}")
            }
            Self::UnsupportedCompression => formatter.write_str("MCAP compression is unsupported"),
            Self::UnsupportedPlatform => formatter.write_str("MCAP path platform is unsupported"),
        }
    }
}

impl std::error::Error for IndexError {}

/// Incrementally collects and indexes one complete MCAP object.
///
/// The transport supplies body chunks in order. No catalog facts are exposed
/// until [`Self::finish`] verifies the complete byte stream and parses it.
pub struct WholeObjectMcapIndexer {
    bytes: Vec<u8>,
    digest: Sha256,
    exact_file_bytes: Option<u64>,
    expected_byte_integrity_sha256: AdapterByteSha256,
    failure: Option<IndexError>,
    limits: IndexLimits,
}

impl WholeObjectMcapIndexer {
    /// Starts one whole-object collection.
    ///
    /// # Errors
    ///
    /// Returns a bounded [`IndexError`] when the declared or authoritative
    /// object facts cannot be admitted.
    pub fn new(
        expected_file_bytes: Option<u64>,
        declared_file_bytes: Option<u64>,
        expected_byte_integrity_sha256: AdapterByteSha256,
        limits: &IndexLimits,
    ) -> Result<Self, IndexError> {
        if expected_file_bytes.is_some_and(|bytes| bytes > limits.max_file_bytes)
            || declared_file_bytes.is_some_and(|bytes| bytes > limits.max_file_bytes)
        {
            return Err(IndexError::LimitExceeded(LimitKind::FileBytes));
        }
        if expected_file_bytes
            .zip(declared_file_bytes)
            .is_some_and(|(expected, declared)| expected != declared)
        {
            return Err(IndexError::SizeMismatch);
        }
        Ok(Self {
            bytes: Vec::new(),
            digest: Sha256::new(),
            exact_file_bytes: expected_file_bytes.or(declared_file_bytes),
            expected_byte_integrity_sha256,
            failure: None,
            limits: limits.clone(),
        })
    }

    /// Adds the next transport body chunk in order.
    ///
    /// # Errors
    ///
    /// Returns a bounded [`IndexError`] when the accumulated body cannot be
    /// admitted. The first failure poisons the collector so [`Self::finish`]
    /// cannot authenticate only a previously accepted prefix.
    pub fn push(&mut self, chunk: &[u8]) -> Result<(), IndexError> {
        if let Some(error) = &self.failure {
            return Err(error.clone());
        }
        if let Err(error) = self.try_push(chunk) {
            self.failure = Some(error.clone());
            return Err(error);
        }
        Ok(())
    }

    fn try_push(&mut self, chunk: &[u8]) -> Result<(), IndexError> {
        let current = u64::try_from(self.bytes.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
        let added = u64::try_from(chunk.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
        let next = current
            .checked_add(added)
            .ok_or(IndexError::LimitExceeded(LimitKind::FileBytes))?;
        enforce(next, self.limits.max_file_bytes, LimitKind::FileBytes)?;
        if self
            .exact_file_bytes
            .is_some_and(|expected| next > expected)
        {
            return Err(IndexError::SizeMismatch);
        }
        self.bytes
            .try_reserve(chunk.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
        self.digest.update(chunk);
        self.bytes.extend_from_slice(chunk);
        Ok(())
    }

    /// Verifies and indexes the complete object.
    ///
    /// # Errors
    ///
    /// Returns a bounded [`IndexError`] for size, digest, resource, or MCAP
    /// validation failure.
    pub fn finish(self) -> Result<RawMcapIndex, IndexError> {
        if let Some(error) = self.failure {
            return Err(error);
        }
        let file_bytes = u64::try_from(self.bytes.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
        if self
            .exact_file_bytes
            .is_some_and(|expected| file_bytes != expected)
        {
            return Err(IndexError::SizeMismatch);
        }
        let digest = AdapterByteSha256(self.digest.finalize().into());
        index_hashed_bytes(
            &self.bytes,
            digest,
            Some(self.expected_byte_integrity_sha256),
            &self.limits,
        )
    }
}

/// Indexes one already-read MCAP byte stream under the same integrity and
/// parser budgets as [`index_file`].
///
/// This entry point is intended for bounded object-store transports. The
/// transport remains responsible for limiting bytes while they are in flight;
/// this function independently rejects an over-budget completed body before
/// hashing or parsing it.
///
/// # Errors
///
/// Returns a typed, value-free [`IndexError`] for an oversized body, digest
/// mismatch, resource exhaustion, or invalid MCAP structure.
pub fn index_bytes(
    bytes: &[u8],
    expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    limits: &IndexLimits,
) -> Result<RawMcapIndex, IndexError> {
    let byte_count =
        u64::try_from(bytes.len()).map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
    enforce(byte_count, limits.max_file_bytes, LimitKind::FileBytes)?;
    let digest = AdapterByteSha256(Sha256::digest(bytes).into());
    index_hashed_bytes(bytes, digest, expected_byte_integrity_sha256, limits)
}

fn index_hashed_bytes(
    bytes: &[u8],
    digest: AdapterByteSha256,
    expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    limits: &IndexLimits,
) -> Result<RawMcapIndex, IndexError> {
    let byte_count =
        u64::try_from(bytes.len()).map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
    enforce(byte_count, limits.max_file_bytes, LimitKind::FileBytes)?;

    if expected_byte_integrity_sha256.is_some_and(|expected| expected != digest) {
        return Err(IndexError::HashMismatch);
    }

    parse_bytes(bytes, digest, limits)
}

/// Securely open and index a relative MCAP path beneath an absolute allowlist root.
///
/// The caller may provide a previously recorded adapter byte-integrity receipt.
/// Hashing and parsing use the same single-open byte stream, so a pathname
/// replacement after open does not change the bytes parsed. The receipt is not
/// an authoritative Engram product content hash.
///
/// # Errors
///
/// Returns a typed, value-free [`IndexError`] for unsafe resolution, resource
/// exhaustion, changed input, digest mismatch, or invalid MCAP structure.
#[cfg(unix)]
pub fn index_file(
    allowlist_root: &Path,
    relative_path: &Path,
    expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    limits: &IndexLimits,
) -> Result<RawMcapIndex, IndexError> {
    read_indexed_file(
        allowlist_root,
        relative_path,
        expected_byte_integrity_sha256,
        limits,
    )
    .map(|opened| opened.index)
}

/// Securely opens, authenticates, bounds, and indexes one local MCAP while
/// retaining the exact bytes read through the admitted descriptor.
///
/// # Errors
///
/// Returns a value-free [`IndexError`] for unsafe resolution, source changes,
/// digest mismatch, malformed MCAP, or a resource-limit violation.
#[cfg(unix)]
pub fn read_indexed_file(
    allowlist_root: &Path,
    relative_path: &Path,
    expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    limits: &IndexLimits,
) -> Result<IndexedMcapFile, IndexError> {
    let file = open_beneath(allowlist_root, relative_path)?;
    read_indexed_open_file(file, expected_byte_integrity_sha256, limits)
}

/// Engram currently supports this adapter only on its Unix development hosts.
#[cfg(not(unix))]
pub fn index_file(
    _allowlist_root: &Path,
    _relative_path: &Path,
    _expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    _limits: &IndexLimits,
) -> Result<RawMcapIndex, IndexError> {
    Err(IndexError::UnsupportedPlatform)
}

/// Non-Unix hosts cannot provide the descriptor-relative path boundary used by
/// the exact local Evidence adapter.
#[cfg(not(unix))]
pub fn read_indexed_file(
    _allowlist_root: &Path,
    _relative_path: &Path,
    _expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    _limits: &IndexLimits,
) -> Result<IndexedMcapFile, IndexError> {
    Err(IndexError::UnsupportedPlatform)
}

#[cfg(unix)]
fn open_beneath(root: &Path, relative: &Path) -> Result<File, IndexError> {
    use rustix::fs::{open, openat, Mode, OFlags};

    if !root.is_absolute() {
        return Err(IndexError::Path(PathErrorKind::Invalid));
    }

    let mut components = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(value) => components.push(value.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(IndexError::Path(PathErrorKind::UnsafeResolution));
            }
        }
    }
    let Some((final_name, parents)) = components.split_last() else {
        return Err(IndexError::Path(PathErrorKind::Invalid));
    };

    let directory_flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW;
    let mut directory =
        open(root, directory_flags, Mode::empty()).map_err(|error| map_open_error(error, true))?;

    for component in parents {
        directory = openat(&directory, component, directory_flags, Mode::empty())
            .map_err(|error| map_open_error(error, false))?;
    }

    let file_flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let descriptor = openat(&directory, final_name, file_flags, Mode::empty())
        .map_err(|error| map_open_error(error, false))?;
    let file = File::from(descriptor);
    let metadata = file.metadata().map_err(|_| IndexError::ReadFailed)?;
    if !metadata.is_file() {
        return Err(IndexError::Path(PathErrorKind::NotRegular));
    }
    Ok(file)
}

#[cfg(unix)]
fn map_open_error(error: rustix::io::Errno, opening_root: bool) -> IndexError {
    use rustix::io::Errno;

    let kind = if error == Errno::NOENT {
        if opening_root {
            PathErrorKind::Unavailable
        } else {
            PathErrorKind::Missing
        }
    } else if error == Errno::LOOP || error == Errno::NOTDIR {
        PathErrorKind::UnsafeResolution
    } else if error == Errno::ACCESS || error == Errno::PERM {
        PathErrorKind::PermissionDenied
    } else {
        PathErrorKind::Unavailable
    };
    IndexError::Path(kind)
}

#[cfg(unix)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FileSnapshot {
    device: u64,
    inode: u64,
    bytes: u64,
    modified_seconds: i64,
    modified_nanoseconds: i64,
    changed_seconds: i64,
    changed_nanoseconds: i64,
}

#[cfg(unix)]
impl FileSnapshot {
    fn read(file: &File) -> Result<Self, IndexError> {
        use std::os::unix::fs::MetadataExt;

        let metadata = file.metadata().map_err(|_| IndexError::ReadFailed)?;
        if !metadata.is_file() {
            return Err(IndexError::Path(PathErrorKind::NotRegular));
        }
        Ok(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            bytes: metadata.size(),
            modified_seconds: metadata.mtime(),
            modified_nanoseconds: metadata.mtime_nsec(),
            changed_seconds: metadata.ctime(),
            changed_nanoseconds: metadata.ctime_nsec(),
        })
    }
}

#[cfg(unix)]
fn read_indexed_open_file(
    mut file: File,
    expected_byte_integrity_sha256: Option<AdapterByteSha256>,
    limits: &IndexLimits,
) -> Result<IndexedMcapFile, IndexError> {
    let before = FileSnapshot::read(&file)?;
    enforce(before.bytes, limits.max_file_bytes, LimitKind::FileBytes)?;

    let initial_capacity = usize::try_from(before.bytes.min(1024 * 1024))
        .map_err(|_| IndexError::LimitExceeded(LimitKind::FileBytes))?;
    let mut bytes = Vec::with_capacity(initial_capacity);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|_| IndexError::ReadFailed)?;
        if read == 0 {
            break;
        }
        let next_len = u64::try_from(bytes.len())
            .ok()
            .and_then(|length| length.checked_add(read as u64))
            .ok_or(IndexError::LimitExceeded(LimitKind::FileBytes))?;
        enforce(next_len, limits.max_file_bytes, LimitKind::FileBytes)?;
        hasher.update(&buffer[..read]);
        bytes.extend_from_slice(&buffer[..read]);
    }

    let after = FileSnapshot::read(&file)?;
    if before != after || before.bytes != bytes.len() as u64 {
        return Err(IndexError::SourceChanged);
    }

    let digest = AdapterByteSha256(hasher.finalize().into());
    if expected_byte_integrity_sha256.is_some_and(|expected| expected != digest) {
        return Err(IndexError::HashMismatch);
    }

    let index = parse_bytes(&bytes, digest, limits)?;
    Ok(IndexedMcapFile {
        _file: file,
        bytes,
        index,
    })
}

fn parse_bytes(
    bytes: &[u8],
    digest: AdapterByteSha256,
    limits: &IndexLimits,
) -> Result<RawMcapIndex, IndexError> {
    let preflight = validate_structure_and_crcs(bytes, limits)?;
    let observed = flatten_data_section(bytes, limits)?;
    validate_summary(bytes, &observed, preflight, limits)?;

    Ok(RawMcapIndex {
        byte_integrity_sha256: digest,
        file_bytes: bytes.len() as u64,
        chunk_count: preflight.chunk_count,
        schemas: observed.schemas,
        channels: observed.channels,
        messages: observed.messages,
        metadata: observed.metadata,
    })
}

fn validate_structure_and_crcs(
    bytes: &[u8],
    limits: &IndexLimits,
) -> Result<Preflight, IndexError> {
    if !bytes.starts_with(mcap::MAGIC) || !bytes.ends_with(mcap::MAGIC) {
        return Err(IndexError::Corrupt(CorruptionKind::Structure));
    }
    let content_end = bytes
        .len()
        .checked_sub(mcap::MAGIC.len())
        .ok_or(IndexError::Corrupt(CorruptionKind::Truncated))?;
    let mut cursor = mcap::MAGIC.len() as u64;
    let mut data_end = None;
    let mut footer = None;
    let mut preflight = Preflight::default();
    let mut decoded_bytes = 0_u64;
    while cursor < content_end as u64 {
        let record = top_level_record(bytes, cursor, content_end as u64)
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Structure))?;
        enforce(
            record.body.len() as u64,
            limits.max_record_bytes,
            LimitKind::RecordBytes,
        )?;
        if record.opcode == mcap::records::op::CHUNK {
            preflight_chunk(record.body, &mut preflight, &mut decoded_bytes, limits)?;
        }
        if record.opcode == mcap::records::op::DATA_END {
            if data_end.is_some() || record.body.len() != 4 {
                return Err(IndexError::Corrupt(CorruptionKind::Structure));
            }
            let stored = u32::from_le_bytes(
                record
                    .body
                    .try_into()
                    .map_err(|_| IndexError::Corrupt(CorruptionKind::Structure))?,
            );
            let data_end_start = usize::try_from(cursor)
                .map_err(|_| IndexError::Corrupt(CorruptionKind::Structure))?;
            if stored != 0 && crc32fast::hash(&bytes[..data_end_start]) != stored {
                return Err(IndexError::Corrupt(CorruptionKind::Checksum));
            }
            data_end = Some((cursor, cursor + record.total_bytes));
        } else if record.opcode == mcap::records::op::FOOTER {
            if footer.is_some() || record.body.len() != 20 {
                return Err(IndexError::Corrupt(CorruptionKind::Structure));
            }
            footer = Some((cursor, record.body));
        }
        cursor = cursor
            .checked_add(record.total_bytes)
            .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?;
    }
    let (data_end_start, data_end_after) =
        data_end.ok_or(IndexError::Corrupt(CorruptionKind::Truncated))?;
    let (footer_start, footer_body) = footer.ok_or(IndexError::Corrupt(CorruptionKind::Summary))?;
    if cursor != content_end as u64
        || data_end_start >= footer_start
        || footer_start + 29 != content_end as u64
    {
        return Err(IndexError::Corrupt(CorruptionKind::Truncated));
    }
    let stored_summary_crc = u32::from_le_bytes(
        footer_body[16..20]
            .try_into()
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Summary))?,
    );
    if stored_summary_crc != 0 {
        let footer_prefix_end = usize::try_from(footer_start + 9 + 16)
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Summary))?;
        let summary_start = usize::try_from(data_end_after)
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Summary))?;
        if crc32fast::hash(&bytes[summary_start..footer_prefix_end]) != stored_summary_crc {
            return Err(IndexError::Corrupt(CorruptionKind::Checksum));
        }
    }
    Ok(preflight)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Preflight {
    chunk_count: u64,
}

fn preflight_chunk(
    body: &[u8],
    preflight: &mut Preflight,
    decoded_bytes: &mut u64,
    limits: &IndexLimits,
) -> Result<(), IndexError> {
    if body.len() < 40 {
        return Err(IndexError::Corrupt(CorruptionKind::Structure));
    }
    let uncompressed_size = read_u64(body, 16)?;
    let compression_bytes = usize::try_from(read_u32(body, 28)?)
        .map_err(|_| IndexError::LimitExceeded(LimitKind::StringBytes))?;
    enforce(
        compression_bytes as u64,
        limits.max_string_bytes,
        LimitKind::StringBytes,
    )?;
    let compression_end = 32_usize
        .checked_add(compression_bytes)
        .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?;
    let compressed_size_offset_end = compression_end
        .checked_add(8)
        .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?;
    if compressed_size_offset_end > body.len() {
        return Err(IndexError::Corrupt(CorruptionKind::Structure));
    }
    validate_compression_bytes(&body[32..compression_end])?;
    let compressed_size = read_u64(body, compression_end)?;
    let record_end = (compressed_size_offset_end as u64)
        .checked_add(compressed_size)
        .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?;
    if record_end > body.len() as u64 {
        return Err(IndexError::Corrupt(CorruptionKind::Structure));
    }
    increment(
        &mut preflight.chunk_count,
        limits.max_chunks,
        LimitKind::Chunks,
    )?;
    enforce(
        uncompressed_size,
        limits.max_decoded_chunk_bytes,
        LimitKind::DecodedChunkBytes,
    )?;
    charge(
        decoded_bytes,
        uncompressed_size,
        limits.max_total_decoded_chunk_bytes,
        LimitKind::TotalDecodedChunkBytes,
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SchemaIdentity {
    name: String,
    encoding: String,
    data_bytes: u64,
    data_byte_sha256: AdapterByteSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ChannelIdentity {
    schema_id: u16,
    topic: String,
    message_encoding: String,
    metadata: BTreeMap<String, String>,
}

#[derive(Debug, Default)]
struct Observed {
    schemas: Vec<RawSchemaFact>,
    channels: Vec<RawChannelFact>,
    messages: Vec<RawMessageFact>,
    metadata: Vec<RawMetadataFact>,
    schema_by_id: HashMap<u16, SchemaIdentity>,
    channel_by_id: HashMap<u16, ChannelIdentity>,
    channel_message_counts: BTreeMap<u16, u64>,
    attachment_count: u64,
    message_start_time: Option<u64>,
    message_end_time: Option<u64>,
}

fn flatten_data_section(bytes: &[u8], limits: &IndexLimits) -> Result<Observed, IndexError> {
    let reader = mcap::read::ChunkFlattener::new(bytes).map_err(IndexError::from)?;
    let mut state = FlattenState::new(limits);
    for record in reader {
        if state.consume(record.map_err(IndexError::from)?)? {
            break;
        }
    }
    state.finish()
}

struct FlattenState<'a> {
    limits: &'a IndexLimits,
    observed: Observed,
    ordinal: u64,
    saw_header: bool,
    saw_data_end: bool,
    schema_bytes: u64,
    message_bytes: u64,
    metadata_bytes: u64,
}

impl<'a> FlattenState<'a> {
    fn new(limits: &'a IndexLimits) -> Self {
        Self {
            limits,
            observed: Observed::default(),
            ordinal: 0,
            saw_header: false,
            saw_data_end: false,
            schema_bytes: 0,
            message_bytes: 0,
            metadata_bytes: 0,
        }
    }

    fn consume(&mut self, record: Record<'_>) -> Result<bool, IndexError> {
        enforce_flattened_record_size(&record, self.limits)?;
        let record_ordinal = self.ordinal;
        self.ordinal = self
            .ordinal
            .checked_add(1)
            .ok_or(IndexError::LimitExceeded(LimitKind::MessageRecords))?;
        match record {
            Record::Header(header) => {
                if self.saw_header {
                    return Err(IndexError::Corrupt(CorruptionKind::Structure));
                }
                self.saw_header = true;
                enforce_string(&header.profile, self.limits)?;
                enforce_string(&header.library, self.limits)?;
            }
            Record::DataEnd(_) => {
                self.saw_data_end = true;
                return Ok(true);
            }
            Record::Schema { header, data } => self.schema(record_ordinal, header, &data)?,
            Record::Channel(channel) => self.channel(record_ordinal, channel)?,
            Record::Message { header, data } => self.message(record_ordinal, header, &data)?,
            Record::Metadata(metadata) => self.metadata(record_ordinal, metadata)?,
            Record::Attachment { .. } => increment(
                &mut self.observed.attachment_count,
                self.limits.max_attachment_records,
                LimitKind::AttachmentRecords,
            )?,
            _ => {}
        }
        Ok(false)
    }

    fn schema(
        &mut self,
        record_ordinal: u64,
        header: mcap::records::SchemaHeader,
        data: &[u8],
    ) -> Result<(), IndexError> {
        increment_vec(
            self.observed.schemas.len(),
            self.limits.max_schema_records,
            LimitKind::SchemaRecords,
        )?;
        enforce_string(&header.name, self.limits)?;
        enforce_string(&header.encoding, self.limits)?;
        charge(
            &mut self.schema_bytes,
            data.len() as u64,
            self.limits.max_schema_bytes,
            LimitKind::SchemaBytes,
        )?;
        let identity = SchemaIdentity {
            name: header.name,
            encoding: header.encoding,
            data_bytes: data.len() as u64,
            data_byte_sha256: adapter_byte_sha256(data),
        };
        if header.id == 0 {
            return Err(IndexError::Corrupt(CorruptionKind::Reference));
        }
        if self
            .observed
            .schema_by_id
            .get(&header.id)
            .is_some_and(|existing| existing != &identity)
        {
            return Err(IndexError::DuplicateDefinition(DefinitionKind::Schema));
        }
        self.observed
            .schema_by_id
            .entry(header.id)
            .or_insert_with(|| identity.clone());
        self.observed.schemas.push(RawSchemaFact {
            record_ordinal,
            id: header.id,
            name: identity.name,
            encoding: identity.encoding,
            data_bytes: identity.data_bytes,
            data_byte_sha256: identity.data_byte_sha256,
        });
        Ok(())
    }

    fn channel(
        &mut self,
        record_ordinal: u64,
        channel: mcap::records::Channel,
    ) -> Result<(), IndexError> {
        increment_vec(
            self.observed.channels.len(),
            self.limits.max_channel_records,
            LimitKind::ChannelRecords,
        )?;
        enforce_string(&channel.topic, self.limits)?;
        enforce_string(&channel.message_encoding, self.limits)?;
        charge_metadata(&channel.metadata, &mut self.metadata_bytes, self.limits)?;
        if channel.schema_id != 0 && !self.observed.schema_by_id.contains_key(&channel.schema_id) {
            return Err(IndexError::Corrupt(CorruptionKind::Reference));
        }
        let identity = ChannelIdentity {
            schema_id: channel.schema_id,
            topic: channel.topic,
            message_encoding: channel.message_encoding,
            metadata: channel.metadata,
        };
        if self
            .observed
            .channel_by_id
            .get(&channel.id)
            .is_some_and(|existing| existing != &identity)
        {
            return Err(IndexError::DuplicateDefinition(DefinitionKind::Channel));
        }
        self.observed
            .channel_by_id
            .entry(channel.id)
            .or_insert_with(|| identity.clone());
        self.observed.channels.push(RawChannelFact {
            record_ordinal,
            id: channel.id,
            schema_id: identity.schema_id,
            topic: identity.topic,
            message_encoding: identity.message_encoding,
            metadata: identity.metadata,
        });
        Ok(())
    }

    fn message(
        &mut self,
        record_ordinal: u64,
        header: mcap::records::MessageHeader,
        data: &[u8],
    ) -> Result<(), IndexError> {
        increment_vec(
            self.observed.messages.len(),
            self.limits.max_message_records,
            LimitKind::MessageRecords,
        )?;
        if !self.observed.channel_by_id.contains_key(&header.channel_id) {
            return Err(IndexError::Corrupt(CorruptionKind::Reference));
        }
        charge(
            &mut self.message_bytes,
            data.len() as u64,
            self.limits.max_message_bytes,
            LimitKind::MessageBytes,
        )?;
        let count = self
            .observed
            .channel_message_counts
            .entry(header.channel_id)
            .or_default();
        let channel_message_ordinal = *count;
        *count = count
            .checked_add(1)
            .ok_or(IndexError::LimitExceeded(LimitKind::MessageRecords))?;
        self.observed.message_start_time = Some(
            self.observed
                .message_start_time
                .map_or(header.log_time, |current| {
                    cmp::min(current, header.log_time)
                }),
        );
        self.observed.message_end_time = Some(
            self.observed
                .message_end_time
                .map_or(header.log_time, |current| {
                    cmp::max(current, header.log_time)
                }),
        );
        let message_ordinal = self.observed.messages.len() as u64;
        self.observed.messages.push(RawMessageFact {
            record_ordinal,
            message_ordinal,
            channel_message_ordinal,
            channel_id: header.channel_id,
            sequence: header.sequence,
            log_time_ns: header.log_time,
            publish_time_ns: header.publish_time,
            data_bytes: data.len() as u64,
            data_byte_sha256: adapter_byte_sha256(data),
        });
        Ok(())
    }

    fn metadata(
        &mut self,
        record_ordinal: u64,
        metadata: mcap::records::Metadata,
    ) -> Result<(), IndexError> {
        increment_vec(
            self.observed.metadata.len(),
            self.limits.max_metadata_records,
            LimitKind::MetadataRecords,
        )?;
        enforce_string(&metadata.name, self.limits)?;
        charge(
            &mut self.metadata_bytes,
            metadata.name.len() as u64,
            self.limits.max_metadata_bytes,
            LimitKind::MetadataBytes,
        )?;
        charge_metadata(&metadata.metadata, &mut self.metadata_bytes, self.limits)?;
        self.observed.metadata.push(RawMetadataFact {
            record_ordinal,
            name: metadata.name,
            fields: metadata.metadata,
        });
        Ok(())
    }

    fn finish(self) -> Result<Observed, IndexError> {
        if !self.saw_header || !self.saw_data_end {
            return Err(IndexError::Corrupt(CorruptionKind::Truncated));
        }
        Ok(self.observed)
    }
}

fn enforce_flattened_record_size(
    record: &Record<'_>,
    limits: &IndexLimits,
) -> Result<(), IndexError> {
    let body_bytes = match record {
        Record::Header(header) => checked_sum(&[
            serialized_string_bytes(&header.profile)?,
            serialized_string_bytes(&header.library)?,
        ])?,
        Record::Schema { header, data } => checked_sum(&[
            2,
            serialized_string_bytes(&header.name)?,
            serialized_string_bytes(&header.encoding)?,
            4,
            data.len() as u64,
        ])?,
        Record::Channel(channel) => checked_sum(&[
            4,
            serialized_string_bytes(&channel.topic)?,
            serialized_string_bytes(&channel.message_encoding)?,
            serialized_metadata_bytes(&channel.metadata)?,
        ])?,
        Record::Message { data, .. } => checked_sum(&[22, data.len() as u64])?,
        Record::Metadata(metadata) => checked_sum(&[
            serialized_string_bytes(&metadata.name)?,
            serialized_metadata_bytes(&metadata.metadata)?,
        ])?,
        Record::Attachment { header, data, .. } => checked_sum(&[
            16,
            serialized_string_bytes(&header.name)?,
            serialized_string_bytes(&header.media_type)?,
            8,
            data.len() as u64,
            4,
        ])?,
        Record::Unknown { data, .. } => data.len() as u64,
        _ => return Ok(()),
    };
    enforce(body_bytes, limits.max_record_bytes, LimitKind::RecordBytes)
}

fn serialized_string_bytes(value: &str) -> Result<u64, IndexError> {
    4_u64
        .checked_add(value.len() as u64)
        .ok_or(IndexError::LimitExceeded(LimitKind::RecordBytes))
}

fn serialized_metadata_bytes(metadata: &BTreeMap<String, String>) -> Result<u64, IndexError> {
    let mut bytes = 4_u64;
    for (key, value) in metadata {
        bytes = checked_sum(&[bytes, 8, key.len() as u64, value.len() as u64])?;
    }
    Ok(bytes)
}

fn checked_sum(values: &[u64]) -> Result<u64, IndexError> {
    values.iter().try_fold(0_u64, |total, value| {
        total
            .checked_add(*value)
            .ok_or(IndexError::LimitExceeded(LimitKind::RecordBytes))
    })
}

fn validate_summary(
    bytes: &[u8],
    observed: &Observed,
    preflight: Preflight,
    limits: &IndexLimits,
) -> Result<(), IndexError> {
    let Some(summary) = mcap::Summary::read(bytes).map_err(IndexError::from)? else {
        return Ok(());
    };
    let footer = mcap::read::footer(bytes).map_err(IndexError::from)?;
    if footer.summary_start == 0 || footer.summary_start >= bytes.len() as u64 {
        return Err(IndexError::Corrupt(CorruptionKind::Summary));
    }

    if let Some(statistics) = &summary.stats {
        let expected_message_count = observed.messages.len() as u64;
        let expected_schema_count = u16::try_from(observed.schema_by_id.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::SchemaRecords))?;
        let expected_channel_count = u32::try_from(observed.channel_by_id.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::ChannelRecords))?;
        let expected_metadata_count = u32::try_from(observed.metadata.len())
            .map_err(|_| IndexError::LimitExceeded(LimitKind::MetadataRecords))?;
        let expected_attachment_count = u32::try_from(observed.attachment_count)
            .map_err(|_| IndexError::LimitExceeded(LimitKind::AttachmentRecords))?;
        let expected_chunk_count = u32::try_from(preflight.chunk_count)
            .map_err(|_| IndexError::LimitExceeded(LimitKind::Chunks))?;
        if statistics.message_count != expected_message_count
            || statistics.schema_count != expected_schema_count
            || statistics.channel_count != expected_channel_count
            || statistics.metadata_count != expected_metadata_count
            || statistics.attachment_count != expected_attachment_count
            || statistics.chunk_count != expected_chunk_count
            || statistics.channel_message_counts != observed.channel_message_counts
            || statistics.message_start_time != observed.message_start_time.unwrap_or(0)
            || statistics.message_end_time != observed.message_end_time.unwrap_or(0)
        {
            return Err(IndexError::Corrupt(CorruptionKind::Summary));
        }
    }

    for (id, schema) in &summary.schemas {
        let Some(expected) = observed.schema_by_id.get(id) else {
            return Err(IndexError::Corrupt(CorruptionKind::Summary));
        };
        if schema.name != expected.name
            || schema.encoding != expected.encoding
            || schema.data.len() as u64 != expected.data_bytes
            || adapter_byte_sha256(&schema.data) != expected.data_byte_sha256
        {
            return Err(IndexError::Corrupt(CorruptionKind::Summary));
        }
    }
    for (id, channel) in &summary.channels {
        let Some(expected) = observed.channel_by_id.get(id) else {
            return Err(IndexError::Corrupt(CorruptionKind::Summary));
        };
        if channel.schema.as_ref().map_or(0, |schema| schema.id) != expected.schema_id
            || channel.topic != expected.topic
            || channel.message_encoding != expected.message_encoding
            || channel.metadata != expected.metadata
        {
            return Err(IndexError::Corrupt(CorruptionKind::Summary));
        }
    }

    enforce(
        summary.chunk_indexes.len() as u64,
        limits.max_chunks,
        LimitKind::Chunks,
    )?;
    for index in &summary.chunk_indexes {
        validate_chunk_index(bytes, footer.summary_start, index, observed, limits)?;
    }
    enforce(
        summary.metadata_indexes.len() as u64,
        limits.max_metadata_records,
        LimitKind::MetadataRecords,
    )?;
    for index in &summary.metadata_indexes {
        validate_metadata_index(bytes, footer.summary_start, index)?;
    }
    enforce(
        summary.attachment_indexes.len() as u64,
        limits.max_attachment_records,
        LimitKind::AttachmentRecords,
    )?;
    for index in &summary.attachment_indexes {
        validate_attachment_index(bytes, footer.summary_start, index)?;
    }
    Ok(())
}

fn validate_chunk_index(
    bytes: &[u8],
    summary_start: u64,
    index: &mcap::records::ChunkIndex,
    observed: &Observed,
    limits: &IndexLimits,
) -> Result<(), IndexError> {
    validate_compression(&index.compression)?;
    enforce(
        index.uncompressed_size,
        limits.max_decoded_chunk_bytes,
        LimitKind::DecodedChunkBytes,
    )?;
    let record = top_level_record(bytes, index.chunk_start_offset, summary_start)?;
    if record.opcode != mcap::records::op::CHUNK || record.total_bytes != index.chunk_length {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    let parsed = mcap::parse_record(record.opcode, record.body).map_err(IndexError::from)?;
    let Record::Chunk { header, data } = parsed else {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    };
    if header.message_start_time != index.message_start_time
        || header.message_end_time != index.message_end_time
        || header.uncompressed_size != index.uncompressed_size
        || header.compressed_size != index.compressed_size
        || header.compression != index.compression
        || data.len() as u64 != index.compressed_size
    {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }

    let chunk_end = index
        .chunk_start_offset
        .checked_add(index.chunk_length)
        .ok_or(IndexError::Corrupt(CorruptionKind::Index))?;
    let index_end = chunk_end
        .checked_add(index.message_index_length)
        .ok_or(IndexError::Corrupt(CorruptionKind::Index))?;
    if index_end > summary_start {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    if index.message_index_offsets.is_empty() {
        if index.message_index_length != 0 {
            return Err(IndexError::Corrupt(CorruptionKind::Index));
        }
        return Ok(());
    }

    let mut spans = Vec::with_capacity(index.message_index_offsets.len());
    for (channel_id, offset) in &index.message_index_offsets {
        if !observed.channel_by_id.contains_key(channel_id) || *offset < chunk_end {
            return Err(IndexError::Corrupt(CorruptionKind::Index));
        }
        let record = top_level_record(bytes, *offset, index_end)?;
        if record.opcode != mcap::records::op::MESSAGE_INDEX {
            return Err(IndexError::Corrupt(CorruptionKind::Index));
        }
        let parsed = mcap::parse_record(record.opcode, record.body).map_err(IndexError::from)?;
        let Record::MessageIndex(message_index) = parsed else {
            return Err(IndexError::Corrupt(CorruptionKind::Index));
        };
        if message_index.channel_id != *channel_id
            || message_index.records.len() as u64 > limits.max_message_records
            || message_index
                .records
                .iter()
                .any(|entry| entry.offset >= index.uncompressed_size)
        {
            return Err(IndexError::Corrupt(CorruptionKind::Index));
        }
        spans.push((*offset, offset + record.total_bytes));
    }
    spans.sort_unstable_by_key(|span| span.0);
    let mut cursor = chunk_end;
    for (start, end) in spans {
        if start != cursor || end > index_end {
            return Err(IndexError::Corrupt(CorruptionKind::Index));
        }
        cursor = end;
    }
    if cursor != index_end {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    Ok(())
}

fn validate_metadata_index(
    bytes: &[u8],
    summary_start: u64,
    index: &mcap::records::MetadataIndex,
) -> Result<(), IndexError> {
    let record = top_level_record(bytes, index.offset, summary_start)?;
    if record.opcode != mcap::records::op::METADATA || record.total_bytes != index.length {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    let parsed = mcap::parse_record(record.opcode, record.body).map_err(IndexError::from)?;
    let Record::Metadata(metadata) = parsed else {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    };
    if metadata.name != index.name {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    Ok(())
}

fn validate_attachment_index(
    bytes: &[u8],
    summary_start: u64,
    index: &mcap::records::AttachmentIndex,
) -> Result<(), IndexError> {
    let record = top_level_record(bytes, index.offset, summary_start)?;
    if record.opcode != mcap::records::op::ATTACHMENT || record.total_bytes != index.length {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    let parsed = mcap::parse_record(record.opcode, record.body).map_err(IndexError::from)?;
    let Record::Attachment { header, data, .. } = parsed else {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    };
    if header.log_time != index.log_time
        || header.create_time != index.create_time
        || header.name != index.name
        || header.media_type != index.media_type
        || data.len() as u64 != index.data_size
    {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    Ok(())
}

struct TopLevelRecord<'a> {
    opcode: u8,
    body: &'a [u8],
    total_bytes: u64,
}

fn top_level_record(
    bytes: &[u8],
    offset: u64,
    upper_bound: u64,
) -> Result<TopLevelRecord<'_>, IndexError> {
    let start = usize::try_from(offset).map_err(|_| IndexError::Corrupt(CorruptionKind::Index))?;
    let upper =
        usize::try_from(upper_bound).map_err(|_| IndexError::Corrupt(CorruptionKind::Index))?;
    if upper > bytes.len() || start < mcap::MAGIC.len() || start.saturating_add(9) > upper {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    let body_bytes = u64::from_le_bytes(
        bytes[start + 1..start + 9]
            .try_into()
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Index))?,
    );
    let total_bytes = 9_u64
        .checked_add(body_bytes)
        .ok_or(IndexError::Corrupt(CorruptionKind::Index))?;
    let end_u64 = offset
        .checked_add(total_bytes)
        .ok_or(IndexError::Corrupt(CorruptionKind::Index))?;
    if end_u64 > upper_bound {
        return Err(IndexError::Corrupt(CorruptionKind::Index));
    }
    let end = usize::try_from(end_u64).map_err(|_| IndexError::Corrupt(CorruptionKind::Index))?;
    Ok(TopLevelRecord {
        opcode: bytes[start],
        body: &bytes[start + 9..end],
        total_bytes,
    })
}

fn validate_compression(compression: &str) -> Result<(), IndexError> {
    validate_compression_bytes(compression.as_bytes())
}

fn validate_compression_bytes(compression: &[u8]) -> Result<(), IndexError> {
    match compression {
        b"" | b"zstd" | b"lz4" => Ok(()),
        _ => Err(IndexError::UnsupportedCompression),
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, IndexError> {
    let end = offset
        .checked_add(4)
        .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?;
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..end)
            .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?
            .try_into()
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Structure))?,
    ))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, IndexError> {
    let end = offset
        .checked_add(8)
        .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?;
    Ok(u64::from_le_bytes(
        bytes
            .get(offset..end)
            .ok_or(IndexError::Corrupt(CorruptionKind::Structure))?
            .try_into()
            .map_err(|_| IndexError::Corrupt(CorruptionKind::Structure))?,
    ))
}

fn enforce(value: u64, maximum: u64, kind: LimitKind) -> Result<(), IndexError> {
    if value > maximum {
        Err(IndexError::LimitExceeded(kind))
    } else {
        Ok(())
    }
}

fn increment(counter: &mut u64, maximum: u64, kind: LimitKind) -> Result<(), IndexError> {
    *counter = counter
        .checked_add(1)
        .ok_or(IndexError::LimitExceeded(kind))?;
    enforce(*counter, maximum, kind)
}

fn increment_vec(current: usize, maximum: u64, kind: LimitKind) -> Result<(), IndexError> {
    let next = (current as u64)
        .checked_add(1)
        .ok_or(IndexError::LimitExceeded(kind))?;
    enforce(next, maximum, kind)
}

fn charge(total: &mut u64, amount: u64, maximum: u64, kind: LimitKind) -> Result<(), IndexError> {
    *total = total
        .checked_add(amount)
        .ok_or(IndexError::LimitExceeded(kind))?;
    enforce(*total, maximum, kind)
}

fn enforce_string(value: &str, limits: &IndexLimits) -> Result<(), IndexError> {
    enforce(
        value.len() as u64,
        limits.max_string_bytes,
        LimitKind::StringBytes,
    )
}

fn charge_metadata(
    metadata: &BTreeMap<String, String>,
    total: &mut u64,
    limits: &IndexLimits,
) -> Result<(), IndexError> {
    for (key, value) in metadata {
        enforce_string(key, limits)?;
        enforce_string(value, limits)?;
        charge(
            total,
            (key.len() as u64).saturating_add(value.len() as u64),
            limits.max_metadata_bytes,
            LimitKind::MetadataBytes,
        )?;
    }
    Ok(())
}

fn adapter_byte_sha256(bytes: &[u8]) -> AdapterByteSha256 {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    AdapterByteSha256(hasher.finalize().into())
}

impl From<mcap::McapError> for IndexError {
    fn from(error: mcap::McapError) -> Self {
        use mcap::McapError;

        match error {
            McapError::BadAttachmentCrc { .. }
            | McapError::BadChunkCrc { .. }
            | McapError::BadDataCrc { .. }
            | McapError::BadSummaryCrc { .. } => IndexError::Corrupt(CorruptionKind::Checksum),
            McapError::UnexpectedEof | McapError::UnexpectedEoc => {
                IndexError::Corrupt(CorruptionKind::Truncated)
            }
            McapError::BadIndex | McapError::BadChunkStartOffset(_) => {
                IndexError::Corrupt(CorruptionKind::Index)
            }
            McapError::UnknownChannel(_, _) | McapError::UnknownSchema(_, _) => {
                IndexError::Corrupt(CorruptionKind::Reference)
            }
            McapError::ConflictingChannels(_) => {
                IndexError::DuplicateDefinition(DefinitionKind::Channel)
            }
            McapError::ConflictingSchemas(_) => {
                IndexError::DuplicateDefinition(DefinitionKind::Schema)
            }
            McapError::UnsupportedCompression(_) => IndexError::UnsupportedCompression,
            McapError::DecompressionError(_) | McapError::Io(_) => {
                IndexError::Corrupt(CorruptionKind::Compression)
            }
            McapError::RecordTooLarge { .. }
            | McapError::ChunkTooLarge(_)
            | McapError::ChunkBufferTooLarge(_) => {
                IndexError::LimitExceeded(LimitKind::DecodedChunkBytes)
            }
            McapError::BadFooter => IndexError::Corrupt(CorruptionKind::Summary),
            _ => IndexError::Corrupt(CorruptionKind::Structure),
        }
    }
}

#[cfg(all(test, unix))]
mod private_tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn an_open_descriptor_is_not_replaced_by_a_new_path_target() {
        let root = std::env::temp_dir().join(format!(
            "engram-mcap-open-descriptor-{}-{}",
            std::process::id(),
            NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("create test root");
        let original = root.join("evidence.mcap");
        let held = root.join("held.mcap");
        let original_bytes = minimal_mcap();
        fs::write(&original, &original_bytes).expect("write original");
        let file = open_beneath(&root, Path::new("evidence.mcap")).expect("secure open");
        fs::rename(&original, &held).expect("replace path after open");
        fs::write(&original, b"replacement").expect("write replacement");

        let opened = read_indexed_open_file(
            file,
            Some(adapter_byte_sha256(&original_bytes)),
            &private_test_limits(),
        )
        .expect("open descriptor retains original bytes");
        let index = opened.index();
        assert_eq!(index.file_bytes, original_bytes.len() as u64);
        assert!(index.messages.is_empty());

        fs::remove_dir_all(root).expect("remove test root");
    }

    fn minimal_mcap() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let cursor = std::io::Cursor::new(&mut bytes);
            let mut writer = mcap::WriteOptions::new()
                .use_chunks(false)
                .create(cursor)
                .expect("create writer");
            writer.finish().expect("finish writer");
        }
        bytes
    }

    fn private_test_limits() -> IndexLimits {
        IndexLimits {
            max_file_bytes: 1024 * 1024,
            max_record_bytes: 256 * 1024,
            max_chunks: 16,
            max_decoded_chunk_bytes: 1024 * 1024,
            max_total_decoded_chunk_bytes: 4 * 1024 * 1024,
            max_schema_records: 64,
            max_schema_bytes: 1024 * 1024,
            max_channel_records: 64,
            max_message_records: 1_000,
            max_message_bytes: 4 * 1024 * 1024,
            max_metadata_records: 64,
            max_metadata_bytes: 1024 * 1024,
            max_string_bytes: 4 * 1024,
            max_attachment_records: 16,
        }
    }
}
