use super::*;

fn qualification(robot: &str, grasp: u32) -> demo::SimulationManipulationQualification {
    demo::SimulationManipulationQualification {
        robot_name: robot.into(),
        part_name: "solar-01.panel".into(),
        grasp_name: format!("solar-01.panel.grasp.{grasp}"),
        grasp_index: grasp,
        sensor_name: format!("{robot}.arm.manipulation"),
        sensor_profile_sha256: vec![1; 32],
        part_mass_kg: 16.0,
        position_tolerance_m: 0.02,
        orientation_tolerance_rad: 0.02,
        stopped_velocity_m_s: 0.02,
        stopped_angular_velocity_rad_s: 0.02,
        max_tool_force_n: 600.0,
        min_support_force_n: 0.05,
        stable_duration_ticks: 1000,
        ..Default::default()
    }
}
fn pair() -> demo::SimulationSkillBinding {
    let primary = qualification("A1", 0);
    let partner = qualification("L1", 1);
    demo::SimulationSkillBinding {
        robot_id: vec![1; 16],
        request: Some(demo::SkillRequest {
            operation: Some(demo::skill_request::Operation::CooperativePickup(
                demo::CooperativePickup {
                    part_name: primary.part_name.clone(),
                    grasp_name: primary.grasp_name.clone(),
                    partner_robot_id: vec![2; 16],
                    partner_grasp_name: partner.grasp_name.clone(),
                },
            )),
        }),
        cooperative: Some(demo::SimulationCooperativeQualification {
            partner_robot_id: vec![2; 16],
            primary: Some(primary),
            partner: Some(partner),
            ..Default::default()
        }),
        ..Default::default()
    }
}
fn reading(
    q: &demo::SimulationManipulationQualification,
    robot: &[u8],
    tick: u64,
) -> AdmittedObservation {
    let pose = demo::Pose {
        qw: 1.0,
        ..Default::default()
    };
    AdmittedObservation {
        sample: demo::RobotObservation {
            schema_version: super::super::execution_manipulation::OBSERVATION.into(),
            robot_id: robot.to_vec(),
            sensor_name: q.sensor_name.clone(),
            source_profile_sha256: q.sensor_profile_sha256.clone(),
            available: true,
            valid_for_ticks: 500,
            sample_time: Some(demo::SimulationTime {
                tick,
                ..Default::default()
            }),
            reading: Some(demo::robot_observation::Reading::Manipulation(
                demo::ManipulationReadings {
                    part_name: q.part_name.clone(),
                    grasp_name: q.grasp_name.clone(),
                    tool_pose: Some(pose),
                    part_pose: Some(pose),
                    grasp_connector_active: true,
                    grasp_connector_binding_valid: true,
                    tool_contact_force_n: 10.0,
                    grasp_connector_force_n: 100.0,
                    ..Default::default()
                },
            )),
            ..Default::default()
        },
        event_id: Uuid::now_v7(),
        evidence_id: Uuid::now_v7(),
        segment_id: Uuid::now_v7(),
    }
}
fn observations(binding: &demo::SimulationSkillBinding) -> Vec<AdmittedObservation> {
    let pair = binding.cooperative.as_ref().unwrap();
    [0, 500, 1000, 1500]
        .into_iter()
        .flat_map(|tick| {
            [
                reading(pair.primary.as_ref().unwrap(), &binding.robot_id, tick),
                reading(pair.partner.as_ref().unwrap(), &pair.partner_robot_id, tick),
            ]
        })
        .collect()
}
fn rule() -> demo::SimulationVerificationProfile {
    demo::SimulationVerificationProfile {
        max_observation_age_ticks: 250,
        stopped_duration_ticks: 1000,
        stopped_speed_m_s: 0.01,
        stopped_yaw_rate_rad_s: 0.01,
        position_tolerance_m: 0.02,
        heading_tolerance_rad: 0.02,
        max_position_uncertainty_m: 0.01,
        ..Default::default()
    }
}
fn manipulation(sample: &mut AdmittedObservation) -> &mut demo::ManipulationReadings {
    let Some(demo::robot_observation::Reading::Manipulation(reading)) = &mut sample.sample.reading
    else {
        panic!("fixture")
    };
    reading
}
#[test]
fn paired_interval_requires_both_continuous_streams_and_shared_measured_part() {
    let b = pair();
    assert!(construction_interval(
        &observations(&b),
        &b,
        &rule(),
        1500,
        0,
        1000
    ));
    let mut missing = observations(&b);
    missing.retain(|sample| sample.sample.robot_id == b.robot_id);
    assert!(!construction_interval(&missing, &b, &rule(), 1500, 0, 1000));
    let mut gap = observations(&b);
    gap.retain(|s| {
        !(s.sample.robot_id != b.robot_id && s.sample.sample_time.as_ref().unwrap().tick == 500)
    });
    assert!(!construction_interval(&gap, &b, &rule(), 1500, 0, 1000));
    for case in ["binding", "load", "pose", "freshness"] {
        let mut bad = observations(&b);
        for sample in bad.iter_mut().filter(|s| s.sample.robot_id != b.robot_id) {
            match case {
                "binding" => manipulation(sample).grasp_connector_binding_valid = false,
                "load" => manipulation(sample).grasp_connector_force_n = 0.0,
                "pose" => manipulation(sample).part_pose.as_mut().unwrap().x_m = 0.1,
                "freshness" => sample.sample.valid_for_ticks = 499,
                _ => unreachable!(),
            }
        }
        assert!(
            !construction_interval(&bad, &b, &rule(), 1500, 0, 1000),
            "{case}"
        );
    }
    assert!(!construction_interval(
        &observations(&b),
        &b,
        &rule(),
        1751,
        0,
        1000
    ));
    assert!(!construction_interval(
        &observations(&b),
        &b,
        &rule(),
        1500,
        0,
        1501
    ));
}
#[test]
fn multiple_mates_preserve_raw_unloaded_contact_but_require_every_support() {
    let mut q = qualification("A1", 0);
    q.destination_name = "rack-01.left-tray".into();
    q.additional_mate_names = vec!["rack-01.right-tray".into()];
    let b = demo::SimulationSkillBinding {
        manipulation: Some(q.clone()),
        ..Default::default()
    };
    let mut sample = reading(&q, &b.robot_id, 1000);
    sample.sample.schema_version = super::super::execution_manipulation::MULTI_OBSERVATION.into();
    let m = manipulation(&mut sample);
    m.destination_name.clone_from(&q.destination_name);
    m.grasp_connector_active = false;
    m.grasp_connector_force_n = 0.0;
    m.tool_contact_force_n = 0.0;
    m.support_connector_active = true;
    m.support_connector_binding_valid = true;
    m.support_observed = true;
    m.support_contact_force_n = 0.8;
    m.additional_mates = vec![demo::AssemblyMateReadings {
        mate_name: q.additional_mate_names[0].clone(),
        connector_active: true,
        connector_binding_valid: true,
        observed: true,
        contact_force_n: 0.0,
        ..Default::default()
    }];
    assert!(super::super::execution_manipulation::passes(
        &b,
        &sample.sample
    ));
    for case in ["inactive", "binding", "missing", "name", "no-support"] {
        let mut bad = sample.sample.clone();
        let Some(demo::robot_observation::Reading::Manipulation(m)) = &mut bad.reading else {
            panic!("fixture")
        };
        match case {
            "inactive" => m.additional_mates[0].connector_active = false,
            "binding" => m.additional_mates[0].connector_binding_valid = false,
            "missing" => m.additional_mates.clear(),
            "name" => m.additional_mates[0].mate_name = "rack-02.right-tray".into(),
            "no-support" => m.support_contact_force_n = 0.0,
            _ => unreachable!(),
        }
        assert!(
            !super::super::execution_manipulation::passes(&b, &bad),
            "{case}"
        );
    }
}
