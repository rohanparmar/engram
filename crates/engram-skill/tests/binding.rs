use std::collections::{BTreeMap, BTreeSet};

use engram_skill::{
    bind, BindingError, Checkpoint, Constraint, EmbodimentRequirements, ExecutionTarget, Procedure,
    RobotManifest, SafetyClass, SemanticPredicate, SkillContract, SkillSlot,
};

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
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
            ("owner".to_owned(), "Person".to_owned()),
        ]),
        preconditions: vec![
            SemanticPredicate::new("identity_resolved", &["$item"]),
            SemanticPredicate::new("owner_resolved", &["$item", "$owner"]),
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
                SafetyClass::LowRisk,
            ),
            SkillSlot::required("grasp", "held($item)", SafetyClass::Protected),
            SkillSlot::required("navigate", "robot_at($destination)", SafetyClass::Protected),
            SkillSlot::optional(
                "open_container",
                "container_open($destination)",
                SafetyClass::Protected,
            ),
            SkillSlot::required(
                "place",
                "probable_located_in($item,$destination)",
                SafetyClass::Protected,
            ),
            SkillSlot::required(
                "verify_postcondition",
                "located_in($item,$destination)",
                SafetyClass::LowRisk,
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
                vec![
                    "reobserve".to_owned(),
                    "choose_alternative_grasp".to_owned(),
                ],
            ),
        ]),
        embodiment_requirements: EmbodimentRequirements {
            mobility: true,
            manipulation: true,
            minimum_payload_grams: 1_000,
            required_sensors: set(&["rgb"]),
        },
        demonstration_refs: vec!["episode_711".to_owned(), "episode_902".to_owned()],
        validity_conditions: vec![
            "equipment_version >= 3".to_owned(),
            "object_class != hazardous".to_owned(),
        ],
    }
}

fn skill(id: &str, effect: &str, sensors: &[&str], safety_class: SafetyClass) -> SkillContract {
    SkillContract {
        skill_id: id.to_owned(),
        version: "1".to_owned(),
        effects: set(&[effect]),
        required_sensors: set(sensors),
        safety_class,
        cancellation: "bounded_stop".to_owned(),
        embodiment_payload: BTreeMap::from([
            ("controller_gain".to_owned(), "robot-local".to_owned()),
            ("joint_trajectory".to_owned(), "robot-local".to_owned()),
        ]),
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
            skill(
                "parallel_jaw_place",
                "probable_located_in($item,$destination)",
                &[],
                SafetyClass::Protected,
            ),
            skill(
                "camera_verify",
                "located_in($item,$destination)",
                &["rgb"],
                SafetyClass::LowRisk,
            ),
            skill(
                "differential_drive_nav",
                "robot_at($destination)",
                &[],
                SafetyClass::Protected,
            ),
            skill(
                "camera_detect",
                "identity_verified($item)",
                &["rgb"],
                SafetyClass::LowRisk,
            ),
            skill(
                "parallel_jaw_grasp",
                "held($item)",
                &[],
                SafetyClass::Protected,
            ),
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
            skill("vacuum_pick", "held($item)", &[], SafetyClass::Protected),
            skill(
                "depth_segment",
                "identity_verified($item)",
                &["depth"],
                SafetyClass::LowRisk,
            ),
            skill(
                "omni_nav",
                "robot_at($destination)",
                &[],
                SafetyClass::Protected,
            ),
            skill(
                "vacuum_release",
                "probable_located_in($item,$destination)",
                &[],
                SafetyClass::Protected,
            ),
            skill(
                "depth_verify",
                "located_in($item,$destination)",
                &["depth"],
                SafetyClass::LowRisk,
            ),
        ],
    }
}

#[test]
fn one_semantic_procedure_binds_to_two_different_robot_bodies() {
    let procedure = procedure();
    let bound_a = bind(&procedure, &robot_a(), ExecutionTarget::BehaviorTreeCpp).unwrap();
    let bound_b = bind(&procedure, &robot_b(), ExecutionTarget::BehaviorTreeCpp).unwrap();

    assert_eq!(bound_a.procedure_id(), procedure.procedure_id);
    assert_eq!(bound_b.procedure_id(), procedure.procedure_id);
    assert_eq!(bound_a.procedure_version(), "7");
    assert_eq!(bound_b.procedure_version(), "7");
    assert_eq!(
        bound_a.source_procedure_hash(),
        bound_b.source_procedure_hash()
    );
    assert_ne!(bound_a.binding_hash(), bound_b.binding_hash());

    assert_eq!(
        bound_a.skill_ids(),
        [
            "camera_detect",
            "parallel_jaw_grasp",
            "differential_drive_nav",
            "parallel_jaw_place",
            "camera_verify",
        ]
    );
    assert_eq!(
        bound_b.skill_ids(),
        [
            "depth_segment",
            "vacuum_pick",
            "omni_nav",
            "vacuum_release",
            "depth_verify",
        ]
    );

    for bound in [&bound_a, &bound_b] {
        let document = bound.target_document();
        assert!(document.contains("MemorySnapshotCurrent"));
        assert!(document.contains("AuthorizationCurrent"));
        assert!(document.contains("held($item)"));
        assert!(document.contains("located_in($item,$destination)"));
        assert!(!document.contains("controller_gain"));
        assert!(!document.contains("joint_trajectory"));
        assert!(!document.contains("actuator_command"));
        assert_eq!(bound.omitted_optional_slots(), ["open_container"]);
    }
}

#[test]
fn robot_skill_order_does_not_change_the_binding_receipt() {
    let procedure = procedure();
    let robot = robot_a();
    let expected = bind(&procedure, &robot, ExecutionTarget::BehaviorTreeCpp).unwrap();
    let mut reordered = robot;
    reordered.skills.reverse();
    let actual = bind(&procedure, &reordered, ExecutionTarget::BehaviorTreeCpp).unwrap();

    assert_eq!(actual, expected);
}

#[test]
fn incompatible_robot_fails_closed_with_typed_reasons() {
    let mut robot = robot_b();
    robot.manipulation = false;
    robot.maximum_payload_grams = 500;
    robot.sensors.remove("rgb");
    robot
        .skills
        .retain(|skill| !skill.effects.contains("held($item)"));

    let error = bind(&procedure(), &robot, ExecutionTarget::BehaviorTreeCpp).unwrap_err();
    assert_eq!(
        error,
        BindingError::IncompatibleRobot {
            reasons: vec![
                "manipulation capability required".to_owned(),
                "minimum payload 1000g exceeds robot payload 500g".to_owned(),
                "required sensor missing: rgb".to_owned(),
                "required slot has no compatible skill: grasp -> held($item)".to_owned(),
            ],
        }
    );
}

#[test]
fn higher_safety_class_cannot_satisfy_a_slot() {
    let mut robot = robot_a();
    robot
        .skills
        .retain(|skill| skill.skill_id != "camera_detect");
    robot.skills.push(skill(
        "unsafe_detector",
        "identity_verified($item)",
        &["rgb"],
        SafetyClass::Protected,
    ));

    let error = bind(&procedure(), &robot, ExecutionTarget::BehaviorTreeCpp).unwrap_err();
    assert_eq!(
        error,
        BindingError::IncompatibleRobot {
            reasons: vec![
                "required slot has no compatible skill: inspect_item -> identity_verified($item)"
                    .to_owned(),
            ],
        }
    );
}
