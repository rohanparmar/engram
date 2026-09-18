//! Numeric-tag wire order shared with Python's deterministic protobuf writer.
use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use prost::Message;

// Prost orders a oneof at its lowest possible tag. Generation (11) is the
// first reply alternative above status (10), so its ordinary derived encoding
// differs from the native canonical wire. Keep generated contracts untouched.
#[derive(Message)]
struct GenerationReply {
    #[prost(uint64, tag = "1")]
    gateway_monotonic_ns: u64,
    #[prost(message, optional, tag = "10")]
    status: Option<demo::GatewayStatus>,
    #[prost(message, optional, tag = "11")]
    generation: Option<demo::GatewayGenerationState>,
}

pub(super) fn canonical(frame: &demo::GatewayFrame) -> Vec<u8> {
    let Some(Payload::Reply(reply)) = &frame.payload else {
        return frame.encode_to_vec();
    };
    let Some(Reply::Generation(generation)) = &reply.result else {
        return frame.encode_to_vec();
    };
    let reply = GenerationReply {
        gateway_monotonic_ns: reply.gateway_monotonic_ns,
        status: reply.status.clone(),
        generation: Some(generation.clone()),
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
