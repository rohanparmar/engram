//! Pure immutable Claim values and append-content invariants.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use prost::Message;
use prost_types::{value::Kind, Struct, Value};
use sha2::{Digest, Sha256};

use crate::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};

const MIN_TIMESTAMP_SECONDS: i64 = -62_135_596_800;
const MAX_TIMESTAMP_SECONDS: i64 = 253_402_300_799;
const MAX_DURATION_SECONDS: i64 = 315_576_000_000;

/// Maximum UTF-8 bytes retained in one scalar string.
pub const MAX_SCALAR_TEXT_BYTES: usize = 64 * 1024;
/// Maximum encoded bytes retained for one complete Draft EMP scalar value.
pub const MAX_SCALAR_PROTOBUF_BYTES: usize = 1024 * 1024;
/// Maximum opaque payload bytes that keep the complete Protobuf value in budget.
pub const MAX_SCALAR_BYTES: usize = MAX_SCALAR_PROTOBUF_BYTES - 4;
/// Maximum encoded bytes retained in one structured value.
pub const MAX_STRUCTURED_VALUE_BYTES: usize = 256 * 1024;
/// Maximum recursive nodes retained in one structured value.
pub const MAX_STRUCTURED_VALUE_NODES: usize = 4096;
/// Maximum recursive container depth retained in one structured value.
pub const MAX_STRUCTURED_VALUE_DEPTH: usize = 32;
/// Maximum covariance values retained in one spatial pose.
pub const MAX_SPATIAL_COVARIANCE_VALUES: usize = 256;
/// Maximum exact visibility groups retained by one Claim scope.
pub const MAX_VISIBILITY_GROUPS: usize = 64;
/// Maximum exact conjunctive embodiment requirements retained by one Claim.
pub const MAX_EMBODIMENT_REQUIREMENTS: usize = 64;
/// Maximum UTF-8 bytes in one exact robot-capability token.
pub const MAX_CAPABILITY_BYTES: usize = 256;
/// Maximum wire bytes retained by one structured embodiment requirement.
pub const MAX_EMBODIMENT_REQUIREMENT_BYTES: usize = 2 * MAX_SCALAR_PROTOBUF_BYTES + 1024;
/// Maximum aggregate wire bytes retained by one Claim's requirements.
pub const MAX_EMBODIMENT_REQUIREMENTS_BYTES: usize = 4 * MAX_SCALAR_PROTOBUF_BYTES;

const MAX_SPATIAL_TOKEN_BYTES: usize = 256;
const MAX_PREDICATE_BYTES: usize = 256;
const MAX_UNIT_BYTES: usize = 128;
const MAX_PROPOSER_VERSION_BYTES: usize = 256;

/// Stable failures at the immutable Claim domain seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ClaimError {
    /// A timestamp was outside the Protobuf Timestamp domain.
    InvalidTimestamp,
    /// A world-valid interval was empty or reversed.
    InvalidWorldValidInterval,
    /// A duration was outside the Protobuf Duration domain.
    InvalidDuration,
    /// A scalar string exceeded its byte budget or cannot be stored losslessly.
    ScalarTextTooLarge,
    /// A scalar byte value exceeded its byte budget.
    ScalarBytesTooLarge,
    /// A floating-point scalar was NaN or infinite.
    NonFiniteFloat,
    /// A spatial pose was malformed, non-finite, or over budget.
    InvalidSpatialPose,
    /// A geometry was malformed or non-finite.
    InvalidGeometry,
    /// A structured value was malformed, non-finite, or over budget.
    InvalidStructuredValue,
    /// A Claim-specific identifier was not an RFC 4122-variant `UUIDv7`.
    InvalidUuidV7,
    /// A predicate was empty, malformed, or over budget.
    InvalidPredicate,
    /// A unit was empty, malformed, or over budget.
    InvalidUnit,
    /// A proposer version was empty, malformed, or over budget.
    InvalidProposerVersion,
    /// A visibility group was repeated exactly.
    DuplicateVisibilityGroup,
    /// A visibility-group collection exceeded its bound.
    TooManyVisibilityGroups,
    /// A robot-capability token was empty, malformed, or over budget.
    InvalidCapability,
    /// One structured embodiment requirement exceeded its wire budget.
    EmbodimentRequirementTooLarge,
    /// An embodiment bound attempted to hide an Entity reference.
    InvalidEmbodimentRequirementBound,
    /// An embodiment requirement was repeated exactly.
    DuplicateEmbodimentRequirement,
    /// An embodiment-requirement collection exceeded its count bound.
    TooManyEmbodimentRequirements,
    /// An embodiment-requirement collection exceeded its aggregate wire budget.
    EmbodimentRequirementsTooLarge,
    /// A model-derived Claim attempted to enter a status other than `PROPOSED`.
    ModelClaimMustBeProposed,
}

impl Display for ClaimError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidTimestamp => "claim timestamp is invalid",
            Self::InvalidWorldValidInterval => "claim world-valid interval is invalid",
            Self::InvalidDuration => "claim duration is invalid",
            Self::ScalarTextTooLarge => "claim scalar text is invalid or too large",
            Self::ScalarBytesTooLarge => "claim scalar bytes are too large",
            Self::NonFiniteFloat => "claim floating-point value is not finite",
            Self::InvalidSpatialPose => "claim spatial pose is invalid",
            Self::InvalidGeometry => "claim geometry is invalid",
            Self::InvalidStructuredValue => "claim structured value is invalid",
            Self::InvalidUuidV7 => "claim identifier is not UUIDv7",
            Self::InvalidPredicate => "claim predicate is invalid",
            Self::InvalidUnit => "claim unit is invalid",
            Self::InvalidProposerVersion => "claim proposer version is invalid",
            Self::DuplicateVisibilityGroup => "claim scope repeats a visibility group",
            Self::TooManyVisibilityGroups => "claim scope has too many visibility groups",
            Self::InvalidCapability => "claim embodiment capability is invalid",
            Self::EmbodimentRequirementTooLarge => "claim embodiment requirement is too large",
            Self::InvalidEmbodimentRequirementBound => {
                "claim embodiment bound cannot reference an entity"
            }
            Self::DuplicateEmbodimentRequirement => "claim repeats an embodiment requirement",
            Self::TooManyEmbodimentRequirements => "claim has too many embodiment requirements",
            Self::EmbodimentRequirementsTooLarge => "claim embodiment requirements are too large",
            Self::ModelClaimMustBeProposed => "model-derived claim must be PROPOSED",
        })
    }
}

impl Error for ClaimError {}

/// An exact Protobuf-compatible timestamp retaining seconds and nanoseconds.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ExactTimestamp {
    seconds: i64,
    nanos: u32,
}

impl ExactTimestamp {
    /// Validates a Protobuf Timestamp without reducing it to database precision.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidTimestamp`] outside years 0001 through 9999
    /// or when nanoseconds exceed `999_999_999`.
    pub const fn new(seconds: i64, nanos: u32) -> Result<Self, ClaimError> {
        if seconds < MIN_TIMESTAMP_SECONDS || seconds > MAX_TIMESTAMP_SECONDS || nanos > 999_999_999
        {
            Err(ClaimError::InvalidTimestamp)
        } else {
            Ok(Self { seconds, nanos })
        }
    }

    /// Whole seconds since the Unix epoch.
    #[must_use]
    pub const fn seconds(self) -> i64 {
        self.seconds
    }

    /// Nanosecond fraction in `[0, 999_999_999]`.
    #[must_use]
    pub const fn nanos(self) -> u32 {
        self.nanos
    }
}

/// A finite-start half-open world-valid interval `[start, end)`.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct WorldValidInterval {
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
}

impl WorldValidInterval {
    /// Builds an open-ended or strictly ordered half-open interval.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidWorldValidInterval`] when `end <= start`.
    pub fn new(start: ExactTimestamp, end: Option<ExactTimestamp>) -> Result<Self, ClaimError> {
        if let Some(end) = end {
            if timestamp_key(end) <= timestamp_key(start) {
                return Err(ClaimError::InvalidWorldValidInterval);
            }
        }
        Ok(Self { start, end })
    }

    /// Inclusive world-valid start.
    #[must_use]
    pub const fn start(self) -> ExactTimestamp {
        self.start
    }

    /// Exclusive world-valid end, or `None` for an open interval.
    #[must_use]
    pub const fn end(self) -> Option<ExactTimestamp> {
        self.end
    }

    /// Whether the timestamp lies within `[start, end)`.
    #[must_use]
    pub fn contains(self, timestamp: ExactTimestamp) -> bool {
        timestamp_key(timestamp) >= timestamp_key(self.start)
            && match self.end {
                Some(end) => timestamp_key(timestamp) < timestamp_key(end),
                None => true,
            }
    }
}

const fn timestamp_key(timestamp: ExactTimestamp) -> (i64, u32) {
    (timestamp.seconds, timestamp.nanos)
}

/// An exact Protobuf-compatible duration retaining seconds and nanoseconds.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ExactDuration {
    seconds: i64,
    nanos: i32,
}

impl ExactDuration {
    /// Validates the Protobuf Duration range and sign-coherence rule.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidDuration`] when the value is outside
    /// approximately +/-10,000 years, nanoseconds exceed their range, or the
    /// seconds and nanoseconds signs disagree.
    pub const fn new(seconds: i64, nanos: i32) -> Result<Self, ClaimError> {
        if seconds < -MAX_DURATION_SECONDS
            || seconds > MAX_DURATION_SECONDS
            || nanos < -999_999_999
            || nanos > 999_999_999
            || (seconds > 0 && nanos < 0)
            || (seconds < 0 && nanos > 0)
        {
            Err(ClaimError::InvalidDuration)
        } else {
            Ok(Self { seconds, nanos })
        }
    }

    /// Whole seconds.
    #[must_use]
    pub const fn seconds(self) -> i64 {
        self.seconds
    }

    /// Signed nanosecond remainder.
    #[must_use]
    pub const fn nanos(self) -> i32 {
        self.nanos
    }
}

/// A finite IEEE-754 value retaining its exact bit representation.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FiniteFloat(u64);

impl Debug for FiniteFloat {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("FiniteFloat([REDACTED])")
    }
}

impl FiniteFloat {
    /// Retains a finite value, including the distinction between `0.0` and `-0.0`.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::NonFiniteFloat`] for NaN or infinity.
    pub fn new(value: f64) -> Result<Self, ClaimError> {
        if value.is_finite() {
            Ok(Self(value.to_bits()))
        } else {
            Err(ClaimError::NonFiniteFloat)
        }
    }

    /// Exact retained floating-point value.
    #[must_use]
    pub const fn get(self) -> f64 {
        f64::from_bits(self.0)
    }

    /// Exact retained IEEE-754 bits.
    #[must_use]
    pub const fn to_bits(self) -> u64 {
        self.0
    }
}

/// A bounded UTF-8 scalar string.
#[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ScalarText(String);

impl Debug for ScalarText {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ScalarText")
            .field(&format_args!("[REDACTED; {} bytes]", self.0.len()))
            .finish()
    }
}

impl ScalarText {
    /// Retains an empty or non-empty scalar string within its storage budget.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::ScalarTextTooLarge`] for an over-budget value or
    /// an embedded NUL that `PostgreSQL` text cannot retain.
    pub fn new(value: impl Into<String>) -> Result<Self, ClaimError> {
        let value = value.into();
        if value.len() > MAX_SCALAR_TEXT_BYTES || value.contains('\0') {
            Err(ClaimError::ScalarTextTooLarge)
        } else {
            Ok(Self(value))
        }
    }

    /// Exact retained UTF-8 text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A bounded opaque scalar byte value.
#[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ScalarBytes(Vec<u8>);

impl Debug for ScalarBytes {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ScalarBytes")
            .field(&format_args!("[REDACTED; {} bytes]", self.0.len()))
            .finish()
    }
}

impl ScalarBytes {
    /// Retains empty or non-empty opaque bytes within their storage budget.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::ScalarBytesTooLarge`] for an over-budget value.
    pub fn new(value: Vec<u8>) -> Result<Self, ClaimError> {
        if value.len() > MAX_SCALAR_BYTES {
            Err(ClaimError::ScalarBytesTooLarge)
        } else {
            Ok(Self(value))
        }
    }

    /// Exact retained bytes.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }
}

/// A bounded, finite `google.protobuf.Struct` value.
#[derive(Clone, PartialEq)]
pub struct StructuredValue(Struct);

impl Debug for StructuredValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("StructuredValue([REDACTED])")
    }
}

impl StructuredValue {
    /// Validates recursive shape, finite numbers, and resource bounds.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidStructuredValue`] for missing value kinds,
    /// non-finite numbers, embedded NULs, excessive depth/nodes, or encoded size.
    pub fn new(value: Struct) -> Result<Self, ClaimError> {
        let mut nodes = 0_usize;
        if let Err(error) = validate_struct(&value, 1, &mut nodes) {
            drop_struct_iteratively(value);
            return Err(error);
        }
        if value.encoded_len() > MAX_STRUCTURED_VALUE_BYTES {
            return Err(ClaimError::InvalidStructuredValue);
        }
        Ok(Self(value))
    }

    /// An empty valid structured value for absent extension metadata.
    #[must_use]
    pub fn empty() -> Self {
        Self(Struct::default())
    }

    /// Exact retained structure.
    #[must_use]
    pub const fn as_struct(&self) -> &Struct {
        &self.0
    }
}

fn validate_struct(value: &Struct, depth: usize, nodes: &mut usize) -> Result<(), ClaimError> {
    if depth > MAX_STRUCTURED_VALUE_DEPTH {
        return Err(ClaimError::InvalidStructuredValue);
    }
    for (key, child) in &value.fields {
        if key.contains('\0') {
            return Err(ClaimError::InvalidStructuredValue);
        }
        *nodes += 1;
        if *nodes > MAX_STRUCTURED_VALUE_NODES {
            return Err(ClaimError::InvalidStructuredValue);
        }
        validate_struct_value(child, depth, nodes)?;
    }
    Ok(())
}

fn validate_struct_value(value: &Value, depth: usize, nodes: &mut usize) -> Result<(), ClaimError> {
    match value.kind.as_ref() {
        None => Err(ClaimError::InvalidStructuredValue),
        Some(Kind::NullValue(value)) if *value != 0 => Err(ClaimError::InvalidStructuredValue),
        Some(Kind::NumberValue(value)) if !value.is_finite() => {
            Err(ClaimError::InvalidStructuredValue)
        }
        Some(Kind::StringValue(value)) if value.contains('\0') => {
            Err(ClaimError::InvalidStructuredValue)
        }
        Some(Kind::StructValue(value)) => validate_struct(value, depth + 1, nodes),
        Some(Kind::ListValue(value)) => {
            if depth + 1 > MAX_STRUCTURED_VALUE_DEPTH {
                return Err(ClaimError::InvalidStructuredValue);
            }
            for child in &value.values {
                *nodes += 1;
                if *nodes > MAX_STRUCTURED_VALUE_NODES {
                    return Err(ClaimError::InvalidStructuredValue);
                }
                validate_struct_value(child, depth + 1, nodes)?;
            }
            Ok(())
        }
        Some(_) => Ok(()),
    }
}

fn drop_struct_iteratively(value: Struct) {
    let mut pending = value.fields.into_values().collect::<Vec<_>>();
    while let Some(mut value) = pending.pop() {
        match value.kind.take() {
            Some(Kind::StructValue(value)) => pending.extend(value.fields.into_values()),
            Some(Kind::ListValue(value)) => pending.extend(value.values),
            Some(_) | None => {}
        }
    }
}

/// A bounded finite pose in one explicitly named coordinate frame.
#[derive(Clone, Eq, PartialEq)]
pub struct SpatialPoseValue {
    coordinate_frame: String,
    position_m: [FiniteFloat; 3],
    orientation_xyzw: [FiniteFloat; 4],
    covariance: Vec<FiniteFloat>,
    transform_version: String,
}

impl SpatialPoseValue {
    /// Validates one spatial pose without inventing quaternion/covariance semantics.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidSpatialPose`] for invalid frame/version
    /// tokens, non-finite values, or an over-budget covariance vector.
    pub fn new(
        coordinate_frame: impl Into<String>,
        position_m: [f64; 3],
        orientation_xyzw: [f64; 4],
        covariance: Vec<f64>,
        transform_version: impl Into<String>,
    ) -> Result<Self, ClaimError> {
        let coordinate_frame = coordinate_frame.into();
        let transform_version = transform_version.into();
        if !valid_spatial_token(&coordinate_frame)
            || !valid_spatial_token(&transform_version)
            || covariance.len() > MAX_SPATIAL_COVARIANCE_VALUES
        {
            return Err(ClaimError::InvalidSpatialPose);
        }
        let position_m = finite3(position_m).map_err(|_| ClaimError::InvalidSpatialPose)?;
        let orientation_xyzw =
            finite4(orientation_xyzw).map_err(|_| ClaimError::InvalidSpatialPose)?;
        let covariance = covariance
            .into_iter()
            .map(FiniteFloat::new)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| ClaimError::InvalidSpatialPose)?;
        Ok(Self {
            coordinate_frame,
            position_m,
            orientation_xyzw,
            covariance,
            transform_version,
        })
    }

    /// Exact coordinate-frame token.
    #[must_use]
    pub fn coordinate_frame(&self) -> &str {
        &self.coordinate_frame
    }

    /// Position in metres.
    #[must_use]
    pub fn position_m(&self) -> [f64; 3] {
        self.position_m.map(FiniteFloat::get)
    }

    /// Quaternion in `(x, y, z, w)` field order.
    #[must_use]
    pub fn orientation_xyzw(&self) -> [f64; 4] {
        self.orientation_xyzw.map(FiniteFloat::get)
    }

    /// Finite covariance values in exact caller order.
    #[must_use]
    pub fn covariance(&self) -> impl ExactSizeIterator<Item = f64> + '_ {
        self.covariance.iter().copied().map(FiniteFloat::get)
    }

    /// Exact transform-version token.
    #[must_use]
    pub fn transform_version(&self) -> &str {
        &self.transform_version
    }
}

fn valid_spatial_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_SPATIAL_TOKEN_BYTES
        && value.trim() == value
        && !value.chars().any(char::is_control)
        && !value.contains('\0')
}

fn finite3(values: [f64; 3]) -> Result<[FiniteFloat; 3], ClaimError> {
    Ok([
        FiniteFloat::new(values[0])?,
        FiniteFloat::new(values[1])?,
        FiniteFloat::new(values[2])?,
    ])
}

fn finite4(values: [f64; 4]) -> Result<[FiniteFloat; 4], ClaimError> {
    Ok([
        FiniteFloat::new(values[0])?,
        FiniteFloat::new(values[1])?,
        FiniteFloat::new(values[2])?,
        FiniteFloat::new(values[3])?,
    ])
}

/// A finite image-space rectangle.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Region2DValue {
    x: FiniteFloat,
    y: FiniteFloat,
    width: FiniteFloat,
    height: FiniteFloat,
}

impl Region2DValue {
    /// Validates finite coordinates and nonnegative dimensions.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidGeometry`] for a non-finite value or a
    /// negative width/height.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Result<Self, ClaimError> {
        if width < 0.0 || height < 0.0 {
            return Err(ClaimError::InvalidGeometry);
        }
        Ok(Self {
            x: FiniteFloat::new(x).map_err(|_| ClaimError::InvalidGeometry)?,
            y: FiniteFloat::new(y).map_err(|_| ClaimError::InvalidGeometry)?,
            width: FiniteFloat::new(width).map_err(|_| ClaimError::InvalidGeometry)?,
            height: FiniteFloat::new(height).map_err(|_| ClaimError::InvalidGeometry)?,
        })
    }

    /// `(x, y, width, height)` in exact field order.
    #[must_use]
    pub fn values(self) -> [f64; 4] {
        [
            self.x.get(),
            self.y.get(),
            self.width.get(),
            self.height.get(),
        ]
    }
}

/// A finite axis-aligned metric volume in one coordinate frame.
#[derive(Clone, Eq, PartialEq)]
pub struct Region3DValue {
    coordinate_frame: String,
    minimum_m: [FiniteFloat; 3],
    maximum_m: [FiniteFloat; 3],
}

impl Region3DValue {
    /// Validates an explicitly framed, ordered metric volume.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimError::InvalidGeometry`] for invalid frame, non-finite,
    /// or reversed bounds.
    pub fn new(
        coordinate_frame: impl Into<String>,
        minimum_m: [f64; 3],
        maximum_m: [f64; 3],
    ) -> Result<Self, ClaimError> {
        let coordinate_frame = coordinate_frame.into();
        if !valid_spatial_token(&coordinate_frame)
            || minimum_m
                .iter()
                .zip(maximum_m)
                .any(|(minimum, maximum)| minimum > &maximum)
        {
            return Err(ClaimError::InvalidGeometry);
        }
        Ok(Self {
            coordinate_frame,
            minimum_m: finite3(minimum_m).map_err(|_| ClaimError::InvalidGeometry)?,
            maximum_m: finite3(maximum_m).map_err(|_| ClaimError::InvalidGeometry)?,
        })
    }

    /// Exact coordinate-frame token.
    #[must_use]
    pub fn coordinate_frame(&self) -> &str {
        &self.coordinate_frame
    }

    /// Minimum metric corner.
    #[must_use]
    pub fn minimum_m(&self) -> [f64; 3] {
        self.minimum_m.map(FiniteFloat::get)
    }

    /// Maximum metric corner.
    #[must_use]
    pub fn maximum_m(&self) -> [f64; 3] {
        self.maximum_m.map(FiniteFloat::get)
    }
}

/// Typed geometry arms currently carried by the Draft EMP contract.
#[derive(Clone, Eq, PartialEq)]
pub enum GeometryValue {
    /// Image-space rectangle.
    Region2D(Region2DValue),
    /// Framed metric volume.
    Region3D(Region3DValue),
}

/// Stable scalar-value discriminants.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ScalarKind {
    Entity,
    String,
    Integer,
    Float,
    Boolean,
    Timestamp,
    Duration,
    SpatialPose,
    Json,
    Bytes,
    Geometry,
}

/// Exactly one typed value arm for an immutable Claim proposition.
#[derive(Clone, PartialEq)]
pub enum ScalarValue {
    Entity(EntityId),
    String(ScalarText),
    Integer(i64),
    Float(FiniteFloat),
    Boolean(bool),
    Timestamp(ExactTimestamp),
    Duration(ExactDuration),
    SpatialPose(SpatialPoseValue),
    Json(StructuredValue),
    Bytes(ScalarBytes),
    Geometry(GeometryValue),
}

impl ScalarValue {
    /// Returns the retained typed arm without inspecting its content.
    #[must_use]
    pub const fn kind(&self) -> ScalarKind {
        match self {
            Self::Entity(_) => ScalarKind::Entity,
            Self::String(_) => ScalarKind::String,
            Self::Integer(_) => ScalarKind::Integer,
            Self::Float(_) => ScalarKind::Float,
            Self::Boolean(_) => ScalarKind::Boolean,
            Self::Timestamp(_) => ScalarKind::Timestamp,
            Self::Duration(_) => ScalarKind::Duration,
            Self::SpatialPose(_) => ScalarKind::SpatialPose,
            Self::Json(_) => ScalarKind::Json,
            Self::Bytes(_) => ScalarKind::Bytes,
            Self::Geometry(_) => ScalarKind::Geometry,
        }
    }

    /// Encodes the exact typed value under the pinned Draft EMP Protobuf schema.
    ///
    /// This representation is deterministic for these validated values and the
    /// repository's pinned `prost` version. It is not a released EMP wire promise.
    #[must_use]
    pub fn draft_protobuf_bytes(&self) -> Vec<u8> {
        self.to_draft_proto().encode_to_vec()
    }

    /// SHA-256 of [`Self::draft_protobuf_bytes`].
    #[must_use]
    pub fn sha256(&self) -> Sha256Digest {
        Sha256Digest::digest(&self.draft_protobuf_bytes())
    }

    fn to_draft_proto(&self) -> crate::proto::ScalarValue {
        use crate::proto::scalar_value::Value as ProtoValue;

        let value = match self {
            Self::Entity(value) => ProtoValue::EntityId(value.as_bytes().to_vec()),
            Self::String(value) => ProtoValue::StringValue(value.as_str().to_owned()),
            Self::Integer(value) => ProtoValue::IntegerValue(*value),
            Self::Float(value) => ProtoValue::FloatValue(value.get()),
            Self::Boolean(value) => ProtoValue::BooleanValue(*value),
            Self::Timestamp(value) => ProtoValue::TimestampValue(prost_types::Timestamp {
                seconds: value.seconds(),
                nanos: i32::try_from(value.nanos()).unwrap_or(i32::MAX),
            }),
            Self::Duration(value) => ProtoValue::DurationValue(prost_types::Duration {
                seconds: value.seconds(),
                nanos: value.nanos(),
            }),
            Self::SpatialPose(value) => {
                let position = value.position_m();
                let orientation = value.orientation_xyzw();
                ProtoValue::SpatialPoseValue(crate::proto::SpatialPose {
                    coordinate_frame: value.coordinate_frame().to_owned(),
                    position_x_m: position[0],
                    position_y_m: position[1],
                    position_z_m: position[2],
                    orientation_x: orientation[0],
                    orientation_y: orientation[1],
                    orientation_z: orientation[2],
                    orientation_w: orientation[3],
                    covariance: value.covariance().collect(),
                    transform_version: value.transform_version().to_owned(),
                })
            }
            Self::Json(value) => ProtoValue::JsonValue(value.as_struct().clone()),
            Self::Bytes(value) => ProtoValue::BytesValue(value.as_slice().to_vec()),
            Self::Geometry(value) => ProtoValue::GeometryValue(value.to_draft_proto()),
        };
        crate::proto::ScalarValue { value: Some(value) }
    }
}

impl GeometryValue {
    fn to_draft_proto(&self) -> crate::proto::Geometry {
        use crate::proto::geometry::Shape;

        let shape = match self {
            Self::Region2D(value) => {
                let [x, y, width, height] = value.values();
                Shape::Region2d(crate::proto::Region2D {
                    x,
                    y,
                    width,
                    height,
                })
            }
            Self::Region3D(value) => {
                let minimum = value.minimum_m();
                let maximum = value.maximum_m();
                Shape::Region3d(crate::proto::Region3D {
                    coordinate_frame: value.coordinate_frame().to_owned(),
                    min_x_m: minimum[0],
                    min_y_m: minimum[1],
                    min_z_m: minimum[2],
                    max_x_m: maximum[0],
                    max_y_m: maximum[1],
                    max_z_m: maximum[2],
                })
            }
        };
        crate::proto::Geometry { shape: Some(shape) }
    }
}

/// A SHA-256 digest retained as exactly 32 bytes.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Sha256Digest([u8; 32]);

impl Debug for Sha256Digest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Sha256Digest([REDACTED])")
    }
}

impl Sha256Digest {
    /// Retains an already validated 32-byte digest.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Computes SHA-256 over exact input bytes.
    #[must_use]
    pub fn digest(bytes: &[u8]) -> Self {
        let output = Sha256::digest(bytes);
        let mut digest = [0_u8; 32];
        digest.copy_from_slice(&output);
        Self(digest)
    }

    /// Returns the exact retained digest bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Consumes the digest and returns its exact bytes.
    #[must_use]
    pub const fn into_bytes(self) -> [u8; 32] {
        self.0
    }
}

macro_rules! claim_uuid_v7_id {
    ($name:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name([u8; 16]);

        impl Debug for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
                formatter.write_str(concat!(stringify!($name), "([REDACTED])"))
            }
        }

        impl $name {
            /// Validates and retains an RFC 4122-variant `UUIDv7`.
            ///
            /// # Errors
            ///
            /// Returns [`ClaimError::InvalidUuidV7`] for any other layout.
            pub const fn from_bytes(bytes: [u8; 16]) -> Result<Self, ClaimError> {
                if bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2 {
                    Ok(Self(bytes))
                } else {
                    Err(ClaimError::InvalidUuidV7)
                }
            }

            /// Returns the exact UUID bytes.
            #[must_use]
            pub const fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }

            /// Consumes the identifier and returns its exact bytes.
            #[must_use]
            pub const fn into_bytes(self) -> [u8; 16] {
                self.0
            }
        }
    };
}

claim_uuid_v7_id!(
    ScopeId,
    "A validated tenant or optional Scope-dimension identity."
);
claim_uuid_v7_id!(ModelId, "A validated model-manifest identity.");
claim_uuid_v7_id!(AuthorityId, "A validated authority-record identity.");

macro_rules! bounded_claim_token {
    ($name:ident, $maximum:expr, $error:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(String);

        impl Debug for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
                formatter.write_str(concat!(stringify!($name), "([REDACTED])"))
            }
        }

        impl $name {
            /// Retains one exact, non-empty ASCII-graphic token.
            ///
            /// # Errors
            ///
            /// Rejects empty, non-graphic, or over-budget input.
            pub fn new(value: impl Into<String>) -> Result<Self, ClaimError> {
                let value = value.into();
                if value.is_empty()
                    || value.len() > $maximum
                    || !value.as_bytes().iter().all(u8::is_ascii_graphic)
                {
                    Err(ClaimError::$error)
                } else {
                    Ok(Self(value))
                }
            }

            /// Returns the exact retained token.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

bounded_claim_token!(
    Predicate,
    MAX_PREDICATE_BYTES,
    InvalidPredicate,
    "A bounded exact namespaced Claim predicate."
);
bounded_claim_token!(
    Unit,
    MAX_UNIT_BYTES,
    InvalidUnit,
    "A bounded exact Claim unit."
);
bounded_claim_token!(
    ProposerVersion,
    MAX_PROPOSER_VERSION_BYTES,
    InvalidProposerVersion,
    "A bounded exact proposer or model version."
);
bounded_claim_token!(
    Capability,
    MAX_CAPABILITY_BYTES,
    InvalidCapability,
    "A bounded exact robot-capability token."
);

/// Optional Scope dimensions plus the required tenant boundary.
#[derive(Clone, Copy, Eq, PartialEq)]
#[allow(
    clippy::struct_field_names,
    reason = "the `_id` suffix preserves the Draft EMP Scope field names"
)]
pub struct ScopeDimensions {
    tenant_id: ScopeId,
    organization_id: Option<ScopeId>,
    household_id: Option<ScopeId>,
    user_id: Option<ScopeId>,
    robot_id: Option<ScopeId>,
    task_id: Option<ScopeId>,
}

impl ScopeDimensions {
    /// Retains exact validated scope identities without adding wildcard semantics.
    #[must_use]
    pub const fn new(
        tenant_id: ScopeId,
        organization_id: Option<ScopeId>,
        household_id: Option<ScopeId>,
        user_id: Option<ScopeId>,
        robot_id: Option<ScopeId>,
        task_id: Option<ScopeId>,
    ) -> Self {
        Self {
            tenant_id,
            organization_id,
            household_id,
            user_id,
            robot_id,
            task_id,
        }
    }

    #[must_use]
    pub const fn tenant_id(self) -> ScopeId {
        self.tenant_id
    }

    #[must_use]
    pub const fn organization_id(self) -> Option<ScopeId> {
        self.organization_id
    }

    #[must_use]
    pub const fn household_id(self) -> Option<ScopeId> {
        self.household_id
    }

    #[must_use]
    pub const fn user_id(self) -> Option<ScopeId> {
        self.user_id
    }

    #[must_use]
    pub const fn robot_id(self) -> Option<ScopeId> {
        self.robot_id
    }

    #[must_use]
    pub const fn task_id(self) -> Option<ScopeId> {
        self.task_id
    }
}

/// Closed privacy classes from the Draft EMP contract.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PrivacyClass {
    Public,
    SiteInternal,
    Personal,
    SensitivePersonal,
    RestrictedOperational,
    SafetyCritical,
}

impl PrivacyClass {
    /// Exact database spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "PUBLIC",
            Self::SiteInternal => "SITE_INTERNAL",
            Self::Personal => "PERSONAL",
            Self::SensitivePersonal => "SENSITIVE_PERSONAL",
            Self::RestrictedOperational => "RESTRICTED_OPERATIONAL",
            Self::SafetyCritical => "SAFETY_CRITICAL",
        }
    }
}

/// One-purpose query and privacy boundary for a Claim.
#[derive(Clone, Eq, PartialEq)]
pub struct ClaimScope {
    site_id: SiteId,
    dimensions: ScopeDimensions,
    purpose: ScopeValue,
    valid_time: Option<WorldValidInterval>,
    visibility_groups: Vec<ScopeValue>,
    privacy: PrivacyClass,
}

impl ClaimScope {
    /// Retains one exact purpose and a bounded unique visibility-group list.
    ///
    /// # Errors
    ///
    /// Rejects too many or exactly repeated visibility groups.
    pub fn new(
        site_id: SiteId,
        dimensions: ScopeDimensions,
        purpose: ScopeValue,
        valid_time: Option<WorldValidInterval>,
        visibility_groups: Vec<ScopeValue>,
        privacy: PrivacyClass,
    ) -> Result<Self, ClaimError> {
        if visibility_groups.len() > MAX_VISIBILITY_GROUPS {
            return Err(ClaimError::TooManyVisibilityGroups);
        }
        let mut unique = BTreeSet::new();
        if visibility_groups
            .iter()
            .any(|value| !unique.insert(value.as_str()))
        {
            return Err(ClaimError::DuplicateVisibilityGroup);
        }
        Ok(Self {
            site_id,
            dimensions,
            purpose,
            valid_time,
            visibility_groups,
            privacy,
        })
    }

    #[must_use]
    pub const fn tenant_id(&self) -> ScopeId {
        self.dimensions.tenant_id()
    }

    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    #[must_use]
    pub const fn dimensions(&self) -> ScopeDimensions {
        self.dimensions
    }

    #[must_use]
    pub const fn purpose(&self) -> &ScopeValue {
        &self.purpose
    }

    #[must_use]
    pub const fn valid_time(&self) -> Option<WorldValidInterval> {
        self.valid_time
    }

    #[must_use]
    pub fn visibility_groups(&self) -> impl ExactSizeIterator<Item = &ScopeValue> {
        self.visibility_groups.iter()
    }

    #[must_use]
    pub const fn privacy(&self) -> PrivacyClass {
        self.privacy
    }
}

/// Typed provenance required for a model-derived Claim.
#[derive(Clone, Eq, PartialEq)]
pub struct ModelProvenance {
    model_id: ModelId,
    model_version: ProposerVersion,
    content_hash: Sha256Digest,
    input_hash: Sha256Digest,
    prompt_hash: Sha256Digest,
}

impl ModelProvenance {
    #[must_use]
    pub const fn new(
        model_id: ModelId,
        model_version: ProposerVersion,
        content_hash: Sha256Digest,
        input_hash: Sha256Digest,
        prompt_hash: Sha256Digest,
    ) -> Self {
        Self {
            model_id,
            model_version,
            content_hash,
            input_hash,
            prompt_hash,
        }
    }

    #[must_use]
    pub const fn model_id(&self) -> ModelId {
        self.model_id
    }

    #[must_use]
    pub const fn model_version(&self) -> &ProposerVersion {
        &self.model_version
    }

    /// Exact SHA-256 of the identified model artifact version.
    #[must_use]
    pub const fn content_hash(&self) -> Sha256Digest {
        self.content_hash
    }

    #[must_use]
    pub const fn input_hash(&self) -> Sha256Digest {
        self.input_hash
    }

    #[must_use]
    pub const fn prompt_hash(&self) -> Sha256Digest {
        self.prompt_hash
    }
}

/// Closed proposer kinds from the Draft EMP contract.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum ProposerType {
    Human,
    Robot,
    Model,
    Service,
    ExternalSystem,
}

impl ProposerType {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Human => "HUMAN",
            Self::Robot => "ROBOT",
            Self::Model => "MODEL",
            Self::Service => "SERVICE",
            Self::ExternalSystem => "EXTERNAL_SYSTEM",
        }
    }
}

/// Exact proposer identity and version provenance.
#[derive(Clone, Eq, PartialEq)]
pub enum Proposer {
    Human(ProposerVersion),
    Robot(ProposerVersion),
    Model(ModelProvenance),
    Service(ProposerVersion),
    ExternalSystem(ProposerVersion),
}

impl Proposer {
    #[must_use]
    pub const fn proposer_type(&self) -> ProposerType {
        match self {
            Self::Human(_) => ProposerType::Human,
            Self::Robot(_) => ProposerType::Robot,
            Self::Model(_) => ProposerType::Model,
            Self::Service(_) => ProposerType::Service,
            Self::ExternalSystem(_) => ProposerType::ExternalSystem,
        }
    }

    #[must_use]
    pub const fn version(&self) -> &ProposerVersion {
        match self {
            Self::Human(value)
            | Self::Robot(value)
            | Self::Service(value)
            | Self::ExternalSystem(value) => value,
            Self::Model(value) => value.model_version(),
        }
    }

    #[must_use]
    pub const fn model(&self) -> Option<&ModelProvenance> {
        match self {
            Self::Model(value) => Some(value),
            Self::Human(_) | Self::Robot(_) | Self::Service(_) | Self::ExternalSystem(_) => None,
        }
    }
}

/// Required Event, actor, and proposer provenance for one Claim.
#[derive(Clone, Eq, PartialEq)]
pub struct ClaimProvenance {
    source_event_id: EventId,
    proposed_by_actor_id: ActorId,
    proposer: Proposer,
}

impl ClaimProvenance {
    #[must_use]
    pub const fn new(
        source_event_id: EventId,
        proposed_by_actor_id: ActorId,
        proposer: Proposer,
    ) -> Self {
        Self {
            source_event_id,
            proposed_by_actor_id,
            proposer,
        }
    }

    #[must_use]
    pub const fn source_event_id(&self) -> EventId {
        self.source_event_id
    }

    #[must_use]
    pub const fn proposed_by_actor_id(&self) -> ActorId {
        self.proposed_by_actor_id
    }

    #[must_use]
    pub const fn proposer(&self) -> &Proposer {
        &self.proposer
    }
}

/// One retained Skill IR-shaped robot-capability requirement.
#[derive(Clone, PartialEq)]
pub struct EmbodimentRequirement {
    capability: Capability,
    minimum: Option<ScalarValue>,
    maximum: Option<ScalarValue>,
    unit: Option<Unit>,
}

impl EmbodimentRequirement {
    /// Retains fields without evaluating robot compatibility or numeric order.
    ///
    /// # Errors
    ///
    /// Rejects a requirement whose deterministic Draft Protobuf exceeds its
    /// per-item budget, including two maximum-sized scalar bounds.
    pub fn new(
        capability: Capability,
        minimum: Option<ScalarValue>,
        maximum: Option<ScalarValue>,
        unit: Option<Unit>,
    ) -> Result<Self, ClaimError> {
        if matches!(minimum.as_ref(), Some(ScalarValue::Entity(_)))
            || matches!(maximum.as_ref(), Some(ScalarValue::Entity(_)))
        {
            return Err(ClaimError::InvalidEmbodimentRequirementBound);
        }
        let value = Self {
            capability,
            minimum,
            maximum,
            unit,
        };
        if value.draft_protobuf_bytes().len() > MAX_EMBODIMENT_REQUIREMENT_BYTES {
            Err(ClaimError::EmbodimentRequirementTooLarge)
        } else {
            Ok(value)
        }
    }

    #[must_use]
    pub const fn capability(&self) -> &Capability {
        &self.capability
    }

    #[must_use]
    pub const fn minimum(&self) -> Option<&ScalarValue> {
        self.minimum.as_ref()
    }

    #[must_use]
    pub const fn maximum(&self) -> Option<&ScalarValue> {
        self.maximum.as_ref()
    }

    #[must_use]
    pub const fn unit(&self) -> Option<&Unit> {
        self.unit.as_ref()
    }

    /// Deterministic bytes under the pinned Draft Skill IR Protobuf schema.
    #[must_use]
    pub fn draft_protobuf_bytes(&self) -> Vec<u8> {
        self.to_draft_proto().encode_to_vec()
    }

    fn to_draft_proto(&self) -> crate::proto::EmbodimentRequirement {
        crate::proto::EmbodimentRequirement {
            capability: self.capability.as_str().to_owned(),
            minimum: self.minimum.as_ref().map(ScalarValue::to_draft_proto),
            maximum: self.maximum.as_ref().map(ScalarValue::to_draft_proto),
            unit: self
                .unit
                .as_ref()
                .map_or_else(String::new, |value| value.as_str().to_owned()),
        }
    }
}

/// Ordered conjunctive embodiment requirements; an empty set is portable.
#[derive(Clone, PartialEq)]
pub struct EmbodimentConstraints(Vec<EmbodimentRequirement>);

impl EmbodimentConstraints {
    /// Retains bounded exact requirements in caller order without evaluation.
    ///
    /// # Errors
    ///
    /// Rejects excessive count/aggregate wire size or exact duplicate wires.
    pub fn new(values: Vec<EmbodimentRequirement>) -> Result<Self, ClaimError> {
        if values.len() > MAX_EMBODIMENT_REQUIREMENTS {
            return Err(ClaimError::TooManyEmbodimentRequirements);
        }
        let mut unique = BTreeSet::new();
        let mut total_bytes = 0_usize;
        for value in &values {
            let wire = value.draft_protobuf_bytes();
            total_bytes = total_bytes
                .checked_add(wire.len())
                .ok_or(ClaimError::EmbodimentRequirementsTooLarge)?;
            if total_bytes > MAX_EMBODIMENT_REQUIREMENTS_BYTES {
                return Err(ClaimError::EmbodimentRequirementsTooLarge);
            }
            if !unique.insert(wire) {
                return Err(ClaimError::DuplicateEmbodimentRequirement);
            }
        }
        Ok(Self(values))
    }

    /// Empty means portable across embodiments; no matching is implied here.
    #[must_use]
    pub const fn is_portable(&self) -> bool {
        self.0.is_empty()
    }

    /// Exact conjunctive requirements in caller order.
    #[must_use]
    pub fn requirements(&self) -> impl ExactSizeIterator<Item = &EmbodimentRequirement> {
        self.0.iter()
    }
}

/// An observed authority-epoch receipt; it never grants authority by itself.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AuthorityEpoch(u64);

impl AuthorityEpoch {
    /// Retains an epoch receipt. Zero is a valid observed epoch.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Historical authority identity and epoch receipt; never an authority grant.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AuthorityReceipt {
    authority_id: AuthorityId,
    epoch: AuthorityEpoch,
}

impl AuthorityReceipt {
    #[must_use]
    pub const fn new(authority_id: AuthorityId, epoch: AuthorityEpoch) -> Self {
        Self {
            authority_id,
            epoch,
        }
    }

    #[must_use]
    pub const fn authority_id(self) -> AuthorityId {
        self.authority_id
    }

    #[must_use]
    pub const fn epoch(self) -> AuthorityEpoch {
        self.epoch
    }
}

/// Closed immutable Claim lifecycle statuses from the Draft EMP contract.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ClaimStatus {
    Raw,
    Proposed,
    Provisional,
    Corroborated,
    Disputed,
    Rejected,
    Stale,
    Superseded,
    Redacted,
}

impl ClaimStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Raw => "RAW",
            Self::Proposed => "PROPOSED",
            Self::Provisional => "PROVISIONAL",
            Self::Corroborated => "CORROBORATED",
            Self::Disputed => "DISPUTED",
            Self::Rejected => "REJECTED",
            Self::Stale => "STALE",
            Self::Superseded => "SUPERSEDED",
            Self::Redacted => "REDACTED",
        }
    }
}

/// Subject-predicate-value tuple asserted by one immutable Claim.
#[derive(Clone, PartialEq)]
pub struct ClaimProposition {
    subject: EntityId,
    predicate: Predicate,
    value: ScalarValue,
    unit: Option<Unit>,
}

impl ClaimProposition {
    #[must_use]
    pub const fn new(
        subject: EntityId,
        predicate: Predicate,
        value: ScalarValue,
        unit: Option<Unit>,
    ) -> Self {
        Self {
            subject,
            predicate,
            value,
            unit,
        }
    }

    #[must_use]
    pub const fn subject(&self) -> EntityId {
        self.subject
    }

    #[must_use]
    pub const fn predicate(&self) -> &Predicate {
        &self.predicate
    }

    #[must_use]
    pub const fn value(&self) -> &ScalarValue {
        &self.value
    }

    #[must_use]
    pub const fn unit(&self) -> Option<&Unit> {
        self.unit.as_ref()
    }
}

/// Recorder-supplied system record time, distinct from world-valid time.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct RecordedTime(ExactTimestamp);

impl RecordedTime {
    #[must_use]
    pub const fn new(timestamp: ExactTimestamp) -> Self {
        Self(timestamp)
    }

    #[must_use]
    pub const fn timestamp(self) -> ExactTimestamp {
        self.0
    }
}

/// Validated append content before the recorder supplies system record time.
#[derive(Clone, PartialEq)]
pub struct NewClaim {
    claim_id: ClaimId,
    proposition: ClaimProposition,
    valid_time: WorldValidInterval,
    provenance: ClaimProvenance,
    scope: ClaimScope,
    embodiment_constraints: EmbodimentConstraints,
    authority_receipt: Option<AuthorityReceipt>,
    initial_confidence: Probability,
    status: ClaimStatus,
    metadata: StructuredValue,
}

impl NewClaim {
    /// Builds immutable append content and enforces proposal isolation.
    ///
    /// # Errors
    ///
    /// A model-derived Claim can enter only the `PROPOSED` state.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        claim_id: ClaimId,
        proposition: ClaimProposition,
        valid_time: WorldValidInterval,
        provenance: ClaimProvenance,
        scope: ClaimScope,
        embodiment_constraints: EmbodimentConstraints,
        authority_receipt: Option<AuthorityReceipt>,
        initial_confidence: Probability,
        status: ClaimStatus,
        metadata: StructuredValue,
    ) -> Result<Self, ClaimError> {
        if provenance.proposer().model().is_some() && status != ClaimStatus::Proposed {
            return Err(ClaimError::ModelClaimMustBeProposed);
        }
        Ok(Self {
            claim_id,
            proposition,
            valid_time,
            provenance,
            scope,
            embodiment_constraints,
            authority_receipt,
            initial_confidence,
            status,
            metadata,
        })
    }

    #[must_use]
    pub const fn claim_id(&self) -> ClaimId {
        self.claim_id
    }

    #[must_use]
    pub const fn proposition(&self) -> &ClaimProposition {
        &self.proposition
    }

    #[must_use]
    pub const fn valid_time(&self) -> WorldValidInterval {
        self.valid_time
    }

    #[must_use]
    pub const fn provenance(&self) -> &ClaimProvenance {
        &self.provenance
    }

    #[must_use]
    pub const fn scope(&self) -> &ClaimScope {
        &self.scope
    }

    #[must_use]
    pub const fn embodiment_constraints(&self) -> &EmbodimentConstraints {
        &self.embodiment_constraints
    }

    #[must_use]
    pub const fn authority_receipt(&self) -> Option<AuthorityReceipt> {
        self.authority_receipt
    }

    #[must_use]
    pub const fn initial_confidence(&self) -> Probability {
        self.initial_confidence
    }

    #[must_use]
    pub const fn status(&self) -> ClaimStatus {
        self.status
    }

    #[must_use]
    pub const fn metadata(&self) -> &StructuredValue {
        &self.metadata
    }

    /// Stable SHA-256 over all append content except recorder-owned record time.
    #[must_use]
    pub fn append_fingerprint(&self) -> Sha256Digest {
        let mut bytes = FingerprintBytes::new();
        bytes.field(b"engram.claim.append.v1");
        bytes.field(self.claim_id.as_bytes());
        bytes.field(self.proposition.subject().as_bytes());
        bytes.field(self.proposition.predicate().as_str().as_bytes());
        bytes.field(&self.proposition.value().draft_protobuf_bytes());
        bytes.optional(self.proposition.unit().map(|unit| unit.as_str().as_bytes()));
        bytes.interval(self.valid_time);
        bytes.field(self.provenance.source_event_id().as_bytes());
        bytes.field(self.provenance.proposed_by_actor_id().as_bytes());
        bytes.field(
            self.provenance
                .proposer()
                .proposer_type()
                .as_str()
                .as_bytes(),
        );
        bytes.field(self.provenance.proposer().version().as_str().as_bytes());
        if let Some(model) = self.provenance.proposer().model() {
            bytes.marker(true);
            bytes.field(model.model_id().as_bytes());
            bytes.field(model.content_hash().as_bytes());
            bytes.field(model.input_hash().as_bytes());
            bytes.field(model.prompt_hash().as_bytes());
        } else {
            bytes.marker(false);
        }
        bytes.field(self.scope.tenant_id().as_bytes());
        bytes.field(self.scope.site_id().as_bytes());
        bytes.optional_id(self.scope.dimensions().organization_id());
        bytes.optional_id(self.scope.dimensions().household_id());
        bytes.optional_id(self.scope.dimensions().user_id());
        bytes.optional_id(self.scope.dimensions().robot_id());
        bytes.optional_id(self.scope.dimensions().task_id());
        bytes.field(self.scope.purpose().as_str().as_bytes());
        match self.scope.valid_time() {
            Some(interval) => {
                bytes.marker(true);
                bytes.interval(interval);
            }
            None => bytes.marker(false),
        }
        bytes.collection(
            self.scope
                .visibility_groups()
                .map(|value| value.as_str().as_bytes()),
        );
        bytes.field(self.scope.privacy().as_str().as_bytes());
        bytes.collection(
            self.embodiment_constraints
                .requirements()
                .map(EmbodimentRequirement::draft_protobuf_bytes),
        );
        match self.authority_receipt {
            Some(receipt) => {
                bytes.marker(true);
                bytes.field(receipt.authority_id().as_bytes());
                bytes.field(&receipt.epoch().get().to_be_bytes());
            }
            None => bytes.marker(false),
        }
        bytes.field(&self.initial_confidence.get().to_bits().to_be_bytes());
        bytes.field(self.status.as_str().as_bytes());
        bytes.field(&self.metadata.as_struct().encode_to_vec());
        Sha256Digest::digest(&bytes.0)
    }
}

/// Fully recorded immutable Claim.
#[derive(Clone, PartialEq)]
pub struct Claim {
    append_content: NewClaim,
    recorded_at: RecordedTime,
}

impl Claim {
    /// Finalizes validated append content with recorder-owned system time.
    #[must_use]
    pub const fn record(append_content: NewClaim, recorded_at: RecordedTime) -> Self {
        Self {
            append_content,
            recorded_at,
        }
    }

    #[must_use]
    pub const fn append_content(&self) -> &NewClaim {
        &self.append_content
    }

    #[must_use]
    pub const fn claim_id(&self) -> ClaimId {
        self.append_content.claim_id()
    }

    #[must_use]
    pub const fn proposition(&self) -> &ClaimProposition {
        self.append_content.proposition()
    }

    #[must_use]
    pub const fn valid_time(&self) -> WorldValidInterval {
        self.append_content.valid_time()
    }

    #[must_use]
    pub const fn provenance(&self) -> &ClaimProvenance {
        self.append_content.provenance()
    }

    #[must_use]
    pub const fn scope(&self) -> &ClaimScope {
        self.append_content.scope()
    }

    #[must_use]
    pub const fn embodiment_constraints(&self) -> &EmbodimentConstraints {
        self.append_content.embodiment_constraints()
    }

    #[must_use]
    pub const fn authority_receipt(&self) -> Option<AuthorityReceipt> {
        self.append_content.authority_receipt()
    }

    #[must_use]
    pub const fn initial_confidence(&self) -> Probability {
        self.append_content.initial_confidence()
    }

    #[must_use]
    pub const fn status(&self) -> ClaimStatus {
        self.append_content.status()
    }

    #[must_use]
    pub const fn metadata(&self) -> &StructuredValue {
        self.append_content.metadata()
    }

    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }

    /// The append fingerprint deliberately excludes [`Self::recorded_at`].
    #[must_use]
    pub fn append_fingerprint(&self) -> Sha256Digest {
        self.append_content.append_fingerprint()
    }
}

macro_rules! redacted_debug {
    ($($name:ty),+ $(,)?) => {
        $(
            impl Debug for $name {
                fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
                    formatter.write_str(concat!(stringify!($name), "([REDACTED])"))
                }
            }
        )+
    };
}

redacted_debug!(
    ExactTimestamp,
    WorldValidInterval,
    ExactDuration,
    SpatialPoseValue,
    Region2DValue,
    Region3DValue,
    GeometryValue,
    ScalarValue,
    ScopeDimensions,
    ClaimScope,
    ModelProvenance,
    ProposerType,
    Proposer,
    ClaimProvenance,
    EmbodimentRequirement,
    EmbodimentConstraints,
    AuthorityEpoch,
    AuthorityReceipt,
    ClaimProposition,
    RecordedTime,
    NewClaim,
    Claim,
);

struct FingerprintBytes(Vec<u8>);

impl FingerprintBytes {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn marker(&mut self, present: bool) {
        self.0.push(u8::from(present));
    }

    fn field(&mut self, value: &[u8]) {
        let length = u64::try_from(value.len()).unwrap_or(u64::MAX);
        self.0.extend_from_slice(&length.to_be_bytes());
        self.0.extend_from_slice(value);
    }

    fn optional(&mut self, value: Option<&[u8]>) {
        match value {
            Some(value) => {
                self.marker(true);
                self.field(value);
            }
            None => self.marker(false),
        }
    }

    fn optional_id(&mut self, value: Option<ScopeId>) {
        match value {
            Some(value) => {
                self.marker(true);
                self.field(value.as_bytes());
            }
            None => self.marker(false),
        }
    }

    fn timestamp(&mut self, value: ExactTimestamp) {
        self.field(&value.seconds().to_be_bytes());
        self.field(&value.nanos().to_be_bytes());
    }

    fn interval(&mut self, value: WorldValidInterval) {
        self.timestamp(value.start());
        match value.end() {
            Some(end) => {
                self.marker(true);
                self.timestamp(end);
            }
            None => self.marker(false),
        }
    }

    fn collection<T>(&mut self, values: impl ExactSizeIterator<Item = T>)
    where
        T: AsRef<[u8]>,
    {
        let length = u64::try_from(values.len()).unwrap_or(u64::MAX);
        self.field(&length.to_be_bytes());
        for value in values {
            self.field(value.as_ref());
        }
    }
}
