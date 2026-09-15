//! Bounded access to original indexed payloads; no derived container or permission.

use std::fmt;

use crate::{
    adapter_byte_sha256, index_bytes, AdapterByteSha256, IndexError, IndexLimits, RawMcapIndex,
    RawMessageFact,
};

/// Source/coordinate failures carry no raw source values. The callback owns E;
/// Display deliberately omits its contents, while explicit matching retains it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MessageVisitError<E> {
    SourceRejected(IndexError),
    StreamMismatch,
    VisitorRejected(E),
}

impl<E> fmt::Display for MessageVisitError<E> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceRejected(error) => write!(output, "MCAP visit source rejected: {error}"),
            Self::StreamMismatch => {
                output.write_str("MCAP visit stream does not match the checked index")
            }
            Self::VisitorRejected(_) => {
                output.write_str("MCAP message visitor rejected the payload")
            }
        }
    }
}
impl<E: fmt::Debug> std::error::Error for MessageVisitError<E> {}

/// Visit every original message in physical order after complete bounded indexing.
/// All schema/channel definitions, including empty channels, remain in the result.
/// Each borrowed payload must match the checked message's exact hash and clocks.
///
/// The callback must keep partial aggregation private until this function returns
/// success; a later callback or stream check can still fail. Callback allocation,
/// execution time and effects are the caller's responsibility. No source path,
/// Event, selector, authorization or empirical qualification is inferred.
///
/// # Errors
/// Rejects the complete source before callbacks on any indexing failure, then
/// rejects any coordinate/payload mismatch or caller-reported message failure.
pub fn visit_indexed_messages<E>(
    source: &[u8],
    expected: AdapterByteSha256,
    limits: &IndexLimits,
    mut visit: impl FnMut(&RawMessageFact, &[u8]) -> Result<(), E>,
) -> Result<RawMcapIndex, MessageVisitError<E>> {
    let index =
        index_bytes(source, Some(expected), limits).map_err(MessageVisitError::SourceRejected)?;
    let stream = mcap::MessageStream::new(source).map_err(|_| MessageVisitError::StreamMismatch)?;
    let mut count = 0;
    for message in stream {
        let message = message.map_err(|_| MessageVisitError::StreamMismatch)?;
        let fact = index
            .messages
            .get(count)
            .ok_or(MessageVisitError::StreamMismatch)?;
        if fact.channel_id != message.channel.id
            || fact.sequence != message.sequence
            || fact.log_time_ns != message.log_time
            || fact.publish_time_ns != message.publish_time
            || fact.data_bytes != message.data.len() as u64
            || fact.data_byte_sha256 != adapter_byte_sha256(&message.data)
        {
            return Err(MessageVisitError::StreamMismatch);
        }
        visit(fact, &message.data).map_err(MessageVisitError::VisitorRejected)?;
        count += 1;
    }
    if count != index.messages.len() {
        return Err(MessageVisitError::StreamMismatch);
    }
    Ok(index)
}
