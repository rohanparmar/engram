use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use engram_skill::{
    bind, Checkpoint, Constraint, EmbodimentRequirements, ExecutionTarget, Procedure,
    RobotManifest, SafetyClass, SemanticPredicate, SkillContract, SkillSlot,
};
use serde_json::json;

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn skill(id: &str, effect: &str, sensor: &str) -> SkillContract {
    SkillContract {
        skill_id: id.to_owned(),
        version: "1".to_owned(),
        effects: set(&[effect]),
        required_sensors: if sensor.is_empty() {
            BTreeSet::new()
        } else {
            set(&[sensor])
        },
        safety_class: SafetyClass::Protected,
        cancellation: "bounded_stop".to_owned(),
        embodiment_payload: BTreeMap::from([
            ("actuator_command".to_owned(), "robot-local".to_owned()),
            ("controller_gain".to_owned(), "robot-local".to_owned()),
        ]),
    }
}

fn procedure() -> Procedure {
    Procedure {
        procedure_id: "put_away_personal_item".to_owned(),
        version: "7".to_owned(),
        name: "Put away a personal item".to_owned(),
        goal: SemanticPredicate::new("located_in", &["$item", "$destination"]),
        parameters: BTreeMap::from([
            ("destination".to_owned(), "Container".to_owned()),
            ("item".to_owned(), "Object".to_owned()),
        ]),
        preconditions: vec![
            SemanticPredicate::new("identity_resolved", &["$item"]),
            SemanticPredicate::new("access_authorized", &["$destination"]),
        ],
        constraints: vec![Constraint {
            id: "private_space".to_owned(),
            expression: "do_not_enter_without_current_authority".to_owned(),
        }],
        skill_slots: vec![
            SkillSlot::required(
                "inspect_item",
                "identity_verified($item)",
                SafetyClass::Protected,
            ),
            SkillSlot::required("grasp", "held($item)", SafetyClass::Protected),
            SkillSlot::required("navigate", "robot_at($destination)", SafetyClass::Protected),
            SkillSlot::required(
                "place",
                "located_in($item,$destination)",
                SafetyClass::Protected,
            ),
        ],
        checkpoints: vec![
            Checkpoint::new("grasp", "held($item)"),
            Checkpoint::new("place", "located_in($item,$destination)"),
        ],
        failure_recovery: BTreeMap::from([
            (
                "authority_missing".to_owned(),
                vec!["ask_authorized_person".to_owned(), "abstain".to_owned()],
            ),
            (
                "grasp_failed".to_owned(),
                vec!["reobserve".to_owned(), "alternative_grasp".to_owned()],
            ),
        ]),
        embodiment_requirements: EmbodimentRequirements {
            mobility: true,
            manipulation: true,
            minimum_payload_grams: 1_000,
            required_sensors: set(&["rgb"]),
        },
        demonstration_refs: vec!["episode_711".to_owned()],
        validity_conditions: vec!["object_class != hazardous".to_owned()],
    }
}

fn robot_a() -> RobotManifest {
    RobotManifest {
        robot_id: "robot_a".to_owned(),
        version: "manifest-a3".to_owned(),
        mobility: true,
        manipulation: true,
        maximum_payload_grams: 2_000,
        sensors: set(&["rgb"]),
        skills: vec![
            skill("parallel_jaw_grasp", "held($item)", ""),
            skill("differential_drive_nav", "robot_at($destination)", ""),
            skill("parallel_jaw_place", "located_in($item,$destination)", ""),
            skill("rgb_inspect", "identity_verified($item)", "rgb"),
        ],
    }
}

fn robot_b() -> RobotManifest {
    RobotManifest {
        robot_id: "robot_b".to_owned(),
        version: "manifest-b9".to_owned(),
        mobility: true,
        manipulation: true,
        maximum_payload_grams: 1_500,
        sensors: set(&["depth", "rgb"]),
        skills: vec![
            skill("depth_inspect", "identity_verified($item)", "depth"),
            skill("vacuum_pick", "held($item)", ""),
            skill("omni_nav", "robot_at($destination)", ""),
            skill("vacuum_release", "located_in($item,$destination)", ""),
        ],
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let procedure = procedure();
    let robot_a = robot_a();
    let robot_b = robot_b();
    let bound_a = bind(&procedure, &robot_a, ExecutionTarget::BehaviorTreeCpp)?;
    let bound_b = bind(&procedure, &robot_b, ExecutionTarget::BehaviorTreeCpp)?;
    let receipt = json!({
        "capability": "SKILL_IR_TWO_ROBOT_REUSE",
        "procedure_id": procedure.procedure_id,
        "procedure_version": procedure.version,
        "same_semantic_procedure": bound_a.source_procedure_hash() == bound_b.source_procedure_hash(),
        "robot_local_payload_transferred": false,
        "robot_a": bound_a,
        "robot_b": bound_b,
    });
    println!("{}", serde_json::to_string(&receipt)?);
    Ok(())
}
