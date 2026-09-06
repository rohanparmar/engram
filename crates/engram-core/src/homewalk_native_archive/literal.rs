//! Frozen single final fixed-Huffman literal block, not a general inflater.

use super::Error;

struct Bits<'a> {
    wire: &'a [u8],
    position: usize,
}
impl Bits<'_> {
    fn next(&mut self) -> Result<u16, Error> {
        let byte = self
            .wire
            .get(self.position / 8)
            .ok_or(Error::InvalidArchive)?;
        let bit = u16::from((byte >> (self.position % 8)) & 1);
        self.position += 1;
        Ok(bit)
    }
    fn code(&mut self, count: usize) -> Result<u16, Error> {
        (0..count).try_fold(0, |code, _| Ok((code << 1) | self.next()?))
    }
}
pub(super) fn decode(wire: &[u8], length: usize) -> Result<Vec<u8>, Error> {
    let mut bits = Bits { wire, position: 0 };
    if bits.code(3)? != 0b110 {
        return Err(Error::UnsupportedCompression);
    }
    let mut output = Vec::with_capacity(length);
    loop {
        let short = bits.code(7)?;
        if short == 0 {
            // Exact EOB/padding length rejects trailing bytes/second blocks.
            if output.len() != length || bits.position.div_ceil(8) != wire.len() {
                return Err(Error::MemberMismatch);
            }
            while !bits.position.is_multiple_of(8) {
                if bits.next()? != 0 {
                    return Err(Error::NonCanonical);
                }
            }
            return Ok(output);
        }
        if short < 24 {
            return Err(Error::UnsupportedCompression);
        }
        let medium = (short << 1) | bits.next()?;
        let value = match medium {
            48..=191 => medium - 48,
            192..=199 => return Err(Error::UnsupportedCompression),
            _ => ((medium << 1) | bits.next()?) - 256,
        };
        if output.len() >= length {
            return Err(Error::MemberMismatch);
        }
        output.push(u8::try_from(value).map_err(|_| Error::InvalidArchive)?);
    }
}
