//! Candidate-free HUMAN decisions over exact retained image evidence.

use crate::event::{
    EventSchemaRegistration, PayloadValidationError, DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};
use crate::homewalk_demo::{decode_closed, opaque_id, require, selections, uuid_v7, ContractError};
use crate::homewalk_operations::{interval, scope};
use crate::homewalk_review_inputs::preflight_image_teaching;
use crate::proto::{
    homewalk_image_entity_intent::Decision, HomewalkHumanImageTeaching, HomewalkImageEntityIntent,
    HomewalkTeachingImage,
};
use sha2::{Digest, Sha256};

/// Explicit additive local payload, independent of the previous teaching profile.
pub const VERSION: &str = "engram.homewalk-human-image-teaching/v1";

/// Independently pinned one-entry profile; never an implicit old-registry upgrade.
#[must_use]
pub fn image_teaching_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
            event_type: "engram.homewalk.human.image.teaching.asserted",
            payload_type_url: "type.googleapis.com/engram.v1.HomewalkHumanImageTeaching",
            schema_version: "homewalk-human-image-teaching-v1",
            validator: |wire, limits| {
                preflight_image_teaching(wire, limits)?;
                decode_human_image_teaching(wire).map(|_| ()).map_err(|_| {
                    PayloadValidationError::SchemaViolation("closed_homewalk_human_image_teaching")
                })
            },
            descriptor_sha256: Sha256::digest(include_bytes!("../../../proto/compatibility/draft-baselines/0019-homewalk-image-teaching.binpb")).into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!("../../../config/schema-registry/homewalk-image-teaching-v1-validator.json")).into(),
        }]
        });
    REGISTRATIONS.as_slice()
}

/// Decode the closed HUMAN intent without authenticating it or creating effects.
///
/// # Errors
/// Rejects unsupported or malformed payloads.
pub fn decode_human_image_teaching(
    wire: &[u8],
) -> Result<HomewalkHumanImageTeaching, ContractError> {
    preflight_image_teaching(wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS)
        .map_err(|_| ContractError::InvalidArgument)?;
    let value: HomewalkHumanImageTeaching = decode_closed(wire)?;
    require(
        value.contract_version == VERSION,
        ContractError::UnsupportedContract,
    )?;
    scope(required(value.scope.as_ref())?)?;
    interval(required(value.world_valid_time.as_ref())?)?;
    require(
        uuid_v7(&value.source_import_id)
            && value.source_import_request_sha256.len() == 32
            && value.predicate == "normal_location"
            && value
                .initial_confidence
                .is_some_and(|v| v.is_finite() && (0.0..=1.0).contains(&v)),
        ContractError::InvalidArgument,
    )?;
    validate_image(required(value.image.as_ref())?)?;
    validate_intent(required(value.object.as_ref())?)?;
    validate_intent(required(value.place.as_ref())?)?;
    Ok(value)
}

pub(crate) fn validate_image(image: &HomewalkTeachingImage) -> Result<(), ContractError> {
    selections(std::slice::from_ref(required(image.source.as_ref())?))?;
    require(
        [
            &image.message_wire_sha256,
            &image.header_wire_sha256,
            &image.pixel_payload_sha256,
        ]
        .iter()
        .all(|hash| hash.len() == 32)
            && (1..=16_384).contains(&image.width)
            && (1..=16_384).contains(&image.height)
            && u64::from(image.width) * u64::from(image.height) <= 16_777_216,
        ContractError::InvalidArgument,
    )
}

fn required<T>(value: Option<&T>) -> Result<&T, ContractError> {
    value.ok_or(ContractError::InvalidArgument)
}

pub(crate) fn validate_intent(value: &HomewalkImageEntityIntent) -> Result<(), ContractError> {
    match required(value.decision.as_ref())? {
        Decision::CreateDistinct(named) => {
            require(
                opaque_id(&named.name) && named.name.trim() == named.name,
                ContractError::InvalidArgument,
            )?;
            let validity = required(named.alias_valid_time.as_ref())?;
            interval(validity)?;
            require(
                validity
                    .start
                    .iter()
                    .chain(&validity.end)
                    .all(|t| t.nanos % 1000 == 0),
                ContractError::InvalidArgument,
            )?;
        }
        Decision::SelectExistingEntityId(id) => {
            require(uuid_v7(id), ContractError::InvalidArgument)?;
        }
    }
    if let Some(point) = &value.image_point {
        require(
            [point.x, point.y]
                .iter()
                .all(|v| v.is_some_and(|v| v.is_finite() && (0.0..=1.0).contains(&v))),
            ContractError::InvalidArgument,
        )?;
    }
    Ok(())
}
