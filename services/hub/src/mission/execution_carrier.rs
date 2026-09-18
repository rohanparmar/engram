//! Explicit friction-supported carrier custody from two independent sensor streams.
use engram_core::demo;
use engram_mission::MissionError;

pub(super) const PROFILE: &str = "engram.swarm-demo/execution-profile.v7";
pub(super) const COMMAND: &str = "engram.swarm-demo/command.v7";
pub(super) const VERSION: &str = "swarm-mission-execution-v7";
pub(super) const OBSERVATION: &str = "engram.swarm-demo/observation.v8";

pub(super) fn full_profile(version: &str) -> bool {
    [super::execution_inspection::PROFILE, PROFILE].contains(&version)
}

pub(super) fn validate(binding: &demo::SimulationSkillBinding) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let q = binding.carrier.as_ref().ok_or(invalid)?;
    let m = binding.manipulation.as_ref().ok_or(invalid)?;
    let request = binding.request.as_ref().ok_or(invalid)?;
    let carrier = super::wire::id(&q.carrier_robot_id)?;
    if carrier.as_bytes() == binding.robot_id.as_slice()
        || q.carrier_name != "C2"
        || m.robot_name != "A1"
        || !engram_mission::valid_name(&q.carrier_manifest_version)
        || q.carrier_manifest_activation_generation == 0
        || q.carrier_manifest_sha256.len() != 32
        || !engram_mission::valid_name(&q.support_target_name)
        || !q.support_pose_relative.as_ref().is_some_and(valid_pose)
        || q.fork_sensor_name != "C2.carrier"
        || q.fork_binding_sha256.len() != 32
        || q.part_mass_kg.to_bits() != m.part_mass_kg.to_bits()
        || !(1000..=5000).contains(&q.stable_duration_ticks)
        || q.stable_duration_ticks != m.stable_duration_ticks
        || ![
            (q.max_position_error_m, 0.02),
            (q.max_angle_error_rad, 0.04),
            (q.max_relative_speed_m_s, 0.02),
            (q.max_relative_angular_speed_rad_s, 0.02),
        ]
        .iter()
        .all(|(v, cap)| v.is_finite() && *v > 0.0 && v <= cap)
        || binding.cooperative.is_some()
        || binding.service.is_some()
        || binding.inspection.is_some()
        || binding.stage.as_ref().is_none_or(|s| s.completes_task)
        || binding.lift.is_some()
        || !m.support_target_name.is_empty()
        || m.support_target_pose.is_some()
        || !m.additional_mate_names.is_empty()
        || !matches!(
            request.operation.as_ref(),
            Some(
                demo::skill_request::Operation::Place(_)
                    | demo::skill_request::Operation::Pickup(_)
                    | demo::skill_request::Operation::LoadedTransport(_)
            )
        )
        || matches!(request.operation.as_ref(), Some(demo::skill_request::Operation::Place(p)) if p.destination_name != q.support_target_name)
        || super::execution_manipulation::partner(request).is_some()
    {
        return Err(invalid);
    }
    if super::execution_manipulation::is_transport(request) {
        super::execution_manipulation::validate_construction(binding)
    } else {
        super::execution_manipulation::validate(binding)
    }
}

fn valid_pose(p: &demo::Pose) -> bool {
    [p.x_m, p.y_m, p.z_m, p.qx, p.qy, p.qz, p.qw]
        .iter()
        .all(|v| v.is_finite())
        && (p.qx * p.qx + p.qy * p.qy + p.qz * p.qz + p.qw * p.qw - 1.0).abs() <= 0.000_001
}

pub(super) fn valid_reading(r: &demo::CarrierReadings) -> bool {
    engram_mission::valid_name(&r.part_name)
        && engram_mission::valid_name(&r.support_target_name)
        && r.part_pose.as_ref().is_some_and(valid_pose)
        && r.support_pose.as_ref().is_some_and(valid_pose)
        && r.fork_contact_force_n.len() == 2
        && r.fork_contact_force_n
            .iter()
            .chain([
                &r.lift_load_n,
                &r.relative_speed_m_s,
                &r.relative_angular_speed_rad_s,
                &r.carrier_speed_m_s,
            ])
            .all(|v| v.is_finite() && *v >= 0.0)
        && r.carrier_yaw_rate_rad_s.is_finite()
}

pub(super) fn source_matches(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    binding.carrier.as_ref().is_some_and(|q| {
        sample.schema_version == OBSERVATION
            && sample.robot_id == q.carrier_robot_id
            && sample.sensor_name == q.fork_sensor_name
            && sample.source_profile_sha256 == q.fork_binding_sha256
    })
}

pub(super) fn close_pose(a: &demo::Pose, b: &demo::Pose, position: f64, angle: f64) -> bool {
    valid_pose(a)
        && valid_pose(b)
        && (a.x_m - b.x_m).hypot(a.y_m - b.y_m).hypot(a.z_m - b.z_m) <= position
        && 2.0
            * (a.qx * b.qx + a.qy * b.qy + a.qz * b.qz + a.qw * b.qw)
                .abs()
                .clamp(0.0, 1.0)
                .acos()
            <= angle
}

pub(super) fn passes(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    let (Some(q), Some(m), Some(request), Some(demo::robot_observation::Reading::Carrier(r))) = (
        &binding.carrier,
        &binding.manipulation,
        &binding.request,
        &sample.reading,
    ) else {
        return false;
    };
    if !sample.available
        || !source_matches(binding, sample)
        || !valid_reading(r)
        || r.part_name != m.part_name
        || r.support_target_name != q.support_target_name
        || r.carrier_speed_m_s > q.max_relative_speed_m_s
        || r.carrier_yaw_rate_rad_s.abs() > q.max_relative_angular_speed_rad_s
        || r.lift_load_n > 30.0 * 9.81
    {
        return false;
    }
    if matches!(
        request.operation,
        Some(demo::skill_request::Operation::Pickup(_))
    ) {
        return r.fork_contact_force_n.iter().sum::<f64>() < q.part_mass_kg * 9.81 * 0.1
            && r.lift_load_n < q.part_mass_kg * 9.81 * 0.1;
    }
    r.relative_speed_m_s <= q.max_relative_speed_m_s
        && r.relative_angular_speed_rad_s <= q.max_relative_angular_speed_rad_s
        && r.fork_contact_force_n
            .iter()
            .all(|f| *f >= q.part_mass_kg * 9.81 * 0.1)
        && r.fork_contact_force_n.iter().sum::<f64>() >= q.part_mass_kg * 9.81 * 0.5
        && r.fork_contact_force_n.iter().sum::<f64>() <= 30.0 * 9.81
        && r.lift_load_n >= q.part_mass_kg * 9.81 * 0.5
        && r.part_pose
            .as_ref()
            .zip(r.support_pose.as_ref())
            .is_some_and(|(part, support)| {
                close_pose(part, support, q.max_position_error_m, q.max_angle_error_rad)
            })
}

pub(super) fn arm_passes(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    let (Some(q), Some(m), Some(request), Some(demo::robot_observation::Reading::Manipulation(r))) = (
        &binding.carrier,
        &binding.manipulation,
        &binding.request,
        &sample.reading,
    ) else {
        return false;
    };
    if sample.robot_id != binding.robot_id {
        return false;
    }
    if matches!(
        request.operation,
        Some(demo::skill_request::Operation::Pickup(_))
    ) {
        return super::execution_manipulation::passes(binding, sample);
    }
    sample.available
        && sample.schema_version == super::execution_manipulation::OBSERVATION
        && sample.sensor_name == m.sensor_name
        && sample.source_profile_sha256 == m.sensor_profile_sha256
        && super::execution_manipulation::valid_reading(r)
        && r.part_name == m.part_name
        && r.grasp_name == m.grasp_name
        && r.destination_name == m.destination_name
        && r.grasp_connector_binding_valid
        && !r.grasp_connector_active
        && r.grasp_connector_force_n == 0.0
        && r.tool_contact_force_n < 0.05
        && !r.support_connector_active
        && !r.support_latch_fault
        && r.part_speed_m_s <= q.max_relative_speed_m_s
        && r.part_angular_speed_rad_s <= q.max_relative_angular_speed_rad_s
}

pub(super) fn partner_binding(
    binding: &demo::SimulationSkillBinding,
) -> Option<demo::SimulationSkillBinding> {
    let q = binding.carrier.as_ref()?;
    let mut peer = binding.clone();
    peer.robot_id.clone_from(&q.carrier_robot_id);
    peer.manifest_version
        .clone_from(&q.carrier_manifest_version);
    peer.manifest_activation_generation = q.carrier_manifest_activation_generation;
    peer.manifest_sha256.clone_from(&q.carrier_manifest_sha256);
    peer.manipulation = None;
    Some(peer)
}

pub(super) fn passive_participant(binding: &demo::SimulationSkillBinding) -> bool {
    binding
        .carrier
        .as_ref()
        .is_some_and(|q| q.carrier_robot_id == binding.robot_id)
        && matches!(
            binding.request.as_ref().and_then(|r| r.operation.as_ref()),
            Some(
                demo::skill_request::Operation::Place(_)
                    | demo::skill_request::Operation::Pickup(_)
            )
        )
}

pub(super) fn interval(
    samples: &[&demo::RobotObservation],
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
    now: u64,
    started: u64,
    terminal: u64,
) -> bool {
    use std::collections::{BTreeMap, BTreeSet};
    let (Some(q), Some(m), Some(request)) =
        (&binding.carrier, &binding.manipulation, &binding.request)
    else {
        return false;
    };
    let carrying = super::execution_manipulation::is_transport(request);
    let arm = (binding.robot_id.clone(), m.sensor_name.clone());
    let fork = (q.carrier_robot_id.clone(), q.fork_sensor_name.clone());
    let odom = (
        q.carrier_robot_id.clone(),
        format!("{}.odometry", q.carrier_name),
    );
    let mut keys = vec![arm.clone(), fork.clone()];
    if carrying {
        keys.push(odom.clone());
    }
    let mut timeline = BTreeMap::<u64, Vec<&demo::RobotObservation>>::new();
    let mut latest = BTreeMap::new();
    for s in samples {
        let key = (s.robot_id.clone(), s.sensor_name.clone());
        let Some(t) = &s.sample_time else {
            return false;
        };
        if !keys.contains(&key) || t.tick > now {
            return false;
        }
        latest
            .entry(key)
            .and_modify(|tick: &mut u64| *tick = (*tick).max(t.tick))
            .or_insert(t.tick);
        timeline.entry(t.tick).or_default().push(*s);
    }
    if latest.len() != keys.len() {
        return false;
    }
    let Some(end) = latest.values().min().copied() else {
        return false;
    };
    if end < terminal || now - end > rule.max_observation_age_ticks {
        return false;
    }
    let mut current = BTreeMap::<(Vec<u8>, String), &demo::RobotObservation>::new();
    let mut beginning = None;
    for (tick, batch) in timeline.range(..=end) {
        if current.values().any(|s| {
            s.sample_time
                .as_ref()
                .and_then(|t| t.tick.checked_add(s.valid_for_ticks))
                .is_none_or(|until| until < *tick)
        }) {
            beginning = None;
        }
        let mut changed = BTreeSet::new();
        for s in batch {
            let key = (s.robot_id.clone(), s.sensor_name.clone());
            if !changed.insert(key.clone()) {
                return false;
            }
            current.insert(key, s);
        }
        let fresh = current.len() == keys.len()
            && current.values().all(|s| {
                s.available
                    && s.sample_time
                        .as_ref()
                        .and_then(|t| t.tick.checked_add(s.valid_for_ticks))
                        .is_some_and(|until| until >= *tick)
            });
        let pass = current.get(&arm).is_some_and(|s| arm_passes(binding, s))
            && current.get(&fork).is_some_and(|s| passes(binding, s));
        let same_part = same_part_pose(current.get(&arm).copied(), current.get(&fork).copied(), q);
        let arrived = !carrying
            || current
                .get(&odom)
                .is_some_and(|s| at_target(binding, rule, s));
        if !fresh || !pass || !same_part || !arrived || *tick < started {
            beginning = None;
        } else if beginning.is_none() {
            beginning = Some(*tick);
        }
    }
    beginning.is_some_and(|start| {
        end - start
            >= q.stable_duration_ticks
                .max(m.stable_duration_ticks)
                .max(rule.stopped_duration_ticks)
    })
}

fn same_part_pose(
    a: Option<&demo::RobotObservation>,
    b: Option<&demo::RobotObservation>,
    q: &demo::SimulationCarrierQualification,
) -> bool {
    match (
        a.and_then(|s| s.reading.as_ref()),
        b.and_then(|s| s.reading.as_ref()),
    ) {
        (
            Some(demo::robot_observation::Reading::Manipulation(a)),
            Some(demo::robot_observation::Reading::Carrier(b)),
        ) => a
            .part_pose
            .as_ref()
            .zip(b.part_pose.as_ref())
            .is_some_and(|(a, b)| close_pose(a, b, q.max_position_error_m, q.max_angle_error_rad)),
        _ => false,
    }
}

fn at_target(
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
    s: &demo::RobotObservation,
) -> bool {
    let (Some(target), Some(demo::robot_observation::Reading::Odometry(o))) =
        (&binding.target_pose, &s.reading)
    else {
        return false;
    };
    o.pose.as_ref().is_some_and(|p| {
        s.schema_version == "engram.swarm-demo/observation.v1"
            && s.available
            && (p.x_m - target.x_m).hypot(p.y_m - target.y_m) + o.position_uncertainty_m
                <= rule.position_tolerance_m
            && close_pose(
                &demo::Pose {
                    x_m: target.x_m,
                    y_m: target.y_m,
                    z_m: target.z_m,
                    ..*p
                },
                target,
                rule.position_tolerance_m,
                rule.heading_tolerance_rad,
            )
            && o.position_uncertainty_m <= rule.max_position_uncertainty_m
            && o.speed_m_s <= rule.stopped_speed_m_s
            && o.yaw_rate_rad_s.abs() <= rule.stopped_yaw_rate_rad_s
    })
}

#[cfg(test)]
#[path = "execution_carrier_tests.rs"]
mod tests;
