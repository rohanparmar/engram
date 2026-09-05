//! Closed local model registration metadata. No activation, qualification,
//! source permission, Claim or Belief follows from decoding this assertion.

use crate::claim::ProposerVersion;
use crate::event::{
    EventSchemaRegistration, PayloadResource, PayloadResourceLimits, PayloadValidationError,
    DEFAULT_PAYLOAD_RESOURCE_LIMITS,
};
use crate::homewalk_demo::{decode_closed, uuid_v7, ContractError, MAX_COMMAND_BYTES};
use crate::proto::{HomewalkModelBinding, ModelCapability, PrivacyClass};
use prost::encoding::decode_varint;
use sha2::{Digest, Sha256};

/// New local profile; existing `ModelManifest` consumers retain their semantics.
pub const BINDING_VERSION: &str = "engram.homewalk-model-binding/v1";

/// Payload shape only. Registration is a separate privileged local owner call;
/// never add this to an unprivileged Homewalk source-admission route.
#[must_use]
pub fn model_binding_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: "engram.homewalk.model.binding.recorded",
        payload_type_url: "type.googleapis.com/engram.v1.HomewalkModelBinding",
        schema_version: "homewalk-model-binding-v1",
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../proto/compatibility/draft-baselines/0012-homewalk-model-binding.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!(
            "../../../config/schema-registry/homewalk-model-binding-v1-validator.json"
        ))
        .into(),
        validator: validate_payload,
    }
}

fn validate_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, limits)?;
    decode_model_binding(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

/// Decode a bounded, known-only local manifest binding.
///
/// # Errors
/// Rejects malformed identifiers/versions, unrestricted metadata, non-proposal
/// roles, unsupported wire and missing immutable artifact identity.
pub fn decode_model_binding(wire: &[u8]) -> Result<HomewalkModelBinding, ContractError> {
    preflight(wire, DEFAULT_PAYLOAD_RESOURCE_LIMITS).map_err(|_| ContractError::InvalidArgument)?;
    let value: HomewalkModelBinding = decode_closed(wire)?;
    if value.contract_version != BINDING_VERSION {
        return Err(ContractError::UnsupportedContract);
    }
    let manifest = value
        .manifest
        .as_ref()
        .ok_or(ContractError::InvalidArgument)?;
    let valid = uuid_v7(&value.proposing_actor_id)
        && uuid_v7(&manifest.model_id)
        && ProposerVersion::new(manifest.version.clone()).is_ok()
        && manifest.content_hash.len() == 32
        && (1..=12).contains(&manifest.capabilities.len())
        && manifest
            .capabilities
            .contains(&(ModelCapability::ClaimProposal as i32))
        && manifest
            .capabilities
            .iter()
            .all(|value| *value != 0 && ModelCapability::try_from(*value).is_ok())
        && manifest
            .capabilities
            .windows(2)
            .all(|pair| pair[0] < pair[1])
        && manifest.allowed_roles == ["proposer"]
        && manifest.context_limits.is_none()
        && manifest.latency_profile.is_none()
        && manifest.cost_profile.is_none()
        && manifest.calibration_profiles.is_empty()
        && manifest.structured_output_supported
        && [
            &manifest.provider,
            &manifest.serving_protocol,
            &manifest.license,
            &manifest.weight_location,
        ]
        .iter()
        .all(|value| token(value))
        && (1..=16).contains(&manifest.modalities.len())
        && manifest.modalities.iter().all(|value| token(value))
        && manifest.modalities.windows(2).all(|pair| pair[0] < pair[1])
        && (1..=8).contains(&manifest.allowed_privacy_classes.len())
        && manifest
            .allowed_privacy_classes
            .iter()
            .all(|value| *value != 0 && PrivacyClass::try_from(*value).is_ok())
        && manifest
            .allowed_privacy_classes
            .windows(2)
            .all(|pair| pair[0] < pair[1]);
    if !valid {
        return Err(ContractError::InvalidArgument);
    }
    Ok(value)
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
}

fn closed_error() -> PayloadValidationError {
    PayloadValidationError::SchemaViolation("closed_homewalk_model_binding")
}

fn preflight(wire: &[u8], limits: PayloadResourceLimits) -> Result<(), PayloadValidationError> {
    if wire.is_empty() || wire.len() > MAX_COMMAND_BYTES {
        return Err(closed_error());
    }
    scan(wire, false, 1, &mut 0, limits)
}

// Exactly two message levels. Struct/calibration/unknown tags are rejected
// before prost sees their values, and packed enums consume the item budget.
fn scan(
    mut wire: &[u8],
    manifest: bool,
    depth: usize,
    count: &mut usize,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    if depth > limits.max_nesting_depth {
        return Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::NestingDepth,
            actual: depth,
            maximum: limits.max_nesting_depth,
        });
    }
    while !wire.is_empty() {
        count_item(count, limits)?;
        let key = decode_varint(&mut wire).map_err(|_| PayloadValidationError::Malformed)?;
        let tag = key >> 3;
        let expected = match (manifest, tag) {
            (false, 1..=3) | (true, 1..=5 | 9 | 11 | 13..=16) => 2,
            (true, 10) => 0,
            _ => return Err(closed_error()),
        };
        if key & 7 != expected {
            return Err(PayloadValidationError::Malformed);
        }
        if expected == 0 {
            decode_varint(&mut wire).map_err(|_| PayloadValidationError::Malformed)?;
        } else {
            let len = usize::try_from(
                decode_varint(&mut wire).map_err(|_| PayloadValidationError::Malformed)?,
            )
            .map_err(|_| PayloadValidationError::Malformed)?;
            let (value, tail) = wire
                .split_at_checked(len)
                .ok_or(PayloadValidationError::Malformed)?;
            wire = tail;
            if !manifest && tag == 2 {
                scan(value, true, depth + 1, count, limits)?;
            } else if manifest && matches!(tag, 4 | 11) {
                let mut packed = value;
                while !packed.is_empty() {
                    count_item(count, limits)?;
                    decode_varint(&mut packed).map_err(|_| PayloadValidationError::Malformed)?;
                }
            } else if value.len() > 256 {
                return Err(closed_error());
            }
        }
    }
    Ok(())
}

fn count_item(
    count: &mut usize,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    *count += 1;
    if *count > limits.max_collection_items {
        Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: *count,
            maximum: limits.max_collection_items,
        })
    } else {
        Ok(())
    }
}
