//! Pure, retained-input bootstrap material for one local candidate G1 mission.
//!
//! This is not released source policy, manifest integrity verification, Cedar
//! activation, assignment, or dispatch. The launcher retains private inputs;
//! rebuilding never invents new identities or signing keys.

use std::collections::BTreeSet;
use std::fmt::{Display, Formatter, Write as _};

use ed25519_dalek::SigningKey;
use engram_core::{
    demo, proto, robot_manifest::ValidatedRobotManifest, signature::KeyValidity,
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_hub::mission::{
    validate_simulation_cedar_policy, validate_simulation_execution_profile,
    SIMULATION_CEDAR_SCHEMA,
};
use engram_mission::{
    valid_id, valid_name, MissionDefinition, MissionError, MissionSnapshot, Scope, TaskDefinition,
};
use prost::Message;
use prost_types::Timestamp;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[path = "bootstrap_postgres.rs"]
mod postgres;
pub use postgres::ProvisionedMission;

/// Trusted launcher material. Deliberately neither serializable nor printable.
#[derive(Clone)]
pub struct SignerInput {
    pub actor_id: Uuid,
    pub signing_key: SigningKey,
}

/// Supplied, already validated declaration, with separate local provenance.
/// `artifact.content_hash` is the local known-field storage SHA-256. It never
/// certifies the manifest's opaque declared hash or an undefined signature.
#[derive(Clone)]
pub struct ManifestInput {
    pub worker: demo::SimulationWorkerBinding,
    pub manifest: ValidatedRobotManifest,
    pub artifact: proto::ArtifactVersion,
    pub sensor_key: SigningKey,
}

/// Existing canonical messages plus private input-only material for one C1 task.
/// The launcher must retain these exact IDs, keys, bytes and validity interval.
pub struct G1BootstrapInput {
    /// Imported native configuration; `skills` must initially be empty.
    pub native: demo::GatewayInitialize,
    pub boot_id: Uuid,
    pub operator_actor_id: Uuid,
    pub supervisor_actor_id: Uuid,
    pub source: SignerInput,
    pub driver: SignerInput,
    pub verifier: SignerInput,
    pub robots: Vec<ManifestInput>,
    pub goal_preimage: Vec<u8>,
    pub design_preimage: Vec<u8>,
    pub task: TaskDefinition,
    /// Exact Procedure/request/pose/bounds. Derived digest/manifest fields empty.
    pub skill: demo::SimulationSkillBinding,
    /// Includes the caller's retained verifier-profile artifact identity.
    pub verification: demo::SimulationVerificationProfile,
    pub authority_grant_id: Uuid,
    pub not_before: Timestamp,
    pub not_after: Timestamp,
}

/// Retained source identities and imported native material shared by launchers.
/// This contains no task plan, policy approval or model-provided declaration.
pub struct BootstrapSourceInput {
    pub native: demo::GatewayInitialize,
    pub boot_id: Uuid,
    pub operator_actor_id: Uuid,
    pub supervisor_actor_id: Uuid,
    pub source: SignerInput,
    pub driver: SignerInput,
    pub verifier: SignerInput,
    pub robots: Vec<ManifestInput>,
    pub goal_preimage: Vec<u8>,
    pub design_preimage: Vec<u8>,
    pub authority_grant_id: Uuid,
    pub not_before: Timestamp,
    pub not_after: Timestamp,
}

impl From<&G1BootstrapInput> for BootstrapSourceInput {
    fn from(input: &G1BootstrapInput) -> Self {
        Self {
            native: input.native.clone(),
            boot_id: input.boot_id,
            operator_actor_id: input.operator_actor_id,
            supervisor_actor_id: input.supervisor_actor_id,
            source: input.source.clone(),
            driver: input.driver.clone(),
            verifier: input.verifier.clone(),
            robots: input.robots.clone(),
            goal_preimage: input.goal_preimage.clone(),
            design_preimage: input.design_preimage.clone(),
            authority_grant_id: input.authority_grant_id,
            not_before: input.not_before,
            not_after: input.not_after,
        }
    }
}

/// Trusted installed task effects; the model may only propose their named use.
/// Task verification here is operational evidence, not independent final CAD acceptance.
pub struct InstalledMissionInput {
    pub source: BootstrapSourceInput,
    pub tasks: Vec<TaskDefinition>,
    pub skills: Vec<demo::SimulationSkillBinding>,
    pub verification: demo::SimulationVerificationProfile,
}

#[path = "bootstrap_fleet.rs"]
mod fleet;
pub use fleet::prepare_installed_native_initialize;

#[derive(Debug)]
pub enum BootstrapError {
    InvalidInput(&'static str),
    Mission(MissionError),
    Registry(engram_hub::robots::RobotRegistryError),
    Database,
}
impl Display for BootstrapError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(reason) => write!(f, "invalid bootstrap input: {reason}"),
            Self::Mission(error) => Display::fmt(error, f),
            Self::Registry(error) => Display::fmt(error, f),
            Self::Database => f.write_str("bootstrap database operation failed"),
        }
    }
}
impl std::error::Error for BootstrapError {}
impl From<MissionError> for BootstrapError {
    fn from(value: MissionError) -> Self {
        Self::Mission(value)
    }
}
impl From<engram_hub::robots::RobotRegistryError> for BootstrapError {
    fn from(value: engram_hub::robots::RobotRegistryError) -> Self {
        Self::Registry(value)
    }
}
impl From<tokio_postgres::Error> for BootstrapError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

/// Validated immutable public candidates with only the owner's private signer.
/// Read-only access prevents candidate bytes changing after their validation.
pub struct G1BootstrapCandidate {
    definition: MissionDefinition,
    profile: demo::SimulationExecutionProfile,
    native: demo::GatewayInitialize,
    policy: demo::SimulationCedarPolicy,
    source_policy: SourceAdmissionPolicySnapshot,
    manifests: Vec<(ValidatedRobotManifest, proto::ArtifactVersion)>,
    source_actor_id: Uuid,
    signing_key: SigningKey,
    validity: KeyValidity,
    planning: Option<(
        demo::ConstructionPlanCatalogue,
        demo::ConstructionPlanNominalInputs,
    )>,
}

impl G1BootstrapCandidate {
    /// Build only data, without opening a database or activating a policy.
    ///
    /// # Errors
    /// Rejects mismatched identities, declarations, bounds and native mappings.
    pub fn build(input: &G1BootstrapInput) -> Result<Self, BootstrapError> {
        let source = BootstrapSourceInput::from(input);
        validate_inputs(&source)?;
        let native =
            prepare_native_initialize(&input.native, &input.task, &input.skill, &input.robots)?;
        Self::from_prepared(
            &source,
            native,
            vec![input.task.clone()],
            &input.verification,
            false,
        )
    }

    fn from_prepared(
        input: &BootstrapSourceInput,
        native: demo::GatewayInitialize,
        tasks: Vec<TaskDefinition>,
        verification: &demo::SimulationVerificationProfile,
        installed: bool,
    ) -> Result<Self, BootstrapError> {
        let scope = scope(input.native.scope.as_ref().ok_or(invalid("scope"))?)?;
        let rule = &native.skills[0];
        let profile = demo::SimulationExecutionProfile {
            schema_version: if installed {
                native.execution_profile_version.clone()
            } else {
                "engram.swarm-demo/execution-profile.v1".into()
            },
            scene_sha256: input.native.scene_sha256.clone(),
            physics_profile_sha256: input.native.source_profile_sha256.clone(),
            driver_actor_id: input.driver.actor_id.as_bytes().to_vec(),
            verifier_actor_id: input.verifier.actor_id.as_bytes().to_vec(),
            gateway_boot_id: input.boot_id.as_bytes().to_vec(),
            run_epoch: input.native.run_epoch,
            authority_grant_id: input.authority_grant_id.as_bytes().to_vec(),
            authority_epoch: 1,
            max_lease_duration_ns: input.native.max_lease_duration_ns,
            workers: input.robots.iter().map(|r| r.worker.clone()).collect(),
            skills: native
                .skills
                .iter()
                .map(|rule| rule.binding.clone().ok_or(invalid("prepared binding")))
                .collect::<Result<_, _>>()?,
            verification: Some(verification.clone()),
        };
        validate_simulation_execution_profile(&profile)?;
        let definition = MissionDefinition {
            scope,
            goal_sha256: Sha256::digest(&input.goal_preimage).into(),
            design_sha256: Sha256::digest(&input.design_preimage).into(),
            scene_sha256: hash32(&input.native.scene_sha256)?,
            profile_sha256: hash32(&input.native.source_profile_sha256)?,
            operator_actor_id: input.operator_actor_id,
            supervisor_actor_id: input.supervisor_actor_id,
            tasks,
            robot_ids: input
                .robots
                .iter()
                .map(|r| id(&r.worker.robot_id))
                .collect::<Result<_, _>>()?,
        };
        MissionSnapshot::create(definition.clone())?;
        let policy = if installed {
            fleet::candidate_policy(&definition, &profile, &native)?
        } else {
            candidate_policy(&definition, &profile, &rule.resources)?
        };
        validate_simulation_cedar_policy(&policy)?;
        Ok(Self {
            definition,
            profile,
            native,
            policy,
            source_policy: source_policy(input)?,
            manifests: input
                .robots
                .iter()
                .map(|r| (r.manifest.clone(), r.artifact.clone()))
                .collect(),
            source_actor_id: input.source.actor_id,
            signing_key: input.source.signing_key.clone(),
            validity: validity(input)?,
            planning: None,
        })
    }

    #[must_use]
    pub fn definition(&self) -> &MissionDefinition {
        &self.definition
    }
    #[must_use]
    pub fn execution_profile(&self) -> &demo::SimulationExecutionProfile {
        &self.profile
    }
    #[must_use]
    pub fn native_initialize(&self) -> &demo::GatewayInitialize {
        &self.native
    }
    /// Candidate bytes. Human approval and activation are separate obligations;
    /// this accessor makes no claim about a previously provisioned mission.
    #[must_use]
    pub fn policy_candidate(&self) -> &demo::SimulationCedarPolicy {
        &self.policy
    }
    #[must_use]
    pub fn source_policy(&self) -> &SourceAdmissionPolicySnapshot {
        &self.source_policy
    }
    /// Local setup identity, retained in the existing immutable operation key.
    /// This is not a protocol signature, manifest integrity or policy approval.
    /// Preimage: the domain below, then each field as unsigned little-endian
    /// u64 byte length followed by exact bytes, in this stated order. Manifest
    /// pairs preserve the supplied roster order. Existing protobuf identities
    /// remain independently meaningful and are never replaced by this digest.
    #[must_use]
    pub fn candidate_sha256(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"engram.swarm-demo/bootstrap-candidate.v1\0");
        let mut field = |bytes: &[u8]| {
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        };
        field(&self.definition.goal_sha256);
        field(&self.definition.design_sha256);
        field(self.definition.operator_actor_id.as_bytes());
        field(self.definition.supervisor_actor_id.as_bytes());
        field(&self.native.encode_to_vec());
        field(&self.profile.encode_to_vec());
        field(&self.policy.encode_to_vec());
        field(self.source_policy.exact_bytes());
        for (manifest, artifact) in &self.manifests {
            field(&manifest.storage_bytes());
            field(&artifact.encode_to_vec());
        }
        if let Some((catalogue, nominal)) = &self.planning {
            field(b"engram.swarm-demo/installed-plan.v1");
            field(&catalogue.encode_to_vec());
            field(&nominal.encode_to_vec());
        }
        hash.finalize().into()
    }
    pub fn manifests(
        &self,
    ) -> impl Iterator<Item = (&ValidatedRobotManifest, &proto::ArtifactVersion)> {
        self.manifests
            .iter()
            .map(|(manifest, artifact)| (manifest, artifact))
    }
}

/// Prepare the exact native configuration before a host exists. No boot ID or
/// private signer is used. Final candidate construction repeats this same pure
/// operation after the launcher obtains an authenticated real gateway boot.
/// Native initialization and the final owner profile retain their own validators.
///
/// # Errors
/// Rejects a populated configuration, mismatched C1 binding/provenance or bounds.
pub fn prepare_native_initialize(
    native: &demo::GatewayInitialize,
    task: &TaskDefinition,
    skill: &demo::SimulationSkillBinding,
    manifests: &[ManifestInput],
) -> Result<demo::GatewayInitialize, BootstrapError> {
    if !native.skills.is_empty()
        || !skill.procedure_sha256.is_empty()
        || !skill.binding_sha256.is_empty()
        || !skill.manifest_sha256.is_empty()
        || !skill.manifest_version.is_empty()
        || skill.manifest_activation_generation != 0
        || native.max_lease_duration_ns == 0
        || native.max_lease_duration_ns > 10_000_000_000
        || skill.max_duration_ticks == 0
        || skill
            .max_duration_ticks
            .checked_mul(2_000_000)
            .is_none_or(|n| n > native.max_lease_duration_ns)
        || !skill.max_speed_m_s.is_finite()
        || skill.max_speed_m_s <= 0.0
        || skill.max_speed_m_s > 1.0
    {
        return Err(invalid("fresh native skill bounds"));
    }
    let c1 = native
        .robots
        .iter()
        .find(|r| r.robot_name == "C1")
        .ok_or(invalid("C1"))?;
    if skill.robot_id != c1.robot_id || skill.task_name != task.task_name {
        return Err(invalid("C1 task binding"));
    }
    let manifest = manifests
        .iter()
        .find(|r| r.worker.robot_id == c1.robot_id)
        .ok_or(invalid("C1 manifest"))?;
    let mut binding = skill.clone();
    let procedure = binding.procedure.as_ref().ok_or(invalid("Procedure"))?;
    let (skill, zone) = skill_zone(binding.request.as_ref().ok_or(invalid("skill request"))?)?;
    let supported = manifest.manifest.capabilities().skills().iter().any(|c| {
        c.skill_name == skill
            && c.status == proto::CapabilityStatus::Available as i32
            && c.adapter_id == engram_decision::swarm::ADAPTER_ID
            && c.versions.iter().any(|v| v == &procedure.version)
            && c.procedure_ids.contains(&procedure.procedure_id)
    });
    if !supported || !task.resources.contains(&format!("zone.{zone}")) {
        return Err(invalid("manifest skill or task zone"));
    }
    binding.procedure_sha256 = digest(procedure).to_vec();
    binding.manifest_version = manifest.manifest.identity().manifest_version().into();
    binding.manifest_activation_generation = 1;
    binding.manifest_sha256 = manifest.manifest.identity().storage_digest().to_vec();
    binding.binding_sha256 = digest(&binding).to_vec();

    if manifest.artifact.content_hash != manifest.manifest.identity().storage_digest()
        || manifest.manifest.identity().robot_id().into_bytes() != *id(&c1.robot_id)?.as_bytes()
        || !has_public_sensors(&manifest.manifest, "C1")
    {
        return Err(invalid("C1 manifest provenance"));
    }
    let mut resources = task.resources.clone();
    resources.extend([
        format!("task.{}", task.task_name),
        format!("robot.{}", id(&c1.robot_id)?),
    ]);
    resources.sort();
    resources.dedup();
    let mut prepared = native.clone();
    prepared.skills.push(demo::GatewaySkillBinding {
        binding: Some(binding),
        resources,
    });
    if prepared.encoded_len() > 1_048_576 {
        return Err(invalid("native configuration budget"));
    }
    Ok(prepared)
}

fn validate_inputs(input: &BootstrapSourceInput) -> Result<(), BootstrapError> {
    let n = &input.native;
    if n.coordinator_generation != 1
        || n.policy_epoch != 1
        || n.run_epoch == 0
        || !n.skills.is_empty()
        || n.robots.len() != 7
        || input.robots.len() != 7
        || n.static_scene_mjcf.is_empty()
        || n.static_scene_mjcf.len() > 1_048_576
        || input.goal_preimage.is_empty()
        || input.goal_preimage.len() > 16_384
        || input.design_preimage.is_empty()
        || input.design_preimage.len() > 1_048_576
    {
        return Err(invalid("fresh bounded candidate"));
    }
    for hash in [
        &n.scene_sha256,
        &n.source_profile_sha256,
        &n.model_sha256,
        &n.static_scene_sha256,
    ] {
        hash32(hash)?;
    }
    validity(input)?;
    let names: BTreeSet<_> = n.robots.iter().map(|r| r.robot_name.as_str()).collect();
    if names != BTreeSet::from(["C1", "C2", "C3", "A1", "L1", "I1", "S1"]) {
        return Err(invalid("native roster"));
    }
    let mut ids = BTreeSet::new();
    for value in [
        input.operator_actor_id,
        input.supervisor_actor_id,
        input.source.actor_id,
        input.driver.actor_id,
        input.verifier.actor_id,
        input.boot_id,
        input.authority_grant_id,
    ] {
        if !valid_id(value) || !ids.insert(value) {
            return Err(invalid("distinct UUIDv7 identities"));
        }
    }
    let mut keys = BTreeSet::new();
    for key in [
        &input.source.signing_key,
        &input.driver.signing_key,
        &input.verifier.signing_key,
    ] {
        if !keys.insert(key.verifying_key().to_bytes()) {
            return Err(invalid("distinct source keys"));
        }
    }
    let mut mapped = BTreeSet::new();
    for robot in &input.robots {
        let robot_id = id(&robot.worker.robot_id)?;
        for value in [
            robot_id,
            id(&robot.worker.actor_id)?,
            id(&robot.worker.sensor_actor_id)?,
        ] {
            if !ids.insert(value) {
                return Err(invalid("distinct roster identities"));
            }
        }
        if !keys.insert(robot.sensor_key.verifying_key().to_bytes()) {
            return Err(invalid("distinct sensor keys"));
        }
        let native = n
            .robots
            .iter()
            .find(|r| r.robot_id == robot.worker.robot_id)
            .ok_or(invalid("native robot mapping"))?;
        if !mapped.insert(native.robot_name.as_str())
            || native.assignment_fence != 1
            || robot.manifest.identity().robot_id().into_bytes() != *robot_id.as_bytes()
            || robot.artifact.content_hash != robot.manifest.identity().storage_digest()
            || !valid_name(&robot.artifact.name)
            || !valid_name(&robot.artifact.version)
        {
            return Err(invalid("supplied manifest provenance"));
        }
        if !has_public_sensors(&robot.manifest, &native.robot_name) {
            return Err(invalid("exact active sensor binding"));
        }
    }
    Ok(())
}

fn has_public_sensors(manifest: &ValidatedRobotManifest, robot_name: &str) -> bool {
    [
        ("odometry", "odometry"),
        ("proximity.front-left", "proximity"),
        ("proximity.front", "proximity"),
        ("proximity.front-right", "proximity"),
    ]
    .into_iter()
    .all(|(suffix, modality)| {
        let name = format!("{robot_name}.{suffix}");
        manifest.capabilities().sensors().iter().any(|sensor| {
            sensor.capability_id == name
                && sensor.modality == modality
                && sensor.status == proto::CapabilityStatus::Available as i32
        })
    })
}

fn source_policy(
    input: &BootstrapSourceInput,
) -> Result<SourceAdmissionPolicySnapshot, BootstrapError> {
    let scope = input.native.scope.as_ref().ok_or(invalid("scope"))?;
    let source = |actor: Uuid, key: &SigningKey, types: Vec<&str>, robot: Option<&[u8]>| {
        let mut value = json!({"tenant_id":hex(&scope.tenant_id),"site_id":hex(&scope.site_id),"source_actor_id":hex(actor.as_bytes()),"allowed_event_types":types,"keys":[{"public_key":hex(&key.verifying_key().to_bytes()),"not_before":{"seconds":input.not_before.seconds,"nanos":input.not_before.nanos},"not_after":{"seconds":input.not_after.seconds,"nanos":input.not_after.nanos},"lifecycle":"ACTIVE"}]});
        if let Some(robot) = robot {
            value["robot_id"] = json!(hex(robot));
        }
        value
    };
    let mut sources = vec![
        source(
            input.source.actor_id,
            &input.source.signing_key,
            if matches!(
                input.native.execution_profile_version.as_str(),
                "engram.swarm-demo/execution-profile.v5"
                    | "engram.swarm-demo/execution-profile.v6"
                    | "engram.swarm-demo/execution-profile.v7"
            ) {
                vec![
                    "engram.action.outcome.recorded",
                    "engram.swarm.execution.changed",
                    "engram.swarm.mission.changed",
                    "engram.swarm.plan.changed",
                ]
            } else {
                vec![
                    "engram.action.outcome.recorded",
                    "engram.swarm.execution.changed",
                    "engram.swarm.mission.changed",
                ]
            },
            None,
        ),
        source(
            input.driver.actor_id,
            &input.driver.signing_key,
            vec!["engram.swarm.adapter.reported"],
            None,
        ),
        source(
            input.verifier.actor_id,
            &input.verifier.signing_key,
            vec!["engram.swarm.verification.recorded"],
            None,
        ),
    ];
    for robot in &input.robots {
        sources.push(source(
            id(&robot.worker.sensor_actor_id)?,
            &robot.sensor_key,
            vec!["engram.swarm.robot.observed"],
            Some(&robot.worker.robot_id),
        ));
    }
    sources.sort_by(|a, b| {
        a["source_actor_id"]
            .as_str()
            .cmp(&b["source_actor_id"].as_str())
    });
    let policy = json!({"profile":"engram.event-source-admission/draft-m1-002-v1","status":"draft-candidate-not-approved","policy_epoch":1,"integrity_profile":"engram.event-integrity/draft-m1-002-v1","integrity_profile_sha256":hex(&Sha256::digest(include_bytes!("../../../../config/event-integrity/draft-m1-002-profile.json"))),"effective_at":{"seconds":input.not_before.seconds,"nanos":input.not_before.nanos},"sources":sources});
    SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&policy)
            .map_err(|_| invalid("source JSON"))?
            .into_boxed_slice(),
    )
    .map_err(|_| invalid("source policy"))
}

fn candidate_policy(
    definition: &MissionDefinition,
    profile: &demo::SimulationExecutionProfile,
    resources: &[String],
) -> Result<demo::SimulationCedarPolicy, BootstrapError> {
    let binding = &profile.skills[0];
    let procedure = binding.procedure.as_ref().ok_or(invalid("Procedure"))?;
    let (skill, zone) = skill_zone(binding.request.as_ref().ok_or(invalid("skill"))?)?;
    let worker = profile
        .workers
        .iter()
        .find(|w| w.robot_id == binding.robot_id)
        .ok_or(invalid("worker"))?;
    let s = &definition.scope;
    // One initial C1 assignment only. Dynamic clock/tick values are supplied and
    // checked by the owner. Admission uses revision 2; the committed request\n    // advances both revisions to 3 before dispatch reauthorization. Only these\n    // paired revisions of the same initial assignment are permitted.\n    // This candidate grants neither model-written state
    // nor a second assignment, generation, manifest, Procedure or profile.
    let fixed = json!({
        "tenant_id":s.tenant_id.to_string(),"site_id":s.site_id.to_string(),"purpose":s.purpose,"mission_id":s.mission_id.to_string(),"run_id":s.run_id.to_string(),"task_name":binding.task_name,"zone":zone,
        "profile_sha256":hex(&digest(profile)),"binding_sha256":hex(&binding.binding_sha256),"procedure_id":id(&procedure.procedure_id)?.to_string(),"procedure_version":procedure.version,"procedure_sha256":hex(&binding.procedure_sha256),
        "manifest_version":binding.manifest_version,"manifest_sha256":hex(&binding.manifest_sha256),"manifest_activation_generation":"1","coordinator_generation":"1","authority_grant_id":id(&profile.authority_grant_id)?.to_string(),"authority_epoch":"1",
        "assignment_fence":"1","resources":resources,"resource_fences":resources.iter().map(|r|format!("{r}|1")).collect::<Vec<_>>(),
        "gateway_boot_id":id(&profile.gateway_boot_id)?.to_string(),"run_epoch":profile.run_epoch.to_string(),"evidence_class":"SIMULATED","safety_clear":true,"max_duration_ticks":binding.max_duration_ticks,"max_speed_bits":format!("{:016x}",binding.max_speed_m_s.to_bits())
    });
    let fields = fixed
        .as_object()
        .ok_or(invalid("Cedar context"))?
        .keys()
        .map(|name| format!("{name}:context.{name}"))
        .collect::<Vec<_>>()
        .join(",");
    let schema: Value =
        serde_json::from_str(SIMULATION_CEDAR_SCHEMA).map_err(|_| invalid("Cedar schema"))?;
    Ok(demo::SimulationCedarPolicy {
        schema_version:"engram.swarm-demo/cedar-policy.v1".into(),policy_epoch:1,execution_profile_sha256:digest(profile).to_vec(),cedar_schema_json:serde_json::to_vec(&schema).map_err(|_|invalid("Cedar schema"))?,
        cedar_policy_text:format!("permit (principal == EngramSwarm::Worker::\"{}\", action == EngramSwarm::Action::\"{skill}\", resource == EngramSwarm::Robot::\"{}\") when {{ {{{fields}}} == {fixed} && ((context.task_revision == \"2\" && context.robot_revision == \"2\") || (context.task_revision == \"3\" && context.robot_revision == \"3\")) }};",id(&worker.actor_id)?,id(&binding.robot_id)?),
        engine_version:"cedar-policy/4.12.0".into(),context_mapping_version:"engram-simulation-cedar-context-v1".into(),policy_name:"g1-c1-initial-assignment-candidate".into(),policy_version:"1".into(),
    })
}

fn validity(input: &BootstrapSourceInput) -> Result<KeyValidity, BootstrapError> {
    KeyValidity::new(
        input.not_before.seconds,
        u32::try_from(input.not_before.nanos).map_err(|_| invalid("key interval"))?,
        input.not_after.seconds,
        u32::try_from(input.not_after.nanos).map_err(|_| invalid("key interval"))?,
    )
    .map_err(|_| invalid("key interval"))
}
fn scope(s: &demo::Scope) -> Result<Scope, BootstrapError> {
    if !valid_name(&s.purpose) {
        return Err(invalid("purpose"));
    }
    Ok(Scope {
        tenant_id: id(&s.tenant_id)?,
        site_id: id(&s.site_id)?,
        mission_id: id(&s.mission_id)?,
        run_id: id(&s.run_id)?,
        purpose: s.purpose.clone(),
    })
}
fn skill_zone(request: &demo::SkillRequest) -> Result<(&str, &str), BootstrapError> {
    match request.operation.as_ref().ok_or(invalid("skill"))? {
        demo::skill_request::Operation::Navigate(n) => Ok(("navigate", &n.destination_zone)),
        demo::skill_request::Operation::Park(p) => Ok(("park", &p.parking_zone)),
        demo::skill_request::Operation::Lift(_)
        | demo::skill_request::Operation::Pickup(_)
        | demo::skill_request::Operation::Place(_)
        | demo::skill_request::Operation::CooperativePickup(_)
        | demo::skill_request::Operation::CooperativePlace(_)
        | demo::skill_request::Operation::LoadedTransport(_)
        | demo::skill_request::Operation::Inspect(_)
        | demo::skill_request::Operation::BatteryExchange(_) => {
            Err(invalid("unsupported G1 skill"))
        }
    }
}
fn invalid(reason: &'static str) -> BootstrapError {
    BootstrapError::InvalidInput(reason)
}
fn id(bytes: &[u8]) -> Result<Uuid, BootstrapError> {
    Uuid::from_slice(bytes)
        .ok()
        .filter(|v| valid_id(*v))
        .ok_or(invalid("UUIDv7"))
}
fn hash32(bytes: &[u8]) -> Result<[u8; 32], BootstrapError> {
    bytes.try_into().map_err(|_| invalid("SHA-256"))
}
fn digest(value: &impl Message) -> [u8; 32] {
    Sha256::digest(value.encode_to_vec()).into()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}
