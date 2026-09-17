use super::{execution_inspection, wire};
use engram_core::demo;
use engram_core::event::{EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError};
use prost::Message;
use sha2::{Digest, Sha256};

/// Explicit public inspection evidence registry; this grants no execution authority.
#[must_use]
pub fn inspection_execution_schema_registrations() -> [EventSchemaRegistration<'static>; 1] {
    [EventSchemaRegistration {
        event_type: "engram.swarm.robot.observed",
        payload_type_url: "type.googleapis.com/engram.demo.v1.RobotObservation",
        schema_version: "swarm-robot-observation-v7",
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../../proto/compatibility/draft-baselines/0041-swarm-goal-inspection.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!(
            "execution-inspection-validator-manifest.json"
        ))
        .into(),
        validator: validate,
    }]
}
fn validate(bytes: &[u8], limits: PayloadResourceLimits) -> Result<(), PayloadValidationError> {
    let invalid =
        || PayloadValidationError::SchemaViolation("invalid_swarm_inspection_observation");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 4 {
        return Err(invalid());
    }
    let o = demo::RobotObservation::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    let scope =
        wire::scope_from_proto(o.scope.as_ref().ok_or_else(invalid)?).map_err(|_| invalid())?;
    let t = o.sample_time.as_ref().ok_or_else(invalid)?;
    if o.encode_to_vec() != bytes
        || o.schema_version != execution_inspection::OBSERVATION
        || wire::id(&o.observation_id).is_err()
        || wire::id(&o.robot_id).is_err()
        || (!o.execution_id.is_empty() && wire::id(&o.execution_id).is_err())
        || o.sensor_name != "I1.construction.inspection"
        || o.evidence_class != "SIMULATED"
        || o.source_profile_sha256.len() != 32
        || o.evidence_sha256.len() != 32
        || !(1..=5000).contains(&o.valid_for_ticks)
        || t.run_id != scope.run_id.as_bytes()
        || t.epoch == 0
        || t.dt_numerator != 1
        || t.dt_denominator != 500
        || o.available != o.reading.is_some()
        || o.reading.as_ref().is_some_and(|r| match r {
            demo::robot_observation::Reading::ConstructionInspection(r) => {
                !execution_inspection::valid_reading(r)
            }
            _ => true,
        })
    {
        return Err(invalid());
    }
    Ok(())
}
