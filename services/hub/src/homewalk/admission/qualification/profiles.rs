//! Explicit trusted-startup numerical limits; never empirical qualification.

use std::collections::BTreeSet;

use engram_core::claim::Region3DValue;
use engram_core::proto::{HomewalkArtifactReference, HomewalkObservationMeasurement};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::super::HomewalkAdmissionError as Error;

/// Borrowed retained artifact bytes. Request bodies cannot install these inputs.
#[derive(Clone, Copy)]
pub struct RetainedMeasurementArtifact<'a> {
    pub reference: &'a HomewalkArtifactReference,
    pub bytes: &'a [u8],
}

/// Validated local configuration, not a model/clock/frame qualification receipt.
/// Its constructor belongs to trusted operator startup, never HTTP ingestion.
pub struct MeasurementProfile {
    pub(super) clock: ClockLimits,
    pub(super) frame: FrameLimits,
    pub(super) quality: QualityLimits,
    references: [HomewalkArtifactReference; 3],
    service_actors: BTreeSet<Uuid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClockLimits {
    contract_version: String,
    name: String,
    version: String,
    pub(super) maximum_uncertainty_ns: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FrameLimits {
    contract_version: String,
    name: String,
    version: String,
    pub(super) coordinate_frame: String,
    pub(super) maximum_age_ns: u64,
    pub(super) up_axis: UpAxis,
}

#[derive(Deserialize)]
pub(super) enum UpAxis {
    X,
    Y,
    Z,
}

impl UpAxis {
    pub(super) const fn index(&self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct QualityLimits {
    contract_version: String,
    name: String,
    version: String,
    pub(super) maximum_error_m: f64,
    pub(super) maximum_support_gap_m: f64,
}

impl MeasurementProfile {
    /// Hash and parse the three bounded closed profiles and explicit actor set.
    /// No path, URL, default threshold, or qualification boolean is accepted.
    /// # Errors
    /// Rejects changed/unbounded bytes, unknown fields, absent limits, invalid
    /// exact versions/identities, and an empty or duplicate SERVICE allowlist.
    pub fn from_retained(
        clock: RetainedMeasurementArtifact<'_>,
        frame: RetainedMeasurementArtifact<'_>,
        quality: RetainedMeasurementArtifact<'_>,
        service_actors: &[Uuid],
    ) -> Result<Self, Error> {
        let limits = Self {
            clock: decode(&clock, 11)?,
            frame: decode(&frame, 12)?,
            quality: decode(&quality, 7)?,
            references: [
                clock.reference.clone(),
                frame.reference.clone(),
                quality.reference.clone(),
            ],
            service_actors: service_actors.iter().copied().collect(),
        };
        for (artifact, contract, expected, name, version) in [
            (
                &clock,
                limits.clock.contract_version.as_str(),
                "engram.homewalk-clock-limits/v1",
                limits.clock.name.as_str(),
                limits.clock.version.as_str(),
            ),
            (
                &frame,
                limits.frame.contract_version.as_str(),
                "engram.homewalk-frame-limits/v1",
                limits.frame.name.as_str(),
                limits.frame.version.as_str(),
            ),
            (
                &quality,
                limits.quality.contract_version.as_str(),
                "engram.homewalk-quality-limits/v1",
                limits.quality.name.as_str(),
                limits.quality.version.as_str(),
            ),
        ] {
            let reference = artifact
                .reference
                .artifact
                .as_ref()
                .ok_or(Error::InvalidConfiguration)?;
            if contract != expected || name != reference.name || version != reference.version {
                return Err(Error::InvalidConfiguration);
            }
        }
        if service_actors.is_empty()
            || service_actors.len() > 256
            || limits.service_actors.len() != service_actors.len()
            || service_actors
                .iter()
                .any(|id| id.get_version_num() != 7 || id.get_variant() != uuid::Variant::RFC4122)
            || !limits.quality.maximum_error_m.is_finite()
            || limits.quality.maximum_error_m < 0.0
            || !limits.quality.maximum_support_gap_m.is_finite()
            || limits.quality.maximum_support_gap_m < 0.0
            || Region3DValue::new(&limits.frame.coordinate_frame, [0.0; 3], [0.0; 3]).is_err()
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(limits)
    }

    /// Exact immutable artifact references; their presence is not qualification.
    #[must_use]
    pub const fn artifact_references(&self) -> &[HomewalkArtifactReference; 3] {
        &self.references
    }

    pub(super) fn matches(&self, actor: Uuid, input: &HomewalkObservationMeasurement) -> bool {
        self.service_actors.contains(&actor)
            && input.clock_qualification.as_ref() == Some(&self.references[0])
            && input.frame_qualification.as_ref() == Some(&self.references[1])
            && input.quality_profile.as_ref() == Some(&self.references[2])
            && input.source_frame == self.frame.coordinate_frame
    }
}

fn decode<T: serde::de::DeserializeOwned>(
    input: &RetainedMeasurementArtifact<'_>,
    kind: i32,
) -> Result<T, Error> {
    let reference = input
        .reference
        .artifact
        .as_ref()
        .ok_or(Error::InvalidConfiguration)?;
    let bounded_id = |value: &str| {
        !value.is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
    };
    if input.bytes.is_empty()
        || input.bytes.len() > 16_384
        || input.reference.kind != kind
        || input.reference.hash_profile != 1
        || !bounded_id(&reference.name)
        || !bounded_id(&reference.version)
        || Sha256::digest(input.bytes).as_slice() != reference.content_hash
    {
        return Err(Error::InvalidConfiguration);
    }
    serde_json::from_slice(input.bytes).map_err(|_| Error::InvalidConfiguration)
}
