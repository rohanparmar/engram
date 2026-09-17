//! Single-arm manipulation admission remains an explicit v3 capability.
use engram_core::demo;
use prost::Message;
use uuid::Uuid;

fn lift_fixture() -> demo::SimulationExecutionProfile {
    use engram_core::proto;
    use sha2::{Digest, Sha256};
    let id = || Uuid::now_v7().as_bytes().to_vec();
    let robot = id();
    let procedure = proto::ProcedureVersion {
        procedure_id: id(),
        version: "1".into(),
        goal: "Reach a named linear lift detent".into(),
        skill_slots: vec![proto::SkillSlot {
            slot_name: "lift".into(),
            kind: proto::SkillSlotKind::Effector as i32,
            compatible_skill_names: vec!["lift".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let binding = demo::SimulationSkillBinding {
        task_name: "lift-part".into(),
        robot_id: robot.clone(),
        request: Some(demo::SkillRequest {
            operation: Some(demo::skill_request::Operation::Lift(demo::Lift {
                target_name: "travel".into(),
            })),
        }),
        procedure_sha256: Sha256::digest(procedure.encode_to_vec()).to_vec(),
        procedure: Some(procedure),
        manifest_version: "1".into(),
        manifest_activation_generation: 1,
        manifest_sha256: vec![1; 32],
        max_duration_ticks: 1000,
        max_speed_m_s: 0.1,
        lift: Some(demo::SimulationLiftQualification {
            joint_name: "C1.lift.z".into(),
            target_position_m: 0.25,
            position_tolerance_m: 0.003,
            stopped_velocity_m_s: 0.02,
            max_effort_n: 600.,
            sensor_name: "C1.lift.joints".into(),
            sensor_profile_sha256: vec![2; 32],
        }),
        ..Default::default()
    };
    let mut profile = demo::SimulationExecutionProfile {
        schema_version: "engram.swarm-demo/execution-profile.v2".into(),
        scene_sha256: vec![1; 32],
        physics_profile_sha256: vec![2; 32],
        driver_actor_id: id(),
        verifier_actor_id: id(),
        gateway_boot_id: id(),
        authority_grant_id: id(),
        run_epoch: 1,
        authority_epoch: 1,
        max_lease_duration_ns: 8_000_000_000,
        workers: vec![demo::SimulationWorkerBinding {
            actor_id: id(),
            sensor_actor_id: id(),
            robot_id: robot,
        }],
        skills: vec![binding],
        verification: Some(demo::SimulationVerificationProfile {
            verifier_profile_sha256: vec![3; 32],
            position_tolerance_m: 0.01,
            heading_tolerance_rad: 0.01,
            stopped_speed_m_s: 0.01,
            stopped_yaw_rate_rad_s: 0.01,
            stopped_duration_ticks: 100,
            max_observation_age_ticks: 250,
            max_position_uncertainty_m: 0.01,
        }),
    };
    seal(&mut profile);
    profile
}
fn seal(profile: &mut demo::SimulationExecutionProfile) {
    use sha2::{Digest, Sha256};
    for binding in &mut profile.skills {
        binding.procedure_sha256 =
            Sha256::digest(binding.procedure.as_ref().unwrap().encode_to_vec()).to_vec();
        binding.binding_sha256.clear();
        binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    }
}

fn qualified_profile() -> demo::SimulationExecutionProfile {
    use prost::Message;
    use sha2::{Digest, Sha256};
    let mut p = lift_fixture();
    p.schema_version = "engram.swarm-demo/execution-profile.v3".into();
    p.max_lease_duration_ns = 60_000_000_000;
    let b = &mut p.skills[0];
    b.max_duration_ticks = 30000;
    b.lift = None;
    b.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Pickup(demo::Pickup {
            part_name: "solar-01.mast".into(),
            grasp_name: "solar-01.mast.grasp.0".into(),
        })),
    });
    b.manipulation = Some(demo::SimulationManipulationQualification {
        additional_mate_names: vec![],
        support_target_name: String::new(),
        support_target_pose: None,
        max_wall_duration_ns: 0,
        robot_name: "A1".into(),
        part_name: "solar-01.mast".into(),
        grasp_name: "solar-01.mast.grasp.0".into(),
        grasp_index: 0,
        destination_name: String::new(),
        sensor_name: "A1.arm.manipulation".into(),
        sensor_profile_sha256: vec![4; 32],
        part_mass_kg: 6.0,
        position_tolerance_m: 0.02,
        orientation_tolerance_rad: std::f64::consts::PI / 60.0,
        stopped_velocity_m_s: 0.02,
        max_tool_force_n: 200.0,
        min_support_force_n: 0.05,
        stable_duration_ticks: 1000,
        stopped_angular_velocity_rad_s: 0.02,
    });
    let procedure = b.procedure.as_mut().unwrap();
    procedure.skill_slots[0].slot_name = "pickup".into();
    procedure.skill_slots[0].compatible_skill_names = vec!["pickup".into()];
    b.procedure_sha256 = Sha256::digest(procedure.encode_to_vec()).to_vec();
    b.binding_sha256.clear();
    b.binding_sha256 = Sha256::digest(b.encode_to_vec()).to_vec();
    p
}
#[test]
fn named_manipulation_requires_explicit_v3_and_bounded_qualification() {
    let p = qualified_profile();
    assert!(engram_hub::mission::validate_simulation_execution_profile(&p).is_ok());
    for legacy_version in [
        "engram.swarm-demo/execution-profile.v1",
        "engram.swarm-demo/execution-profile.v2",
    ] {
        for duration_ticks in [5000, 30000] {
            let mut legacy = p.clone();
            legacy.schema_version = legacy_version.into();
            legacy.skills[0].max_duration_ticks = duration_ticks;
            legacy.max_lease_duration_ns = duration_ticks * 2_000_000;
            seal(&mut legacy);
            assert!(engram_hub::mission::validate_simulation_execution_profile(&legacy).is_err());
        }
    }
    let mut overlong = p;
    overlong.max_lease_duration_ns = 60_000_000_001;
    assert!(engram_hub::mission::validate_simulation_execution_profile(&overlong).is_err());
}

#[test]
fn mixed_profile_composes_explicit_qualifications_without_extending_legacy_leases() {
    let mut p = qualified_profile();
    p.schema_version = "engram.swarm-demo/execution-profile.v4".into();
    p.skills[0].task_name = "pickup-part".into();
    let lift = lift_fixture();
    p.workers.extend(lift.workers);
    p.skills.extend(lift.skills);
    seal(&mut p);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&p).is_ok());
    let mut overlong_lift = p.clone();
    overlong_lift.skills[1].max_duration_ticks = 5001;
    seal(&mut overlong_lift);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&overlong_lift).is_err());
    p.schema_version = "engram.swarm-demo/execution-profile.v3".into();
    assert!(engram_hub::mission::validate_simulation_execution_profile(&p).is_err());
}

fn staged_profile() -> demo::SimulationExecutionProfile {
    let mut profile = qualified_profile();
    profile.schema_version = "engram.swarm-demo/execution-profile.v5".into();
    profile.skills[0].stage = Some(demo::SimulationTaskStage {
        stage_name: "pickup".into(),
        required_predecessors: vec![],
        expected_predicate: "simulation.part-held-stopped".into(),
        completes_task: false,
    });
    let mut place = profile.skills[0].clone();
    place.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Place(demo::Place {
            part_name: "solar-01.mast".into(),
            grasp_name: "solar-01.mast.grasp.0".into(),
            destination_name: "solar-01.base-to-mast".into(),
        })),
    });
    place.manipulation.as_mut().unwrap().destination_name = "solar-01.base-to-mast".into();
    let procedure = place.procedure.as_mut().unwrap();
    procedure.procedure_id = Uuid::now_v7().as_bytes().to_vec();
    procedure.skill_slots[0].slot_name = "place".into();
    procedure.skill_slots[0].compatible_skill_names = vec!["place".into()];
    place.stage = Some(demo::SimulationTaskStage {
        stage_name: "place".into(),
        required_predecessors: vec!["pickup".into()],
        expected_predicate: "simulation.part-supported-released".into(),
        completes_task: true,
    });
    profile.skills.push(place);
    seal(&mut profile);
    profile
}

#[test]
fn construction_stages_require_explicit_v5_and_exact_bound_effects() {
    let profile = staged_profile();
    assert!(engram_hub::mission::validate_simulation_execution_profile(&profile).is_ok());
    for version in 1..=4 {
        let mut legacy = profile.clone();
        legacy.schema_version = format!("engram.swarm-demo/execution-profile.v{version}");
        assert!(engram_hub::mission::validate_simulation_execution_profile(&legacy).is_err());
    }
    let mut forged = profile.clone();
    forged.skills[0].stage.as_mut().unwrap().expected_predicate =
        "simulation.part-supported-released".into();
    seal(&mut forged);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&forged).is_err());
    let mut premature = profile;
    premature.skills[0].stage.as_mut().unwrap().completes_task = true;
    seal(&mut premature);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&premature).is_err());
}

#[test]
fn multiple_mates_require_explicit_staged_placement_and_unique_exact_names() {
    let mut profile = staged_profile();
    profile.skills[1]
        .manipulation
        .as_mut()
        .unwrap()
        .additional_mate_names = vec!["solar-01.other-mate".into()];
    seal(&mut profile);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&profile).is_ok());
    let mut legacy = profile.clone();
    legacy.schema_version = "engram.swarm-demo/execution-profile.v4".into();
    for b in &mut legacy.skills {
        b.stage = None;
    }
    legacy.skills[1].task_name = "place-other".into();
    seal(&mut legacy);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&legacy).is_err());
    for names in [
        vec!["solar-01.other-mate", "solar-01.other-mate"],
        vec!["solar-01.base-to-mast"],
    ] {
        let mut invalid = profile.clone();
        invalid.skills[1]
            .manipulation
            .as_mut()
            .unwrap()
            .additional_mate_names = names.into_iter().map(str::to_string).collect();
        seal(&mut invalid);
        assert!(engram_hub::mission::validate_simulation_execution_profile(&invalid).is_err());
    }
}

fn cooperative_profile() -> demo::SimulationExecutionProfile {
    let mut profile = staged_profile();
    let partner = Uuid::now_v7().as_bytes().to_vec();
    profile.workers.push(demo::SimulationWorkerBinding {
        robot_id: partner.clone(),
        actor_id: Uuid::now_v7().as_bytes().to_vec(),
        sensor_actor_id: Uuid::now_v7().as_bytes().to_vec(),
    });
    for (index, binding) in profile.skills.iter_mut().enumerate() {
        let mut primary = binding.manipulation.take().unwrap();
        primary.part_name = "panel-01.panel".into();
        primary.grasp_name = "panel-01.panel.grasp.0".into();
        primary.part_mass_kg = 16.;
        primary.destination_name = if index == 0 {
            String::new()
        } else {
            "panel-01.base-to-panel".into()
        };
        let mut peer = primary.clone();
        peer.robot_name = "L1".into();
        peer.sensor_name = "L1.arm.manipulation".into();
        peer.grasp_index = 1;
        peer.grasp_name = "panel-01.panel.grasp.1".into();
        binding.cooperative = Some(demo::SimulationCooperativeQualification {
            partner_robot_id: partner.clone(),
            primary: Some(primary.clone()),
            partner: Some(peer.clone()),
            partner_manifest_version: "1".into(),
            partner_manifest_activation_generation: 1,
            partner_manifest_sha256: vec![9; 32],
        });
        let operation = if index == 0 {
            demo::skill_request::Operation::CooperativePickup(demo::CooperativePickup {
                part_name: primary.part_name,
                grasp_name: primary.grasp_name,
                partner_robot_id: partner.clone(),
                partner_grasp_name: peer.grasp_name,
            })
        } else {
            demo::skill_request::Operation::CooperativePlace(demo::CooperativePlace {
                part_name: primary.part_name,
                grasp_name: primary.grasp_name,
                partner_robot_id: partner.clone(),
                partner_grasp_name: peer.grasp_name,
                destination_name: primary.destination_name,
            })
        };
        binding.request = Some(demo::SkillRequest {
            operation: Some(operation),
        });
        let name = if index == 0 {
            "cooperative_pickup"
        } else {
            "cooperative_place"
        };
        binding.procedure.as_mut().unwrap().skill_slots[0].slot_name = name.into();
        binding.procedure.as_mut().unwrap().skill_slots[0].compatible_skill_names =
            vec![name.into()];
        binding.stage.as_mut().unwrap().expected_predicate = if index == 0 {
            "simulation.part-cooperatively-held-stopped"
        } else {
            "simulation.part-cooperatively-supported-released"
        }
        .into();
    }
    seal(&mut profile);
    profile
}

#[test]
fn cooperative_qualification_requires_two_distinct_original_grasps_and_full_mass() {
    let profile = cooperative_profile();
    assert!(engram_hub::mission::validate_simulation_execution_profile(&profile).is_ok());
    for mutation in 0..4 {
        let mut invalid = profile.clone();
        let q = invalid.skills[0].cooperative.as_mut().unwrap();
        match mutation {
            0 => q.partner_robot_id.clone_from(&profile.skills[0].robot_id),
            1 => q.partner.as_mut().unwrap().grasp_index = 0,
            2 => q.partner.as_mut().unwrap().part_mass_kg = 8.,
            _ => q.partner.as_mut().unwrap().robot_name = "S1".into(),
        }
        seal(&mut invalid);
        assert!(engram_hub::mission::validate_simulation_execution_profile(&invalid).is_err());
    }
}

#[test]
fn full_composition_bounds_ancillary_navigation_and_explicit_floor_support() {
    let mut nav = lift_fixture();
    nav.schema_version = "engram.swarm-demo/execution-profile.v6".into();
    nav.max_lease_duration_ns = 600_000_000_000;
    nav.skills[0].lift = None;
    nav.skills[0].target_pose = Some(demo::Pose {
        qw: 1.0,
        ..Default::default()
    });
    nav.skills[0].request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
            destination_zone: "approach".into(),
        })),
    });
    nav.skills[0].procedure.as_mut().unwrap().skill_slots[0].compatible_skill_names =
        vec!["navigate".into()];
    nav.skills[0].max_duration_ticks = 5000;
    seal(&mut nav);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&nav).is_ok());
    let mut insufficient_wall = nav.clone();
    insufficient_wall.max_lease_duration_ns = 10_000_000_000;
    assert!(
        engram_hub::mission::validate_simulation_execution_profile(&insufficient_wall).is_err()
    );
    nav.skills[0].max_duration_ticks = 5001;
    seal(&mut nav);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&nav).is_err());
    let mut floor = staged_profile();
    floor.schema_version = "engram.swarm-demo/execution-profile.v6".into();
    floor.max_lease_duration_ns = 600_000_000_000;
    for b in &mut floor.skills {
        let q = b.manipulation.as_mut().unwrap();
        q.max_wall_duration_ns = 180_000_000_000;
        q.part_name = "solar-01.base".into();
        q.grasp_name = "solar-01.base.grasp.0".into();
        match b.request.as_mut().unwrap().operation.as_mut().unwrap() {
            demo::skill_request::Operation::Pickup(p) => {
                p.part_name.clone_from(&q.part_name);
                p.grasp_name.clone_from(&q.grasp_name);
            }
            demo::skill_request::Operation::Place(p) => {
                p.part_name.clone_from(&q.part_name);
                p.grasp_name.clone_from(&q.grasp_name);
                p.destination_name = "solar-01.base.floor-goal".into();
                q.destination_name.clone_from(&p.destination_name);
                q.support_target_name.clone_from(&p.destination_name);
                q.support_target_pose = Some(demo::Pose {
                    qw: 1.0,
                    ..Default::default()
                });
            }
            _ => unreachable!(),
        }
    }
    seal(&mut floor);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&floor).is_ok());
    let mut old = floor.clone();
    old.schema_version = "engram.swarm-demo/execution-profile.v5".into();
    assert!(engram_hub::mission::validate_simulation_execution_profile(&old).is_err());
    floor.skills[1]
        .manipulation
        .as_mut()
        .unwrap()
        .support_target_name = "arbitrary-floor".into();
    seal(&mut floor);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&floor).is_err());
}

#[test]
fn public_inspection_requires_v6_exact_sensor_and_finite_stage_window() {
    let mut p = qualified_profile();
    p.schema_version = "engram.swarm-demo/execution-profile.v6".into();
    let b = &mut p.skills[0];
    b.manipulation = None;
    b.max_duration_ticks = 30000;
    b.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Inspect(demo::Inspect {
            assembly_name: "solar-01".into(),
        })),
    });
    b.stage = Some(demo::SimulationTaskStage {
        stage_name: "inspect".into(),
        expected_predicate: "simulation.assembly-inspected".into(),
        completes_task: true,
        ..Default::default()
    });
    b.procedure.as_mut().unwrap().skill_slots[0].compatible_skill_names = vec!["inspect".into()];
    b.inspection = Some(demo::SimulationInspectionQualification {
        assembly_name: "solar-01".into(),
        robot_name: "I1".into(),
        sensor_name: "I1.construction.inspection".into(),
        sensor_profile_sha256: vec![2; 32],
        goal_sha256: vec![3; 32],
        design_sha256: vec![4; 32],
        parts: vec![demo::InspectionPartTarget {
            part_name: "solar-01.base".into(),
            target_pose: Some(demo::Pose {
                qw: 1.0,
                ..Default::default()
            }),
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
    });
    seal(&mut p);
    assert!(engram_hub::mission::validate_simulation_execution_profile(&p).is_ok());
    for change in [0, 1, 2, 3, 4] {
        let mut bad = p.clone();
        match change {
            0 => bad.schema_version = "engram.swarm-demo/execution-profile.v5".into(),
            1 => bad.skills[0].stage = None,
            2 => bad.skills[0].max_duration_ticks = 30001,
            3 => {
                bad.skills[0].inspection.as_mut().unwrap().sensor_name =
                    "I1.construction-inspection".into();
            }
            _ => {
                bad.skills[0]
                    .inspection
                    .as_mut()
                    .unwrap()
                    .stable_duration_ticks = 999;
            }
        }
        seal(&mut bad);
        assert!(engram_hub::mission::validate_simulation_execution_profile(&bad).is_err());
    }
}
