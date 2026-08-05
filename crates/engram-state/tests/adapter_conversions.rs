use engram_state::{ClaimId, EntityId, RecordedTime, WorldTime};

#[test]
fn adapters_can_preserve_identity_bytes_and_exact_time_units() {
    let claim_bytes = uuid_v7(1);
    let entity_bytes = uuid_v7(2);

    assert_eq!(ClaimId::from_bytes(claim_bytes).into_bytes(), claim_bytes);
    assert_eq!(
        EntityId::from_bytes(entity_bytes).into_bytes(),
        entity_bytes
    );
    assert_eq!(
        WorldTime::from_unix_nanos(1_234_567_000).unix_nanos(),
        1_234_567_000
    );
    assert_eq!(RecordedTime::from_unix_nanos(-1_000).unix_nanos(), -1_000);
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
