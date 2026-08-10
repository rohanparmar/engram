use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use crate::bounded::{
    EvidenceField, SensitiveString, MAX_CHANNEL_TOPIC_BYTES, MAX_MESSAGE_ENCODING_BYTES,
};
use crate::{ChannelId, ContentSha256, PrivacyClass, StableLocator, ValidationError};

const MAX_CHANNELS: usize = 65_536;
const MAX_MESSAGES: usize = 1_000_000;
const MAX_METADATA_ENTRIES: usize = 128;
const MAX_METADATA_COMPONENT_BYTES: usize = 1_024;
const MAX_METADATA_BYTES: usize = 64 * 1_024;

/// Explicit, provisional MCAP selector profile used by this functionality-first candidate.
pub const MCAP_SELECTOR_PROFILE: &str = "mcap-log-time-channel-order-half-open-v0";

/// Opaque evidence object identity supplied by the signed event contract.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct EvidenceId([u8; 16]);

impl EvidenceId {
    #[must_use]
    pub const fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

impl Debug for EvidenceId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("EvidenceId([REDACTED])")
    }
}

/// One bounded MCAP channel and the sensor metadata required by the viewer.
#[derive(Clone, Eq, PartialEq)]
pub struct McapChannel {
    id: ChannelId,
    topic: SensitiveString,
    message_encoding: SensitiveString,
    sensor_metadata: BTreeMap<String, String>,
}

impl McapChannel {
    /// Builds one channel without interpreting the metadata values.
    ///
    /// # Errors
    ///
    /// Returns a stable validation error for empty, control-bearing, or
    /// over-budget channel facts.
    pub fn new(
        id: ChannelId,
        topic: &str,
        message_encoding: &str,
        sensor_metadata: BTreeMap<String, String>,
    ) -> Result<Self, CatalogError> {
        let topic =
            SensitiveString::bounded(topic, EvidenceField::ChannelTopic, MAX_CHANNEL_TOPIC_BYTES)
                .map_err(|_| CatalogError::InvalidChannel)?;
        let message_encoding = SensitiveString::bounded(
            message_encoding,
            EvidenceField::MessageEncoding,
            MAX_MESSAGE_ENCODING_BYTES,
        )
        .map_err(|_| CatalogError::InvalidChannel)?;
        validate_metadata(&sensor_metadata)?;
        Ok(Self {
            id,
            topic,
            message_encoding,
            sensor_metadata,
        })
    }

    #[must_use]
    pub const fn id(&self) -> ChannelId {
        self.id
    }

    #[must_use]
    pub fn topic(&self) -> &str {
        self.topic.as_str()
    }

    #[must_use]
    pub fn message_encoding(&self) -> &str {
        self.message_encoding.as_str()
    }

    #[must_use]
    pub const fn sensor_metadata(&self) -> &BTreeMap<String, String> {
        &self.sensor_metadata
    }
}

impl Debug for McapChannel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("McapChannel")
            .field("id", &self.id)
            .field("topic", &"[REDACTED]")
            .field("message_encoding", &"[REDACTED]")
            .field("metadata_entries", &self.sensor_metadata.len())
            .finish()
    }
}

/// Exact raw message coordinates retained by the catalog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct McapMessage {
    channel_id: ChannelId,
    message_order: u64,
    channel_message_order: u64,
    log_time_ns: u64,
    publish_time_ns: u64,
}

impl McapMessage {
    #[must_use]
    pub const fn new(
        channel_id: u16,
        message_order: u64,
        channel_message_order: u64,
        log_time_ns: u64,
        publish_time_ns: u64,
    ) -> Self {
        Self {
            channel_id: ChannelId::new(channel_id),
            message_order,
            channel_message_order,
            log_time_ns,
            publish_time_ns,
        }
    }

    #[must_use]
    pub const fn channel_id(self) -> ChannelId {
        self.channel_id
    }

    #[must_use]
    pub const fn message_order(self) -> u64 {
        self.message_order
    }

    #[must_use]
    pub const fn channel_message_order(self) -> u64 {
        self.channel_message_order
    }

    #[must_use]
    pub const fn log_time_ns(self) -> u64 {
        self.log_time_ns
    }

    #[must_use]
    pub const fn publish_time_ns(self) -> u64 {
        self.publish_time_ns
    }
}

/// Exact topic/time/frame selector. Every supplied axis is conjunctive.
#[derive(Clone, Eq, PartialEq)]
pub struct McapSelection {
    topic: SensitiveString,
    time: TimeSelection,
    channel_message_range: Option<HalfOpenRange>,
}

impl McapSelection {
    /// Selects every MCAP `log_time` on one exact topic.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogError::InvalidSelection`] for an invalid topic.
    pub fn all_time(topic: &str) -> Result<Self, CatalogError> {
        Ok(Self {
            topic: selection_topic(topic)?,
            time: TimeSelection::All,
            channel_message_range: None,
        })
    }

    /// Selects every message on `topic` whose MCAP `log_time` exactly equals `time_ns`.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogError::InvalidSelection`] for an invalid topic.
    pub fn at(topic: &str, time_ns: u64) -> Result<Self, CatalogError> {
        Ok(Self {
            topic: selection_topic(topic)?,
            time: TimeSelection::Point(time_ns),
            channel_message_range: None,
        })
    }

    /// Selects MCAP `log_time` values in `[start_ns, end_exclusive_ns)`.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogError::InvalidSelection`] for an empty/reversed range
    /// or an invalid topic.
    pub fn half_open(
        topic: &str,
        start_ns: u64,
        end_exclusive_ns: u64,
    ) -> Result<Self, CatalogError> {
        Ok(Self {
            topic: selection_topic(topic)?,
            time: TimeSelection::HalfOpen(HalfOpenRange::new(start_ns, end_exclusive_ns)?),
            channel_message_range: None,
        })
    }

    /// Adds a zero-based, per-channel, half-open message-ordinal range.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogError::InvalidSelection`] for an empty/reversed range.
    pub fn with_channel_message_range(
        mut self,
        start: u64,
        end_exclusive: u64,
    ) -> Result<Self, CatalogError> {
        self.channel_message_range = Some(HalfOpenRange::new(start, end_exclusive)?);
        Ok(self)
    }

    #[must_use]
    pub const fn profile(&self) -> &'static str {
        MCAP_SELECTOR_PROFILE
    }

    #[must_use]
    pub fn topic(&self) -> &str {
        self.topic.as_str()
    }

    fn matches(&self, message: McapMessage) -> bool {
        self.time.contains(message.log_time_ns)
            && self
                .channel_message_range
                .is_none_or(|range| range.contains(message.channel_message_order))
    }
}

impl Debug for McapSelection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("McapSelection")
            .field("profile", &MCAP_SELECTOR_PROFILE)
            .field("topic", &"[REDACTED]")
            .field("time", &self.time)
            .field("channel_message_range", &self.channel_message_range)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TimeSelection {
    All,
    Point(u64),
    HalfOpen(HalfOpenRange),
}

impl TimeSelection {
    const fn contains(self, value: u64) -> bool {
        match self {
            Self::All => true,
            Self::Point(point) => value == point,
            Self::HalfOpen(range) => range.contains(value),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HalfOpenRange {
    start: u64,
    end_exclusive: u64,
}

impl HalfOpenRange {
    fn new(start: u64, end_exclusive: u64) -> Result<Self, CatalogError> {
        if start >= end_exclusive {
            return Err(CatalogError::InvalidSelection);
        }
        Ok(Self {
            start,
            end_exclusive,
        })
    }

    const fn contains(self, value: u64) -> bool {
        value >= self.start && value < self.end_exclusive
    }
}

/// Immutable event reference bound to one catalog identity and selector profile.
#[derive(Clone, Eq, PartialEq)]
pub struct CatalogReference {
    evidence_id: EvidenceId,
    content: ContentSha256,
    selection: McapSelection,
}

impl Debug for CatalogReference {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CatalogReference")
            .field("evidence_id", &self.evidence_id)
            .field("content", &self.content)
            .field("selection", &self.selection)
            .finish()
    }
}

/// One fully verified MCAP catalog; it stores index facts, never message payload bytes.
#[derive(Clone, Eq, PartialEq)]
pub struct CatalogedMcap {
    evidence_id: EvidenceId,
    locator: StableLocator,
    content: ContentSha256,
    file_bytes: u64,
    privacy: PrivacyClass,
    channels: BTreeMap<ChannelId, McapChannel>,
    messages: Vec<McapMessage>,
}

impl CatalogedMcap {
    #[must_use]
    pub const fn evidence_id(&self) -> EvidenceId {
        self.evidence_id
    }

    #[must_use]
    pub const fn locator(&self) -> &StableLocator {
        &self.locator
    }

    #[must_use]
    pub const fn content(&self) -> ContentSha256 {
        self.content
    }

    #[must_use]
    pub const fn file_bytes(&self) -> u64 {
        self.file_bytes
    }

    #[must_use]
    pub const fn privacy(&self) -> PrivacyClass {
        self.privacy
    }

    #[must_use]
    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    #[must_use]
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    /// Constructs an atomic in-memory catalog from already verified MCAP facts.
    ///
    /// # Errors
    ///
    /// Rejects empty objects, resource excess, duplicate channel/message
    /// coordinates, unsorted physical order, or messages referencing an
    /// unknown channel.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        evidence_id: EvidenceId,
        locator: StableLocator,
        content: ContentSha256,
        file_bytes: u64,
        privacy: PrivacyClass,
        channels: Vec<McapChannel>,
        messages: Vec<McapMessage>,
    ) -> Result<Self, CatalogError> {
        if file_bytes == 0
            || channels.is_empty()
            || channels.len() > MAX_CHANNELS
            || messages.len() > MAX_MESSAGES
        {
            return Err(CatalogError::InvalidCatalog);
        }
        let mut by_id = BTreeMap::new();
        for channel in channels {
            if by_id.insert(channel.id, channel).is_some() {
                return Err(CatalogError::InvalidCatalog);
            }
        }
        let mut message_orders = BTreeSet::new();
        let mut channel_orders = BTreeSet::new();
        let mut previous = None;
        for message in &messages {
            if !by_id.contains_key(&message.channel_id)
                || previous.is_some_and(|order| order >= message.message_order)
                || !message_orders.insert(message.message_order)
                || !channel_orders.insert((message.channel_id, message.channel_message_order))
            {
                return Err(CatalogError::InvalidCatalog);
            }
            previous = Some(message.message_order);
        }
        Ok(Self {
            evidence_id,
            locator,
            content,
            file_bytes,
            privacy,
            channels: by_id,
            messages,
        })
    }

    /// Binds a selector to this exact catalog identity.
    ///
    /// # Errors
    ///
    /// Fails when the selector is empty or one topic resolves across multiple
    /// raw channel identities.
    pub fn reference(&self, selection: McapSelection) -> Result<CatalogReference, CatalogError> {
        self.selected(&selection)?;
        Ok(CatalogReference {
            evidence_id: self.evidence_id,
            content: self.content,
            selection,
        })
    }

    /// Re-verifies content identity and resolves an exact event reference.
    ///
    /// # Errors
    ///
    /// Fails closed for a foreign reference, changed bytes, an empty selector,
    /// or an ambiguous topic mapping.
    pub fn resolve(
        &self,
        reference: &CatalogReference,
        observed_content: ContentSha256,
    ) -> Result<ResolvedEvidence, CatalogError> {
        if reference.evidence_id != self.evidence_id || reference.content != self.content {
            return Err(CatalogError::ReferenceMismatch);
        }
        if observed_content != self.content {
            return Err(CatalogError::ContentChanged);
        }
        let (channel, messages) = self.selected(&reference.selection)?;
        Ok(ResolvedEvidence {
            evidence_id: self.evidence_id,
            locator: self.locator.clone(),
            content: self.content,
            file_bytes: self.file_bytes,
            privacy: self.privacy,
            topic: channel.topic.as_str().to_owned(),
            sensor_metadata: channel.sensor_metadata.clone(),
            messages,
        })
    }

    fn selected(
        &self,
        selection: &McapSelection,
    ) -> Result<(&McapChannel, Vec<McapMessage>), CatalogError> {
        let channels = self
            .channels
            .values()
            .filter(|channel| channel.topic.as_str() == selection.topic.as_str())
            .collect::<Vec<_>>();
        let [channel] = channels.as_slice() else {
            return Err(if channels.is_empty() {
                CatalogError::SelectionEmpty
            } else {
                CatalogError::SelectionAmbiguous
            });
        };
        let messages = self
            .messages
            .iter()
            .copied()
            .filter(|message| message.channel_id == channel.id && selection.matches(*message))
            .collect::<Vec<_>>();
        if messages.is_empty() {
            Err(CatalogError::SelectionEmpty)
        } else {
            Ok((channel, messages))
        }
    }
}

impl Debug for CatalogedMcap {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CatalogedMcap")
            .field("evidence_id", &self.evidence_id)
            .field("locator", &self.locator)
            .field("content", &self.content)
            .field("file_bytes", &self.file_bytes)
            .field("privacy", &self.privacy)
            .field("channel_count", &self.channels.len())
            .field("message_count", &self.messages.len())
            .finish()
    }
}

/// Verified viewer input. The raw MCAP payload remains outside this value.
#[derive(Clone, Eq, PartialEq)]
pub struct ResolvedEvidence {
    evidence_id: EvidenceId,
    locator: StableLocator,
    content: ContentSha256,
    file_bytes: u64,
    privacy: PrivacyClass,
    topic: String,
    sensor_metadata: BTreeMap<String, String>,
    messages: Vec<McapMessage>,
}

impl ResolvedEvidence {
    #[must_use]
    pub const fn evidence_id(&self) -> EvidenceId {
        self.evidence_id
    }

    #[must_use]
    pub const fn locator(&self) -> &StableLocator {
        &self.locator
    }

    #[must_use]
    pub const fn content(&self) -> ContentSha256 {
        self.content
    }

    #[must_use]
    pub const fn file_bytes(&self) -> u64 {
        self.file_bytes
    }

    #[must_use]
    pub const fn privacy(&self) -> PrivacyClass {
        self.privacy
    }

    #[must_use]
    pub fn topic(&self) -> &str {
        &self.topic
    }

    #[must_use]
    pub const fn sensor_metadata(&self) -> &BTreeMap<String, String> {
        &self.sensor_metadata
    }

    #[must_use]
    pub fn messages(&self) -> &[McapMessage] {
        &self.messages
    }
}

impl Debug for ResolvedEvidence {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResolvedEvidence")
            .field("evidence_id", &self.evidence_id)
            .field("locator", &self.locator)
            .field("content", &self.content)
            .field("file_bytes", &self.file_bytes)
            .field("privacy", &self.privacy)
            .field("topic", &"[REDACTED]")
            .field("metadata_entries", &self.sensor_metadata.len())
            .field("message_count", &self.messages.len())
            .finish()
    }
}

/// Stable, value-free evidence catalog failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogError {
    InvalidChannel,
    InvalidCatalog,
    InvalidSelection,
    SelectionEmpty,
    SelectionAmbiguous,
    ContentChanged,
    ReferenceMismatch,
}

impl Display for CatalogError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidChannel => "MCAP channel facts are invalid",
            Self::InvalidCatalog => "MCAP catalog facts are invalid",
            Self::InvalidSelection => "MCAP evidence selection is invalid",
            Self::SelectionEmpty => "MCAP evidence selection has no matching message",
            Self::SelectionAmbiguous => "MCAP evidence topic maps to multiple channels",
            Self::ContentChanged => "cataloged evidence content changed",
            Self::ReferenceMismatch => "event evidence reference does not match the catalog",
        })
    }
}

impl Error for CatalogError {}

impl From<ValidationError> for CatalogError {
    fn from(_: ValidationError) -> Self {
        Self::InvalidSelection
    }
}

fn selection_topic(topic: &str) -> Result<SensitiveString, CatalogError> {
    SensitiveString::bounded(topic, EvidenceField::ChannelTopic, MAX_CHANNEL_TOPIC_BYTES)
        .map_err(Into::into)
}

fn validate_metadata(metadata: &BTreeMap<String, String>) -> Result<(), CatalogError> {
    if metadata.len() > MAX_METADATA_ENTRIES {
        return Err(CatalogError::InvalidChannel);
    }
    let mut bytes = 0_usize;
    for (key, value) in metadata {
        if key.is_empty()
            || key.len() > MAX_METADATA_COMPONENT_BYTES
            || value.len() > MAX_METADATA_COMPONENT_BYTES
            || key.chars().any(char::is_control)
            || value.chars().any(char::is_control)
        {
            return Err(CatalogError::InvalidChannel);
        }
        bytes = bytes
            .checked_add(key.len())
            .and_then(|total| total.checked_add(value.len()))
            .ok_or(CatalogError::InvalidChannel)?;
        if bytes > MAX_METADATA_BYTES {
            return Err(CatalogError::InvalidChannel);
        }
    }
    Ok(())
}
