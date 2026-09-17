use super::fixture;
use engram_core::demo;
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[allow(
    clippy::too_many_lines,
    reason = "one real immutable manifest and exact manipulation qualification fixture"
)]
pub async fn profile(f: &fixture::Fixture, url: &str) -> demo::SimulationExecutionProfile {
    use engram_core::proto::{
        self, CapabilityStatus, CoordinateFrameDefinition, NetworkCapability, PrivacyClass,
        RobotManifest, SafetyProfile, SkillCapability,
    };
    use engram_core::robot_manifest::ValidatedRobotManifest;
    use engram_hub::append::TrustedEventScope;
    use engram_hub::robots::RobotRegistry;
    let s = &f.definition.scope;
    let robot = f.definition.robot_ids[0];
    let procedure_ids = [Uuid::now_v7(), Uuid::now_v7()];
    let manifest = ValidatedRobotManifest::try_from_proto(RobotManifest {
        robot_id: robot.as_bytes().to_vec(),
        manifest_version: "simulation-1".into(),
        embodiment_family: "swarm-courier".into(),
        sensor_capabilities: [
            ("A1.odometry", "odometry"),
            ("A1.proximity.front-left", "proximity"),
            ("A1.proximity.front", "proximity"),
            ("A1.proximity.front-right", "proximity"),
        ]
        .into_iter()
        .chain(std::iter::once(("A1.arm.manipulation", "manipulation")))
        .map(|(name, modality)| proto::SensorCapability {
            capability_id: name.into(),
            modality: modality.into(),
            coordinate_frames: vec!["world".into()],
            maximum_privacy_class: PrivacyClass::SiteInternal as i32,
            status: CapabilityStatus::Available as i32,
            limits: None,
        })
        .collect(),
        skills: ["pickup", "place"]
            .iter()
            .enumerate()
            .map(|(i, name)| SkillCapability {
                skill_name: (*name).into(),
                versions: vec!["1".into()],
                procedure_ids: vec![procedure_ids[i].as_bytes().to_vec()],
                adapter_id: engram_decision::swarm::ADAPTER_ID.into(),
                status: CapabilityStatus::Available as i32,
                ..Default::default()
            })
            .collect(),
        coordinate_frames: vec![
            CoordinateFrameDefinition {
                frame_id: "base".into(),
                ..Default::default()
            },
            CoordinateFrameDefinition {
                frame_id: "world".into(),
                ..Default::default()
            },
        ],
        payload_and_reach_limits: Some(prost_types::Struct::default()),
        supported_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
        network_capabilities: Some(NetworkCapability {
            site_network_available: true,
            estimated_upstream_bytes_per_second: 1,
            estimated_downstream_bytes_per_second: 1,
            supported_transports: vec!["uds".into()],
            ..Default::default()
        }),
        safety_profile: Some(SafetyProfile {
            profile_id: "simulation-only".into(),
            version: "1".into(),
            hard_stop_conditions: vec!["estop".into()],
            content_hash: vec![2; 32],
            ..Default::default()
        }),
        issued_at: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 0,
        }),
        content_hash: vec![1; 32],
        ..Default::default()
    })
    .unwrap();
    let scope =
        TrustedEventScope::new(s.tenant_id, s.site_id, f.source, robot, &s.purpose).unwrap();
    let registration = RobotRegistry::open_local_candidate(url, scope)
        .unwrap()
        .register_manifest(&manifest)
        .await
        .unwrap();

    let skills = ["pickup", "place"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let request = if i == 0 {
                demo::SkillRequest {
                    operation: Some(demo::skill_request::Operation::Pickup(demo::Pickup {
                        part_name: "solar-01.mast".into(),
                        grasp_name: "solar-01.mast.grasp.0".into(),
                    })),
                }
            } else {
                demo::SkillRequest {
                    operation: Some(demo::skill_request::Operation::Place(demo::Place {
                        part_name: "solar-01.mast".into(),
                        grasp_name: "solar-01.mast.grasp.0".into(),
                        destination_name: "solar-01.base-to-mast".into(),
                    })),
                }
            };
            let procedure = proto::ProcedureVersion {
                procedure_id: procedure_ids[i].as_bytes().to_vec(),
                version: "1".into(),
                goal: "Execute the named single-arm operation with observed custody".into(),
                skill_slots: vec![proto::SkillSlot {
                    slot_name: (*name).into(),
                    kind: proto::SkillSlotKind::Effector as i32,
                    compatible_skill_names: vec![(*name).into()],
                    ..Default::default()
                }],
                ..Default::default()
            };
            let mut b = demo::SimulationSkillBinding {
                task_name: (*name).into(),
                robot_id: robot.as_bytes().to_vec(),
                request: Some(request),
                procedure_sha256: Sha256::digest(procedure.encode_to_vec()).to_vec(),
                procedure: Some(procedure),
                manifest_version: registration.active.manifest_version.clone(),
                manifest_activation_generation: registration.active.activation_generation,
                manifest_sha256: registration.active.manifest_storage_sha256.to_vec(),
                max_duration_ticks: 30000,
                max_speed_m_s: 0.1,
                manipulation: Some(demo::SimulationManipulationQualification {
                    additional_mate_names: vec![],
                    support_target_name: String::new(),
                    support_target_pose: None,
                    max_wall_duration_ns: 0,
                    robot_name: "A1".into(),
                    part_name: "solar-01.mast".into(),
                    grasp_name: "solar-01.mast.grasp.0".into(),
                    grasp_index: 0,
                    destination_name: if i == 0 {
                        String::new()
                    } else {
                        "solar-01.base-to-mast".into()
                    },
                    sensor_name: "A1.arm.manipulation".into(),
                    sensor_profile_sha256: Sha256::digest(include_bytes!(
                        "../../../demo/swarm/robots/mechanisms-v3.json"
                    ))
                    .to_vec(),
                    part_mass_kg: 3.076_963_2,
                    position_tolerance_m: 0.02,
                    orientation_tolerance_rad: std::f64::consts::PI / 60.,
                    stopped_velocity_m_s: 0.02,
                    stopped_angular_velocity_rad_s: 0.02,
                    max_tool_force_n: 200.,
                    min_support_force_n: 0.05,
                    stable_duration_ticks: 1000,
                }),
                ..Default::default()
            };
            b.binding_sha256 = Sha256::digest(b.encode_to_vec()).to_vec();
            b
        })
        .collect();
    demo::SimulationExecutionProfile {
        schema_version: "engram.swarm-demo/execution-profile.v3".into(),
        scene_sha256: f.definition.scene_sha256.to_vec(),
        physics_profile_sha256: f.definition.profile_sha256.to_vec(),
        driver_actor_id: f.driver.as_bytes().to_vec(),
        verifier_actor_id: f.verifier.as_bytes().to_vec(),
        gateway_boot_id: f.boot.as_bytes().to_vec(),
        run_epoch: 1,
        authority_grant_id: Uuid::now_v7().as_bytes().to_vec(),
        authority_epoch: 1,
        max_lease_duration_ns: 60_000_000_000,
        workers: vec![demo::SimulationWorkerBinding {
            actor_id: f.worker.as_bytes().to_vec(),
            robot_id: robot.as_bytes().to_vec(),
            sensor_actor_id: f.sensor.as_bytes().to_vec(),
        }],
        skills,
        verification: Some(demo::SimulationVerificationProfile {
            verifier_profile_sha256: vec![6; 32],
            position_tolerance_m: 0.02,
            heading_tolerance_rad: 0.02,
            stopped_speed_m_s: 0.02,
            stopped_yaw_rate_rad_s: 0.02,
            stopped_duration_ticks: 1000,
            max_observation_age_ticks: 250,
            max_position_uncertainty_m: 0.02,
        }),
    }
}
