//! Explicit mobile battery service predicate. Correlation, signatures, freshness,
//! current manifests and stable-window duration remain the canonical owner gates.
use engram_core::demo;
use engram_mission::MissionError;

pub(super) const PROFILE: &str = "engram.swarm-demo/execution-profile.v6";
pub(super) const VERSION: &str = "swarm-mission-execution-v6";
pub(super) const COMMAND: &str = "engram.swarm-demo/command.v6";
pub(super) const OBSERVATION: &str = "engram.swarm-demo/observation.v6";
pub(super) const EFFECT: &str = "simulation.battery-exchanged-postchecked";

pub(super) fn participant_robot_id(binding: &demo::SimulationSkillBinding) -> Option<&[u8]> {
    binding
        .service
        .as_ref()
        .map(|q| q.recipient_robot_id.as_slice())
}

pub(super) fn partner_binding(
    binding: &demo::SimulationSkillBinding,
) -> Option<demo::SimulationSkillBinding> {
    let q = binding.service.as_ref()?;
    let mut partner = binding.clone();
    partner.robot_id.clone_from(&q.recipient_robot_id);
    partner
        .manifest_version
        .clone_from(&q.recipient_manifest_version);
    partner.manifest_activation_generation = q.recipient_manifest_activation_generation;
    partner
        .manifest_sha256
        .clone_from(&q.recipient_manifest_sha256);
    Some(partner)
}

pub(super) fn validate(binding: &demo::SimulationSkillBinding) -> Result<(), MissionError> {
    let invalid = MissionError::InvalidArgument;
    let q = binding.service.as_ref().ok_or(invalid)?;
    let Some(demo::skill_request::Operation::BatteryExchange(r)) =
        binding.request.as_ref().and_then(|r| r.operation.as_ref())
    else {
        return Err(invalid);
    };
    let id = |v: &[u8]| v.len() == 16 && v.iter().any(|b| *b != 0);
    if binding.target_pose.is_some()
        || binding.lift.is_some()
        || binding.manipulation.is_some()
        || binding.cooperative.is_some()
        || binding.stage.is_some()
        || binding.inspection.is_some()
        || !id(&binding.robot_id)
        || !id(&q.recipient_robot_id)
        || q.recipient_robot_id == binding.robot_id
        || q.recipient_robot_id != r.recipient_robot_id
        || q.replacement_pack_name != r.replacement_pack_name
        || q.depleted_cradle_name != r.depleted_cradle_name
        || q.recipient_robot_name != "C1"
        || q.service_worker_name != "S1"
        || q.old_pack_name != "pack-C1"
        || q.replacement_pack_name != "pack-spare-1"
        || q.depleted_cradle_name != "depleted-1"
        || q.service_bay_name != "service-bay-1"
        || q.sensor_name != "S1.battery-service"
        || q.postcheck_joint_name != "C1.lift.z"
        || q.layout_sha256.len() != 32
        || q.sensor_profile_sha256.len() != 32
        || q.recipient_manifest_sha256.len() != 32
        || q.recipient_manifest_version.is_empty()
        || q.recipient_manifest_activation_generation == 0
        || !(1..=100_000).contains(&binding.max_duration_ticks)
        || !(1..=600_000_000_000).contains(&q.max_wall_duration_ns)
        || !binding.max_speed_m_s.is_finite()
        || binding.max_speed_m_s <= 0.0
        || binding.max_speed_m_s > 0.15
        || !(100..=5000).contains(&q.stable_duration_ticks)
        || q.stable_duration_ticks >= binding.max_duration_ticks
        || ![
            (q.position_tolerance_m, 0.01),
            (q.orientation_tolerance_rad, 0.03),
            (q.stopped_velocity_m_s, 0.02),
            (q.stopped_angular_velocity_rad_s, 0.03),
            (q.postcheck_position_tolerance_m, 0.005),
        ]
        .iter()
        .all(|(v, max)| v.is_finite() && *v > 0.0 && v <= max)
        || ![
            (q.min_old_pack_support_force_n, 0.05, 39.24),
            (q.min_connector_contact_force_n, 0.05, 39.24),
            (q.postcheck_min_peak_position_m, 0.04, 0.05),
            (q.min_departure_distance_m, 0.75, 0.8),
        ]
        .iter()
        .all(|(v, min, max)| v.is_finite() && v >= min && v <= max)
        || q.postcheck_return_position_m != 0.0
    {
        return Err(invalid);
    }
    Ok(())
}

fn valid_accounting(p: &demo::ServicePackAccounting) -> bool {
    engram_mission::valid_name(&p.pack_name)
        && [
            p.energy_wh,
            p.draw_wh,
            p.charge_input_wh,
            p.charge_loss_wh,
            p.spill_wh,
            p.unserved_wh,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
}

pub(super) fn valid_reading(r: &demo::BatteryServiceReadings) -> bool {
    r.recipient_robot_id.len() == 16
        && [
            &r.old_pack_name,
            &r.replacement_pack_name,
            &r.depleted_cradle_name,
            &r.service_bay_name,
            &r.postcheck_joint_name,
            &r.installed_pack_name,
        ]
        .iter()
        .all(|n| engram_mission::valid_name(n))
        && [
            r.old_pack_support_force_n,
            r.old_pack_position_error_m,
            r.old_pack_orientation_error_rad,
            r.old_pack_speed_m_s,
            r.old_pack_angular_speed_rad_s,
            r.replacement_contact_force_n,
            r.replacement_position_error_m,
            r.replacement_orientation_error_rad,
            r.replacement_relative_speed_m_s,
            r.replacement_relative_angular_speed_rad_s,
            r.recipient_departure_distance_m,
            r.recipient_speed_m_s,
            r.recipient_angular_speed_rad_s,
            r.postcheck_joint_speed_m_s,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
        && r.postcheck_peak_position_m.is_finite()
        && r.postcheck_return_position_m.is_finite()
        && [
            &r.old_pack_at_isolation,
            &r.old_pack_current,
            &r.replacement_before,
            &r.replacement_current,
        ]
        .iter()
        .all(|p| p.as_ref().is_some_and(valid_accounting))
}

fn conserved(
    before: &demo::ServicePackAccounting,
    after: &demo::ServicePackAccounting,
    powered: bool,
) -> bool {
    // Isolated old pack remains untouched; new pack powers the actual test and
    // departure. Charging, spill, unmet demand, reset or identity swaps fail.
    before.pack_name == after.pack_name
        && after.charge_input_wh.to_bits() == before.charge_input_wh.to_bits()
        && after.charge_loss_wh.to_bits() == before.charge_loss_wh.to_bits()
        && after.spill_wh.to_bits() == before.spill_wh.to_bits()
        && after.unserved_wh.to_bits() == before.unserved_wh.to_bits()
        && if powered {
            after.draw_wh > before.draw_wh
                && after.energy_wh < before.energy_wh
                && ((before.energy_wh - after.energy_wh) - (after.draw_wh - before.draw_wh)).abs()
                    <= 0.000_001
        } else {
            before == after
        }
}

pub(super) fn passes(
    binding: &demo::SimulationSkillBinding,
    sample: &demo::RobotObservation,
) -> bool {
    if validate(binding).is_err() {
        return false;
    }
    let Some(q) = &binding.service else {
        return false;
    };
    let Some(demo::robot_observation::Reading::BatteryService(r)) = &sample.reading else {
        return false;
    };
    let Some(time) = &sample.sample_time else {
        return false;
    };
    if !valid_reading(r)
        || !sample.available
        || sample.schema_version != OBSERVATION
        || sample.robot_id != binding.robot_id
        || sample.sensor_name != q.sensor_name
        || sample.source_profile_sha256 != q.sensor_profile_sha256
        || r.recipient_robot_id != q.recipient_robot_id
        || r.old_pack_name != q.old_pack_name
        || r.replacement_pack_name != q.replacement_pack_name
        || r.depleted_cradle_name != q.depleted_cradle_name
        || r.service_bay_name != q.service_bay_name
        || r.installed_pack_name != q.replacement_pack_name
        || !r.old_pack_cradle_binding_valid
        || r.old_pack_support_force_n < q.min_old_pack_support_force_n
        || r.old_pack_position_error_m > q.position_tolerance_m
        || r.old_pack_orientation_error_rad > q.orientation_tolerance_rad
        || r.old_pack_speed_m_s > q.stopped_velocity_m_s
        || r.old_pack_angular_speed_rad_s > q.stopped_angular_velocity_rad_s
        || r.old_pack_grasp_connector_active
        || r.old_pack_bay_connector_active
        || r.replacement_grasp_connector_active
        || r.stand_latch_active
        || r.recipient_isolated
        || !r.replacement_bay_binding_valid
        || !r.replacement_bay_latch_active
        || r.replacement_contact_force_n < q.min_connector_contact_force_n
        || r.replacement_position_error_m > q.position_tolerance_m
        || r.replacement_orientation_error_rad > q.orientation_tolerance_rad
        || r.replacement_relative_speed_m_s > q.stopped_velocity_m_s
        || r.replacement_relative_angular_speed_rad_s > q.stopped_angular_velocity_rad_s
        || r.recipient_departure_distance_m < q.min_departure_distance_m
        || r.recipient_speed_m_s > q.stopped_velocity_m_s
        || r.recipient_angular_speed_rad_s > q.stopped_angular_velocity_rad_s
        || r.postcheck_joint_name != q.postcheck_joint_name
        || r.postcheck_start_tick == 0
        || r.postcheck_start_tick >= r.postcheck_peak_tick
        || r.postcheck_peak_tick >= r.postcheck_return_tick
        || r.postcheck_return_tick > time.tick
        || r.postcheck_peak_position_m < q.postcheck_min_peak_position_m
        || r.postcheck_peak_position_m > 0.05 + q.postcheck_position_tolerance_m
        || (r.postcheck_return_position_m - q.postcheck_return_position_m).abs()
            > q.postcheck_position_tolerance_m
        || r.postcheck_joint_speed_m_s > q.stopped_velocity_m_s
    {
        return false;
    }
    let (Some(old_before), Some(old_now), Some(new_before), Some(new_now)) = (
        &r.old_pack_at_isolation,
        &r.old_pack_current,
        &r.replacement_before,
        &r.replacement_current,
    ) else {
        return false;
    };
    old_before.pack_name == q.old_pack_name
        && new_before.pack_name == q.replacement_pack_name
        && conserved(old_before, old_now, false)
        && conserved(new_before, new_now, true)
}

pub(super) fn request(request: &demo::SkillRequest) -> bool {
    matches!(
        request.operation,
        Some(demo::skill_request::Operation::BatteryExchange(_))
    )
}
pub(super) fn duration(
    binding: &demo::SimulationSkillBinding,
    profile: &str,
) -> Result<u64, MissionError> {
    if super::execution_carrier::full_profile(profile)
        && matches!(
            binding.request.as_ref().and_then(|r| r.operation.as_ref()),
            Some(
                demo::skill_request::Operation::Navigate(_)
                    | demo::skill_request::Operation::Park(_)
            )
        )
    {
        return Ok(30_000_000_000);
    }
    if let Some(q) = &binding.service {
        Ok(q.max_wall_duration_ns)
    } else if let Some(q) = binding
        .manipulation
        .as_ref()
        .or_else(|| {
            binding
                .cooperative
                .as_ref()
                .and_then(|p| p.primary.as_ref())
        })
        .filter(|q| q.max_wall_duration_ns > 0)
    {
        Ok(q.max_wall_duration_ns)
    } else {
        binding
            .max_duration_ticks
            .checked_mul(2_000_000)
            .ok_or(MissionError::InvalidArgument)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn accounting(pack: &str, energy: f64, draw: f64) -> demo::ServicePackAccounting {
        demo::ServicePackAccounting {
            pack_name: pack.into(),
            energy_wh: energy,
            draw_wh: draw,
            ..Default::default()
        }
    }
    fn fixture() -> (demo::SimulationSkillBinding, demo::RobotObservation) {
        let q = demo::SimulationBatteryServiceQualification {
            recipient_robot_id: vec![2; 16],
            recipient_robot_name: "C1".into(),
            service_worker_name: "S1".into(),
            old_pack_name: "pack-C1".into(),
            replacement_pack_name: "pack-spare-1".into(),
            depleted_cradle_name: "depleted-1".into(),
            service_bay_name: "service-bay-1".into(),
            layout_sha256: vec![3; 32],
            sensor_name: "S1.battery-service".into(),
            sensor_profile_sha256: vec![4; 32],
            position_tolerance_m: 0.01,
            orientation_tolerance_rad: 0.03,
            stopped_velocity_m_s: 0.02,
            stopped_angular_velocity_rad_s: 0.03,
            min_old_pack_support_force_n: 1.0,
            min_connector_contact_force_n: 0.05,
            postcheck_joint_name: "C1.lift.z".into(),
            postcheck_min_peak_position_m: 0.04,
            postcheck_return_position_m: 0.0,
            postcheck_position_tolerance_m: 0.005,
            min_departure_distance_m: 0.75,
            stable_duration_ticks: 500,
            recipient_manifest_version: "manifest-C1-v1".into(),
            recipient_manifest_activation_generation: 1,
            recipient_manifest_sha256: vec![5; 32],
            max_wall_duration_ns: 600_000_000_000,
        };
        let binding = demo::SimulationSkillBinding {
            robot_id: vec![1; 16],
            max_duration_ticks: 100_000,
            max_speed_m_s: 0.15,
            request: Some(demo::SkillRequest {
                operation: Some(demo::skill_request::Operation::BatteryExchange(
                    demo::BatteryExchange {
                        recipient_robot_id: q.recipient_robot_id.clone(),
                        replacement_pack_name: q.replacement_pack_name.clone(),
                        depleted_cradle_name: q.depleted_cradle_name.clone(),
                    },
                )),
            }),
            service: Some(q.clone()),
            ..Default::default()
        };
        let reading = demo::BatteryServiceReadings {
            recipient_robot_id: q.recipient_robot_id.clone(),
            old_pack_name: q.old_pack_name.clone(),
            replacement_pack_name: q.replacement_pack_name.clone(),
            depleted_cradle_name: q.depleted_cradle_name.clone(),
            service_bay_name: q.service_bay_name.clone(),
            old_pack_cradle_binding_valid: true,
            old_pack_support_force_n: 39.0,
            replacement_bay_binding_valid: true,
            replacement_bay_latch_active: true,
            replacement_contact_force_n: 39.0,
            recipient_departure_distance_m: 0.8,
            postcheck_joint_name: q.postcheck_joint_name.clone(),
            postcheck_start_tick: 100,
            postcheck_peak_tick: 200,
            postcheck_return_tick: 300,
            postcheck_peak_position_m: 0.05,
            old_pack_at_isolation: Some(accounting("pack-C1", 12.0, 0.2)),
            old_pack_current: Some(accounting("pack-C1", 12.0, 0.2)),
            replacement_before: Some(accounting("pack-spare-1", 450.0, 0.0)),
            replacement_current: Some(accounting("pack-spare-1", 449.9, 0.1)),
            installed_pack_name: "pack-spare-1".into(),
            ..Default::default()
        };
        let observation = demo::RobotObservation {
            schema_version: OBSERVATION.into(),
            robot_id: binding.robot_id.clone(),
            sensor_name: q.sensor_name,
            source_profile_sha256: q.sensor_profile_sha256,
            available: true,
            sample_time: Some(demo::SimulationTime {
                tick: 1000,
                ..Default::default()
            }),
            reading: Some(demo::robot_observation::Reading::BatteryService(reading)),
            ..Default::default()
        };
        (binding, observation)
    }
    fn reading(s: &mut demo::RobotObservation) -> &mut demo::BatteryServiceReadings {
        let Some(demo::robot_observation::Reading::BatteryService(r)) = &mut s.reading else {
            panic!("fixture")
        };
        r
    }
    #[test]
    fn physical_service_requires_named_finite_contract_and_independent_evidence() {
        let (b, s) = fixture();
        assert!(validate(&b).is_ok());
        assert!(passes(&b, &s));
        assert_eq!(PROFILE, "engram.swarm-demo/execution-profile.v6");
        assert_eq!(COMMAND, "engram.swarm-demo/command.v6");
        assert_eq!(EFFECT, "simulation.battery-exchanged-postchecked");
        let partner = partner_binding(&b).unwrap();
        assert_eq!(participant_robot_id(&b), Some(partner.robot_id.as_slice()));
        assert_eq!(
            partner.manifest_sha256,
            b.service.as_ref().unwrap().recipient_manifest_sha256
        );
        for mutate in [
            |b: &mut demo::SimulationSkillBinding| b.max_duration_ticks = 100_001,
            |b: &mut demo::SimulationSkillBinding| {
                b.service.as_mut().unwrap().max_wall_duration_ns = 600_000_000_001;
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.service.as_mut().unwrap().postcheck_min_peak_position_m = 0.0;
            },
            |b: &mut demo::SimulationSkillBinding| {
                b.service.as_mut().unwrap().recipient_robot_id = b.robot_id.clone();
            },
        ] {
            let mut bad = b.clone();
            mutate(&mut bad);
            assert!(validate(&bad).is_err());
        }
    }
    #[test]
    fn missing_contact_latch_postcheck_or_conserved_energy_never_passes() {
        let (b, s) = fixture();
        for mutate in [
            |r: &mut demo::BatteryServiceReadings| r.old_pack_support_force_n = 0.0,
            |r: &mut demo::BatteryServiceReadings| r.old_pack_cradle_binding_valid = false,
            |r: &mut demo::BatteryServiceReadings| r.replacement_bay_latch_active = false,
            |r: &mut demo::BatteryServiceReadings| r.replacement_contact_force_n = 0.0,
            |r: &mut demo::BatteryServiceReadings| r.old_pack_grasp_connector_active = true,
            |r: &mut demo::BatteryServiceReadings| r.stand_latch_active = true,
            |r: &mut demo::BatteryServiceReadings| r.recipient_isolated = true,
            |r: &mut demo::BatteryServiceReadings| r.postcheck_peak_position_m = 0.0,
            |r: &mut demo::BatteryServiceReadings| r.postcheck_peak_position_m = 0.15,
            |r: &mut demo::BatteryServiceReadings| r.postcheck_return_tick = r.postcheck_peak_tick,
            |r: &mut demo::BatteryServiceReadings| r.postcheck_return_tick = 1001,
            |r: &mut demo::BatteryServiceReadings| {
                r.old_pack_current.as_mut().unwrap().energy_wh = 450.0;
            },
            |r: &mut demo::BatteryServiceReadings| {
                r.replacement_current.as_mut().unwrap().energy_wh = 450.0;
            },
            |r: &mut demo::BatteryServiceReadings| {
                r.replacement_current.as_mut().unwrap().draw_wh = 0.0;
            },
            |r: &mut demo::BatteryServiceReadings| r.replacement_current = None,
            |r: &mut demo::BatteryServiceReadings| r.old_pack_speed_m_s = f64::NAN,
        ] {
            let mut bad = s.clone();
            mutate(reading(&mut bad));
            assert!(!passes(&b, &bad));
        }
    }
    #[test]
    fn stale_profile_unavailable_wrong_robot_or_reading_never_passes() {
        let (b, s) = fixture();
        for mutate in [
            |s: &mut demo::RobotObservation| s.available = false,
            |s: &mut demo::RobotObservation| {
                s.schema_version = "engram.swarm-demo/observation.v5".into();
            },
            |s: &mut demo::RobotObservation| s.source_profile_sha256 = vec![9; 32],
            |s: &mut demo::RobotObservation| s.robot_id = vec![9; 16],
            |s: &mut demo::RobotObservation| s.reading = None,
        ] {
            let mut bad = s.clone();
            mutate(&mut bad);
            assert!(!passes(&b, &bad));
        }
    }
}
