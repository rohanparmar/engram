//! Original authored C1 input over existing canonical bootstrap types.
//!
//! Returned preimages are local candidate metadata, never a new protocol
//! integrity/signature rule, calibrated sensor claim or operative approval.

use super::bootstrap::BootstrapError;
use engram_core::{demo, proto, robot_manifest::ValidatedRobotManifest};
use engram_mission::{valid_id, TaskDefinition};
use prost_types::{value::Kind, Struct, Timestamp, Value as ProtoValue};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use uuid::Uuid;

const PROFILE: &[u8] =
    include_bytes!("../../../../services/inspector-api/fixtures/swarm/physics/g1-profile.json");
const VISUALS: &[u8] =
    include_bytes!("../../../../services/inspector-api/fixtures/swarm/robots/g1-visuals.json");
const STATIC: &[u8] = include_bytes!(
    "../../../../services/inspector-api/fixtures/swarm/assets/authored-worksite-v1/scene.xml"
);
const MISSION: &[u8] = include_bytes!(
    "../../../../services/inspector-api/fixtures/swarm/missions/g1-c1-navigate-v1.json"
);

/// Installed authored inputs; never populated from worker/model arguments.
#[derive(Clone, Copy)]
pub(crate) struct AuthoredTuple {
    pub profile: &'static [u8],
    pub visuals: &'static [u8],
    pub mission: &'static [u8],
    pub static_scene: &'static [u8],
}

pub(crate) const G1_TUPLE: AuthoredTuple = AuthoredTuple {
    profile: PROFILE,
    visuals: VISUALS,
    mission: MISSION,
    static_scene: STATIC,
};

/// Canonical declarations and their explicit local preimages. Manifest pairs
/// and declaration preimages preserve the supplied native roster order.
pub struct AuthoredG1Material {
    pub manifests: Vec<(ValidatedRobotManifest, proto::ArtifactVersion)>,
    pub declaration_preimages: Vec<Vec<u8>>,
    pub task: TaskDefinition,
    pub skill: demo::SimulationSkillBinding,
    pub goal_preimage: Vec<u8>,
    pub verification: demo::SimulationVerificationProfile,
    /// Exact checked-in `g1-c1-navigate-v1.json` bytes, also the goal preimage.
    pub verification_preimage: Vec<u8>,
}

/// Build original declarations for the exact imported authored worksite tuple.
/// IDs and issuance time are supplied retained launcher material; no randomness,
/// private key, database, host startup, policy activation or dispatch occurs.
///
/// # Errors
/// Refuses another authored tuple, invalid/duplicate identities or declarations.
pub fn authored_c1_navigate(
    native: &demo::GatewayInitialize,
    workers: &[demo::SimulationWorkerBinding],
    procedure_id: Uuid,
    issued_at: Timestamp,
) -> Result<AuthoredG1Material, BootstrapError> {
    authored_c1_from_tuple(native, workers, procedure_id, issued_at, G1_TUPLE)
}

pub(crate) fn authored_c1_from_tuple(
    native: &demo::GatewayInitialize,
    workers: &[demo::SimulationWorkerBinding],
    procedure_id: Uuid,
    issued_at: Timestamp,
    inputs: AuthoredTuple,
) -> Result<AuthoredG1Material, BootstrapError> {
    let profile: Value = json_bytes(inputs.profile)?;
    let mission: Value = json_bytes(inputs.mission)?;
    validate_tuple(native, workers, procedure_id, &mission, inputs)?;
    let zone = profile["zones"]
        .as_array()
        .and_then(|zones| {
            zones
                .iter()
                .find(|z| z["name"] == mission["destination_zone"])
        })
        .ok_or(invalid("authored destination"))?;
    let task = TaskDefinition {
        task_name: text(&mission, "task_name")?.into(),
        resources: vec![format!("zone.{}", text(&mission, "destination_zone")?)],
    };
    let procedure = proto::ProcedureVersion {
        procedure_id: procedure_id.as_bytes().to_vec(),
        version: "g1-c1-navigate.v1".into(),
        goal: text(&mission, "goal")?.into(),
        skill_slots: vec![proto::SkillSlot {
            slot_name: "navigate-c1".into(),
            kind: proto::SkillSlotKind::Effector as i32,
            compatible_skill_names: vec!["navigate".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let c1 = native
        .robots
        .iter()
        .find(|r| r.robot_name == "C1")
        .ok_or(invalid("C1"))?;
    let yaw = number(zone, "yaw_rad")?;
    let skill = demo::SimulationSkillBinding {
        manipulation: None,
        lift: None,
        task_name: task.task_name.clone(),
        robot_id: c1.robot_id.clone(),
        request: Some(demo::SkillRequest {
            operation: Some(demo::skill_request::Operation::Navigate(demo::Navigate {
                destination_zone: text(&mission, "destination_zone")?.into(),
            })),
        }),
        procedure: Some(procedure.clone()),
        max_duration_ticks: integer(&mission, "max_duration_ticks")?,
        max_speed_m_s: number(&profile, "max_speed_m_s")?,
        // The native navigate goal and owner verifier use planar XY. Z=0 is
        // an unused planar coordinate, never an asserted chassis altitude.
        target_pose: Some(demo::Pose {
            x_m: number(zone, "x_m")?,
            y_m: number(zone, "y_m")?,
            qz: (yaw / 2.0).sin(),
            qw: (yaw / 2.0).cos(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manifests = Vec::with_capacity(7);
    let mut declaration_preimages = Vec::with_capacity(7);
    for robot in &native.robots {
        let (manifest, artifact, preimage) =
            manifest(robot, &profile, &mission, &procedure, issued_at, inputs)?;
        manifests.push((manifest, artifact));
        declaration_preimages.push(preimage);
    }
    Ok(AuthoredG1Material {
        manifests,
        declaration_preimages,
        task,
        skill,
        goal_preimage: inputs.mission.to_vec(),
        verification: verification(&mission, &profile, inputs.mission)?,
        verification_preimage: inputs.mission.to_vec(),
    })
}

fn validate_tuple(
    native: &demo::GatewayInitialize,
    workers: &[demo::SimulationWorkerBinding],
    procedure_id: Uuid,
    mission: &Value,
    inputs: AuthoredTuple,
) -> Result<(), BootstrapError> {
    let visuals: Value = json_bytes(inputs.visuals)?;
    if native.scene_sha256 != hash(mission, "imported_scene_sha256")?
        || native.source_profile_sha256 != hash(&visuals, "source_profile_sha256")?
        || native.model_sha256 != hash(&visuals, "source_model_sha256")?
        || native.static_scene_sha256 != hash(&visuals, "source_static_recipe_sha256")?
        || native.static_scene_mjcf != inputs.static_scene
        || Sha256::digest(inputs.static_scene).as_slice() != native.static_scene_sha256
        || Sha256::digest(inputs.profile).as_slice()
            != hash(mission, "physics_profile_file_sha256")?
        || !native.skills.is_empty()
        || native.robots.len() != 7
        || workers.len() != 7
        || !valid_id(procedure_id)
        || native.max_lease_duration_ns != 10_000_000_000
    {
        return Err(invalid("authored native tuple"));
    }
    let mut identities = BTreeSet::from([procedure_id]);
    let mut names = BTreeSet::new();
    let mut robots = BTreeSet::new();
    for robot in &native.robots {
        if !names.insert(robot.robot_name.as_str())
            || !robots.insert(id(&robot.robot_id)?)
            || robot.assignment_fence != 1
        {
            return Err(invalid("native roster"));
        }
    }
    if names != BTreeSet::from(["C1", "C2", "C3", "A1", "L1", "I1", "S1"]) {
        return Err(invalid("native roster"));
    }
    let mut mapped = BTreeSet::new();
    for worker in workers {
        let robot = id(&worker.robot_id)?;
        if !robots.contains(&robot) || !mapped.insert(robot) {
            return Err(invalid("worker robot mapping"));
        }
        for identity in [robot, id(&worker.actor_id)?, id(&worker.sensor_actor_id)?] {
            if !identities.insert(identity) {
                return Err(invalid("distinct worker identities"));
            }
        }
    }
    Ok(())
}

fn verification(
    mission: &Value,
    profile: &Value,
    mission_bytes: &[u8],
) -> Result<demo::SimulationVerificationProfile, BootstrapError> {
    let v = &mission["verification"];
    for field in [
        "position_tolerance_m",
        "heading_tolerance_rad",
        "stopped_speed_m_s",
        "stopped_yaw_rate_rad_s",
    ] {
        if number(v, field)?.to_bits() != number(profile, field)?.to_bits() {
            return Err(invalid("verifier physics bounds"));
        }
    }
    if integer(v, "stopped_duration_ticks")? != integer(profile, "settle_ticks")?
        || integer(profile, "dt_numerator")? != 1
        || integer(profile, "dt_denominator")? != 500
    {
        return Err(invalid("verifier physics interval"));
    }
    Ok(demo::SimulationVerificationProfile {
        verifier_profile_sha256: Sha256::digest(mission_bytes).to_vec(),
        position_tolerance_m: number(v, "position_tolerance_m")?,
        heading_tolerance_rad: number(v, "heading_tolerance_rad")?,
        stopped_speed_m_s: number(v, "stopped_speed_m_s")?,
        stopped_yaw_rate_rad_s: number(v, "stopped_yaw_rate_rad_s")?,
        stopped_duration_ticks: integer(v, "stopped_duration_ticks")?,
        max_observation_age_ticks: integer(v, "max_observation_age_ticks")?,
        max_position_uncertainty_m: number(v, "max_position_uncertainty_m")?,
    })
}

fn manifest(
    robot: &demo::GatewayRobotBinding,
    profile: &Value,
    mission: &Value,
    procedure: &proto::ProcedureVersion,
    issued_at: Timestamp,
    inputs: AuthoredTuple,
) -> Result<(ValidatedRobotManifest, proto::ArtifactVersion, Vec<u8>), BootstrapError> {
    let name = &robot.robot_name;
    let base = format!("{name}.base");
    let selected = name == "C1";
    let preimage = serde_json::to_vec(&json!({
        "schema_version":"engram.swarm-demo/local-authored-manifest-declaration.v1",
        "robot_name":name,"robot_id":id(&robot.robot_id)?.to_string(),
        "issued_at":{"seconds":issued_at.seconds,"nanos":issued_at.nanos},
        "physics_profile_file_sha256":hash(mission,"physics_profile_file_sha256")?,
        "mission_material_sha256":Sha256::digest(inputs.mission).to_vec(),
        "native_geometry_metadata_sha256":Sha256::digest(inputs.visuals).to_vec(),
        "procedure_id":if selected {Some(id(&procedure.procedure_id)?.to_string())} else {None},
        "procedure_version":if selected {Some(&procedure.version)} else {None},
        "ordinary_skill":if selected {Some("navigate")} else {None},
        "integrity":"local candidate metadata only; protocol signature preimage is unspecified"
    }))
    .map_err(|_| invalid("declaration JSON"))?;
    let skills = if selected {
        vec![proto::SkillCapability {
            skill_name: "navigate".into(),
            versions: vec![procedure.version.clone()],
            procedure_ids: vec![procedure.procedure_id.clone()],
            adapter_id: engram_decision::swarm::ADAPTER_ID.into(),
            status: proto::CapabilityStatus::Available as i32,
            ..Default::default()
        }]
    } else {
        vec![]
    };
    let manifest = proto::RobotManifest {
        robot_id: robot.robot_id.clone(),
        manifest_version: "authored-base.g1.v1".into(),
        embodiment_family: "mujoco-differential-drive-base".into(),
        software_versions: vec![proto::ArtifactVersion {
            name: "authored-physics-profile".into(),
            version: text(profile, "profile_id")?.into(),
            content_hash: Sha256::digest(inputs.profile).to_vec(),
        }],
        sensor_capabilities: sensors(name, profile, mission)?,
        // Only the selected C1 motion capability is exposed in this candidate.
        effector_capabilities: if selected {
            vec![drive_effector(name, profile)?]
        } else {
            vec![]
        },
        skills,
        coordinate_frames: [
            "world".into(),
            base,
            format!("{name}.wheel.left"),
            format!("{name}.wheel.right"),
        ]
        .into_iter()
        .map(|frame_id| proto::CoordinateFrameDefinition {
            frame_id,
            ..Default::default()
        })
        .collect(),
        payload_and_reach_limits: Some(Struct {
            fields: [(
                "scope".into(),
                string("base motion only; no manipulation, lifting, payload or custody capability"),
            )]
            .into(),
        }),
        supported_privacy_classes: vec![proto::PrivacyClass::SiteInternal as i32],
        network_capabilities: Some(proto::NetworkCapability {
            site_network_available: true,
            supported_transports: vec!["uds".into()],
            ..Default::default()
        }),
        safety_profile: Some(proto::SafetyProfile {
            profile_id: "authored-base-stop-conditions".into(),
            version: "g1.v1".into(),
            hard_stop_conditions: vec![
                "NONFINITE_NATIVE_STATE".into(),
                "ACTUATOR_BOUND_EXCEEDED".into(),
                "CONTACT_DETECTED".into(),
                "OBSTACLE_DETECTED".into(),
            ],
            // Local declared source identity; not a canonical signature/hash rule.
            content_hash: Sha256::digest(inputs.mission).to_vec(),
            ..Default::default()
        }),
        issued_at: Some(issued_at),
        content_hash: Sha256::digest(&preimage).to_vec(),
        ..Default::default()
    };
    let manifest = ValidatedRobotManifest::try_from_proto(manifest)
        .map_err(|_| invalid("authored manifest"))?;
    let artifact = proto::ArtifactVersion {
        name: format!("authored-{name}-manifest-storage"),
        version: "1".into(),
        content_hash: manifest.identity().storage_digest().to_vec(),
    };
    Ok((manifest, artifact, preimage))
}

fn drive_effector(
    name: &str,
    profile: &Value,
) -> Result<proto::EffectorCapability, BootstrapError> {
    Ok(proto::EffectorCapability {
        capability_id: format!("{name}.wheel-drive"),
        effector_type: "differential-drive".into(),
        coordinate_frames: vec![
            format!("{name}.base"),
            format!("{name}.wheel.left"),
            format!("{name}.wheel.right"),
        ],
        limits: Some(Struct {
            fields: [
                (
                    "max_speed_m_s".into(),
                    numeric(number(profile, "max_speed_m_s")?),
                ),
                (
                    "max_yaw_rate_rad_s".into(),
                    numeric(number(profile, "max_yaw_rate_rad_s")?),
                ),
                (
                    "max_wheel_speed_rad_s".into(),
                    numeric(number(profile, "max_wheel_speed_rad_s")?),
                ),
                (
                    "max_motor_torque_nm".into(),
                    numeric(number(profile, "max_motor_torque_nm")?),
                ),
            ]
            .into(),
        }),
        status: proto::CapabilityStatus::Available as i32,
        ..Default::default()
    })
}

fn sensors(
    name: &str,
    profile: &Value,
    mission: &Value,
) -> Result<Vec<proto::SensorCapability>, BootstrapError> {
    let base = format!("{name}.base");
    let mut sensors = vec![proto::SensorCapability {
        capability_id: format!("{name}.odometry"),
        modality: "odometry".into(),
        coordinate_frames: vec!["world".into(), base.clone()],
        limits: Some(Struct {
            fields: [
                (
                    "sensor_profile_id".into(),
                    string(text(mission, "sensor_profile_id")?),
                ),
                (
                    "localization_model".into(),
                    string("ideal native xbody own-base pose and velocity"),
                ),
                ("noise_m".into(), numeric(0.0)),
                ("latency_ticks".into(), numeric(0.0)),
                ("valid_for_ticks".into(), numeric(50.0)),
            ]
            .into(),
        }),
        maximum_privacy_class: proto::PrivacyClass::SiteInternal as i32,
        status: proto::CapabilityStatus::Available as i32,
    }];
    for (suffix, angle) in [("front-left", 0.3), ("front", 0.0), ("front-right", -0.3)] {
        sensors.push(proto::SensorCapability {
            capability_id: format!("{name}.proximity.{suffix}"),
            modality: "proximity".into(),
            coordinate_frames: vec![base.clone()],
            limits: Some(Struct {
                fields: [
                    (
                        "max_range_m".into(),
                        numeric(number(profile, "proximity_max_range_m")?),
                    ),
                    ("yaw_offset_rad".into(), numeric(angle)),
                    ("valid_for_ticks".into(), numeric(50.0)),
                ]
                .into(),
            }),
            maximum_privacy_class: proto::PrivacyClass::SiteInternal as i32,
            status: proto::CapabilityStatus::Available as i32,
        });
    }
    Ok(sensors)
}

fn json_bytes(bytes: &[u8]) -> Result<Value, BootstrapError> {
    serde_json::from_slice(bytes).map_err(|_| invalid("authored source JSON"))
}
fn text<'a>(v: &'a Value, key: &'static str) -> Result<&'a str, BootstrapError> {
    v[key].as_str().ok_or(invalid(key))
}
fn number(v: &Value, key: &'static str) -> Result<f64, BootstrapError> {
    v[key]
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or(invalid(key))
}
fn integer(v: &Value, key: &'static str) -> Result<u64, BootstrapError> {
    v[key].as_u64().ok_or(invalid(key))
}
fn hash(v: &Value, key: &'static str) -> Result<Vec<u8>, BootstrapError> {
    let s = text(v, key)?;
    if s.len() != 64 || !s.is_ascii() {
        return Err(invalid(key));
    }
    s.as_bytes()
        .chunks_exact(2)
        .map(|p| {
            std::str::from_utf8(p)
                .ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok())
                .ok_or(invalid(key))
        })
        .collect()
}
fn id(bytes: &[u8]) -> Result<Uuid, BootstrapError> {
    Uuid::from_slice(bytes)
        .ok()
        .filter(|id| valid_id(*id))
        .ok_or(invalid("UUIDv7"))
}
fn invalid(reason: &'static str) -> BootstrapError {
    BootstrapError::InvalidInput(reason)
}
fn numeric(value: f64) -> ProtoValue {
    ProtoValue {
        kind: Some(Kind::NumberValue(value)),
    }
}
fn string(value: &str) -> ProtoValue {
    ProtoValue {
        kind: Some(Kind::StringValue(value.into())),
    }
}
