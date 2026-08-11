use engram_core::claim::ExactTimestamp;
use engram_hub::claims::ClaimStoreContext;
use engram_projection_engine::{RebuildPoint, RebuildRequest};
use uuid::Uuid;

#[test]
fn rebuild_request_retains_exact_scope_and_separates_record_time() {
    let context = ClaimStoreContext::new(uuid(1), uuid(2), uuid(3), "household")
        .expect("valid authenticated scope");
    let cutoff = ExactTimestamp::new(1_700_000_000, 123_456_789).expect("exact record time");
    let request = RebuildRequest::new(context, RebuildPoint::RecordedThrough(cutoff));

    assert_eq!(request.context().tenant_id(), uuid(1));
    assert_eq!(request.context().site_id(), uuid(2));
    assert_eq!(request.context().purpose(), "household");
    assert_eq!(request.point(), RebuildPoint::RecordedThrough(cutoff));
    assert!(!format!("{request:?}").contains("household"));
    assert!(!format!("{request:?}").contains("1700000000"));
}

fn uuid(seed: u8) -> Uuid {
    let mut bytes = [0_u8; 16];
    bytes[0] = seed;
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    Uuid::from_bytes(bytes)
}
