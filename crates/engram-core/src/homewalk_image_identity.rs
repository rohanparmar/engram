//! Candidate-free HUMAN identity intent over exact retained image evidence.

use crate::event::{
    EventSchemaRegistration, PayloadValidationError, DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};
use crate::homewalk_demo::{decode_closed, require, uuid_v7, ContractError};
use crate::homewalk_image_teaching::{validate_image, validate_intent};
use crate::homewalk_operations::scope;
use crate::homewalk_review_inputs::preflight_image_identity;
use crate::proto::{EntityType, HomewalkHumanImageIdentity};
use sha2::{Digest, Sha256};

/// Separate payload identity; no change to the existing teaching contract.
pub const VERSION: &str = "engram.homewalk-human-image-identity/v1";

/// Independent one-entry source profile; existing registries remain immutable.
#[must_use]
pub fn image_identity_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
            event_type: "engram.homewalk.human.image.identity.asserted",
            payload_type_url: "type.googleapis.com/engram.v1.HomewalkHumanImageIdentity",
            schema_version: "homewalk-human-image-identity-v1",
            validator: |wire, limits| {
                preflight_image_identity(wire, limits)?;
                decode_human_image_identity(wire).map(|_| ()).map_err(|_| {
                    PayloadValidationError::SchemaViolation("closed_homewalk_human_image_identity")
                })
            },
            descriptor_sha256: Sha256::digest(include_bytes!("../../../proto/compatibility/draft-baselines/0023-homewalk-image-identity.binpb")).into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!("../../../config/schema-registry/homewalk-image-identity-v1-validator.json")).into(),
        }]
        });
    REGISTRATIONS.as_slice()
}

/// Decode an identity decision without authenticating it or creating effects.
///
/// # Errors
/// Rejects malformed, unsupported, unbounded or non-object/place input.
pub fn decode_human_image_identity(
    wire: &[u8],
) -> Result<HomewalkHumanImageIdentity, ContractError> {
    preflight_image_identity(wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS)
        .map_err(|_| ContractError::InvalidArgument)?;
    let value: HomewalkHumanImageIdentity = decode_closed(wire)?;
    require(
        value.contract_version == VERSION,
        ContractError::UnsupportedContract,
    )?;
    scope(value.scope.as_ref().ok_or(ContractError::InvalidArgument)?)?;
    require(
        uuid_v7(&value.source_import_id)
            && value.source_import_request_sha256.len() == 32
            && matches!(
                EntityType::try_from(value.entity_type),
                Ok(EntityType::ObjectInstance | EntityType::Place)
            ),
        ContractError::InvalidArgument,
    )?;
    validate_image(value.image.as_ref().ok_or(ContractError::InvalidArgument)?)?;
    validate_intent(
        value
            .identity
            .as_ref()
            .ok_or(ContractError::InvalidArgument)?,
    )?;
    Ok(value)
}
