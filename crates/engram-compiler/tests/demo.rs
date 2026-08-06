use std::process::Command;

use serde_json::Value;

#[test]
fn memory_compiler_demo_emits_three_stable_tied_views() {
    let first = Command::new(env!("CARGO_BIN_EXE_engram-memory-compiler-demo"))
        .output()
        .expect("memory-compiler demo starts");
    let second = Command::new(env!("CARGO_BIN_EXE_engram-memory-compiler-demo"))
        .output()
        .expect("memory-compiler demo starts again");

    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, second.stdout);

    let receipt: Value = serde_json::from_slice(&first.stdout).expect("demo emits JSON");
    assert_eq!(
        receipt["structured"]["beliefs"].as_array().unwrap().len(),
        2
    );
    assert!(receipt["planner_text"]
        .as_str()
        .unwrap()
        .contains("DISPUTED"));
    assert_eq!(
        receipt["blackboard"]["entries"]["memory.01920000-0000-7000-8000-000000000701.owned_by"]
            ["actionability"]["memory_actionable"],
        false
    );
    assert_eq!(
        receipt["blackboard"]["entries"]["memory.01920000-0000-7000-8000-000000000701.located_in"]
            ["actionability"]["memory_actionable"],
        true
    );
    assert_eq!(
        receipt["recommended_verification"],
        serde_json::json!(["ASK_OWNER"])
    );
}
