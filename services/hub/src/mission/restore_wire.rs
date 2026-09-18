//! Exact bounded registration for private resting-restore owner history.
use super::{demo, wire, EventPayload, MissionError};
use engram_core::event::{EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError};
use engram_mission::valid_name;
use prost::Message;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(super) const EVENT_TYPE: &str = "engram.swarm.restore.changed";
const TYPE_URL: &str = "type.googleapis.com/engram.demo.v1.MissionRestoreEvent";
pub(super) const VERSION: &str = "swarm-mission-restore-v1";

/// Explicit draft registry; older mission/execution registrations remain exact.
#[must_use]
pub fn resting_restore_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: EVENT_TYPE,
        payload_type_url: TYPE_URL,
        schema_version: VERSION,
        descriptor_sha256: Sha256::digest(include_bytes!(
            "../../../../proto/compatibility/draft-baselines/0048-swarm-resting-restore.binpb"
        ))
        .into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!(
            "restore-validator-manifest.json"
        ))
        .into(),
        validator: validate_payload,
    }
}

fn validate_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_resting_restore");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 6 {
        return Err(invalid());
    }
    let event =
        demo::MissionRestoreEvent::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    if event.encode_to_vec() != bytes
        || event.schema_version != VERSION
        || event.mission_sequence == 0
        || event.coordinator_generation == 0
        || !valid_name(&event.idempotency_key)
        || wire::id(&event.actor_id).is_err()
        || event.request_sha256.len() != 32
    {
        return Err(invalid());
    }
    let operation = event.operation.as_ref().ok_or_else(invalid)?;
    if event.request_sha256 != operation_hash(operation) {
        return Err(invalid());
    }
    let binding = match operation {
        demo::mission_restore_event::Operation::Begun(binding) => Some(binding),
        demo::mission_restore_event::Operation::Committed(committed) => {
            let binding = committed.binding.as_ref().ok_or_else(invalid)?;
            let policy = committed.replacement_policy.as_ref().ok_or_else(invalid)?;
            super::execution_policy::validate(policy).map_err(|_| invalid())?;
            validate_state(
                binding,
                committed.prepared.as_ref().ok_or_else(invalid)?,
                false,
            )
            .map_err(|_| invalid())?;
            Some(binding)
        }
        demo::mission_restore_event::Operation::Activated(activated) => {
            wire::id(&activated.transition_id).map_err(|_| invalid())?;
            let state = activated.activated.as_ref().ok_or_else(invalid)?;
            if state.transition_id != activated.transition_id
                || state.phase != demo::GatewayRestorePhase::Activate as i32
                || state.dispatch_blocked
                || state.binding_sha256.len() != 32
                || wire::id(&state.canonical_commit_event_id).is_err()
                || state.canonical_commit_event_sha256.len() != 32
            {
                return Err(invalid());
            }
            None
        }
    };
    if let Some(binding) = binding {
        validate_binding(binding).map_err(|_| invalid())?;
        if event.scope != binding.scope
            || event.coordinator_generation != binding.next_generation
            || binding.frozen_cut.as_ref().map_or(0, |c| c.reports.len()) + 6
                > limits.max_collection_items
        {
            return Err(invalid());
        }
    } else {
        wire::scope_from_proto(event.scope.as_ref().ok_or_else(invalid)?).map_err(|_| invalid())?;
    }
    Ok(())
}

pub(super) fn validate_binding(
    binding: &demo::SimulationRestoreBinding,
) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let scope = binding.scope.as_ref().ok_or(invalid)?;
    wire::scope_from_proto(scope)?;
    let cut = binding.frozen_cut.as_ref().ok_or(invalid)?;
    let time = cut.time.as_ref().ok_or(invalid)?;
    for id in [
        &binding.transition_id,
        &binding.replacement_boot_id,
        &cut.original_boot_id,
        &cut.checkpoint_id,
    ] {
        wire::id(id)?;
    }
    if binding.schema_version != "engram.swarm-demo/resting-restore.v1"
        || binding.encoded_len() > 1_048_576
        || binding.expected_generation == 0
        || binding.expected_generation.checked_add(1) != Some(binding.next_generation)
        || binding.expected_policy_epoch == 0
        || binding.expected_policy_epoch.checked_add(1) != Some(binding.next_policy_epoch)
        || binding.authority_epoch == 0
        || binding.canonical_mission_sequence == 0
        || binding.replacement_boot_id == cut.original_boot_id
        || [
            &binding.seal_sha256,
            &binding.canonical_watermark_sha256,
            &binding.execution_profile_sha256,
            &binding.replacement_policy_sha256,
            &binding.source_policy_sha256,
            &cut.cut_sha256,
            &cut.configuration_sha256,
        ]
        .iter()
        .any(|h| h.len() != 32)
        || time.run_id != scope.run_id
        || time.epoch == 0
        || time.dt_numerator == 0
        || time.dt_denominator == 0
        || cut.reports.len() > 4096
        || cut
            .reports
            .windows(2)
            .any(|p| p[0].execution_id >= p[1].execution_id)
        || cut.reports.iter().any(|r| {
            wire::id(&r.execution_id).is_err()
                || r.report_cursor == 0
                || r.report_sha256.len() != 32
        })
        || cut
            .reports
            .iter()
            .map(|r| r.report_cursor)
            .collect::<BTreeSet<_>>()
            .len()
            != cut.reports.len()
        || cut
            .reports
            .iter()
            .map(|r| r.report_cursor)
            .max()
            .unwrap_or(0)
            != cut.report_cursor
    {
        return Err(invalid);
    }
    Ok(())
}

pub(super) fn operation_hash(operation: &demo::mission_restore_event::Operation) -> [u8; 32] {
    use demo::mission_restore_event::Operation;
    match operation {
        Operation::Begun(binding) => {
            wire::request_hash("resting-restore-begin", &[&binding.encode_to_vec()])
        }
        Operation::Committed(committed) => {
            wire::request_hash("resting-restore-commit", &[&committed.encode_to_vec()])
        }
        Operation::Activated(activated) => {
            wire::request_hash("resting-restore-activated", &[&activated.encode_to_vec()])
        }
    }
}

pub(super) fn validate_state(
    binding: &demo::SimulationRestoreBinding,
    state: &demo::GatewayRestoreState,
    activated: bool,
) -> Result<(), MissionError> {
    if state.transition_id != binding.transition_id
        || state.binding_sha256 != Sha256::digest(binding.encode_to_vec()).as_slice()
        || state.dispatch_blocked == activated
        || state.phase
            != if activated {
                demo::GatewayRestorePhase::Activate as i32
            } else {
                demo::GatewayRestorePhase::Prepare as i32
            }
        || (!activated
            && (!state.canonical_commit_event_id.is_empty()
                || !state.canonical_commit_event_sha256.is_empty()))
    {
        return Err(MissionError::InvalidArgument);
    }
    Ok(())
}

pub(super) fn payload(event: &demo::MissionRestoreEvent) -> EventPayload {
    EventPayload {
        event_type: EVENT_TYPE,
        type_url: TYPE_URL,
        schema_version: VERSION,
        bytes: event.encode_to_vec(),
    }
}
