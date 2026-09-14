//! Same-author HUMAN testimony correction; no source permission or effects.

use crate::event::{
    EventSchemaRegistration, PayloadValidationError, DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};
use crate::homewalk_demo::{decode_closed, opaque_id, require, uuid_v7, ContractError};
use crate::homewalk_operations::{interval, scope};
use crate::homewalk_review_inputs::preflight_image_correction;
use crate::proto::{scalar_value::Value, HomewalkHumanImageCorrection};
use sha2::{Digest, Sha256};

/// An explicit new local payload, leaving the original teaching schema closed.
pub const VERSION: &str = "engram.homewalk-human-image-correction/v1";

/// Independently pinned schema; registration grants no source-policy permission.
#[must_use]
pub fn image_correction_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                event_type: "engram.homewalk.human.image.teaching.corrected",
                payload_type_url: "type.googleapis.com/engram.v1.HomewalkHumanImageCorrection",
                schema_version: "homewalk-human-image-correction-v1",
                validator: |wire, limits| {
                    preflight_image_correction(wire, limits)?;
                    decode_human_image_correction(wire).map(|_| ()).map_err(|_| {
                        PayloadValidationError::SchemaViolation("closed_homewalk_human_image_correction")
                    })
                },
                descriptor_sha256: Sha256::digest(include_bytes!("../../../proto/compatibility/draft-baselines/0022-homewalk-image-correction.binpb")).into(),
                validator_manifest_sha256: Sha256::digest(include_bytes!("../../../config/schema-registry/homewalk-image-correction-v1-validator.json")).into(),
            }]
        });
    REGISTRATIONS.as_slice()
}

/// Decode exact intent without resolving protected originals or authorizing it.
///
/// # Errors
/// Refuses unsupported versions, missing intent, alternate predicates/value kinds,
/// non-finite or absent confidence, invalid time/scope/IDs and unbounded wire.
pub fn decode_human_image_correction(
    wire: &[u8],
) -> Result<HomewalkHumanImageCorrection, ContractError> {
    preflight_image_correction(wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS)
        .map_err(|_| ContractError::InvalidArgument)?;
    let value: HomewalkHumanImageCorrection = decode_closed(wire)?;
    require(
        value.contract_version == VERSION,
        ContractError::UnsupportedContract,
    )?;
    scope(value.scope.as_ref().ok_or(ContractError::InvalidArgument)?)?;
    interval(
        value
            .world_valid_time
            .as_ref()
            .ok_or(ContractError::InvalidArgument)?,
    )?;
    let correction = value
        .correction
        .as_ref()
        .ok_or(ContractError::InvalidArgument)?;
    let Some(Value::EntityId(place)) = correction
        .corrected_value
        .as_ref()
        .and_then(|scalar| scalar.value.as_ref())
    else {
        return Err(ContractError::InvalidArgument);
    };
    require(
        [
            &value.source_import_id,
            &value.image_assertion_event_id,
            &value.target_claim_id,
            &correction.subject_entity_id,
            place,
        ]
        .iter()
        .all(|id| uuid_v7(id))
            && value.source_import_request_sha256.len() == 32
            && correction.predicate == "normal_location"
            && value
                .initial_confidence
                .is_some_and(|v| v.is_finite() && (0.0..=1.0).contains(&v))
            && opaque_id(&value.reason)
            && value.reason.trim() == value.reason,
        ContractError::InvalidArgument,
    )?;
    Ok(value)
}
