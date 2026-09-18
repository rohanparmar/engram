//! Complete synthetic manifest material for canonical admission tests, not physics.
use crate::bootstrap::{BootstrapSourceInput, InstalledMissionInput};
use engram_core::{demo, proto, robot_manifest::ValidatedRobotManifest};
use engram_mission::TaskDefinition;
use uuid::Uuid;

pub(super) fn input() -> InstalledMissionInput {
    let base = crate::candidate::input();
    let mut source = BootstrapSourceInput::from(&base);
    source.native.execution_profile_version = "engram.swarm-demo/execution-profile.v7".into();
    source.native.max_lease_duration_ns = 600_000_000_000;
    let primary = source.robots[3].worker.robot_id.clone();
    let peer = source.robots[1].worker.robot_id.clone();
    let mut skills = Vec::new();
    for (index, (stage, kind)) in [
        ("initial-pickup", "pickup"),
        ("handoff", "place"),
        ("carry", "loaded_transport"),
        ("retrieve", "pickup"),
        ("install", "place"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut b = base.skill.clone();
        b.robot_id.clone_from(&primary);
        b.task_name = "solar-04.base".into();
        b.manifest_version.clear();
        b.manifest_activation_generation = 0;
        b.manifest_sha256.clear();
        b.target_pose = (kind == "loaded_transport").then(|| demo::Pose {
            qw: 1.0,
            ..Default::default()
        });
        b.max_duration_ticks = 30_000;
        b.max_speed_m_s = 0.03;
        let destination = if index == 4 {
            "solar-04.base.floor-goal"
        } else {
            "C2-base-support"
        };
        b.request = Some(demo::SkillRequest {
            operation: Some(request(kind, destination)),
        });
        b.procedure = Some(proto::ProcedureVersion {
            procedure_id: Uuid::now_v7().as_bytes().to_vec(),
            version: "1".into(),
            goal: format!("Declared synthetic {stage} qualification"),
            skill_slots: vec![proto::SkillSlot {
                slot_name: kind.into(),
                kind: proto::SkillSlotKind::Effector as i32,
                compatible_skill_names: vec![kind.into()],
                ..Default::default()
            }],
            ..Default::default()
        });
        b.manipulation = Some(manipulation(kind, destination));
        if (1..=3).contains(&index) {
            b.carrier = Some(carrier(&peer, destination));
        } else if index == 4 {
            let q = b.manipulation.as_mut().unwrap();
            q.support_target_name = destination.into();
            q.support_target_pose = Some(demo::Pose {
                qw: 1.0,
                ..Default::default()
            });
        }
        b.stage = Some(demo::SimulationTaskStage {
            stage_name: stage.into(),
            required_predecessors: skills.last().map_or_else(
                Vec::new,
                |p: &demo::SimulationSkillBinding| {
                    vec![p.stage.as_ref().unwrap().stage_name.clone()]
                },
            ),
            expected_predicate: match kind {
                "place" => "simulation.part-supported-released",
                "pickup" => "simulation.part-held-stopped",
                _ => "simulation.part-carried-stopped",
            }
            .into(),
            completes_task: index == 4,
        });
        skills.push(b);
    }
    manifests(&mut source, &skills);
    InstalledMissionInput {
        source,
        tasks: vec![TaskDefinition {
            task_name: "solar-04.base".into(),
            resources: vec![
                "asset.solar-04.base".into(),
                "mechanism.A1.arm".into(),
                "mechanism.C2.lift".into(),
                "support.C2-base-support".into(),
                "support.solar-04.base.floor-goal".into(),
                "zone.work-c1".into(),
            ],
        }],
        skills,
        verification: base.verification,
    }
}

fn manipulation(kind: &str, destination: &str) -> demo::SimulationManipulationQualification {
    demo::SimulationManipulationQualification {
        robot_name: "A1".into(),
        part_name: "solar-04.base".into(),
        grasp_name: "solar-04.base.grasp.0".into(),
        destination_name: if kind == "place" {
            destination.into()
        } else {
            String::new()
        },
        sensor_name: "A1.arm.manipulation".into(),
        sensor_profile_sha256: vec![9; 32],
        part_mass_kg: 6.0,
        position_tolerance_m: 0.02,
        orientation_tolerance_rad: 0.04,
        stopped_velocity_m_s: 0.02,
        stopped_angular_velocity_rad_s: 0.02,
        max_tool_force_n: 200.0,
        min_support_force_n: 29.43,
        stable_duration_ticks: 1000,
        max_wall_duration_ns: 180_000_000_000,
        ..Default::default()
    }
}

fn carrier(peer: &[u8], destination: &str) -> demo::SimulationCarrierQualification {
    demo::SimulationCarrierQualification {
        carrier_robot_id: peer.to_vec(),
        carrier_name: "C2".into(),
        support_target_name: destination.into(),
        support_pose_relative: Some(demo::Pose {
            x_m: 0.85,
            z_m: -0.12,
            qz: -std::f64::consts::FRAC_1_SQRT_2,
            qw: std::f64::consts::FRAC_1_SQRT_2,
            ..Default::default()
        }),
        fork_sensor_name: "C2.carrier".into(),
        fork_binding_sha256: vec![9; 32],
        part_mass_kg: 6.0,
        max_position_error_m: 0.02,
        max_angle_error_rad: 0.04,
        max_relative_speed_m_s: 0.02,
        max_relative_angular_speed_rad_s: 0.02,
        stable_duration_ticks: 1000,
        ..Default::default()
    }
}

fn manifests(source: &mut BootstrapSourceInput, skills: &[demo::SimulationSkillBinding]) {
    for (index, sensor, modality) in [
        (3, "A1.arm.manipulation", "manipulation"),
        (1, "C2.carrier", "carrier"),
    ] {
        let robot = &mut source.robots[index];
        let mut manifest = robot.manifest.as_proto().clone();
        let mut capability = manifest.sensor_capabilities[0].clone();
        capability.capability_id = sensor.into();
        capability.modality = modality.into();
        manifest.sensor_capabilities.push(capability);
        manifest.skills = skills
            .iter()
            .filter(|b| index == 3 || b.stage.as_ref().unwrap().stage_name == "carry")
            .map(|b| {
                let p = b.procedure.as_ref().unwrap();
                proto::SkillCapability {
                    skill_name: p.skill_slots[0].compatible_skill_names[0].clone(),
                    versions: vec![p.version.clone()],
                    procedure_ids: vec![p.procedure_id.clone()],
                    adapter_id: engram_decision::swarm::ADAPTER_ID.into(),
                    status: proto::CapabilityStatus::Available as i32,
                    ..Default::default()
                }
            })
            .collect();
        // One declaration per skill with all exact per-operation Procedures.
        manifest
            .skills
            .sort_by(|a, b| a.skill_name.cmp(&b.skill_name));
        let mut merged: Vec<proto::SkillCapability> = Vec::new();
        for skill in manifest.skills {
            if let Some(last) = merged
                .last_mut()
                .filter(|last| last.skill_name == skill.skill_name)
            {
                last.procedure_ids.extend(skill.procedure_ids);
            } else {
                merged.push(skill);
            }
        }
        manifest.skills = merged;
        robot.manifest = ValidatedRobotManifest::try_from_proto(manifest).unwrap();
        robot.artifact.content_hash = robot.manifest.identity().storage_digest().to_vec();
    }
}

fn request(kind: &str, destination: &str) -> demo::skill_request::Operation {
    match kind {
        "place" => demo::skill_request::Operation::Place(demo::Place {
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
            destination_name: destination.into(),
        }),
        "pickup" => demo::skill_request::Operation::Pickup(demo::Pickup {
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
        }),
        _ => demo::skill_request::Operation::LoadedTransport(demo::LoadedTransport {
            part_name: "solar-04.base".into(),
            grasp_name: "solar-04.base.grasp.0".into(),
            destination_zone: "work-c1".into(),
            ..Default::default()
        }),
    }
}
