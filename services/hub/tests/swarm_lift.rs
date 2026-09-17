//! Opt-in named native lift qualification at public canonical owner seams.
use engram_core::{demo, event::DEFAULT_PAYLOAD_RESOURCE_LIMITS};
use engram_hub::mission::lift_execution_schema_registrations;
use prost::Message;
use uuid::Uuid;

#[test]
fn public_joint_observation_schema_admits_bounded_finite_named_readings() {
    let id = || Uuid::now_v7().as_bytes().to_vec();
    let scope = demo::Scope {
        tenant_id: id(),
        site_id: id(),
        mission_id: id(),
        run_id: id(),
        purpose: "lift-test".into(),
    };
    let mut sample = demo::RobotObservation {
        schema_version: "engram.swarm-demo/observation.v2".into(),
        sample_time: Some(demo::SimulationTime {
            run_id: scope.run_id.clone(),
            epoch: 1,
            tick: 1,
            dt_numerator: 1,
            dt_denominator: 500,
        }),
        scope: Some(scope),
        observation_id: id(),
        execution_id: id(),
        robot_id: id(),
        sensor_name: "C1.lift.joints".into(),
        source_profile_sha256: vec![1; 32],
        available: true,
        valid_for_ticks: 50,
        evidence_sha256: vec![2; 32],
        evidence_class: "SIMULATED".into(),
        reading: Some(demo::robot_observation::Reading::Joints(
            demo::JointReadings {
                joint_names: vec!["C1.lift.z".into()],
                positions: vec![0.25],
                velocities: vec![0.0],
                efforts: vec![80.0],
            },
        )),
    };
    let registry = lift_execution_schema_registrations();
    let registration = registry
        .iter()
        .find(|r| r.event_type == "engram.swarm.robot.observed")
        .unwrap();
    let validate = |s: &demo::RobotObservation| {
        (registration.validator)(&s.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS)
    };
    assert!(validate(&sample).is_ok());
    let legacy = engram_hub::mission::execution_schema_registrations();
    let legacy = legacy
        .iter()
        .find(|r| r.event_type == "engram.swarm.robot.observed")
        .unwrap();
    assert_ne!(registration.descriptor_sha256, legacy.descriptor_sha256);
    assert!((legacy.validator)(&sample.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    let mut disguised = sample.clone();
    disguised.schema_version = "engram.swarm-demo/observation.v1".into();
    assert!(
        (legacy.validator)(&disguised.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err()
    );
    let good = sample.clone();
    let mut unavailable = good.clone();
    unavailable.available = false;
    unavailable.reading = None;
    assert!(validate(&unavailable).is_ok());
    for invalid in [f64::NAN, f64::INFINITY] {
        sample = good.clone();
        if let Some(demo::robot_observation::Reading::Joints(j)) = &mut sample.reading {
            j.efforts[0] = invalid;
        }
        assert!(validate(&sample).is_err());
    }
    sample = good;
    if let Some(demo::robot_observation::Reading::Joints(j)) = &mut sample.reading {
        j.velocities.clear();
    }
    assert!(validate(&sample).is_err());
}

fn qualified_profile() -> demo::SimulationExecutionProfile {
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

#[test]
fn qualified_profile_requires_opt_in_and_closed_native_detent_bounds() {
    use engram_hub::mission::validate_simulation_execution_profile as validate;
    let good = qualified_profile();
    assert!(validate(&good).is_ok());
    for case in 0..9 {
        let mut bad = good.clone();
        let binding = &mut bad.skills[0];
        let lift = binding.lift.as_mut().unwrap();
        match case {
            0 => lift.target_position_m = 0.5,
            1 => lift.joint_name = "C2.lift.z".into(),
            2 => lift.sensor_profile_sha256.truncate(31),
            3 => lift.max_effort_n = 601.,
            4 => lift.stopped_velocity_m_s = f64::NAN,
            5 => lift.position_tolerance_m = 0.006,
            6 => binding.max_speed_m_s = 0.151,
            7 => {
                binding.target_pose = Some(demo::Pose {
                    qw: 1.,
                    ..Default::default()
                });
            }
            _ => bad.schema_version = "engram.swarm-demo/execution-profile.v1".into(),
        }
        seal(&mut bad);
        assert!(validate(&bad).is_err(), "case{case}");
    }
    let mut nav = good;
    nav.schema_version = "engram.swarm-demo/execution-profile.v1".into();
    let b = &mut nav.skills[0];
    b.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Park(demo::Park {
            parking_zone: "park".into(),
        })),
    });
    b.target_pose = Some(demo::Pose {
        qw: 1.,
        ..Default::default()
    });
    b.procedure.as_mut().unwrap().skill_slots[0].compatible_skill_names = vec!["park".into()];
    seal(&mut nav);
    assert!(
        validate(&nav).is_err(),
        "v1 must reject newly known lift field on park"
    );
    nav.skills[0].lift = None;
    seal(&mut nav);
    assert!(validate(&nav).is_ok());
}

#[test]
fn lift_cedar_requires_separate_mapping_and_schema_without_widening_v1() {
    use engram_hub::mission::{
        validate_simulation_cedar_policy as validate, SIMULATION_CEDAR_LIFT_SCHEMA,
        SIMULATION_CEDAR_SCHEMA,
    };
    let canonical = |s: &str| {
        serde_json::to_vec(&serde_json::from_str::<serde_json::Value>(s).unwrap()).unwrap()
    };
    let mut policy=demo::SimulationCedarPolicy{schema_version:"engram.swarm-demo/cedar-policy.v1".into(),policy_epoch:1,execution_profile_sha256:vec![1;32],cedar_schema_json:canonical(SIMULATION_CEDAR_LIFT_SCHEMA),cedar_policy_text:"permit(principal, action == EngramSwarm::Action::\"lift\", resource) when {context.target_name == \"travel\"};".into(),engine_version:"cedar-policy/4.12.0".into(),context_mapping_version:"engram-simulation-cedar-context-v2".into(),policy_name:"test-lift".into(),policy_version:"2".into()};
    assert!(validate(&policy).is_ok());
    policy.context_mapping_version = "engram-simulation-cedar-context-v1".into();
    assert!(validate(&policy).is_err());
    policy.cedar_schema_json = canonical(SIMULATION_CEDAR_SCHEMA);
    assert!(
        validate(&policy).is_err(),
        "legacy schema has no lift action"
    );
}
