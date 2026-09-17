use crate::bootstrap::{G1BootstrapCandidate, G1BootstrapInput, ManifestInput, SignerInput};
use ed25519_dalek::SigningKey;
use engram_core::{demo, proto, robot_manifest::ValidatedRobotManifest};
use engram_mission::TaskDefinition;
use prost::Message;
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn signer() -> SignerInput {
    let mut seed = [0; 32];
    SystemRandom::new().fill(&mut seed).unwrap();
    SignerInput {
        actor_id: Uuid::now_v7(),
        signing_key: SigningKey::from_bytes(&seed),
    }
}

// Explicit synthetic material exercises the production constructor. It is never
// imported by the launcher and conveys no manifest integrity or policy approval.
#[allow(
    clippy::too_many_lines,
    reason = "explicit seven-robot synthetic declarations keep production constructors free of fixture defaults"
)]
pub fn input() -> G1BootstrapInput {
    let procedure = proto::ProcedureVersion {
        procedure_id: Uuid::now_v7().as_bytes().to_vec(),
        version: "1".into(),
        goal: "Navigate C1 to work-c1 and remain stopped".into(),
        skill_slots: vec![proto::SkillSlot {
            slot_name: "move".into(),
            kind: proto::SkillSlotKind::Effector as i32,
            compatible_skill_names: vec!["navigate".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut robots = Vec::new();
    let mut native_robots = Vec::new();
    for name in ["C1", "C2", "C3", "A1", "L1", "I1", "S1"] {
        let robot = Uuid::now_v7();
        let sensor = signer();
        let manifest = ValidatedRobotManifest::try_from_proto(proto::RobotManifest {
            robot_id: robot.as_bytes().to_vec(),
            manifest_version: "declared-simulation-1".into(),
            embodiment_family: "swarm-base".into(),
            sensor_capabilities: [
                ("odometry", "odometry"),
                ("proximity.front-left", "proximity"),
                ("proximity.front", "proximity"),
                ("proximity.front-right", "proximity"),
            ]
            .into_iter()
            .map(|(suffix, modality)| proto::SensorCapability {
                capability_id: format!("{name}.{suffix}"),
                modality: modality.into(),
                coordinate_frames: vec!["world".into()],
                maximum_privacy_class: proto::PrivacyClass::SiteInternal as i32,
                status: proto::CapabilityStatus::Available as i32,
                ..Default::default()
            })
            .collect(),
            skills: if name == "C1" {
                vec![proto::SkillCapability {
                    skill_name: "navigate".into(),
                    versions: vec!["1".into()],
                    procedure_ids: vec![procedure.procedure_id.clone()],
                    adapter_id: engram_decision::swarm::ADAPTER_ID.into(),
                    status: proto::CapabilityStatus::Available as i32,
                    ..Default::default()
                }]
            } else {
                vec![]
            },
            coordinate_frames: vec![proto::CoordinateFrameDefinition {
                frame_id: "world".into(),
                ..Default::default()
            }],
            payload_and_reach_limits: Some(prost_types::Struct::default()),
            supported_privacy_classes: vec![proto::PrivacyClass::SiteInternal as i32],
            network_capabilities: Some(proto::NetworkCapability {
                site_network_available: true,
                supported_transports: vec!["uds".into()],
                ..Default::default()
            }),
            safety_profile: Some(proto::SafetyProfile {
                profile_id: "synthetic-only".into(),
                version: "1".into(),
                hard_stop_conditions: vec!["estop".into()],
                content_hash: Sha256::digest(b"synthetic declared safety identity").to_vec(),
                ..Default::default()
            }),
            issued_at: Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: 0,
            }),
            content_hash: Sha256::digest(format!("synthetic declared manifest {name}")).to_vec(),
            ..Default::default()
        })
        .unwrap();
        let artifact = proto::ArtifactVersion {
            name: format!("supplied-{name}-manifest"),
            version: "1".into(),
            content_hash: manifest.identity().storage_digest().to_vec(),
        };
        robots.push(ManifestInput {
            worker: demo::SimulationWorkerBinding {
                actor_id: Uuid::now_v7().as_bytes().to_vec(),
                robot_id: robot.as_bytes().to_vec(),
                sensor_actor_id: sensor.actor_id.as_bytes().to_vec(),
            },
            manifest,
            artifact,
            sensor_key: sensor.signing_key,
        });
        native_robots.push(demo::GatewayRobotBinding {
            robot_id: robot.as_bytes().to_vec(),
            robot_name: name.into(),
            assignment_fence: 1,
        });
    }
    let now = chrono::Utc::now().timestamp();
    G1BootstrapInput {
        native: demo::GatewayInitialize {
            execution_profile_version: String::new(),
            scope: Some(demo::Scope {
                tenant_id: Uuid::now_v7().as_bytes().to_vec(),
                site_id: Uuid::now_v7().as_bytes().to_vec(),
                mission_id: Uuid::now_v7().as_bytes().to_vec(),
                run_id: Uuid::now_v7().as_bytes().to_vec(),
                purpose: "bootstrap-qualification".into(),
            }),
            run_epoch: 1,
            scene_sha256: Sha256::digest(b"synthetic imported scene").to_vec(),
            source_profile_sha256: Sha256::digest(b"synthetic imported physics profile").to_vec(),
            model_sha256: Sha256::digest(b"synthetic compiled model").to_vec(),
            static_scene_sha256: Sha256::digest(b"synthetic recipe identity").to_vec(),
            static_scene_mjcf: b"<mujoco><worldbody/></mujoco>".to_vec(),
            coordinator_generation: 1,
            policy_epoch: 1,
            robots: native_robots,
            max_lease_duration_ns: 10_000_000_000,
            ..Default::default()
        },
        boot_id: Uuid::now_v7(),
        operator_actor_id: Uuid::now_v7(),
        supervisor_actor_id: Uuid::now_v7(),
        source: signer(),
        driver: signer(),
        verifier: signer(),
        goal_preimage: b"Move C1 to work-c1 and park within the supplied tolerances".to_vec(),
        design_preimage: b"synthetic imported design manifest".to_vec(),
        task: TaskDefinition {
            task_name: "g1-navigate".into(),
            resources: vec!["corridor.c1".into(), "zone.work-c1".into()],
        },
        skill: demo::SimulationSkillBinding {
            manipulation: None,
            lift: None,
            task_name: "g1-navigate".into(),
            robot_id: robots[0].worker.robot_id.clone(),
            request: Some(demo::SkillRequest {
                operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
                    destination_zone: "work-c1".into(),
                })),
            }),
            procedure: Some(procedure),
            max_duration_ticks: 5000,
            max_speed_m_s: 0.5,
            target_pose: Some(demo::Pose {
                x_m: 1.0,
                y_m: -2.0,
                z_m: 0.16,
                qw: 1.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        verification: demo::SimulationVerificationProfile {
            verifier_profile_sha256: Sha256::digest(b"synthetic verifier configuration artifact")
                .to_vec(),
            position_tolerance_m: 0.06,
            heading_tolerance_rad: 0.06,
            stopped_speed_m_s: 0.025,
            stopped_yaw_rate_rad_s: 0.06,
            stopped_duration_ticks: 100,
            max_observation_age_ticks: 250,
            max_position_uncertainty_m: 0.02,
        },
        authority_grant_id: Uuid::now_v7(),
        not_before: prost_types::Timestamp {
            seconds: now - 60,
            nanos: 0,
        },
        not_after: prost_types::Timestamp {
            seconds: now + 3600,
            nanos: 0,
        },
        robots,
    }
}

#[test]
fn supplied_material_builds_an_owner_valid_candidate_without_policy_activation() {
    let input = input();
    let candidate = G1BootstrapCandidate::build(&input).unwrap();
    engram_hub::mission::validate_simulation_execution_profile(candidate.execution_profile())
        .unwrap();
    engram_hub::mission::validate_simulation_cedar_policy(candidate.policy_candidate()).unwrap();
    assert_eq!(candidate.definition().robot_ids.len(), 7);
    assert_eq!(candidate.manifests().count(), 7);
    assert_eq!(candidate.native_initialize().skills.len(), 1);
    assert_eq!(
        candidate.native_initialize().skills[0].binding.as_ref(),
        Some(&candidate.execution_profile().skills[0])
    );
    assert_eq!(
        candidate.policy_candidate().execution_profile_sha256,
        Sha256::digest(candidate.execution_profile().encode_to_vec()).to_vec()
    );
    assert!(candidate
        .policy_candidate()
        .cedar_policy_text
        .contains("EngramSwarm::Action::\"navigate\""));
    assert!(candidate
        .source_policy()
        .exact_bytes()
        .windows(b"draft-candidate-not-approved".len())
        .any(|v| v == b"draft-candidate-not-approved"));
}

#[test]
fn candidate_inputs_are_retained_and_cross_bind_native_manifest_and_source_identity() {
    let input = input();
    let first = G1BootstrapCandidate::build(&input).unwrap();
    let repeated = G1BootstrapCandidate::build(&input).unwrap();
    assert_eq!(first.candidate_sha256(), repeated.candidate_sha256());
    assert!(first.manifests().next().unwrap().0 == &input.robots[0].manifest);
    let mut wrong = input;
    wrong.native.robots[0].robot_name = "C2".into();
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
    wrong.native.robots[0].robot_name = "C1".into();
    wrong.robots[0].artifact.content_hash[0] ^= 1;
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
    wrong.robots[0].artifact.content_hash[0] ^= 1;
    wrong.robots[0].worker.sensor_actor_id = wrong.driver.actor_id.as_bytes().to_vec();
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
}

#[test]
fn candidate_refuses_unbound_sensors_procedures_and_invalid_lease_bounds() {
    let mut wrong = input();
    let mut manifest = wrong.robots[0].manifest.as_proto().clone();
    manifest.sensor_capabilities[0].capability_id = "arbitrary.odometry".into();
    wrong.robots[0].manifest = ValidatedRobotManifest::try_from_proto(manifest).unwrap();
    wrong.robots[0].artifact.content_hash = wrong.robots[0]
        .manifest
        .identity()
        .storage_digest()
        .to_vec();
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
    let mut wrong = input();
    wrong.skill.procedure.as_mut().unwrap().procedure_id = Uuid::now_v7().as_bytes().to_vec();
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
    let mut wrong = input();
    wrong.native.max_lease_duration_ns = 1;
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
    let mut wrong = input();
    wrong.not_after = wrong.not_before;
    assert!(G1BootstrapCandidate::build(&wrong).is_err());
}
