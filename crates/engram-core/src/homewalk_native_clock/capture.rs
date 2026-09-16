//! Explicit capture/native clock correspondence; no inferred namespace aliases.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{
    decode_native_clock_mapping, finite, normalize_ticks, Error, NativeClockMapping,
    NativeMappedTime, Source, MAXIMUM_BYTES,
};
use crate::homewalk_app_inventory::{validation::clock_id, AppTopicHeader};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Correspondence {
    contract_version: String,
    source_profile_sha256: String,
    session_id: String,
    capture_clock_id: String,
    capture_segment_id: String,
    capture_mapping_receipt_sha256: String,
    native_mapping_sha256: String,
    native_clock_id: String,
    native_segment_id: String,
}

/// A retained declaration of clock correspondence and checked arithmetic. The
/// trusted receiving owner must authenticate these artifacts and actual sources;
/// neither configuration hashes nor this declaration establish empirical accuracy.
pub struct NativeCaptureClock<'a> {
    mapping: NativeClockMapping<'a>,
    correspondence: Correspondence,
    capture_segment: u64,
    sha256: [u8; 32],
}
impl std::fmt::Debug for NativeCaptureClock<'_> {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str("NativeCaptureClock([REDACTED])")
    }
}
impl<'a> NativeCaptureClock<'a> {
    /// Check exact operator-installed correspondence bytes against the receiving
    /// source profile and complete native map. Input never activates a source,
    /// grants a capability, replaces the original clock ID, or supplies UTC.
    /// # Errors
    /// Rejects mismatched digests/scope/tuples, unknown or duplicate fields,
    /// unsupported versions, malformed decimals, and every native-map failure.
    pub fn from_retained(
        mapping_wire: &'a [u8],
        correspondence_wire: &[u8],
        expected_correspondence_sha256: &[u8; 32],
        expected_source_profile_sha256: &[u8; 32],
    ) -> Result<Self, Error> {
        super::budget(correspondence_wire, 16_384)?;
        let sha256: [u8; 32] = Sha256::digest(correspondence_wire).into();
        if &sha256 != expected_correspondence_sha256 {
            return Err(Error::SourceMismatch);
        }
        let correspondence: Correspondence =
            serde_json::from_slice(correspondence_wire).map_err(|_| Error::InvalidWire)?;
        if correspondence.contract_version != "engram.homewalk-capture-clock-binding/v1" {
            return Err(Error::UnsupportedVersion);
        }
        let mapping = decode_native_clock_mapping(mapping_wire, MAXIMUM_BYTES)?;
        let capture_segment = decimal(&correspondence.capture_segment_id)?;
        if capture_segment == 0
            || !clock_id(&correspondence.capture_clock_id)
            || !digest(&correspondence.capture_mapping_receipt_sha256)
        {
            return Err(Error::InvalidWire);
        }
        if correspondence.source_profile_sha256 != hex(expected_source_profile_sha256)
            || correspondence.native_mapping_sha256 != hex(&mapping.sha256)
            || correspondence.session_id != mapping.session
            || correspondence.native_clock_id != mapping.anchors[0].source.clock
            || decimal(&correspondence.native_segment_id)? != mapping.anchors[0].source.segment
        {
            return Err(Error::SourceMismatch);
        }
        Ok(Self {
            mapping,
            correspondence,
            capture_segment,
            sha256,
        })
    }

    /// Original native map, including its independently retained receipt identity.
    #[must_use]
    pub const fn native_mapping(&self) -> &NativeClockMapping<'a> {
        &self.mapping
    }

    /// Check an already decoded original capture header without reencoding any
    /// timestamp or conflating its acquisition receipt with the native map's.
    /// The returned source hash identifies the original `clock:` timestamp bytes.
    /// # Errors
    /// Refuses wrong session/clock/segment/receipt/privacy, absent wrap state,
    /// missing/unbounded errors, a mismatched session result or uncertainty limit.
    pub fn check_header(
        &self,
        header: &AppTopicHeader<'_>,
        maximum_uncertainty_ns: u64,
    ) -> Result<NativeMappedTime, Error> {
        let header = header.document();
        let original = &header.source_time;
        let anchor = &self.mapping.anchors[0].source;
        let domain = match original.domain {
            "DEVICE_MONOTONIC" => 1,
            "MEDIA_PRESENTATION" => 2,
            "ARKIT" => 4,
            "AUDIO" => 5,
            _ => return Err(Error::SourceMismatch),
        };
        if header.session_id != self.mapping.session
            || original.clock_id != self.correspondence.capture_clock_id
            || original.segment_id != self.capture_segment
            || header.session_time.mapping_receipt_sha256
                != self.correspondence.capture_mapping_receipt_sha256
            || header.privacy_label != self.mapping.privacy
            || header.applicability != "APPLICABLE"
            || domain != anchor.domain
            || original.ticks_per_second != anchor.ticks_per_second
            || original.wrap_modulus_ticks != anchor.modulus
        {
            return Err(Error::SourceMismatch);
        }
        if original.wrap_modulus_ticks.is_some() && original.wrap_count.is_none() {
            return Err(Error::InvalidWire);
        }
        let source = Source {
            domain,
            clock: anchor.clock,
            segment: anchor.segment,
            ticks_per_second: original.ticks_per_second,
            modulus: original.wrap_modulus_ticks,
            normalized_ticks: normalize_ticks(
                original.ticks,
                original.wrap_modulus_ticks,
                original.wrap_count.unwrap_or(0),
            )?,
            uncertainty: original.uncertainty_ns,
        };
        let mut mapped = self.mapping.map_source_values(
            &source,
            original.original_wire,
            maximum_uncertainty_ns,
        )?;
        let declared = finite(header.session_time.uncertainty_ns)?;
        if header.session_time.time_ns != mapped.session_ns || declared < mapped.uncertainty_ns {
            return Err(Error::SessionMismatch);
        }
        if declared > maximum_uncertainty_ns {
            return Err(Error::UncertaintyExceeded);
        }
        mapped.uncertainty_ns = declared;
        mapped.correspondence_sha256 = Some(self.sha256);
        Ok(mapped)
    }
}
fn decimal(value: &str) -> Result<u64, Error> {
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|value| value.is_ascii_digit())
    {
        return Err(Error::InvalidWire);
    }
    value.parse().map_err(|_| Error::InvalidWire)
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|value| value.is_ascii_digit() || (b'a'..=b'f').contains(&value))
}
fn hex(bytes: &[u8; 32]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(64);
    for value in bytes {
        write!(&mut output, "{value:02x}").expect("writing to a String cannot fail");
    }
    output
}
