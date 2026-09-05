//! Immutable local campaign configuration. Parsing and hashing establish no
//! measurement qualification, source admission, policy activation or Authority.

use std::collections::BTreeSet;
use std::fmt::{self, Debug, Display, Formatter};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::proto::CapabilityStatus;
use crate::robot_manifest::ValidatedRobotManifest;

const MAX_PROFILE_BYTES: usize = 65_536;

/// Value-free failure; malformed private configuration is never echoed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileError {
    /// Missing, ambiguous, unknown-field or over-budget configuration.
    MalformedProfile,
    /// Unsupported contract, production mode or self-declared qualification.
    UnsupportedProfile,
}

impl Display for ProfileError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MalformedProfile => "malformed_homewalk_profile",
            Self::UnsupportedProfile => "unsupported_homewalk_profile",
        })
    }
}

impl std::error::Error for ProfileError {}

/// Exact bytes and the parsed independent predicate freshness bounds.
pub struct WorldMemoryProfile {
    wire: Vec<u8>,
    sha256: [u8; 32],
    document: WorldDocument,
}

impl Debug for WorldMemoryProfile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("WorldMemoryProfile([REDACTED])")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldDocument {
    contract_version: String,
    provenance: String,
    status: String,
    maximum_observation_age_ns: PredicateBounds,
    maximum_clock_uncertainty_ns: Option<u64>,
}

// Named fields make duplicate predicate entries an error, unlike a JSON map.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PredicateBounds {
    owned_by: Option<u64>,
    normal_location: Option<u64>,
    observed_at: Option<u64>,
    inside: Option<u64>,
    on: Option<u64>,
    in_room: Option<u64>,
    traversable: Option<u64>,
}

impl WorldMemoryProfile {
    /// Retain exact bounded JSON. Unqualified bounds never enable dispatch.
    ///
    /// # Errors
    /// Rejects unknown/duplicate fields, unsupported versions and mode changes.
    pub fn decode_exact(wire: Vec<u8>) -> Result<Self, ProfileError> {
        let document: WorldDocument = decode(&wire)?;
        if document.contract_version != "engram.homewalk-world-profile/v1"
            || document.provenance != "SIMULATED"
            || document.status != "LOCAL_UNQUALIFIED"
        {
            return Err(ProfileError::UnsupportedProfile);
        }
        Ok(Self {
            sha256: Sha256::digest(&wire).into(),
            wire,
            document,
        })
    }

    /// Exact retained configuration; even whitespace changes its identity.
    #[must_use]
    pub fn exact_bytes(&self) -> &[u8] {
        &self.wire
    }

    /// SHA-256 of the exact file, never the hash of a reserialized document.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// A declared bound, not permission or proof of qualified observations.
    /// Unknown predicates and absent measurements both fail closed.
    #[must_use]
    pub const fn maximum_observation_age_ns(&self, predicate: &str) -> Option<u64> {
        let bounds = &self.document.maximum_observation_age_ns;
        match predicate.as_bytes() {
            b"owned_by" => bounds.owned_by,
            b"normal_location" => bounds.normal_location,
            b"observed_at" => bounds.observed_at,
            b"inside" => bounds.inside,
            b"on" => bounds.on,
            b"in_room" => bounds.in_room,
            b"traversable" => bounds.traversable,
            _ => None,
        }
    }

    /// Clock uncertainty must be measured; absence is not zero uncertainty.
    #[must_use]
    pub const fn maximum_clock_uncertainty_ns(&self) -> Option<u64> {
        self.document.maximum_clock_uncertainty_ns
    }

    /// This local profile is explicitly not a qualified deployment artifact.
    #[must_use]
    pub fn missing_qualification(&self) -> bool {
        self.document.status == "LOCAL_UNQUALIFIED"
    }
}

fn decode<T: serde::de::DeserializeOwned>(wire: &[u8]) -> Result<T, ProfileError> {
    if wire.is_empty() || wire.len() > MAX_PROFILE_BYTES {
        return Err(ProfileError::MalformedProfile);
    }
    serde_json::from_slice(wire).map_err(|_| ProfileError::MalformedProfile)
}

const ARTIFACT_ROLES: [&str; 10] = [
    "scene",
    "runtime",
    "robot_manifest",
    "model",
    "prompt",
    "tool_schema",
    "primitive_catalog",
    "clock_qualification",
    "frame_qualification",
    "quality_profile",
];

/// Immutable non-activating recovery/evaluation configuration.
pub struct RecoveryProfile {
    wire: Vec<u8>,
    sha256: [u8; 32],
    document: RecoveryDocument,
}

impl Debug for RecoveryProfile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("RecoveryProfile([REDACTED])")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryDocument {
    contract_version: String,
    provenance: String,
    status: String,
    automatic_activation: bool,
    artifacts: Vec<ArtifactPin>,
    evaluation_budget: EvaluationBudget,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtifactPin {
    role: String,
    version: String,
    sha256: String,
}

/// Unknown budgets stay absent, never synthesized from fixture limits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationBudget {
    /// Preregistered matched held-out scenario triples, at least forty.
    pub held_out_triples: u32,
    /// A supplied positive limit; absent cannot start an evaluation.
    pub maximum_steps: Option<u32>,
    /// A supplied positive total budget shared fairly across the arms.
    pub maximum_model_tokens: Option<u32>,
    /// A supplied positive wall-time budget in milliseconds.
    pub maximum_wall_time_ms: Option<u64>,
}

impl RecoveryProfile {
    /// Decode exact local pins without resolving assets or activating policy.
    ///
    /// # Errors
    /// Rejects unknown/duplicate fields/roles, invalid hashes, automated
    /// activation and unsupported provenance, qualification or versions.
    pub fn decode_exact(wire: Vec<u8>) -> Result<Self, ProfileError> {
        let document: RecoveryDocument = decode(&wire)?;
        if document.contract_version != "engram.homewalk-recovery-profile/v1"
            || document.provenance != "SIMULATED"
            || document.status != "LOCAL_UNQUALIFIED"
            || document.automatic_activation
        {
            return Err(ProfileError::UnsupportedProfile);
        }
        let budget = &document.evaluation_budget;
        if document.artifacts.len() > ARTIFACT_ROLES.len()
            || budget.held_out_triples < 40
            || budget.maximum_steps == Some(0)
            || budget.maximum_model_tokens == Some(0)
            || budget.maximum_wall_time_ms == Some(0)
        {
            return Err(ProfileError::MalformedProfile);
        }
        let mut seen = BTreeSet::new();
        for artifact in &document.artifacts {
            if !ARTIFACT_ROLES.contains(&artifact.role.as_str())
                || !seen.insert(&artifact.role)
                || !token(&artifact.version)
                || artifact.sha256.len() != 64
                || !artifact
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(ProfileError::MalformedProfile);
            }
        }
        Ok(Self {
            sha256: Sha256::digest(&wire).into(),
            wire,
            document,
        })
    }

    /// Exact retained file, not a normalized JSON projection.
    #[must_use]
    pub fn exact_bytes(&self) -> &[u8] {
        &self.wire
    }

    /// SHA-256 of the exact bytes.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Missing pins only. A present pin is still not resolved or qualified.
    #[must_use]
    pub fn missing_artifact_roles(&self) -> Vec<&'static str> {
        ARTIFACT_ROLES
            .into_iter()
            .filter(|role| !self.document.artifacts.iter().any(|a| a.role == *role))
            .collect()
    }

    /// Borrow the declared evaluation budget; does not launch a run.
    #[must_use]
    pub const fn evaluation_budget(&self) -> &EvaluationBudget {
        &self.document.evaluation_budget
    }
}

fn token(value: &str) -> bool {
    (1..=256).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic())
}

/// Conservative structural compatibility failure. No variant echoes private IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyFailure {
    /// A required sensor is missing or not AVAILABLE.
    MissingSensor,
    /// A required effector is missing or not AVAILABLE.
    MissingEffector,
    /// A required skill is missing or not AVAILABLE.
    MissingSkill,
    /// A required coordinate frame is absent.
    MissingFrame,
    /// The body does not support the required privacy class.
    UnsupportedPrivacy,
    /// No recognized, finite, integral payload declaration.
    UnqualifiedPayload,
    /// Payload declaration is below the required mass.
    InsufficientPayload,
    /// No recognized, finite, integral clearance declaration.
    UnqualifiedClearance,
    /// The declared body clearance exceeds available route width.
    InsufficientClearance,
}

/// Closed structural requirements for a canonical body, separate from the v0
/// Skill IR hash. Passing this check is not qualification or a dispatch permit.
pub struct BodyRequirements(BodyDocument);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyDocument {
    contract_version: String,
    sensors: Vec<String>,
    effectors: Vec<String>,
    skills: Vec<String>,
    coordinate_frames: Vec<String>,
    privacy_class: i32,
    minimum_payload_grams: Option<u64>,
    available_clearance_width_mm: Option<u64>,
}

impl BodyRequirements {
    /// Validate a bounded requirement document; no runtime binding is created.
    ///
    /// # Errors
    /// Rejects unknown fields, duplicates, unbounded or unsupported quantities.
    pub fn decode_exact(wire: &[u8]) -> Result<Self, ProfileError> {
        let value: BodyDocument = decode(wire)?;
        if value.contract_version != "engram.homewalk-body-requirements/v1" {
            return Err(ProfileError::UnsupportedProfile);
        }
        for items in [
            &value.sensors,
            &value.effectors,
            &value.skills,
            &value.coordinate_frames,
        ] {
            if items.len() > 256
                || items.iter().any(|v| !token(v))
                || items.iter().collect::<BTreeSet<_>>().len() != items.len()
            {
                return Err(ProfileError::MalformedProfile);
            }
        }
        if !(1..=6).contains(&value.privacy_class)
            || value
                .minimum_payload_grams
                .is_some_and(|v| v > 9_007_199_254_740_991)
            || value
                .available_clearance_width_mm
                .is_some_and(|v| v == 0 || v > 9_007_199_254_740_991)
        {
            return Err(ProfileError::MalformedProfile);
        }
        Ok(Self(value))
    }

    /// Check available canonical capabilities and explicit integer-unit limits.
    /// Opaque legacy limit keys never stand in for this versioned declaration.
    /// Current active-manifest/qualification/policy checks remain owner duties.
    ///
    /// # Errors
    /// Returns the first missing, unavailable, unknown or insufficient domain.
    pub fn check(&self, manifest: &ValidatedRobotManifest) -> Result<(), BodyFailure> {
        let requirements = &self.0;
        let caps = manifest.capabilities();
        let available = CapabilityStatus::Available as i32;
        if requirements.sensors.iter().any(|id| {
            !caps
                .sensors()
                .iter()
                .any(|s| s.capability_id == *id && s.status == available)
        }) {
            return Err(BodyFailure::MissingSensor);
        }
        if requirements.effectors.iter().any(|id| {
            !caps
                .effectors()
                .iter()
                .any(|s| s.capability_id == *id && s.status == available)
        }) {
            return Err(BodyFailure::MissingEffector);
        }
        if requirements.skills.iter().any(|id| {
            !caps
                .skills()
                .iter()
                .any(|s| s.skill_name == *id && s.status == available)
        }) {
            return Err(BodyFailure::MissingSkill);
        }
        if requirements
            .coordinate_frames
            .iter()
            .any(|id| !caps.frames().iter().any(|f| f.frame_id == *id))
        {
            return Err(BodyFailure::MissingFrame);
        }
        if !caps
            .privacy_classes()
            .any(|p| p as i32 == requirements.privacy_class)
            || requirements.sensors.iter().any(|id| {
                caps.sensors().iter().any(|sensor| {
                    sensor.capability_id == *id
                        && sensor.maximum_privacy_class != requirements.privacy_class
                })
            })
        {
            return Err(BodyFailure::UnsupportedPrivacy);
        }
        if let Some(required) = requirements.minimum_payload_grams {
            let payload = body_limit(manifest, "maximum_payload_grams")
                .ok_or(BodyFailure::UnqualifiedPayload)?;
            if payload < required {
                return Err(BodyFailure::InsufficientPayload);
            }
        }
        if let Some(available) = requirements.available_clearance_width_mm {
            let clearance = body_limit(manifest, "minimum_clearance_width_mm")
                .filter(|v| *v > 0)
                .ok_or(BodyFailure::UnqualifiedClearance)?;
            if clearance > available {
                return Err(BodyFailure::InsufficientClearance);
            }
        }
        Ok(())
    }
}

fn body_limit(manifest: &ValidatedRobotManifest, name: &str) -> Option<u64> {
    use prost_types::value::Kind;
    let root = manifest.as_proto().payload_and_reach_limits.as_ref()?;
    let Kind::StructValue(limits) = root.fields.get("homewalk_limits_v1")?.kind.as_ref()? else {
        return None;
    };
    if limits.fields.keys().any(|key| {
        !matches!(
            key.as_str(),
            "maximum_payload_grams" | "minimum_clearance_width_mm"
        )
    }) {
        return None;
    }
    let Kind::NumberValue(value) = limits.fields.get(name)?.kind.as_ref()? else {
        return None;
    };
    // Decimal parsing avoids a lossy float-to-integer conversion. Only exactly
    // representable nonnegative JSON/Protobuf integers are in this local profile.
    if !value.is_finite()
        || value.fract() != 0.0
        || !(0.0..=9_007_199_254_740_991.0).contains(value)
    {
        return None;
    }
    format!("{value:.0}").parse().ok()
}
