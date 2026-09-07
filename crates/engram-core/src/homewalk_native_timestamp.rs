//! Native schema RFC3339 + Python datetime microsecond comparison, not a clock proof.

use chrono::Timelike;

#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeTimestampError;

// Original strings stay with the document. Python truncates fractional seconds
// to microseconds before comparing aware datetimes, including pre-epoch values.
// Manifest/privacy owners do not astimezone(UTC); valid local year endpoints
// can yield comparison keys outside UTC years 1..9999. The separate consent
// owner must add its native astimezone-compatible normalized-year restriction.
pub(crate) fn timestamp_micros(value: &str) -> Result<i64, NativeTimestampError> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || bytes[..4] == *b"0000"
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
        || bytes[16] != b':'
        || ![5..7, 8..10, 11..13, 14..16, 17..19]
            .iter()
            .all(|range| bytes[range.clone()].iter().all(u8::is_ascii_digit))
        || &bytes[17..19] > b"59".as_slice()
    {
        return Err(NativeTimestampError);
    }
    let mut end = 19;
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        let start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if start == end {
            return Err(NativeTimestampError);
        }
    }
    let zone = &bytes[end..];
    if zone != b"Z"
        && !(zone.len() == 6
            && matches!(zone[0], b'+' | b'-')
            && zone[3] == b':'
            && zone[1..3].iter().all(u8::is_ascii_digit)
            && zone[4..6].iter().all(u8::is_ascii_digit))
    {
        return Err(NativeTimestampError);
    }
    let parsed = chrono::DateTime::parse_from_rfc3339(value).map_err(|_| NativeTimestampError)?;
    parsed
        .timestamp()
        .checked_mul(1_000_000)
        .and_then(|seconds| seconds.checked_add(i64::from(parsed.nanosecond() / 1_000)))
        .ok_or(NativeTimestampError)
}
