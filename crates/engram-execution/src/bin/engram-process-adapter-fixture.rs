use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use engram_execution::{ProcessRunReport, ProcessRunRequest, RobotRunEvent};

fn main() {
    let request: ProcessRunRequest =
        serde_json::from_reader(io::stdin().lock()).expect("request is valid JSON");

    if request.idempotency_key == "process-malformed" {
        io::stdout()
            .lock()
            .write_all(b"{")
            .expect("fixture writes malformed report");
        return;
    }
    if request.idempotency_key == "process-timeout" {
        thread::sleep(Duration::from_millis(250));
    }

    let mut events = Vec::new();
    for step in &request.steps {
        let failed_grasp = request.robot_id == "robot_b" && step.slot == "grasp";
        if failed_grasp {
            let failure_code = "grasp_failed".to_owned();
            events.push(RobotRunEvent::Step {
                slot: step.slot.clone(),
                skill_id: step.skill_id.clone(),
                skill_version: step.skill_version.clone(),
                attempt: 1,
                observed_effects: Vec::new(),
                failure_code: Some(failure_code.clone()),
            });
            events.push(RobotRunEvent::Recovery {
                actions: request
                    .failure_recovery
                    .get(&failure_code)
                    .cloned()
                    .unwrap_or_default(),
                failure_code,
            });
        }
        events.push(RobotRunEvent::Step {
            slot: step.slot.clone(),
            skill_id: step.skill_id.clone(),
            skill_version: step.skill_version.clone(),
            attempt: u32::from(failed_grasp) + 1,
            observed_effects: vec![step.required_effect.clone()],
            failure_code: None,
        });
    }

    let mut report = ProcessRunReport {
        protocol_version: request.protocol_version,
        idempotency_key: request.idempotency_key,
        decision_execution_id: request.decision_execution_id,
        decision_snapshot_hash: request.decision_snapshot_hash,
        procedure_id: request.procedure_id,
        procedure_version: request.procedure_version,
        source_procedure_hash: request.source_procedure_hash,
        target_binding_hash: request.target_binding_hash,
        robot_id: request.robot_id,
        robot_manifest_version: request.robot_manifest_version,
        adapter_id: request.adapter_id,
        adapter_version: request.adapter_version,
        events,
    };
    if report.idempotency_key == "process-wrong-identity" {
        report.target_binding_hash.push_str("-wrong");
    }

    serde_json::to_writer(io::stdout().lock(), &report).expect("fixture report serializes");
}
