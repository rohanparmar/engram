//! Opt-in single-arm named custody effects from correlated physical evidence.
use engram_core::demo;
use engram_mission::{valid_name, MissionError};

pub(super) const PROFILE: &str = "engram.swarm-demo/execution-profile.v3";
pub(super) const COMMAND: &str = "engram.swarm-demo/command.v3";
pub(super) const OBSERVATION: &str = "engram.swarm-demo/observation.v3";
pub(super) const FLOOR_OBSERVATION: &str = "engram.swarm-demo/observation.v5";
pub(super) const MULTI_OBSERVATION: &str = "engram.swarm-demo/observation.v4";
pub(super) const PICKUP_EFFECT: &str = "simulation.part-held-stopped";
pub(super) const PLACE_EFFECT: &str = "simulation.part-supported-released";

pub(super) fn names(request: &demo::SkillRequest) -> Option<(&str, &str, &str)> {
    match request.operation.as_ref()? {
        demo::skill_request::Operation::Pickup(p) => Some((&p.part_name, &p.grasp_name, "")),
        demo::skill_request::Operation::Place(p) => {
            Some((&p.part_name, &p.grasp_name, &p.destination_name))
        }
        demo::skill_request::Operation::CooperativePickup(p) => {
            Some((&p.part_name, &p.grasp_name, ""))
        }
        demo::skill_request::Operation::CooperativePlace(p) => {
            Some((&p.part_name, &p.grasp_name, &p.destination_name))
        }
        demo::skill_request::Operation::LoadedTransport(p) => {
            Some((&p.part_name, &p.grasp_name, ""))
        }
        _ => None,
    }
}

pub(super) fn validate(binding: &demo::SimulationSkillBinding) -> Result<(), MissionError> {
    validate_single(binding, 10.0)
}
fn validate_single(
    binding: &demo::SimulationSkillBinding,
    maximum_mass: f64,
) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let (part, grasp, destination) =
        names(binding.request.as_ref().ok_or(invalid)?).ok_or(invalid)?;
    let q = binding.manipulation.as_ref().ok_or(invalid)?;
    if !q.support_target_name.is_empty() {
        let pose = q.support_target_pose.as_ref().ok_or(invalid)?;
        if binding.stage.is_none()
            || destination != q.support_target_name
            || ![
                "solar-01.base",
                "solar-02.base",
                "solar-03.base",
                "solar-04.base",
                "rack-01.base",
                "rack-02.base",
            ]
            .contains(&part)
            || q.support_target_name != format!("{part}.floor-goal")
            || !q.additional_mate_names.is_empty()
            || ![
                pose.x_m, pose.y_m, pose.z_m, pose.qx, pose.qy, pose.qz, pose.qw,
            ]
            .iter()
            .all(|v| v.is_finite())
            || (pose.qx * pose.qx + pose.qy * pose.qy + pose.qz * pose.qz + pose.qw * pose.qw - 1.0)
                .abs()
                > 0.000_001
        {
            return Err(invalid);
        }
    } else if q.support_target_pose.is_some() {
        return Err(invalid);
    }
    if binding.target_pose.is_some()
        || binding.lift.is_some()
        || !["A1", "L1", "S1"].contains(&q.robot_name.as_str())
        || !valid_name(part)
        || !valid_name(grasp)
        || (!destination.is_empty() && !valid_name(destination))
        || q.part_name != part
        || q.grasp_name != grasp
        || q.destination_name != destination
        || grasp != format!("{part}.grasp.{}", q.grasp_index)
        || q.additional_mate_names.len() > 3
        || (!q.additional_mate_names.is_empty()
            && (binding.stage.is_none() || destination.is_empty()))
        || q.additional_mate_names
            .iter()
            .any(|name| !valid_name(name) || name == destination)
        || q.additional_mate_names
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
        || q.grasp_index > 7
        || q.sensor_name != format!("{}.arm.manipulation", q.robot_name)
        || q.sensor_profile_sha256.len() != 32
        || !q.part_mass_kg.is_finite()
        || q.part_mass_kg <= 0.0
        || q.part_mass_kg > maximum_mass
        || ![
            (q.position_tolerance_m, 0.02),
            (q.orientation_tolerance_rad, std::f64::consts::PI / 60.0),
            (q.stopped_velocity_m_s, 0.02),
            (q.stopped_angular_velocity_rad_s, 0.02),
            (q.max_tool_force_n, 600.0),
        ]
        .iter()
        .all(|(v, max)| v.is_finite() && *v > 0.0 && v <= max)
        || !q.min_support_force_n.is_finite()
        || q.min_support_force_n < 0.05
        || q.min_support_force_n > q.part_mass_kg * 9.81
        || !(1000..=5000).contains(&q.stable_duration_ticks)
    {
        return Err(invalid);
    }
    Ok(())
}

pub(super) fn passes(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    let q = if let Some(pair) = &binding.cooperative {
        if sample.robot_id == binding.robot_id {
            pair.primary.as_ref()
        } else if sample.robot_id == pair.partner_robot_id {
            pair.partner.as_ref()
        } else {
            None
        }
    } else {
        binding.manipulation.as_ref()
    };
    let Some(q) = q else {
        return false;
    };
    passes_qualification(
        q,
        sample,
        if binding.cooperative.is_some() {
            0.2
        } else {
            0.5
        },
    )
}
fn passes_qualification(
    q: &demo::SimulationManipulationQualification,
    sample: &demo::RobotObservation,
    load_fraction: f64,
) -> bool {
    let Some(demo::robot_observation::Reading::Manipulation(m)) = &sample.reading else {
        return false;
    };
    if !sample.available
        || sample.schema_version
            != if !q.support_target_name.is_empty() {
                FLOOR_OBSERVATION
            } else if q.additional_mate_names.is_empty() {
                OBSERVATION
            } else {
                MULTI_OBSERVATION
            }
        || m.additional_mates
            .iter()
            .map(|m| m.mate_name.as_str())
            .collect::<Vec<_>>()
            != q.additional_mate_names
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        || !m.additional_mates.iter().all(|m| mate_passes(q, m))
        || sample.sensor_name != q.sensor_name
        || sample.source_profile_sha256 != q.sensor_profile_sha256
        || m.part_name != q.part_name
        || m.grasp_name != q.grasp_name
        || m.destination_name != q.destination_name
        || !m.grasp_connector_binding_valid
        || m.part_speed_m_s > q.stopped_velocity_m_s
        || m.part_angular_speed_rad_s > q.stopped_angular_velocity_rad_s
        || m.tool_contact_force_n > q.max_tool_force_n
        || m.grasp_connector_force_n > q.max_tool_force_n
    {
        return false;
    }
    if !q.support_target_name.is_empty() {
        return floor_passes(q, m);
    }
    if q.destination_name.is_empty() {
        m.grasp_connector_active
            && m.position_error_m <= q.position_tolerance_m
            && m.orientation_error_rad <= q.orientation_tolerance_rad
            && m.relative_speed_m_s <= q.stopped_velocity_m_s
            && m.relative_angular_speed_rad_s <= q.stopped_angular_velocity_rad_s
            && m.tool_contact_force_n >= 0.05
            && m.grasp_connector_force_n >= q.part_mass_kg * 9.81 * load_fraction
            && m.support_force_n < q.part_mass_kg * 9.81 * 0.1
            && !m.support_connector_active
    } else {
        !m.grasp_connector_active
            && m.grasp_connector_force_n == 0.0
            && m.tool_contact_force_n < 0.05
            && m.support_connector_active
            && m.support_connector_binding_valid
            && m.support_observed
            && !m.support_latch_fault
            && m.support_position_error_m <= q.position_tolerance_m
            && m.support_orientation_error_rad <= q.orientation_tolerance_rad
            && m.support_relative_speed_m_s <= q.stopped_velocity_m_s
            && m.support_relative_angular_speed_rad_s <= q.stopped_angular_velocity_rad_s
            && m.support_contact_force_n
                + m.additional_mates
                    .iter()
                    .map(|mate| mate.contact_force_n)
                    .sum::<f64>()
                >= q.min_support_force_n
    }
}

pub(super) fn valid_reading(m: &demo::ManipulationReadings) -> bool {
    let pose = |p: &Option<demo::Pose>| {
        p.as_ref().is_some_and(|p| {
            [p.x_m, p.y_m, p.z_m, p.qx, p.qy, p.qz, p.qw]
                .iter()
                .all(|v| v.is_finite())
                && (p.qx * p.qx + p.qy * p.qy + p.qz * p.qz + p.qw * p.qw - 1.0).abs() <= 0.000_001
        })
    };
    m.additional_mates.len() <= 3
        && m.additional_mates
            .windows(2)
            .all(|p| p[0].mate_name < p[1].mate_name)
        && m.additional_mates.iter().all(|p| {
            valid_name(&p.mate_name)
                && p.mate_name != m.destination_name
                && [
                    p.position_error_m,
                    p.orientation_error_rad,
                    p.contact_force_n,
                    p.relative_speed_m_s,
                    p.relative_angular_speed_rad_s,
                ]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.0)
        })
        && valid_name(&m.part_name)
        && valid_name(&m.grasp_name)
        && (m.destination_name.is_empty() || valid_name(&m.destination_name))
        && (m.support_name.is_empty() || valid_name(&m.support_name))
        && pose(&m.tool_pose)
        && pose(&m.part_pose)
        && [
            m.position_error_m,
            m.orientation_error_rad,
            m.relative_speed_m_s,
            m.part_speed_m_s,
            m.tool_contact_force_n,
            m.support_force_n,
            m.grasp_connector_force_n,
            m.support_position_error_m,
            m.support_orientation_error_rad,
            m.support_contact_force_n,
            m.support_relative_speed_m_s,
            m.support_relative_angular_speed_rad_s,
            m.relative_angular_speed_rad_s,
            m.part_angular_speed_rad_s,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
}

fn mate_passes(
    q: &demo::SimulationManipulationQualification,
    m: &demo::AssemblyMateReadings,
) -> bool {
    m.connector_active
        && m.connector_binding_valid
        && m.observed
        && !m.latch_fault
        && m.position_error_m <= q.position_tolerance_m
        && m.orientation_error_rad <= q.orientation_tolerance_rad
        && m.relative_speed_m_s <= q.stopped_velocity_m_s
        && m.relative_angular_speed_rad_s <= q.stopped_angular_velocity_rad_s
}

pub(super) fn partner(request: &demo::SkillRequest) -> Option<(&[u8], &str)> {
    match request.operation.as_ref()? {
        demo::skill_request::Operation::CooperativePickup(p) => {
            Some((&p.partner_robot_id, &p.partner_grasp_name))
        }
        demo::skill_request::Operation::CooperativePlace(p) => {
            Some((&p.partner_robot_id, &p.partner_grasp_name))
        }
        demo::skill_request::Operation::LoadedTransport(p) if !p.partner_robot_id.is_empty() => {
            Some((&p.partner_robot_id, &p.partner_grasp_name))
        }
        _ => None,
    }
}

pub(super) fn is_transport(request: &demo::SkillRequest) -> bool {
    matches!(
        request.operation,
        Some(demo::skill_request::Operation::LoadedTransport(_))
    )
}

pub(super) fn validate_construction(
    binding: &demo::SimulationSkillBinding,
) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let request = binding.request.as_ref().ok_or(invalid)?;
    let (part, grasp, destination) = names(request).ok_or(invalid)?;
    if binding.stage.is_none() || binding.lift.is_some() {
        return Err(invalid);
    }
    let mut primary = binding.clone();
    if is_transport(request) {
        let demo::skill_request::Operation::LoadedTransport(carry) =
            request.operation.as_ref().ok_or(invalid)?
        else {
            return Err(invalid);
        };
        let target = binding.target_pose.as_ref().ok_or(invalid)?;
        if !valid_name(&carry.destination_zone)
            || binding.max_speed_m_s > 0.12
            || ![
                target.x_m, target.y_m, target.z_m, target.qx, target.qy, target.qz, target.qw,
            ]
            .iter()
            .all(|v| v.is_finite())
            || target.qx != 0.0
            || target.qy != 0.0
            || (target.qz * target.qz + target.qw * target.qw - 1.0).abs() > 0.000_001
            || (carry.partner_robot_id.is_empty() != carry.partner_grasp_name.is_empty())
        {
            return Err(invalid);
        }
        primary.target_pose = None;
    }
    if let Some((robot, peer_grasp)) = partner(request) {
        let q = binding.cooperative.as_ref().ok_or(invalid)?;
        super::wire::id(robot)?;
        if binding.manipulation.is_some()
            || robot == binding.robot_id
            || q.partner_robot_id != robot
            || !valid_name(&q.partner_manifest_version)
            || q.partner_manifest_activation_generation == 0
            || q.partner_manifest_sha256.len() != 32
        {
            return Err(invalid);
        }
        let a = q.primary.as_ref().ok_or(invalid)?;
        let b = q.partner.as_ref().ok_or(invalid)?;
        if !matches!(
            (a.robot_name.as_str(), b.robot_name.as_str()),
            ("A1", "L1") | ("L1", "A1")
        ) || a.part_mass_kg <= 10.0
            || a.part_mass_kg.to_bits() != b.part_mass_kg.to_bits()
            || a.grasp_index == b.grasp_index
            || a.grasp_name == b.grasp_name
            || a.additional_mate_names != b.additional_mate_names
            || a.sensor_profile_sha256 != b.sensor_profile_sha256
            || a.stable_duration_ticks != b.stable_duration_ticks
            || a.max_wall_duration_ns != b.max_wall_duration_ns
        {
            return Err(invalid);
        }
        primary.manipulation = Some(a.clone());
        validate_single(&primary, 20.0)?;
        let mut peer = primary;
        peer.manipulation = Some(b.clone());
        peer.request = Some(demo::SkillRequest {
            operation: Some(if destination.is_empty() {
                demo::skill_request::Operation::Pickup(demo::Pickup {
                    part_name: part.into(),
                    grasp_name: peer_grasp.into(),
                })
            } else {
                demo::skill_request::Operation::Place(demo::Place {
                    part_name: part.into(),
                    grasp_name: peer_grasp.into(),
                    destination_name: destination.into(),
                })
            }),
        });
        validate_single(&peer, 20.0)?;
    } else {
        if binding.cooperative.is_some() {
            return Err(invalid);
        }
        validate_single(&primary, 10.0)?;
    }
    if grasp.is_empty() {
        return Err(invalid);
    }
    Ok(())
}

fn floor_passes(
    q: &demo::SimulationManipulationQualification,
    m: &demo::ManipulationReadings,
) -> bool {
    let (Some(actual), Some(target)) = (&m.part_pose, &q.support_target_pose) else {
        return false;
    };
    !m.grasp_connector_active
        && m.grasp_connector_force_n == 0.0
        && m.tool_contact_force_n < 0.05
        && !m.support_connector_active
        && m.support_name == "floor"
        && m.support_observed
        && m.support_force_n >= q.part_mass_kg * 9.81 * 0.5
        && (actual.x_m - target.x_m)
            .hypot(actual.y_m - target.y_m)
            .hypot(actual.z_m - target.z_m)
            <= q.position_tolerance_m
        && 2.0
            * (actual.qx * target.qx
                + actual.qy * target.qy
                + actual.qz * target.qz
                + actual.qw * target.qw)
                .abs()
                .clamp(0.0, 1.0)
                .acos()
            <= q.orientation_tolerance_rad
}

#[cfg(test)]
mod floor_tests {
    use super::*;
    #[test]
    fn installed_floor_requires_released_supported_exact_target_pose() {
        let pose = demo::Pose {
            qw: 1.0,
            ..Default::default()
        };
        let q = demo::SimulationManipulationQualification {
            part_mass_kg: 4.0,
            position_tolerance_m: 0.02,
            orientation_tolerance_rad: 0.02,
            support_target_pose: Some(pose),
            ..Default::default()
        };
        let original = demo::ManipulationReadings {
            part_pose: Some(pose),
            support_name: "floor".into(),
            support_observed: true,
            support_force_n: 25.0,
            ..Default::default()
        };
        assert!(floor_passes(&q, &original));
        for mutate in [
            |m: &mut demo::ManipulationReadings| m.support_force_n = 0.0,
            |m: &mut demo::ManipulationReadings| m.grasp_connector_active = true,
            |m: &mut demo::ManipulationReadings| m.support_connector_active = true,
            |m: &mut demo::ManipulationReadings| m.support_observed = false,
            |m: &mut demo::ManipulationReadings| {
                m.support_name = "other-floor".into();
            },
            |m: &mut demo::ManipulationReadings| {
                m.part_pose.as_mut().unwrap().x_m = 0.021;
            },
            |m: &mut demo::ManipulationReadings| {
                m.part_pose = None;
            },
        ] {
            let mut bad = original.clone();
            mutate(&mut bad);
            assert!(!floor_passes(&q, &bad));
        }
    }
}
