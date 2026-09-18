use super::{wire, EventPayload};
use engram_core::claim::ExactTimestamp;
use engram_core::demo::{self, mission_execution_event::Operation};
use engram_core::event::{EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError};
use engram_core::proto::SkillSlotKind;
use engram_mission::{valid_name, MissionError, MissionSnapshot};
use prost::Message;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[cfg(test)]
#[path = "execution_replay_tests.rs"]
mod replay_tests;

pub(super) const EVENT_TYPE: &str = "engram.swarm.execution.changed";
pub(super) const TYPE_URL: &str = "type.googleapis.com/engram.demo.v1.MissionExecutionEvent";
pub(super) const VERSION: &str = "swarm-mission-execution-v1";

/// Additive execution registry. Frozen mission and physical registries stay exact.
#[must_use]
pub fn execution_schema_registrations() -> [EventSchemaRegistration<'static>; 3] {
    [
        (
            EVENT_TYPE,
            TYPE_URL,
            VERSION,
            validate_payload as engram_core::event::PayloadValidator,
        ),
        (
            OBSERVATION_EVENT_TYPE,
            OBSERVATION_TYPE_URL,
            OBSERVATION_VERSION,
            validate_observation_payload as engram_core::event::PayloadValidator,
        ),
        (
            REPORT_EVENT_TYPE,
            REPORT_TYPE_URL,
            REPORT_VERSION,
            validate_report_payload as engram_core::event::PayloadValidator,
        ),
    ]
    .map(
        |(event_type, payload_type_url, schema_version, validator)| EventSchemaRegistration {
            event_type,
            payload_type_url,
            schema_version,
            descriptor_sha256: Sha256::digest(include_bytes!(
                "../../../../proto/compatibility/draft-baselines/0029-swarm-cedar-policy.binpb"
            ))
            .into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!(
                "execution-validator-manifest.json"
            ))
            .into(),
            validator,
        },
    )
}
pub(super) const LIFT_VERSION: &str = "swarm-mission-execution-v2";
pub(super) const LIFT_OBSERVATION_VERSION: &str = "swarm-robot-observation-v2";

/// Explicit opt-in registry; frozen v1 descriptor/manifest registrations stay exact.
#[must_use]
pub fn lift_execution_schema_registrations() -> [EventSchemaRegistration<'static>; 2] {
    [(EVENT_TYPE,TYPE_URL,LIFT_VERSION,validate_lift_payload as engram_core::event::PayloadValidator),
     (OBSERVATION_EVENT_TYPE,OBSERVATION_TYPE_URL,LIFT_OBSERVATION_VERSION,validate_joint_payload as engram_core::event::PayloadValidator)]
    .map(|(event_type,payload_type_url,schema_version,validator)|EventSchemaRegistration{
        event_type,payload_type_url,schema_version,validator,
        descriptor_sha256:Sha256::digest(include_bytes!("../../../../proto/compatibility/draft-baselines/0035-swarm-lift-qualification.binpb")).into(),
        validator_manifest_sha256:Sha256::digest(include_bytes!("execution-lift-validator-manifest.json")).into(),
    })
}

pub(super) const MANIPULATION_VERSION: &str = "swarm-mission-execution-v3";
pub(super) const MIXED_PROFILE: &str = "engram.swarm-demo/execution-profile.v4";
const MIXED_VERSION: &str = "swarm-mission-execution-v4";

/// Opt-in composition of existing qualified effects; adds no new physical skill.
#[must_use]
pub fn mixed_execution_schema_registrations() -> [EventSchemaRegistration<'static>; 1] {
    [EventSchemaRegistration {
        event_type: EVENT_TYPE,
        payload_type_url: TYPE_URL,
        schema_version: MIXED_VERSION,
        descriptor_sha256: Sha256::digest(include_bytes!("../../../../proto/compatibility/draft-baselines/0036-swarm-manipulation-qualification.binpb")).into(),
        validator_manifest_sha256: Sha256::digest(include_bytes!("execution-mixed-validator-manifest.json")).into(),
        validator: |bytes, limits| validate_history(bytes, limits, MIXED_VERSION),
    }]
}
/// Draft staged construction registry; no implicit capability activation.
#[must_use]
pub fn construction_execution_schema_registrations() -> [EventSchemaRegistration<'static>; 2] {
    [
        (
            EVENT_TYPE,
            TYPE_URL,
            super::execution_construction::VERSION,
            (|bytes, limits| {
                validate_history(bytes, limits, super::execution_construction::VERSION)
            }) as engram_core::event::PayloadValidator,
        ),
        (
            OBSERVATION_EVENT_TYPE,
            OBSERVATION_TYPE_URL,
            "swarm-robot-observation-v4",
            validate_multi_observation_payload as engram_core::event::PayloadValidator,
        ),
    ]
    .map(
        |(event_type, payload_type_url, schema_version, validator)| EventSchemaRegistration {
            event_type,
            payload_type_url,
            schema_version,
            validator,
            descriptor_sha256: Sha256::digest(include_bytes!(
                "../../../../proto/compatibility/draft-baselines/0038-swarm-multiple-mates.binpb"
            ))
            .into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!(
                "execution-construction-validator-manifest.json"
            ))
            .into(),
        },
    )
}
/// Draft mobile-service sensor registry. It grants no execution capability.
#[must_use]
pub fn service_execution_schema_registrations() -> [EventSchemaRegistration<'static>; 3] {
    [
        EventSchemaRegistration {
            event_type: OBSERVATION_EVENT_TYPE,
            payload_type_url: OBSERVATION_TYPE_URL,
            schema_version: "swarm-robot-observation-v5",
            validator: |bytes, limits| {
                validate_manipulation_observation_version(
                    bytes,
                    limits,
                    super::execution_manipulation::FLOOR_OBSERVATION,
                )
            },
            descriptor_sha256: Sha256::digest(include_bytes!(
                "../../../../proto/compatibility/draft-baselines/0041-swarm-goal-inspection.binpb"
            ))
            .into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!(
                "execution-service-validator-manifest.json"
            ))
            .into(),
        },
        EventSchemaRegistration {
            event_type: EVENT_TYPE,
            payload_type_url: TYPE_URL,
            schema_version: super::execution_service::VERSION,
            validator: |bytes, limits| {
                validate_history(bytes, limits, super::execution_service::VERSION)
            },
            descriptor_sha256: Sha256::digest(include_bytes!(
                "../../../../proto/compatibility/draft-baselines/0044-swarm-full-verification.binpb"
            ))
            .into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!(
                "execution-service-validator-manifest.json"
            ))
            .into(),
        },
        EventSchemaRegistration {
            event_type: OBSERVATION_EVENT_TYPE,
            payload_type_url: OBSERVATION_TYPE_URL,
            schema_version: "swarm-robot-observation-v6",
            validator: validate_service_observation_payload,
            descriptor_sha256: Sha256::digest(include_bytes!(
                "../../../../proto/compatibility/draft-baselines/0039-swarm-battery-service.binpb"
            ))
            .into(),
            validator_manifest_sha256: Sha256::digest(include_bytes!(
                "execution-service-validator-manifest.json"
            ))
            .into(),
        },
    ]
}
fn validate_service_observation_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_service_observation");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 4 {
        return Err(invalid());
    }
    let observed =
        demo::RobotObservation::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    if observed.encode_to_vec() != bytes
        || observed.schema_version != super::execution_service::OBSERVATION
        || observed
            .reading
            .as_ref()
            .is_some_and(|r| !matches!(r, demo::robot_observation::Reading::BatteryService(_)))
        || validate_observation(&observed).is_err()
    {
        return Err(invalid());
    }
    Ok(())
}
fn validate_multi_observation_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_manipulation_observation_version(
        bytes,
        limits,
        super::execution_manipulation::MULTI_OBSERVATION,
    )
}
/// Explicit opt-in single-arm registry; v1 and v2 retain their descriptor pins.
#[must_use]
pub fn manipulation_execution_schema_registrations() -> [EventSchemaRegistration<'static>; 2] {
    [(EVENT_TYPE,TYPE_URL,MANIPULATION_VERSION,validate_manipulation_payload as engram_core::event::PayloadValidator),
     (OBSERVATION_EVENT_TYPE,OBSERVATION_TYPE_URL,"swarm-robot-observation-v3",validate_manipulation_observation_payload as engram_core::event::PayloadValidator)]
    .map(|(event_type,payload_type_url,schema_version,validator)|EventSchemaRegistration{event_type,payload_type_url,schema_version,validator,
        descriptor_sha256:Sha256::digest(include_bytes!("../../../../proto/compatibility/draft-baselines/0036-swarm-manipulation-qualification.binpb")).into(),
        validator_manifest_sha256:Sha256::digest(include_bytes!("execution-manipulation-validator-manifest.json")).into()})
}
fn validate_manipulation_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_history(bytes, limits, MANIPULATION_VERSION)
}
fn validate_manipulation_observation_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_manipulation_observation_version(
        bytes,
        limits,
        super::execution_manipulation::OBSERVATION,
    )
}
fn validate_manipulation_observation_version(
    bytes: &[u8],
    limits: PayloadResourceLimits,
    version: &str,
) -> Result<(), PayloadValidationError> {
    let invalid =
        || PayloadValidationError::SchemaViolation("invalid_swarm_manipulation_observation");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 4 {
        return Err(invalid());
    }
    let observed =
        demo::RobotObservation::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    if observed.encode_to_vec() != bytes
        || observed.schema_version != version
        || observed
            .reading
            .as_ref()
            .is_some_and(|r| !matches!(r, demo::robot_observation::Reading::Manipulation(_)))
        || validate_observation(&observed).is_err()
    {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn history_version(operation: &Operation) -> &'static str {
    if matches!(operation, Operation::Configured(p) if p.schema_version == super::execution_carrier::PROFILE)
        || matches!(operation, Operation::Requested(r) if r.input.as_ref().is_some_and(|i| i.execution_profile_version == super::execution_carrier::PROFILE))
        || matches!(operation, Operation::Verified(v) if v.execution_profile_version == super::execution_carrier::PROFILE)
        || matches!(operation, Operation::PolicyConfigured(p) if p.context_mapping_version == super::execution_policy::CARRIER_MAPPING)
    {
        return super::execution_carrier::VERSION;
    }
    if matches!(operation, Operation::Verified(v) if v.execution_profile_version == super::execution_service::PROFILE)
    {
        return super::execution_service::VERSION;
    }
    if matches!(operation, Operation::Configured(p) if p.schema_version == super::execution_service::PROFILE)
        || matches!(operation, Operation::PolicyConfigured(p) if p.context_mapping_version == super::execution_policy::SERVICE_MAPPING)
        || matches!(operation, Operation::Requested(r) if r.input.as_ref().is_some_and(|i|i.policy_logic_version==engram_decision::swarm::COMPOSED_LOGIC_VERSION))
        || matches!(operation, Operation::Requested(r) if r.intent.as_ref().and_then(|i| i.operation.as_ref()).is_some_and(|op| matches!(op,demo::worker_intent::Operation::Skill(s) if s.request.as_ref().is_some_and(super::execution_service::request))))
        || matches!(operation, Operation::CooperativeConsent(c) if c.intent.as_ref().and_then(|i| i.operation.as_ref()).is_some_and(|op| matches!(op,demo::worker_intent::Operation::CooperativeConsent(c) if c.stage_name.is_empty())))
    {
        return super::execution_service::VERSION;
    }
    if matches!(operation, Operation::Configured(p) if p.schema_version == super::execution_construction::PROFILE)
        || matches!(operation, Operation::PolicyConfigured(p) if p.context_mapping_version == super::execution_policy::CONSTRUCTION_MAPPING)
        || matches!(operation, Operation::Requested(r) if r.input.as_ref().is_some_and(|i| !i.stage_name.is_empty()))
        || matches!(operation, Operation::Verified(v) if !v.stage_name.is_empty())
        || matches!(operation, Operation::CooperativeConsent(_))
    {
        return super::execution_construction::VERSION;
    }
    if matches!(operation, Operation::Configured(p) if p.schema_version == MIXED_PROFILE)
        || matches!(operation, Operation::PolicyConfigured(p) if p.context_mapping_version == super::execution_policy::MIXED_MAPPING)
    {
        return MIXED_VERSION;
    }
    let manipulation = match operation {
        Operation::Configured(p)=>p.schema_version==super::execution_manipulation::PROFILE,
        Operation::PolicyConfigured(p)=>p.context_mapping_version==super::execution_policy::MANIPULATION_MAPPING,
        Operation::Requested(r)=>r.command.as_ref().is_some_and(|c|c.schema_version==super::execution_manipulation::COMMAND) || r.intent.as_ref().and_then(|i|i.operation.as_ref()).is_some_and(|op|matches!(op,demo::worker_intent::Operation::Skill(s) if s.request.as_ref().is_some_and(|r|super::execution_manipulation::names(r).is_some()))),
        Operation::Verified(r)=>r.verification.as_ref().is_some_and(|v|[super::execution_manipulation::PICKUP_EFFECT,super::execution_manipulation::PLACE_EFFECT].contains(&v.predicate.as_str())),
        Operation::Reported(_) | Operation::CooperativeConsent(_)=>false,
    };
    if manipulation {
        return MANIPULATION_VERSION;
    }
    let lift = match operation {
        Operation::Configured(profile)=>profile.schema_version==super::execution_lift::PROFILE,
        Operation::PolicyConfigured(policy)=>policy.context_mapping_version==super::execution_policy::LIFT_MAPPING,
        Operation::Requested(request)=>request.intent.as_ref().and_then(|i|i.operation.as_ref()).is_some_and(|op|matches!(op,demo::worker_intent::Operation::Skill(skill) if skill.request.as_ref().is_some_and(|r|matches!(r.operation,Some(demo::skill_request::Operation::Lift(_)))))),
        Operation::Verified(record)=>record.verification.as_ref().is_some_and(|v|v.predicate==super::execution_lift::EFFECT),
        Operation::Reported(_) | Operation::CooperativeConsent(_)=>false,
    };
    if lift {
        LIFT_VERSION
    } else {
        VERSION
    }
}
fn validate_lift_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_history(bytes, limits, LIFT_VERSION)
}
fn validate_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_history(bytes, limits, VERSION)
}
pub(super) fn validate_history(
    bytes: &[u8],
    limits: PayloadResourceLimits,
    version: &str,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_execution_history");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 6 {
        return Err(invalid());
    }
    let event = demo::MissionExecutionEvent::decode(bytes)
        .map_err(|_| PayloadValidationError::Malformed)?;
    if event.encode_to_vec() != bytes
        || event.schema_version != version
        || history_version(event.operation.as_ref().ok_or_else(invalid)?) != version
        || event.mission_sequence < 2
        || event.coordinator_generation == 0
        || event.request_sha256.len() != 32
        || !valid_name(&event.idempotency_key)
        || wire::id(&event.actor_id).is_err()
        || wire::scope_from_proto(event.scope.as_ref().ok_or_else(invalid)?).is_err()
    {
        return Err(invalid());
    }
    match event.operation.as_ref().ok_or_else(invalid)? {
        Operation::CooperativeConsent(record) => {
            super::execution_cooperative::validate(&event, record).map_err(|_| invalid())?;
        }
        Operation::PolicyConfigured(bundle) => {
            super::execution_policy::validate(bundle).map_err(|_| invalid())?;
            if event.request_sha256
                != super::execution_policy_owner::request_hash(bundle, bundle.policy_epoch - 1)
            {
                return Err(invalid());
            }
        }
        Operation::Configured(profile) => {
            validate_profile(profile).map_err(|_| invalid())?;
            if version == VERSION
                && (profile.schema_version != "engram.swarm-demo/execution-profile.v1"
                    || profile.skills.iter().any(|b| b.lift.is_some()))
            {
                return Err(invalid());
            }
            if profile.workers.len() + profile.skills.len() > limits.max_collection_items {
                return Err(invalid());
            }
        }
        Operation::Requested(requested) => {
            validate_requested(&event, requested).map_err(|_| invalid())?;
        }
        Operation::Reported(reported) => {
            wire::id(&reported.report_event_id).map_err(|_| invalid())?;
            validate_report(reported.report.as_ref().ok_or_else(invalid)?)
                .map_err(|_| invalid())?;
        }
        Operation::Verified(verified) => {
            validate_verified(verified, limits).map_err(|_| invalid())?;
        }
    }
    Ok(())
}
pub(super) fn payload(event: &demo::MissionExecutionEvent) -> EventPayload {
    EventPayload {
        event_type: EVENT_TYPE,
        type_url: TYPE_URL,
        schema_version: if event.schema_version == super::execution_carrier::VERSION {
            super::execution_carrier::VERSION
        } else if event.schema_version == super::execution_service::VERSION {
            super::execution_service::VERSION
        } else if event.schema_version == super::execution_construction::VERSION {
            super::execution_construction::VERSION
        } else if event.schema_version == MIXED_VERSION {
            MIXED_VERSION
        } else if event.schema_version == MANIPULATION_VERSION {
            MANIPULATION_VERSION
        } else if event.schema_version == LIFT_VERSION {
            LIFT_VERSION
        } else {
            VERSION
        },
        bytes: event.encode_to_vec(),
    }
}
pub(super) fn digest(message: &impl Message) -> [u8; 32] {
    Sha256::digest(message.encode_to_vec()).into()
}
pub(super) fn skill(request: &demo::SkillRequest) -> Result<(&'static str, &str), MissionError> {
    let (name, zone) = match request.operation.as_ref() {
        Some(demo::skill_request::Operation::Navigate(value)) => {
            ("navigate", value.destination_zone.as_str())
        }
        Some(demo::skill_request::Operation::Park(value)) => ("park", value.parking_zone.as_str()),
        Some(demo::skill_request::Operation::Lift(value))
            if ["load", "travel"].contains(&value.target_name.as_str()) =>
        {
            ("lift", value.target_name.as_str())
        }
        Some(demo::skill_request::Operation::Pickup(value)) => ("pickup", value.part_name.as_str()),
        Some(demo::skill_request::Operation::Place(value)) => {
            ("place", value.destination_name.as_str())
        }
        Some(demo::skill_request::Operation::CooperativePickup(p)) => {
            ("cooperative_pickup", p.part_name.as_str())
        }
        Some(demo::skill_request::Operation::CooperativePlace(p)) => {
            ("cooperative_place", p.destination_name.as_str())
        }
        Some(demo::skill_request::Operation::LoadedTransport(p)) => {
            ("loaded_transport", p.destination_zone.as_str())
        }
        Some(demo::skill_request::Operation::BatteryExchange(p)) => {
            ("battery_exchange", p.replacement_pack_name.as_str())
        }
        Some(demo::skill_request::Operation::Inspect(p)) => ("inspect", p.assembly_name.as_str()),
        Some(demo::skill_request::Operation::Lift(_)) | None => {
            return Err(MissionError::InvalidArgument)
        }
    };
    if !valid_name(zone) {
        return Err(MissionError::InvalidArgument);
    }
    Ok((name, zone))
}
#[allow(
    clippy::too_many_lines,
    reason = "one closed profile validator rejects unsupported Procedure semantics"
)]
pub(super) fn validate_profile(
    profile: &demo::SimulationExecutionProfile,
) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    if ![
        "engram.swarm-demo/execution-profile.v1",
        super::execution_lift::PROFILE,
        super::execution_manipulation::PROFILE,
        MIXED_PROFILE,
        super::execution_construction::PROFILE,
        super::execution_service::PROFILE,
        super::execution_carrier::PROFILE,
    ]
    .contains(&profile.schema_version.as_str())
        || profile.scene_sha256.len() != 32
        || profile.physics_profile_sha256.len() != 32
        || profile.run_epoch == 0
        || profile.authority_epoch == 0
        || profile.max_lease_duration_ns == 0
        || profile.max_lease_duration_ns
            > if super::execution_carrier::full_profile(&profile.schema_version) {
                600_000_000_000
            } else if [
                super::execution_manipulation::PROFILE,
                MIXED_PROFILE,
                super::execution_construction::PROFILE,
                super::execution_service::PROFILE,
                super::execution_carrier::PROFILE,
            ]
            .contains(&profile.schema_version.as_str())
            {
                60_000_000_000
            } else {
                10_000_000_000
            }
        || profile.workers.is_empty()
        || profile.workers.len() > 128
        || profile.skills.is_empty()
        || profile.skills.len()
            > if super::execution_carrier::full_profile(&profile.schema_version) {
                1024
            } else if profile.schema_version == super::execution_construction::PROFILE {
                512
            } else {
                128
            }
    {
        return Err(invalid);
    }
    super::execution_construction::stages(profile)?;
    let mut identities = BTreeSet::new();
    for bytes in [&profile.driver_actor_id, &profile.verifier_actor_id] {
        if !identities.insert(wire::id(bytes)?) {
            return Err(invalid);
        }
    }
    wire::id(&profile.gateway_boot_id)?;
    wire::id(&profile.authority_grant_id)?;
    let mut robots = BTreeSet::new();
    for worker in &profile.workers {
        for bytes in [&worker.actor_id, &worker.sensor_actor_id] {
            if !identities.insert(wire::id(bytes)?) {
                return Err(invalid);
            }
        }
        if !robots.insert(wire::id(&worker.robot_id)?) {
            return Err(invalid);
        }
    }
    let mut tasks = BTreeSet::new();
    for binding in &profile.skills {
        if !valid_name(&binding.task_name)
            || !tasks.insert((
                &binding.task_name,
                binding.stage.as_ref().map_or("", |s| s.stage_name.as_str()),
            ))
            || !robots.contains(&wire::id(&binding.robot_id)?)
            || !valid_name(&binding.manifest_version)
            || binding.manifest_activation_generation == 0
            || binding.manifest_sha256.len() != 32
            || binding.max_duration_ticks == 0
            || super::execution_service::duration(binding, &profile.schema_version).is_err()
            || super::execution_service::duration(binding, &profile.schema_version)
                .is_ok_and(|ns| ns > profile.max_lease_duration_ns)
            || !binding.max_speed_m_s.is_finite()
            || binding.max_speed_m_s <= 0.0
            || binding.max_speed_m_s > 1.0
        {
            return Err(invalid);
        }
        if let Some(q) = &binding.carrier {
            if profile.schema_version != super::execution_carrier::PROFILE
                || !robots.contains(&wire::id(&q.carrier_robot_id)?)
            {
                return Err(invalid);
            }
            super::execution_carrier::validate(binding)?;
        }
        let (name, _) = skill(binding.request.as_ref().ok_or(invalid)?)?;
        if ![
            "pickup",
            "place",
            "cooperative_pickup",
            "cooperative_place",
            "loaded_transport",
            "battery_exchange",
            "inspect",
        ]
        .contains(&name)
            && binding.max_duration_ticks > 5000
        {
            return Err(invalid);
        }
        let procedure = binding.procedure.as_ref().ok_or(invalid)?;
        wire::id(&procedure.procedure_id)?;
        // This initial policy admits one concrete parameterless effector slot;
        // it cannot silently ignore arbitrary Procedure conditions or recovery.
        if !valid_name(&procedure.version)
            || procedure.goal.trim().is_empty()
            || procedure.goal.len() > 1024
            || !procedure.parameters.is_empty()
            || !procedure.preconditions.is_empty()
            || !procedure.constraints.is_empty()
            || !procedure.validity_conditions.is_empty()
            || !procedure.failure_recovery.is_empty()
            || !procedure.checkpoints.is_empty()
            || !procedure.embodiment_requirements.is_empty()
            || !procedure.demonstration_refs.is_empty()
            || !procedure.source_outcome_ids.is_empty()
            || !procedure.content_hash.is_empty()
            || procedure.success_statistics.is_some()
            || !procedure.supersedes_procedure_version_id.is_empty()
            || !procedure.desired_effects.is_empty()
            || procedure.skill_slots.len() != 1
            || procedure.skill_slots[0].kind != SkillSlotKind::Effector as i32
            || procedure.skill_slots[0].compatible_skill_names != [name]
            || !procedure.skill_slots[0].required_capabilities.is_empty()
            || procedure.skill_slots[0].binding_constraints.is_some()
            || digest(procedure).as_slice() != binding.procedure_sha256
        {
            return Err(invalid);
        }
        let mut preimage = binding.clone();
        preimage.binding_sha256.clear();
        if digest(&preimage).as_slice() != binding.binding_sha256 {
            return Err(invalid);
        }
        for q in binding.manipulation.iter().chain(
            binding
                .cooperative
                .iter()
                .flat_map(|p| p.primary.iter().chain(p.partner.iter())),
        ) {
            if if super::execution_carrier::full_profile(&profile.schema_version) {
                !(1..=180_000_000_000).contains(&q.max_wall_duration_ns)
            } else {
                q.max_wall_duration_ns != 0
            } {
                return Err(invalid);
            }
        }
        if name == "battery_exchange" {
            if !super::execution_carrier::full_profile(&profile.schema_version) {
                return Err(invalid);
            }
            super::execution_service::validate(binding)?;
            let peer = super::execution_service::participant_robot_id(binding).ok_or(invalid)?;
            if !robots.contains(&wire::id(peer)?) {
                return Err(invalid);
            }
            continue;
        }
        if binding
            .manipulation
            .as_ref()
            .is_some_and(|q| !q.support_target_name.is_empty() || q.support_target_pose.is_some())
            && !super::execution_carrier::full_profile(&profile.schema_version)
        {
            return Err(invalid);
        }
        if name == "inspect" {
            if !super::execution_carrier::full_profile(&profile.schema_version)
                || binding.max_duration_ticks > 30000
            {
                return Err(invalid);
            }
            super::execution_inspection::validate(binding)?;
            continue;
        }
        if binding.service.is_some() || binding.inspection.is_some() {
            return Err(invalid);
        }
        if profile.schema_version == super::execution_manipulation::PROFILE
            && !["pickup", "place"].contains(&name)
        {
            return Err(invalid);
        }
        if [
            "cooperative_pickup",
            "cooperative_place",
            "loaded_transport",
        ]
        .contains(&name)
        {
            if ![
                super::execution_construction::PROFILE,
                super::execution_service::PROFILE,
                super::execution_carrier::PROFILE,
            ]
            .contains(&profile.schema_version.as_str())
            {
                return Err(invalid);
            }
            if binding.cooperative.as_ref().is_some_and(|q| {
                super::wire::id(&q.partner_robot_id).is_err()
                    || !robots.contains(&super::wire::id(&q.partner_robot_id).unwrap_or_default())
            }) {
                return Err(invalid);
            }
            if binding.max_duration_ticks > 30000 {
                return Err(invalid);
            }
            super::execution_manipulation::validate_construction(binding)?;
            continue;
        }
        if binding.cooperative.is_some() {
            return Err(invalid);
        }
        if ["pickup", "place"].contains(&name) {
            if ![
                super::execution_manipulation::PROFILE,
                MIXED_PROFILE,
                super::execution_construction::PROFILE,
                super::execution_service::PROFILE,
                super::execution_carrier::PROFILE,
            ]
            .contains(&profile.schema_version.as_str())
            {
                return Err(invalid);
            }
            if binding.max_duration_ticks > 30000 {
                return Err(invalid);
            }
            super::execution_manipulation::validate(binding)?;
            continue;
        }
        if binding.manipulation.is_some() {
            return Err(invalid);
        }
        if name == "lift" {
            if ![
                super::execution_lift::PROFILE,
                MIXED_PROFILE,
                super::execution_construction::PROFILE,
                super::execution_service::PROFILE,
                super::execution_carrier::PROFILE,
            ]
            .contains(&profile.schema_version.as_str())
            {
                return Err(invalid);
            }
            super::execution_lift::validate(binding)?;
            continue;
        }
        if binding.lift.is_some() {
            return Err(invalid);
        }
        let pose = binding.target_pose.as_ref().ok_or(invalid)?;
        if ![
            pose.x_m, pose.y_m, pose.z_m, pose.qx, pose.qy, pose.qz, pose.qw,
        ]
        .iter()
        .all(|n| n.is_finite())
            || pose.qx != 0.0
            || pose.qy != 0.0
            || ((pose.qz * pose.qz + pose.qw * pose.qw) - 1.0).abs() > 0.000_001
        {
            return Err(invalid);
        }
    }
    let verify = profile.verification.as_ref().ok_or(invalid)?;
    if verify.verifier_profile_sha256.len() != 32
        || verify.stopped_duration_ticks == 0
        || verify.stopped_duration_ticks > 5000
        || verify.max_observation_age_ticks == 0
        || verify.max_observation_age_ticks > 5000
        || ![
            verify.position_tolerance_m,
            verify.heading_tolerance_rad,
            verify.stopped_speed_m_s,
            verify.stopped_yaw_rate_rad_s,
            verify.max_position_uncertainty_m,
        ]
        .iter()
        .all(|n| n.is_finite() && *n > 0.0 && *n <= 1.0)
    {
        return Err(invalid);
    }
    Ok(())
}
#[derive(Default)]
pub(super) struct ExecutionReplay {
    pub(super) restore: super::restore::RestoreReplay,
    pub custody: super::custody::CustodyReplay,
    pub stages: Option<engram_mission::stages::StageState>,
    pub(super) profile: Option<demo::SimulationExecutionProfile>,
    // Configured is append-once. This digest lives only in this fresh history
    // replay, alongside its exact decoded profile; it is never an authority cache.
    profile_sha256: Option<[u8; 32]>,
    pub consents: super::execution_cooperative::Consents,
    pub(super) policy: Option<demo::SimulationCedarPolicy>,
    requests: std::collections::BTreeMap<uuid::Uuid, demo::SimulationExecutionRequested>,
    reports: std::collections::BTreeMap<uuid::Uuid, demo::AdapterReport>,
    started_at: std::collections::BTreeMap<uuid::Uuid, prost_types::Timestamp>,
}
impl ExecutionReplay {
    pub(super) fn resting(&self, current: &MissionSnapshot) -> bool {
        self.custody
            .parts
            .values()
            .all(|part| part.status == super::custody::CustodyStatus::Placed)
            && self.requests.values().all(|request| {
                request.input.as_ref().is_some_and(|input| {
                    current
                        .tasks
                        .get(&input.task_name)
                        .is_some_and(|task| task.status == engram_mission::TaskStatus::Verified)
                })
            })
    }
    pub(super) fn matches_checkpoint(
        &self,
        boot: uuid::Uuid,
        reports: &[demo::GatewayExecutionReconciliation],
    ) -> bool {
        self.profile
            .as_ref()
            .is_some_and(|profile| self.restore.boot(profile) == boot.as_bytes())
            && reports.len() <= 4096
            && reports.len() == self.reports.len()
            && self
                .reports
                .iter()
                .zip(reports)
                .all(|((id, report), native)| {
                    native.execution_id == id.as_bytes()
                        && native.report_cursor == report.report_cursor
                        && native.report_sha256 == Sha256::digest(report.encode_to_vec()).as_slice()
                })
    }

    pub fn check_assignment(&self, task: &str, robot: uuid::Uuid) -> Result<(), MissionError> {
        let request = self
            .profile
            .as_ref()
            .and_then(|p| p.skills.iter().find(|b| b.task_name == task))
            .and_then(|b| b.request.as_ref());
        self.custody.check(
            robot,
            request.unwrap_or(&demo::SkillRequest { operation: None }),
        )
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "the four typed history operations share one contiguous mission reducer"
)]
pub(super) fn replay(
    state: &mut Option<MissionSnapshot>,
    replay: &mut ExecutionReplay,
    event: &demo::MissionExecutionEvent,
    event_id: uuid::Uuid,
) -> Result<(), MissionError> {
    if replay.restore.blocked() {
        return Err(MissionError::InvalidStoredState);
    }
    let profile = &mut replay.profile;
    let current = state.as_mut().ok_or(MissionError::InvalidStoredState)?;
    if event.scope.as_ref() != Some(&wire::scope_proto(&current.definition.scope))
        || event.coordinator_generation != current.coordinator_generation
        || current.mission_sequence.checked_add(1) != Some(event.mission_sequence)
    {
        return Err(MissionError::InvalidStoredState);
    }
    match event
        .operation
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?
    {
        Operation::CooperativeConsent(record) => {
            super::execution_cooperative::replay(
                current,
                profile.as_ref().ok_or(MissionError::InvalidStoredState)?,
                replay.stages.as_ref(),
                replay
                    .policy
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?,
                event,
                record,
            )?;
            replay
                .consents
                .insert(record.binding_sha256.clone(), (event_id, record.clone()));
        }
        Operation::PolicyConfigured(bundle) => {
            let profile_sha256 = replay
                .profile_sha256
                .ok_or(MissionError::InvalidStoredState)?;
            if event.actor_id != current.definition.operator_actor_id.as_bytes()
                || replay
                    .policy
                    .as_ref()
                    .map_or(Some(1), |p| p.policy_epoch.checked_add(1))
                    != Some(bundle.policy_epoch)
                || bundle.execution_profile_sha256 != profile_sha256
                || event.request_sha256
                    != super::execution_policy_owner::request_hash(bundle, bundle.policy_epoch - 1)
            {
                return Err(MissionError::InvalidStoredState);
            }
            super::execution_policy::validate(bundle)?;
            replay.policy = Some(bundle.clone());
            current.mission_sequence = event.mission_sequence;
        }
        Operation::Configured(configured) => {
            if profile.is_some()
                || event.actor_id != current.definition.operator_actor_id.as_bytes()
            {
                return Err(MissionError::InvalidStoredState);
            }
            replay.stages = super::execution_construction::stages(configured)?;
            replay.profile_sha256 = Some(digest(configured));
            *profile = Some(configured.clone());
            current.mission_sequence = event.mission_sequence;
        }
        Operation::Requested(requested) => {
            let profile = profile.as_ref().ok_or(MissionError::InvalidStoredState)?;
            let profile_sha256 = replay
                .profile_sha256
                .ok_or(MissionError::InvalidStoredState)?;
            let (skill, assignment) = super::execution_decision::request(
                requested
                    .intent
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?,
            )?;
            let snapshot = requested
                .input
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let binding = super::execution_construction::binding(profile, skill)?;
            let resources = current.assignment_resources(&assignment)?;
            let bundle = replay
                .policy
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let receipt = snapshot
                .policy_evaluation
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            super::execution_policy::replay(
                current,
                profile,
                binding,
                wire::id(&event.actor_id)?,
                snapshot,
                bundle,
                &profile_sha256,
            )?;
            let decision = requested
                .decision
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            if decision.policy_result != receipt.result
                || decision.policy_version.as_ref()
                    != Some(&engram_core::proto::ArtifactVersion {
                        name: bundle.policy_name.clone(),
                        version: bundle.policy_version.clone(),
                        content_hash: digest(bundle).to_vec(),
                    })
            {
                return Err(MissionError::InvalidStoredState);
            }
            let task = current
                .tasks
                .get(&assignment.task_name)
                .ok_or(MissionError::InvalidStoredState)?;
            if !profile
                .workers
                .iter()
                .any(|w| w.actor_id == event.actor_id && w.robot_id == skill.robot_id)
                || snapshot.execution_profile_sha256 != profile_sha256
                || snapshot.execution_profile_version
                    != if profile.schema_version == super::execution_carrier::PROFILE {
                        profile.schema_version.as_str()
                    } else {
                        ""
                    }
                || snapshot.participants
                    != super::execution_construction::participants(
                        current,
                        profile,
                        binding,
                        &replay.consents,
                        bundle.policy_epoch,
                    )?
                || snapshot.task_revision != task.revision
                || snapshot.robot_revision != current.robots[&assignment.robot_id]
                || snapshot.assignment_fence != task.assignment_fence
                || snapshot.resource_fences
                    != resources
                        .iter()
                        .map(|name| demo::SimulationResourceFence {
                            resource_name: name.clone(),
                            fence: current.resources[name].fence,
                        })
                        .collect::<Vec<_>>()
                || snapshot.manifest_activation_generation != binding.manifest_activation_generation
                || snapshot.manifest_sha256 != binding.manifest_sha256
                || binding.request != skill.request
                || snapshot.authority_grant_id != profile.authority_grant_id
                || snapshot.authority_epoch != profile.authority_epoch
            {
                return Err(MissionError::InvalidStoredState);
            }
            let mut preimage = snapshot.clone();
            preimage.current_state_sha256.clear();
            if snapshot.current_state_sha256
                != wire::request_hash(
                    "decision-current",
                    &[
                        &wire::scope_proto(&current.definition.scope).encode_to_vec(),
                        &current.definition.goal_sha256,
                        &current.definition.design_sha256,
                        &preimage.encode_to_vec(),
                    ],
                )
            {
                return Err(MissionError::InvalidStoredState);
            }
            if let Some(command) = &requested.command {
                let lease = command
                    .lease
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?;
                if command.scene_sha256 != profile.scene_sha256
                    || command.binding_sha256 != binding.binding_sha256
                    || command.run_epoch != profile.run_epoch
                    || command.max_duration_ticks != binding.max_duration_ticks
                    || command.max_speed_m_s.to_bits() != binding.max_speed_m_s.to_bits()
                    || lease.duration_ns
                        != super::execution_service::duration(binding, &profile.schema_version)?
                    || !super::execution_construction::retained_lease_resources(
                        &profile.schema_version,
                        &resources,
                        &snapshot.participants,
                        &lease.resources,
                    )?
                    || lease.gateway_boot_id != replay.restore.boot(profile)
                    || lease.policy_epoch != profile.authority_epoch
                {
                    return Err(MissionError::InvalidStoredState);
                }
                replay
                    .custody
                    .requested(command, binding, event.mission_sequence)?;
                if let Some(stages) = replay
                    .stages
                    .as_mut()
                    .filter(|_| !command.stage_name.is_empty())
                {
                    super::execution_construction::ready(stages, profile, binding)?;
                    stages.begin(
                        &assignment.task_name,
                        &skill.stage_name,
                        wire::id(&command.execution_id)?,
                    )?;
                    current.begin_stage_execution(
                        &assignment.task_name,
                        assignment.robot_id,
                        assignment.expected_task_revision,
                    )?;
                } else {
                    current.begin_execution(
                        &assignment.task_name,
                        assignment.robot_id,
                        assignment.expected_task_revision,
                    )?;
                }
                if replay
                    .requests
                    .insert(wire::id(&command.execution_id)?, requested.clone())
                    .is_some()
                {
                    return Err(MissionError::InvalidStoredState);
                }
            } else {
                current.mission_sequence = event.mission_sequence;
            }
        }
        Operation::Reported(reported) => {
            let profile = profile.as_ref().ok_or(MissionError::InvalidStoredState)?;
            if event.actor_id != profile.driver_actor_id {
                return Err(MissionError::InvalidStoredState);
            }
            let report = reported
                .report
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let id = wire::id(&report.execution_id)?;
            super::execution_reports::check_lineage(
                report,
                replay
                    .requests
                    .get(&id)
                    .ok_or(MissionError::InvalidStoredState)?,
                profile,
            )?;
            super::execution_reports::check_progress(replay.reports.get(&id), report)?;
            if report.phase == demo::AdapterPhase::Started as i32 {
                replay.started_at.insert(
                    id,
                    report.produced_at.ok_or(MissionError::InvalidStoredState)?,
                );
            }
            replay.reports.insert(id, report.clone());
            current.mission_sequence = event.mission_sequence;
        }
        Operation::Verified(verified) => {
            let profile = profile.as_ref().ok_or(MissionError::InvalidStoredState)?;
            let result = verified
                .verification
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let id = wire::id(&result.execution_id)?;
            let request = replay
                .requests
                .get(&id)
                .ok_or(MissionError::InvalidStoredState)?;
            let command = request
                .command
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let input = request
                .input
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let outcome = verified
                .outcome
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let rule = profile
                .verification
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let task = current
                .tasks
                .get(&input.task_name)
                .ok_or(MissionError::InvalidStoredState)?;
            if verified.execution_profile_version
                != if super::execution_carrier::full_profile(&profile.schema_version) {
                    profile.schema_version.as_str()
                } else {
                    ""
                }
                || event.actor_id != profile.verifier_actor_id
                || result.verifier_profile_sha256 != rule.verifier_profile_sha256
                || outcome.action_proposal_id
                    != request
                        .proposal
                        .as_ref()
                        .ok_or(MissionError::InvalidStoredState)?
                        .action_proposal_id
                || outcome.authorization_decision_id != command.decision_id
                || outcome.started_at != replay.started_at.get(&id).copied()
                || outcome.ended_at != replay.reports.get(&id).and_then(|r| r.produced_at)
                || Some(result.task_revision) != task.revision.checked_add(1)
            {
                return Err(MissionError::InvalidStoredState);
            }
            let success = result.verdict == demo::EffectVerdict::Verified as i32;
            if success {
                let request = command
                    .request
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?;
                let (_, target) = skill(request)?;
                let effect = outcome
                    .observed_effects
                    .first()
                    .ok_or(MissionError::InvalidStoredState)?;
                if result.predicate != super::execution_lift::effect(request)
                    || effect.effect_type != result.predicate
                    || effect.resource_id != command.robot_id
                    || effect
                        .observed_value
                        .as_ref()
                        .and_then(|v| v.value.as_ref())
                        != Some(&engram_core::proto::scalar_value::Value::StringValue(
                            target.into(),
                        ))
                {
                    return Err(MissionError::InvalidStoredState);
                }
            }
            if success
                && replay.reports.get(&id).is_none_or(|report| {
                    report.phase != demo::AdapterPhase::Completed as i32
                        || report.effect_checkpoint_sha256.len() != 32
                        || result.evidence_sha256.last() != Some(&report.effect_checkpoint_sha256)
                })
            {
                return Err(MissionError::InvalidStoredState);
            }
            replay.custody.verified(
                command,
                verified,
                super::execution_construction::command_binding(profile, command)?,
                event.mission_sequence,
            )?;
            if verified.stage_name != command.stage_name {
                return Err(MissionError::InvalidStoredState);
            }
            if let Some(stages) = replay
                .stages
                .as_mut()
                .filter(|_| !command.stage_name.is_empty())
            {
                let binding = super::execution_construction::command_binding(profile, command)?;
                let step = binding
                    .stage
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?;
                let complete = stages.conclude(
                    &input.task_name,
                    &step.stage_name,
                    id,
                    success,
                    &step.expected_predicate,
                )?;
                current.conclude_stage_execution(
                    &input.task_name,
                    wire::id(&command.robot_id)?,
                    task.revision,
                    success,
                    complete,
                )?;
            } else {
                current.conclude_execution(
                    &input.task_name,
                    wire::id(&command.robot_id)?,
                    task.revision,
                    if success {
                        engram_mission::TaskConclusion::VerifiedStopped
                    } else {
                        engram_mission::TaskConclusion::Unknown
                    },
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut value, byte| {
        write!(value, "{byte:02x}").expect("writing to String");
        value
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "canonical Action, Decision, snapshot and optional command form one admission invariant"
)]
fn validate_requested(
    event: &demo::MissionExecutionEvent,
    requested: &demo::SimulationExecutionRequested,
) -> Result<(), MissionError> {
    use engram_core::proto::{Decision, EvaluationResult, RiskGroup};
    let invalid = MissionError::InvalidArgument;
    let intent = requested.intent.as_ref().ok_or(invalid)?;
    let (skill, _) = super::execution_decision::request(intent)?;
    let scope = event.scope.as_ref().ok_or(invalid)?;
    let proposal = requested.proposal.as_ref().ok_or(invalid)?;
    let decision = requested.decision.as_ref().ok_or(invalid)?;
    let input = requested.input.as_ref().ok_or(invalid)?;
    if (event.schema_version == super::execution_carrier::VERSION
        && input.execution_profile_version != super::execution_carrier::PROFILE)
        || (event.schema_version != super::execution_carrier::VERSION
            && !input.execution_profile_version.is_empty())
    {
        return Err(invalid);
    }
    super::execution_construction::valid_participants(input, skill)?;
    let policy = input.policy_evaluation.as_ref().ok_or(invalid)?;
    super::execution_policy::validate_receipt(policy, &event.schema_version)?;
    if decision.policy_result != policy.result
        || decision
            .policy_version
            .as_ref()
            .is_none_or(|v| v.content_hash != policy.policy_bundle_sha256)
    {
        return Err(invalid);
    }
    wire::id(&proposal.action_proposal_id)?;
    wire::id(&decision.decision_id)?;
    if intent.mission_id != scope.mission_id
        || intent.idempotency_key != event.idempotency_key
        || event.request_sha256 != wire::request_hash("skill", &[&intent.encode_to_vec()])
        || requested.decision_input_blake3.len() != 32
        || proposal.robot_id != skill.robot_id
        || proposal.action_proposal_id != decision.action_proposal_id
        || !proposal.supporting_belief_ids.is_empty()
        || !proposal.supporting_claim_ids.is_empty()
        || !proposal.task_id.is_empty()
        || !decision.validity_estimates.is_empty()
        || !decision.model_versions.is_empty()
        || !decision.supporting_evidence.is_empty()
        || decision.risk_budget.to_bits() != 1.0_f64.to_bits()
        || decision.risk_upper_bound.to_bits() != 1.0_f64.to_bits()
        || decision.risk_group != RiskGroup::Low as i32
        || decision.risk_profile_version.as_ref().is_none_or(|v| {
            v.name != "simulation-uncalibrated-conservative" || v.content_hash.len() != 32
        })
        || input.authenticated_actor_id != event.actor_id
        || input.task_name != skill.task_name
        || input.stage_name != skill.stage_name
        || (!input.stage_name.is_empty()
            && ![
                super::execution_construction::VERSION,
                super::execution_service::VERSION,
                super::execution_carrier::VERSION,
            ]
            .contains(&event.schema_version.as_str()))
        || input.task_revision == 0
        || input.robot_revision == 0
        || input.execution_profile_sha256.len() != 32
        || input.current_state_sha256.len() != 32
        || input.manifest_sha256.len() != 32
        || input.manifest_activation_generation == 0
        || input.authority_epoch == 0
        || input.policy_logic_version
            != if skill
                .request
                .as_ref()
                .is_some_and(super::execution_service::request)
            {
                engram_decision::swarm::SERVICE_LOGIC_VERSION
            } else if [
                super::execution_service::VERSION,
                super::execution_carrier::VERSION,
            ]
            .contains(&event.schema_version.as_str())
            {
                engram_decision::swarm::COMPOSED_LOGIC_VERSION
            } else if !input.stage_name.is_empty() {
                engram_decision::swarm::CONSTRUCTION_LOGIC_VERSION
            } else if super::execution_manipulation::names(skill.request.as_ref().ok_or(invalid)?)
                .is_some()
            {
                engram_decision::swarm::MANIPULATION_LOGIC_VERSION
            } else {
                engram_decision::swarm::LOGIC_VERSION
            }
        || input.resource_fences.is_empty()
        || input.resource_fences.len() > 64
        || input
            .resource_fences
            .windows(2)
            .any(|w| w[0].resource_name >= w[1].resource_name)
        || input.expires_monotonic_ns <= input.gateway_monotonic_ns
    {
        return Err(invalid);
    }
    wire::id(&input.authority_grant_id)?;
    for resource in &input.resource_fences {
        if !valid_name(&resource.resource_name) {
            return Err(invalid);
        }
    }
    super::execution_postgres::utc(proposal.created_at.as_ref())?;
    let start = super::execution_postgres::utc(decision.decided_at.as_ref())?;
    let end = super::execution_postgres::utc(decision.expires_at.as_ref())?;
    if end <= start
        || ![
            Decision::Use as i32,
            Decision::Deny as i32,
            Decision::Abstain as i32,
        ]
        .contains(&decision.final_decision)
        || (decision.final_decision == Decision::Use as i32) != requested.command.is_some()
    {
        return Err(invalid);
    }
    if let Some(command) = &requested.command {
        wire::id(&command.execution_id)?;
        let lease = command.lease.as_ref().ok_or(invalid)?;
        wire::id(&lease.lease_id)?;
        wire::id(&lease.gateway_boot_id)?;
        if decision.policy_result != EvaluationResult::Allow as i32
            || decision.authority_result != EvaluationResult::Allow as i32
            || decision.memtrust_result != EvaluationResult::Allow as i32
            || !decision
                .reason_codes
                .iter()
                .any(|reason| reason == "MEMORY_INDEPENDENT_SIMULATION_PROFILE")
            || command.schema_version
                != if event.schema_version == super::execution_carrier::VERSION {
                    super::execution_carrier::COMMAND
                } else if [
                    super::execution_service::VERSION,
                    super::execution_carrier::VERSION,
                ]
                .contains(&event.schema_version.as_str())
                {
                    super::execution_service::COMMAND
                } else if !input.stage_name.is_empty() {
                    super::execution_construction::COMMAND
                } else if super::execution_manipulation::names(
                    command.request.as_ref().ok_or(invalid)?,
                )
                .is_some()
                {
                    super::execution_manipulation::COMMAND
                } else {
                    "engram.swarm-demo/command.v1"
                }
            || command.scope.as_ref() != Some(scope)
            || command.decision_id != decision.decision_id
            || command.robot_id != skill.robot_id
            || command.stage_name != input.stage_name
            || command.participants != input.participants
            || command.request != skill.request
            || command.intent_sha256 != event.request_sha256
            || command.evidence_class != "SIMULATED"
            || command.scene_sha256.len() != 32
            || command.binding_sha256.len() != 32
            || command.run_epoch == 0
            || if command
                .request
                .as_ref()
                .is_some_and(super::execution_service::request)
            {
                command.max_duration_ticks > 100_000 || lease.duration_ns == 0
            } else if [
                super::execution_service::VERSION,
                super::execution_carrier::VERSION,
            ]
            .contains(&event.schema_version.as_str())
                && command
                    .request
                    .as_ref()
                    .is_some_and(|r| super::execution_manipulation::names(r).is_some())
            {
                command.max_duration_ticks > 30000 || lease.duration_ns == 0
            } else if [
                super::execution_service::VERSION,
                super::execution_carrier::VERSION,
            ]
            .contains(&event.schema_version.as_str())
                && matches!(
                    command.request.as_ref().and_then(|r| r.operation.as_ref()),
                    Some(
                        demo::skill_request::Operation::Navigate(_)
                            | demo::skill_request::Operation::Park(_)
                    )
                )
            {
                command.max_duration_ticks > 5000 || lease.duration_ns != 30_000_000_000
            } else {
                command.max_duration_ticks.checked_mul(2_000_000) != Some(lease.duration_ns)
            }
            || lease.duration_ns
                > if command
                    .request
                    .as_ref()
                    .is_some_and(super::execution_service::request)
                {
                    600_000_000_000
                } else if super::execution_manipulation::names(
                    command.request.as_ref().ok_or(invalid)?,
                )
                .is_some()
                {
                    if [
                        super::execution_service::VERSION,
                        super::execution_carrier::VERSION,
                    ]
                    .contains(&event.schema_version.as_str())
                    {
                        180_000_000_000
                    } else {
                        60_000_000_000
                    }
                } else if matches!(
                    command.request.as_ref().and_then(|r| r.operation.as_ref()),
                    Some(demo::skill_request::Operation::Inspect(_))
                ) && [
                    super::execution_service::VERSION,
                    super::execution_carrier::VERSION,
                ]
                .contains(&event.schema_version.as_str())
                {
                    60_000_000_000
                } else if [
                    super::execution_service::VERSION,
                    super::execution_carrier::VERSION,
                ]
                .contains(&event.schema_version.as_str())
                    && matches!(
                        command.request.as_ref().and_then(|r| r.operation.as_ref()),
                        Some(
                            demo::skill_request::Operation::Navigate(_)
                                | demo::skill_request::Operation::Park(_)
                        )
                    )
                {
                    30_000_000_000
                } else {
                    10_000_000_000
                }
            || lease.expires_monotonic_ns != input.expires_monotonic_ns
            || lease.expires_monotonic_ns - input.gateway_monotonic_ns != lease.duration_ns
            || lease.coordinator_generation != event.coordinator_generation
            || lease.assignment_fence != input.assignment_fence
            || lease.assignment_fence == 0
            || !super::execution_construction::retained_lease_resources(
                &input.execution_profile_version,
                &input
                    .resource_fences
                    .iter()
                    .map(|r| r.resource_name.clone())
                    .collect::<Vec<_>>(),
                &input.participants,
                &lease.resources,
            )?
            || !command.max_speed_m_s.is_finite()
            || command.max_speed_m_s <= 0.0
            || command.max_speed_m_s > 1.0
        {
            return Err(invalid);
        }
    }
    Ok(())
}

pub(super) const OBSERVATION_EVENT_TYPE: &str = "engram.swarm.robot.observed";
pub(super) const OBSERVATION_TYPE_URL: &str = "type.googleapis.com/engram.demo.v1.RobotObservation";
pub(super) const OBSERVATION_VERSION: &str = "swarm-robot-observation-v1";
fn validate_joint_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_observation_version(bytes, limits, true)
}
fn validate_observation_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    validate_observation_version(bytes, limits, false)
}
fn validate_observation_version(
    bytes: &[u8],
    limits: PayloadResourceLimits,
    joints: bool,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_robot_observation");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 4 {
        return Err(invalid());
    }
    let observed =
        demo::RobotObservation::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    if observed.encode_to_vec() != bytes
        || observed.schema_version
            != if joints {
                "engram.swarm-demo/observation.v2"
            } else {
                "engram.swarm-demo/observation.v1"
            }
        || if joints {
            observed.reading.is_some()
                && !matches!(
                    observed.reading,
                    Some(demo::robot_observation::Reading::Joints(_))
                )
        } else {
            matches!(
                observed.reading,
                Some(demo::robot_observation::Reading::Joints(_))
            )
        }
        || validate_observation(&observed).is_err()
    {
        return Err(invalid());
    }
    Ok(())
}
#[allow(
    clippy::too_many_lines,
    reason = "each public sensor variant keeps explicit finite admission checks"
)]
fn validate_observation(observed: &demo::RobotObservation) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let scope = wire::scope_from_proto(observed.scope.as_ref().ok_or(invalid)?)?;
    wire::id(&observed.observation_id)?;
    wire::id(&observed.robot_id)?;
    if !observed.execution_id.is_empty() {
        wire::id(&observed.execution_id)?;
    }
    let time = observed.sample_time.as_ref().ok_or(invalid)?;
    if ![
        "engram.swarm-demo/observation.v1",
        "engram.swarm-demo/observation.v2",
        super::execution_manipulation::OBSERVATION,
        super::execution_manipulation::MULTI_OBSERVATION,
        super::execution_manipulation::FLOOR_OBSERVATION,
        super::execution_service::OBSERVATION,
    ]
    .contains(&observed.schema_version.as_str())
        || !valid_name(&observed.sensor_name)
        || observed.evidence_class != "SIMULATED"
        || observed.source_profile_sha256.len() != 32
        || observed.evidence_sha256.len() != 32
        || observed.valid_for_ticks == 0
        || observed.valid_for_ticks > 5000
        || time.run_id != scope.run_id.as_bytes()
        || time.epoch == 0
        || time.dt_numerator != 1
        || time.dt_denominator != 500
        || observed.available != observed.reading.is_some()
    {
        return Err(invalid);
    }
    match observed.reading.as_ref() {
        Some(demo::robot_observation::Reading::Odometry(odometry)) => {
            let pose = odometry.pose.as_ref().ok_or(invalid)?;
            if ![
                pose.x_m,
                pose.y_m,
                pose.z_m,
                pose.qx,
                pose.qy,
                pose.qz,
                pose.qw,
                odometry.speed_m_s,
                odometry.position_uncertainty_m,
                odometry.yaw_rate_rad_s,
            ]
            .iter()
            .all(|x| x.is_finite())
                || ((pose.qx * pose.qx + pose.qy * pose.qy + pose.qz * pose.qz + pose.qw * pose.qw)
                    - 1.0)
                    .abs()
                    > 0.000_001
                || odometry.speed_m_s < 0.0
                || odometry.position_uncertainty_m < 0.0
                || !observed.sensor_name.ends_with(".odometry")
            {
                return Err(invalid);
            }
        }
        Some(demo::robot_observation::Reading::Proximity(proximity))
            if !valid_name(&proximity.frame_name)
                || !proximity.range_m.is_finite()
                || !proximity.max_range_m.is_finite()
                || proximity.range_m < 0.0
                || proximity.range_m > proximity.max_range_m
                || proximity.max_range_m <= 0.0 =>
        {
            return Err(invalid);
        }
        Some(demo::robot_observation::Reading::Joints(joints)) => {
            let count = joints.joint_names.len();
            if count == 0
                || count > 6
                || joints.positions.len() != count
                || joints.velocities.len() != count
                || joints.efforts.len() != count
                || joints.joint_names.iter().any(|name| !valid_name(name))
                || joints.joint_names.iter().collect::<BTreeSet<_>>().len() != count
                || joints
                    .positions
                    .iter()
                    .chain(&joints.velocities)
                    .chain(&joints.efforts)
                    .any(|v| !v.is_finite())
                || !observed.sensor_name.ends_with(".joints")
            {
                return Err(invalid);
            }
        }
        Some(demo::robot_observation::Reading::Manipulation(m)) => {
            if observed.schema_version
                != if observed.schema_version == super::execution_manipulation::FLOOR_OBSERVATION {
                    super::execution_manipulation::FLOOR_OBSERVATION
                } else if m.additional_mates.is_empty() {
                    super::execution_manipulation::OBSERVATION
                } else {
                    super::execution_manipulation::MULTI_OBSERVATION
                }
                || !observed.sensor_name.ends_with(".arm.manipulation")
                || !super::execution_manipulation::valid_reading(m)
            {
                return Err(invalid);
            }
        }
        Some(demo::robot_observation::Reading::BatteryService(reading)) => {
            if observed.schema_version != super::execution_service::OBSERVATION
                || observed.sensor_name != "S1.battery-service"
                || !super::execution_service::valid_reading(reading)
            {
                return Err(invalid);
            }
        }
        Some(
            demo::robot_observation::Reading::ConstructionInspection(_)
            | demo::robot_observation::Reading::Carrier(_),
        ) => return Err(invalid),
        Some(demo::robot_observation::Reading::Proximity(_)) | None => {}
    }
    Ok(())
}

pub(super) const REPORT_EVENT_TYPE: &str = "engram.swarm.adapter.reported";
pub(super) const REPORT_TYPE_URL: &str = "type.googleapis.com/engram.demo.v1.AdapterReport";
pub(super) const REPORT_VERSION: &str = "swarm-adapter-report-v1";
fn validate_report_payload(
    bytes: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let invalid = || PayloadValidationError::SchemaViolation("invalid_swarm_adapter_report");
    if bytes.len() > 1_048_576 || limits.max_nesting_depth < 3 {
        return Err(invalid());
    }
    let report =
        demo::AdapterReport::decode(bytes).map_err(|_| PayloadValidationError::Malformed)?;
    if report.encode_to_vec() != bytes
        || report.observation_ids.len() > limits.max_collection_items
        || validate_report(&report).is_err()
    {
        return Err(invalid());
    }
    Ok(())
}
fn validate_report(report: &demo::AdapterReport) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    production_time(report)?;
    wire::id(&report.execution_id)?;
    wire::id(&report.gateway_boot_id)?;
    let time = report.time.as_ref().ok_or(invalid)?;
    wire::id(&time.run_id)?;
    let phase = demo::AdapterPhase::try_from(report.phase).map_err(|_| invalid)?;
    if report.schema_version != "engram.swarm-demo/adapter-report.v1"
        || report.report_cursor == 0
        || report.produced_monotonic_ns == 0
        || time.epoch == 0
        || time.dt_numerator != 1
        || time.dt_denominator != 500
        || phase == demo::AdapterPhase::Unspecified
        || (phase == demo::AdapterPhase::Completed && report.error.is_some())
        || report.observation_ids.len() > 512
        || (!report.effect_checkpoint_sha256.is_empty()
            && report.effect_checkpoint_sha256.len() != 32)
    {
        return Err(invalid);
    }
    let mut ids = BTreeSet::new();
    for bytes in &report.observation_ids {
        if !ids.insert(wire::id(bytes)?) {
            return Err(invalid);
        }
    }
    if let Some(error) = &report.error {
        wire::id(&error.correlation_id)?;
        if demo::ErrorCode::try_from(error.code).map_err(|_| invalid)?
            == demo::ErrorCode::Unspecified
            || !valid_name(&error.reason)
        {
            return Err(invalid);
        }
    }
    Ok(())
}
pub(super) fn production_time(
    report: &demo::AdapterReport,
) -> Result<ExactTimestamp, MissionError> {
    let timestamp = report
        .produced_at
        .as_ref()
        .ok_or(MissionError::InvalidArgument)?;
    ExactTimestamp::new(
        timestamp.seconds,
        u32::try_from(timestamp.nanos).map_err(|_| MissionError::InvalidArgument)?,
    )
    .map_err(|_| MissionError::InvalidArgument)
}
pub(super) fn verification_observation_limit(profile: &str) -> usize {
    if super::execution_carrier::full_profile(profile) {
        512
    } else {
        128
    }
}
fn verified_predicate_allowed(v: &demo::SimulationExecutionVerified, predicate: &str) -> bool {
    [
        "simulation.at-zone-stopped",
        super::execution_lift::EFFECT,
        super::execution_manipulation::PICKUP_EFFECT,
        super::execution_manipulation::PLACE_EFFECT,
    ]
    .contains(&predicate)
        || (!v.stage_name.is_empty()
            && [
                "simulation.part-cooperatively-held-stopped",
                "simulation.part-cooperatively-supported-released",
                "simulation.part-carried-stopped",
                "simulation.part-cooperatively-carried-stopped",
            ]
            .contains(&predicate))
        || (super::execution_carrier::full_profile(&v.execution_profile_version)
            && ((predicate == super::execution_service::EFFECT && v.stage_name.is_empty())
                || (predicate == super::execution_inspection::EFFECT && !v.stage_name.is_empty())))
}

fn validate_verified(
    verified: &demo::SimulationExecutionVerified,
    limits: PayloadResourceLimits,
) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let result = verified.verification.as_ref().ok_or(invalid)?;
    let outcome = verified.outcome.as_ref().ok_or(invalid)?;
    wire::id(&result.verification_id)?;
    wire::id(&result.execution_id)?;
    wire::id(&verified.outcome_event_id)?;
    let success = match demo::EffectVerdict::try_from(result.verdict).map_err(|_| invalid)? {
        demo::EffectVerdict::Verified => true,
        demo::EffectVerdict::Unknown => false,
        _ => return Err(invalid),
    };
    if (!verified.stage_name.is_empty() && !valid_name(&verified.stage_name))
        || result.verifier_profile_sha256.len() != 32
        || result.task_revision == 0
        || (!verified.execution_profile_version.is_empty()
            && !super::execution_carrier::full_profile(&verified.execution_profile_version))
        || result.observation_ids.len()
            > verification_observation_limit(&verified.execution_profile_version)
        || result.observation_ids.len() != verified.observation_event_ids.len()
        || result.evidence_sha256.len() != result.observation_ids.len() + usize::from(success)
        || result.evidence_sha256.iter().any(|hash| hash.len() != 32)
        || if success {
            !verified_predicate_allowed(verified, &result.predicate)
                || outcome
                    .observed_effects
                    .first()
                    .is_none_or(|effect| effect.effect_type != result.predicate)
        } else {
            result.predicate != "simulation.effect-evidence-incomplete"
        }
        || outcome.status
            != if success {
                engram_core::proto::ActionOutcomeStatus::Succeeded
            } else {
                engram_core::proto::ActionOutcomeStatus::OutcomeUnknown
            } as i32
        || (success && (outcome.observed_effects.len() != 1 || !outcome.failure_codes.is_empty()))
        || (!success && !outcome.observed_effects.is_empty())
    {
        return Err(invalid);
    }
    for collection in [&result.observation_ids, &verified.observation_event_ids] {
        let mut ids = BTreeSet::new();
        for id in collection {
            if !ids.insert(wire::id(id)?) {
                return Err(invalid);
            }
        }
    }
    engram_core::event::validate_action_outcome_payload(&outcome.encode_to_vec(), limits)
        .map_err(|_| invalid)?;
    Ok(())
}

#[cfg(test)]
mod verification_contract_tests {
    use super::*;
    fn unknown(count: usize, profile: &str) -> demo::SimulationExecutionVerified {
        let id = || uuid::Uuid::now_v7().as_bytes().to_vec();
        demo::SimulationExecutionVerified {
            execution_profile_version: profile.into(),
            outcome_event_id: id(),
            observation_event_ids: (0..count).map(|_| id()).collect(),
            verification: Some(demo::VerificationResult {
                verification_id: id(),
                execution_id: id(),
                verdict: demo::EffectVerdict::Unknown as i32,
                predicate: "simulation.effect-evidence-incomplete".into(),
                verifier_profile_sha256: vec![1; 32],
                observation_ids: (0..count).map(|_| id()).collect(),
                evidence_sha256: vec![vec![2; 32]; count],
                task_revision: 1,
            }),
            outcome: Some(engram_core::proto::ActionOutcome {
                action_outcome_id: id(),
                action_proposal_id: id(),
                authorization_decision_id: id(),
                status: engram_core::proto::ActionOutcomeStatus::OutcomeUnknown as i32,
                started_at: Some(prost_types::Timestamp {
                    seconds: 1_800_000_000,
                    nanos: 0,
                }),
                ended_at: Some(prost_types::Timestamp {
                    seconds: 1_800_000_001,
                    nanos: 0,
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[test]
    fn full_unknown_lineage_admits512_but_never_upgrades_legacy128() {
        let limits = engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS;
        assert!(validate_verified(&unknown(128, ""), limits).is_ok());
        assert!(validate_verified(&unknown(129, ""), limits).is_err());
        let full = unknown(512, super::super::execution_service::PROFILE);
        assert!(validate_verified(&full, limits).is_ok());
        assert_eq!(
            history_version(&Operation::Verified(full)),
            super::super::execution_service::VERSION
        );
        assert!(validate_verified(
            &unknown(513, super::super::execution_service::PROFILE),
            limits
        )
        .is_err());
        assert!(validate_verified(
            &unknown(129, "engram.swarm-demo/execution-profile.v5"),
            limits
        )
        .is_err());
    }
    #[test]
    fn additional_effects_require_exact_stage_and_profile_identity() {
        let mut v = unknown(0, "");
        assert!(!verified_predicate_allowed(
            &v,
            "simulation.part-cooperatively-held-stopped"
        ));
        assert!(!verified_predicate_allowed(
            &v,
            super::super::execution_service::EFFECT
        ));
        v.stage_name = "pickup".into();
        assert!(verified_predicate_allowed(
            &v,
            "simulation.part-cooperatively-held-stopped"
        ));
        assert!(!verified_predicate_allowed(
            &v,
            super::super::execution_inspection::EFFECT
        ));
        v.execution_profile_version = super::super::execution_service::PROFILE.into();
        assert!(verified_predicate_allowed(
            &v,
            super::super::execution_inspection::EFFECT
        ));
        assert!(!verified_predicate_allowed(
            &v,
            super::super::execution_service::EFFECT
        ));
        v.stage_name.clear();
        assert!(verified_predicate_allowed(
            &v,
            super::super::execution_service::EFFECT
        ));
    }
}
