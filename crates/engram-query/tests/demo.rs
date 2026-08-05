use std::process::Command;

use serde_json::Value;

#[test]
fn query_plan_demo_emits_one_stable_prepared_statement_receipt() {
    let first = Command::new(env!("CARGO_BIN_EXE_engram-query-plan-demo"))
        .output()
        .expect("query-plan demo starts");
    let second = Command::new(env!("CARGO_BIN_EXE_engram-query-plan-demo"))
        .output()
        .expect("query-plan demo starts again");

    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, second.stdout);

    let receipt: Value = serde_json::from_slice(&first.stdout).expect("demo emits JSON");
    assert_eq!(receipt["authorization_requirement"], "PREAUTHORIZED_SCOPE");
    assert_eq!(receipt["scope"]["purpose"], "household");
    assert_eq!(receipt["scope"]["consumer"], "planner-v0");
    assert!(receipt["sql"]
        .as_str()
        .expect("SQL is text")
        .contains("b.subject_entity_id = ANY ($6::uuid[])"));
    assert!(!receipt["sql"]
        .as_str()
        .expect("SQL is text")
        .contains("owned_by"));
    assert_eq!(receipt["parameters"][5]["name"], "entity_hints");
    assert_eq!(receipt["parameters"][6]["name"], "predicates");
    assert_eq!(receipt["parameters"][6]["value"]["value"][0], "owned_by");
    assert_eq!(receipt["parameters"][7]["name"], "world_at");
    assert_eq!(receipt["parameters"][8]["name"], "max_items");
}
