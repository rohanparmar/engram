//! Trusted launcher input and actual native binding for the authored G1 task.
//! Private seeds are input only; neither decoding nor binding activates Cedar.

#[path = "launch_installed.rs"]
mod installed;
#[path = "launch_runtime.rs"]
mod runtime;
pub use runtime::serve_json;

use std::collections::BTreeSet;
use std::path::PathBuf;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::SigningKey;
use engram_core::demo;
use engram_mission::{valid_id, valid_name};
use prost::Message;
use prost_types::Timestamp;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::authored_g1::{authored_c1_from_tuple, AuthoredTuple, G1_TUPLE};
use super::bootstrap::{
    prepare_native_initialize, BootstrapError, BootstrapSourceInput, G1BootstrapCandidate,
    G1BootstrapInput, InstalledMissionInput, ManifestInput, SignerInput,
};
use super::gateway::{GatewayBinding, GatewayClient, GatewayCredentials};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateSigner {
    actor_id: Uuid,
    seed: [u8; 32],
}

impl PrivateSigner {
    fn signer(&self) -> SignerInput {
        SignerInput {
            actor_id: self.actor_id,
            signing_key: SigningKey::from_bytes(&self.seed),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateRobot {
    name: String,
    robot_id: Uuid,
    worker_actor_id: Uuid,
    sensor: PrivateSigner,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum NativeVariant {
    #[default]
    G1,
    ConstructionV1,
    ConstructionFull,
}

impl NativeVariant {
    fn inputs(self) -> AuthoredTuple {
        match self {
            Self::G1 | Self::ConstructionFull => G1_TUPLE,
            Self::ConstructionV1 => AuthoredTuple {
                profile: include_bytes!(
                    "../../../../services/inspector-api/fixtures/swarm/physics/construction-v1/profile.json"
                ),
                visuals: include_bytes!(
                    "../../../../services/inspector-api/fixtures/swarm/assets/construction-worksite-v1/native-visuals.json"
                ),
                mission: include_bytes!(
                    "../../../../services/inspector-api/fixtures/swarm/missions/construction-c1-navigate-v1.json"
                ),
                static_scene: include_bytes!(
                    "../../../../services/inspector-api/fixtures/swarm/assets/construction-worksite-v1/scene.xml"
                ),
            },
        }
    }
}

/// No Serialize or Debug: seeds never become a public launch artifact.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateIdentity {
    schema_version: String,
    #[serde(default)]
    native_variant: NativeVariant,
    installed_material: Option<installed::PrivateMaterial>,
    tenant_id: Uuid,
    site_id: Uuid,
    mission_id: Uuid,
    run_id: Uuid,
    purpose: String,
    operator_actor_id: Uuid,
    supervisor_actor_id: Uuid,
    source: PrivateSigner,
    driver: PrivateSigner,
    verifier: PrivateSigner,
    procedure_id: Uuid,
    authority_grant_id: Uuid,
    not_before: i64,
    not_after: i64,
    robots: Vec<PrivateRobot>,
}

impl PrivateIdentity {
    fn validate(&self) -> Result<(), BootstrapError> {
        let mut ids = vec![
            self.tenant_id,
            self.site_id,
            self.mission_id,
            self.run_id,
            self.operator_actor_id,
            self.supervisor_actor_id,
            self.source.actor_id,
            self.driver.actor_id,
            self.verifier.actor_id,
            self.procedure_id,
            self.authority_grant_id,
        ];
        for robot in &self.robots {
            ids.extend([robot.robot_id, robot.worker_actor_id, robot.sensor.actor_id]);
        }
        if self.schema_version != "engram.swarm-demo/private-run.v1"
            || !valid_name(&self.purpose)
            || self.robots.len() != 7
            || ids.iter().any(|id| !valid_id(*id))
            || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
            || self.not_before < 0
            || self.not_after <= self.not_before
            || self.not_after - self.not_before > 86_400
        {
            return Err(invalid("private run identity"));
        }
        Ok(())
    }

    fn scope(&self) -> demo::Scope {
        demo::Scope {
            tenant_id: self.tenant_id.as_bytes().to_vec(),
            site_id: self.site_id.as_bytes().to_vec(),
            mission_id: self.mission_id.as_bytes().to_vec(),
            run_id: self.run_id.as_bytes().to_vec(),
            purpose: self.purpose.clone(),
        }
    }
}

/// Exact pre-boot native bytes plus retained identity, with no invented boot.
pub struct PreparedRun {
    runtime_generation: u64,
    identity: PrivateIdentity,
    raw_native: demo::GatewayInitialize,
    native: demo::GatewayInitialize,
    tasks: Vec<engram_mission::TaskDefinition>,
    skills: Vec<demo::SimulationSkillBinding>,
    goal_preimage: Vec<u8>,
    design_preimage: Vec<u8>,
    verification: demo::SimulationVerificationProfile,
    declaration_preimages: Vec<Vec<u8>>,
    planning: Option<(
        demo::ConstructionPlanCatalogue,
        demo::ConstructionPlanNominalInputs,
    )>,
    manifests: Vec<ManifestInput>,
}

impl PreparedRun {
    /// Decode the bounded private launcher input and prepare the authored world.
    /// The caller retains the exact input before starting any owned process.
    ///
    /// # Errors
    /// Unknown/duplicate fields, invalid identities, changed declarations or
    /// unsupported validity intervals refuse without opening any dependency.
    pub fn decode(bytes: &[u8]) -> Result<Self, BootstrapError> {
        if bytes.is_empty() || bytes.len() > 2_097_152 {
            return Err(invalid("private input size"));
        }
        let identity: PrivateIdentity =
            serde_json::from_slice(bytes).map_err(|_| invalid("private input encoding"))?;
        if identity.installed_material.is_none() && bytes.len() > 65_536 {
            return Err(invalid("legacy private input size"));
        }
        Self::prepare(identity)
    }

    fn prepare(identity: PrivateIdentity) -> Result<Self, BootstrapError> {
        identity.validate()?;
        if identity.installed_material.is_some()
            != (identity.native_variant == NativeVariant::ConstructionFull)
        {
            return Err(invalid("explicit installed variant required"));
        }
        if identity.installed_material.is_some() {
            return installed::prepare(identity);
        }
        let inputs = identity.native_variant.inputs();
        let visuals: Value =
            serde_json::from_slice(inputs.visuals).map_err(|_| invalid("authored visuals"))?;
        let mission: Value =
            serde_json::from_slice(inputs.mission).map_err(|_| invalid("authored mission"))?;
        let raw_native = demo::GatewayInitialize {
            execution_profile_version: String::new(),
            scope: Some(identity.scope()),
            run_epoch: 1,
            scene_sha256: hash(&mission, "imported_scene_sha256")?,
            source_profile_sha256: hash(&visuals, "source_profile_sha256")?,
            model_sha256: hash(&visuals, "source_model_sha256")?,
            static_scene_sha256: hash(&visuals, "source_static_recipe_sha256")?,
            static_scene_mjcf: inputs.static_scene.to_vec(),
            coordinator_generation: 1,
            policy_epoch: 1,
            max_lease_duration_ns: 10_000_000_000,
            robots: identity
                .robots
                .iter()
                .map(|robot| demo::GatewayRobotBinding {
                    robot_id: robot.robot_id.as_bytes().to_vec(),
                    robot_name: robot.name.clone(),
                    assignment_fence: 1,
                })
                .collect(),
            skills: vec![],
            mechanisms_profile_sha256: vec![],
        };
        let workers = identity
            .robots
            .iter()
            .map(|robot| demo::SimulationWorkerBinding {
                actor_id: robot.worker_actor_id.as_bytes().to_vec(),
                robot_id: robot.robot_id.as_bytes().to_vec(),
                sensor_actor_id: robot.sensor.actor_id.as_bytes().to_vec(),
            })
            .collect::<Vec<_>>();
        let mut material = authored_c1_from_tuple(
            &raw_native,
            &workers,
            identity.procedure_id,
            Timestamp {
                seconds: identity.not_before,
                nanos: 0,
            },
            inputs,
        )?;
        let manifests = std::mem::take(&mut material.manifests)
            .into_iter()
            .zip(workers)
            .zip(&identity.robots)
            .map(|(((manifest, artifact), worker), robot)| ManifestInput {
                worker,
                manifest,
                artifact,
                sensor_key: SigningKey::from_bytes(&robot.sensor.seed),
            })
            .collect::<Vec<_>>();
        let native =
            prepare_native_initialize(&raw_native, &material.task, &material.skill, &manifests)?;
        Ok(Self {
            runtime_generation: 1,
            identity,
            raw_native,
            native,
            tasks: vec![material.task],
            skills: vec![material.skill],
            goal_preimage: material.goal_preimage,
            design_preimage: include_bytes!(
                "../../../../services/inspector-api/fixtures/swarm/cad/design-v1/export/manifest.json"
            )
            .to_vec(),
            verification: material.verification,
            declaration_preimages: material.declaration_preimages,
            planning: None,
            manifests,
        })
    }

    #[must_use]
    pub fn native_initialize(&self) -> &demo::GatewayInitialize {
        &self.native
    }

    /// Authenticate the already initialized native process before building its
    /// final candidate. This samples one real robot and preserves native bytes.
    ///
    /// # Errors
    /// Failed authentication, wrong configuration/run, unavailable native
    /// status or invalid candidate material refuses. This activates no policy.
    pub async fn bind(
        &self,
        driver: &GatewayCredentials,
    ) -> Result<G1BootstrapCandidate, BootstrapError> {
        let (mut client, hello) = GatewayClient::connect(driver)
            .await
            .map_err(|_| invalid("native authentication"))?;
        let boot = Uuid::from_slice(client.boot_id()).map_err(|_| invalid("native boot"))?;
        let digest: [u8; 32] = Sha256::digest(self.native.encode_to_vec()).into();
        if !hello.initialized || hello.configuration_sha256 != digest {
            return Err(invalid("native configuration"));
        }
        client
            .sample_session(
                &GatewayBinding {
                    boot_id: boot,
                    scope: self.identity.scope(),
                    run_epoch: 1,
                    configuration_sha256: digest,
                    dt_numerator: 1,
                    dt_denominator: 500,
                },
                self.identity.robots[0].robot_id,
            )
            .await
            .map_err(|_| invalid("native observation"))?;
        let input = G1BootstrapInput {
            native: self.raw_native.clone(),
            boot_id: boot,
            operator_actor_id: self.identity.operator_actor_id,
            supervisor_actor_id: self.identity.supervisor_actor_id,
            source: self.identity.source.signer(),
            driver: self.identity.driver.signer(),
            verifier: self.identity.verifier.signer(),
            robots: self
                .manifests
                .iter()
                .map(|m| ManifestInput {
                    worker: m.worker.clone(),
                    manifest: m.manifest.clone(),
                    artifact: m.artifact.clone(),
                    sensor_key: m.sensor_key.clone(),
                })
                .collect(),
            goal_preimage: self.goal_preimage.clone(),
            design_preimage: self.design_preimage.clone(),
            task: self.tasks[0].clone(),
            skill: self.skills[0].clone(),
            verification: self.verification.clone(),
            authority_grant_id: self.identity.authority_grant_id,
            not_before: Timestamp {
                seconds: self.identity.not_before,
                nanos: 0,
            },
            not_after: Timestamp {
                seconds: self.identity.not_after,
                nanos: 0,
            },
        };
        let candidate = if let Some((catalogue, nominal)) = &self.planning {
            G1BootstrapCandidate::build_installed(&InstalledMissionInput {
                source: BootstrapSourceInput::from(&input),
                tasks: self.tasks.clone(),
                skills: self.skills.clone(),
                verification: self.verification.clone(),
            })?
            .with_installed_plan(catalogue.clone(), nominal.clone())?
        } else {
            G1BootstrapCandidate::build(&input)?
        };
        if candidate.native_initialize() != &self.native {
            return Err(invalid("changed native preparation"));
        }
        Ok(candidate)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateGateway {
    socket_path: PathBuf,
    credential_name: String,
    secret: [u8; 32],
    peer_uid: u32,
}

impl PrivateGateway {
    fn credentials(&self) -> GatewayCredentials {
        GatewayCredentials {
            socket_path: self.socket_path.clone(),
            credential_name: self.credential_name.clone(),
            secret: self.secret,
            peer_uid: self.peer_uid,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindInput {
    identity: PrivateIdentity,
    driver: PrivateGateway,
}

/// CLI seam: input is private, output contains only prepared native material.
///
/// # Errors
/// Invalid retained input refuses before any native or database operation.
pub fn prepare_json(bytes: &[u8]) -> Result<Vec<u8>, BootstrapError> {
    let prepared = PreparedRun::decode(bytes)?;
    let native = prepared.native_initialize().encode_to_vec();
    serde_json::to_vec(&json!({
        "schema_version": "engram.swarm-demo/prepared-run.v1",
        "native_initialize": STANDARD.encode(&native),
        "configuration_sha256": hex(&Sha256::digest(&native)),
        "mission_id": prepared.identity.mission_id,
        "run_id": prepared.identity.run_id,
    }))
    .map_err(|_| invalid("public preparation encoding"))
}

/// CLI seam: authenticate the real boot and emit the concrete public candidate.
/// This calls no provisioning, policy activation, assignment or model.
///
/// # Errors
/// Invalid private input, unavailable native binding or candidate mismatch refuses.
pub async fn bind_json(bytes: &[u8]) -> Result<Vec<u8>, BootstrapError> {
    if bytes.is_empty() || bytes.len() > 2_097_152 {
        return Err(invalid("private input size"));
    }
    let input: BindInput =
        serde_json::from_slice(bytes).map_err(|_| invalid("private binding encoding"))?;
    if input.identity.installed_material.is_none() && bytes.len() > 65_536 {
        return Err(invalid("legacy private input size"));
    }
    let prepared = PreparedRun::prepare(input.identity)?;
    let candidate = prepared.bind(&input.driver.credentials()).await?;
    let policy = candidate.policy_candidate().encode_to_vec();
    serde_json::to_vec(&json!({
        "schema_version": "engram.swarm-demo/bound-candidate.v1",
        "mission_id": prepared.identity.mission_id,
        "run_id": prepared.identity.run_id,
        "gateway_boot_id": hex(&candidate.execution_profile().gateway_boot_id),
        "candidate_sha256": hex(&candidate.candidate_sha256()),
        "configuration_sha256": hex(&Sha256::digest(candidate.native_initialize().encode_to_vec())),
        "execution_profile": STANDARD.encode(candidate.execution_profile().encode_to_vec()),
        "cedar_policy_candidate": STANDARD.encode(&policy),
        "cedar_policy_sha256": hex(&Sha256::digest(&policy)),
        "source_policy_candidate": STANDARD.encode(candidate.source_policy().exact_bytes()),
        "manifest_declarations": candidate.manifests().map(|(manifest,_)| STANDARD.encode(manifest.as_proto().encode_to_vec())).collect::<Vec<_>>(),
        "declaration_preimages": prepared.declaration_preimages.iter().map(|bytes| STANDARD.encode(bytes)).collect::<Vec<_>>(),
        "policy_activated": false,
        "model_calls": 0,
    })).map_err(|_| invalid("public candidate encoding"))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, value| {
            write!(text, "{value:02x}").expect("String formatting cannot fail");
            text
        })
}

fn hash(document: &Value, field: &str) -> Result<Vec<u8>, BootstrapError> {
    let text = document[field].as_str().ok_or(invalid("authored hash"))?;
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("authored hash"));
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            u8::from_str_radix(
                std::str::from_utf8(pair).map_err(|_| invalid("authored hash"))?,
                16,
            )
            .map_err(|_| invalid("authored hash"))
        })
        .collect()
}

fn invalid(reason: &'static str) -> BootstrapError {
    BootstrapError::InvalidInput(reason)
}
