//! Deterministic binding of embodiment-neutral procedures to robot-local skills.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::error::Error;
use std::fmt::{self, Write as _};

use serde::Serialize;

const PROCEDURE_HASH_DOMAIN: &str = "engram.skill.procedure.v0";
const BINDING_HASH_DOMAIN: &str = "engram.skill.binding.v0";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SafetyClass {
    LowRisk,
    Protected,
    Hazardous,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecutionTarget {
    BehaviorTreeCpp,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SemanticPredicate {
    pub predicate: String,
    pub args: Vec<String>,
}

impl SemanticPredicate {
    #[must_use]
    pub fn new(predicate: &str, args: &[&str]) -> Self {
        Self {
            predicate: predicate.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    #[must_use]
    pub fn expression(&self) -> String {
        format!("{}({})", self.predicate, self.args.join(","))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Constraint {
    pub id: String,
    pub expression: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SkillSlot {
    pub slot: String,
    pub required_effect: String,
    pub optional: bool,
    pub maximum_safety_class: SafetyClass,
}

impl SkillSlot {
    #[must_use]
    pub fn required(slot: &str, effect: &str, maximum_safety_class: SafetyClass) -> Self {
        Self {
            slot: slot.to_owned(),
            required_effect: effect.to_owned(),
            optional: false,
            maximum_safety_class,
        }
    }

    #[must_use]
    pub fn optional(slot: &str, effect: &str, maximum_safety_class: SafetyClass) -> Self {
        Self {
            slot: slot.to_owned(),
            required_effect: effect.to_owned(),
            optional: true,
            maximum_safety_class,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Checkpoint {
    pub after_slot: String,
    pub verify: String,
}

impl Checkpoint {
    #[must_use]
    pub fn new(after_slot: &str, verify: &str) -> Self {
        Self {
            after_slot: after_slot.to_owned(),
            verify: verify.to_owned(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EmbodimentRequirements {
    pub mobility: bool,
    pub manipulation: bool,
    pub minimum_payload_grams: u64,
    pub required_sensors: BTreeSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Procedure {
    pub procedure_id: String,
    pub version: String,
    pub name: String,
    pub goal: SemanticPredicate,
    pub parameters: BTreeMap<String, String>,
    pub preconditions: Vec<SemanticPredicate>,
    pub constraints: Vec<Constraint>,
    pub skill_slots: Vec<SkillSlot>,
    pub checkpoints: Vec<Checkpoint>,
    pub failure_recovery: BTreeMap<String, Vec<String>>,
    pub embodiment_requirements: EmbodimentRequirements,
    pub demonstration_refs: Vec<String>,
    pub validity_conditions: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SkillContract {
    pub skill_id: String,
    pub version: String,
    pub effects: BTreeSet<String>,
    pub required_sensors: BTreeSet<String>,
    pub safety_class: SafetyClass,
    pub cancellation: String,
    /// Robot-local payload retained in the manifest but never copied into a bound procedure.
    pub embodiment_payload: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RobotManifest {
    pub robot_id: String,
    pub version: String,
    pub mobility: bool,
    pub manipulation: bool,
    pub maximum_payload_grams: u64,
    pub sensors: BTreeSet<String>,
    pub skills: Vec<SkillContract>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SlotBinding {
    slot: String,
    required_effect: String,
    skill_id: String,
    skill_version: String,
    safety_class: SafetyClass,
}

impl SlotBinding {
    #[must_use]
    pub fn slot(&self) -> &str {
        &self.slot
    }

    #[must_use]
    pub fn required_effect(&self) -> &str {
        &self.required_effect
    }

    #[must_use]
    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }

    #[must_use]
    pub fn skill_version(&self) -> &str {
        &self.skill_version
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BoundProcedure {
    procedure_id: String,
    procedure_version: String,
    source_procedure_hash: String,
    robot_id: String,
    robot_manifest_version: String,
    execution_target: ExecutionTarget,
    goal: SemanticPredicate,
    preconditions: Vec<SemanticPredicate>,
    constraints: Vec<Constraint>,
    bindings: Vec<SlotBinding>,
    omitted_optional_slots: Vec<String>,
    checkpoints: Vec<Checkpoint>,
    failure_recovery: BTreeMap<String, Vec<String>>,
    validity_conditions: Vec<String>,
    target_document: String,
    binding_hash: String,
}

impl BoundProcedure {
    #[must_use]
    pub fn procedure_id(&self) -> &str {
        &self.procedure_id
    }

    #[must_use]
    pub fn procedure_version(&self) -> &str {
        &self.procedure_version
    }

    #[must_use]
    pub fn source_procedure_hash(&self) -> &str {
        &self.source_procedure_hash
    }

    #[must_use]
    pub fn binding_hash(&self) -> &str {
        &self.binding_hash
    }

    #[must_use]
    pub fn robot_id(&self) -> &str {
        &self.robot_id
    }

    #[must_use]
    pub fn robot_manifest_version(&self) -> &str {
        &self.robot_manifest_version
    }

    #[must_use]
    pub fn goal_expression(&self) -> String {
        self.goal.expression()
    }

    #[must_use]
    pub fn bindings(&self) -> &[SlotBinding] {
        &self.bindings
    }

    #[must_use]
    pub fn checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }

    #[must_use]
    pub fn failure_recovery(&self) -> &BTreeMap<String, Vec<String>> {
        &self.failure_recovery
    }

    #[must_use]
    pub fn target_document(&self) -> &str {
        &self.target_document
    }

    #[must_use]
    pub fn skill_ids(&self) -> Vec<&str> {
        self.bindings
            .iter()
            .map(|binding| binding.skill_id.as_str())
            .collect()
    }

    #[must_use]
    pub fn omitted_optional_slots(&self) -> Vec<&str> {
        self.omitted_optional_slots
            .iter()
            .map(String::as_str)
            .collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BindingError {
    InvalidDefinition { reasons: Vec<String> },
    IncompatibleRobot { reasons: Vec<String> },
}

impl fmt::Display for BindingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (label, reasons) = match self {
            Self::InvalidDefinition { reasons } => ("invalid Skill IR definition", reasons),
            Self::IncompatibleRobot { reasons } => ("robot is incompatible", reasons),
        };
        write!(formatter, "{label}: {}", reasons.join("; "))
    }
}

impl Error for BindingError {}

/// Bind one semantic procedure to one robot manifest without copying robot-local payloads.
///
/// # Errors
///
/// Returns [`BindingError::InvalidDefinition`] when either input violates the
/// prototype contract, or [`BindingError::IncompatibleRobot`] when the robot
/// cannot safely satisfy the procedure's embodiment and skill requirements.
pub fn bind(
    procedure: &Procedure,
    robot: &RobotManifest,
    execution_target: ExecutionTarget,
) -> Result<BoundProcedure, BindingError> {
    let definition_errors = validate_definitions(procedure, robot);
    if !definition_errors.is_empty() {
        return Err(BindingError::InvalidDefinition {
            reasons: definition_errors,
        });
    }

    let mut incompatibilities = Vec::new();
    let requirements = &procedure.embodiment_requirements;
    if requirements.mobility && !robot.mobility {
        incompatibilities.push("mobility capability required".to_owned());
    }
    if requirements.manipulation && !robot.manipulation {
        incompatibilities.push("manipulation capability required".to_owned());
    }
    if requirements.minimum_payload_grams > robot.maximum_payload_grams {
        incompatibilities.push(format!(
            "minimum payload {}g exceeds robot payload {}g",
            requirements.minimum_payload_grams, robot.maximum_payload_grams
        ));
    }
    for sensor in requirements.required_sensors.difference(&robot.sensors) {
        incompatibilities.push(format!("required sensor missing: {sensor}"));
    }

    let mut bindings = Vec::new();
    let mut omitted_optional_slots = Vec::new();
    for slot in &procedure.skill_slots {
        let mut candidates = robot
            .skills
            .iter()
            .filter(|skill| skill.effects.contains(&slot.required_effect))
            .filter(|skill| skill.required_sensors.is_subset(&robot.sensors))
            .filter(|skill| skill.safety_class <= slot.maximum_safety_class)
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            (&left.skill_id, &left.version).cmp(&(&right.skill_id, &right.version))
        });

        if let Some(skill) = candidates.first() {
            bindings.push(SlotBinding {
                slot: slot.slot.clone(),
                required_effect: slot.required_effect.clone(),
                skill_id: skill.skill_id.clone(),
                skill_version: skill.version.clone(),
                safety_class: skill.safety_class,
            });
        } else if slot.optional {
            omitted_optional_slots.push(slot.slot.clone());
        } else {
            incompatibilities.push(format!(
                "required slot has no compatible skill: {} -> {}",
                slot.slot, slot.required_effect
            ));
        }
    }

    if !incompatibilities.is_empty() {
        return Err(BindingError::IncompatibleRobot {
            reasons: incompatibilities,
        });
    }

    let source_procedure_hash = content_hash(PROCEDURE_HASH_DOMAIN, procedure)?;
    let target_document = behavior_tree_document(procedure, &bindings);
    let receipt = BindingReceipt {
        procedure_id: &procedure.procedure_id,
        procedure_version: &procedure.version,
        source_procedure_hash: &source_procedure_hash,
        robot_id: &robot.robot_id,
        robot_manifest_version: &robot.version,
        execution_target,
        bindings: &bindings,
        omitted_optional_slots: &omitted_optional_slots,
        checkpoints: &procedure.checkpoints,
        failure_recovery: &procedure.failure_recovery,
        validity_conditions: &procedure.validity_conditions,
        target_document: &target_document,
    };
    let binding_hash = content_hash(BINDING_HASH_DOMAIN, &receipt)?;

    Ok(BoundProcedure {
        procedure_id: procedure.procedure_id.clone(),
        procedure_version: procedure.version.clone(),
        source_procedure_hash,
        robot_id: robot.robot_id.clone(),
        robot_manifest_version: robot.version.clone(),
        execution_target,
        goal: procedure.goal.clone(),
        preconditions: procedure.preconditions.clone(),
        constraints: procedure.constraints.clone(),
        bindings,
        omitted_optional_slots,
        checkpoints: procedure.checkpoints.clone(),
        failure_recovery: procedure.failure_recovery.clone(),
        validity_conditions: procedure.validity_conditions.clone(),
        target_document,
        binding_hash,
    })
}

#[derive(Serialize)]
struct BindingReceipt<'a> {
    procedure_id: &'a str,
    procedure_version: &'a str,
    source_procedure_hash: &'a str,
    robot_id: &'a str,
    robot_manifest_version: &'a str,
    execution_target: ExecutionTarget,
    bindings: &'a [SlotBinding],
    omitted_optional_slots: &'a [String],
    checkpoints: &'a [Checkpoint],
    failure_recovery: &'a BTreeMap<String, Vec<String>>,
    validity_conditions: &'a [String],
    target_document: &'a str,
}

fn content_hash<T: Serialize>(domain: &str, value: &T) -> Result<String, BindingError> {
    let bytes = serde_json::to_vec(value).map_err(|_| BindingError::InvalidDefinition {
        reasons: vec!["Skill IR cannot be encoded deterministically".to_owned()],
    })?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(&bytes);
    Ok(hasher.finalize().to_hex().to_string())
}

fn validate_definitions(procedure: &Procedure, robot: &RobotManifest) -> Vec<String> {
    let mut errors = Vec::new();
    require_non_empty(&procedure.procedure_id, "procedure_id", &mut errors);
    require_non_empty(&procedure.version, "procedure version", &mut errors);
    require_non_empty(&procedure.name, "procedure name", &mut errors);
    validate_predicate(&procedure.goal, "goal", &mut errors);

    let mut slots = HashSet::new();
    for slot in &procedure.skill_slots {
        require_non_empty(&slot.slot, "skill slot", &mut errors);
        require_non_empty(&slot.required_effect, "skill slot effect", &mut errors);
        if !slots.insert(slot.slot.as_str()) {
            errors.push(format!("duplicate skill slot: {}", slot.slot));
        }
    }
    for checkpoint in &procedure.checkpoints {
        if !slots.contains(checkpoint.after_slot.as_str()) {
            errors.push(format!(
                "checkpoint refers to unknown slot: {}",
                checkpoint.after_slot
            ));
        }
        require_non_empty(&checkpoint.verify, "checkpoint verification", &mut errors);
    }
    for (index, precondition) in procedure.preconditions.iter().enumerate() {
        validate_predicate(precondition, &format!("precondition[{index}]"), &mut errors);
    }

    require_non_empty(&robot.robot_id, "robot_id", &mut errors);
    require_non_empty(&robot.version, "robot manifest version", &mut errors);
    let mut skill_versions = HashSet::new();
    for skill in &robot.skills {
        require_non_empty(&skill.skill_id, "skill_id", &mut errors);
        require_non_empty(&skill.version, "skill version", &mut errors);
        require_non_empty(
            &skill.cancellation,
            "skill cancellation behavior",
            &mut errors,
        );
        if skill.effects.is_empty() {
            errors.push(format!("skill has no effects: {}", skill.skill_id));
        }
        if !skill_versions.insert((skill.skill_id.as_str(), skill.version.as_str())) {
            errors.push(format!(
                "duplicate robot skill version: {}@{}",
                skill.skill_id, skill.version
            ));
        }
    }
    errors
}

fn validate_predicate(value: &SemanticPredicate, path: &str, errors: &mut Vec<String>) {
    require_non_empty(&value.predicate, &format!("{path} predicate"), errors);
    for (index, arg) in value.args.iter().enumerate() {
        require_non_empty(arg, &format!("{path} arg[{index}]"), errors);
    }
}

fn require_non_empty(value: &str, path: &str, errors: &mut Vec<String>) {
    if value.trim().is_empty() {
        errors.push(format!("{path} must not be empty"));
    }
}

fn behavior_tree_document(procedure: &Procedure, bindings: &[SlotBinding]) -> String {
    let mut document = String::new();
    document.push_str("<root BTCPP_format=\"4\">\n");
    writeln!(
        document,
        "  <BehaviorTree ID=\"{}@{}\">",
        escape_xml(&procedure.procedure_id),
        escape_xml(&procedure.version)
    )
    .expect("writing to a String cannot fail");
    writeln!(
        document,
        "    <Sequence name=\"{}\">",
        escape_xml(&procedure.goal.expression())
    )
    .expect("writing to a String cannot fail");
    document.push_str("      <Condition ID=\"MemorySnapshotCurrent\" />\n");
    document.push_str("      <Condition ID=\"AuthorizationCurrent\" />\n");
    for binding in bindings {
        writeln!(
            document,
            "      <Action ID=\"{}\" slot=\"{}\" required_effect=\"{}\" />",
            escape_xml(&binding.skill_id),
            escape_xml(&binding.slot),
            escape_xml(&binding.required_effect)
        )
        .expect("writing to a String cannot fail");
        for checkpoint in procedure
            .checkpoints
            .iter()
            .filter(|checkpoint| checkpoint.after_slot == binding.slot)
        {
            writeln!(
                document,
                "      <Condition ID=\"EngramCheckpoint\" verify=\"{}\" />",
                escape_xml(&checkpoint.verify)
            )
            .expect("writing to a String cannot fail");
        }
    }
    document.push_str("    </Sequence>\n");
    document.push_str("  </BehaviorTree>\n");
    document.push_str("</root>\n");
    document
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
