//! Bounded native source-to-session arithmetic, without a UTC epoch or authority.
//!
//! The foreign wire owner is Homewalk time.proto at 91e0b91. This independently
//! implemented adapter preserves original bytes and tightens uncertainty checks;
//! successful arithmetic is not an empirical qualification or access capability.

use std::fmt;

use sha2::{Digest, Sha256};

use crate::homewalk_app_inventory::{header::Fields, validation::identifier, AppInventoryError};

mod capture;
pub use capture::NativeCaptureClock;

/// Engram's closed arithmetic/checking profile, distinct from native wire 2.0.0.
pub const VERSION: &str = "engram.homewalk-native-clock/v1";

const MAXIMUM_BYTES: usize = 65_536;

/// Value-free failures; no private source, clock or session identifiers are logged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeClockError {
    ResourceLimit,
    InvalidWire,
    UnsupportedVersion,
    SourceMismatch,
    SessionMismatch,
    MissingUncertainty,
    UnboundedUncertainty,
    InvalidAnchors,
    OutsideMapping,
    UncertaintyExceeded,
    ArithmeticOverflow,
}
impl fmt::Display for NativeClockError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "native clock: {self:?}")
    }
}
impl std::error::Error for NativeClockError {}
impl From<AppInventoryError> for NativeClockError {
    fn from(error: AppInventoryError) -> Self {
        if error == AppInventoryError::ResourceLimit {
            Self::ResourceLimit
        } else {
            Self::InvalidWire
        }
    }
}
type Error = NativeClockError;

struct Source<'a> {
    domain: u64,
    clock: &'a str,
    segment: u64,
    ticks_per_second: u64,
    modulus: Option<u64>,
    normalized_ticks: i128,
    uncertainty: Option<u64>,
}
impl Source<'_> {
    fn same_clock(&self, other: &Self) -> bool {
        self.domain == other.domain
            && self.clock == other.clock
            && self.segment == other.segment
            && self.ticks_per_second == other.ticks_per_second
            && self.modulus == other.modulus
    }
}
struct Anchor<'a> {
    source: Source<'a>,
    session_ns: i64,
    uncertainty: u64,
}

/// Exact native map plus validated arithmetic inputs. It never aliases `clock:`
/// acquisition names to canonical IDs, installs trust, or converts session to UTC.
pub struct NativeClockMapping<'a> {
    wire: &'a [u8],
    sha256: [u8; 32],
    session: &'a str,
    receipt: &'a str,
    privacy: &'a str,
    parent: Option<&'a str>,
    anchors: [Anchor<'a>; 2],
}
impl fmt::Debug for NativeClockMapping<'_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("NativeClockMapping([REDACTED])")
    }
}

/// Computed session coordinates and exact input identities, not observed UTC.
pub struct NativeMappedTime {
    session_ns: i64,
    uncertainty_ns: u64,
    source_sha256: [u8; 32],
    mapping_sha256: [u8; 32],
    correspondence_sha256: Option<[u8; 32]>,
}
impl fmt::Debug for NativeMappedTime {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("NativeMappedTime([REDACTED])")
    }
}
impl NativeMappedTime {
    #[must_use]
    pub const fn session_time_ns(&self) -> i64 {
        self.session_ns
    }
    #[must_use]
    pub const fn uncertainty_ns(&self) -> u64 {
        self.uncertainty_ns
    }
    #[must_use]
    pub const fn source_wire_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }
    #[must_use]
    pub const fn mapping_wire_sha256(&self) -> &[u8; 32] {
        &self.mapping_sha256
    }
    /// Present only when an exact retained capture/native correspondence was used.
    #[must_use]
    pub const fn correspondence_sha256(&self) -> Option<&[u8; 32]> {
        self.correspondence_sha256.as_ref()
    }
}

/// Decode the pinned two-anchor foreign wire without reencoding it. Uncertainty
/// fields must be explicitly present and finite, including on both anchor sources.
/// # Errors
/// Rejects unknown/duplicate fields, wrong types, oversized input, mismatched
/// tuples, resets, unsupported versions, and absent or inadequate anchor bounds.
pub fn decode_native_clock_mapping(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<NativeClockMapping<'_>, Error> {
    budget(wire, maximum_bytes)?;
    let fields = Fields::decode(wire, 10, (1 << 3) | (1 << 5), Some(6))?;
    version(&fields)?;
    let session = fields.text(2)?;
    let scope = identifier(session, "session")?;
    let clock = fields.text(4)?;
    if identifier(clock, "stream")? != scope {
        return Err(Error::SourceMismatch);
    }
    let domain = fields.integer(3)?;
    let segment = fields.optional_integer(5).unwrap_or(0);
    let correlated = fields.optional_text(7)?;
    if !(1..=8).contains(&domain) || (domain == 3) != correlated.is_some() {
        return Err(Error::InvalidWire);
    }
    if let Some(clock) = correlated {
        if identifier(clock, "stream")? != scope {
            return Err(Error::SourceMismatch);
        }
    }
    let receipt = fields.digest(8)?;
    let privacy = fields.text(9)?;
    if !matches!(
        privacy,
        "PUBLIC" | "INTERNAL" | "CONFIDENTIAL" | "RESTRICTED"
    ) {
        return Err(Error::InvalidWire);
    }
    let parent = fields.optional_text(10)?;
    if parent.is_some() {
        fields.digest(10)?;
    }
    let [first, second] = fields.repeated() else {
        return Err(Error::InvalidAnchors);
    };
    let anchors = [anchor(first)?, anchor(second)?];
    if !anchors[0].source.same_clock(&anchors[1].source)
        || anchors[0].source.clock != clock
        || anchors[0].source.domain != domain
        || anchors[0].source.segment != segment
    {
        return Err(Error::SourceMismatch);
    }
    if anchors[0].source.normalized_ticks >= anchors[1].source.normalized_ticks
        || anchors[0].session_ns >= anchors[1].session_ns
    {
        return Err(Error::InvalidAnchors);
    }
    let source_span = anchors[1].source.normalized_ticks - anchors[0].source.normalized_ticks;
    let session_span = i128::from(anchors[1].session_ns) - i128::from(anchors[0].session_ns);
    for anchor in &anchors {
        // Engram's declared total anchor bound must also cover expansion of
        // the explicitly retained source error into session coordinates.
        if anchor.uncertainty
            < mapped_uncertainty(
                finite(anchor.source.uncertainty)?,
                anchor.source.ticks_per_second,
                source_span,
                session_span,
            )?
        {
            return Err(Error::InvalidAnchors);
        }
    }
    Ok(NativeClockMapping {
        wire,
        sha256: Sha256::digest(wire).into(),
        session,
        receipt,
        privacy,
        parent,
        anchors,
    })
}

impl NativeClockMapping<'_> {
    #[must_use]
    pub const fn original_wire(&self) -> &[u8] {
        self.wire
    }
    #[must_use]
    pub const fn session_id(&self) -> &str {
        self.session
    }
    /// Native operation receipt identity, distinct from this map's exact wire hash.
    #[must_use]
    pub const fn mapping_receipt_sha256(&self) -> &str {
        self.receipt
    }

    /// Check a retained native `SessionTimestamp` against its original source
    /// and this exact map's session, receipt, privacy and parent. A larger signed
    /// uncertainty is preserved; no successful result establishes a UTC epoch.
    /// # Errors
    /// Rejects a changed correlation, missing/unbounded uncertainty, mismatched
    /// time or understated error, as well as every source-mapping failure.
    pub fn check_session_timestamp(
        &self,
        wire: &[u8],
        original_source_wire: &[u8],
        maximum_uncertainty_ns: u64,
    ) -> Result<NativeMappedTime, Error> {
        budget(wire, MAXIMUM_BYTES)?;
        let fields = Fields::decode(wire, 8, (1 << 4) | (1 << 5), None)?;
        version(&fields)?;
        let uncertainty = finite(fields.optional_integer(5))?;
        if fields.bytes(3)? != original_source_wire {
            return Err(Error::SessionMismatch);
        }
        let mut mapped = self.map_source(original_source_wire, maximum_uncertainty_ns)?;
        if fields.text(2)? != self.session
            || signed(fields.optional_integer(4).unwrap_or(0)) != mapped.session_ns
            || fields.digest(6)? != self.receipt
            || fields.text(7)? != self.privacy
            || fields.optional_text(8)? != self.parent
            || uncertainty < mapped.uncertainty_ns
        {
            return Err(Error::SessionMismatch);
        }
        if uncertainty > maximum_uncertainty_ns {
            return Err(Error::UncertaintyExceeded);
        }
        mapped.uncertainty_ns = uncertainty;
        Ok(mapped)
    }

    /// Interpolate a matching source and propagate its uncertainty without any
    /// epoch assumption. The full source interval must fit between the anchors.
    /// # Errors
    /// Refuses unknown/unbounded error, changed clock/segment/units, extrapolation,
    /// arithmetic overflow, or a result above the caller's explicit limit.
    pub fn map_source(
        &self,
        wire: &[u8],
        maximum_uncertainty_ns: u64,
    ) -> Result<NativeMappedTime, Error> {
        budget(wire, MAXIMUM_BYTES)?;
        let source = source(wire)?;
        self.map_source_values(&source, wire, maximum_uncertainty_ns)
    }

    fn map_source_values(
        &self,
        source: &Source<'_>,
        original_wire: &[u8],
        maximum_uncertainty_ns: u64,
    ) -> Result<NativeMappedTime, Error> {
        let [first, second] = &self.anchors;
        if !first.source.same_clock(source) {
            return Err(Error::SourceMismatch);
        }
        let uncertainty = finite(source.uncertainty)?;
        let before = source.normalized_ticks - first.source.normalized_ticks;
        let after = second.source.normalized_ticks - source.normalized_ticks;
        let ticks_uncertainty = i128::from(uncertainty)
            .checked_mul(i128::from(source.ticks_per_second))
            .ok_or(Error::ArithmeticOverflow)?;
        // Engram's conservative gate includes the whole input interval; native
        // interpolation checks only the center. Neither operation extrapolates.
        for distance in [before, after] {
            if distance < 0
                || distance
                    .checked_mul(1_000_000_000)
                    .ok_or(Error::ArithmeticOverflow)?
                    < ticks_uncertainty
            {
                return Err(Error::OutsideMapping);
            }
        }
        let source_span = second.source.normalized_ticks - first.source.normalized_ticks;
        let session_span = i128::from(second.session_ns) - i128::from(first.session_ns);
        let numerator = before
            .checked_mul(session_span)
            .ok_or(Error::ArithmeticOverflow)?;
        let rounded = numerator / source_span
            + i128::from(numerator % source_span >= source_span / 2 + source_span % 2);
        let session_ns = i64::try_from(i128::from(first.session_ns) + rounded)
            .map_err(|_| Error::ArithmeticOverflow)?;
        // Preserve the native bound, and do not understate uncertainty if a map
        // expands time. Integer ceiling avoids float precision or rounding down.
        let uncertainty_ns = mapped_uncertainty(
            uncertainty,
            source.ticks_per_second,
            source_span,
            session_span,
        )?
        .checked_add(first.uncertainty.max(second.uncertainty))
        .and_then(|value| value.checked_add(1))
        .ok_or(Error::ArithmeticOverflow)?;
        finite(Some(uncertainty_ns))?;
        if uncertainty_ns > maximum_uncertainty_ns {
            return Err(Error::UncertaintyExceeded);
        }
        Ok(NativeMappedTime {
            session_ns,
            uncertainty_ns,
            source_sha256: Sha256::digest(original_wire).into(),
            mapping_sha256: self.sha256,
            correspondence_sha256: None,
        })
    }
}

fn mapped_uncertainty(
    uncertainty: u64,
    ticks_per_second: u64,
    source_span: i128,
    session_span: i128,
) -> Result<u64, Error> {
    let numerator = i128::from(uncertainty)
        .checked_mul(i128::from(ticks_per_second))
        .and_then(|value| value.checked_mul(session_span))
        .ok_or(Error::ArithmeticOverflow)?;
    let denominator = source_span
        .checked_mul(1_000_000_000)
        .ok_or(Error::ArithmeticOverflow)?;
    let scaled = numerator / denominator + i128::from(numerator % denominator != 0);
    Ok(uncertainty.max(u64::try_from(scaled).map_err(|_| Error::ArithmeticOverflow)?))
}

fn budget(wire: &[u8], maximum: usize) -> Result<(), Error> {
    if wire.is_empty() || maximum == 0 || wire.len() > maximum.min(MAXIMUM_BYTES) {
        Err(Error::ResourceLimit)
    } else {
        Ok(())
    }
}
fn version(fields: &Fields<'_>) -> Result<(), Error> {
    if fields.text(1)? == "2.0.0" {
        Ok(())
    } else {
        Err(Error::UnsupportedVersion)
    }
}
fn finite(value: Option<u64>) -> Result<u64, Error> {
    match value {
        None => Err(Error::MissingUncertainty),
        Some(u64::MAX) => Err(Error::UnboundedUncertainty),
        Some(value) => Ok(value),
    }
}
fn signed(value: u64) -> i64 {
    let value_low = i64::try_from(value >> 1).expect("shifted u64 fits i64");
    if value & 1 == 0 {
        value_low
    } else {
        !value_low
    }
}
fn source(wire: &[u8]) -> Result<Source<'_>, Error> {
    let fields = Fields::decode(
        wire,
        11,
        (1 << 2) | (1 << 4) | (1 << 5) | (1 << 6) | (1 << 7) | (1 << 8) | (1 << 9) | (1 << 11),
        None,
    )?;
    version(&fields)?;
    let domain = fields.integer(2)?;
    let clock = fields.text(3)?;
    identifier(clock, "stream")?;
    let ticks = signed(fields.optional_integer(5).unwrap_or(0));
    let ticks_per_second = fields.integer(6)?;
    let modulus = fields.optional_integer(7);
    let wraps = fields.optional_integer(8).unwrap_or(0);
    let leap = fields.optional_integer(11).unwrap_or(0);
    let label = fields.optional_text(10)?;
    if !(1..=8).contains(&domain)
        || ticks_per_second == 0
        || leap > 1
        || (domain == 3) != label.is_some()
        || (domain != 3 && leap != 0)
    {
        return Err(Error::InvalidWire);
    }
    if let Some(label) = label {
        let parsed = chrono::DateTime::parse_from_rfc3339(label).map_err(|_| Error::InvalidWire)?;
        // A parsed RFC3339 leap second has subsecond nanoseconds >= 1e9.
        // The native leap-label profile additionally requires the UTC Z suffix.
        if leap == 1 && (!label.ends_with('Z') || parsed.timestamp_subsec_nanos() < 1_000_000_000) {
            return Err(Error::InvalidWire);
        }
    }
    let normalized_ticks = normalize_ticks(ticks, modulus, wraps)?;
    Ok(Source {
        domain,
        clock,
        segment: fields.optional_integer(4).unwrap_or(0),
        ticks_per_second,
        modulus,
        normalized_ticks,
        uncertainty: fields.optional_integer(9),
    })
}
fn normalize_ticks(ticks: i64, modulus: Option<u64>, wraps: u64) -> Result<i128, Error> {
    if let Some(modulus) = modulus {
        if modulus < 2
            || ticks < 0
            || u64::try_from(ticks).map_err(|_| Error::InvalidWire)? >= modulus
        {
            return Err(Error::InvalidWire);
        }
        i128::from(wraps)
            .checked_mul(i128::from(modulus))
            .and_then(|wrapped| wrapped.checked_add(i128::from(ticks)))
            .ok_or(Error::ArithmeticOverflow)
    } else {
        if wraps != 0 {
            return Err(Error::InvalidWire);
        }
        Ok(i128::from(ticks))
    }
}
fn anchor(wire: &[u8]) -> Result<Anchor<'_>, Error> {
    let fields = Fields::decode(wire, 3, (1 << 2) | (1 << 3), None)?;
    let source = source(fields.bytes(1)?)?;
    let source_uncertainty = finite(source.uncertainty)?;
    let uncertainty = finite(fields.optional_integer(3))?;
    // A declared total anchor bound cannot discard the anchor's own known error.
    if uncertainty < source_uncertainty {
        return Err(Error::InvalidAnchors);
    }
    Ok(Anchor {
        source,
        session_ns: signed(fields.optional_integer(2).unwrap_or(0)),
        uncertainty,
    })
}
