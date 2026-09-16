//! Original native protobuf decoding, without reencoding or importing authority.

use super::{validation, AppInventoryError as Error};
use prost::encoding::decode_varint;
use std::fmt;

/// Borrowed original fields; uncertainty absence is distinct from explicit zero.
pub struct AppSourceTimestamp<'a> {
    pub original_wire: &'a [u8],
    pub domain: &'static str,
    pub clock_id: &'a str,
    pub segment_id: u64,
    pub ticks: i64,
    pub ticks_per_second: u64,
    pub wrap_modulus_ticks: Option<u64>,
    pub wrap_count: Option<u64>,
    pub uncertainty_ns: Option<u64>,
    pub wall_time_label_rfc3339: Option<&'a str>,
    pub leap_second_label: bool,
}

/// Original session mapping assertion; not a calibrated world-valid timestamp.
pub struct AppSessionTimestamp<'a> {
    pub original_wire: &'a [u8],
    pub original_source_wire: &'a [u8],
    pub time_ns: i64,
    pub uncertainty_ns: Option<u64>,
    pub mapping_receipt_sha256: &'a str,
}

/// Borrowed sensitive native facts; only `AppTopicHeader` carries decoding evidence.
pub struct AppTopicHeaderDocument<'a> {
    pub session_id: &'a str,
    pub stream_id: &'a str,
    pub producer_sequence: u64,
    pub source_time: AppSourceTimestamp<'a>,
    pub session_time: AppSessionTimestamp<'a>,
    pub frame_id: Option<&'a str>,
    pub privacy_label: &'static str,
    pub privacy_label_sha256: &'a str,
    pub parent_lineage_sha256: Vec<&'a str>,
    pub parent_receipt_sha256: &'a str,
    pub applicability: &'a str,
    pub degraded_state: Option<&'a str>,
}

/// Immutable original header. Package, metadata, MCAP clocks, source provenance
/// and current consent still require their composing owners.
pub struct AppTopicHeader<'a> {
    original_wire: &'a [u8],
    document: AppTopicHeaderDocument<'a>,
}
impl fmt::Debug for AppTopicHeader<'_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("AppTopicHeader([REDACTED])")
    }
}
impl<'a> AppTopicHeader<'a> {
    #[must_use]
    pub const fn original_wire(&self) -> &'a [u8] {
        self.original_wire
    }
    #[must_use]
    pub const fn document(&self) -> &AppTopicHeaderDocument<'a> {
        &self.document
    }
}

/// Decode the pinned native `TopicHeader` and original nested timestamps. Native
/// field order and nonminimal varints are preserved; this is not the canonical
/// Engram command encoding. An absent uncertainty field remains None even though
/// the producer's proto3 diagnostic projection uses a numeric default.
/// # Errors
/// Rejects input over the caller/64-KiB ceiling, unknown or duplicate fields,
/// wrong wire types, missing required fields, bad native values/scope, or a
/// session mapping whose nested original differs from the exact source bytes.
pub fn decode_app_topic_header(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<AppTopicHeader<'_>, Error> {
    if maximum_bytes == 0 || wire.len() > maximum_bytes.min(65_536) {
        return Err(Error::ResourceLimit);
    }
    let fields = Fields::decode(wire, 13, (1 << 4) | (1 << 8), Some(10))?;
    check(fields.text(1)? == "1.0.0")?;
    let session_id = fields.text(2)?;
    let stream_id = fields.text(3)?;
    let scope = validation::identifier(session_id, "session").map_err(|_| Error::InvalidHeader)?;
    check(validation::identifier(stream_id, "stream").map_err(|_| Error::InvalidHeader)? == scope)?;
    let frame_id = fields.optional_text(7)?;
    if let Some(frame) = frame_id {
        check(validation::identifier(frame, "frame").map_err(|_| Error::InvalidHeader)? == scope)?;
    }
    let privacy_label = match fields.integer(8)? {
        1 => "PUBLIC",
        2 => "INTERNAL",
        3 => "CONFIDENTIAL",
        4 => "RESTRICTED",
        _ => return Err(Error::InvalidHeader),
    };
    let parent_receipt_sha256 = fields.digest(11)?;
    let source_time = source(fields.bytes(5)?)?;
    let session_time = session(
        fields.bytes(6)?,
        session_id,
        source_time.original_wire,
        privacy_label,
        parent_receipt_sha256,
    )?;
    let parent_lineage_sha256 = fields
        .repeated
        .iter()
        .map(|bytes| {
            let value = text(bytes)?;
            check(validation::hex(value, 64))?;
            Ok(value)
        })
        .collect::<Result<Vec<_>, Error>>()?;
    check(
        !parent_lineage_sha256.is_empty()
            && parent_lineage_sha256
                .windows(2)
                .all(|pair| pair[0] < pair[1]),
    )?;
    let applicability = fields.text(12)?;
    check(matches!(applicability, "APPLICABLE" | "NOT_APPLICABLE"))?;
    let degraded_state = fields.optional_text(13)?;
    if let Some(state) = degraded_state {
        check(
            state.len() <= 128
                && state
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".:_-/".contains(&b)),
        )?;
    }
    Ok(AppTopicHeader {
        original_wire: wire,
        document: AppTopicHeaderDocument {
            session_id,
            stream_id,
            producer_sequence: fields.integer(4)?,
            source_time,
            session_time,
            frame_id,
            privacy_label,
            privacy_label_sha256: fields.digest(9)?,
            parent_lineage_sha256,
            parent_receipt_sha256,
            applicability,
            degraded_state,
        },
    })
}

fn source(wire: &[u8]) -> Result<AppSourceTimestamp<'_>, Error> {
    let fields = Fields::decode(
        wire,
        11,
        (1 << 2) | (1 << 4) | (1 << 5) | (1 << 6) | (1 << 7) | (1 << 8) | (1 << 9) | (1 << 11),
        None,
    )?;
    check(fields.text(1)? == "1.0.0")?;
    let domain = match fields.integer(2)? {
        1 => "DEVICE_MONOTONIC",
        2 => "MEDIA_PRESENTATION",
        4 => "ARKIT",
        5 => "AUDIO",
        _ => return Err(Error::InvalidHeader),
    };
    let clock_id = fields.text(3)?;
    check(validation::clock_id(clock_id))?;
    let segment_id = fields.integer(4)?;
    let ticks_per_second = fields.integer(6)?;
    let wrap_modulus_ticks = fields.optional_integer(7);
    check(
        segment_id > 0 && ticks_per_second > 0 && wrap_modulus_ticks.is_none_or(|value| value > 0),
    )?;
    let wall_time_label_rfc3339 = fields.optional_text(10)?;
    if let Some(label) = wall_time_label_rfc3339 {
        check(chrono::DateTime::parse_from_rfc3339(label).is_ok())?;
    }
    let leap = fields.optional_integer(11).unwrap_or(0);
    check(leap <= 1)?;
    Ok(AppSourceTimestamp {
        original_wire: wire,
        domain,
        clock_id,
        segment_id,
        ticks: zigzag(fields.optional_integer(5).unwrap_or(0)),
        ticks_per_second,
        wrap_modulus_ticks,
        wrap_count: fields.optional_integer(8),
        uncertainty_ns: fields.optional_integer(9),
        wall_time_label_rfc3339,
        leap_second_label: leap == 1,
    })
}

fn session<'a>(
    wire: &'a [u8],
    session_id: &str,
    original: &[u8],
    privacy: &str,
    parent: &str,
) -> Result<AppSessionTimestamp<'a>, Error> {
    let fields = Fields::decode(wire, 8, (1 << 4) | (1 << 5), None)?;
    check(
        fields.text(1)? == "1.0.0"
            && fields.text(2)? == session_id
            && fields.bytes(3)? == original
            && fields.text(7)? == privacy
            && fields.text(8)? == parent,
    )?;
    let time_ns = zigzag(fields.optional_integer(4).unwrap_or(0));
    check(time_ns >= 0)?;
    Ok(AppSessionTimestamp {
        original_wire: wire,
        original_source_wire: fields.bytes(3)?,
        time_ns,
        uncertainty_ns: fields.optional_integer(5),
        mapping_receipt_sha256: fields.digest(6)?,
    })
}

fn zigzag(value: u64) -> i64 {
    let magnitude = i64::try_from(value >> 1).expect("shifted u64 fits i64");
    if value & 1 == 0 {
        magnitude
    } else {
        !magnitude
    }
}
fn check(valid: bool) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidHeader)
    }
}

/// Extract and decode the singleton original field-1 header from a native
/// message. Other fields remain opaque: this is not a message-body validator.
/// Original field order and bytes are preserved. No source permission is granted.
/// # Errors
/// Rejects input over the caller/64-MiB ceiling, malformed protobuf framing,
/// missing/duplicate/wrong-type headers, groups, or any invalid native header.
pub fn decode_app_message_header(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<AppTopicHeader<'_>, Error> {
    let raw = original_message_field(wire, maximum_bytes, 1)?;
    decode_app_topic_header(raw, 65_536)
}

/// Decode original singleton field-2 image dimensions used by the pinned depth
/// and confidence inventory collector. This validates no other body fields,
/// calibration, units or physical measurement accuracy.
/// # Errors
/// Rejects malformed/duplicate/missing fields, caller/64-MiB message excess or
/// dimensions outside 1..=16384 and the 16777216-pixel ceiling.
pub fn decode_app_frame_dimensions(wire: &[u8], maximum_bytes: usize) -> Result<(u32, u32), Error> {
    dimensions(original_message_field(wire, maximum_bytes, 2)?)
}

pub(super) fn dimensions(wire: &[u8]) -> Result<(u32, u32), Error> {
    let dimensions = Fields::decode(wire, 2, (1 << 1) | (1 << 2), None)?;
    let width = dimensions.integer(1)?;
    let height = dimensions.integer(2)?;
    check(
        (1..=16_384).contains(&width)
            && (1..=16_384).contains(&height)
            && width
                .checked_mul(height)
                .is_some_and(|pixels| pixels <= 16_777_216),
    )?;
    Ok((
        u32::try_from(width).map_err(|_| Error::InvalidHeader)?,
        u32::try_from(height).map_err(|_| Error::InvalidHeader)?,
    ))
}

pub(super) fn original_message_field(
    mut wire: &[u8],
    maximum_bytes: usize,
    selected: u64,
) -> Result<&[u8], Error> {
    if maximum_bytes == 0 || wire.len() > maximum_bytes.min(64 * 1_048_576) {
        return Err(Error::ResourceLimit);
    }
    let mut found = None;
    while !wire.is_empty() {
        let key = decode_varint(&mut wire).map_err(|_| Error::InvalidHeader)?;
        let tag = key >> 3;
        check((1..=536_870_911).contains(&tag))?;
        if tag == selected {
            check(key & 7 == 2 && found.is_none())?;
        }
        let length = match key & 7 {
            0 => {
                decode_varint(&mut wire).map_err(|_| Error::InvalidHeader)?;
                0
            }
            1 => 8,
            2 => usize::try_from(decode_varint(&mut wire).map_err(|_| Error::InvalidHeader)?)
                .map_err(|_| Error::InvalidHeader)?,
            5 => 4,
            _ => return Err(Error::InvalidHeader),
        };
        let (value, tail) = wire.split_at_checked(length).ok_or(Error::InvalidHeader)?;
        wire = tail;
        if tag == selected {
            found = Some(value);
        }
    }
    found.ok_or(Error::InvalidHeader)
}
fn text(bytes: &[u8]) -> Result<&str, Error> {
    check(!bytes.is_empty())?;
    std::str::from_utf8(bytes).map_err(|_| Error::InvalidHeader)
}

#[derive(Clone, Copy)]
enum Field<'a> {
    Integer(u64),
    Bytes(&'a [u8]),
}
pub(crate) struct Fields<'a> {
    values: [Option<Field<'a>>; 14],
    repeated: Vec<&'a [u8]>,
}
impl<'a> Fields<'a> {
    pub(crate) fn decode(
        mut wire: &'a [u8],
        maximum_tag: usize,
        integers: u16,
        repeat: Option<usize>,
    ) -> Result<Self, Error> {
        let mut values = [None; 14];
        let mut repeated = Vec::new();
        while !wire.is_empty() {
            let key = decode_varint(&mut wire).map_err(|_| Error::InvalidHeader)?;
            let tag = usize::try_from(key >> 3).map_err(|_| Error::InvalidHeader)?;
            check(tag > 0 && tag <= maximum_tag)?;
            check(values[tag].is_none() || repeat == Some(tag))?;
            let value = if integers & (1 << tag) != 0 {
                check(key.trailing_zeros() >= 3)?;
                Field::Integer(decode_varint(&mut wire).map_err(|_| Error::InvalidHeader)?)
            } else {
                check(key & 7 == 2)?;
                let length =
                    usize::try_from(decode_varint(&mut wire).map_err(|_| Error::InvalidHeader)?)
                        .map_err(|_| Error::InvalidHeader)?;
                let (value, tail) = wire.split_at_checked(length).ok_or(Error::InvalidHeader)?;
                wire = tail;
                if repeat == Some(tag) {
                    if repeated.len() == 128 {
                        return Err(Error::ResourceLimit);
                    }
                    repeated.push(value);
                }
                Field::Bytes(value)
            };
            values[tag] = Some(value);
        }
        Ok(Self { values, repeated })
    }
    pub(crate) fn bytes(&self, tag: usize) -> Result<&'a [u8], Error> {
        match self.values[tag] {
            Some(Field::Bytes(value)) => Ok(value),
            _ => Err(Error::InvalidHeader),
        }
    }
    pub(crate) fn text(&self, tag: usize) -> Result<&'a str, Error> {
        text(self.bytes(tag)?)
    }
    pub(crate) fn digest(&self, tag: usize) -> Result<&'a str, Error> {
        let value = self.text(tag)?;
        check(validation::hex(value, 64))?;
        Ok(value)
    }
    pub(crate) fn optional_text(&self, tag: usize) -> Result<Option<&'a str>, Error> {
        if self.values[tag].is_some() {
            self.text(tag).map(Some)
        } else {
            Ok(None)
        }
    }
    pub(crate) fn optional_integer(&self, tag: usize) -> Option<u64> {
        match self.values[tag] {
            Some(Field::Integer(value)) => Some(value),
            _ => None,
        }
    }
    pub(crate) fn integer(&self, tag: usize) -> Result<u64, Error> {
        self.optional_integer(tag).ok_or(Error::InvalidHeader)
    }
    pub(crate) fn repeated(&self) -> &[&'a [u8]] {
        &self.repeated
    }
}
