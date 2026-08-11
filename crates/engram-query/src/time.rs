//! Pure bitemporal selectors and deterministic historical-set comparison.

use std::{
    collections::BTreeSet,
    error::Error,
    fmt::{self, Debug, Formatter},
};

use engram_core::{
    claim::{ExactTimestamp, Predicate, RecordedTime, WorldValidInterval},
    entity::EntityId,
};

/// A world-valid-time constraint, independent of the record-time constraint.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum WorldTimeSelector {
    /// Do not constrain world-valid time.
    Any,
    /// Select intervals containing one exact world time.
    At(ExactTimestamp),
    /// Select intervals overlapping one half-open world-valid interval.
    Overlaps(WorldValidInterval),
}

impl WorldTimeSelector {
    /// Selects intervals containing `timestamp`.
    #[must_use]
    pub const fn world_at(timestamp: ExactTimestamp) -> Self {
        Self::At(timestamp)
    }

    /// Selects intervals overlapping `interval`.
    #[must_use]
    pub const fn overlapping(interval: WorldValidInterval) -> Self {
        Self::Overlaps(interval)
    }

    /// Tests one world-valid interval against this selector.
    #[must_use]
    pub fn matches(self, candidate: WorldValidInterval) -> bool {
        match self {
            Self::Any => true,
            Self::At(timestamp) => candidate.contains(timestamp),
            Self::Overlaps(requested) => intervals_overlap(candidate, requested),
        }
    }
}

impl Debug for WorldTimeSelector {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Any => "Any",
            Self::At(_) => "At([REDACTED])",
            Self::Overlaps(_) => "Overlaps([REDACTED])",
        })
    }
}

/// A record-time constraint, independent of the world-valid-time constraint.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum RecordTimeSelector {
    /// Do not constrain record time.
    Any,
    /// Select records recorder-stamped at or before one exact record time.
    AsOf(RecordedTime),
}

impl RecordTimeSelector {
    /// Selects records stamped at or before `recorded_at`.
    #[must_use]
    pub const fn recorded_as_of(recorded_at: RecordedTime) -> Self {
        Self::AsOf(recorded_at)
    }

    /// Tests one immutable record time against this selector.
    #[must_use]
    pub fn matches(self, candidate: RecordedTime) -> bool {
        match self {
            Self::Any => true,
            Self::AsOf(as_of) => candidate.timestamp() <= as_of.timestamp(),
        }
    }
}

impl Debug for RecordTimeSelector {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Any => "Any",
            Self::AsOf(_) => "AsOf([REDACTED])",
        })
    }
}

/// One normalized pair of independent world-time and recorder-time selectors.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct BitemporalCut {
    world: WorldTimeSelector,
    record: RecordTimeSelector,
}

impl BitemporalCut {
    /// Preserves the exact selectors that define one historical set.
    #[must_use]
    pub const fn new(world: WorldTimeSelector, record: RecordTimeSelector) -> Self {
        Self { world, record }
    }

    /// Independent world-valid-time selector.
    #[must_use]
    pub const fn world(self) -> WorldTimeSelector {
        self.world
    }

    /// Independent recorder-time selector.
    #[must_use]
    pub const fn record(self) -> RecordTimeSelector {
        self.record
    }
}

impl Debug for BitemporalCut {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BitemporalCut")
            .field("world", &self.world)
            .field("record", &self.record)
            .finish()
    }
}

/// A typed request for immutable Claims at independent world and record cuts.
#[derive(Clone, Eq, PartialEq)]
pub struct ClaimTimeQuery {
    subject: EntityId,
    predicate: Predicate,
    world: WorldTimeSelector,
    record: RecordTimeSelector,
}

impl ClaimTimeQuery {
    /// Builds a query without weakening either independent temporal selector.
    #[must_use]
    pub const fn new(
        subject: EntityId,
        predicate: Predicate,
        world: WorldTimeSelector,
        record: RecordTimeSelector,
    ) -> Self {
        Self {
            subject,
            predicate,
            world,
            record,
        }
    }

    /// Exact Claim subject.
    #[must_use]
    pub const fn subject(&self) -> EntityId {
        self.subject
    }

    /// Exact bounded Claim predicate.
    #[must_use]
    pub const fn predicate(&self) -> &Predicate {
        &self.predicate
    }

    /// Independent world-valid-time selector.
    #[must_use]
    pub const fn world(&self) -> WorldTimeSelector {
        self.world
    }

    /// Independent record-time selector.
    #[must_use]
    pub const fn record(&self) -> RecordTimeSelector {
        self.record
    }
}

impl Debug for ClaimTimeQuery {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClaimTimeQuery")
            .field("subject", &Redacted)
            .field("predicate", &Redacted)
            .field("world", &self.world)
            .field("record", &self.record)
            .finish()
    }
}

/// Stable validation errors at the bitemporal-query seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum TimeQueryError {
    /// A historical diff did not provide a strictly increasing record-time window.
    InvalidRecordedWindow,
}

impl fmt::Display for TimeQueryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRecordedWindow => {
                formatter.write_str("historical record-time window must satisfy from < to")
            }
        }
    }
}

impl Error for TimeQueryError {}

/// A typed immutable-Claim diff request over the record-time window `(from, to]`.
#[derive(Clone, Eq, PartialEq)]
pub struct HistoricalDiffQuery {
    subject: EntityId,
    predicate: Predicate,
    world: WorldTimeSelector,
    from_recorded_as_of: RecordedTime,
    to_recorded_as_of: RecordedTime,
}

impl HistoricalDiffQuery {
    /// Builds a strictly ordered record-time window.
    ///
    /// # Errors
    ///
    /// Returns [`TimeQueryError::InvalidRecordedWindow`] unless `from < to`.
    pub fn new(
        subject: EntityId,
        predicate: Predicate,
        world: WorldTimeSelector,
        from_recorded_as_of: RecordedTime,
        to_recorded_as_of: RecordedTime,
    ) -> Result<Self, TimeQueryError> {
        if from_recorded_as_of.timestamp() >= to_recorded_as_of.timestamp() {
            return Err(TimeQueryError::InvalidRecordedWindow);
        }
        Ok(Self {
            subject,
            predicate,
            world,
            from_recorded_as_of,
            to_recorded_as_of,
        })
    }

    /// Exact Claim subject.
    #[must_use]
    pub const fn subject(&self) -> EntityId {
        self.subject
    }

    /// Exact bounded Claim predicate.
    #[must_use]
    pub const fn predicate(&self) -> &Predicate {
        &self.predicate
    }

    /// World-valid-time selector shared by both record-time cuts.
    #[must_use]
    pub const fn world(&self) -> WorldTimeSelector {
        self.world
    }

    /// Exclusive lower bound of the record-time window.
    #[must_use]
    pub const fn from_recorded_as_of(&self) -> RecordedTime {
        self.from_recorded_as_of
    }

    /// Inclusive upper bound of the record-time window.
    #[must_use]
    pub const fn to_recorded_as_of(&self) -> RecordedTime {
        self.to_recorded_as_of
    }

    /// Whether an immutable Claim was recorder-stamped in `(from, to]`.
    #[must_use]
    pub fn recorded_in_window(&self, recorded_at: RecordedTime) -> bool {
        recorded_at.timestamp() > self.from_recorded_as_of.timestamp()
            && recorded_at.timestamp() <= self.to_recorded_as_of.timestamp()
    }
}

impl Debug for HistoricalDiffQuery {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HistoricalDiffQuery")
            .field("subject", &Redacted)
            .field("predicate", &Redacted)
            .field("world", &self.world)
            .field("from_recorded_as_of", &Redacted)
            .field("to_recorded_as_of", &Redacted)
            .finish()
    }
}

/// One immutable key with its independent world-valid and record times.
#[derive(Clone, Eq, PartialEq)]
pub struct BitemporalRecord<K> {
    key: K,
    world_valid: WorldValidInterval,
    recorded_at: RecordedTime,
}

impl<K> BitemporalRecord<K> {
    /// Retains one immutable record for pure temporal selection.
    #[must_use]
    pub const fn new(key: K, world_valid: WorldValidInterval, recorded_at: RecordedTime) -> Self {
        Self {
            key,
            world_valid,
            recorded_at,
        }
    }

    /// Stable record key.
    #[must_use]
    pub const fn key(&self) -> &K {
        &self.key
    }

    /// Half-open world-valid interval.
    #[must_use]
    pub const fn world_valid(&self) -> WorldValidInterval {
        self.world_valid
    }

    /// Exact immutable system record time.
    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }
}

impl<K> Debug for BitemporalRecord<K> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BitemporalRecord")
            .field("key", &Redacted)
            .field("world_valid", &Redacted)
            .field("recorded_at", &Redacted)
            .finish()
    }
}

/// Selects stable keys at independent world-valid and record-time cuts.
#[must_use]
pub fn select_keys<K: Clone + Ord>(
    records: &[BitemporalRecord<K>],
    world: WorldTimeSelector,
    record: RecordTimeSelector,
) -> BTreeSet<K> {
    records
        .iter()
        .filter(|candidate| {
            world.matches(candidate.world_valid) && record.matches(candidate.recorded_at)
        })
        .map(|candidate| candidate.key.clone())
        .collect()
}

/// A deterministic difference that preserves both typed bitemporal cuts.
#[derive(Clone, Eq, PartialEq)]
pub struct HistoricalSetDiff<K> {
    before_cut: BitemporalCut,
    after_cut: BitemporalCut,
    entered: BTreeSet<K>,
    exited: BTreeSet<K>,
    retained: BTreeSet<K>,
}

impl<K: Clone + Ord> HistoricalSetDiff<K> {
    /// Computes stable entered, exited, and retained sets without losing cuts.
    #[must_use]
    pub fn between(
        before_cut: BitemporalCut,
        before: &BTreeSet<K>,
        after_cut: BitemporalCut,
        after: &BTreeSet<K>,
    ) -> Self {
        Self {
            before_cut,
            after_cut,
            entered: after.difference(before).cloned().collect(),
            exited: before.difference(after).cloned().collect(),
            retained: before.intersection(after).cloned().collect(),
        }
    }
}

impl<K> HistoricalSetDiff<K> {
    /// Exact selector pair used to compute the earlier set.
    #[must_use]
    pub const fn before_cut(&self) -> BitemporalCut {
        self.before_cut
    }

    /// Exact selector pair used to compute the later set.
    #[must_use]
    pub const fn after_cut(&self) -> BitemporalCut {
        self.after_cut
    }

    /// Keys absent at the earlier cut and present at the later cut.
    #[must_use]
    pub const fn entered(&self) -> &BTreeSet<K> {
        &self.entered
    }

    /// Keys present at the earlier cut and absent at the later cut.
    #[must_use]
    pub const fn exited(&self) -> &BTreeSet<K> {
        &self.exited
    }

    /// Keys present at both cuts.
    #[must_use]
    pub const fn retained(&self) -> &BTreeSet<K> {
        &self.retained
    }
}

impl<K> Debug for HistoricalSetDiff<K> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HistoricalSetDiff")
            .field("before_cut", &self.before_cut)
            .field("after_cut", &self.after_cut)
            .field("entered_count", &self.entered.len())
            .field("exited_count", &self.exited.len())
            .field("retained_count", &self.retained.len())
            .finish()
    }
}

/// Whether two half-open world-valid intervals overlap.
#[must_use]
pub fn intervals_overlap(left: WorldValidInterval, right: WorldValidInterval) -> bool {
    right.end().is_none_or(|right_end| left.start() < right_end)
        && left.end().is_none_or(|left_end| right.start() < left_end)
}

struct Redacted;

impl Debug for Redacted {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}
