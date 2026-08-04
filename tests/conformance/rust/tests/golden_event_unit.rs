use prost::Message;

#[allow(clippy::all, clippy::pedantic, dead_code)]
mod generated {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../gen/rust/engram/v1/engram.v1.rs"
    ));
}

use generated::EventEnvelope;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../fixtures/golden_event.pb");

#[test]
fn generated_binding_decodes_frozen_event_without_scalar_presence_loss() {
    let event = EventEnvelope::decode(GOLDEN_WIRE).expect("frozen event must decode");
    assert_eq!(event.source_sequence, 9_007_199_254_740_993);
    assert_eq!(event.evidence_refs.len(), 2);
    assert_eq!(event.evidence_refs[0].frame_start, Some(0));
    assert_eq!(event.evidence_refs[0].frame_end, Some(42));
    assert_eq!(event.evidence_refs[1].frame_start, None);
    assert_eq!(event.content_hash.len(), 32);
    assert_eq!(event.signature.expect("signature").algorithm, "Ed25519");
}

#[test]
fn generated_binding_rejects_truncated_frozen_event() {
    let truncated = &GOLDEN_WIRE[..GOLDEN_WIRE.len() - 1];
    assert!(EventEnvelope::decode(truncated).is_err());
}

fn deliberately_broken_format( )->u32{1}
