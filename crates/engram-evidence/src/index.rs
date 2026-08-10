use std::fmt::{self, Debug, Formatter};

use crate::bounded::{
    EvidenceField, SensitiveString, ValidationError, MAX_CHANNEL_TOPIC_BYTES,
    MAX_MESSAGE_ENCODING_BYTES,
};
use crate::RawNanoseconds;

/// Raw MCAP-compatible channel identifier, without parser semantics.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ChannelId(u16);

impl ChannelId {
    #[must_use]
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Raw MCAP-compatible schema identifier, including zero.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SchemaId(u16);

impl SchemaId {
    #[must_use]
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Opaque source-order fact. It is not automatically a replay selector.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OpaqueMessageOrder(u64);

impl OpaqueMessageOrder {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Derived order within exactly one raw channel, without cross-channel meaning.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PerChannelMessageOrder(u64);

impl PerChannelMessageOrder {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Opaque byte offset of a raw message record.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct MessageRecordOffset(u64);

impl MessageRecordOffset {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Raw optional frame fact. `FrameIndex::new(0)` is present, not absent.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FrameIndex(u64);

impl FrameIndex {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Bounded facts from one channel declaration.
#[derive(Clone, Eq, PartialEq)]
pub struct RawChannelIndexFact {
    channel_id: ChannelId,
    schema_id: SchemaId,
    topic: SensitiveString,
    message_encoding: SensitiveString,
}

impl RawChannelIndexFact {
    /// Construct raw channel facts without interpreting topic semantics.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError`] for empty, control-bearing, or over-budget
    /// topic and encoding values.
    pub fn new(
        channel_id: ChannelId,
        schema_id: SchemaId,
        topic: &str,
        message_encoding: &str,
    ) -> Result<Self, ValidationError> {
        Ok(Self {
            channel_id,
            schema_id,
            topic: SensitiveString::bounded(
                topic,
                EvidenceField::ChannelTopic,
                MAX_CHANNEL_TOPIC_BYTES,
            )?,
            message_encoding: SensitiveString::bounded(
                message_encoding,
                EvidenceField::MessageEncoding,
                MAX_MESSAGE_ENCODING_BYTES,
            )?,
        })
    }

    #[must_use]
    pub const fn channel_id(&self) -> ChannelId {
        self.channel_id
    }

    #[must_use]
    pub const fn schema_id(&self) -> SchemaId {
        self.schema_id
    }

    #[must_use]
    pub fn topic(&self) -> &str {
        self.topic.as_str()
    }

    #[must_use]
    pub fn message_encoding(&self) -> &str {
        self.message_encoding.as_str()
    }
}

impl Debug for RawChannelIndexFact {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RawChannelIndexFact")
            .field("channel_id", &self.channel_id)
            .field("schema_id", &self.schema_id)
            .field("topic", &self.topic)
            .field("message_encoding", &self.message_encoding)
            .finish()
    }
}

/// Bounded raw index facts available for one message.
///
/// Log time, publish time, opaque order, and per-channel order are all exposed
/// independently. A record offset and frame index remain explicitly optional;
/// their absence is not replaced by a fabricated zero. This type deliberately
/// provides no method that selects one fact as replay authority.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct RawMessageIndexFact {
    channel_id: ChannelId,
    log_time: RawNanoseconds,
    publish_time: RawNanoseconds,
    opaque_order: OpaqueMessageOrder,
    per_channel_order: PerChannelMessageOrder,
    record_offset: Option<MessageRecordOffset>,
    frame_index: Option<FrameIndex>,
}

impl Debug for RawMessageIndexFact {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RawMessageIndexFact")
            .field("channel_id", &self.channel_id)
            .field("log_time", &"[RAW]")
            .field("publish_time", &"[RAW]")
            .field("opaque_order", &"[RAW]")
            .field("per_channel_order", &"[RAW]")
            .field("record_offset_present", &self.record_offset.is_some())
            .field("frame_index_present", &self.frame_index.is_some())
            .finish()
    }
}

impl RawMessageIndexFact {
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub const fn new(
        channel_id: ChannelId,
        log_time: RawNanoseconds,
        publish_time: RawNanoseconds,
        opaque_order: OpaqueMessageOrder,
        per_channel_order: PerChannelMessageOrder,
        record_offset: Option<MessageRecordOffset>,
        frame_index: Option<FrameIndex>,
    ) -> Self {
        Self {
            channel_id,
            log_time,
            publish_time,
            opaque_order,
            per_channel_order,
            record_offset,
            frame_index,
        }
    }

    #[must_use]
    pub const fn channel_id(self) -> ChannelId {
        self.channel_id
    }

    #[must_use]
    pub const fn log_time(self) -> RawNanoseconds {
        self.log_time
    }

    #[must_use]
    pub const fn publish_time(self) -> RawNanoseconds {
        self.publish_time
    }

    #[must_use]
    pub const fn opaque_order(self) -> OpaqueMessageOrder {
        self.opaque_order
    }

    #[must_use]
    pub const fn per_channel_order(self) -> PerChannelMessageOrder {
        self.per_channel_order
    }

    #[must_use]
    pub const fn record_offset(self) -> Option<MessageRecordOffset> {
        self.record_offset
    }

    #[must_use]
    pub const fn frame_index(self) -> Option<FrameIndex> {
        self.frame_index
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_SAFE_DIAGNOSTIC_BYTES;

    #[test]
    fn frame_zero_and_distinct_raw_axes_are_preserved() {
        let fact = RawMessageIndexFact::new(
            ChannelId::new(0),
            RawNanoseconds::new(-5),
            RawNanoseconds::new(0),
            OpaqueMessageOrder::new(u64::MAX),
            PerChannelMessageOrder::new(0),
            None,
            Some(FrameIndex::new(0)),
        );
        assert_eq!(fact.log_time().get(), -5);
        assert_eq!(fact.publish_time().get(), 0);
        assert_eq!(fact.opaque_order().get(), u64::MAX);
        assert_eq!(fact.per_channel_order().get(), 0);
        assert_eq!(fact.record_offset(), None);
        assert_eq!(fact.frame_index(), Some(FrameIndex::new(0)));
        assert_ne!(fact.frame_index(), None);
        assert!(format!("{fact:?}").len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
    }

    #[test]
    fn channel_diagnostics_redact_topic_and_encoding() {
        let topic = "/private/camera/password=secret";
        let encoding = "credential-bearing-encoding";
        let fact =
            RawChannelIndexFact::new(ChannelId::new(1), SchemaId::new(2), topic, encoding).unwrap();
        let debug = format!("{fact:?}");
        assert!(!debug.contains(topic));
        assert!(!debug.contains(encoding));
        assert!(debug.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
        assert_eq!(fact.topic(), topic);
        assert_eq!(fact.message_encoding(), encoding);
    }

    #[test]
    fn channel_string_budgets_are_exact() {
        let topic = "t".repeat(MAX_CHANNEL_TOPIC_BYTES);
        let encoding = "e".repeat(MAX_MESSAGE_ENCODING_BYTES);
        assert!(RawChannelIndexFact::new(
            ChannelId::new(u16::MAX),
            SchemaId::new(0),
            &topic,
            &encoding,
        )
        .is_ok());

        let long_topic = format!("{topic}t");
        assert!(matches!(
            RawChannelIndexFact::new(ChannelId::new(0), SchemaId::new(0), &long_topic, "encoding",),
            Err(ValidationError::TooLong {
                field: EvidenceField::ChannelTopic,
                ..
            })
        ));

        let long_encoding = format!("{encoding}e");
        assert!(matches!(
            RawChannelIndexFact::new(ChannelId::new(0), SchemaId::new(0), "topic", &long_encoding,),
            Err(ValidationError::TooLong {
                field: EvidenceField::MessageEncoding,
                ..
            })
        ));
    }
}
