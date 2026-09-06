//! Separate local Homewalk checks. Results evaluate declared inputs; they are
//! neither source authentication nor a Claim/projection/access capability.

use engram_core::claim::{ExactTimestamp, Region3DValue, WorldValidInterval};
use engram_core::proto::{
    homewalk_world_candidate::ProposedValue, scalar_value::Value, HomewalkWorldCandidate,
};

/// Immutable local algorithm version, independent of frozen starter-v0.
pub const VERSION: &str = "engram.homewalk-validator/v1";

/// Closed epistemic result. Infrastructure errors are not epistemic UNKNOWN.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Support,
    Contradict,
    Unknown,
}

/// Versioned, value-free reasons. SUPPORT describes only the named check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    TimeWithinInterval,
    TimeNotYetValid,
    TimeExpired,
    ObservationFresh,
    ObservationInFuture,
    ObservationStale,
    ClockUncertain,
    ClockInputUnavailable,
    GeometryContained,
    GeometryOutside,
    GeometrySupported,
    GeometryNotSupported,
    GeometryUncertain,
    GeometryInputUnavailable,
    FrameTransformUnavailable,
    GeometryTimeDisjoint,
    CandidateTypeValid,
    CandidateTypeMismatch,
    SourceAdmitted,
    SourceEvidenceVerified,
    SourceEvidenceUnavailable,
    SourceEvidenceCorrupt,
    IdentityUnresolved,
    IdentityRejected,
    IdentityOwnerUnavailable,
    TeachingInputUnavailable,
    TeachingConfirmed,
    TeachingLineageUnavailable,
    MeasurementInputUnavailable,
    MeasurementAmbiguous,
    MeasurementProfileMismatch,
    MeasurementTimeMismatch,
    MetricPrecisionInsufficient,
    SourceDerivationUnavailable,
    NativeQualificationUnavailable,
    ModelQualificationUnavailable,
    ProfileQualificationUnavailable,
}

impl Reason {
    /// Complete immutable reason catalog for this local validator version.
    pub const ALL: &'static [Self] = &[
        Self::TimeWithinInterval,
        Self::TimeNotYetValid,
        Self::TimeExpired,
        Self::ObservationFresh,
        Self::ObservationInFuture,
        Self::ObservationStale,
        Self::ClockUncertain,
        Self::ClockInputUnavailable,
        Self::GeometryContained,
        Self::GeometryOutside,
        Self::GeometrySupported,
        Self::GeometryNotSupported,
        Self::GeometryUncertain,
        Self::GeometryInputUnavailable,
        Self::FrameTransformUnavailable,
        Self::GeometryTimeDisjoint,
        Self::CandidateTypeValid,
        Self::CandidateTypeMismatch,
        Self::SourceAdmitted,
        Self::SourceEvidenceVerified,
        Self::SourceEvidenceUnavailable,
        Self::SourceEvidenceCorrupt,
        Self::IdentityUnresolved,
        Self::IdentityRejected,
        Self::IdentityOwnerUnavailable,
        Self::TeachingInputUnavailable,
        Self::TeachingConfirmed,
        Self::TeachingLineageUnavailable,
        Self::MeasurementInputUnavailable,
        Self::MeasurementAmbiguous,
        Self::MeasurementProfileMismatch,
        Self::MeasurementTimeMismatch,
        Self::MetricPrecisionInsufficient,
        Self::SourceDerivationUnavailable,
        Self::NativeQualificationUnavailable,
        Self::ModelQualificationUnavailable,
        Self::ProfileQualificationUnavailable,
    ];

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::TimeWithinInterval => "TIME_WITHIN_INTERVAL",
            Self::TimeNotYetValid => "TIME_NOT_YET_VALID",
            Self::TimeExpired => "TIME_EXPIRED",
            Self::ObservationFresh => "OBSERVATION_FRESH",
            Self::ObservationInFuture => "OBSERVATION_IN_FUTURE",
            Self::ObservationStale => "OBSERVATION_STALE",
            Self::ClockUncertain => "CLOCK_UNCERTAIN",
            Self::ClockInputUnavailable => "CLOCK_INPUT_UNAVAILABLE",
            Self::GeometryContained => "GEOMETRY_CONTAINED",
            Self::GeometryOutside => "GEOMETRY_OUTSIDE",
            Self::GeometrySupported => "GEOMETRY_SUPPORTED",
            Self::GeometryNotSupported => "GEOMETRY_NOT_SUPPORTED",
            Self::GeometryUncertain => "GEOMETRY_UNCERTAIN",
            Self::GeometryInputUnavailable => "GEOMETRY_INPUT_UNAVAILABLE",
            Self::FrameTransformUnavailable => "FRAME_TRANSFORM_UNAVAILABLE",
            Self::GeometryTimeDisjoint => "GEOMETRY_TIME_DISJOINT",
            Self::CandidateTypeValid => "CANDIDATE_TYPE_VALID",
            Self::CandidateTypeMismatch => "CANDIDATE_TYPE_MISMATCH",
            Self::SourceAdmitted => "SOURCE_ADMITTED",
            Self::SourceEvidenceVerified => "SOURCE_EVIDENCE_VERIFIED",
            Self::SourceEvidenceUnavailable => "SOURCE_EVIDENCE_UNAVAILABLE",
            Self::SourceEvidenceCorrupt => "SOURCE_EVIDENCE_CORRUPT",
            Self::IdentityUnresolved => "IDENTITY_UNRESOLVED",
            Self::IdentityRejected => "IDENTITY_REJECTED",
            Self::IdentityOwnerUnavailable => "IDENTITY_OWNER_UNAVAILABLE",
            Self::TeachingInputUnavailable => "TEACHING_INPUT_UNAVAILABLE",
            Self::TeachingConfirmed => "TEACHING_CONFIRMED",
            Self::TeachingLineageUnavailable => "TEACHING_LINEAGE_UNAVAILABLE",
            Self::MeasurementInputUnavailable => "MEASUREMENT_INPUT_UNAVAILABLE",
            Self::MeasurementAmbiguous => "MEASUREMENT_AMBIGUOUS",
            Self::MeasurementProfileMismatch => "MEASUREMENT_PROFILE_MISMATCH",
            Self::MeasurementTimeMismatch => "MEASUREMENT_TIME_MISMATCH",
            Self::MetricPrecisionInsufficient => "METRIC_PRECISION_INSUFFICIENT",
            Self::SourceDerivationUnavailable => "SOURCE_DERIVATION_UNAVAILABLE",
            Self::NativeQualificationUnavailable => "NATIVE_QUALIFICATION_UNAVAILABLE",
            Self::ModelQualificationUnavailable => "MODEL_QUALIFICATION_UNAVAILABLE",
            Self::ProfileQualificationUnavailable => "PROFILE_QUALIFICATION_UNAVAILABLE",
        }
    }
    #[must_use]
    pub const fn verdict(self) -> Verdict {
        match self {
            Self::TimeWithinInterval
            | Self::ObservationFresh
            | Self::GeometryContained
            | Self::GeometrySupported
            | Self::CandidateTypeValid
            | Self::SourceAdmitted
            | Self::SourceEvidenceVerified
            | Self::TeachingConfirmed => Verdict::Support,
            Self::GeometryOutside
            | Self::GeometryNotSupported
            | Self::CandidateTypeMismatch
            | Self::SourceEvidenceCorrupt => Verdict::Contradict,
            _ => Verdict::Unknown,
        }
    }
}

/// Seven independent predicate/value kinds, never label-based identity lookup.
#[must_use]
pub fn validate_type(candidate: &HomewalkWorldCandidate) -> Reason {
    let valid = match (
        candidate.predicate.as_str(),
        candidate.proposed_value.as_ref(),
    ) {
        (
            "owned_by" | "normal_location" | "observed_at" | "inside" | "on" | "in_room",
            Some(ProposedValue::ExternalEntityValue(value)),
        ) => !value.is_empty(),
        ("traversable", Some(ProposedValue::CanonicalValue(value))) => {
            matches!(value.value, Some(Value::BooleanValue(_)))
        }
        (
            "owned_by" | "normal_location" | "observed_at" | "inside" | "on" | "in_room",
            Some(ProposedValue::CanonicalValue(value)),
        ) => match &value.value {
            Some(Value::EntityId(id)) => <[u8; 16]>::try_from(id.as_slice())
                .ok()
                .and_then(|id| engram_core::entity::EntityId::from_bytes(id).ok())
                .is_some(),
            _ => false,
        },
        _ => false,
    };
    if valid {
        Reason::CandidateTypeValid
    } else {
        Reason::CandidateTypeMismatch
    }
}

/// Explicit metric bounds supplied to a numerical check. This is not a
/// qualification receipt or permission to trust a caller's measurement.
pub struct GeometryInput<'a> {
    pub region: &'a Region3DValue,
    pub valid_time: WorldValidInterval,
    pub maximum_error_m: Option<f64>,
}

/// Conservative axis-aligned containment; transforms are never guessed.
#[must_use]
pub fn validate_containment(inner: &GeometryInput<'_>, outer: &GeometryInput<'_>) -> Reason {
    let error = match geometry_error(inner, outer) {
        Ok(error) => error,
        Err(reason) => return reason,
    };
    let mut contained = true;
    for axis in 0..3 {
        let lower = inner.region.minimum_m()[axis] - outer.region.minimum_m()[axis];
        let upper = outer.region.maximum_m()[axis] - inner.region.maximum_m()[axis];
        if !lower.is_finite() || !upper.is_finite() {
            return Reason::GeometryInputUnavailable;
        }
        if lower < -error || upper < -error {
            return Reason::GeometryOutside;
        }
        contained &= lower >= error && upper >= error;
    }
    if contained {
        Reason::GeometryContained
    } else {
        Reason::GeometryUncertain
    }
}

/// Conservative contact and horizontal overlap with explicit operator limits.
/// Axis 0/1/2 means x/y/z increasing upward, never inferred from a frame name.
#[must_use]
pub fn validate_support(
    subject: &GeometryInput<'_>,
    reference: &GeometryInput<'_>,
    up_axis: Option<usize>,
    maximum_gap_m: Option<f64>,
) -> Reason {
    let (Some(axis), Some(gap_limit)) = (up_axis, maximum_gap_m) else {
        return Reason::GeometryInputUnavailable;
    };
    if axis >= 3 || !gap_limit.is_finite() || gap_limit < 0.0 {
        return Reason::GeometryInputUnavailable;
    }
    let error = match geometry_error(subject, reference) {
        Ok(error) => error,
        Err(reason) => return reason,
    };
    let gap = subject.region.minimum_m()[axis] - reference.region.maximum_m()[axis];
    if !gap.is_finite() || !(gap - error).is_finite() || !(gap + error).is_finite() {
        return Reason::GeometryInputUnavailable;
    }
    if gap + error < 0.0 || gap - error > gap_limit {
        return Reason::GeometryNotSupported;
    }
    let mut certain = gap >= error && gap + error <= gap_limit;
    for horizontal in (0..3).filter(|other| *other != axis) {
        let overlap = subject.region.maximum_m()[horizontal]
            .min(reference.region.maximum_m()[horizontal])
            - subject.region.minimum_m()[horizontal].max(reference.region.minimum_m()[horizontal]);
        if !overlap.is_finite() {
            return Reason::GeometryInputUnavailable;
        }
        if overlap < -error {
            return Reason::GeometryNotSupported;
        }
        certain &= overlap > error;
    }
    if certain {
        Reason::GeometrySupported
    } else {
        Reason::GeometryUncertain
    }
}

fn geometry_error(inner: &GeometryInput<'_>, outer: &GeometryInput<'_>) -> Result<f64, Reason> {
    let (Some(inner_error), Some(outer_error)) = (inner.maximum_error_m, outer.maximum_error_m)
    else {
        return Err(Reason::GeometryInputUnavailable);
    };
    if [inner_error, outer_error]
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0)
    {
        return Err(Reason::GeometryInputUnavailable);
    }
    if inner.region.coordinate_frame() != outer.region.coordinate_frame() {
        return Err(Reason::FrameTransformUnavailable);
    }
    if inner
        .valid_time
        .end()
        .is_some_and(|end| end <= outer.valid_time.start())
        || outer
            .valid_time
            .end()
            .is_some_and(|end| end <= inner.valid_time.start())
    {
        return Err(Reason::GeometryTimeDisjoint);
    }
    let error = inner_error + outer_error;
    if !error.is_finite() {
        return Err(Reason::GeometryInputUnavailable);
    }
    Ok(error)
}

/// Checks a declared timestamp's entire uncertainty interval against explicit
/// bounds. It does not establish that a clock was empirically calibrated.
#[must_use]
pub fn validate_observation(
    observed: ExactTimestamp,
    at: ExactTimestamp,
    uncertainty_ns: Option<u64>,
    maximum_uncertainty_ns: Option<u64>,
    maximum_age_ns: Option<u64>,
) -> Reason {
    let (Some(uncertainty), Some(maximum_uncertainty), Some(maximum_age)) =
        (uncertainty_ns, maximum_uncertainty_ns, maximum_age_ns)
    else {
        return Reason::ClockInputUnavailable;
    };
    if uncertainty > maximum_uncertainty {
        return Reason::ClockUncertain;
    }
    let age = nanoseconds(at) - nanoseconds(observed);
    if age < i128::from(uncertainty) {
        Reason::ObservationInFuture
    } else if age + i128::from(uncertainty) > i128::from(maximum_age) {
        Reason::ObservationStale
    } else {
        Reason::ObservationFresh
    }
}

const fn nanoseconds(value: ExactTimestamp) -> i128 {
    value.seconds() as i128 * 1_000_000_000 + value.nanos() as i128
}

/// Applicability at an exact world time, not arrival/record time.
#[must_use]
pub fn validate_time(valid: WorldValidInterval, at: ExactTimestamp) -> Reason {
    if at < valid.start() {
        Reason::TimeNotYetValid
    } else if valid.end().is_some_and(|end| at >= end) {
        Reason::TimeExpired
    } else {
        Reason::TimeWithinInterval
    }
}
