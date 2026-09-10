//! Numerical checks only after exact retained owner and source-byte correlation.

use engram_core::claim::{Region3DValue, WorldValidInterval};
use engram_core::proto::{HomewalkObservationMeasurement, HomewalkWorldCandidate, Region3D};
use engram_validators::homewalk_demo::{
    validate_containment, validate_observation, validate_support, validate_time, GeometryInput,
    Reason,
};

use super::super::HomewalkAdmissionError as Error;
use super::{
    evidence::QualifiedEvidence, inputs::BoundInputs, profiles::MeasurementProfile, timestamp,
};

pub(super) fn evaluate(
    candidate: &HomewalkWorldCandidate,
    inputs: &BoundInputs,
    evidence: &QualifiedEvidence,
    profile: Option<&MeasurementProfile>,
    at: engram_core::claim::ExactTimestamp,
) -> Result<Vec<Reason>, Error> {
    let Some(values) = inputs.measurements.get(&candidate.external_candidate_id) else {
        return Ok(vec![Reason::MeasurementInputUnavailable]);
    };
    let Some(profile) = profile else {
        return Ok(vec![Reason::MeasurementProfileMismatch]);
    };
    let first = values.first().ok_or(Error::InvalidEnvelope)?;
    let (actor, measurement) = (first.actor_id(), first.measurement());
    if values
        .iter()
        .any(|other| other.measurement() != measurement)
    {
        return Ok(vec![Reason::MeasurementAmbiguous]);
    }
    if !profile.matches(actor, measurement)
        || values
            .iter()
            .any(|value| !profile.matches(value.actor_id(), value.measurement()))
        || measurement.clock_qualification != candidate.clock_qualification
        || measurement.frame_qualification != candidate.frame_qualification
        || measurement.quality_profile != candidate.quality_profile
        || measurement.source_frame != candidate.source_frame
    {
        return Ok(vec![Reason::MeasurementProfileMismatch]);
    }
    let Some(normalized) = &evidence.normalized else {
        return Ok(vec![evidence.reason, Reason::SourceDerivationUnavailable]);
    };
    let measured = timestamp(
        measurement
            .measured_at
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?,
    )?;
    let valid = super::interval(
        measurement
            .measurement_valid_time
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?,
    )?;
    let time = validate_time(valid, at);
    let clock = validate_observation(
        measured,
        at,
        measurement.clock_uncertainty_ns,
        Some(profile.clock.maximum_uncertainty_ns),
        Some(profile.frame.maximum_age_ns),
    );
    let mut reasons = vec![time, clock];
    if time != Reason::TimeWithinInterval || clock != Reason::ObservationFresh {
        reasons.push(Reason::GeometryInputUnavailable);
        return Ok(reasons);
    }
    let measured_ns = i128::from(measured.seconds()) * 1_000_000_000 + i128::from(measured.nanos());
    let uncertainty = i128::from(
        measurement
            .clock_uncertainty_ns
            .ok_or(Error::InvalidEnvelope)?,
    );
    for selection in &measurement.source_evidence {
        let entry = normalized.get(selection).ok_or(Error::InvalidEnvelope)?;
        // Require an actual selected source message at this measured time, not
        // an arbitrary timestamp signed by an otherwise authorized SERVICE.
        if !entry
            .resolved()
            .messages()
            .iter()
            .any(|message| (i128::from(message.log_time_ns()) - measured_ns).abs() <= uncertainty)
        {
            reasons.push(Reason::MeasurementTimeMismatch);
            return Ok(reasons);
        }
    }
    reasons.push(geometry(candidate, measurement, profile, valid)?);
    Ok(reasons)
}

fn geometry(
    candidate: &HomewalkWorldCandidate,
    measurement: &HomewalkObservationMeasurement,
    profile: &MeasurementProfile,
    valid: WorldValidInterval,
) -> Result<Reason, Error> {
    let (Some(subject), Some(reference), Some(subject_error), Some(reference_error)) = (
        &measurement.subject_bounds,
        &measurement.reference_bounds,
        measurement.subject_error_bound_m,
        measurement.reference_error_bound_m,
    ) else {
        return Ok(Reason::GeometryInputUnavailable);
    };
    if subject_error > profile.quality.maximum_error_m
        || reference_error > profile.quality.maximum_error_m
    {
        return Ok(Reason::MetricPrecisionInsufficient);
    }
    let subject = region(subject)?;
    let reference = region(reference)?;
    let subject = GeometryInput {
        region: &subject,
        valid_time: valid,
        maximum_error_m: Some(subject_error),
    };
    let reference = GeometryInput {
        region: &reference,
        valid_time: valid,
        maximum_error_m: Some(reference_error),
    };
    Ok(match candidate.predicate.as_str() {
        "inside" | "in_room" | "observed_at" => validate_containment(&subject, &reference),
        "on" => validate_support(
            &subject,
            &reference,
            Some(profile.frame.up_axis.index()),
            Some(profile.quality.maximum_support_gap_m),
        ),
        _ => Reason::GeometryInputUnavailable,
    })
}

fn region(region: &Region3D) -> Result<Region3DValue, Error> {
    Region3DValue::new(
        &region.coordinate_frame,
        [region.min_x_m, region.min_y_m, region.min_z_m],
        [region.max_x_m, region.max_y_m, region.max_z_m],
    )
    .map_err(|_| Error::InvalidEnvelope)
}
