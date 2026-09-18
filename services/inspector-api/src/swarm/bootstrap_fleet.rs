//! Installed multi-worker candidate construction; no operative policy activation.
use super::{
    demo, digest, hex, id, invalid, json, BootstrapError, G1BootstrapCandidate,
    InstalledMissionInput, ManifestInput, Message, MissionDefinition, TaskDefinition, Value,
};
use engram_core::proto;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

impl G1BootstrapCandidate {
    /// Bind the exact offline planning inputs into the reviewable candidate.
    /// The canonical owner performs complete catalogue validation at provisioning.
    /// # Errors
    /// Rejects changed goal identity, malformed self hashes or oversized inputs.
    pub fn with_installed_plan(
        mut self,
        catalogue: demo::ConstructionPlanCatalogue,
        nominal: demo::ConstructionPlanNominalInputs,
    ) -> Result<Self, BootstrapError> {
        let mut catalogue_preimage = catalogue.clone();
        catalogue_preimage.catalogue_sha256.clear();
        let mut nominal_preimage = nominal.clone();
        nominal_preimage.inputs_sha256.clear();
        if self.planning.is_some()
            || !matches!(
                self.profile.schema_version.as_str(),
                "engram.swarm-demo/execution-profile.v5"
                    | "engram.swarm-demo/execution-profile.v6"
                    | "engram.swarm-demo/execution-profile.v7"
            )
            || catalogue.goal_sha256 != self.definition.goal_sha256
            || catalogue.design_sha256 != self.definition.design_sha256
            || catalogue.catalogue_sha256 != digest(&catalogue_preimage)
            || nominal.inputs_sha256 != digest(&nominal_preimage)
            || catalogue.encoded_len() > 1_048_576
            || nominal.encoded_len() > 1_048_576
        {
            return Err(invalid("installed planning material"));
        }
        self.planning = Some((catalogue, nominal));
        Ok(self)
    }

    /// Construct an exact opt-in installed fleet candidate from retained inputs.
    ///
    /// # Errors
    /// Rejects missing task/capability/resource bindings or unqualified bounds.
    pub fn build_installed(input: &InstalledMissionInput) -> Result<Self, BootstrapError> {
        super::validate_inputs(&input.source)?;
        let native = prepare_installed_native_initialize(
            &input.source.native,
            &input.tasks,
            &input.skills,
            &input.source.robots,
        )?;
        Self::from_prepared(
            &input.source,
            native,
            input.tasks.clone(),
            &input.verification,
            true,
        )
    }
}

/// Derive public native bindings before boot; no boot identity is fabricated.
/// # Errors
/// Rejects unsupported profiles, mismatched installed declarations and limits.
pub fn prepare_installed_native_initialize(
    native: &demo::GatewayInitialize,
    tasks: &[TaskDefinition],
    skills: &[demo::SimulationSkillBinding],
    manifests: &[ManifestInput],
) -> Result<demo::GatewayInitialize, BootstrapError> {
    let full = matches!(
        native.execution_profile_version.as_str(),
        "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7"
    );
    let construction_profile =
        full || native.execution_profile_version == "engram.swarm-demo/execution-profile.v5";
    if (!construction_profile
        && native.execution_profile_version != "engram.swarm-demo/execution-profile.v4")
        || (native.execution_profile_version != "engram.swarm-demo/execution-profile.v7"
            && skills.iter().any(|skill| skill.carrier.is_some()))
        || !native.skills.is_empty()
        || native.max_lease_duration_ns == 0
        || native.max_lease_duration_ns
            > if full {
                600_000_000_000
            } else {
                60_000_000_000
            }
        || tasks.is_empty()
        || tasks.len() > 128
        || (!construction_profile && tasks.len() != skills.len())
        || skills.len() < tasks.len()
        || skills.len() > if full { 1024 } else { 512 }
    {
        return Err(invalid("installed task profile"));
    }
    let catalogue = tasks
        .iter()
        .map(|task| (task.task_name.as_str(), task))
        .collect::<BTreeMap<_, _>>();
    if catalogue.len() != tasks.len() {
        return Err(invalid("duplicate installed task"));
    }
    let mut prepared = native.clone();
    let mut covered = BTreeSet::new();
    let mut seen_stages = BTreeSet::new();
    for skill in skills {
        let task = catalogue
            .get(skill.task_name.as_str())
            .ok_or(invalid("installed task binding"))?;
        let stage = skill.stage.as_ref().map_or("", |s| s.stage_name.as_str());
        let standalone =
            full && matches!(
                skill.request.as_ref().and_then(|r| r.operation.as_ref()),
                Some(
                    demo::skill_request::Operation::BatteryExchange(_)
                        | demo::skill_request::Operation::Navigate(_)
                )
            ) && stage.is_empty();
        if (construction_profile == stage.is_empty() && !standalone)
            || (!construction_profile && skill.cooperative.is_some())
            || !seen_stages.insert((skill.task_name.as_str(), stage))
        {
            return Err(invalid("installed task stage"));
        }
        covered.insert(skill.task_name.as_str());
        let robot = native
            .robots
            .iter()
            .find(|robot| robot.robot_id == skill.robot_id)
            .ok_or(invalid("installed robot"))?;
        let manifest = manifests
            .iter()
            .find(|m| m.worker.robot_id == skill.robot_id)
            .ok_or(invalid("installed manifest"))?;
        let operation = check_skill(skill, native, task, manifest, &robot.robot_name)?;
        let mut binding = bind_manifest(skill, manifest, operation)?;
        bind_participants(&mut binding, skill, native, manifests, operation)?;
        binding.binding_sha256.clear();
        binding.binding_sha256 = digest(&binding).to_vec();
        let mut resources = task.resources.clone();
        resources.extend([
            format!("task.{}", task.task_name),
            format!("robot.{}", id(&skill.robot_id)?),
        ]);
        if let Some(cooperative) = &binding.cooperative {
            resources.push(format!("robot.{}", id(&cooperative.partner_robot_id)?));
        }
        if let Some(service) = &binding.service {
            resources.push(format!("robot.{}", id(&service.recipient_robot_id)?));
        }
        if let Some(carrier) = &binding.carrier {
            resources.push(format!("robot.{}", id(&carrier.carrier_robot_id)?));
        }
        resources.sort();
        resources.dedup();
        prepared.skills.push(demo::GatewaySkillBinding {
            binding: Some(binding),
            resources,
        });
    }
    if covered.len() != tasks.len() {
        return Err(invalid("unbound installed task"));
    }
    if prepared.encoded_len() > 1_048_576 {
        return Err(invalid("native configuration budget"));
    }
    Ok(prepared)
}

fn check_skill(
    skill: &demo::SimulationSkillBinding,
    native: &demo::GatewayInitialize,
    task: &TaskDefinition,
    manifest: &ManifestInput,
    robot_name: &str,
) -> Result<&'static str, BootstrapError> {
    let full = matches!(
        native.execution_profile_version.as_str(),
        "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7"
    );
    let (operation, mut required) = requirements(skill, robot_name)?;
    if let Some(carrier) = &skill.carrier {
        required.extend([
            format!("mechanism.{}.lift", carrier.carrier_name),
            format!("support.{}", carrier.support_target_name),
        ]);
    }
    let limit = if full && operation == "battery_exchange" {
        100_000
    } else if matches!(
        operation,
        "pickup"
            | "place"
            | "cooperative_pickup"
            | "cooperative_place"
            | "loaded_transport"
            | "inspect"
    ) {
        30_000
    } else {
        5_000
    };
    if !skill.procedure_sha256.is_empty()
        || !skill.binding_sha256.is_empty()
        || !skill.manifest_sha256.is_empty()
        || !skill.manifest_version.is_empty()
        || skill.manifest_activation_generation != 0
        || skill.max_duration_ticks == 0
        || skill.max_duration_ticks > limit
        || skill
            .max_duration_ticks
            .checked_mul(2_000_000)
            .is_none_or(|n| n > native.max_lease_duration_ns)
        || !skill.max_speed_m_s.is_finite()
        || skill.max_speed_m_s <= 0.0
        || skill.max_speed_m_s > 1.0
        || !required
            .iter()
            .all(|resource| task.resources.contains(resource))
        || manifest.artifact.content_hash != manifest.manifest.identity().storage_digest()
        || manifest.manifest.identity().robot_id().into_bytes() != *id(&skill.robot_id)?.as_bytes()
        || !super::has_public_sensors(&manifest.manifest, robot_name)
    {
        return Err(invalid("installed skill bounds or provenance"));
    }
    Ok(operation)
}

fn bind_participants(
    binding: &mut demo::SimulationSkillBinding,
    skill: &demo::SimulationSkillBinding,
    native: &demo::GatewayInitialize,
    manifests: &[ManifestInput],
    operation: &str,
) -> Result<(), BootstrapError> {
    bind_carrier(binding, native, manifests, operation)?;
    let full = matches!(
        native.execution_profile_version.as_str(),
        "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7"
    );
    let construction_profile =
        full || native.execution_profile_version == "engram.swarm-demo/execution-profile.v5";
    if let Some(service) = binding.service.as_mut() {
        if !full
            || service.recipient_robot_id == skill.robot_id
            || !service.recipient_manifest_version.is_empty()
            || !service.recipient_manifest_sha256.is_empty()
            || service.recipient_manifest_activation_generation != 0
        {
            return Err(invalid("installed service participant provenance"));
        }
        let recipient = manifests
            .iter()
            .find(|m| m.worker.robot_id == service.recipient_robot_id)
            .ok_or(invalid("installed recipient manifest"))?;
        let robot = native
            .robots
            .iter()
            .find(|r| r.robot_id == service.recipient_robot_id)
            .ok_or(invalid("installed recipient robot"))?;
        if recipient.artifact.content_hash != recipient.manifest.identity().storage_digest()
            || recipient.manifest.identity().robot_id().as_bytes()
                != service.recipient_robot_id.as_slice()
            || !super::has_public_sensors(&recipient.manifest, &robot.robot_name)
        {
            return Err(invalid("installed recipient provenance"));
        }
        service.recipient_manifest_version =
            recipient.manifest.identity().manifest_version().into();
        service.recipient_manifest_sha256 = recipient.manifest.identity().storage_digest().to_vec();
        service.recipient_manifest_activation_generation = 1;
    }
    if let Some(cooperative) = binding.cooperative.as_mut() {
        if !construction_profile
            || cooperative.partner_robot_id == skill.robot_id
            || !cooperative.partner_manifest_version.is_empty()
            || !cooperative.partner_manifest_sha256.is_empty()
            || cooperative.partner_manifest_activation_generation != 0
        {
            return Err(invalid("installed participant provenance"));
        }
        let partner = manifests
            .iter()
            .find(|m| m.worker.robot_id == cooperative.partner_robot_id)
            .ok_or(invalid("installed partner manifest"))?;
        let partner_robot = native
            .robots
            .iter()
            .find(|r| r.robot_id == cooperative.partner_robot_id)
            .ok_or(invalid("installed partner robot"))?;
        if partner.artifact.content_hash != partner.manifest.identity().storage_digest()
            || partner.manifest.identity().robot_id().as_bytes()
                != cooperative.partner_robot_id.as_slice()
            || !super::has_public_sensors(&partner.manifest, &partner_robot.robot_name)
        {
            return Err(invalid("installed partner provenance"));
        }
        let qualified = bind_manifest(skill, partner, operation)?;
        cooperative.partner_manifest_version = qualified.manifest_version;
        cooperative.partner_manifest_sha256 = qualified.manifest_sha256;
        cooperative.partner_manifest_activation_generation =
            qualified.manifest_activation_generation;
    }
    Ok(())
}

fn bind_carrier(
    binding: &mut demo::SimulationSkillBinding,
    native: &demo::GatewayInitialize,
    manifests: &[ManifestInput],
    operation: &str,
) -> Result<(), BootstrapError> {
    let Some(carrier) = binding.carrier.as_ref() else {
        return Ok(());
    };
    if native.execution_profile_version != "engram.swarm-demo/execution-profile.v7"
        || !matches!(operation, "pickup" | "place" | "loaded_transport")
        || binding
            .stage
            .as_ref()
            .is_none_or(|stage| stage.completes_task)
        || binding.cooperative.is_some()
        || binding.service.is_some()
        || binding.inspection.is_some()
        || binding.lift.is_some()
        || carrier.carrier_robot_id == binding.robot_id
        || carrier.carrier_name != "C2"
        || carrier.fork_sensor_name != "C2.carrier"
        || carrier.support_target_name.is_empty()
        || !carrier.carrier_manifest_version.is_empty()
        || !carrier.carrier_manifest_sha256.is_empty()
        || carrier.carrier_manifest_activation_generation != 0
        || !native
            .robots
            .iter()
            .any(|robot| robot.robot_id == binding.robot_id && robot.robot_name == "A1")
        || !native.robots.iter().any(|robot| {
            robot.robot_id == carrier.carrier_robot_id && robot.robot_name == carrier.carrier_name
        })
    {
        return Err(invalid("installed carrier participant provenance"));
    }
    let manifest = manifests
        .iter()
        .find(|manifest| manifest.worker.robot_id == carrier.carrier_robot_id)
        .ok_or(invalid("installed carrier manifest"))?;
    if manifest.artifact.content_hash != manifest.manifest.identity().storage_digest()
        || manifest.manifest.identity().robot_id().as_bytes() != carrier.carrier_robot_id.as_slice()
        || !super::has_public_sensors(&manifest.manifest, &carrier.carrier_name)
        || !manifest
            .manifest
            .capabilities()
            .sensors()
            .iter()
            .any(|sensor| {
                sensor.capability_id == carrier.fork_sensor_name
                    && sensor.modality == "carrier"
                    && sensor.status == proto::CapabilityStatus::Available as i32
            })
    {
        return Err(invalid("installed carrier sensor provenance"));
    }
    if operation == "loaded_transport" {
        bind_manifest(binding, manifest, operation)?;
    }
    let carrier = binding.carrier.as_mut().unwrap();
    carrier.carrier_manifest_version = manifest.manifest.identity().manifest_version().into();
    carrier.carrier_manifest_sha256 = manifest.manifest.identity().storage_digest().to_vec();
    carrier.carrier_manifest_activation_generation = 1;
    Ok(())
}

fn bind_manifest(
    skill: &demo::SimulationSkillBinding,
    manifest: &ManifestInput,
    operation: &str,
) -> Result<demo::SimulationSkillBinding, BootstrapError> {
    let procedure = skill
        .procedure
        .as_ref()
        .ok_or(invalid("installed Procedure"))?;
    if !manifest
        .manifest
        .capabilities()
        .skills()
        .iter()
        .any(|capability| {
            capability.skill_name == operation
                && capability.status == proto::CapabilityStatus::Available as i32
                && capability.adapter_id == engram_decision::swarm::ADAPTER_ID
                && capability.versions.contains(&procedure.version)
                && capability.procedure_ids.contains(&procedure.procedure_id)
        })
    {
        return Err(invalid("installed skill capability"));
    }
    let mut binding = skill.clone();
    binding.procedure_sha256 = digest(procedure).to_vec();
    binding.manifest_version = manifest.manifest.identity().manifest_version().into();
    binding.manifest_activation_generation = 1;
    binding.manifest_sha256 = manifest.manifest.identity().storage_digest().to_vec();
    binding.binding_sha256 = digest(&binding).to_vec();
    Ok(binding)
}

fn requirements(
    binding: &demo::SimulationSkillBinding,
    robot: &str,
) -> Result<(&'static str, Vec<String>), BootstrapError> {
    use demo::skill_request::Operation;
    match binding
        .request
        .as_ref()
        .and_then(|r| r.operation.as_ref())
        .ok_or(invalid("installed request"))?
    {
        Operation::Navigate(n) => Ok(("navigate", vec![format!("zone.{}", n.destination_zone)])),
        Operation::Park(p) => Ok(("park", vec![format!("zone.{}", p.parking_zone)])),
        Operation::Lift(_) => {
            let q = binding.lift.as_ref().ok_or(invalid("installed lift"))?;
            if q.joint_name != format!("{robot}.lift.z") {
                return Err(invalid("installed lift robot"));
            }
            Ok(("lift", vec![format!("mechanism.{robot}.lift")]))
        }
        Operation::Pickup(_) => single_requirements(binding, robot, "pickup"),
        Operation::Place(_) => single_requirements(binding, robot, "place"),
        Operation::CooperativePickup(_)
        | Operation::CooperativePlace(_)
        | Operation::LoadedTransport(_) => {
            if binding.stage.is_none() {
                return Err(invalid("construction profile required"));
            }
            let operation = binding
                .request
                .as_ref()
                .unwrap()
                .operation
                .as_ref()
                .unwrap();
            let name = match operation {
                Operation::CooperativePickup(_) => "cooperative_pickup",
                Operation::CooperativePlace(_) => "cooperative_place",
                _ => "loaded_transport",
            };
            let readings = if let Some(cooperative) = &binding.cooperative {
                vec![
                    cooperative
                        .primary
                        .as_ref()
                        .ok_or(invalid("primary qualification"))?,
                    cooperative
                        .partner
                        .as_ref()
                        .ok_or(invalid("partner qualification"))?,
                ]
            } else {
                vec![binding
                    .manipulation
                    .as_ref()
                    .ok_or(invalid("transport qualification"))?]
            };
            let mut resources = Vec::new();
            for q in readings {
                resources.extend([
                    format!("asset.{}", q.part_name),
                    format!("mechanism.{}.arm", q.robot_name),
                ]);
                if !q.destination_name.is_empty() {
                    resources.push(format!("mate.{}", q.destination_name));
                }
                resources.extend(
                    q.additional_mate_names
                        .iter()
                        .map(|name| format!("mate.{name}")),
                );
            }
            if let Operation::LoadedTransport(request) = operation {
                resources.push(format!("zone.{}", request.destination_zone));
            }
            Ok((name, resources))
        }
        Operation::BatteryExchange(_) => service_requirements(binding, robot),
        Operation::Inspect(_) => {
            let q = binding
                .inspection
                .as_ref()
                .ok_or(invalid("installed inspection"))?;
            if q.robot_name != robot || robot != "I1" {
                return Err(invalid("installed inspection robot"));
            }
            let mut resources = vec![format!("sensor.{}", q.sensor_name)];
            resources.extend(q.parts.iter().map(|p| format!("asset.{}", p.part_name)));
            resources.extend(q.mate_names.iter().map(|n| format!("mate.{n}")));
            Ok(("inspect", resources))
        }
    }
}

fn service_requirements(
    binding: &demo::SimulationSkillBinding,
    robot: &str,
) -> Result<(&'static str, Vec<String>), BootstrapError> {
    let q = binding
        .service
        .as_ref()
        .ok_or(invalid("installed service"))?;
    if q.service_worker_name != robot || robot != "S1" || q.recipient_robot_name != "C1" {
        return Err(invalid("installed service robots"));
    }
    Ok((
        "battery_exchange",
        vec![
            format!("mechanism.{robot}.arm"),
            "mechanism.C1.lift".into(),
            format!("asset.{}", q.old_pack_name),
            format!("asset.{}", q.replacement_pack_name),
            format!("service.{}", q.service_bay_name),
            format!("cradle.{}", q.depleted_cradle_name),
        ],
    ))
}

fn single_requirements(
    binding: &demo::SimulationSkillBinding,
    robot: &str,
    operation: &'static str,
) -> Result<(&'static str, Vec<String>), BootstrapError> {
    let q = binding
        .manipulation
        .as_ref()
        .ok_or(invalid("installed manipulation"))?;
    if q.robot_name != robot {
        return Err(invalid("installed arm robot"));
    }
    let mut resources = vec![
        format!("asset.{}", q.part_name),
        format!("mechanism.{robot}.arm"),
    ];
    if let Some(carrier) = &binding.carrier {
        if !q.support_target_name.is_empty()
            || (operation == "place" && q.destination_name != carrier.support_target_name)
            || (operation == "pickup" && !q.destination_name.is_empty())
        {
            return Err(invalid("installed carrier support destination"));
        }
        resources.push(format!("support.{}", carrier.support_target_name));
    } else if !q.support_target_name.is_empty() {
        resources.push(format!("support.{}", q.support_target_name));
    } else if !q.destination_name.is_empty() {
        resources.push(format!("mate.{}", q.destination_name));
    }
    resources.extend(
        q.additional_mate_names
            .iter()
            .map(|name| format!("mate.{name}")),
    );
    Ok((operation, resources))
}

pub(super) fn candidate_policy(
    definition: &MissionDefinition,
    profile: &demo::SimulationExecutionProfile,
    native: &demo::GatewayInitialize,
) -> Result<demo::SimulationCedarPolicy, BootstrapError> {
    // Per-worker/action groups keep the policy bounded without granting any
    // unlisted binding. Current revisions, resource fences and assignment are
    // independently checked by the owner at request and again at dispatch.
    let mut groups: BTreeMap<(Vec<u8>, &'static str), BTreeSet<String>> = BTreeMap::new();
    for binding in &profile.skills {
        let robot = native
            .robots
            .iter()
            .find(|r| r.robot_id == binding.robot_id)
            .ok_or(invalid("policy robot"))?;
        let (operation, _) = requirements(binding, &robot.robot_name)?;
        groups
            .entry((binding.robot_id.clone(), operation))
            .or_default()
            .insert(hex(&binding.binding_sha256));
    }
    let scope = &definition.scope;
    let full = matches!(
        profile.schema_version.as_str(),
        "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7"
    );
    let mut fixed = json!({
        "tenant_id":scope.tenant_id.to_string(), "site_id":scope.site_id.to_string(),
        "purpose":scope.purpose, "mission_id":scope.mission_id.to_string(), "run_id":scope.run_id.to_string(),
        "profile_sha256":hex(&digest(profile)), "coordinator_generation":"1",
        "authority_grant_id":id(&profile.authority_grant_id)?.to_string(), "authority_epoch":profile.authority_epoch.to_string(),
        "gateway_boot_id":id(&profile.gateway_boot_id)?.to_string(), "run_epoch":profile.run_epoch.to_string(),
        "evidence_class":"SIMULATED", "safety_clear":true
    });
    if full {
        // Full missions survive operator-fenced replacement. The owner checks
        // current generation at request and dispatch; each native lease binds it.
        // Earlier candidates retain their original generation-one policy.
        fixed
            .as_object_mut()
            .ok_or(invalid("policy context"))?
            .remove("coordinator_generation");
    }
    let fields = fixed
        .as_object()
        .ok_or(invalid("policy context"))?
        .keys()
        .map(|name| format!("{name}:context.{name}"))
        .collect::<Vec<_>>()
        .join(",");
    let mut text = String::new();
    for ((robot, operation), bindings) in groups {
        let worker = profile
            .workers
            .iter()
            .find(|worker| worker.robot_id == robot)
            .ok_or(invalid("policy worker"))?;
        let permitted = serde_json::to_string(&bindings).map_err(|_| invalid("policy bindings"))?;
        writeln!(text, "permit (principal == EngramSwarm::Worker::\"{}\", action == EngramSwarm::Action::\"{operation}\", resource == EngramSwarm::Robot::\"{}\") when {{ {{{fields}}} == {fixed} && {permitted}.contains(context.binding_sha256) }};", id(&worker.actor_id)?, id(&robot)?).map_err(|_|invalid("policy formatting"))?;
    }
    let construction_profile = profile.schema_version == "engram.swarm-demo/execution-profile.v5";
    let mut schema: Value = serde_json::from_str(if full {
        engram_hub::mission::SIMULATION_CEDAR_SERVICE_SCHEMA
    } else if construction_profile {
        engram_hub::mission::SIMULATION_CEDAR_CONSTRUCTION_SCHEMA
    } else {
        engram_hub::mission::SIMULATION_CEDAR_MIXED_SCHEMA
    })
    .map_err(|_| invalid("mixed policy schema"))?;
    schema.sort_all_objects();
    Ok(demo::SimulationCedarPolicy {
        schema_version: "engram.swarm-demo/cedar-policy.v1".into(),
        policy_epoch: 1,
        execution_profile_sha256: digest(profile).to_vec(),
        cedar_schema_json: serde_json::to_vec(&schema)
            .map_err(|_| invalid("mixed policy schema"))?,
        cedar_policy_text: text,
        engine_version: "cedar-policy/4.12.0".into(),
        context_mapping_version: if profile.schema_version
            == "engram.swarm-demo/execution-profile.v7"
        {
            "engram-simulation-cedar-context-v7"
        } else if full {
            "engram-simulation-cedar-context-v6"
        } else if construction_profile {
            "engram-simulation-cedar-context-v5"
        } else {
            "engram-simulation-cedar-context-v4"
        }
        .into(),
        policy_name: "installed-fleet-qualified-bindings".into(),
        policy_version: "1".into(),
    })
}
