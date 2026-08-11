#![allow(deprecated)]

use engram_core::proto::{
    AppendEventsRequest, AppendEventsResponse, Compression, EventAdmissionScope,
    EventAppendReasonCode, EventAppendResult, EventAppendStatus,
};

#[test]
fn generated_append_contract_carries_exact_wires_and_explicit_receipt_state() {
    let request = AppendEventsRequest {
        context: None,
        robot_boot_id: vec![0x42; 16],
        events: Vec::new(),
        compression: Compression::None as i32,
        batch_hash: vec![0x24; 32],
        event_wires: vec![vec![0x08, 0x01]],
    };
    assert_eq!(request.event_wires, [vec![0x08, 0x01]]);
    assert!(request.events.is_empty());

    let result = EventAppendResult {
        event_id: vec![0x11; 16],
        status: EventAppendStatus::Rejected as i32,
        error: None,
        reason_code: EventAppendReasonCode::InvalidEnvelope as i32,
        admission_scope: EventAdmissionScope::LocalDevelopmentOnly as i32,
    };
    assert_eq!(
        result.reason_code,
        EventAppendReasonCode::InvalidEnvelope as i32
    );
    assert_eq!(
        result.admission_scope,
        EventAdmissionScope::LocalDevelopmentOnly as i32
    );

    let response = AppendEventsResponse {
        results: vec![result],
        highest_durable_source_sequence: 0,
        update_hints: Vec::new(),
        server_time: None,
    };
    assert_eq!(response.highest_durable_source_sequence, 0);
}
