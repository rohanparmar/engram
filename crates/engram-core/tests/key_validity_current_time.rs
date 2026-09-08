use engram_core::signature::KeyValidity;

#[test]
fn current_time_check_retains_half_open_nanosecond_boundaries() {
    let interval = KeyValidity::new(10, 123, 11, 456).unwrap();
    assert!(!interval.valid_at(10, 122));
    assert!(interval.valid_at(10, 123));
    assert!(interval.valid_at(11, 455));
    assert!(!interval.valid_at(11, 456));
    assert!(!interval.valid_at(11, 457));
}

#[test]
fn current_time_check_rejects_invalid_timestamp_domain() {
    let interval = KeyValidity::new(i64::MIN, 0, i64::MAX, 999_999_999).unwrap();
    assert!(interval.valid_at(-62_135_596_800, 0));
    assert!(interval.valid_at(253_402_300_799, 999_999_999));
    assert!(!interval.valid_at(-62_135_596_801, 0));
    assert!(!interval.valid_at(253_402_300_800, 0));
    assert!(!interval.valid_at(0, 1_000_000_000));
    assert!(!interval.valid_at(0, u32::MAX));
}
