use std::process::Command;

use serde_json::Value;

#[test]
fn decision_demo_emits_stable_tied_json_receipts() {
    let first = Command::new(env!("CARGO_BIN_EXE_engram-decision-demo"))
        .output()
        .expect("decision demo starts");
    let second = Command::new(env!("CARGO_BIN_EXE_engram-decision-demo"))
        .output()
        .expect("decision demo starts again");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, second.stdout);

    let lines = String::from_utf8(first.stdout).expect("demo output is UTF-8");
    let receipts = lines
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("one JSON object per line"))
        .collect::<Vec<_>>();
    assert_eq!(receipts.len(), 3);

    assert_eq!(receipts[0]["scenario"], "known_bob");
    assert_eq!(receipts[0]["decision"]["final_decision"], "USE");
    assert_eq!(
        receipts[0]["decision"]["input"]["request"]["now"],
        "1700000000000"
    );
    assert_eq!(receipts[0]["commit"]["committed_at"], "1700000001000");
    assert_eq!(receipts[0]["outcome"]["status"], "SUCCEEDED");
    assert_eq!(
        receipts[0]["outcome"]["proposal_id"],
        receipts[0]["commit"]["proposal_id"]
    );
    assert_eq!(
        receipts[0]["outcome"]["decision_id"],
        receipts[0]["commit"]["decision_id"]
    );

    assert_eq!(receipts[1]["scenario"], "disputed_owner");
    assert_eq!(receipts[1]["decision"]["final_decision"], "INSPECT");
    assert_eq!(receipts[2]["scenario"], "policy_denied");
    assert_eq!(receipts[2]["decision"]["final_decision"], "DENY");
    assert_eq!(
        receipts[2]["decision"]["reason_codes"],
        serde_json::json!(["POLICY_DENIED"])
    );
}
