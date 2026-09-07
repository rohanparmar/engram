//! Separate HUMAN assertion shape, never authentication or qualification.

use crate::homewalk_demo::{decode_closed, require, ContractError};
use crate::homewalk_review_inputs::{decode_predicate_teaching, preflight_human_teaching};
use crate::proto::HomewalkHumanTeachingAssertion;
use prost::Message;
use sha2::{Digest, Sha256};

use crate::event::{
    EventSchemaRegistration, PayloadValidationError, DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};

/// A new HUMAN-signed Event carries this explicit prior; old teaching stays v1.
pub const VERSION: &str = "engram.homewalk-human-teaching-assertion/v1";

/// Separate one-entry profile; registration does not activate any source role.
/// Never insert it into a previously receipted five- or nine-entry registry.
#[must_use]
pub fn human_teaching_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                event_type: "engram.homewalk.human.teaching.asserted",
                payload_type_url: "type.googleapis.com/engram.v1.HomewalkHumanTeachingAssertion",
                schema_version: "homewalk-human-teaching-assertion-v1",
                validator: |wire, limits| {
                    preflight_human_teaching(wire, limits)?;
                    decode_human_teaching_assertion(wire)
                        .map(|_| ())
                        .map_err(|_| {
                            PayloadValidationError::SchemaViolation(
                                "closed_homewalk_human_teaching",
                            )
                        })
                },
                descriptor_sha256: Sha256::digest(include_bytes!(
                "../../../proto/compatibility/draft-baselines/0014-homewalk-human-teaching.binpb"
            ))
                .into(),
                validator_manifest_sha256: Sha256::digest(include_bytes!(
                    "../../../config/schema-registry/homewalk-human-teaching-v1-validator.json"
                ))
                .into(),
            }]
        });
    REGISTRATIONS.as_slice()
}

/// Decode an attributed prior without inventing confidence or trusting its author.
/// The complete enclosing Event must be newly signed, never rewritten or normalized.
///
/// # Errors
/// Rejects noncanonical payloads, invalid teaching and absent/nonfinite/out-of-range priors.
pub fn decode_human_teaching_assertion(
    wire: &[u8],
) -> Result<HomewalkHumanTeachingAssertion, ContractError> {
    preflight_human_teaching(wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS)
        .map_err(|_| ContractError::InvalidArgument)?;
    let value: HomewalkHumanTeachingAssertion = decode_closed(wire)?;
    require(
        value.contract_version == VERSION,
        ContractError::UnsupportedContract,
    )?;
    require(
        value
            .initial_confidence
            .is_some_and(|confidence| confidence.is_finite() && (0.0..=1.0).contains(&confidence)),
        ContractError::InvalidArgument,
    )?;
    let teaching = value
        .teaching
        .as_ref()
        .ok_or(ContractError::InvalidArgument)?;
    decode_predicate_teaching(&teaching.encode_to_vec())?;
    Ok(value)
}
