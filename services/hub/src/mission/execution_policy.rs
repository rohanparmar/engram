//! Actual, version-pinned Cedar evaluation for a separately selected simulation.
//! Bundle admission is not human approval; operative activation remains gated.
use super::{execution::GatewaySession, execution_wire, wire};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityUid, PolicySet, Request, Schema, ValidationMode,
    Validator,
};
use engram_core::{demo, proto};
use engram_decision::{PolicyInput, PolicyVerdict, VersionStamp};
use engram_mission::{AssignmentRequest, MissionError, MissionSnapshot};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex, OnceLock};
use uuid::Uuid;

pub(super) const VERSION: &str = "engram.swarm-demo/cedar-policy.v1";
pub(super) const CARRIER_MAPPING: &str = "engram-simulation-cedar-context-v7";
pub(super) const SERVICE_MAPPING: &str = "engram-simulation-cedar-context-v6";
pub(super) const SERVICE_SCHEMA: &str = include_str!("execution_policy_service_schema.json");
pub(super) const CONSTRUCTION_MAPPING: &str = "engram-simulation-cedar-context-v5";
pub(super) const CONSTRUCTION_SCHEMA: &str =
    include_str!("execution_policy_construction_schema.json");
pub(super) const MIXED_MAPPING: &str = "engram-simulation-cedar-context-v4";
pub(super) const MIXED_SCHEMA: &str = include_str!("execution_policy_mixed_schema.json");
pub(super) const MANIPULATION_MAPPING: &str = "engram-simulation-cedar-context-v3";
pub(super) const MANIPULATION_SCHEMA: &str =
    include_str!("execution_policy_manipulation_schema.json");
pub(super) const LIFT_MAPPING: &str = "engram-simulation-cedar-context-v2";
pub(super) const LIFT_SCHEMA: &str = include_str!("execution_policy_lift_schema.json");
pub(super) const ENGINE: &str = "cedar-policy/4.12.0";
pub(super) const MAPPING: &str = "engram-simulation-cedar-context-v1";
pub(super) const SCHEMA: &str = include_str!("execution_policy_schema.json");

/// Only the actual evaluator can construct this trusted stage result.
pub(super) struct EvaluatedPolicy {
    _evaluated: (),
    pub input: PolicyInput,
    pub receipt: demo::SimulationCedarEvaluation,
    pub artifact: proto::ArtifactVersion,
}

pub(super) fn validate(bundle: &demo::SimulationCedarPolicy) -> Result<(), MissionError> {
    compile(bundle).map(|_| ())
}

struct CompiledPolicy {
    bundle: demo::SimulationCedarPolicy,
    schema: Schema,
    policies: PolicySet,
}

// One successful exact bundle only. Replays still rebuild every request and
// evaluate current authority; this contains no decision, receipt, or admission.
static COMPILED_POLICY: Mutex<Option<Arc<CompiledPolicy>>> = Mutex::new(None);

fn compile(bundle: &demo::SimulationCedarPolicy) -> Result<Arc<CompiledPolicy>, MissionError> {
    // Poisoning affects reuse only; the original validator remains authoritative.
    if let Ok(cached) = COMPILED_POLICY.lock() {
        if let Some(compiled) = cached.as_ref().filter(|entry| entry.bundle == *bundle) {
            return Ok(Arc::clone(compiled));
        }
    }
    let (schema, policies) = compile_uncached(bundle)?;
    let compiled = Arc::new(CompiledPolicy {
        bundle: bundle.clone(),
        schema,
        policies,
    });
    // Compile outside the lock: simultaneous misses may repeat work, but cannot
    // hold up an unrelated scope's validation or exceed the one-entry cache.
    if let Ok(mut cached) = COMPILED_POLICY.lock() {
        *cached = Some(Arc::clone(&compiled));
    }
    Ok(compiled)
}

fn compile_uncached(
    bundle: &demo::SimulationCedarPolicy,
) -> Result<(Schema, PolicySet), MissionError> {
    let invalid = |_| MissionError::InvalidArgument;
    if bundle.schema_version != VERSION
        || bundle.engine_version != ENGINE
        || ![
            MAPPING,
            LIFT_MAPPING,
            MANIPULATION_MAPPING,
            MIXED_MAPPING,
            CONSTRUCTION_MAPPING,
            SERVICE_MAPPING,
            CARRIER_MAPPING,
        ]
        .contains(&bundle.context_mapping_version.as_str())
        || bundle.policy_epoch == 0
        || bundle.execution_profile_sha256.len() != 32
        || !engram_mission::valid_name(&bundle.policy_name)
        || !engram_mission::valid_name(&bundle.policy_version)
        || bundle.cedar_schema_json.len()
            > if [SERVICE_MAPPING, CARRIER_MAPPING]
                .contains(&bundle.context_mapping_version.as_str())
            {
                32768
            } else {
                16384
            }
        || bundle.cedar_policy_text.len() > 65_536
    {
        return Err(MissionError::InvalidArgument);
    }
    let schema_json: Value = serde_json::from_slice(&bundle.cedar_schema_json).map_err(invalid)?;
    let expected: Value = serde_json::from_str(
        if [SERVICE_MAPPING, CARRIER_MAPPING].contains(&bundle.context_mapping_version.as_str()) {
            SERVICE_SCHEMA
        } else if bundle.context_mapping_version == CONSTRUCTION_MAPPING {
            CONSTRUCTION_SCHEMA
        } else if bundle.context_mapping_version == MIXED_MAPPING {
            MIXED_SCHEMA
        } else if bundle.context_mapping_version == MANIPULATION_MAPPING {
            MANIPULATION_SCHEMA
        } else if bundle.context_mapping_version == LIFT_MAPPING {
            LIFT_SCHEMA
        } else {
            SCHEMA
        },
    )
    .map_err(invalid)?;
    if schema_json != expected || canonical_json(&schema_json)? != bundle.cedar_schema_json {
        return Err(MissionError::InvalidArgument);
    }
    let schema = Schema::from_json_value(schema_json).map_err(|_| MissionError::InvalidArgument)?;
    let policies: PolicySet = bundle
        .cedar_policy_text
        .parse()
        .map_err(|_| MissionError::InvalidArgument)?;
    if policies.templates().next().is_some()
        || policies.policies().count() > 64
        || !Validator::new(schema.clone())
            .validate(&policies, ValidationMode::Strict)
            .validation_passed()
    {
        return Err(MissionError::InvalidArgument);
    }
    Ok((schema, policies))
}

pub(super) fn canonical_json(value: &Value) -> Result<Vec<u8>, MissionError> {
    fn sorted(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let fields: std::collections::BTreeMap<_, _> =
                    map.iter().map(|(k, v)| (k.clone(), sorted(v))).collect();
                Value::Object(fields.into_iter().collect())
            }
            Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
            other => other.clone(),
        }
    }
    serde_json::to_vec(&sorted(value)).map_err(|_| MissionError::InvalidArgument)
}

pub(super) fn request(
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    actor: Uuid,
    gateway: &GatewaySession,
) -> Result<Vec<u8>, MissionError> {
    request_with_digest(
        state,
        profile,
        binding,
        actor,
        gateway,
        &execution_wire::digest(profile),
    )
}

fn request_with_digest(
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    actor: Uuid,
    gateway: &GatewaySession,
    profile_sha256: &[u8; 32],
) -> Result<Vec<u8>, MissionError> {
    let (skill, zone) = execution_wire::skill(
        binding
            .request
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?,
    )?;
    let robot = wire::id(&binding.robot_id)?;
    let task = state
        .tasks
        .get(&binding.task_name)
        .ok_or(MissionError::ScopeDenied)?;
    let revision = *state.robots.get(&robot).ok_or(MissionError::ScopeDenied)?;
    let resources = state.assignment_resources(&AssignmentRequest {
        task_name: binding.task_name.clone(),
        robot_id: robot,
        expected_task_revision: task.revision,
        expected_robot_revision: revision,
    })?;
    let procedure = binding
        .procedure
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let scope = &state.definition.scope;
    let mut request = json!({
        "principal":{"type":"EngramSwarm::Worker","id":actor.to_string()},
        "action":{"type":"EngramSwarm::Action","id":skill},
        "resource":{"type":"EngramSwarm::Robot","id":robot.to_string()},
        "entities":[],
        "context":{
            "tenant_id":scope.tenant_id.to_string(), "site_id":scope.site_id.to_string(),
            "purpose":scope.purpose, "mission_id":scope.mission_id.to_string(), "run_id":scope.run_id.to_string(),
            "task_name":binding.task_name, "zone":zone, "profile_sha256":execution_wire::hex(profile_sha256),
            "binding_sha256":execution_wire::hex(&binding.binding_sha256),
            "procedure_id":wire::id(&procedure.procedure_id)?.to_string(), "procedure_version":procedure.version,
            "procedure_sha256":execution_wire::hex(&binding.procedure_sha256),
            "manifest_version":binding.manifest_version,"manifest_sha256":execution_wire::hex(&binding.manifest_sha256),
            "manifest_activation_generation":binding.manifest_activation_generation.to_string(),
            "coordinator_generation":state.coordinator_generation.to_string(),
            "authority_grant_id":wire::id(&profile.authority_grant_id)?.to_string(),"authority_epoch":profile.authority_epoch.to_string(),
            "assignment_fence":task.assignment_fence.to_string(),"resources":resources,
            "resource_fences":resources.iter().map(|name|format!("{}|{}",name,state.resources[name].fence)).collect::<Vec<_>>(),
            "gateway_boot_id":gateway.boot_id.to_string(),"run_epoch":gateway.run_epoch.to_string(),
            "run_tick":gateway.tick.to_string(),"gateway_monotonic_ns":gateway.monotonic_ns.to_string(),
            "task_revision":task.revision.to_string(),"robot_revision":revision.to_string(),
            "evidence_class":"SIMULATED","safety_clear":!gateway.safety_fault,
            "max_duration_ticks":binding.max_duration_ticks,"max_speed_bits":format!("{:016x}",binding.max_speed_m_s.to_bits())
        }
    });
    if let Some(stage) = &binding.stage {
        request["context"]["stage_name"] = json!(stage.stage_name);
    } else if super::execution_carrier::full_profile(&profile.schema_version)
        && binding.service.is_none()
    {
        request["context"]["stage_name"] = json!("");
    }
    if let Some(q) = binding.manipulation.as_ref().or_else(|| {
        binding
            .cooperative
            .as_ref()
            .and_then(|p| p.primary.as_ref())
    }) {
        let context = request["context"]
            .as_object_mut()
            .ok_or(MissionError::InvalidStoredState)?;
        context.remove("zone");
        context.insert("part_name".into(), json!(q.part_name));
        context.insert("grasp_name".into(), json!(q.grasp_name));
        context.insert("destination_name".into(), json!(q.destination_name));
        context.insert("sensor_name".into(), json!(q.sensor_name));
        context.insert(
            "sensor_profile_sha256".into(),
            json!(execution_wire::hex(&q.sensor_profile_sha256)),
        );
    }
    construction_context(state, profile, binding, &mut request)?;
    if let Some(lift) = &binding.lift {
        let context = request["context"]
            .as_object_mut()
            .ok_or(MissionError::InvalidStoredState)?;
        context.remove("zone");
        context.insert("target_name".into(), json!(zone));
        context.insert("joint_name".into(), json!(lift.joint_name));
        context.insert(
            "target_position_bits".into(),
            json!(format!("{:016x}", lift.target_position_m.to_bits())),
        );
        context.insert("sensor_name".into(), json!(lift.sensor_name));
        context.insert(
            "sensor_profile_sha256".into(),
            json!(execution_wire::hex(&lift.sensor_profile_sha256)),
        );
    }
    qualification_context(state, profile, binding, &mut request)?;
    canonical_json(&request)
}

fn qualification_context(
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    request: &mut Value,
) -> Result<(), MissionError> {
    if let Some(q) = &binding.service {
        let peer = wire::id(&q.recipient_robot_id)?;
        let worker = profile
            .workers
            .iter()
            .find(|w| w.robot_id == q.recipient_robot_id)
            .ok_or(MissionError::InvalidStoredState)?;
        let context = request["context"]
            .as_object_mut()
            .ok_or(MissionError::InvalidStoredState)?;
        context.remove("zone");
        for (name, value) in [
            ("recipient_robot_id", peer.to_string()),
            (
                "recipient_actor_id",
                wire::id(&worker.actor_id)?.to_string(),
            ),
            (
                "recipient_manifest_sha256",
                execution_wire::hex(&q.recipient_manifest_sha256),
            ),
            (
                "recipient_manifest_activation_generation",
                q.recipient_manifest_activation_generation.to_string(),
            ),
            ("recipient_robot_revision", state.robots[&peer].to_string()),
            (
                "recipient_resource_fence",
                state.resources[&format!("robot.{peer}")].fence.to_string(),
            ),
            ("old_pack_name", q.old_pack_name.clone()),
            ("replacement_pack_name", q.replacement_pack_name.clone()),
            ("depleted_cradle_name", q.depleted_cradle_name.clone()),
            ("service_bay_name", q.service_bay_name.clone()),
            ("layout_sha256", execution_wire::hex(&q.layout_sha256)),
            ("sensor_name", q.sensor_name.clone()),
            (
                "sensor_profile_sha256",
                execution_wire::hex(&q.sensor_profile_sha256),
            ),
            ("max_wall_duration_ns", q.max_wall_duration_ns.to_string()),
        ] {
            context.insert(name.into(), json!(value));
        }
    }
    if let Some(q) = &binding.inspection {
        let context = request["context"]
            .as_object_mut()
            .ok_or(MissionError::InvalidStoredState)?;
        context.remove("zone");
        for (name, value) in [
            ("assembly_name", q.assembly_name.clone()),
            ("sensor_name", q.sensor_name.clone()),
            (
                "sensor_profile_sha256",
                execution_wire::hex(&q.sensor_profile_sha256),
            ),
            ("goal_sha256", execution_wire::hex(&q.goal_sha256)),
            ("design_sha256", execution_wire::hex(&q.design_sha256)),
        ] {
            context.insert(name.into(), json!(value));
        }
        context.insert(
            "part_names".into(),
            json!(q
                .parts
                .iter()
                .map(|p| p.part_name.as_str())
                .collect::<Vec<_>>()),
        );
        context.insert("mate_names".into(), json!(q.mate_names));
        context.insert("requirement_names".into(), json!(q.requirement_names));
    }
    Ok(())
}

fn construction_context(
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    request: &mut Value,
) -> Result<(), MissionError> {
    if binding.stage.is_some() {
        if let Some(q) = binding.manipulation.as_ref().or_else(|| {
            binding
                .cooperative
                .as_ref()
                .and_then(|p| p.primary.as_ref())
        }) {
            request["context"]["additional_mate_names"] = json!(q.additional_mate_names);
        }
        if let Some(pair) = &binding.cooperative {
            let robot = wire::id(&pair.partner_robot_id)?;
            let worker = profile
                .workers
                .iter()
                .find(|w| w.robot_id == pair.partner_robot_id)
                .ok_or(MissionError::InvalidStoredState)?;
            let peer = pair
                .partner
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            request["context"]["partner_robot_id"] = json!(robot.to_string());
            request["context"]["partner_actor_id"] = json!(wire::id(&worker.actor_id)?.to_string());
            request["context"]["partner_grasp_name"] = json!(peer.grasp_name);
            request["context"]["partner_manifest_sha256"] =
                json!(execution_wire::hex(&pair.partner_manifest_sha256));
            request["context"]["partner_manifest_activation_generation"] =
                json!(pair.partner_manifest_activation_generation.to_string());
            request["context"]["partner_robot_revision"] = json!(state.robots[&robot].to_string());
            request["context"]["partner_resource_fence"] =
                json!(state.resources[&format!("robot.{robot}")].fence.to_string());
        }
        if let Some(demo::skill_request::Operation::LoadedTransport(carry)) =
            binding.request.as_ref().and_then(|r| r.operation.as_ref())
        {
            request["context"]["destination_zone"] = json!(carry.destination_zone);
            request["context"]["reverse"] = json!(carry.reverse);
            if binding.cooperative.is_none() {
                for name in [
                    "partner_robot_id",
                    "partner_actor_id",
                    "partner_grasp_name",
                    "partner_manifest_sha256",
                    "partner_manifest_activation_generation",
                    "partner_robot_revision",
                    "partner_resource_fence",
                ] {
                    request["context"][name] = json!("");
                }
            }
        }
    }
    Ok(())
}

pub(super) fn evaluate(
    bundle: &demo::SimulationCedarPolicy,
    request_bytes: &[u8],
) -> Result<EvaluatedPolicy, MissionError> {
    let compiled = compile(bundle)?;
    let (request, entities) = decode_request(&compiled.schema, request_bytes)?;
    let response = Authorizer::new().is_authorized(&request, &compiled.policies, &entities);
    // Cedar skips an erroring policy. An ALLOW alongside any diagnostic error
    // therefore still fails this protected stage, recorded honestly as ERROR.
    let result = if response.diagnostics().errors().next().is_some() {
        proto::EvaluationResult::Error
    } else if response.decision() == Decision::Allow {
        proto::EvaluationResult::Allow
    } else {
        proto::EvaluationResult::Deny
    };
    let mut reasons: Vec<_> = response
        .diagnostics()
        .reason()
        .map(ToString::to_string)
        .collect();
    reasons.sort();
    reasons.dedup();
    if reasons.len() > 64 || reasons.iter().any(|id| id.len() > 128) {
        return Err(MissionError::InvalidArgument);
    }
    let hash = execution_wire::digest(bundle);
    let verdict = if result == proto::EvaluationResult::Allow {
        PolicyVerdict::Allow
    } else {
        PolicyVerdict::Deny
    };
    Ok(EvaluatedPolicy {
        _evaluated: (),
        input: PolicyInput {
            verdict,
            version: VersionStamp::new(
                &bundle.policy_name,
                &bundle.policy_version,
                execution_wire::hex(&hash),
            )
            .map_err(|_| MissionError::InvalidArgument)?,
        },
        artifact: proto::ArtifactVersion {
            name: bundle.policy_name.clone(),
            version: bundle.policy_version.clone(),
            content_hash: hash.to_vec(),
        },
        receipt: demo::SimulationCedarEvaluation {
            policy_epoch: bundle.policy_epoch,
            policy_bundle_sha256: hash.to_vec(),
            request_json: request_bytes.to_vec(),
            request_sha256: Sha256::digest(request_bytes).to_vec(),
            result: result as i32,
            reason_policy_ids: reasons,
        },
    })
}

fn decode_request(
    schema: &Schema,
    request_bytes: &[u8],
) -> Result<(Request, Entities), MissionError> {
    if request_bytes.len() > 32_768 {
        return Err(MissionError::InvalidArgument);
    }
    let json: Value =
        serde_json::from_slice(request_bytes).map_err(|_| MissionError::InvalidArgument)?;
    if canonical_json(&json)? != request_bytes
        || json.as_object().is_none_or(|v| v.len() != 5)
        || json["entities"] != json!([])
    {
        return Err(MissionError::InvalidArgument);
    }
    let uid = |name: &str| -> Result<EntityUid, MissionError> {
        if json[name].as_object().is_none_or(|value| value.len() != 2) {
            return Err(MissionError::InvalidArgument);
        }
        let ty = json[name]["type"]
            .as_str()
            .ok_or(MissionError::InvalidArgument)?;
        let id = json[name]["id"]
            .as_str()
            .ok_or(MissionError::InvalidArgument)?;
        let quoted = serde_json::to_string(id).map_err(|_| MissionError::InvalidArgument)?;
        format!("{ty}::{quoted}")
            .parse()
            .map_err(|_| MissionError::InvalidArgument)
    };
    let action = uid("action")?;
    let context = Context::from_json_value(json["context"].clone(), Some((schema, &action)))
        .map_err(|_| MissionError::InvalidArgument)?;
    let request = Request::new(
        uid("principal")?,
        action,
        uid("resource")?,
        context,
        Some(schema),
    )
    .map_err(|_| MissionError::InvalidArgument)?;
    let entities = Entities::from_json_value(json["entities"].clone(), Some(schema))
        .map_err(|_| MissionError::InvalidArgument)?;
    Ok((request, entities))
}

pub(super) fn validate_receipt(
    receipt: &demo::SimulationCedarEvaluation,
    history_version: &str,
) -> Result<(), MissionError> {
    if receipt.policy_epoch == 0
        || receipt.policy_bundle_sha256.len() != 32
        || receipt.request_json.len() > 32_768
        || receipt.request_sha256 != Sha256::digest(&receipt.request_json).as_slice()
        || ![
            proto::EvaluationResult::Allow as i32,
            proto::EvaluationResult::Deny as i32,
            proto::EvaluationResult::Error as i32,
        ]
        .contains(&receipt.result)
        || receipt.reason_policy_ids.len() > 64
        || receipt
            .reason_policy_ids
            .iter()
            .any(|id| id.is_empty() || id.len() > 128)
        || receipt
            .reason_policy_ids
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
    {
        return Err(MissionError::InvalidArgument);
    }
    let request: Value =
        serde_json::from_slice(&receipt.request_json).map_err(|_| MissionError::InvalidArgument)?;
    let action = request["action"]["id"]
        .as_str()
        .ok_or(MissionError::InvalidArgument)?;
    decode_request(
        receipt_schema(history_version, action)?,
        &receipt.request_json,
    )?;
    Ok(())
}

// Exactly five immutable, compiled-in schemas. Receipt bytes, request decoding,
// policy evaluation and current authority are never retained by these cells.
fn receipt_schema(history_version: &str, action: &str) -> Result<&'static Schema, MissionError> {
    static NAVIGATION: OnceLock<Result<Schema, MissionError>> = OnceLock::new();
    static LIFT: OnceLock<Result<Schema, MissionError>> = OnceLock::new();
    static MANIPULATION: OnceLock<Result<Schema, MissionError>> = OnceLock::new();
    static CONSTRUCTION: OnceLock<Result<Schema, MissionError>> = OnceLock::new();
    static SERVICE: OnceLock<Result<Schema, MissionError>> = OnceLock::new();
    let (source, parsed) = if [
        super::execution_service::VERSION,
        super::execution_carrier::VERSION,
    ]
    .contains(&history_version)
    {
        (SERVICE_SCHEMA, &SERVICE)
    } else if history_version == super::execution_construction::VERSION {
        (CONSTRUCTION_SCHEMA, &CONSTRUCTION)
    } else if ["pickup", "place"].contains(&action) {
        (MANIPULATION_SCHEMA, &MANIPULATION)
    } else if action == "lift" {
        (LIFT_SCHEMA, &LIFT)
    } else {
        (SCHEMA, &NAVIGATION)
    };
    parsed
        .get_or_init(|| {
            Schema::from_json_value(
                serde_json::from_str(source).map_err(|_| MissionError::InvalidStoredState)?,
            )
            .map_err(|_| MissionError::InvalidStoredState)
        })
        .as_ref()
        .map_err(|_| MissionError::InvalidStoredState)
}

pub(super) fn replay(
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    binding: &demo::SimulationSkillBinding,
    actor: Uuid,
    snapshot: &demo::SimulationDecisionSnapshot,
    bundle: &demo::SimulationCedarPolicy,
    profile_sha256: &[u8; 32],
) -> Result<(), MissionError> {
    let receipt = snapshot
        .policy_evaluation
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let value: Value = serde_json::from_slice(&receipt.request_json)
        .map_err(|_| MissionError::InvalidStoredState)?;
    // These are the original trusted gateway observations retained at commit;
    // every other request field is reconstructed from admitted mission history.
    let context = &value["context"];
    let boot = context["gateway_boot_id"]
        .as_str()
        .ok_or(MissionError::InvalidStoredState)?
        .parse()
        .map_err(|_| MissionError::InvalidStoredState)?;
    let epoch = context["run_epoch"]
        .as_str()
        .ok_or(MissionError::InvalidStoredState)?
        .parse()
        .map_err(|_| MissionError::InvalidStoredState)?;
    let safe = context["safety_clear"]
        .as_bool()
        .ok_or(MissionError::InvalidStoredState)?;
    let gateway = GatewaySession::from_authenticated_driver(
        boot,
        epoch,
        snapshot.gateway_monotonic_ns,
        snapshot.run_tick,
        !safe,
    )?;
    let expected = request_with_digest(state, profile, binding, actor, &gateway, profile_sha256)?;
    if expected != receipt.request_json || evaluate(bundle, &expected)?.receipt != *receipt {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> demo::SimulationCedarPolicy {
        demo::SimulationCedarPolicy {
            schema_version: VERSION.into(),
            policy_epoch: 1,
            execution_profile_sha256: vec![1; 32],
            cedar_schema_json: canonical_json(&serde_json::from_str(SCHEMA).unwrap()).unwrap(),
            cedar_policy_text: "permit(principal, action, resource) when { context.safety_clear };"
                .into(),
            engine_version: ENGINE.into(),
            context_mapping_version: MAPPING.into(),
            policy_name: "fresh-evaluation".into(),
            policy_version: "1".into(),
        }
    }

    fn input(clear: bool) -> Vec<u8> {
        input_for_schema(SCHEMA, "navigate", clear)
    }

    fn input_for_schema(source: &str, action: &str, clear: bool) -> Vec<u8> {
        let schema: Value = serde_json::from_str(source).unwrap();
        let fields = schema["EngramSwarm"]["actions"][action]["appliesTo"]["context"]["attributes"]
            .as_object()
            .unwrap();
        let mut context = serde_json::Map::new();
        for (name, field) in fields {
            let value = match field["type"].as_str().unwrap() {
                "String" => json!("synthetic"),
                "Long" => json!(1),
                "Boolean" => json!(clear),
                "Set" => json!([]),
                _ => panic!("unsupported fixture field"),
            };
            context.insert(name.clone(), value);
        }
        canonical_json(&json!({
            "principal": {"type": "EngramSwarm::Worker", "id": "worker"},
            "action": {"type": "EngramSwarm::Action", "id": action},
            "resource": {"type": "EngramSwarm::Robot", "id": "robot"},
            "context": context,
            "entities": []
        }))
        .unwrap()
    }

    #[test]
    fn immutable_receipt_schemas_preserve_version_selection_and_validate_each_request() {
        let cases = [
            (SCHEMA, execution_wire::VERSION, "navigate"),
            (LIFT_SCHEMA, execution_wire::VERSION, "lift"),
            (MANIPULATION_SCHEMA, execution_wire::VERSION, "pickup"),
            (
                CONSTRUCTION_SCHEMA,
                super::super::execution_construction::VERSION,
                "loaded_transport",
            ),
            (
                SERVICE_SCHEMA,
                super::super::execution_service::VERSION,
                "battery_exchange",
            ),
        ];
        let mut schemas = Vec::new();
        for (source, version, action) in cases {
            let request = input_for_schema(source, action, true);
            let receipt = demo::SimulationCedarEvaluation {
                policy_epoch: 1,
                policy_bundle_sha256: vec![1; 32],
                request_sha256: Sha256::digest(&request).to_vec(),
                request_json: request,
                result: proto::EvaluationResult::Allow as i32,
                ..Default::default()
            };
            validate_receipt(&receipt, version).unwrap();
            let schema = receipt_schema(version, action).unwrap();
            assert!(std::ptr::eq(
                schema,
                receipt_schema(version, action).unwrap()
            ));
            assert!(schemas
                .iter()
                .all(|previous| !std::ptr::eq(*previous, schema)));
            schemas.push(schema);
            let mut malformed = receipt.clone();
            let mut value: Value = serde_json::from_slice(&malformed.request_json).unwrap();
            value["context"]["safety_clear"] = json!("not-a-boolean");
            malformed.request_json = canonical_json(&value).unwrap();
            malformed.request_sha256 = Sha256::digest(&malformed.request_json).to_vec();
            assert!(validate_receipt(&malformed, version).is_err());
            malformed = receipt.clone();
            malformed.request_sha256[0] ^= 1;
            assert!(validate_receipt(&malformed, version).is_err());
            validate_receipt(&receipt, version).unwrap();
            if version == super::super::execution_service::VERSION {
                assert!(validate_receipt(&receipt, execution_wire::VERSION).is_err());
            }
        }
    }

    #[test]
    fn reused_compilation_still_evaluates_each_request_and_bundle() {
        let mut policy = bundle();
        let safe = input(true);
        let unsafe_request = input(false);
        let first = evaluate(&policy, &safe).unwrap();
        assert_eq!(first.receipt.result, proto::EvaluationResult::Allow as i32);
        let denied = evaluate(&policy, &unsafe_request).unwrap();
        assert_eq!(denied.receipt.result, proto::EvaluationResult::Deny as i32);
        assert_ne!(denied.receipt.request_sha256, first.receipt.request_sha256);
        policy.policy_epoch = 2;
        policy.cedar_policy_text = "forbid(principal, action, resource);".into();
        let changed = evaluate(&policy, &safe).unwrap();
        assert_eq!(changed.receipt.result, proto::EvaluationResult::Deny as i32);
        assert_eq!(changed.receipt.policy_epoch, 2);
        assert_ne!(changed.artifact.content_hash, first.artifact.content_hash);
        assert_eq!(evaluate(&bundle(), &safe).unwrap().receipt, first.receipt);
    }

    #[test]
    fn concurrent_distinct_bundles_cannot_share_a_verdict() {
        let threads: Vec<_> = (0..4)
            .map(|index| {
                std::thread::spawn(move || {
                    let mut policy = bundle();
                    policy.policy_epoch = index + 1;
                    let expected = if index % 2 == 0 {
                        proto::EvaluationResult::Allow
                    } else {
                        policy.cedar_policy_text = "forbid(principal, action, resource);".into();
                        proto::EvaluationResult::Deny
                    };
                    let request = input(true);
                    for _ in 0..8 {
                        let receipt = evaluate(&policy, &request).unwrap().receipt;
                        assert_eq!(receipt.result, expected as i32);
                        assert_eq!(receipt.policy_epoch, index + 1);
                        assert_eq!(
                            receipt.policy_bundle_sha256,
                            execution_wire::digest(&policy)
                        );
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
    }
}
