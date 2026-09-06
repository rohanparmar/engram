//! Canonical native local records, central directory and mandatory ZIP64 tail.

use super::{literal, Error, NativeArchiveLimits, NativeMember};
use std::borrow::Cow;
pub(super) const INDEX_PATH: &str = "index/package-index.json";
const CENTRAL: &[u8] = b"PK\x01\x02";
struct Cursor<'a> {
    wire: &'a [u8],
    position: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let end = self
            .position
            .checked_add(length)
            .ok_or(Error::ResourceLimit)?;
        let value = self
            .wire
            .get(self.position..end)
            .ok_or(Error::InvalidArchive)?;
        self.position = end;
        Ok(value)
    }
    fn expect(&mut self, expected: &[u8]) -> Result<(), Error> {
        if self.take(expected.len())? == expected {
            Ok(())
        } else {
            Err(Error::NonCanonical)
        }
    }
    fn number(&mut self, expected: usize) -> Result<(), Error> {
        self.expect(
            &u64::try_from(expected)
                .map_err(|_| Error::ResourceLimit)?
                .to_le_bytes(),
        )
    }
}
fn u16_at(bytes: &[u8], position: usize) -> u16 {
    u16::from_le_bytes([bytes[position], bytes[position + 1]])
}
fn u32_at(bytes: &[u8], position: usize) -> u32 {
    u32::from_le_bytes(
        bytes[position..position + 4]
            .try_into()
            .expect("fixed header field"),
    )
}
fn length_at(bytes: &[u8], position: usize) -> Result<usize, Error> {
    usize::try_from(u32_at(bytes, position)).map_err(|_| Error::ResourceLimit)
}
pub(super) fn decode(
    wire: &[u8],
    limits: NativeArchiveLimits,
) -> Result<Vec<NativeMember<'_>>, Error> {
    let mut cursor = Cursor { wire, position: 0 };
    let mut members: Vec<NativeMember<'_>> = Vec::new();
    let mut decoded_total = 0_usize;
    while !wire[cursor.position..].starts_with(CENTRAL) {
        if members.len() == limits.max_members {
            return Err(Error::ResourceLimit);
        }
        let member = local(&mut cursor, limits.max_decoded_bytes, &mut decoded_total)?;
        if members.is_empty() {
            if member.path != INDEX_PATH || member.method != 8 {
                return Err(Error::NonCanonical);
            }
        } else if member.path == INDEX_PATH
            || members.len() > 1
                && members
                    .last()
                    .is_some_and(|previous| previous.path >= member.path)
        {
            return Err(Error::NonCanonical);
        }
        members.push(member);
    }
    if members.is_empty() {
        return Err(Error::InvalidArchive);
    }
    let central_offset = cursor.position;
    for member in &members {
        central(&mut cursor, member)?;
    }
    tail(&mut cursor, central_offset, members.len())?;
    Ok(members)
}
fn local<'a>(
    cursor: &mut Cursor<'a>,
    maximum: usize,
    decoded_total: &mut usize,
) -> Result<NativeMember<'a>, Error> {
    let offset = cursor.position;
    let header = cursor.take(30)?;
    if &header[..8] != b"PK\x03\x04\x14\x00\x00\x08"
        || &header[10..14] != b"\x00\x00\x21\x00"
        || u16_at(header, 28) != 0
    {
        return Err(Error::NonCanonical);
    }
    let method = u16_at(header, 8);
    if ![0, 8].contains(&method) {
        return Err(Error::UnsupportedCompression);
    }
    let stored_length = length_at(header, 18)?;
    let decoded_length = length_at(header, 22)?;
    *decoded_total = decoded_total
        .checked_add(decoded_length)
        .ok_or(Error::ResourceLimit)?;
    if *decoded_total > maximum {
        return Err(Error::ResourceLimit);
    }
    let path_length = usize::from(u16_at(header, 26));
    if !(1..=240).contains(&path_length) {
        return Err(Error::NonCanonical);
    }
    let path = std::str::from_utf8(cursor.take(path_length)?).map_err(|_| Error::NonCanonical)?;
    if !path.split('/').all(|part| {
        !matches!(part, "" | "." | "..")
            && part.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'-' | b'_')
            })
    }) {
        return Err(Error::NonCanonical);
    }
    let stored = cursor.take(stored_length)?;
    let decoded = if method == 0 {
        if stored_length != decoded_length {
            return Err(Error::MemberMismatch);
        }
        Cow::Borrowed(stored)
    } else {
        Cow::Owned(literal::decode(stored, decoded_length)?)
    };
    if crc32fast::hash(&decoded) != u32_at(header, 14) {
        return Err(Error::MemberMismatch);
    }
    Ok(NativeMember {
        path,
        stored,
        decoded,
        header,
        offset,
        method,
    })
}
fn central(cursor: &mut Cursor<'_>, member: &NativeMember<'_>) -> Result<(), Error> {
    cursor.expect(b"PK\x01\x02\x2d\x03")?;
    // Version through extra length must equal the original local fields.
    cursor.expect(&member.header[4..30])?;
    cursor.expect(&[0; 6])?;
    cursor.expect(&(0o100_600_u32 << 16).to_le_bytes())?;
    cursor.expect(
        &u32::try_from(member.offset)
            .map_err(|_| Error::ResourceLimit)?
            .to_le_bytes(),
    )?;
    cursor.expect(member.path.as_bytes())
}
fn tail(cursor: &mut Cursor<'_>, central_offset: usize, count: usize) -> Result<(), Error> {
    let end = cursor.position;
    cursor.expect(b"PK\x06\x06")?;
    cursor.number(44)?;
    cursor.expect(b"\x2d\x00\x2d\x00")?;
    cursor.expect(&[0; 8])?;
    cursor.number(count)?;
    cursor.number(count)?;
    cursor.number(end - central_offset)?;
    cursor.number(central_offset)?;
    cursor.expect(b"PK\x06\x07\x00\x00\x00\x00")?;
    cursor.number(end)?;
    cursor.expect(b"\x01\x00\x00\x00PK\x05\x06")?;
    cursor.expect(&[0; 4])?;
    cursor.expect(&[255; 12])?;
    cursor.expect(&[0; 2])?;
    if cursor.position != cursor.wire.len() {
        return Err(Error::NonCanonical);
    }
    Ok(())
}
