//! Event-first MCAP evidence catalog facade.

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::path::{Path, PathBuf};

use engram_core::proto::{EventEnvelope, EvidenceReference};
use engram_evidence::{
    CatalogError, CatalogedMcap, ChannelId, ContentSha256, EvidenceId, McapChannel, McapMessage,
    McapSelection, PrivacyClass, ResolvedEvidence, StableLocator,
};
use engram_mcap_adapter::{
    index_file, AdapterByteSha256, IndexError, IndexLimits, LimitKind, PathErrorKind, RawMcapIndex,
};

const MAX_PRESIGNED_URL_BYTES: usize = 8_192;

/// One catalog ingestion request. It references existing evidence and cannot upload it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexMcap {
    pub evidence_id: EvidenceId,
    pub locator: StableLocator,
    pub expected_content: Option<ContentSha256>,
    pub privacy: PrivacyClass,
}

/// Read authority supplied for one index or open operation.
#[derive(Clone, Eq, PartialEq)]
pub enum ReadCapability {
    /// Resolve through the stable catalog locator and server-side credentials.
    CatalogLocator,
    /// Use one transient HTTPS bearer capability without changing catalog identity.
    Presigned(PresignedReadCapability),
}

impl Debug for ReadCapability {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::CatalogLocator => "CatalogLocator",
            Self::Presigned(_) => "Presigned([REDACTED])",
        })
    }
}

/// Transient read-only bearer capability. It is deliberately not serializable.
#[derive(Clone, Eq, PartialEq)]
pub struct PresignedReadCapability {
    url: String,
    expires_at_unix_seconds: u64,
}

impl PresignedReadCapability {
    /// Builds a bounded HTTPS GET capability.
    ///
    /// # Errors
    ///
    /// Rejects non-HTTPS, fragment-bearing, control-bearing, queryless, or
    /// over-budget values. Provider signature validation still belongs to the
    /// concrete source adapter.
    pub fn new(url: &str, expires_at_unix_seconds: u64) -> Result<Self, EvidenceCatalogError> {
        if url.is_empty()
            || url.len() > MAX_PRESIGNED_URL_BYTES
            || !url.starts_with("https://")
            || !url.contains('?')
            || url.contains('#')
            || url.chars().any(char::is_control)
        {
            return Err(EvidenceCatalogError::InvalidCapability);
        }
        Ok(Self {
            url: url.to_owned(),
            expires_at_unix_seconds,
        })
    }

    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    #[must_use]
    pub const fn expires_at_unix_seconds(&self) -> u64 {
        self.expires_at_unix_seconds
    }
}

impl Debug for PresignedReadCapability {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PresignedReadCapability")
            .field("url", &"[REDACTED]")
            .field("expires_at_unix_seconds", &self.expires_at_unix_seconds)
            .finish()
    }
}

/// Narrow source port hidden behind [`EvidenceCatalog`].
pub trait McapIndexSource {
    /// Reads, verifies, and indexes one locator through the supplied capability.
    ///
    /// # Errors
    ///
    /// Returns only stable catalog failures; adapters must not leak locators,
    /// bearer queries, object keys, or parser-controlled values.
    fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected_content: Option<ContentSha256>,
    ) -> Result<RawMcapIndex, EvidenceCatalogError>;
}

/// Descriptor-safe local filesystem source beneath one configured root.
pub struct LocalMcapSource {
    root_id: String,
    root: PathBuf,
    limits: IndexLimits,
}

impl LocalMcapSource {
    /// Creates one local source root.
    ///
    /// # Errors
    ///
    /// Rejects non-absolute roots and invalid logical root IDs before I/O.
    pub fn new(
        root_id: &str,
        root: impl Into<PathBuf>,
        limits: IndexLimits,
    ) -> Result<Self, EvidenceCatalogError> {
        let root = root.into();
        if !root.is_absolute()
            || engram_evidence::LocalLocator::new(root_id, "validation.mcap").is_err()
        {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        Ok(Self {
            root_id: root_id.to_owned(),
            root,
            limits,
        })
    }
}

impl McapIndexSource for LocalMcapSource {
    fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected_content: Option<ContentSha256>,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        if !matches!(capability, ReadCapability::CatalogLocator) {
            return Err(EvidenceCatalogError::UnsupportedSource);
        }
        let StableLocator::Local(locator) = locator else {
            return Err(EvidenceCatalogError::UnsupportedSource);
        };
        if locator.root_id() != self.root_id {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        let expected =
            expected_content.map(|content| AdapterByteSha256::from_bytes(*content.as_bytes()));
        index_file(
            &self.root,
            Path::new(locator.relative_path()),
            expected,
            &self.limits,
        )
        .map_err(|error| map_index_error(&error))
    }
}

/// Deep event-first facade over source indexing and exact selector resolution.
pub struct EvidenceCatalog<Source> {
    source: Source,
    entries: HashMap<EvidenceId, CatalogedMcap>,
}

impl<Source: McapIndexSource> EvidenceCatalog<Source> {
    #[must_use]
    pub fn new(source: Source) -> Self {
        Self {
            source,
            entries: HashMap::new(),
        }
    }

    /// Indexes an existing MCAP object atomically in this candidate catalog.
    ///
    /// Exact replay returns the existing identity. A changed object or a
    /// conflicting request for the same evidence ID fails closed.
    ///
    /// # Errors
    ///
    /// Returns a stable source, parse, limit, conflict, or catalog error.
    pub fn index_mcap(
        &mut self,
        request: &IndexMcap,
        capability: &ReadCapability,
    ) -> Result<IndexReceipt, EvidenceCatalogError> {
        let existing = self.entries.get(&request.evidence_id);
        if existing.is_some_and(|catalog| {
            request
                .expected_content
                .is_some_and(|expected| expected != catalog.content())
        }) {
            return Err(EvidenceCatalogError::CatalogConflict);
        }
        let expected = existing
            .map(CatalogedMcap::content)
            .or(request.expected_content);
        let raw = self.source.index(&request.locator, capability, expected)?;
        let candidate = catalog_from_raw(request, raw)?;
        if let Some(existing) = existing {
            if existing == &candidate {
                return Ok(IndexReceipt::from_catalog(existing, true));
            }
            return Err(EvidenceCatalogError::CatalogConflict);
        }
        let receipt = IndexReceipt::from_catalog(&candidate, false);
        self.entries.insert(request.evidence_id, candidate);
        Ok(receipt)
    }

    /// Opens one exact, immutable event reference by its signed ordinal.
    ///
    /// The caller cannot supply a reconstructed selector: this method loads it
    /// directly from the event object, verifies the current evidence digest,
    /// and resolves every supplied selector axis conjunctively.
    ///
    /// # Errors
    ///
    /// Fails closed for a missing/invalid reference, absent catalog, changed
    /// bytes, ambiguous selector, or source failure.
    pub fn open_event_reference(
        &mut self,
        event: &EventEnvelope,
        reference_ordinal: usize,
        capability: &ReadCapability,
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        let reference = event
            .evidence_refs
            .get(reference_ordinal)
            .ok_or(EvidenceCatalogError::InvalidReference)?;
        let evidence_id = evidence_id(reference)?;
        let catalog = self
            .entries
            .get(&evidence_id)
            .ok_or(EvidenceCatalogError::NotFound)?;
        let selection = event_selection(reference)?;
        let bound = catalog.reference(selection).map_err(map_catalog_error)?;
        let raw = self
            .source
            .index(catalog.locator(), capability, Some(catalog.content()))?;
        let observed = ContentSha256::from_bytes(*raw.byte_integrity_sha256.as_bytes());
        catalog.resolve(&bound, observed).map_err(map_catalog_error)
    }
}

/// Immutable index receipt safe to return after publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndexReceipt {
    evidence_id: EvidenceId,
    content: ContentSha256,
    file_bytes: u64,
    channel_count: usize,
    message_count: usize,
    replayed: bool,
}

impl IndexReceipt {
    fn from_catalog(catalog: &CatalogedMcap, replayed: bool) -> Self {
        Self {
            evidence_id: catalog.evidence_id(),
            content: catalog.content(),
            file_bytes: catalog.file_bytes(),
            channel_count: catalog.channel_count(),
            message_count: catalog.message_count(),
            replayed,
        }
    }

    #[must_use]
    pub const fn evidence_id(self) -> EvidenceId {
        self.evidence_id
    }

    #[must_use]
    pub const fn content(self) -> ContentSha256 {
        self.content
    }

    #[must_use]
    pub const fn file_bytes(self) -> u64 {
        self.file_bytes
    }

    #[must_use]
    pub const fn channel_count(self) -> usize {
        self.channel_count
    }

    #[must_use]
    pub const fn message_count(self) -> usize {
        self.message_count
    }

    #[must_use]
    pub const fn replayed(self) -> bool {
        self.replayed
    }
}

/// Stable value-free failure at the evidence facade.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceCatalogError {
    InvalidCapability,
    InvalidSource,
    InvalidReference,
    NotFound,
    SelectionEmpty,
    SelectionAmbiguous,
    ContentChanged,
    Corrupt,
    LimitExceeded,
    StorageUnavailable,
    UnsupportedSource,
    CatalogConflict,
}

impl Display for EvidenceCatalogError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidCapability => "evidence read capability is invalid",
            Self::InvalidSource => "evidence source is invalid",
            Self::InvalidReference => "event evidence reference is invalid",
            Self::NotFound => "evidence is unavailable",
            Self::SelectionEmpty => "evidence selection has no matching message",
            Self::SelectionAmbiguous => "evidence selection is ambiguous",
            Self::ContentChanged => "cataloged evidence content changed",
            Self::Corrupt => "evidence content is corrupt",
            Self::LimitExceeded => "evidence resource limit exceeded",
            Self::StorageUnavailable => "evidence storage is unavailable",
            Self::UnsupportedSource => "evidence source is unsupported",
            Self::CatalogConflict => "evidence identity conflicts with the catalog",
        })
    }
}

impl Error for EvidenceCatalogError {}

fn catalog_from_raw(
    request: &IndexMcap,
    raw: RawMcapIndex,
) -> Result<CatalogedMcap, EvidenceCatalogError> {
    let channels = raw
        .channels
        .into_iter()
        .map(|channel| {
            McapChannel::new(
                ChannelId::new(channel.id),
                &channel.topic,
                &channel.message_encoding,
                channel.metadata,
            )
            .map_err(map_catalog_error)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let messages = raw
        .messages
        .into_iter()
        .map(|message| {
            McapMessage::new(
                message.channel_id,
                message.message_ordinal,
                message.channel_message_ordinal,
                message.log_time_ns,
                message.publish_time_ns,
            )
        })
        .collect();
    let content = ContentSha256::from_bytes(*raw.byte_integrity_sha256.as_bytes());
    if request
        .expected_content
        .is_some_and(|expected| expected != content)
    {
        return Err(EvidenceCatalogError::ContentChanged);
    }
    CatalogedMcap::new(
        request.evidence_id,
        request.locator.clone(),
        content,
        raw.file_bytes,
        request.privacy,
        channels,
        messages,
    )
    .map_err(map_catalog_error)
}

fn evidence_id(reference: &EvidenceReference) -> Result<EvidenceId, EvidenceCatalogError> {
    let bytes: [u8; 16] = reference
        .evidence_id
        .as_slice()
        .try_into()
        .map_err(|_| EvidenceCatalogError::InvalidReference)?;
    Ok(EvidenceId::new(bytes))
}

fn event_selection(reference: &EvidenceReference) -> Result<McapSelection, EvidenceCatalogError> {
    if reference.channel_or_topic.is_empty()
        || reference.region_2d.is_some()
        || reference.region_3d.is_some()
        || !reference.coordinate_frame.is_empty()
        || !reference.transcript_span.is_empty()
        || reference.metadata.is_some()
    {
        return Err(EvidenceCatalogError::InvalidReference);
    }
    let mut selection = match (&reference.start_time, &reference.end_time) {
        (None, None) => McapSelection::all_time(&reference.channel_or_topic),
        (Some(start), None) => McapSelection::at(&reference.channel_or_topic, timestamp_ns(start)?),
        (Some(start), Some(end)) => McapSelection::half_open(
            &reference.channel_or_topic,
            timestamp_ns(start)?,
            timestamp_ns(end)?,
        ),
        (None, Some(_)) => return Err(EvidenceCatalogError::InvalidReference),
    }
    .map_err(map_catalog_error)?;

    selection = match (reference.frame_start, reference.frame_end) {
        (None, None) => selection,
        (Some(start), None) => selection
            .with_channel_message_range(
                start,
                start
                    .checked_add(1)
                    .ok_or(EvidenceCatalogError::InvalidReference)?,
            )
            .map_err(map_catalog_error)?,
        (Some(start), Some(end)) => selection
            .with_channel_message_range(start, end)
            .map_err(map_catalog_error)?,
        (None, Some(_)) => return Err(EvidenceCatalogError::InvalidReference),
    };
    Ok(selection)
}

fn timestamp_ns(timestamp: &prost_types::Timestamp) -> Result<u64, EvidenceCatalogError> {
    if timestamp.seconds < 0 || !(0..1_000_000_000).contains(&timestamp.nanos) {
        return Err(EvidenceCatalogError::InvalidReference);
    }
    u64::try_from(timestamp.seconds)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1_000_000_000))
        .and_then(|whole| {
            u64::try_from(timestamp.nanos)
                .ok()
                .and_then(|nanos| whole.checked_add(nanos))
        })
        .ok_or(EvidenceCatalogError::InvalidReference)
}

fn map_catalog_error(error: CatalogError) -> EvidenceCatalogError {
    match error {
        CatalogError::InvalidChannel | CatalogError::InvalidCatalog => {
            EvidenceCatalogError::Corrupt
        }
        CatalogError::InvalidSelection | CatalogError::ReferenceMismatch => {
            EvidenceCatalogError::InvalidReference
        }
        CatalogError::SelectionEmpty => EvidenceCatalogError::SelectionEmpty,
        CatalogError::SelectionAmbiguous => EvidenceCatalogError::SelectionAmbiguous,
        CatalogError::ContentChanged => EvidenceCatalogError::ContentChanged,
    }
}

fn map_index_error(error: &IndexError) -> EvidenceCatalogError {
    match error {
        IndexError::Path(PathErrorKind::Missing | PathErrorKind::Unavailable) => {
            EvidenceCatalogError::NotFound
        }
        IndexError::HashMismatch => EvidenceCatalogError::ContentChanged,
        IndexError::LimitExceeded(
            LimitKind::FileBytes
            | LimitKind::RecordBytes
            | LimitKind::Chunks
            | LimitKind::DecodedChunkBytes
            | LimitKind::TotalDecodedChunkBytes
            | LimitKind::SchemaRecords
            | LimitKind::SchemaBytes
            | LimitKind::ChannelRecords
            | LimitKind::MessageRecords
            | LimitKind::MessageBytes
            | LimitKind::MetadataRecords
            | LimitKind::MetadataBytes
            | LimitKind::StringBytes
            | LimitKind::AttachmentRecords,
        ) => EvidenceCatalogError::LimitExceeded,
        IndexError::ReadFailed | IndexError::SourceChanged => {
            EvidenceCatalogError::StorageUnavailable
        }
        IndexError::Path(_) | IndexError::Corrupt(_) | IndexError::DuplicateDefinition(_) => {
            EvidenceCatalogError::Corrupt
        }
        IndexError::UnsupportedCompression | IndexError::UnsupportedPlatform => {
            EvidenceCatalogError::UnsupportedSource
        }
    }
}
