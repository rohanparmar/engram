use super::*;

pub(super) fn binding() -> demo::SimulationSkillBinding {
    demo::SimulationSkillBinding {
        robot_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
        stage: Some(demo::SimulationTaskStage::default()),
        max_duration_ticks: 30_000,
        max_speed_m_s: 0.1,
        request: Some(demo::SkillRequest {
            operation: Some(demo::skill_request::Operation::Place(demo::Place {
                part_name: "solar-04.base".into(),
                grasp_name: "solar-04.base.grasp.0".into(),
                destination_name: "C2-base-support".into(),
            })),
        }),
        manipulation: Some(demo::SimulationManipulationQualification {
            robot_name: "A1".into(),
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
            destination_name: "C2-base-support".into(),
            sensor_name: "A1.arm.manipulation".into(),
            sensor_profile_sha256: vec![1; 32],
            part_mass_kg: 6.0,
            position_tolerance_m: 0.02,
            orientation_tolerance_rad: 0.04,
            stopped_velocity_m_s: 0.02,
            stopped_angular_velocity_rad_s: 0.02,
            max_tool_force_n: 600.0,
            min_support_force_n: 1.0,
            stable_duration_ticks: 1000,
            max_wall_duration_ns: 180_000_000_000,
            ..Default::default()
        }),
        carrier: Some(demo::SimulationCarrierQualification {
            carrier_robot_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
            carrier_name: "C2".into(),
            carrier_manifest_version: "carrier-v1".into(),
            carrier_manifest_activation_generation: 1,
            carrier_manifest_sha256: vec![2; 32],
            support_target_name: "C2-base-support".into(),
            support_pose_relative: Some(demo::Pose {
                x_m: 0.85,
                z_m: -0.12,
                qz: -std::f64::consts::FRAC_1_SQRT_2,
                qw: std::f64::consts::FRAC_1_SQRT_2,
                ..Default::default()
            }),
            fork_sensor_name: "C2.carrier".into(),
            fork_binding_sha256: vec![1; 32],
            part_mass_kg: 6.0,
            max_position_error_m: 0.02,
            max_angle_error_rad: 0.04,
            max_relative_speed_m_s: 0.02,
            max_relative_angular_speed_rad_s: 0.02,
            stable_duration_ticks: 1000,
        }),
        ..Default::default()
    }
}

#[test]
fn exact_carrier_qualification_admits_supported_place_and_refuses_delegated_lift() {
    let b = binding();
    assert!(validate(&b).is_ok());
    let mut unsupported = b.clone();
    unsupported.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Lift(demo::Lift {
            target_name: "travel".into(),
        })),
    });
    assert!(validate(&unsupported).is_err());
    let mut same_robot = b;
    same_robot
        .carrier
        .as_mut()
        .unwrap()
        .carrier_robot_id
        .clone_from(&same_robot.robot_id);
    assert!(validate(&same_robot).is_err());
}
fn sample(b: &demo::SimulationSkillBinding) -> demo::RobotObservation {
    let q = b.carrier.as_ref().unwrap();
    demo::RobotObservation {
        schema_version: OBSERVATION.into(),
        robot_id: q.carrier_robot_id.clone(),
        sensor_name: q.fork_sensor_name.clone(),
        source_profile_sha256: q.fork_binding_sha256.clone(),
        available: true,
        reading: Some(demo::robot_observation::Reading::Carrier(
            demo::CarrierReadings {
                part_name: "solar-04.base".into(),
                support_target_name: q.support_target_name.clone(),
                part_pose: Some(demo::Pose {
                    qw: 1.0,
                    ..Default::default()
                }),
                support_pose: Some(demo::Pose {
                    qw: 1.0,
                    ..Default::default()
                }),
                fork_contact_force_n: vec![29.43, 29.43],
                lift_load_n: 58.86,
                ..Default::default()
            },
        )),
        ..Default::default()
    }
}
#[test]
fn measured_carrier_support_requires_both_forks_and_exact_source() {
    let b = binding();
    let good = sample(&b);
    assert!(passes(&b, &good));
    for fault in 0..7 {
        let mut s = good.clone();
        match fault {
            0 => s.robot_id = uuid::Uuid::now_v7().as_bytes().to_vec(),
            1 => s.source_profile_sha256 = vec![7; 32],
            2 => s.sensor_name = "C1.carrier".into(),
            3 => s.available = false,
            _ => {
                let Some(demo::robot_observation::Reading::Carrier(r)) = &mut s.reading else {
                    panic!("fixture")
                };
                match fault {
                    4 => r.fork_contact_force_n[1] = 0.0,
                    5 => r.part_pose.as_mut().unwrap().x_m = 0.03,
                    _ => r.relative_speed_m_s = f64::NAN,
                }
            }
        }
        assert!(!passes(&b, &s), "fault {fault}");
    }
}

fn transition(
    c: &mut super::super::custody::CustodyReplay,
    b: &demo::SimulationSkillBinding,
    verdict: demo::EffectVerdict,
) {
    let cmd = demo::SkillCommand {
        execution_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
        robot_id: b.robot_id.clone(),
        request: b.request.clone(),
        ..Default::default()
    };
    c.requested(&cmd, b, 1).unwrap();
    c.verified(
        &cmd,
        &demo::SimulationExecutionVerified {
            verification: Some(demo::VerificationResult {
                execution_id: cmd.execution_id.clone(),
                verification_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
                verdict: verdict as i32,
                ..Default::default()
            }),
            outcome_event_id: uuid::Uuid::now_v7().as_bytes().to_vec(),
            ..Default::default()
        },
        b,
        2,
    )
    .unwrap();
}
#[test]
fn verified_carrier_handoff_allows_only_exact_supported_retrieval() {
    let b = binding();
    let mut pickup = b.clone();
    pickup.carrier = None;
    pickup.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Pickup(demo::Pickup {
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
        })),
    });
    pickup
        .manipulation
        .as_mut()
        .unwrap()
        .destination_name
        .clear();
    let mut c = super::super::custody::CustodyReplay::default();
    transition(&mut c, &pickup, demo::EffectVerdict::Verified);
    transition(&mut c, &b, demo::EffectVerdict::Verified);
    let mut retrieve = pickup;
    retrieve.carrier = b.carrier.clone();
    let robot = super::super::wire::id(&b.robot_id).unwrap();
    assert!(c
        .check_binding(robot, retrieve.request.as_ref().unwrap(), &retrieve)
        .is_ok());
    assert!(c.check(robot, retrieve.request.as_ref().unwrap()).is_err());
    retrieve.carrier.as_mut().unwrap().support_target_name = "wrong-support".into();
    assert!(c
        .check_binding(robot, retrieve.request.as_ref().unwrap(), &retrieve)
        .is_err());
}

fn released_arm(b: &demo::SimulationSkillBinding) -> demo::RobotObservation {
    let m = b.manipulation.as_ref().unwrap();
    demo::RobotObservation {
        schema_version: super::super::execution_manipulation::OBSERVATION.into(),
        robot_id: b.robot_id.clone(),
        sensor_name: m.sensor_name.clone(),
        source_profile_sha256: m.sensor_profile_sha256.clone(),
        available: true,
        reading: Some(demo::robot_observation::Reading::Manipulation(
            demo::ManipulationReadings {
                part_name: m.part_name.clone(),
                grasp_name: m.grasp_name.clone(),
                destination_name: m.destination_name.clone(),
                part_pose: Some(demo::Pose {
                    qw: 1.0,
                    ..Default::default()
                }),
                tool_pose: Some(demo::Pose {
                    qw: 1.0,
                    ..Default::default()
                }),
                grasp_connector_binding_valid: true,
                ..Default::default()
            },
        )),
        ..Default::default()
    }
}
#[test]
fn handoff_requires_continuous_independent_release_and_support_streams() {
    let b = binding();
    let mut samples = Vec::new();
    for tick in (1000..=2000).step_by(50) {
        for mut s in [sample(&b), released_arm(&b)] {
            s.sample_time = Some(demo::SimulationTime {
                tick,
                ..Default::default()
            });
            s.valid_for_ticks = 50;
            samples.push(s);
        }
    }
    let rule = demo::SimulationVerificationProfile {
        stopped_duration_ticks: 1000,
        max_observation_age_ticks: 50,
        ..Default::default()
    };
    assert!(interval(
        &samples.iter().collect::<Vec<_>>(),
        &b,
        &rule,
        2000,
        500,
        1000
    ));
    samples.remove(20);
    assert!(!interval(
        &samples.iter().collect::<Vec<_>>(),
        &b,
        &rule,
        2000,
        500,
        1000
    ));
}
fn profile() -> demo::SimulationExecutionProfile {
    let id = || uuid::Uuid::now_v7().as_bytes().to_vec();
    let mut first = binding();
    first.task_name = "solar-04.base".into();
    first.manifest_version = "A1-v1".into();
    first.manifest_activation_generation = 1;
    first.manifest_sha256 = vec![3; 32];
    first.stage = Some(demo::SimulationTaskStage {
        stage_name: "handoff".into(),
        expected_predicate: "simulation.part-supported-released".into(),
        ..Default::default()
    });
    let mut last = first.clone();
    last.carrier = None;
    last.stage = Some(demo::SimulationTaskStage {
        stage_name: "final-install".into(),
        required_predecessors: vec!["handoff".into()],
        expected_predicate: "simulation.part-supported-released".into(),
        completes_task: true,
    });
    last.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Place(demo::Place {
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
            destination_name: "solar-04.base.floor-goal".into(),
        })),
    });
    let m = last.manipulation.as_mut().unwrap();
    m.destination_name = "solar-04.base.floor-goal".into();
    m.support_target_name.clone_from(&m.destination_name);
    m.support_target_pose = Some(demo::Pose {
        qw: 1.0,
        ..Default::default()
    });
    let peer = first.carrier.as_ref().unwrap().carrier_robot_id.clone();
    let workers = [first.robot_id.clone(), peer]
        .into_iter()
        .map(|robot| demo::SimulationWorkerBinding {
            robot_id: robot,
            actor_id: id(),
            sensor_actor_id: id(),
        })
        .collect();
    let mut skills = vec![first, last];
    for b in &mut skills {
        let procedure = engram_core::proto::ProcedureVersion {
            procedure_id: id(),
            version: "place-v1".into(),
            goal: "measured support".into(),
            skill_slots: vec![engram_core::proto::SkillSlot {
                kind: engram_core::proto::SkillSlotKind::Effector as i32,
                compatible_skill_names: vec!["place".into()],
                ..Default::default()
            }],
            ..Default::default()
        };
        b.procedure_sha256 = super::super::execution_wire::digest(&procedure).to_vec();
        b.procedure = Some(procedure);
        b.binding_sha256.clear();
        b.binding_sha256 = super::super::execution_wire::digest(b).to_vec();
    }
    demo::SimulationExecutionProfile {
        schema_version: PROFILE.into(),
        scene_sha256: vec![1; 32],
        physics_profile_sha256: vec![2; 32],
        run_epoch: 1,
        authority_epoch: 1,
        max_lease_duration_ns: 600_000_000_000,
        driver_actor_id: id(),
        verifier_actor_id: id(),
        gateway_boot_id: id(),
        authority_grant_id: id(),
        workers,
        skills,
        verification: Some(demo::SimulationVerificationProfile {
            verifier_profile_sha256: vec![3; 32],
            stopped_duration_ticks: 1000,
            max_observation_age_ticks: 50,
            position_tolerance_m: 0.02,
            heading_tolerance_rad: 0.04,
            stopped_speed_m_s: 0.02,
            stopped_yaw_rate_rad_s: 0.02,
            max_position_uncertainty_m: 0.01,
        }),
    }
}
#[test]
fn frozen_profile_requires_explicit_v7_and_carrier_never_closes_parent() {
    let p = profile();
    assert!(super::super::execution_wire::validate_profile(&p).is_ok());
    for version in 1..=6 {
        let mut old = p.clone();
        old.schema_version = format!("engram.swarm-demo/execution-profile.v{version}");
        assert!(
            super::super::execution_wire::validate_profile(&old).is_err(),
            "version {version}"
        );
    }
    let mut q = p.skills[0].clone();
    q.stage.as_mut().unwrap().completes_task = true;
    assert!(validate(&q).is_err());
}

#[test]
fn uncertain_handoff_keeps_both_workers_excluded_until_same_execution_verifies() {
    let b = binding();
    let mut pickup = b.clone();
    pickup.carrier = None;
    pickup.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Pickup(demo::Pickup {
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
        })),
    });
    pickup
        .manipulation
        .as_mut()
        .unwrap()
        .destination_name
        .clear();
    let mut c = super::super::custody::CustodyReplay::default();
    transition(&mut c, &pickup, demo::EffectVerdict::Verified);
    transition(&mut c, &b, demo::EffectVerdict::Unknown);
    let mut retrieve = pickup;
    retrieve.carrier = b.carrier.clone();
    assert!(c
        .check_binding(
            super::super::wire::id(&b.robot_id).unwrap(),
            retrieve.request.as_ref().unwrap(),
            &retrieve
        )
        .is_err());
    let navigation = demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
            destination_zone: "clearance".into(),
        })),
    };
    for worker in [&b.robot_id, &b.carrier.as_ref().unwrap().carrier_robot_id] {
        assert!(c
            .check(super::super::wire::id(worker).unwrap(), &navigation)
            .is_err());
    }
    assert_eq!(
        c.parts["solar-04.base"].status,
        super::super::custody::CustodyStatus::Unresolved
    );
}
