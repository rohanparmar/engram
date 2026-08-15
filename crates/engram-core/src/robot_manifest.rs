//! Bounded Draft `RobotManifest` validation and compatibility policy.
//!
//! The protocol has not defined a canonical manifest hash or signature
//! preimage. This module therefore retains the declared content hash as opaque
//! protocol data and names its deterministic Prost digest only as a local
//! storage digest.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter};

use prost::Message as _;
use sha2::{Digest as _, Sha256};

use crate::claim::{ExactTimestamp, SpatialPoseValue, StructuredValue};
use crate::entity::ActorId;
use crate::proto::{
    ArtifactVersion, CapabilityStatus, CoordinateFrameDefinition, EffectorCapability, PrivacyClass,
    RobotManifest, SensorCapability, SkillCapability,
};

const MAX_MANIFEST_WIRE_BYTES: usize = 4 * 1024 * 1024;
const MAX_COLLECTION_ITEMS: usize = 256;
const MAX_TOKEN_BYTES: usize = 256;
const MAX_OPAQUE_BYTES: usize = 4_096;

/// A value-free failure at the Draft manifest boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ManifestError {
    /// The complete manifest exceeds the local bounded storage profile.
    ManifestTooLarge,
    /// The robot identity is not an RFC 4122-variant `UUIDv7`.
    InvalidRobotId,
    /// A referenced protocol identity is not an RFC 4122-variant `UUIDv7`.
    InvalidReferencedId,
    /// A required identifier or version is empty, malformed, or over budget.
    InvalidToken,
    /// A collection exceeds the bounded profile.
    TooManyItems,
    /// One logical identifier is repeated within its collection.
    DuplicateIdentity,
    /// A required digest is not exactly 32 bytes.
    InvalidDigest,
    /// An enum is unknown or uses its `UNSPECIFIED` value.
    InvalidEnum,
    /// A required capability domain is absent.
    MissingRequiredDomain,
    /// A structured extension is malformed, non-finite, or over budget.
    InvalidStructuredValue,
    /// A timestamp is outside the Protobuf timestamp domain.
    InvalidTimestamp,
    /// A frame refers to an unknown parent or capability frame.
    UnknownFrame,
    /// The frame parent graph contains a cycle.
    FrameCycle,
    /// A non-root frame lacks its structural transform or evidence.
    InvalidFrameTransform,
    /// A skill has neither a concrete adapter nor certificate assertion.
    MissingSkillEvidence,
    /// A detached signature assertion is incomplete or over budget.
    InvalidSignature,
    /// Compatibility was requested across different robots.
    RobotMismatch,
}

impl Display for ManifestError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::ManifestTooLarge => "robot manifest exceeds the bounded storage profile",
            Self::InvalidRobotId => "robot manifest identity is not UUIDv7",
            Self::InvalidReferencedId => "robot manifest reference is not UUIDv7",
            Self::InvalidToken => "robot manifest contains an invalid token",
            Self::TooManyItems => "robot manifest collection exceeds its bound",
            Self::DuplicateIdentity => "robot manifest repeats a logical identity",
            Self::InvalidDigest => "robot manifest contains an invalid digest",
            Self::InvalidEnum => "robot manifest contains an invalid enum value",
            Self::MissingRequiredDomain => "robot manifest omits a required capability domain",
            Self::InvalidStructuredValue => "robot manifest contains an invalid structured value",
            Self::InvalidTimestamp => "robot manifest contains an invalid timestamp",
            Self::UnknownFrame => "robot manifest refers to an unknown coordinate frame",
            Self::FrameCycle => "robot manifest coordinate-frame graph contains a cycle",
            Self::InvalidFrameTransform => "robot manifest frame transform is incomplete",
            Self::MissingSkillEvidence => "robot manifest skill lacks an adapter or certificate",
            Self::InvalidSignature => "robot manifest signature assertion is invalid",
            Self::RobotMismatch => "robot manifest compatibility requires one robot identity",
        })
    }
}

impl Error for ManifestError {}

/// Stable identity and integrity facts for one validated manifest version.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManifestIdentity {
    robot_id: ActorId,
    manifest_version: String,
    storage_digest: [u8; 32],
    declared_content_hash: [u8; 32],
}

impl ManifestIdentity {
    /// Validated robot identity.
    #[must_use]
    pub const fn robot_id(&self) -> ActorId {
        self.robot_id
    }

    /// Exact bounded manifest version token.
    #[must_use]
    pub fn manifest_version(&self) -> &str {
        &self.manifest_version
    }

    /// SHA-256 of the retained known-field Prost bytes for local persistence.
    #[must_use]
    pub const fn storage_digest(&self) -> &[u8; 32] {
        &self.storage_digest
    }

    /// Opaque protocol-declared content hash; it is not verified by this Draft profile.
    #[must_use]
    pub const fn declared_content_hash(&self) -> &[u8; 32] {
        &self.declared_content_hash
    }
}

/// Read-only capability view that keeps generated mutable messages private.
#[derive(Clone, Copy)]
pub struct ManifestCapabilities<'a> {
    manifest: &'a RobotManifest,
}

impl<'a> ManifestCapabilities<'a> {
    /// Number of admitted sensor capability records.
    #[must_use]
    pub fn sensor_count(self) -> usize {
        self.manifest.sensor_capabilities.len()
    }

    /// Number of admitted effector capability records.
    #[must_use]
    pub fn effector_count(self) -> usize {
        self.manifest.effector_capabilities.len()
    }

    /// Number of admitted skill capability records.
    #[must_use]
    pub fn skill_count(self) -> usize {
        self.manifest.skills.len()
    }

    /// Number of admitted coordinate-frame records.
    #[must_use]
    pub fn frame_count(self) -> usize {
        self.manifest.coordinate_frames.len()
    }

    /// Exact validated sensor messages for downstream read-only compilation.
    #[must_use]
    pub fn sensors(self) -> &'a [SensorCapability] {
        &self.manifest.sensor_capabilities
    }

    /// Exact validated effector messages for downstream read-only compilation.
    #[must_use]
    pub fn effectors(self) -> &'a [EffectorCapability] {
        &self.manifest.effector_capabilities
    }

    /// Exact validated skill messages for downstream read-only compilation.
    #[must_use]
    pub fn skills(self) -> &'a [SkillCapability] {
        &self.manifest.skills
    }

    /// Exact validated coordinate-frame messages.
    #[must_use]
    pub fn frames(self) -> &'a [CoordinateFrameDefinition] {
        &self.manifest.coordinate_frames
    }

    /// Supported privacy classes as closed Draft enum values.
    #[must_use]
    pub fn privacy_classes(self) -> impl ExactSizeIterator<Item = PrivacyClass> + 'a {
        self.manifest.supported_privacy_classes.iter().map(|value| {
            match PrivacyClass::try_from(*value) {
                Ok(PrivacyClass::Unspecified) | Err(_) => unreachable!("validated privacy class"),
                Ok(value) => value,
            }
        })
    }

    /// Exact local-model capability tokens.
    #[must_use]
    pub fn local_models(self) -> &'a [String] {
        &self.manifest.local_model_capabilities
    }
}

/// One fully validated Draft manifest.
#[derive(Clone, PartialEq)]
pub struct ValidatedRobotManifest {
    manifest: RobotManifest,
    identity: ManifestIdentity,
}

impl ValidatedRobotManifest {
    /// Validates a typed Draft manifest and retains deterministic known-field bytes.
    ///
    /// This does not claim to verify `content_hash` or `signature`: their
    /// canonical preimage is not yet defined by the Draft protocol.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError`] when any bounded schema invariant fails.
    pub fn try_from_proto(manifest: RobotManifest) -> Result<Self, ManifestError> {
        validate_manifest(&manifest)?;
        let wire = manifest.encode_to_vec();
        if wire.len() > MAX_MANIFEST_WIRE_BYTES {
            return Err(ManifestError::ManifestTooLarge);
        }
        let robot_id = ActorId::from_bytes(
            manifest
                .robot_id
                .as_slice()
                .try_into()
                .map_err(|_| ManifestError::InvalidRobotId)?,
        )
        .map_err(|_| ManifestError::InvalidRobotId)?;
        let storage_digest: [u8; 32] = Sha256::digest(&wire).into();
        let declared_content_hash = manifest
            .content_hash
            .as_slice()
            .try_into()
            .map_err(|_| ManifestError::InvalidDigest)?;
        let identity = ManifestIdentity {
            robot_id,
            manifest_version: manifest.manifest_version.clone(),
            storage_digest,
            declared_content_hash,
        };
        Ok(Self { manifest, identity })
    }

    /// Decodes and validates exact known-field Prost bytes.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError`] for malformed bytes, unknown-field/noncanonical
    /// round trips, or any schema violation.
    pub fn decode_exact(wire: &[u8]) -> Result<Self, ManifestError> {
        if wire.len() > MAX_MANIFEST_WIRE_BYTES {
            return Err(ManifestError::ManifestTooLarge);
        }
        let manifest = RobotManifest::decode(wire).map_err(|_| ManifestError::InvalidToken)?;
        if manifest.encode_to_vec() != wire {
            return Err(ManifestError::InvalidToken);
        }
        Self::try_from_proto(manifest)
    }

    /// Stable identity and integrity facts.
    #[must_use]
    pub const fn identity(&self) -> &ManifestIdentity {
        &self.identity
    }

    /// Read-only validated capabilities.
    #[must_use]
    pub const fn capabilities(&self) -> ManifestCapabilities<'_> {
        ManifestCapabilities {
            manifest: &self.manifest,
        }
    }

    /// Retained known-field Prost bytes for immutable local storage.
    #[must_use]
    pub fn storage_bytes(&self) -> Vec<u8> {
        self.manifest.encode_to_vec()
    }

    /// Exact validated Draft message for protocol response/adaptation only.
    #[must_use]
    pub const fn as_proto(&self) -> &RobotManifest {
        &self.manifest
    }

    /// Compares two versions of the same robot.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError::RobotMismatch`] across robot identities.
    pub fn diff(&self, next: &Self) -> Result<CompatibilityDiff, ManifestError> {
        compatibility_diff(self, next)
    }
}

/// Capability domains surfaced to cache, binding, and approval consumers.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ManifestDomain {
    /// Embodiment family.
    Embodiment,
    /// Software artifact versions.
    Software,
    /// Sensors.
    Sensors,
    /// Effectors.
    Effectors,
    /// Skills.
    Skills,
    /// Coordinate frames.
    Frames,
    /// Payload and reach limits.
    PayloadAndReach,
    /// Supported privacy classes.
    Privacy,
    /// Local model capabilities.
    LocalModels,
    /// Network availability and transport facts.
    Network,
    /// Safety profile.
    Safety,
}

/// Conservative compatibility classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatibilityKind {
    /// No capability content changed.
    Compatible,
    /// The new version only adds capability.
    Additive,
    /// The new version only removes or revokes capability.
    Restrictive,
    /// The new version both adds and removes capability.
    Mixed,
    /// Opaque limits or safety/shape changes prevent a safe ordering.
    Indeterminate,
}

/// Deterministic compatibility and cache-invalidation result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompatibilityDiff {
    kind: CompatibilityKind,
    changed_domains: BTreeSet<ManifestDomain>,
    changed_manifest: bool,
}

impl CompatibilityDiff {
    /// Conservative compatibility class.
    #[must_use]
    pub const fn kind(&self) -> CompatibilityKind {
        self.kind
    }

    /// Deterministic set of changed capability domains.
    #[must_use]
    pub const fn changed_domains(&self) -> &BTreeSet<ManifestDomain> {
        &self.changed_domains
    }

    /// Exact-manifest procedure bindings must be recomputed after any content/version change.
    #[must_use]
    pub const fn invalidates_bindings(&self) -> bool {
        self.changed_manifest
    }

    /// Compiled-memory snapshots must include the new active manifest token.
    #[must_use]
    pub const fn invalidates_compiled_memory(&self) -> bool {
        self.changed_manifest
    }

    /// Restrictive, mixed, and unorderable changes fail closed into immediate handling.
    #[must_use]
    pub const fn requires_immediate_activation(&self) -> bool {
        matches!(
            self.kind,
            CompatibilityKind::Restrictive
                | CompatibilityKind::Mixed
                | CompatibilityKind::Indeterminate
        )
    }

    /// Additive, mixed, and unorderable changes fail closed into external approval.
    #[must_use]
    pub const fn may_require_operator_approval(&self) -> bool {
        matches!(
            self.kind,
            CompatibilityKind::Additive
                | CompatibilityKind::Mixed
                | CompatibilityKind::Indeterminate
        )
    }
}

fn validate_manifest(manifest: &RobotManifest) -> Result<(), ManifestError> {
    ActorId::from_bytes(
        manifest
            .robot_id
            .as_slice()
            .try_into()
            .map_err(|_| ManifestError::InvalidRobotId)?,
    )
    .map_err(|_| ManifestError::InvalidRobotId)?;
    valid_token(&manifest.manifest_version)?;
    valid_token(&manifest.embodiment_family)?;
    require_bounded(&manifest.software_versions)?;
    require_bounded(&manifest.sensor_capabilities)?;
    require_bounded(&manifest.effector_capabilities)?;
    require_bounded(&manifest.skills)?;
    require_bounded(&manifest.coordinate_frames)?;
    require_bounded(&manifest.supported_privacy_classes)?;
    require_bounded(&manifest.local_model_capabilities)?;

    validate_artifacts(&manifest.software_versions)?;
    let frame_ids = validate_frames(&manifest.coordinate_frames)?;
    validate_sensors(&manifest.sensor_capabilities, &frame_ids)?;
    validate_effectors(&manifest.effector_capabilities, &frame_ids)?;
    validate_skills(&manifest.skills)?;
    if let Some(limits) = manifest.payload_and_reach_limits.clone() {
        StructuredValue::new(limits).map_err(|_| ManifestError::InvalidStructuredValue)?;
    }
    validate_privacy_classes(&manifest.supported_privacy_classes)?;
    unique_tokens(&manifest.local_model_capabilities)?;
    let network = manifest
        .network_capabilities
        .as_ref()
        .ok_or(ManifestError::MissingRequiredDomain)?;
    require_bounded(&network.supported_transports)?;
    unique_tokens(&network.supported_transports)?;
    let safety = manifest
        .safety_profile
        .as_ref()
        .ok_or(ManifestError::MissingRequiredDomain)?;
    valid_token(&safety.profile_id)?;
    valid_token(&safety.version)?;
    digest(&safety.content_hash)?;
    require_bounded(&safety.protected_effect_classes)?;
    require_bounded(&safety.hard_stop_conditions)?;
    unique_tokens(&safety.protected_effect_classes)?;
    unique_tokens(&safety.hard_stop_conditions)?;
    validate_timestamp(
        manifest
            .issued_at
            .as_ref()
            .ok_or(ManifestError::InvalidTimestamp)?,
    )?;
    if let Some(signature) = &manifest.signature {
        valid_token(&signature.algorithm).map_err(|_| ManifestError::InvalidSignature)?;
        if signature.key_id.is_empty()
            || signature.value.is_empty()
            || signature.key_id.len() > MAX_OPAQUE_BYTES
            || signature.value.len() > MAX_OPAQUE_BYTES
        {
            return Err(ManifestError::InvalidSignature);
        }
        validate_timestamp(
            signature
                .signed_at
                .as_ref()
                .ok_or(ManifestError::InvalidSignature)?,
        )
        .map_err(|_| ManifestError::InvalidSignature)?;
    }
    digest(&manifest.content_hash)?;
    Ok(())
}

fn validate_artifacts(values: &[ArtifactVersion]) -> Result<(), ManifestError> {
    let mut names = BTreeSet::new();
    for value in values {
        valid_token(&value.name)?;
        valid_token(&value.version)?;
        digest(&value.content_hash)?;
        if !names.insert(value.name.as_str()) {
            return Err(ManifestError::DuplicateIdentity);
        }
    }
    Ok(())
}

fn validate_sensors(
    values: &[SensorCapability],
    frame_ids: &BTreeSet<&str>,
) -> Result<(), ManifestError> {
    let mut ids = BTreeSet::new();
    for value in values {
        valid_token(&value.capability_id)?;
        valid_token(&value.modality)?;
        if !ids.insert(value.capability_id.as_str()) {
            return Err(ManifestError::DuplicateIdentity);
        }
        validate_status(value.status)?;
        validate_privacy_class(value.maximum_privacy_class)?;
        require_bounded(&value.coordinate_frames)?;
        unique_tokens(&value.coordinate_frames)?;
        require_known_frames(&value.coordinate_frames, frame_ids)?;
        if let Some(limits) = value.limits.clone() {
            StructuredValue::new(limits).map_err(|_| ManifestError::InvalidStructuredValue)?;
        }
    }
    Ok(())
}

fn validate_effectors(
    values: &[EffectorCapability],
    frame_ids: &BTreeSet<&str>,
) -> Result<(), ManifestError> {
    let mut ids = BTreeSet::new();
    for value in values {
        valid_token(&value.capability_id)?;
        valid_token(&value.effector_type)?;
        if !ids.insert(value.capability_id.as_str()) {
            return Err(ManifestError::DuplicateIdentity);
        }
        validate_status(value.status)?;
        require_bounded(&value.coordinate_frames)?;
        unique_tokens(&value.coordinate_frames)?;
        require_known_frames(&value.coordinate_frames, frame_ids)?;
        require_bounded(&value.protected_effect_classes)?;
        unique_tokens(&value.protected_effect_classes)?;
        if let Some(limits) = value.limits.clone() {
            StructuredValue::new(limits).map_err(|_| ManifestError::InvalidStructuredValue)?;
        }
    }
    Ok(())
}

fn validate_skills(values: &[SkillCapability]) -> Result<(), ManifestError> {
    let mut ids = BTreeSet::new();
    for value in values {
        valid_token(&value.skill_name)?;
        if !ids.insert(value.skill_name.as_str()) {
            return Err(ManifestError::DuplicateIdentity);
        }
        validate_status(value.status)?;
        require_bounded(&value.versions)?;
        if value.versions.is_empty() {
            return Err(ManifestError::MissingRequiredDomain);
        }
        unique_tokens(&value.versions)?;
        require_bounded(&value.procedure_ids)?;
        for procedure_id in &value.procedure_ids {
            if !is_uuid_v7(procedure_id) {
                return Err(ManifestError::InvalidReferencedId);
            }
        }
        if value.adapter_id.is_empty() && value.certificate_id.is_empty() {
            return Err(ManifestError::MissingSkillEvidence);
        }
        if !value.adapter_id.is_empty() {
            valid_token(&value.adapter_id)?;
        }
        if value.certificate_id.len() > MAX_OPAQUE_BYTES {
            return Err(ManifestError::MissingSkillEvidence);
        }
    }
    Ok(())
}

fn is_uuid_v7(value: &[u8]) -> bool {
    value.len() == 16 && value[6] >> 4 == 7 && value[8] >> 6 == 2
}

fn validate_frames(values: &[CoordinateFrameDefinition]) -> Result<BTreeSet<&str>, ManifestError> {
    if values.is_empty() {
        return Err(ManifestError::MissingRequiredDomain);
    }
    let mut frames = BTreeMap::new();
    for value in values {
        valid_token(&value.frame_id)?;
        if frames.insert(value.frame_id.as_str(), value).is_some() {
            return Err(ManifestError::DuplicateIdentity);
        }
        if value.parent_frame_id.is_empty() {
            if value.transform_from_parent.is_some() || !value.transform_evidence_id.is_empty() {
                return Err(ManifestError::InvalidFrameTransform);
            }
        } else {
            valid_token(&value.parent_frame_id)?;
            let pose = value
                .transform_from_parent
                .as_ref()
                .ok_or(ManifestError::InvalidFrameTransform)?;
            if value.transform_evidence_id.is_empty()
                || value.transform_evidence_id.len() > MAX_OPAQUE_BYTES
            {
                return Err(ManifestError::InvalidFrameTransform);
            }
            SpatialPoseValue::new(
                pose.coordinate_frame.clone(),
                [pose.position_x_m, pose.position_y_m, pose.position_z_m],
                [
                    pose.orientation_x,
                    pose.orientation_y,
                    pose.orientation_z,
                    pose.orientation_w,
                ],
                pose.covariance.clone(),
                pose.transform_version.clone(),
            )
            .map_err(|_| ManifestError::InvalidFrameTransform)?;
        }
    }
    let frame_ids = frames.keys().copied().collect::<BTreeSet<_>>();
    for frame in frames.values() {
        if !frame.parent_frame_id.is_empty() && !frame_ids.contains(frame.parent_frame_id.as_str())
        {
            return Err(ManifestError::UnknownFrame);
        }
        let mut seen = BTreeSet::new();
        let mut cursor = frame.frame_id.as_str();
        loop {
            if !seen.insert(cursor) {
                return Err(ManifestError::FrameCycle);
            }
            let current = frames.get(cursor).ok_or(ManifestError::UnknownFrame)?;
            if current.parent_frame_id.is_empty() {
                break;
            }
            cursor = current.parent_frame_id.as_str();
        }
    }
    Ok(frame_ids)
}

fn validate_privacy_classes(values: &[i32]) -> Result<(), ManifestError> {
    if values.is_empty() {
        return Err(ManifestError::MissingRequiredDomain);
    }
    let mut seen = BTreeSet::new();
    for value in values {
        validate_privacy_class(*value)?;
        if !seen.insert(*value) {
            return Err(ManifestError::DuplicateIdentity);
        }
    }
    Ok(())
}

fn validate_privacy_class(value: i32) -> Result<(), ManifestError> {
    match PrivacyClass::try_from(value) {
        Ok(PrivacyClass::Unspecified) | Err(_) => Err(ManifestError::InvalidEnum),
        Ok(_) => Ok(()),
    }
}

fn validate_status(value: i32) -> Result<(), ManifestError> {
    match CapabilityStatus::try_from(value) {
        Ok(CapabilityStatus::Unspecified) | Err(_) => Err(ManifestError::InvalidEnum),
        Ok(_) => Ok(()),
    }
}

fn validate_timestamp(value: &prost_types::Timestamp) -> Result<(), ManifestError> {
    let nanos = u32::try_from(value.nanos).map_err(|_| ManifestError::InvalidTimestamp)?;
    ExactTimestamp::new(value.seconds, nanos)
        .map(|_| ())
        .map_err(|_| ManifestError::InvalidTimestamp)
}

fn require_known_frames(
    values: &[String],
    frame_ids: &BTreeSet<&str>,
) -> Result<(), ManifestError> {
    if values
        .iter()
        .all(|value| frame_ids.contains(value.as_str()))
    {
        Ok(())
    } else {
        Err(ManifestError::UnknownFrame)
    }
}

fn unique_tokens(values: &[String]) -> Result<(), ManifestError> {
    let mut seen = BTreeSet::new();
    for value in values {
        valid_token(value)?;
        if !seen.insert(value.as_str()) {
            return Err(ManifestError::DuplicateIdentity);
        }
    }
    Ok(())
}

fn valid_token(value: &str) -> Result<(), ManifestError> {
    if value.is_empty()
        || value.len() > MAX_TOKEN_BYTES
        || value.trim() != value
        || !value.is_ascii()
        || value.bytes().any(|byte| byte.is_ascii_control())
    {
        Err(ManifestError::InvalidToken)
    } else {
        Ok(())
    }
}

fn digest(value: &[u8]) -> Result<(), ManifestError> {
    if value.len() == 32 {
        Ok(())
    } else {
        Err(ManifestError::InvalidDigest)
    }
}

fn require_bounded<T>(values: &[T]) -> Result<(), ManifestError> {
    if values.len() <= MAX_COLLECTION_ITEMS {
        Ok(())
    } else {
        Err(ManifestError::TooManyItems)
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one conservative matrix classifies every manifest capability domain"
)]
fn compatibility_diff(
    current: &ValidatedRobotManifest,
    next: &ValidatedRobotManifest,
) -> Result<CompatibilityDiff, ManifestError> {
    if current.identity.robot_id != next.identity.robot_id {
        return Err(ManifestError::RobotMismatch);
    }
    let changed_manifest = current.identity.manifest_version != next.identity.manifest_version
        || current.identity.storage_digest != next.identity.storage_digest;
    let mut changed_domains = BTreeSet::new();
    let mut additive = false;
    let mut restrictive = false;
    let mut indeterminate = false;

    opaque_change(
        current.manifest.embodiment_family != next.manifest.embodiment_family,
        ManifestDomain::Embodiment,
        &mut changed_domains,
        &mut indeterminate,
    );
    opaque_change(
        current.manifest.software_versions != next.manifest.software_versions,
        ManifestDomain::Software,
        &mut changed_domains,
        &mut indeterminate,
    );
    compare_status_keyed(
        &current.manifest.sensor_capabilities,
        &next.manifest.sensor_capabilities,
        |value| value.capability_id.as_str(),
        |value| value.status,
        |left, right| {
            left.capability_id == right.capability_id
                && left.modality == right.modality
                && left.coordinate_frames == right.coordinate_frames
                && left.limits == right.limits
                && left.maximum_privacy_class == right.maximum_privacy_class
        },
        ManifestDomain::Sensors,
        &mut changed_domains,
        &mut additive,
        &mut restrictive,
        &mut indeterminate,
    );
    compare_status_keyed(
        &current.manifest.effector_capabilities,
        &next.manifest.effector_capabilities,
        |value| value.capability_id.as_str(),
        |value| value.status,
        |left, right| {
            left.capability_id == right.capability_id
                && left.effector_type == right.effector_type
                && left.coordinate_frames == right.coordinate_frames
                && left.limits == right.limits
                && left.protected_effect_classes == right.protected_effect_classes
        },
        ManifestDomain::Effectors,
        &mut changed_domains,
        &mut additive,
        &mut restrictive,
        &mut indeterminate,
    );
    compare_status_keyed(
        &current.manifest.skills,
        &next.manifest.skills,
        |value| value.skill_name.as_str(),
        |value| value.status,
        |left, right| {
            left.skill_name == right.skill_name
                && left.versions == right.versions
                && left.procedure_ids == right.procedure_ids
                && left.adapter_id == right.adapter_id
                && left.certificate_id == right.certificate_id
        },
        ManifestDomain::Skills,
        &mut changed_domains,
        &mut additive,
        &mut restrictive,
        &mut indeterminate,
    );
    compare_keyed(
        &current.manifest.coordinate_frames,
        &next.manifest.coordinate_frames,
        |value| value.frame_id.as_str(),
        |left, right| left == right,
        ManifestDomain::Frames,
        &mut changed_domains,
        &mut additive,
        &mut restrictive,
        &mut indeterminate,
    );
    opaque_change(
        current.manifest.payload_and_reach_limits != next.manifest.payload_and_reach_limits,
        ManifestDomain::PayloadAndReach,
        &mut changed_domains,
        &mut indeterminate,
    );
    compare_sets(
        &current.manifest.supported_privacy_classes,
        &next.manifest.supported_privacy_classes,
        ManifestDomain::Privacy,
        &mut changed_domains,
        &mut additive,
        &mut restrictive,
    );
    compare_sets(
        &current.manifest.local_model_capabilities,
        &next.manifest.local_model_capabilities,
        ManifestDomain::LocalModels,
        &mut changed_domains,
        &mut additive,
        &mut restrictive,
    );
    opaque_change(
        current.manifest.network_capabilities != next.manifest.network_capabilities,
        ManifestDomain::Network,
        &mut changed_domains,
        &mut indeterminate,
    );
    opaque_change(
        current.manifest.safety_profile != next.manifest.safety_profile,
        ManifestDomain::Safety,
        &mut changed_domains,
        &mut indeterminate,
    );

    let kind = if indeterminate {
        CompatibilityKind::Indeterminate
    } else if additive && restrictive {
        CompatibilityKind::Mixed
    } else if additive {
        CompatibilityKind::Additive
    } else if restrictive {
        CompatibilityKind::Restrictive
    } else if changed_manifest {
        CompatibilityKind::Indeterminate
    } else {
        CompatibilityKind::Compatible
    };
    Ok(CompatibilityDiff {
        kind,
        changed_domains,
        changed_manifest,
    })
}

#[allow(clippy::too_many_arguments)]
fn compare_keyed<'a, T>(
    current: &'a [T],
    next: &'a [T],
    key: impl Fn(&'a T) -> &'a str,
    equal: impl Fn(&T, &T) -> bool,
    domain: ManifestDomain,
    changed: &mut BTreeSet<ManifestDomain>,
    additive: &mut bool,
    restrictive: &mut bool,
    indeterminate: &mut bool,
) {
    let current = current
        .iter()
        .map(|value| (key(value), value))
        .collect::<BTreeMap<_, _>>();
    let next = next
        .iter()
        .map(|value| (key(value), value))
        .collect::<BTreeMap<_, _>>();
    if next.keys().any(|key| !current.contains_key(key)) {
        changed.insert(domain);
        *additive = true;
    }
    if current.keys().any(|key| !next.contains_key(key)) {
        changed.insert(domain);
        *restrictive = true;
    }
    for (key, left) in &current {
        if let Some(right) = next.get(key) {
            if !equal(left, right) {
                changed.insert(domain);
                *indeterminate = true;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compare_status_keyed<'a, T>(
    current: &'a [T],
    next: &'a [T],
    key: impl Fn(&'a T) -> &'a str,
    status: impl Fn(&T) -> i32,
    equal_except_status: impl Fn(&T, &T) -> bool,
    domain: ManifestDomain,
    changed: &mut BTreeSet<ManifestDomain>,
    additive: &mut bool,
    restrictive: &mut bool,
    indeterminate: &mut bool,
) {
    let current = current
        .iter()
        .map(|value| (key(value), value))
        .collect::<BTreeMap<_, _>>();
    let next = next
        .iter()
        .map(|value| (key(value), value))
        .collect::<BTreeMap<_, _>>();
    if next.keys().any(|key| !current.contains_key(key)) {
        changed.insert(domain);
        *additive = true;
    }
    if current.keys().any(|key| !next.contains_key(key)) {
        changed.insert(domain);
        *restrictive = true;
    }
    for (key, left) in &current {
        let Some(right) = next.get(key) else {
            continue;
        };
        let left_status = status(left);
        let right_status = status(right);
        if left_status == right_status && equal_except_status(left, right) {
            continue;
        }
        changed.insert(domain);
        if !equal_except_status(left, right) {
            *indeterminate = true;
            continue;
        }
        match (status_rank(left_status), status_rank(right_status)) {
            (Some(left), Some(right)) if right > left => *additive = true,
            (Some(left), Some(right)) if right < left => *restrictive = true,
            _ => *indeterminate = true,
        }
    }
}

fn status_rank(value: i32) -> Option<u8> {
    match CapabilityStatus::try_from(value).ok()? {
        CapabilityStatus::Available => Some(3),
        CapabilityStatus::Degraded => Some(2),
        CapabilityStatus::Unavailable => Some(1),
        CapabilityStatus::Revoked => Some(0),
        CapabilityStatus::Unspecified => None,
    }
}

fn compare_sets<T: Ord>(
    current: &[T],
    next: &[T],
    domain: ManifestDomain,
    changed: &mut BTreeSet<ManifestDomain>,
    additive: &mut bool,
    restrictive: &mut bool,
) {
    let current = current.iter().collect::<BTreeSet<_>>();
    let next = next.iter().collect::<BTreeSet<_>>();
    if next.difference(&current).next().is_some() {
        changed.insert(domain);
        *additive = true;
    }
    if current.difference(&next).next().is_some() {
        changed.insert(domain);
        *restrictive = true;
    }
}

fn opaque_change(
    differs: bool,
    domain: ManifestDomain,
    changed: &mut BTreeSet<ManifestDomain>,
    indeterminate: &mut bool,
) {
    if differs {
        changed.insert(domain);
        *indeterminate = true;
    }
}
