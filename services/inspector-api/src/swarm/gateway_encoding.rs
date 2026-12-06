//! Numeric-tag wire order shared with Python's deterministic protobuf writer.
use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use prost::Message;

// Prost orders a oneof at its lowest possible tag. Reply alternatives above
// status (10) need numeric ordering for the native authenticated wire.
#[derive(Message)]
struct LateReply {
    #[prost(uint64, tag = "1")]
    gateway_monotonic_ns: u64,
    #[prost(message, optional, tag = "10")]
    status: Option<demo::GatewayStatus>,
    #[prost(message, optional, tag = "11")]
    generation: Option<demo::GatewayGenerationState>,
    #[prost(message, optional, tag = "12")]
    frozen_cut: Option<demo::GatewayFrozenCut>,
    #[prost(message, optional, tag = "13")]
    restored: Option<demo::GatewayRestoreState>,
}

pub(super) fn canonical(frame: &demo::GatewayFrame) -> Vec<u8> {
    let Some(Payload::Reply(reply)) = &frame.payload else {
        return frame.encode_to_vec();
    };
    let (generation, frozen_cut, restored) = match &reply.result {
        Some(Reply::Generation(value)) => (Some(value.clone()), None, None),
        Some(Reply::FrozenCut(value)) => (None, Some(value.clone()), None),
        Some(Reply::Restored(value)) => (None, None, Some(value.clone())),
        _ => return frame.encode_to_vec(),
    };
    let reply = LateReply {
        gateway_monotonic_ns: reply.gateway_monotonic_ns,
        status: reply.status.clone(),
        generation,
        frozen_cut,
        restored,
    };
    let mut header = frame.clone();
    header.payload = None;
    let mut result = header.encode_to_vec();
    prost::encoding::message::encode(19, &reply, &mut result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_reply_matches_python_canonical_wire_and_separates_transport_boot() {
        let expected = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/hub/fixtures/swarm/restart_full/restore-frame.pb"
        ));
        let binding_wire = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/hub/fixtures/swarm/restart_full/restore-binding.pb"
        ));
        let frame = demo::GatewayFrame::decode(expected.as_slice()).unwrap();
        let binding = demo::SimulationRestoreBinding::decode(binding_wire.as_slice()).unwrap();
        assert_eq!(binding.encode_to_vec(), binding_wire);
        assert_eq!(canonical(&frame), expected);
        assert_ne!(frame.encode_to_vec(), expected);
        let Some(Payload::Reply(reply)) = frame.payload else {
            panic!("missing reply")
        };
        let Some(Reply::Restored(state)) = reply.result else {
            panic!("missing restore state")
        };
        assert_eq!(state.phase, demo::GatewayRestorePhase::Prepare as i32);
        assert!(state.dispatch_blocked && reply.status.unwrap().dispatch_fault);
        assert_eq!(reply.gateway_monotonic_ns, 9_007_199_254_740_993);
        assert_eq!(frame.gateway_boot_id, binding.replacement_boot_id);
        assert_ne!(
            frame.gateway_boot_id,
            binding.frozen_cut.unwrap().original_boot_id
        );
        assert_eq!(
            (binding.expected_generation, binding.next_generation),
            (1, 2)
        );
    }

    #[test]
    fn frozen_reply_matches_python_canonical_wire_and_preserves_original_boot() {
        let expected = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/hub/fixtures/swarm/restart_full/frozen-frame.pb"
        ));
        let frame = demo::GatewayFrame::decode(expected.as_slice()).unwrap();
        assert_eq!(canonical(&frame), expected);
        assert_ne!(frame.encode_to_vec(), expected);
        let Some(Payload::Reply(reply)) = frame.payload else {
            panic!("missing reply")
        };
        assert!(reply.status.unwrap().dispatch_fault);
        assert_eq!(reply.gateway_monotonic_ns, 9_007_199_254_740_993);
        let Some(Reply::FrozenCut(cut)) = reply.result else {
            panic!("missing frozen cut")
        };
        assert_eq!(cut.original_boot_id, frame.gateway_boot_id);
        assert_eq!(cut.report_cursor, 9);
        assert_eq!(cut.reports.len(), 1);
    }

    #[test]
    fn generation_reply_matches_python_canonical_wire_and_preserves_status() {
        let expected = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/hub/fixtures/swarm/g1/generation-frame.pb"
        ));
        let frame = demo::GatewayFrame::decode(expected.as_slice()).unwrap();
        assert_eq!(canonical(&frame), expected);
        // The original failure: derived oneof ordering places field 11 before 10.
        assert_ne!(frame.encode_to_vec(), expected);
        let Some(Payload::Reply(reply)) = frame.payload else {
            panic!("missing reply")
        };
        assert!(reply.status.unwrap().dispatch_fault);
        assert_eq!(reply.gateway_monotonic_ns, 9_007_199_254_740_993);
    }
}
