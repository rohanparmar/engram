use std::process::Command;

#[test]
fn two_robot_demo_is_deterministic_and_keeps_embodiment_payload_local() {
    let executable = env!("CARGO_BIN_EXE_engram-skill-demo");
    let first = Command::new(executable).output().unwrap();
    let second = Command::new(executable).output().unwrap();
    assert!(first.status.success());
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);

    let receipt: serde_json::Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(receipt["capability"], "SKILL_IR_TWO_ROBOT_REUSE");
    assert_eq!(receipt["procedure_id"], "put_away_personal_item");
    assert_eq!(receipt["procedure_version"], "7");
    assert_eq!(receipt["same_semantic_procedure"], true);
    assert_eq!(receipt["robot_local_payload_transferred"], false);
    assert_eq!(
        receipt["robot_a"]["source_procedure_hash"],
        receipt["robot_b"]["source_procedure_hash"]
    );
    assert_ne!(
        receipt["robot_a"]["binding_hash"],
        receipt["robot_b"]["binding_hash"]
    );

    let text = String::from_utf8(first.stdout).unwrap();
    assert!(text.contains("parallel_jaw_grasp"));
    assert!(text.contains("vacuum_pick"));
    assert!(!text.contains("actuator_command"));
    assert!(!text.contains("controller_gain"));
}
