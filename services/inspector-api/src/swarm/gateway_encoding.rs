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
}

pub(super) fn canonical(frame: &demo::GatewayFrame) -> Vec<u8> {
    let Some(Payload::Reply(reply)) = &frame.payload else {
        return frame.encode_to_vec();
    };
    let (generation, frozen_cut) = match &reply.result {
        Some(Reply::Generation(value)) => (Some(value.clone()), None),
        Some(Reply::FrozenCut(value)) => (None, Some(value.clone())),
        _ => return frame.encode_to_vec(),
    };
    let reply = LateReply {
        gateway_monotonic_ns: reply.gateway_monotonic_ns,
        status: reply.status.clone(),
        generation,
        frozen_cut,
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
    fn frozen_reply_matches_python_canonical_wire_and_preserves_original_boot() {
        let expected = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/swarm/restart_full/frozen-frame.pb"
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
            "/../../tests/swarm/g1/generation-frame.pb"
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
