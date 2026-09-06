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
    NativeQualificationUnavailable,
    ModelQualificationUnavailable,
    ProfileQualificationUnavailable,
}

impl Reason {
    #[must_use]
    pub const fn verdict(self) -> Verdict {
        match self {
            Self::TimeWithinInterval
            | Self::ObservationFresh
            | Self::GeometryContained
            | Self::CandidateTypeValid
            | Self::SourceAdmitted
            | Self::SourceEvidenceVerified => Verdict::Support,
            Self::GeometryOutside | Self::CandidateTypeMismatch | Self::SourceEvidenceCorrupt => {
                Verdict::Contradict
            }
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
    let (Some(inner_error), Some(outer_error)) = (inner.maximum_error_m, outer.maximum_error_m)
    else {
        return Reason::GeometryInputUnavailable;
    };
    if [inner_error, outer_error]
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0)
    {
        return Reason::GeometryInputUnavailable;
    }
    if inner.region.coordinate_frame() != outer.region.coordinate_frame() {
        return Reason::FrameTransformUnavailable;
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
        return Reason::GeometryTimeDisjoint;
    }
    let error = inner_error + outer_error;
    if !error.is_finite() {
        return Reason::GeometryInputUnavailable;
    }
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
