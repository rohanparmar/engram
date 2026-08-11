//! Bounded input adapters for exact event-wire ingestion.

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

#[path = "commands/correct.rs"]
pub mod correction;

use base64::engine::general_purpose::STANDARD as PADDED_BASE64;
use base64::Engine as _;
use engram_core::proto::AppendEventsRequest;
use engram_hub::grpc::events::{preflight_append_events_message, AppendEventsPreflightError};
use prost::Message as _;
use serde::Deserialize;

const MAX_EVENT_BYTES: usize = 1024 * 1024;
const MAX_EVENTS: usize = 64;
const MAX_BATCH_BYTES: usize = 4 * 1024 * 1024;
const MAX_PROTOBUF_BATCH_BYTES: usize = 5 * 1024 * 1024;
const MAX_JSON_LINES_BYTES: usize = 6 * 1024 * 1024;
const MAX_MCAP_BYTES: usize = 8 * 1024 * 1024;
const MAX_MCAP_DECODED_BYTES: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonLine {
    #[serde(rename = "eventWire")]
    event_wire: String,
}

/// On-disk input representation selected by the CLI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputKind {
    /// One exact serialized `EventEnvelope`.
    Event,
    /// One serialized `AppendEventsRequest`.
    ProtobufBatch,
    /// Strict newline-delimited JSON event wires.
    JsonLines,
    /// MCAP messages carrying exact event wires.
    Mcap,
}

/// Exact ordered event wires and optional decoded batch metadata.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedInput {
    /// Present only for [`InputKind::ProtobufBatch`].
    pub request: Option<AppendEventsRequest>,
    /// Exact event wires in input order.
    pub event_wires: Vec<Vec<u8>>,
}

/// Stable, value-free failures at the input boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputError {
    /// The input could not be opened or read.
    ReadFailed,
    /// The input file exceeds its format's byte limit.
    InputTooLarge,
    /// The input contains no event wire.
    Empty,
    /// A Protobuf batch is malformed.
    MalformedProtobuf,
    /// A Protobuf batch used the deprecated typed-event field.
    DeprecatedTypedEvents,
    /// An input contains more than 64 events.
    TooManyEvents,
    /// One decoded event wire exceeds 1 MiB.
    EventTooLarge,
    /// Decoded event wires exceed 4 MiB in aggregate.
    BatchTooLarge,
    /// A JSON Lines record does not have the exact required shape.
    MalformedJsonLines,
    /// A JSON Lines event wire is not canonical padded Base64.
    InvalidBase64,
    /// The MCAP file is structurally invalid.
    MalformedMcap,
    /// An MCAP message does not use the required topic and schema profile.
    UnsupportedMcapProfile,
}

impl Display for InputError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ReadFailed => "input read failed",
            Self::InputTooLarge => "input exceeds its byte limit",
            Self::Empty => "input contains no event",
            Self::MalformedProtobuf => "Protobuf batch is malformed",
            Self::DeprecatedTypedEvents => "Protobuf batch uses deprecated typed events",
            Self::TooManyEvents => "input exceeds 64 events",
            Self::EventTooLarge => "event wire exceeds 1 MiB",
            Self::BatchTooLarge => "event wires exceed 4 MiB",
            Self::MalformedJsonLines => "JSON Lines input is malformed",
            Self::InvalidBase64 => "event wire is not padded Base64",
            Self::MalformedMcap => "MCAP input is malformed",
            Self::UnsupportedMcapProfile => "MCAP message profile is unsupported",
        })
    }
}

impl Error for InputError {}

/// Reads one bounded input without exposing its path in failures.
///
/// # Errors
///
/// Returns a stable [`InputError`] when file I/O or format validation fails.
pub fn read(kind: InputKind, path: &Path) -> Result<ParsedInput, InputError> {
    match kind {
        InputKind::Event => {
            let wire = read_bounded(path, MAX_EVENT_BYTES)?;
            if wire.is_empty() {
                return Err(InputError::Empty);
            }
            Ok(ParsedInput {
                request: None,
                event_wires: vec![wire],
            })
        }
        InputKind::ProtobufBatch => read_protobuf_batch(path),
        InputKind::JsonLines => read_json_lines(path),
        InputKind::Mcap => read_mcap(path),
    }
}

fn read_protobuf_batch(path: &Path) -> Result<ParsedInput, InputError> {
    let bytes = read_bounded(path, MAX_PROTOBUF_BATCH_BYTES)?;
    preflight_append_events_message(&bytes).map_err(map_protobuf_preflight)?;
    let request =
        AppendEventsRequest::decode(bytes.as_slice()).map_err(|_| InputError::MalformedProtobuf)?;
    if request.event_wires.is_empty() {
        return Err(InputError::Empty);
    }
    let event_wires = request.event_wires.clone();
    Ok(ParsedInput {
        request: Some(request),
        event_wires,
    })
}

fn read_json_lines(path: &Path) -> Result<ParsedInput, InputError> {
    let bytes = read_bounded(path, MAX_JSON_LINES_BYTES)?;
    let mut event_wires = Vec::new();
    let mut batch_bytes = 0;

    for line in bytes.split(|byte| *byte == b'\n') {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if event_wires.len() == MAX_EVENTS {
            return Err(InputError::TooManyEvents);
        }
        let record: JsonLine =
            serde_json::from_slice(line).map_err(|_| InputError::MalformedJsonLines)?;
        let wire = decode_event_wire(&record.event_wire)?;
        append_bounded(&mut event_wires, &mut batch_bytes, wire)?;
    }

    finish_wires(event_wires)
}

fn decode_event_wire(encoded: &str) -> Result<Vec<u8>, InputError> {
    if !encoded.len().is_multiple_of(4) {
        return Err(InputError::InvalidBase64);
    }
    let wire = PADDED_BASE64
        .decode(encoded)
        .map_err(|_| InputError::InvalidBase64)?;
    if PADDED_BASE64.encode(&wire) != encoded {
        return Err(InputError::InvalidBase64);
    }
    Ok(wire)
}

fn read_mcap(path: &Path) -> Result<ParsedInput, InputError> {
    let bytes = read_bounded(path, MAX_MCAP_BYTES)?;
    validate_mcap_decode_bound(&bytes)?;

    let messages = mcap::MessageStream::new(&bytes).map_err(|_| InputError::MalformedMcap)?;
    let mut event_wires = Vec::new();
    let mut batch_bytes = 0;
    for message in messages {
        let message = message.map_err(|_| InputError::MalformedMcap)?;
        let schema = message
            .channel
            .schema
            .as_ref()
            .ok_or(InputError::UnsupportedMcapProfile)?;
        if message.channel.topic != "/engram/events"
            || message.channel.message_encoding != "protobuf"
            || schema.name != "engram.v1.EventEnvelope"
            || schema.encoding != "protobuf"
        {
            return Err(InputError::UnsupportedMcapProfile);
        }
        if event_wires.len() == MAX_EVENTS {
            return Err(InputError::TooManyEvents);
        }
        append_bounded(
            &mut event_wires,
            &mut batch_bytes,
            message.data.into_owned(),
        )?;
    }

    finish_wires(event_wires)
}

fn validate_mcap_decode_bound(bytes: &[u8]) -> Result<(), InputError> {
    let records = mcap::read::LinearReader::new(bytes).map_err(|_| InputError::MalformedMcap)?;
    let mut decoded_bytes = 0_u64;
    for record in records {
        let record = record.map_err(|_| InputError::MalformedMcap)?;
        let additional = match record {
            mcap::records::Record::Chunk { .. } => {
                return Err(InputError::UnsupportedMcapProfile);
            }
            mcap::records::Record::Message { data, .. } => {
                u64::try_from(data.len()).map_err(|_| InputError::InputTooLarge)?
            }
            _ => 0,
        };
        decoded_bytes = decoded_bytes
            .checked_add(additional)
            .ok_or(InputError::InputTooLarge)?;
        if decoded_bytes > MAX_MCAP_DECODED_BYTES as u64 {
            return Err(InputError::InputTooLarge);
        }
    }
    Ok(())
}

fn append_bounded(
    event_wires: &mut Vec<Vec<u8>>,
    batch_bytes: &mut usize,
    wire: Vec<u8>,
) -> Result<(), InputError> {
    if wire.is_empty() {
        return Err(InputError::Empty);
    }
    if wire.len() > MAX_EVENT_BYTES {
        return Err(InputError::EventTooLarge);
    }
    *batch_bytes = batch_bytes
        .checked_add(wire.len())
        .ok_or(InputError::BatchTooLarge)?;
    if *batch_bytes > MAX_BATCH_BYTES {
        return Err(InputError::BatchTooLarge);
    }
    event_wires.push(wire);
    Ok(())
}

fn finish_wires(event_wires: Vec<Vec<u8>>) -> Result<ParsedInput, InputError> {
    if event_wires.is_empty() {
        return Err(InputError::Empty);
    }
    Ok(ParsedInput {
        request: None,
        event_wires,
    })
}

const fn map_protobuf_preflight(error: AppendEventsPreflightError) -> InputError {
    match error {
        AppendEventsPreflightError::MessageTooLarge => InputError::InputTooLarge,
        AppendEventsPreflightError::MalformedProtobuf => InputError::MalformedProtobuf,
        AppendEventsPreflightError::DeprecatedTypedEvents => InputError::DeprecatedTypedEvents,
        AppendEventsPreflightError::TooManyEvents => InputError::TooManyEvents,
        AppendEventsPreflightError::EventTooLarge => InputError::EventTooLarge,
        AppendEventsPreflightError::BatchTooLarge => InputError::BatchTooLarge,
    }
}

fn read_bounded(path: &Path, maximum: usize) -> Result<Vec<u8>, InputError> {
    let file = File::open(path).map_err(|_| InputError::ReadFailed)?;
    let limit = u64::try_from(maximum)
        .expect("input limits fit u64")
        .saturating_add(1);
    let mut bytes = Vec::new();
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|_| InputError::ReadFailed)?;
    if bytes.len() > maximum {
        return Err(InputError::InputTooLarge);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::Cursor;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use engram_core::proto::{AppendEventsRequest, Compression};
    use mcap::records::MessageHeader;
    use prost::Message as _;

    use super::{read, InputError, InputKind};

    #[test]
    fn raw_event_preserves_the_exact_wire() {
        let wire = [0x08, 0x96, 0x01, 0x12, 0x00];
        let path = write_input("raw-event", &wire);

        let parsed = read(InputKind::Event, &path).unwrap();

        assert!(parsed.request.is_none());
        assert_eq!(parsed.event_wires, [wire]);
    }

    #[test]
    fn protobuf_batch_is_preflighted_then_decoded_without_losing_fields() {
        let request = AppendEventsRequest {
            robot_boot_id: vec![0x11; 16],
            compression: Compression::None as i32,
            batch_hash: vec![0x22; 32],
            event_wires: vec![vec![0x08, 0x01], vec![0x08, 0x02]],
            ..AppendEventsRequest::default()
        };
        let path = write_input("protobuf-batch", &request.encode_to_vec());

        let parsed = read(InputKind::ProtobufBatch, &path).unwrap();

        assert_eq!(parsed.event_wires, request.event_wires);
        assert_eq!(parsed.request, Some(request));
    }

    #[test]
    fn protobuf_batch_rejects_deprecated_typed_events_before_decode() {
        let path = write_input("deprecated-events", &[0x1a, 0x00]);

        assert_eq!(
            read(InputKind::ProtobufBatch, &path),
            Err(InputError::DeprecatedTypedEvents)
        );
    }

    #[test]
    fn json_lines_preserves_order_and_skips_blank_lines() {
        let input = b"  \n{\"eventWire\":\"CAE=\"}\n\t\n{\"eventWire\":\"CAI=\"}\n";
        let path = write_input("json-lines", input);

        let parsed = read(InputKind::JsonLines, &path).unwrap();

        assert!(parsed.request.is_none());
        assert_eq!(parsed.event_wires, [vec![0x08, 0x01], vec![0x08, 0x02]]);
    }

    #[test]
    fn json_lines_rejects_unknown_duplicate_and_unpadded_fields() {
        for (label, input, expected) in [
            (
                "json-extra",
                b"{\"eventWire\":\"CAE=\",\"extra\":true}".as_slice(),
                InputError::MalformedJsonLines,
            ),
            (
                "json-duplicate",
                b"{\"eventWire\":\"CAE=\",\"eventWire\":\"CAI=\"}".as_slice(),
                InputError::MalformedJsonLines,
            ),
            (
                "json-unpadded",
                b"{\"eventWire\":\"CAE\"}".as_slice(),
                InputError::InvalidBase64,
            ),
        ] {
            let path = write_input(label, input);
            assert_eq!(read(InputKind::JsonLines, &path), Err(expected));
        }
    }

    #[test]
    fn json_lines_enforces_the_event_count_limit() {
        let input = "{\"eventWire\":\"CA==\"}\n".repeat(65);
        let path = write_input("json-count", input.as_bytes());

        assert_eq!(
            read(InputKind::JsonLines, &path),
            Err(InputError::TooManyEvents)
        );
    }

    #[test]
    fn mcap_preserves_exact_message_data_order() {
        let bytes = write_mcap(&[
            McapTestMessage::valid(&[0x08, 0x01]),
            McapTestMessage::valid(&[0x08, 0x02]),
        ]);
        let path = write_input("mcap", &bytes);

        let parsed = read(InputKind::Mcap, &path).unwrap();

        assert!(parsed.request.is_none());
        assert_eq!(parsed.event_wires, [vec![0x08, 0x01], vec![0x08, 0x02]]);
    }

    #[test]
    fn mcap_rejects_absent_and_mixed_message_profiles() {
        let missing_schema = write_mcap(&[McapTestMessage {
            topic: "/engram/events",
            message_encoding: "protobuf",
            schema: None,
            data: &[0x08, 0x01],
        }]);
        let mixed = write_mcap(&[
            McapTestMessage::valid(&[0x08, 0x01]),
            McapTestMessage {
                topic: "/other/events",
                ..McapTestMessage::valid(&[0x08, 0x02])
            },
        ]);

        for (label, bytes) in [("mcap-absent", missing_schema), ("mcap-mixed", mixed)] {
            let path = write_input(label, &bytes);
            assert_eq!(
                read(InputKind::Mcap, &path),
                Err(InputError::UnsupportedMcapProfile)
            );
        }
    }

    #[test]
    fn mcap_rejects_chunks_before_stream_decoding() {
        let bytes = write_mcap_with_chunks(&[McapTestMessage::valid(&[0x08, 0x01])], true);
        let path = write_input("chunked-mcap", &bytes);

        assert_eq!(
            read(InputKind::Mcap, &path),
            Err(InputError::UnsupportedMcapProfile)
        );
    }

    struct McapTestMessage<'a> {
        topic: &'a str,
        message_encoding: &'a str,
        schema: Option<(&'a str, &'a str)>,
        data: &'a [u8],
    }

    impl<'a> McapTestMessage<'a> {
        fn valid(data: &'a [u8]) -> Self {
            Self {
                topic: "/engram/events",
                message_encoding: "protobuf",
                schema: Some(("engram.v1.EventEnvelope", "protobuf")),
                data,
            }
        }
    }

    fn write_mcap(messages: &[McapTestMessage<'_>]) -> Vec<u8> {
        write_mcap_with_chunks(messages, false)
    }

    fn write_mcap_with_chunks(messages: &[McapTestMessage<'_>], use_chunks: bool) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let cursor = Cursor::new(&mut bytes);
            let mut writer = mcap::WriteOptions::new()
                .compression(None)
                .use_chunks(use_chunks)
                .create(cursor)
                .unwrap();
            for (sequence, message) in messages.iter().enumerate() {
                let schema_id = match message.schema {
                    Some((name, encoding)) => writer.add_schema(name, encoding, &[]).unwrap(),
                    None => 0,
                };
                let channel_id = writer
                    .add_channel(
                        schema_id,
                        message.topic,
                        message.message_encoding,
                        &BTreeMap::new(),
                    )
                    .unwrap();
                writer
                    .write_to_known_channel(
                        &MessageHeader {
                            channel_id,
                            sequence: u32::try_from(sequence).unwrap(),
                            log_time: sequence as u64,
                            publish_time: sequence as u64,
                        },
                        message.data,
                    )
                    .unwrap();
            }
            writer.finish().unwrap();
        }
        bytes
    }

    fn write_input(label: &str, bytes: &[u8]) -> PathBuf {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "engram-cli-input-{label}-{}-{id}",
            std::process::id()
        ));
        std::fs::write(&path, bytes).unwrap();
        path
    }
}
