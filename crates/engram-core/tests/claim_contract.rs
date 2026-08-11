use engram_core::claim::{ClaimError, ExactDuration, ExactTimestamp, WorldValidInterval};

#[test]
fn world_valid_interval_is_exact_and_half_open() {
    let start =
        ExactTimestamp::new(1_700_000_000, 123_456_789).expect("valid nanosecond timestamp");
    let end = ExactTimestamp::new(1_700_000_001, 1).expect("valid nanosecond timestamp");
    let interval = WorldValidInterval::new(start, Some(end)).expect("ordered interval");

    assert_eq!(interval.start(), start);
    assert_eq!(interval.end(), Some(end));
    assert!(interval.contains(start));
    assert!(!interval.contains(end));
    assert_eq!(
        WorldValidInterval::new(start, Some(start)),
        Err(ClaimError::InvalidWorldValidInterval)
    );
}

#[test]
fn exact_time_types_enforce_protobuf_boundaries_without_losing_nanoseconds() {
    assert_eq!(
        ExactTimestamp::new(-62_135_596_800, 999_999_999)
            .unwrap()
            .nanos(),
        999_999_999
    );
    assert_eq!(
        ExactTimestamp::new(-62_135_596_801, 0),
        Err(ClaimError::InvalidTimestamp)
    );
    assert_eq!(
        ExactTimestamp::new(253_402_300_800, 0),
        Err(ClaimError::InvalidTimestamp)
    );
    assert_eq!(
        ExactTimestamp::new(0, 1_000_000_000),
        Err(ClaimError::InvalidTimestamp)
    );

    assert_eq!(ExactDuration::new(0, -1).unwrap().nanos(), -1);
    assert_eq!(
        ExactDuration::new(315_576_000_001, 0),
        Err(ClaimError::InvalidDuration)
    );
    assert_eq!(ExactDuration::new(-1, 1), Err(ClaimError::InvalidDuration));
}
