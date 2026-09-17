//! Frozen public inspection predicate; canonical admission owns provenance and freshness.
use engram_core::demo;
use engram_mission::MissionError;
pub(super) const PROFILE: &str = "engram.swarm-demo/execution-profile.v6";
pub(super) const OBSERVATION: &str = "engram.swarm-demo/observation.v7";
pub(super) const EFFECT: &str = "simulation.assembly-inspected";
fn nonnegative(v: f64) -> bool {
    v.is_finite() && v >= 0.0
}
fn ordered<'a>(names: impl Iterator<Item = &'a str>) -> bool {
    let mut previous = None;
    for name in names {
        if !engram_mission::valid_name(name) || previous.is_some_and(|p| p >= name) {
            return false;
        }
        previous = Some(name);
    }
    true
}
fn valid_pose(p: &demo::Pose) -> bool {
    [p.x_m, p.y_m, p.z_m, p.qx, p.qy, p.qz, p.qw]
        .iter()
        .all(|v| v.is_finite())
        && ((p.qx * p.qx + p.qy * p.qy + p.qz * p.qz + p.qw * p.qw) - 1.0).abs() <= 1e-6
}
fn pose_passes(a: &demo::Pose, b: &demo::Pose, position: f64, angle: f64) -> bool {
    let distance =
        ((a.x_m - b.x_m).powi(2) + (a.y_m - b.y_m).powi(2) + (a.z_m - b.z_m).powi(2)).sqrt();
    let dot = (a.qx * b.qx + a.qy * b.qy + a.qz * b.qz + a.qw * b.qw)
        .abs()
        .clamp(0.0, 1.0);
    distance <= position && 2.0 * dot.acos() <= angle
}
pub(super) fn validate(binding: &demo::SimulationSkillBinding) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let q = binding.inspection.as_ref().ok_or(invalid)?;
    let stage = binding.stage.as_ref().ok_or(invalid)?;
    let Some(demo::skill_request::Operation::Inspect(request)) =
        binding.request.as_ref().and_then(|r| r.operation.as_ref())
    else {
        return Err(invalid);
    };
    if binding.target_pose.is_some()
        || binding.lift.is_some()
        || binding.manipulation.is_some()
        || binding.cooperative.is_some()
        || binding.service.is_some()
        || binding.robot_id.len() != 16
        || binding.robot_id.iter().all(|b| *b == 0)
        || request.assembly_name != q.assembly_name
        || !engram_mission::valid_name(&q.assembly_name)
        || q.robot_name != "I1"
        || q.sensor_name != "I1.construction.inspection"
        || [&q.sensor_profile_sha256, &q.goal_sha256, &q.design_sha256]
            .iter()
            .any(|h| h.len() != 32 || h.iter().all(|b| *b == 0))
        || stage.expected_predicate != EFFECT
        || !stage.completes_task
        || !engram_mission::valid_name(&stage.stage_name)
        || !(1..=28).contains(&q.parts.len())
        || !(1..=96).contains(&q.mate_names.len())
        || !(1..=96).contains(&q.requirement_names.len())
        || !ordered(q.parts.iter().map(|p| p.part_name.as_str()))
        || !ordered(q.mate_names.iter().map(String::as_str))
        || q.requirement_names
            != [
                format!("assembly-inspected:{}", q.assembly_name),
                format!("assembly-stable:{}", q.assembly_name),
            ]
        || q.parts.iter().any(|p| {
            !p.target_pose.as_ref().is_some_and(valid_pose)
                || !nonnegative(p.minimum_floor_support_force_n)
        })
        || !q
            .parts
            .iter()
            .any(|p| p.minimum_floor_support_force_n > 0.0)
        || ![
            (q.position_tolerance_m, 0.02),
            (q.orientation_tolerance_rad, std::f64::consts::PI / 60.0),
            (q.stopped_velocity_m_s, 0.02),
            (q.stopped_angular_velocity_rad_s, 0.02),
            (q.maximum_view_range_m, 3.0),
        ]
        .iter()
        .all(|(v, max)| v.is_finite() && *v > 0.0 && v <= max)
        || !(1000..=5000).contains(&q.stable_duration_ticks)
        || q.stable_duration_ticks >= binding.max_duration_ticks
    {
        return Err(invalid);
    }
    Ok(())
}
pub(super) fn valid_reading(r: &demo::ConstructionInspectionReadings) -> bool {
    engram_mission::valid_name(&r.assembly_name)
        && r.sensor_pose.as_ref().is_some_and(valid_pose)
        && (1..=28).contains(&r.parts.len())
        && (1..=96).contains(&r.mates.len())
        && ordered(r.parts.iter().map(|p| p.part_name.as_str()))
        && ordered(r.mates.iter().map(|m| m.mate_name.as_str()))
        && r.parts.iter().all(|p| {
            [
                p.speed_m_s,
                p.angular_speed_rad_s,
                p.floor_support_force_n,
                p.view_range_m,
            ]
            .iter()
            .all(|v| nonnegative(*v))
                && (!p.visible || p.pose.as_ref().is_some_and(valid_pose))
        })
        && r.mates.iter().all(|m| {
            [
                m.position_error_m,
                m.orientation_error_rad,
                m.contact_force_n,
                m.relative_speed_m_s,
                m.relative_angular_speed_rad_s,
            ]
            .iter()
            .all(|v| nonnegative(*v))
        })
}
pub(super) fn passes(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    if validate(binding).is_err()
        || sample.schema_version != OBSERVATION
        || !sample.available
        || sample.robot_id != binding.robot_id
    {
        return false;
    }
    let Some(q) = binding.inspection.as_ref() else {
        return false;
    };
    if sample.sensor_name != q.sensor_name
        || sample.source_profile_sha256 != q.sensor_profile_sha256
    {
        return false;
    }
    let Some(demo::robot_observation::Reading::ConstructionInspection(r)) = sample.reading.as_ref()
    else {
        return false;
    };
    valid_reading(r)
        && r.assembly_name == q.assembly_name
        && r.parts.len() == q.parts.len()
        && r.mates.len() == q.mate_names.len()
        && r.parts.iter().zip(&q.parts).all(|(p, target)| {
            p.part_name == target.part_name
                && p.visible
                && p.grasp_released
                && p.view_range_m <= q.maximum_view_range_m
                && p.speed_m_s <= q.stopped_velocity_m_s
                && p.angular_speed_rad_s <= q.stopped_angular_velocity_rad_s
                && p.floor_support_force_n >= target.minimum_floor_support_force_n
                && p.pose
                    .as_ref()
                    .zip(target.target_pose.as_ref())
                    .is_some_and(|(a, b)| {
                        pose_passes(a, b, q.position_tolerance_m, q.orientation_tolerance_rad)
                    })
        })
        && r.mates.iter().zip(&q.mate_names).all(|(m, name)| {
            &m.mate_name == name
                && m.connector_active
                && m.connector_binding_valid
                && m.observed
                && !m.latch_fault
                && m.position_error_m <= q.position_tolerance_m
                && m.orientation_error_rad <= q.orientation_tolerance_rad
                && m.relative_speed_m_s <= q.stopped_velocity_m_s
                && m.relative_angular_speed_rad_s <= q.stopped_angular_velocity_rad_s
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pose() -> demo::Pose {
        demo::Pose {
            qw: 1.0,
            ..Default::default()
        }
    }
    fn fixture() -> (demo::SimulationSkillBinding, demo::RobotObservation) {
        let binding = demo::SimulationSkillBinding {
            robot_id: vec![1; 16],
            max_duration_ticks: 5000,
            max_speed_m_s: 0.1,
            request: Some(demo::SkillRequest {
                operation: Some(demo::skill_request::Operation::Inspect(demo::Inspect {
                    assembly_name: "solar-01".into(),
                })),
            }),
            stage: Some(demo::SimulationTaskStage {
                stage_name: "inspect".into(),
                expected_predicate: EFFECT.into(),
                completes_task: true,
                ..Default::default()
            }),
            inspection: Some(demo::SimulationInspectionQualification {
                assembly_name: "solar-01".into(),
                robot_name: "I1".into(),
                sensor_name: "I1.construction.inspection".into(),
                sensor_profile_sha256: vec![2; 32],
                goal_sha256: vec![3; 32],
                design_sha256: vec![4; 32],
                parts: vec![demo::InspectionPartTarget {
                    part_name: "solar-01.base".into(),
                    target_pose: Some(pose()),
                    minimum_floor_support_force_n: 1.0,
                }],
                mate_names: vec!["solar-01.base-to-mast".into()],
                requirement_names: vec![
                    "assembly-inspected:solar-01".into(),
                    "assembly-stable:solar-01".into(),
                ],
                position_tolerance_m: 0.02,
                orientation_tolerance_rad: std::f64::consts::PI / 60.0,
                stopped_velocity_m_s: 0.02,
                stopped_angular_velocity_rad_s: 0.02,
                maximum_view_range_m: 3.0,
                stable_duration_ticks: 1000,
            }),
            ..Default::default()
        };
        let sample = demo::RobotObservation {
            schema_version: OBSERVATION.into(),
            robot_id: binding.robot_id.clone(),
            sensor_name: "I1.construction.inspection".into(),
            source_profile_sha256: vec![2; 32],
            available: true,
            reading: Some(demo::robot_observation::Reading::ConstructionInspection(
                demo::ConstructionInspectionReadings {
                    assembly_name: "solar-01".into(),
                    sensor_pose: Some(pose()),
                    parts: vec![demo::InspectionPartReadings {
                        part_name: "solar-01.base".into(),
                        pose: Some(pose()),
                        floor_support_force_n: 2.0,
                        grasp_released: true,
                        visible: true,
                        view_range_m: 1.0,
                        ..Default::default()
                    }],
                    mates: vec![demo::AssemblyMateReadings {
                        mate_name: "solar-01.base-to-mast".into(),
                        connector_active: true,
                        connector_binding_valid: true,
                        observed: true,
                        ..Default::default()
                    }],
                },
            )),
            ..Default::default()
        };
        (binding, sample)
    }
    #[test]
    fn exact_public_inspection_can_pass_and_missing_part_cannot() {
        let (binding, mut sample) = fixture();
        assert!(validate(&binding).is_ok());
        assert!(passes(&binding, &sample));
        if let Some(demo::robot_observation::Reading::ConstructionInspection(r)) =
            sample.reading.as_mut()
        {
            r.parts.clear();
        }
        assert!(!passes(&binding, &sample));
    }
    fn reading(s: &mut demo::RobotObservation) -> &mut demo::ConstructionInspectionReadings {
        let Some(demo::robot_observation::Reading::ConstructionInspection(r)) = s.reading.as_mut()
        else {
            panic!("fixture")
        };
        r
    }
    #[test]
    fn unavailable_occluded_wrong_part_unstable_and_severed_mates_cannot_pass() {
        let (binding, original) = fixture();
        for change in [
            |r: &mut demo::ConstructionInspectionReadings| r.parts[0].visible = false,
            |r: &mut demo::ConstructionInspectionReadings| r.parts[0].grasp_released = false,
            |r: &mut demo::ConstructionInspectionReadings| r.parts[0].view_range_m = 3.01,
            |r: &mut demo::ConstructionInspectionReadings| r.parts[0].floor_support_force_n = 0.0,
            |r: &mut demo::ConstructionInspectionReadings| r.parts[0].speed_m_s = 0.021,
            |r: &mut demo::ConstructionInspectionReadings| r.parts[0].angular_speed_rad_s = 0.021,
            |r: &mut demo::ConstructionInspectionReadings| {
                r.parts[0].pose.as_mut().unwrap().x_m = 0.021;
            },
            |r: &mut demo::ConstructionInspectionReadings| {
                r.parts[0].pose.as_mut().unwrap().qw = 0.0;
            },
            |r: &mut demo::ConstructionInspectionReadings| {
                r.parts[0].part_name = "wrong-panel".into();
            },
            |r: &mut demo::ConstructionInspectionReadings| {
                r.parts[0].floor_support_force_n = f64::NAN;
            },
            |r: &mut demo::ConstructionInspectionReadings| r.mates[0].connector_active = false,
            |r: &mut demo::ConstructionInspectionReadings| {
                r.mates[0].connector_binding_valid = false;
            },
            |r: &mut demo::ConstructionInspectionReadings| r.mates[0].observed = false,
            |r: &mut demo::ConstructionInspectionReadings| r.mates[0].latch_fault = true,
            |r: &mut demo::ConstructionInspectionReadings| r.mates[0].position_error_m = 0.021,
            |r: &mut demo::ConstructionInspectionReadings| r.mates[0].orientation_error_rad = 0.06,
            |r: &mut demo::ConstructionInspectionReadings| r.mates[0].relative_speed_m_s = 0.021,
            |r: &mut demo::ConstructionInspectionReadings| r.mates.clear(),
        ] {
            let mut sample = original.clone();
            change(reading(&mut sample));
            assert!(!passes(&binding, &sample));
        }
        let mut sample = original.clone();
        sample.available = false;
        assert!(!passes(&binding, &sample));
        sample = original.clone();
        sample.source_profile_sha256[0] ^= 1;
        assert!(!passes(&binding, &sample));
        sample = original.clone();
        sample.robot_id[0] ^= 1;
        assert!(!passes(&binding, &sample));
        sample = original;
        let r = reading(&mut sample);
        r.parts[0].visible = false;
        r.parts[0].pose = None;
        assert!(valid_reading(r));
        assert!(!passes(&binding, &sample));
    }
    #[test]
    fn frozen_qualification_rejects_missing_terminal_identity_duplicate_and_unsafe_targets() {
        let (original, sample) = fixture();
        for change in [
            |b: &mut demo::SimulationSkillBinding| b.stage = None,
            |b: &mut demo::SimulationSkillBinding| b.stage.as_mut().unwrap().completes_task = false,
            |b: &mut demo::SimulationSkillBinding| {
                let part = b.inspection.as_ref().unwrap().parts[0].clone();
                b.inspection.as_mut().unwrap().parts.push(part);
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.inspection
                    .as_mut()
                    .unwrap()
                    .mate_names
                    .push("solar-01.base-to-mast".into());
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.inspection.as_mut().unwrap().requirement_names.clear();
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.inspection.as_mut().unwrap().goal_sha256.clear();
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.inspection.as_mut().unwrap().maximum_view_range_m = 3.01;
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.inspection.as_mut().unwrap().parts[0].minimum_floor_support_force_n = 0.0;
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.inspection.as_mut().unwrap().parts[0]
                    .target_pose
                    .as_mut()
                    .unwrap()
                    .x_m = f64::INFINITY;
            },
        ] {
            let mut b = original.clone();
            change(&mut b);
            assert!(validate(&b).is_err());
            assert!(!passes(&b, &sample));
        }
    }
    #[test]
    fn quaternion_sign_is_equivalent_but_rotated_part_does_not_pass() {
        let (binding, mut sample) = fixture();
        reading(&mut sample).parts[0].pose.as_mut().unwrap().qw = -1.0;
        assert!(passes(&binding, &sample));
        let p = reading(&mut sample).parts[0].pose.as_mut().unwrap();
        p.qz = 0.05_f64.sin();
        p.qw = 0.05_f64.cos();
        assert!(!passes(&binding, &sample));
    }
}
