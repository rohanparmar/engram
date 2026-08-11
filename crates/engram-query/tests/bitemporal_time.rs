use std::collections::BTreeSet;

use engram_core::{
    claim::{ExactTimestamp, Predicate, RecordedTime, WorldValidInterval},
    entity::EntityId,
};
use engram_query::time::{
    BitemporalCut, BitemporalRecord, ClaimTimeQuery, HistoricalDiffQuery, HistoricalSetDiff,
    RecordTimeSelector, TimeQueryError, WorldTimeSelector,
};

const PROTOBUF_MIN_SECONDS: i64 = -62_135_596_800;
const PROTOBUF_MAX_SECONDS: i64 = 253_402_300_799;

fn timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
    ExactTimestamp::new(seconds, nanos).expect("test timestamp must be valid")
}

fn recorded(seconds: i64, nanos: u32) -> RecordedTime {
    RecordedTime::new(timestamp(seconds, nanos))
}

fn interval(start_seconds: i64, start_nanos: u32, end: Option<(i64, u32)>) -> WorldValidInterval {
    WorldValidInterval::new(
        timestamp(start_seconds, start_nanos),
        end.map(|(seconds, nanos)| timestamp(seconds, nanos)),
    )
    .expect("test interval must be ordered")
}

fn entity_id(marker: u8) -> EntityId {
    let mut bytes = [marker; 16];
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    EntityId::from_bytes(bytes).expect("test identifier must be UUIDv7")
}

#[test]
fn selectors_preserve_exact_protobuf_timestamp_bounds_and_half_open_intervals() {
    let minimum = timestamp(PROTOBUF_MIN_SECONDS, 0);
    let maximum = timestamp(PROTOBUF_MAX_SECONDS, 999_999_999);
    let all_time = WorldValidInterval::new(minimum, None).expect("open interval");

    assert!(WorldTimeSelector::world_at(minimum).matches(all_time));
    assert!(WorldTimeSelector::world_at(maximum).matches(all_time));
    assert!(
        RecordTimeSelector::recorded_as_of(recorded(PROTOBUF_MAX_SECONDS, 999_999_999))
            .matches(RecordedTime::new(maximum))
    );

    let first_nanosecond = interval(100, 1, Some((100, 2)));
    assert!(WorldTimeSelector::world_at(timestamp(100, 1)).matches(first_nanosecond));
    assert!(!WorldTimeSelector::world_at(timestamp(100, 2)).matches(first_nanosecond));

    let adjacent = interval(100, 2, Some((100, 3)));
    let overlapping = interval(100, 1, Some((100, 3)));
    let open_ended = interval(100, 2, None);
    assert!(!WorldTimeSelector::overlapping(adjacent).matches(first_nanosecond));
    assert!(WorldTimeSelector::overlapping(overlapping).matches(first_nanosecond));
    assert!(!WorldTimeSelector::overlapping(open_ended).matches(first_nanosecond));
    assert!(WorldTimeSelector::overlapping(open_ended).matches(adjacent));
}

#[test]
fn world_and_record_selectors_are_independent() {
    let records = [
        BitemporalRecord::new(
            "recorded-earlier",
            interval(10, 0, Some((20, 0))),
            recorded(30, 0),
        ),
        BitemporalRecord::new("recorded-later", interval(20, 0, None), recorded(50, 0)),
    ];

    assert_eq!(
        engram_query::time::select_keys(
            &records,
            WorldTimeSelector::Any,
            RecordTimeSelector::recorded_as_of(recorded(40, 0)),
        ),
        BTreeSet::from(["recorded-earlier"])
    );
    assert_eq!(
        engram_query::time::select_keys(
            &records,
            WorldTimeSelector::world_at(timestamp(25, 0)),
            RecordTimeSelector::Any,
        ),
        BTreeSet::from(["recorded-later"])
    );
    assert_eq!(
        engram_query::time::select_keys(
            &records,
            WorldTimeSelector::world_at(timestamp(15, 0)),
            RecordTimeSelector::recorded_as_of(recorded(60, 0)),
        ),
        BTreeSet::from(["recorded-earlier"])
    );
}

#[test]
fn friday_recorded_wednesday_change_preserves_the_record_timeline() {
    const TUESDAY: i64 = 2;
    const WEDNESDAY: i64 = 3;
    const THURSDAY: i64 = 4;
    const FRIDAY: i64 = 5;

    let records = [BitemporalRecord::new(
        "ownership-changed",
        interval(WEDNESDAY, 0, None),
        recorded(FRIDAY, 0),
    )];

    let recorded_by_thursday = engram_query::time::select_keys(
        &records,
        WorldTimeSelector::world_at(timestamp(WEDNESDAY, 0)),
        RecordTimeSelector::recorded_as_of(recorded(THURSDAY, 0)),
    );
    let recorded_by_friday = engram_query::time::select_keys(
        &records,
        WorldTimeSelector::world_at(timestamp(WEDNESDAY, 0)),
        RecordTimeSelector::recorded_as_of(recorded(FRIDAY, 0)),
    );
    let full_history_on_tuesday = engram_query::time::select_keys(
        &records,
        WorldTimeSelector::world_at(timestamp(TUESDAY, 0)),
        RecordTimeSelector::Any,
    );

    assert!(recorded_by_thursday.is_empty());
    assert_eq!(recorded_by_friday, BTreeSet::from(["ownership-changed"]));
    assert!(full_history_on_tuesday.is_empty());

    let before_cut = BitemporalCut::new(
        WorldTimeSelector::world_at(timestamp(WEDNESDAY, 0)),
        RecordTimeSelector::recorded_as_of(recorded(THURSDAY, 0)),
    );
    let after_cut = BitemporalCut::new(
        WorldTimeSelector::world_at(timestamp(WEDNESDAY, 0)),
        RecordTimeSelector::recorded_as_of(recorded(FRIDAY, 0)),
    );
    let diff = HistoricalSetDiff::between(
        before_cut,
        &recorded_by_thursday,
        after_cut,
        &recorded_by_friday,
    );
    assert_eq!(diff.before_cut(), before_cut);
    assert_eq!(diff.after_cut(), after_cut);
    assert_eq!(diff.entered(), &BTreeSet::from(["ownership-changed"]));
    assert!(diff.exited().is_empty());
    assert!(diff.retained().is_empty());
}

#[test]
fn typed_queries_reuse_core_identity_tokens_and_enforce_open_closed_diff_window() {
    let subject = entity_id(0x2a);
    let predicate = Predicate::new("ownership.current").expect("valid predicate");
    let world = WorldTimeSelector::world_at(timestamp(3, 0));
    let record = RecordTimeSelector::recorded_as_of(recorded(5, 0));
    let query = ClaimTimeQuery::new(subject, predicate.clone(), world, record);

    assert_eq!(query.subject(), subject);
    assert_eq!(query.predicate(), &predicate);
    assert_eq!(query.world(), world);
    assert_eq!(query.record(), record);

    let diff = HistoricalDiffQuery::new(subject, predicate, world, recorded(4, 0), recorded(5, 0))
        .expect("ordered record-time window");
    assert_eq!(diff.subject(), subject);
    assert_eq!(diff.predicate().as_str(), "ownership.current");
    assert_eq!(diff.world(), world);
    assert!(!diff.recorded_in_window(recorded(4, 0)));
    assert!(diff.recorded_in_window(recorded(5, 0)));
    assert!(!diff.recorded_in_window(recorded(6, 0)));
    assert_eq!(diff.from_recorded_as_of(), recorded(4, 0));
    assert_eq!(diff.to_recorded_as_of(), recorded(5, 0));

    assert_eq!(
        HistoricalDiffQuery::new(
            subject,
            Predicate::new("ownership.current").expect("valid predicate"),
            world,
            recorded(5, 0),
            recorded(5, 0),
        ),
        Err(TimeQueryError::InvalidRecordedWindow)
    );
    assert_eq!(
        HistoricalDiffQuery::new(
            subject,
            Predicate::new("ownership.current").expect("valid predicate"),
            world,
            recorded(6, 0),
            recorded(5, 0),
        ),
        Err(TimeQueryError::InvalidRecordedWindow)
    );
}

#[test]
fn debug_output_redacts_identifiers_predicates_timestamps_and_set_members() {
    let subject = entity_id(0x7a);
    let query = ClaimTimeQuery::new(
        subject,
        Predicate::new("secret.predicate").expect("valid predicate"),
        WorldTimeSelector::world_at(timestamp(1_234_567_890, 123_456_789)),
        RecordTimeSelector::recorded_as_of(recorded(1_234_567_999, 987_654_321)),
    );
    let historical_query = HistoricalDiffQuery::new(
        subject,
        Predicate::new("secret.historical").expect("valid predicate"),
        WorldTimeSelector::overlapping(interval(
            1_234_567_890,
            123_456_789,
            Some((1_234_568_000, 0)),
        )),
        recorded(1_234_567_900, 0),
        recorded(1_234_567_999, 987_654_321),
    )
    .expect("ordered record-time window");
    let record = BitemporalRecord::new(
        "secret-key",
        interval(1_234_567_890, 123_456_789, None),
        recorded(1_234_567_999, 987_654_321),
    );
    let diff = HistoricalSetDiff::between(
        BitemporalCut::new(
            WorldTimeSelector::Any,
            RecordTimeSelector::recorded_as_of(recorded(1_234_567_900, 0)),
        ),
        &BTreeSet::from(["removed-secret", "retained-secret"]),
        BitemporalCut::new(
            WorldTimeSelector::world_at(timestamp(1_234_567_950, 0)),
            RecordTimeSelector::recorded_as_of(recorded(1_234_567_999, 987_654_321)),
        ),
        &BTreeSet::from(["added-secret", "retained-secret"]),
    );

    let output = format!("{query:?} {historical_query:?} {record:?} {diff:?}");
    for secret in [
        "secret.predicate",
        "secret.historical",
        "secret-key",
        "removed-secret",
        "retained-secret",
        "added-secret",
        "1234567890",
        "1234567900",
        "1234567999",
    ] {
        assert!(!output.contains(secret), "debug leaked {secret}: {output}");
    }
    assert!(output.contains("[REDACTED]"));
    assert!(output.contains("entered_count"));
}
