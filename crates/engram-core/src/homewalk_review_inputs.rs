//! Closed review inputs. Decoding never authenticates a source or qualifies a
//! Claim, measurement, identity, teaching instruction or canonical owner effect.

use crate::event::{
    EventSchemaRegistration, PayloadResource, PayloadResourceLimits, PayloadValidationError,
    PayloadValidator, DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};

/// Explicit v2 source composition. Existing registrations retain their exact
/// descriptor/validator pins, while the full nine-entry registry gets its own
/// immutable identity. Never substitute this for an original v1 receipt.
#[must_use]
pub fn reviewed_source_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::LazyLock<Vec<EventSchemaRegistration<'static>>> =
        std::sync::LazyLock::new(|| {
            crate::homewalk_admission::source_schema_registrations()
                .iter()
                .chain(review_input_schema_registrations())
                .copied()
                .collect()
        });
    REGISTRATIONS.as_slice()
}
use crate::homewalk_demo::{
    decode_closed, opaque_id, require, selections, uuid_v7, ContractError, MAX_COMMAND_BYTES,
};
use crate::proto::{
    homewalk_predicate_teaching::TaughtValue, HomewalkCandidateReference,
    HomewalkIdentityMappingEffect, HomewalkObservationMeasurement,
    HomewalkObservedIdentityDeclaration, HomewalkPredicateTeaching, Region3D,
};
use prost::encoding::decode_varint;
use sha2::{Digest, Sha256};

/// Separate additive profile. The original five-entry source registry and
/// one-entry model-binding registry retain their exact identities. Schema
/// registration alone never admits these source roles or enables owner effects.
#[must_use]
pub fn review_input_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::LazyLock<[EventSchemaRegistration<'static>; 4]> =
        std::sync::LazyLock::new(|| {
            [
                registration(
                    "engram.homewalk.identity.observed",
                    "type.googleapis.com/engram.v1.HomewalkObservedIdentityDeclaration",
                    "homewalk-observed-identity-v1",
                    |wire, limits| validate(wire, Node::Declaration, limits),
                ),
                registration(
                    "engram.homewalk.identity.mapping.recorded",
                    "type.googleapis.com/engram.v1.HomewalkIdentityMappingEffect",
                    "homewalk-identity-effect-v1",
                    |wire, limits| validate(wire, Node::Effect, limits),
                ),
                registration(
                    "engram.homewalk.predicate.taught",
                    "type.googleapis.com/engram.v1.HomewalkPredicateTeaching",
                    "homewalk-predicate-teaching-v1",
                    |wire, limits| validate(wire, Node::Teaching, limits),
                ),
                registration(
                    "engram.homewalk.observation.measured",
                    "type.googleapis.com/engram.v1.HomewalkObservationMeasurement",
                    "homewalk-observation-measurement-v1",
                    |wire, limits| validate(wire, Node::Measurement, limits),
                ),
            ]
        });
    REGISTRATIONS.as_slice()
}

fn registration(
    event_type: &'static str,
    payload_type_url: &'static str,
    schema_version: &'static str,
    validator: PayloadValidator,
) -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type,
        payload_type_url,
        schema_version,
        validator,
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../proto/compatibility/draft-baselines/0013-homewalk-review-inputs.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!(
            "../../../config/schema-registry/homewalk-review-inputs-v1-validator.json"
        ))
        .into(),
    }
}

fn validate(
    wire: &[u8],
    node: Node,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    wire_check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, node, 1, &mut 0, limits)?;
    let result = match node {
        Node::Declaration => decode_observed_identity_declaration(wire).map(|_| ()),
        Node::Effect => decode_identity_mapping_effect(wire).map(|_| ()),
        Node::Teaching => decode_predicate_teaching(wire).map(|_| ()),
        Node::Measurement => decode_observation_measurement(wire).map(|_| ()),
        _ => return Err(closed_error()),
    };
    result.map_err(|_| closed_error())
}

/// Session-local `PUBLIC_OBSERVED` assertion, not an identity resolution.
pub const IDENTITY_DECLARATION_VERSION: &str = "engram.homewalk-observed-identity/v1";
/// Actual canonical SUBJECT identity owner effects, not allocation instructions.
pub const IDENTITY_EFFECT_VERSION: &str = "engram.homewalk-identity-effect/v1";
/// Explicit HUMAN teaching; identity decisions remain a different contract.
pub const TEACHING_VERSION: &str = "engram.homewalk-predicate-teaching/v1";
/// Explicit measurements, not an attestation of qualified precision.
pub const MEASUREMENT_VERSION: &str = "engram.homewalk-observation-measurement/v1";

/// Decode explicit measurement inputs without trusting their author or accuracy.
/// Missing optional uncertainty remains absent, never an implicit measured zero.
///
/// # Errors
/// Rejects wrong artifact kinds, time/frame mismatches and unbounded geometry.
pub fn decode_observation_measurement(
    wire: &[u8],
) -> Result<HomewalkObservationMeasurement, ContractError> {
    preflight(wire, Node::Measurement)?;
    let value: HomewalkObservationMeasurement = decode_closed(wire)?;
    version(&value.contract_version, MEASUREMENT_VERSION)?;
    candidate(required(value.candidate.as_ref())?)?;
    selections(&value.source_evidence)?;
    for (artifact, kind) in [
        (&value.clock_qualification, 11),
        (&value.frame_qualification, 12),
        (&value.quality_profile, 7),
    ] {
        crate::homewalk_operations::artifact(required(artifact.as_ref())?, kind)?;
    }
    check(opaque_id(&value.source_frame))?;
    let measured = required(value.measured_at.as_ref())?;
    crate::homewalk_operations::timestamp(measured)?;
    let valid = required(value.measurement_valid_time.as_ref())?;
    crate::homewalk_operations::interval(valid)?;
    let key = |time: &prost_types::Timestamp| (time.seconds, time.nanos);
    check(
        key(required(valid.start.as_ref())?) <= key(measured)
            && valid
                .end
                .as_ref()
                .is_none_or(|end| key(measured) < key(end)),
    )?;
    for (bounds, error) in [
        (&value.subject_bounds, value.subject_error_bound_m),
        (&value.reference_bounds, value.reference_error_bound_m),
    ] {
        measured_bounds(bounds.as_ref(), error, &value.source_frame)?;
    }
    Ok(value)
}

fn measured_bounds(
    bounds: Option<&Region3D>,
    error: Option<f64>,
    frame: &str,
) -> Result<(), ContractError> {
    match (bounds, error) {
        (None, None) => Ok(()),
        (Some(bounds), Some(error)) => check(
            error.is_finite()
                && error >= 0.0
                && bounds.coordinate_frame == frame
                && [
                    bounds.min_x_m,
                    bounds.min_y_m,
                    bounds.min_z_m,
                    bounds.max_x_m,
                    bounds.max_y_m,
                    bounds.max_z_m,
                ]
                .iter()
                .all(|value| value.is_finite())
                && bounds.min_x_m <= bounds.max_x_m
                && bounds.min_y_m <= bounds.max_y_m
                && bounds.min_z_m <= bounds.max_z_m,
        ),
        _ => Err(ContractError::InvalidArgument),
    }
}

/// Decode a typed assertion, not its HUMAN signature or current Review grant.
///
/// # Errors
/// Rejects observation predicates, untyped values and invalid scope/time/sources.
pub fn decode_predicate_teaching(wire: &[u8]) -> Result<HomewalkPredicateTeaching, ContractError> {
    preflight(wire, Node::Teaching)?;
    let value: HomewalkPredicateTeaching = decode_closed(wire)?;
    version(&value.contract_version, TEACHING_VERSION)?;
    candidate(required(value.candidate.as_ref())?)?;
    crate::homewalk_operations::scope(required(value.scope.as_ref())?)?;
    crate::homewalk_operations::interval(required(value.world_valid_time.as_ref())?)?;
    selections(&value.source_evidence)?;
    check(
        opaque_id(&value.subject_external_id)
            && matches!(value.predicate.as_str(), "owned_by" | "normal_location")
            && (value.supersedes_teaching_event_id.is_empty()
                || uuid_v7(&value.supersedes_teaching_event_id)),
    )?;
    check(match &value.taught_value {
        Some(TaughtValue::ExternalEntityValue(id)) => opaque_id(id),
        Some(TaughtValue::CanonicalEntityId(id)) => uuid_v7(id),
        None => false,
    })?;
    Ok(value)
}

/// Decode a receipt shape; the receiving owner must verify every actual effect.
///
/// # Errors
/// Rejects invented value-slot assessments, missing or inconsistent effect IDs.
pub fn decode_identity_mapping_effect(
    wire: &[u8],
) -> Result<HomewalkIdentityMappingEffect, ContractError> {
    preflight(wire, Node::Effect)?;
    let value: HomewalkIdentityMappingEffect = decode_closed(wire)?;
    version(&value.contract_version, IDENTITY_EFFECT_VERSION)?;
    let reference = required(value.candidate.as_ref())?;
    candidate(reference)?;
    check(
        value.slot == 1
            && (1..=2).contains(&value.identity_kind)
            && opaque_id(&value.producer_namespace)
            && opaque_id(&value.external_identity_id)
            && (1..=4).contains(&value.decision),
    )?;
    let mut seen = std::collections::BTreeSet::new();
    for id in [
        &reference.candidate_batch_event_id,
        &value.declaration_event_id,
        &value.assessment_event_id,
        &value.review_event_id,
        &value.observed_entity_id,
        &value.identity_hypothesis_id,
    ] {
        check(uuid_v7(id) && seen.insert(id))?;
    }
    for id in [
        &value.identity_resolution_id,
        &value.entity_merge_id,
        &value.compensation_split_id,
        &value.supersedes_mapping_receipt_event_id,
    ] {
        check(id.is_empty() || (uuid_v7(id) && seen.insert(id)))?;
    }
    check(
        value.identity_resolution_id.is_empty() == (value.decision == 3)
            && value.entity_merge_id.is_empty() == (value.decision != 2)
            && (value.compensation_split_id.is_empty()
                || !value.supersedes_mapping_receipt_event_id.is_empty()),
    )?;
    Ok(value)
}

/// Decode an assertion whose native provenance still requires owner verification.
///
/// # Errors
/// Rejects unsupported versions, unbounded/non-profile wire and invalid bindings.
pub fn decode_observed_identity_declaration(
    wire: &[u8],
) -> Result<HomewalkObservedIdentityDeclaration, ContractError> {
    preflight(wire, Node::Declaration)?;
    let value: HomewalkObservedIdentityDeclaration = decode_closed(wire)?;
    version(&value.contract_version, IDENTITY_DECLARATION_VERSION)?;
    candidate(required(value.candidate.as_ref())?)?;
    check(
        (1..=2).contains(&value.slot)
            && (1..=2).contains(&value.identity_kind)
            && opaque_id(&value.external_identity_id),
    )?;
    selections(&value.observed_sources)?;
    Ok(value)
}

fn candidate(value: &HomewalkCandidateReference) -> Result<(), ContractError> {
    check(
        opaque_id(&value.source_session_id)
            && value.source_package_sha256.len() == 32
            && value.imported_revision > 0
            && uuid_v7(&value.candidate_batch_event_id)
            && value.candidate_batch_sha256.len() == 32
            && opaque_id(&value.external_candidate_id)
            && value.candidate_sha256.len() == 32,
    )
}

fn required<T>(value: Option<&T>) -> Result<&T, ContractError> {
    value.ok_or(ContractError::InvalidArgument)
}

fn check(value: bool) -> Result<(), ContractError> {
    require(value, ContractError::InvalidArgument)
}

fn version(actual: &str, expected: &str) -> Result<(), ContractError> {
    require(actual == expected, ContractError::UnsupportedContract)
}

#[derive(Clone, Copy)]
enum Node {
    ImageIdentity,
    ImageCorrection,
    NormalLocationCorrection,
    EntityValue,
    ImageTeaching,
    TeachingImage,
    ImageEntityIntent,
    NamedImageEntity,
    ImagePoint,
    HumanTeachingAssertion,
    Declaration,
    Effect,
    Teaching,
    Measurement,
    Candidate,
    Selection,
    Scope,
    Interval,
    Timestamp,
    Artifact,
    ArtifactVersion,
    Region,
}

// One new private root, not a new legacy registration. Nesting and aggregate
// fields are charged to the whole wrapper before any generated allocation.
pub(crate) fn preflight_human_teaching(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    wire_check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, Node::HumanTeachingAssertion, 1, &mut 0, limits)
}

pub(crate) fn preflight_image_teaching(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    wire_check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, Node::ImageTeaching, 1, &mut 0, limits)
}

pub(crate) fn preflight_image_identity(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    wire_check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, Node::ImageIdentity, 1, &mut 0, limits)
}

pub(crate) fn preflight_image_correction(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    wire_check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, Node::ImageCorrection, 1, &mut 0, limits)
}

// Reject unknown paths and budget field occurrences before allocating generated
// messages. All strings/byte fields in this profile fit within 256 bytes.
fn preflight(wire: &[u8], node: Node) -> Result<(), ContractError> {
    check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, node, 1, &mut 0, DEFAULT_PAYLOAD_RESOURCE_LIMITS)
        .map_err(|_| ContractError::InvalidArgument)
}

fn closed_error() -> PayloadValidationError {
    PayloadValidationError::SchemaViolation("closed_homewalk_review_input")
}

fn wire_check(condition: bool) -> Result<(), PayloadValidationError> {
    if condition {
        Ok(())
    } else {
        Err(closed_error())
    }
}

fn resource(
    actual: usize,
    maximum: usize,
    resource: PayloadResource,
) -> Result<(), PayloadValidationError> {
    if actual <= maximum {
        Ok(())
    } else {
        Err(PayloadValidationError::ResourceLimit {
            resource,
            actual,
            maximum,
        })
    }
}

fn scan(
    mut wire: &[u8],
    node: Node,
    depth: usize,
    count: &mut usize,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    resource(
        depth,
        limits.max_nesting_depth.min(8),
        PayloadResource::NestingDepth,
    )?;
    while !wire.is_empty() {
        *count += 1;
        resource(
            *count,
            limits.max_collection_items.min(4096),
            PayloadResource::CollectionItems,
        )?;
        let key = decode_varint(&mut wire).map_err(|_| closed_error())?;
        let (kind, child) = match (node, key >> 3) {
            (Node::ImageIdentity | Node::ImageCorrection | Node::ImageTeaching, 2)
            | (Node::Teaching, 3) => (2, Some(Node::Scope)),
            (Node::ImageCorrection, 7) => (2, Some(Node::NormalLocationCorrection)),
            (Node::NormalLocationCorrection, 3) => (2, Some(Node::EntityValue)),
            (Node::ImageIdentity | Node::ImageTeaching, 5) => (2, Some(Node::TeachingImage)),
            (Node::ImageIdentity, 7) => (2, Some(Node::ImageEntityIntent)),
            (Node::ImageTeaching, 6 | 7) => (2, Some(Node::ImageEntityIntent)),
            (Node::ImageEntityIntent, 1) => (2, Some(Node::NamedImageEntity)),
            (Node::ImageEntityIntent, 3) => (2, Some(Node::ImagePoint)),
            (Node::HumanTeachingAssertion, 2) => (2, Some(Node::Teaching)),
            (Node::Declaration | Node::Effect | Node::Teaching | Node::Measurement, 2) => {
                (2, Some(Node::Candidate))
            }
            (Node::TeachingImage, 1)
            | (Node::Declaration, 6)
            | (Node::Teaching, 9)
            | (Node::Measurement, 3) => (2, Some(Node::Selection)),
            (Node::Measurement, 4..=6) => (2, Some(Node::Artifact)),
            (Node::Measurement, 8) | (Node::Interval, 1 | 2) => (2, Some(Node::Timestamp)),
            (Node::ImageCorrection | Node::ImageTeaching | Node::Teaching, 8)
            | (Node::NamedImageEntity, 2)
            | (Node::Measurement | Node::Scope, 9) => (2, Some(Node::Interval)),
            (Node::Measurement, 11 | 12) => (2, Some(Node::Region)),
            (Node::ImageCorrection | Node::ImageTeaching, 9)
            | (Node::ImagePoint, 1 | 2)
            | (Node::HumanTeachingAssertion, 3)
            | (Node::Measurement, 13 | 14)
            | (Node::Region, 2..=7) => (1, None),
            (Node::Artifact, 2) => (2, Some(Node::ArtifactVersion)),
            (Node::ImageIdentity, 6)
            | (Node::TeachingImage, 5 | 6)
            | (Node::Timestamp, 1 | 2)
            | (Node::Scope, 11)
            | (Node::Measurement, 10)
            | (Node::Artifact, 1 | 3)
            | (Node::Declaration, 3 | 4)
            | (Node::Effect, 7 | 8 | 12)
            | (Node::Candidate, 3)
            | (Node::Selection, 2) => (0, None),
            (Node::ImageIdentity, 1 | 3 | 4)
            | (Node::ImageTeaching, 1 | 3 | 4 | 10)
            | (Node::ImageCorrection, 1 | 3..=6 | 10)
            | (Node::NormalLocationCorrection, 1 | 2)
            | (Node::TeachingImage, 2..=4)
            | (Node::ImageEntityIntent, 2)
            | (Node::Declaration, 1 | 5)
            | (Node::Candidate, 1 | 2 | 4..=7)
            | (
                Node::EntityValue
                | Node::NamedImageEntity
                | Node::HumanTeachingAssertion
                | Node::Selection
                | Node::Region,
                1,
            )
            | (Node::Effect, 1 | 3..=6 | 9..=11 | 13..=16)
            | (Node::Teaching, 1 | 4..=7 | 10)
            | (Node::Scope, 1..=8 | 10)
            | (Node::Measurement, 1 | 7)
            | (Node::ArtifactVersion, 1..=3) => (2, None),
            _ => return Err(closed_error()),
        };
        wire_check(key & 7 == kind)?;
        if kind == 1 {
            wire_check(wire.len() >= 8)?;
            wire = &wire[8..];
            continue;
        }
        let value = decode_varint(&mut wire).map_err(|_| closed_error())?;
        if kind == 0 {
            continue;
        }
        let length = usize::try_from(value).map_err(|_| closed_error())?;
        wire_check(length <= wire.len())?;
        let (field, rest) = wire.split_at(length);
        wire = rest;
        if let Some(child) = child {
            scan(field, child, depth + 1, count, limits)?;
        } else {
            wire_check(length <= 256)?;
        }
    }
    Ok(())
}
