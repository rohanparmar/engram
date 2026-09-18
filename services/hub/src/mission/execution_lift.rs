//! Opt-in named linear-axis effects; qualification is trusted frozen profile data.
use engram_core::{demo, proto};
use engram_mission::MissionError;
use prost_types::{value, Struct, Value};

pub(super) const PROFILE: &str = "engram.swarm-demo/execution-profile.v2";
pub(super) const EFFECT: &str = "simulation.lift-at-detent-stopped";

pub(super) fn validate(binding: &demo::SimulationSkillBinding) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let Some(demo::skill_request::Operation::Lift(target)) =
        binding.request.as_ref().and_then(|r| r.operation.as_ref())
    else {
        return Err(invalid);
    };
    let qualified = binding.lift.as_ref().ok_or(invalid)?;
    let height: f64 = match target.target_name.as_str() {
        "load" => 0.0,
        "travel" => 0.25,
        _ => return Err(invalid),
    };
    if binding.target_pose.is_some()
        || !["C1.lift.z", "C2.lift.z"].contains(&qualified.joint_name.as_str())
        || qualified.sensor_name != qualified.joint_name.replace(".lift.z", ".lift.joints")
        || qualified.sensor_profile_sha256.len() != 32
        || qualified.target_position_m.to_bits() != height.to_bits()
        || ![
            (qualified.position_tolerance_m, 0.005),
            (qualified.stopped_velocity_m_s, 0.02),
            (qualified.max_effort_n, 600.0),
        ]
        .iter()
        .all(|(v, max)| v.is_finite() && *v > 0.0 && v <= max)
        || binding.max_speed_m_s > 0.15
    {
        return Err(invalid);
    }
    Ok(())
}

pub(super) fn effect(request: &demo::SkillRequest) -> &'static str {
    match request.operation.as_ref() {
        Some(demo::skill_request::Operation::BatteryExchange(_)) => {
            return super::execution_service::EFFECT
        }
        Some(demo::skill_request::Operation::Inspect(_)) => {
            return super::execution_inspection::EFFECT
        }
        Some(demo::skill_request::Operation::CooperativePickup(_)) => {
            return "simulation.part-cooperatively-held-stopped"
        }
        Some(demo::skill_request::Operation::CooperativePlace(_)) => {
            return "simulation.part-cooperatively-supported-released"
        }
        Some(demo::skill_request::Operation::LoadedTransport(p)) => {
            return if p.partner_robot_id.is_empty() {
                "simulation.part-carried-stopped"
            } else {
                "simulation.part-cooperatively-carried-stopped"
            }
        }
        _ => {}
    }
    if let Some((_, _, destination)) = super::execution_manipulation::names(request) {
        return if destination.is_empty() {
            super::execution_manipulation::PICKUP_EFFECT
        } else {
            super::execution_manipulation::PLACE_EFFECT
        };
    }
    if matches!(
        request.operation,
        Some(demo::skill_request::Operation::Lift(_))
    ) {
        EFFECT
    } else {
        "simulation.at-zone-stopped"
    }
}

pub(super) fn parameters(binding: &demo::SimulationSkillBinding) -> Result<Struct, MissionError> {
    let (_, target) = super::execution_wire::skill(
        binding
            .request
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?,
    )?;
    let text = |v: &str| Value {
        kind: Some(value::Kind::StringValue(v.into())),
    };
    let mut fields = std::collections::BTreeMap::new();
    if let Some(q) = binding.manipulation.as_ref().or_else(|| {
        binding
            .cooperative
            .as_ref()
            .and_then(|p| p.primary.as_ref())
    }) {
        fields.insert("part_name".into(), text(&q.part_name));
        fields.insert("grasp_name".into(), text(&q.grasp_name));
        fields.insert("destination_name".into(), text(&q.destination_name));
        if let Some(pair) = &binding.cooperative {
            fields.insert(
                "partner_robot_id".into(),
                text(&super::wire::id(&pair.partner_robot_id)?.to_string()),
            );
            fields.insert(
                "partner_grasp_name".into(),
                text(
                    &pair
                        .partner
                        .as_ref()
                        .ok_or(MissionError::InvalidStoredState)?
                        .grasp_name,
                ),
            );
        }
        if binding
            .request
            .as_ref()
            .is_some_and(super::execution_manipulation::is_transport)
        {
            fields.insert("destination_zone".into(), text(target));
        }
    } else if let Some(q) = &binding.service {
        fields.insert(
            "recipient_robot_id".into(),
            text(&super::wire::id(&q.recipient_robot_id)?.to_string()),
        );
        fields.insert(
            "replacement_pack_name".into(),
            text(&q.replacement_pack_name),
        );
        fields.insert("depleted_cradle_name".into(), text(&q.depleted_cradle_name));
    } else if let Some(q) = &binding.inspection {
        fields.insert("assembly_name".into(), text(&q.assembly_name));
    } else if let Some(lift) = &binding.lift {
        fields.insert("target_name".into(), text(target));
        fields.insert("joint_name".into(), text(&lift.joint_name));
        fields.insert(
            "target_position_m".into(),
            Value {
                kind: Some(value::Kind::NumberValue(lift.target_position_m)),
            },
        );
    } else {
        fields.insert("zone".into(), text(target));
    }
    Ok(Struct { fields })
}

pub(super) fn source_matches(
    profile: &demo::SimulationExecutionProfile,
    sample: &demo::RobotObservation,
) -> bool {
    if sample.schema_version == super::execution_carrier::OBSERVATION {
        return profile.schema_version == super::execution_carrier::PROFILE
            && profile
                .skills
                .iter()
                .any(|b| super::execution_carrier::source_matches(b, sample));
    }
    if sample.schema_version == super::execution_inspection::OBSERVATION {
        return super::execution_carrier::full_profile(&profile.schema_version)
            && profile.skills.iter().any(|b| {
                b.robot_id == sample.robot_id
                    && b.inspection.as_ref().is_some_and(|q| {
                        q.sensor_name == sample.sensor_name
                            && q.sensor_profile_sha256 == sample.source_profile_sha256
                    })
            });
    }
    if sample.schema_version == super::execution_service::OBSERVATION {
        return super::execution_carrier::full_profile(&profile.schema_version)
            && profile.skills.iter().any(|b| {
                b.robot_id == sample.robot_id
                    && b.service.as_ref().is_some_and(|q| {
                        q.sensor_name == sample.sensor_name
                            && q.sensor_profile_sha256 == sample.source_profile_sha256
                    })
            });
    }
    if sample.schema_version == super::execution_manipulation::FLOOR_OBSERVATION
        && !super::execution_carrier::full_profile(&profile.schema_version)
    {
        return false;
    }
    if [
        super::execution_manipulation::OBSERVATION,
        super::execution_manipulation::MULTI_OBSERVATION,
        super::execution_manipulation::FLOOR_OBSERVATION,
    ]
    .contains(&sample.schema_version.as_str())
    {
        if sample.schema_version == super::execution_manipulation::MULTI_OBSERVATION
            && ![
                super::execution_construction::PROFILE,
                super::execution_service::PROFILE,
                super::execution_carrier::PROFILE,
            ]
            .contains(&profile.schema_version.as_str())
        {
            return false;
        }
        return [
            super::execution_manipulation::PROFILE,
            super::execution_wire::MIXED_PROFILE,
            super::execution_construction::PROFILE,
            super::execution_service::PROFILE,
            super::execution_carrier::PROFILE,
        ]
        .contains(&profile.schema_version.as_str())
            && profile.skills.iter().any(|b| {
                let q = if b.robot_id == sample.robot_id {
                    b.manipulation
                        .as_ref()
                        .or_else(|| b.cooperative.as_ref().and_then(|p| p.primary.as_ref()))
                } else {
                    b.cooperative
                        .as_ref()
                        .filter(|p| p.partner_robot_id == sample.robot_id)
                        .and_then(|p| p.partner.as_ref())
                };
                q.is_some_and(|q| {
                    q.sensor_name == sample.sensor_name
                        && q.sensor_profile_sha256 == sample.source_profile_sha256
                })
            });
    }
    if sample.schema_version == "engram.swarm-demo/observation.v2" {
        joint_source_matches(profile, sample)
    } else {
        sample.source_profile_sha256 == profile.physics_profile_sha256
    }
}

fn joint_source_matches(
    profile: &demo::SimulationExecutionProfile,
    sample: &demo::RobotObservation,
) -> bool {
    if profile.schema_version == super::execution_carrier::PROFILE
        && sample.execution_id.is_empty()
        && profile.skills.iter().any(|b| {
            b.carrier.as_ref().is_some_and(|q| {
                q.carrier_robot_id == sample.robot_id
                    && sample.sensor_name == "C2.lift.joints"
                    && sample.source_profile_sha256 == q.fork_binding_sha256
            })
        })
    {
        return true;
    }
    let ambient_recipient = super::execution_carrier::full_profile(&profile.schema_version)
        && sample.execution_id.is_empty()
        && profile.skills.iter().any(|b| {
            b.service.as_ref().is_some_and(|q| {
                q.recipient_robot_id == sample.robot_id
                    && sample.sensor_name == format!("{}.lift.joints", q.recipient_robot_name)
                    && q.sensor_profile_sha256 == sample.source_profile_sha256
            })
        });
    ambient_recipient
        || [
            PROFILE,
            super::execution_wire::MIXED_PROFILE,
            super::execution_construction::PROFILE,
            super::execution_service::PROFILE,
            super::execution_carrier::PROFILE,
        ]
        .contains(&profile.schema_version.as_str())
            && profile.skills.iter().any(|b| {
                b.robot_id == sample.robot_id
                    && b.lift.as_ref().is_some_and(|l| {
                        l.sensor_name == sample.sensor_name
                            && l.sensor_profile_sha256 == sample.source_profile_sha256
                    })
            })
}

pub(super) fn passes(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    let Some(qualified) = &binding.lift else {
        return false;
    };
    let Some(demo::robot_observation::Reading::Joints(joints)) = &sample.reading else {
        return false;
    };
    sample.available
        && sample.sensor_name == qualified.sensor_name
        && sample.source_profile_sha256 == qualified.sensor_profile_sha256
        && joints.joint_names == [qualified.joint_name.clone()]
        && joints.positions.len() == 1
        && joints.velocities.len() == 1
        && joints.efforts.len() == 1
        && joints.positions[0].is_finite()
        && joints.velocities[0].is_finite()
        && joints.efforts[0].is_finite()
        && (joints.positions[0] - qualified.target_position_m).abs()
            <= qualified.position_tolerance_m
        && joints.velocities[0].abs() <= qualified.stopped_velocity_m_s
        && joints.efforts[0].abs() <= qualified.max_effort_n
}

pub(super) fn sensor_available(
    binding: &demo::SimulationSkillBinding,
    manifest: &proto::RobotManifest,
) -> bool {
    binding.lift.as_ref().is_none_or(|lift| {
        manifest.sensor_capabilities.iter().any(|s| {
            s.capability_id == lift.sensor_name
                && s.modality == "joints"
                && s.status == proto::CapabilityStatus::Available as i32
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_recipient_ambient_joints_require_exact_frozen_source() {
        let recipient = vec![1; 16];
        let pin = vec![2; 32];
        let profile = demo::SimulationExecutionProfile {
            schema_version: super::super::execution_service::PROFILE.into(),
            skills: vec![demo::SimulationSkillBinding {
                service: Some(demo::SimulationBatteryServiceQualification {
                    recipient_robot_id: recipient.clone(),
                    recipient_robot_name: "C1".into(),
                    postcheck_joint_name: "C1.lift.z".into(),
                    sensor_profile_sha256: pin.clone(),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        let sample = demo::RobotObservation {
            schema_version: "engram.swarm-demo/observation.v2".into(),
            robot_id: recipient,
            sensor_name: "C1.lift.joints".into(),
            source_profile_sha256: pin,
            ..Default::default()
        };
        assert!(source_matches(&profile, &sample));
        assert!(!passes(&profile.skills[0], &sample));
        for changed in [
            demo::RobotObservation {
                robot_id: vec![3; 16],
                ..sample.clone()
            },
            demo::RobotObservation {
                sensor_name: "C2.lift.joints".into(),
                ..sample.clone()
            },
            demo::RobotObservation {
                source_profile_sha256: vec![4; 32],
                ..sample.clone()
            },
            demo::RobotObservation {
                execution_id: vec![5; 16],
                ..sample.clone()
            },
        ] {
            assert!(!source_matches(&profile, &changed));
        }
        let mut legacy = profile.clone();
        legacy.schema_version = super::super::execution_construction::PROFILE.into();
        assert!(!source_matches(&legacy, &sample));
        legacy.schema_version = PROFILE.into();
        assert!(!source_matches(&legacy, &sample));
        legacy.skills[0].lift = Some(demo::SimulationLiftQualification {
            sensor_name: sample.sensor_name.clone(),
            sensor_profile_sha256: sample.source_profile_sha256.clone(),
            ..Default::default()
        });
        legacy.skills[0].robot_id.clone_from(&sample.robot_id);
        assert!(source_matches(&legacy, &sample));
    }
}
