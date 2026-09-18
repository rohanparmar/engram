//! Bounded offline construction material; no generation, policy activation or effects.
use super::{
    invalid, BootstrapError, Deserialize, Message, PreparedRun, PrivateIdentity, STANDARD,
};
use base64::Engine as _;
use engram_core::{demo, proto, robot_manifest::ValidatedRobotManifest};
use engram_mission::TaskDefinition;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PrivateMaterial {
    schema_version: String,
    native_initialize: String,
    skills: Vec<String>,
    tasks: Vec<PrivateTask>,
    manifests: Vec<PrivateManifest>,
    goal_preimage: String,
    design_preimage: String,
    verification: String,
    catalogue: String,
    nominal: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateTask {
    task_name: String,
    resources: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateManifest {
    robot_name: String,
    manifest: String,
    artifact: String,
    declaration_preimage: String,
}

fn bytes(raw: &str) -> Result<Vec<u8>, BootstrapError> {
    if raw.is_empty() || raw.len() > 1_398_104 {
        return Err(invalid("installed material bound"));
    }
    let value = STANDARD
        .decode(raw)
        .map_err(|_| invalid("installed base64"))?;
    if STANDARD.encode(&value) != raw || value.len() > 1_048_576 {
        return Err(invalid("installed canonical base64"));
    }
    Ok(value)
}

fn message<M: Message + Default>(raw: &str) -> Result<M, BootstrapError> {
    let raw = bytes(raw)?;
    let value = M::decode(raw.as_slice()).map_err(|_| invalid("installed protobuf"))?;
    if value.encode_to_vec() != raw {
        return Err(invalid("installed exact protobuf"));
    }
    Ok(value)
}

pub(super) fn prepare(identity: PrivateIdentity) -> Result<PreparedRun, BootstrapError> {
    let input = identity
        .installed_material
        .as_ref()
        .ok_or(invalid("installed material required"))?;
    if input.schema_version != "engram.swarm-demo/installed-run-material.v1"
        || input.manifests.len() != 7
        || input.tasks.is_empty()
        || input.tasks.len() > 128
        || input.skills.is_empty()
        || input.skills.len() > 1024
    {
        return Err(invalid("installed material shape"));
    }
    let raw_native: demo::GatewayInitialize = message(&input.native_initialize)?;
    let profile = raw_native.execution_profile_version.as_str();
    let full = matches!(
        profile,
        "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7"
    );
    if input.skills.len() > 512 && !full {
        return Err(invalid("installed profile skill bound"));
    }
    if raw_native.scope.as_ref() != Some(&identity.scope())
        || raw_native.robots.len() != 7
        || (!full && profile != "engram.swarm-demo/execution-profile.v5")
    {
        return Err(invalid("installed native scope"));
    }
    let goal_preimage = bytes(&input.goal_preimage)?;
    let design_preimage = bytes(&input.design_preimage)?;
    let catalogue: demo::ConstructionPlanCatalogue = message(&input.catalogue)?;
    let nominal: demo::ConstructionPlanNominalInputs = message(&input.nominal)?;
    check_goal(&catalogue, &goal_preimage, &design_preimage)?;
    let mut manifests = Vec::new();
    let mut declaration_preimages = Vec::new();
    let mut seen = BTreeSet::new();
    for robot in &identity.robots {
        let declared = input
            .manifests
            .iter()
            .find(|m| m.robot_name == robot.name)
            .ok_or(invalid("installed manifest roster"))?;
        if !seen.insert(&declared.robot_name)
            || !raw_native.robots.iter().any(|r| {
                r.robot_name == robot.name
                    && r.robot_id == robot.robot_id.as_bytes()
                    && r.assignment_fence == 1
            })
        {
            return Err(invalid("installed native roster"));
        }
        let raw: proto::RobotManifest = message(&declared.manifest)?;
        manifests.push(super::ManifestInput {
            worker: demo::SimulationWorkerBinding {
                actor_id: robot.worker_actor_id.as_bytes().to_vec(),
                robot_id: robot.robot_id.as_bytes().to_vec(),
                sensor_actor_id: robot.sensor.actor_id.as_bytes().to_vec(),
            },
            manifest: ValidatedRobotManifest::try_from_proto(raw)
                .map_err(|_| invalid("installed manifest"))?,
            artifact: message(&declared.artifact)?,
            sensor_key: super::SigningKey::from_bytes(&robot.sensor.seed),
        });
        declaration_preimages.push(bytes(&declared.declaration_preimage)?);
    }
    let tasks = input
        .tasks
        .iter()
        .map(|t| TaskDefinition {
            task_name: t.task_name.clone(),
            resources: t.resources.clone(),
        })
        .collect::<Vec<_>>();
    let skills = input
        .skills
        .iter()
        .map(|s| message(s))
        .collect::<Result<Vec<_>, _>>()?;
    let verification = message(&input.verification)?;
    let native = crate::swarm::bootstrap::prepare_installed_native_initialize(
        &raw_native,
        &tasks,
        &skills,
        &manifests,
    )?;
    Ok(PreparedRun {
        runtime_generation: 1,
        identity,
        raw_native,
        native,
        manifests,
        tasks,
        skills,
        goal_preimage,
        design_preimage,
        verification,
        declaration_preimages,
        planning: Some((catalogue, nominal)),
    })
}

fn check_goal(
    catalogue: &demo::ConstructionPlanCatalogue,
    goal_preimage: &[u8],
    design_preimage: &[u8],
) -> Result<(), BootstrapError> {
    if catalogue.goal_sha256 != Sha256::digest(goal_preimage).as_slice()
        || catalogue.design_sha256 != Sha256::digest(design_preimage).as_slice()
        || super::hex(&catalogue.goal_sha256)
            != "af5f4b8acfd057ae400a10f231681ad2ec8ba89dac8a7854d49096b83bcabb55"
        || super::hex(&catalogue.design_sha256)
            != "f1a8edda6aca373e8a0587aab85b6e36572a456f91a5d7bf872b5504b9d3d764"
        || catalogue.tasks.len() != 34
        || catalogue.requirement_names.len() != 96
    {
        return Err(invalid("complete original construction goal"));
    }
    Ok(())
}
