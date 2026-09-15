//! Native raw RGB payload consistency, not physical or perceptual qualification.

use super::{decode_app_topic_header, header::Fields, AppInventoryError as Error, AppTopicHeader};
use sha2::{Digest, Sha256};
use std::fmt;

/// Immutable borrowed original frame and checked native raw pixel layout.
pub struct AppRgbFrame<'a> {
    wire: &'a [u8],
    header: AppTopicHeader<'a>,
    width: u32,
    height: u32,
    pixel_format: u32,
    color_space: u32,
    row_stride_bytes: u64,
    payload: &'a [u8],
    payload_sha256: [u8; 32],
}
impl fmt::Debug for AppRgbFrame<'_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("AppRgbFrame([REDACTED])")
    }
}
impl<'a> AppRgbFrame<'a> {
    #[must_use]
    pub const fn original_wire(&self) -> &'a [u8] {
        self.wire
    }
    #[must_use]
    pub const fn header(&self) -> &AppTopicHeader<'a> {
        &self.header
    }
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }
    /// Original native enum value, without pixel conversion or rendering.
    #[must_use]
    pub const fn pixel_format(&self) -> u32 {
        self.pixel_format
    }
    /// Original native enum value, without color conversion or calibration.
    #[must_use]
    pub const fn color_space(&self) -> u32 {
        self.color_space
    }
    #[must_use]
    pub const fn row_stride_bytes(&self) -> u64 {
        self.row_stride_bytes
    }
    #[must_use]
    pub const fn payload(&self) -> &'a [u8] {
        self.payload
    }
    #[must_use]
    pub const fn payload_sha256(&self) -> &[u8; 32] {
        &self.payload_sha256
    }
}

/// Decode original `RgbFrame` bytes under the stopped app's raw NV12/BGRA rules.
/// This borrows the original header and pixels. It neither renders a new image
/// nor infers a camera transform, calibration, identity or independent evidence.
/// # Errors
/// Rejects input over the caller/64-MiB ceiling, unsupported encoding, malformed
/// fields/header, invalid or oversized dimensions/stride, or a pixel hash mismatch.
pub fn decode_app_rgb_frame(wire: &[u8], maximum_bytes: usize) -> Result<AppRgbFrame<'_>, Error> {
    if maximum_bytes == 0 || wire.len() > maximum_bytes.min(64 * 1_048_576) {
        return Err(Error::ResourceLimit);
    }
    decode(wire).map_err(|error| match error {
        Error::ResourceLimit => error,
        _ => Error::InvalidRgb,
    })
}

fn decode(wire: &[u8]) -> Result<AppRgbFrame<'_>, Error> {
    let fields = Fields::decode(wire, 8, (1 << 3) | (1 << 4) | (1 << 6), None)?;
    let header = decode_app_topic_header(fields.bytes(1)?, 65_536)?;
    let (width, height) = super::header::dimensions(fields.bytes(2)?)?;
    let (width, height) = (u64::from(width), u64::from(height));
    let pixel_format = fields.integer(3)?;
    let color_space = fields.integer(4)?;
    check((1..=3).contains(&color_space) && fields.text(5)? == "RAW")?;
    let stride = fields.integer(6)?;
    let first_plane = stride.checked_mul(height).ok_or(Error::InvalidRgb)?;
    let expected = match pixel_format {
        1 | 2 => {
            check(width % 2 == 0 && height % 2 == 0 && stride >= width)?;
            first_plane
                .checked_add(stride.checked_mul(height / 2).ok_or(Error::InvalidRgb)?)
                .ok_or(Error::InvalidRgb)?
        }
        3 => {
            check(stride >= width * 4)?;
            first_plane
        }
        _ => return Err(Error::InvalidRgb),
    };
    let payload = fields.bytes(7)?;
    check(expected == payload.len() as u64)?;
    let digest = Sha256::digest(payload);
    check(format!("{digest:x}") == fields.digest(8)?)?;
    Ok(AppRgbFrame {
        wire,
        header,
        width: u32::try_from(width).map_err(|_| Error::InvalidRgb)?,
        height: u32::try_from(height).map_err(|_| Error::InvalidRgb)?,
        pixel_format: u32::try_from(pixel_format).map_err(|_| Error::InvalidRgb)?,
        color_space: u32::try_from(color_space).map_err(|_| Error::InvalidRgb)?,
        row_stride_bytes: stride,
        payload,
        payload_sha256: digest.into(),
    })
}
fn check(valid: bool) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidRgb)
    }
}
