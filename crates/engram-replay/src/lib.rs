#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use engram_core::proto::EventEnvelope;

const MIN_TIMESTAMP_SECONDS: i64 = -62_135_596_800;
const MAX_TIMESTAMP_SECONDS: i64 = 253_402_300_799;
const NANOS_PER_SECOND: i128 = 1_000_000_000;

/// Draft candidate semantics implemented by this crate.
pub const REPLAY_SEMANTIC_PROFILE: &str = "engram.event-replay/draft-m1-008-v1";

/// Stable event identity used by replay plans and diagnostics.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EventId([u8; 16]);

impl EventId {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn into_bytes(self) -> [u8; 16] {
        self.0
    }
}

/// Time interpretation used to extend causal order into one replay plan.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReplayMode {
    /// Uses symmetric `observed_at +/- clock_uncertainty_ms` intervals.
    ///
    /// This is event observation time, not claim World-valid time.
    ObservedTime,
    /// Uses the immutable exact `recorded_at` timestamp.
    RecordTime,
    /// Claim-valid world time, which `EventEnvelope` cannot supply.
    ///
    /// Envelopes without attached Claim intervals fail with [`ReplayError::UnsupportedWorldTime`].
    WorldTime,
}

/// Caller-owned bounds for one in-process planning operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplayLimits {
    events: usize,
    causal_edges: usize,
    causal_parents_per_event: usize,
    pairwise_relations: usize,
    ambiguities: usize,
}

impl ReplayLimits {
    /// Creates caller-owned resource ceilings.
    ///
    /// `max_pairwise_relations` bounds `event_count * (event_count - 1) / 2`
    /// before graph construction or pairwise receipt collection.
    #[must_use]
    pub const fn new(
        max_events: usize,
        max_causal_edges: usize,
        max_causal_parents_per_event: usize,
        max_pairwise_relations: usize,
        max_ambiguities: usize,
    ) -> Self {
        Self {
            events: max_events,
            causal_edges: max_causal_edges,
            causal_parents_per_event: max_causal_parents_per_event,
            pairwise_relations: max_pairwise_relations,
            ambiguities: max_ambiguities,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Scope {
    tenant_id: [u8; 16],
    site_id: [u8; 16],
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ExactTime(i128);

#[derive(Clone, Debug, Eq, PartialEq)]
struct ReplayHlc {
    physical_time_ms: i64,
    logical_counter: u32,
    node_id: Vec<u8>,
    source_clock_uncertainty_ms: u32,
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
struct ClaimInterval {
    start: ExactTime,
    end: Option<ExactTime>,
    recorded: ExactTime,
}

/// Replay-critical immutable metadata projected from an `EventEnvelope`.
#[derive(Clone, Eq, PartialEq)]
pub struct ReplayEvent {
    event_id: EventId,
    scope: Scope,
    observed_at: ExactTime,
    recorded_at: ExactTime,
    claims: BTreeSet<ClaimInterval>,
    clock_uncertainty_ms: u32,
    hlc: ReplayHlc,
    causal_parent_ids: Vec<EventId>,
    content_hash: [u8; 32],
}

impl fmt::Debug for ReplayEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReplayEvent")
            .field("event_id", &"<redacted>")
            .field("scope", &"<redacted>")
            .field("timestamps", &"<redacted>")
            .field("hlc", &"<redacted>")
            .field("causal_parent_count", &self.causal_parent_ids.len())
            .field("content_hash", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl ReplayEvent {
    /// Attach the independently supplied Claim validity interval [start, end).
    /// # Errors
    /// Rejects an empty or reversed interval.
    pub fn with_world_interval(
        mut self,
        start_ns: i128,
        end_ns: Option<i128>,
    ) -> Result<Self, ReplayEventError> {
        self.claims.clear();
        self.add_claim_interval(start_ns, end_ns, self.recorded_at.0)?;
        Ok(self)
    }

    /// Attach another canonical Claim for this Event with its own knowledge time.
    /// # Errors
    /// Rejects an empty or reversed validity interval.
    pub fn add_claim_interval(
        &mut self,
        start_ns: i128,
        end_ns: Option<i128>,
        record_ns: i128,
    ) -> Result<(), ReplayEventError> {
        if end_ns.is_some_and(|end| end <= start_ns) {
            return Err(ReplayEventError::InvalidWorldInterval);
        }
        self.claims.insert(ClaimInterval {
            start: ExactTime(start_ns),
            end: end_ns.map(ExactTime),
            recorded: ExactTime(record_ns),
        });
        Ok(())
    }

    /// Set the knowledge time of a single interval installed with `with_world_interval`.
    #[must_use]
    pub fn recorded_claim_at(mut self, record_ns: i128) -> Self {
        self.claims = self
            .claims
            .into_iter()
            .map(|c| ClaimInterval {
                recorded: ExactTime(record_ns),
                ..c
            })
            .collect();
        self
    }

    fn world_start(&self) -> ExactTime {
        self.claims
            .first()
            .expect("world intervals validated before planning")
            .start
    }

    #[must_use]
    pub const fn event_id(&self) -> EventId {
        self.event_id
    }
}

impl TryFrom<&EventEnvelope> for ReplayEvent {
    type Error = ReplayEventError;

    fn try_from(event: &EventEnvelope) -> Result<Self, Self::Error> {
        let event_id = EventId(fixed_id(&event.event_id, ReplayIdentifierField::EventId)?);
        let scope = Scope {
            tenant_id: fixed_id(&event.tenant_id, ReplayIdentifierField::TenantId)?,
            site_id: fixed_id(&event.site_id, ReplayIdentifierField::SiteId)?,
        };
        let observed_at = exact_time(event.observed_at.as_ref(), ReplayTimestampField::ObservedAt)?;
        let recorded_at = exact_time(event.recorded_at.as_ref(), ReplayTimestampField::RecordedAt)?;
        let hlc = event
            .hlc
            .as_ref()
            .ok_or(ReplayEventError::MissingHybridLogicalClock)?;
        if hlc.node_id.is_empty() {
            return Err(ReplayEventError::EmptyHybridLogicalClockNodeId);
        }
        let causal_parent_ids = event
            .causal_parent_ids
            .iter()
            .map(|parent| fixed_id(parent, ReplayIdentifierField::CausalParentId).map(EventId))
            .collect::<Result<Vec<_>, _>>()?;
        if causal_parent_ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(ReplayEventError::NonCanonicalCausalParents);
        }
        let content_hash = event
            .content_hash
            .as_slice()
            .try_into()
            .map_err(|_| ReplayEventError::InvalidContentHash)?;
        Ok(Self {
            event_id,
            scope,
            observed_at,
            recorded_at,
            claims: BTreeSet::new(),
            clock_uncertainty_ms: event.clock_uncertainty_ms,
            hlc: ReplayHlc {
                physical_time_ms: hlc.physical_time_ms,
                logical_counter: hlc.logical_counter,
                node_id: hlc.node_id.clone(),
                source_clock_uncertainty_ms: hlc.source_clock_uncertainty_ms,
            },
            causal_parent_ids,
            content_hash,
        })
    }
}

/// Fixed event set and policy for one replay plan.
#[derive(Clone, Eq, PartialEq)]
pub struct ReplayRequest {
    mode: ReplayMode,
    limits: ReplayLimits,
    events: Vec<ReplayEvent>,
    cut: Option<(ExactTime, ExactTime)>,
}

impl ReplayRequest {
    /// Select claims valid at world time and known by the inclusive record horizon.
    #[must_use]
    pub const fn at_cut(mut self, world_ns: i128, record_ns: i128) -> Self {
        self.cut = Some((ExactTime(world_ns), ExactTime(record_ns)));
        self
    }

    #[must_use]
    pub const fn new(mode: ReplayMode, limits: ReplayLimits, events: Vec<ReplayEvent>) -> Self {
        Self {
            mode,
            limits,
            events,
            cut: None,
        }
    }
}

/// Why two causally unrelated events have no semantic time order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReplayAmbiguityReason {
    OverlappingObservedTime,
    EqualRecordedTime,
    EqualWorldTime,
}

/// Why the emitted member of an ambiguous pair precedes the other member.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReplayTieBreaker {
    HybridLogicalClock,
    EventId,
    /// The later event was outside the emitted event's time-priority frontier.
    TraversalReadiness,
}

/// One canonical unordered event pair whose output order uses stable tie-breakers.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ReplayAmbiguity {
    first_event_id: EventId,
    second_event_id: EventId,
    mode: ReplayMode,
    reason: ReplayAmbiguityReason,
    emitted_first_event_id: EventId,
    tie_breaker: ReplayTieBreaker,
}

impl ReplayAmbiguity {
    #[must_use]
    pub const fn first_event_id(self) -> EventId {
        self.first_event_id
    }

    #[must_use]
    pub const fn second_event_id(self) -> EventId {
        self.second_event_id
    }

    #[must_use]
    pub const fn reason(self) -> ReplayAmbiguityReason {
        self.reason
    }

    #[must_use]
    pub const fn mode(self) -> ReplayMode {
        self.mode
    }

    #[must_use]
    pub const fn emitted_first_event_id(self) -> EventId {
        self.emitted_first_event_id
    }

    #[must_use]
    pub const fn tie_breaker(self) -> ReplayTieBreaker {
        self.tie_breaker
    }
}

/// A causal ancestor whose selected time lies definitely after its descendant.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ReplayCausalTimeConflict {
    ancestor_event_id: EventId,
    descendant_event_id: EventId,
    mode: ReplayMode,
}

impl ReplayCausalTimeConflict {
    #[must_use]
    pub const fn ancestor_event_id(self) -> EventId {
        self.ancestor_event_id
    }

    #[must_use]
    pub const fn descendant_event_id(self) -> EventId {
        self.descendant_event_id
    }

    #[must_use]
    pub const fn mode(self) -> ReplayMode {
        self.mode
    }
}

/// Deterministic total replay plan plus preserved semantic ambiguity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayPlan {
    mode: ReplayMode,
    ordered_event_ids: Vec<EventId>,
    ambiguities: Vec<ReplayAmbiguity>,
    causal_time_conflicts: Vec<ReplayCausalTimeConflict>,
}

impl ReplayPlan {
    /// Returns the Draft replay semantic profile identifier.
    #[must_use]
    pub const fn profile(&self) -> &'static str {
        REPLAY_SEMANTIC_PROFILE
    }

    #[must_use]
    pub const fn mode(&self) -> ReplayMode {
        self.mode
    }

    #[must_use]
    pub fn ordered_event_ids(&self) -> &[EventId] {
        &self.ordered_event_ids
    }

    #[must_use]
    pub fn ambiguities(&self) -> &[ReplayAmbiguity] {
        &self.ambiguities
    }

    #[must_use]
    pub fn causal_time_conflicts(&self) -> &[ReplayCausalTimeConflict] {
        &self.causal_time_conflicts
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayIdentifierField {
    EventId,
    TenantId,
    SiteId,
    CausalParentId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayTimestampField {
    ObservedAt,
    RecordedAt,
}

/// Invalid metadata encountered while projecting a canonical envelope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayEventError {
    InvalidIdentifier(ReplayIdentifierField),
    MissingTimestamp(ReplayTimestampField),
    InvalidTimestamp(ReplayTimestampField),
    MissingHybridLogicalClock,
    EmptyHybridLogicalClockNodeId,
    NonCanonicalCausalParents,
    InvalidContentHash,
    InvalidWorldInterval,
}

impl fmt::Display for ReplayEventError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidIdentifier(_) => "replay identifier is invalid",
            Self::MissingTimestamp(_) => "replay timestamp is missing",
            Self::InvalidTimestamp(_) => "replay timestamp is invalid",
            Self::MissingHybridLogicalClock => "replay HLC is missing",
            Self::EmptyHybridLogicalClockNodeId => "replay HLC node is empty",
            Self::NonCanonicalCausalParents => "replay causal parents are not canonical",
            Self::InvalidWorldInterval => "invalid world interval",
            Self::InvalidContentHash => "replay content hash is invalid",
        })
    }
}

impl Error for ReplayEventError {}

/// Bounded planner resource whose caller-provided limit was exceeded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayResource {
    Events,
    CausalEdges,
    CausalParentsPerEvent,
    PairwiseRelations,
    Ambiguities,
}

/// Stable failures from deterministic replay planning.
#[derive(Clone, Eq, PartialEq)]
pub enum ReplayError {
    UnsupportedWorldTime,
    ResourceLimitExceeded {
        resource: ReplayResource,
        limit: usize,
    },
    DuplicateEvent {
        event_id: EventId,
    },
    EventEquivocation {
        event_id: EventId,
    },
    MixedScope,
    MissingCausalParent {
        event_id: EventId,
        parent_event_id: EventId,
    },
    CausalCycle {
        cycle: Vec<EventId>,
    },
}

impl fmt::Debug for ReplayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedWorldTime => formatter.write_str("UnsupportedWorldTime"),
            Self::ResourceLimitExceeded { resource, limit } => formatter
                .debug_struct("ResourceLimitExceeded")
                .field("resource", resource)
                .field("limit", limit)
                .finish(),
            Self::DuplicateEvent { .. } => {
                formatter.write_str("DuplicateEvent { event_id: <redacted> }")
            }
            Self::EventEquivocation { .. } => {
                formatter.write_str("EventEquivocation { event_id: <redacted> }")
            }
            Self::MixedScope => formatter.write_str("MixedScope"),
            Self::MissingCausalParent { .. } => formatter.write_str(
                "MissingCausalParent { event_id: <redacted>, parent_event_id: <redacted> }",
            ),
            Self::CausalCycle { .. } => formatter.write_str("CausalCycle { cycle: <redacted> }"),
        }
    }
}

impl fmt::Display for ReplayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnsupportedWorldTime => {
                "world-time replay is unsupported for EventEnvelope values"
            }
            Self::ResourceLimitExceeded { .. } => "replay resource limit exceeded",
            Self::DuplicateEvent { .. } => "replay set contains a duplicate event",
            Self::EventEquivocation { .. } => "one event ID names conflicting replay metadata",
            Self::MixedScope => "replay set crosses tenant or site scope",
            Self::MissingCausalParent { .. } => "replay event references a missing causal parent",
            Self::CausalCycle { .. } => "replay causal graph contains a cycle",
        })
    }
}

impl Error for ReplayError {}

/// Plans one bounded, fixed event set without reading clocks or external state.
///
/// Causal parents are hard precedence. `ObservedTime` is producer observation
/// time with symmetric uncertainty; it is not claim World-valid time.
///
/// # Errors
///
/// Returns a typed error for unsupported World time, resource overflow,
/// duplicate or conflicting event identity, mixed scope, missing parents, or a
/// causal cycle.
pub fn plan(request: ReplayRequest) -> Result<ReplayPlan, ReplayError> {
    let ReplayRequest {
        mode,
        limits,
        events,
        cut,
    } = request;
    if (mode == ReplayMode::WorldTime || cut.is_some())
        && events.iter().any(|e| e.claims.is_empty())
    {
        return Err(ReplayError::UnsupportedWorldTime);
    }
    validate_resources(&events, limits)?;
    let mut events = canonical_events(events)?;
    let CausalGraph {
        indegrees,
        children,
    } = causal_graph(&events)?;
    let mut order = order_events(&events, &children, indegrees, mode)?;
    let mut reachability = causal_reachability(&order.event_ids, &children);
    if let Some((world, record)) = cut {
        events.retain(|_, e| {
            e.claims.retain(|claim| {
                claim.recorded <= record
                    && claim.start <= world
                    && claim.end.is_none_or(|t| world < t)
            });
            e.recorded_at <= record && !e.claims.is_empty()
        });
        // Preserve transitive causality through filtered parents without letting
        // invisible competitors determine the selected events' temporal frontier.
        let visible: BTreeSet<_> = events.keys().copied().collect();
        reachability.retain(|id, _| visible.contains(id));
        for descendants in reachability.values_mut() {
            descendants.retain(|id| visible.contains(id));
        }
        let mut indegrees = visible
            .into_iter()
            .map(|id| (id, 0))
            .collect::<BTreeMap<_, usize>>();
        for children in reachability.values() {
            for child in children {
                *indegrees.entry(*child).or_default() += 1;
            }
        }
        order = order_events(&events, &reachability, indegrees, mode)?;
    }
    let ReplayOrder {
        event_ids: ordered_event_ids,
        ready_at,
        time_frontier_boundaries,
    } = order;
    let ambiguities = collect_ambiguities(
        &events,
        &reachability,
        &ordered_event_ids,
        &ready_at,
        &time_frontier_boundaries,
        mode,
        limits.ambiguities,
    )?;
    let causal_time_conflicts = collect_causal_time_conflicts(&events, &reachability, mode);
    Ok(ReplayPlan {
        mode,
        ordered_event_ids,
        ambiguities,
        causal_time_conflicts,
    })
}

fn validate_resources(events: &[ReplayEvent], limits: ReplayLimits) -> Result<(), ReplayError> {
    if events.len() > limits.events {
        return Err(ReplayError::ResourceLimitExceeded {
            resource: ReplayResource::Events,
            limit: limits.events,
        });
    }

    let pairwise_relations = events.len().checked_sub(1).map_or(Some(0), |other| {
        events.len().checked_mul(other).map(|product| product / 2)
    });
    if pairwise_relations.is_none_or(|count| count > limits.pairwise_relations) {
        return Err(ReplayError::ResourceLimitExceeded {
            resource: ReplayResource::PairwiseRelations,
            limit: limits.pairwise_relations,
        });
    }

    if events
        .iter()
        .any(|event| event.causal_parent_ids.len() > limits.causal_parents_per_event)
    {
        return Err(ReplayError::ResourceLimitExceeded {
            resource: ReplayResource::CausalParentsPerEvent,
            limit: limits.causal_parents_per_event,
        });
    }
    let causal_edges = events.iter().try_fold(0_usize, |count, event| {
        count.checked_add(event.causal_parent_ids.len())
    });
    if causal_edges.is_none_or(|count| count > limits.causal_edges) {
        return Err(ReplayError::ResourceLimitExceeded {
            resource: ReplayResource::CausalEdges,
            limit: limits.causal_edges,
        });
    }
    Ok(())
}

struct IdentityGroup {
    event: ReplayEvent,
    duplicate: bool,
    equivocation: bool,
}

struct CausalGraph {
    indegrees: BTreeMap<EventId, usize>,
    children: BTreeMap<EventId, BTreeSet<EventId>>,
}

struct ReplayOrder {
    event_ids: Vec<EventId>,
    ready_at: BTreeMap<EventId, usize>,
    time_frontier_boundaries: BTreeMap<EventId, ExactTime>,
}

type CausalReachability = BTreeMap<EventId, BTreeSet<EventId>>;

fn canonical_events(
    events: Vec<ReplayEvent>,
) -> Result<BTreeMap<EventId, ReplayEvent>, ReplayError> {
    let mut grouped = BTreeMap::<EventId, IdentityGroup>::new();
    for event in events {
        if let Some(group) = grouped.get_mut(&event.event_id) {
            if group.event == event {
                group.duplicate = true;
            } else {
                group.equivocation = true;
            }
        } else {
            grouped.insert(
                event.event_id,
                IdentityGroup {
                    event,
                    duplicate: false,
                    equivocation: false,
                },
            );
        }
    }
    if let Some(event_id) = grouped
        .iter()
        .find_map(|(event_id, group)| group.equivocation.then_some(*event_id))
    {
        return Err(ReplayError::EventEquivocation { event_id });
    }
    if let Some(event_id) = grouped
        .iter()
        .find_map(|(event_id, group)| group.duplicate.then_some(*event_id))
    {
        return Err(ReplayError::DuplicateEvent { event_id });
    }
    let events = grouped
        .into_iter()
        .map(|(event_id, group)| (event_id, group.event))
        .collect::<BTreeMap<_, _>>();

    if let Some(first_scope) = events.values().next().map(|event| event.scope) {
        if events.values().any(|event| event.scope != first_scope) {
            return Err(ReplayError::MixedScope);
        }
    }
    Ok(events)
}

fn causal_graph(events: &BTreeMap<EventId, ReplayEvent>) -> Result<CausalGraph, ReplayError> {
    let mut indegrees = events
        .keys()
        .copied()
        .map(|event_id| (event_id, 0_usize))
        .collect::<BTreeMap<_, _>>();
    let mut children = events
        .keys()
        .copied()
        .map(|event_id| (event_id, BTreeSet::new()))
        .collect::<BTreeMap<_, _>>();
    for event in events.values() {
        for parent_event_id in &event.causal_parent_ids {
            let Some(parent_children) = children.get_mut(parent_event_id) else {
                return Err(ReplayError::MissingCausalParent {
                    event_id: event.event_id,
                    parent_event_id: *parent_event_id,
                });
            };
            parent_children.insert(event.event_id);
            *indegrees.entry(event.event_id).or_insert(0) += 1;
        }
    }
    Ok(CausalGraph {
        indegrees,
        children,
    })
}

fn order_events(
    events: &BTreeMap<EventId, ReplayEvent>,
    children: &BTreeMap<EventId, BTreeSet<EventId>>,
    mut indegrees: BTreeMap<EventId, usize>,
    mode: ReplayMode,
) -> Result<ReplayOrder, ReplayError> {
    let mut ready = indegrees
        .iter()
        .filter_map(|(event_id, indegree)| (*indegree == 0).then_some(*event_id))
        .collect::<BTreeSet<_>>();
    let mut ordered_event_ids = Vec::with_capacity(events.len());
    let mut ready_at = ready
        .iter()
        .copied()
        .map(|event_id| (event_id, 0_usize))
        .collect::<BTreeMap<_, _>>();
    let mut time_frontier_boundaries = BTreeMap::new();
    while !ready.is_empty() {
        let (event_id, time_frontier_boundary) = select_next(&ready, events, mode);
        time_frontier_boundaries.insert(event_id, time_frontier_boundary);
        ready.remove(&event_id);
        ordered_event_ids.push(event_id);
        for child_event_id in children.get(&event_id).expect("event has a child set") {
            let indegree = indegrees
                .get_mut(child_event_id)
                .expect("child has an indegree");
            *indegree -= 1;
            if *indegree == 0 {
                ready.insert(*child_event_id);
                ready_at.insert(*child_event_id, ordered_event_ids.len());
            }
        }
    }
    if ordered_event_ids.len() != events.len() {
        let residual = indegrees
            .iter()
            .filter_map(|(event_id, indegree)| (*indegree > 0).then_some(*event_id))
            .collect::<BTreeSet<_>>();
        let cycle = causal_cycle(events, &residual);
        return Err(ReplayError::CausalCycle { cycle });
    }
    Ok(ReplayOrder {
        event_ids: ordered_event_ids,
        ready_at,
        time_frontier_boundaries,
    })
}

fn causal_cycle(
    events: &BTreeMap<EventId, ReplayEvent>,
    residual: &BTreeSet<EventId>,
) -> Vec<EventId> {
    let mut trail = Vec::new();
    let mut positions = BTreeMap::new();
    let mut current = *residual
        .first()
        .expect("incomplete topological order has residual events");
    loop {
        if let Some(start) = positions.get(&current).copied() {
            let mut cycle = trail[start..].to_vec();
            cycle.reverse();
            let smallest = cycle
                .iter()
                .enumerate()
                .min_by_key(|(_, event_id)| *event_id)
                .map(|(index, _)| index)
                .expect("cycle contains an event");
            cycle.rotate_left(smallest);
            cycle.push(cycle[0]);
            return cycle;
        }
        positions.insert(current, trail.len());
        trail.push(current);
        current = events
            .get(&current)
            .expect("residual event exists in replay set")
            .causal_parent_ids
            .iter()
            .find(|parent_event_id| residual.contains(parent_event_id))
            .copied()
            .expect("every residual event has a residual causal parent");
    }
}

fn causal_reachability(
    ordered_event_ids: &[EventId],
    children: &BTreeMap<EventId, BTreeSet<EventId>>,
) -> CausalReachability {
    let mut reachability = CausalReachability::new();
    for event_id in ordered_event_ids.iter().rev() {
        let mut descendants = BTreeSet::new();
        for child_event_id in children.get(event_id).expect("event has a child set") {
            descendants.insert(*child_event_id);
            descendants.extend(
                reachability
                    .get(child_event_id)
                    .expect("topological child reachability exists")
                    .iter()
                    .copied(),
            );
        }
        reachability.insert(*event_id, descendants);
    }
    reachability
}

fn collect_ambiguities(
    events: &BTreeMap<EventId, ReplayEvent>,
    reachability: &CausalReachability,
    ordered_event_ids: &[EventId],
    ready_at: &BTreeMap<EventId, usize>,
    time_frontier_boundaries: &BTreeMap<EventId, ExactTime>,
    mode: ReplayMode,
    limit: usize,
) -> Result<Vec<ReplayAmbiguity>, ReplayError> {
    let ordered = events.values().collect::<Vec<_>>();
    let positions = ordered_event_ids
        .iter()
        .enumerate()
        .map(|(position, event_id)| (*event_id, position))
        .collect::<BTreeMap<_, _>>();
    let mut ambiguities = Vec::new();
    for (index, first) in ordered.iter().enumerate() {
        for second in &ordered[index + 1..] {
            let Some(reason) = ambiguity_reason(first, second, mode) else {
                continue;
            };
            if reachability[&first.event_id].contains(&second.event_id)
                || reachability[&second.event_id].contains(&first.event_id)
            {
                continue;
            }
            if ambiguities.len() == limit {
                return Err(ReplayError::ResourceLimitExceeded {
                    resource: ReplayResource::Ambiguities,
                    limit,
                });
            }
            let emitted_first_event_id = if positions[&first.event_id] < positions[&second.event_id]
            {
                first.event_id
            } else {
                second.event_id
            };
            ambiguities.push(ReplayAmbiguity {
                first_event_id: first.event_id,
                second_event_id: second.event_id,
                mode,
                reason,
                emitted_first_event_id,
                tie_breaker: ambiguity_tie_breaker(
                    first,
                    second,
                    emitted_first_event_id,
                    positions[&emitted_first_event_id],
                    ready_at,
                    time_frontier_boundaries,
                    mode,
                ),
            });
        }
    }
    Ok(ambiguities)
}

fn collect_causal_time_conflicts(
    events: &BTreeMap<EventId, ReplayEvent>,
    reachability: &CausalReachability,
    mode: ReplayMode,
) -> Vec<ReplayCausalTimeConflict> {
    let mut conflicts = Vec::new();
    for ancestor in events.values() {
        for descendant in events.values() {
            if reachability[&ancestor.event_id].contains(&descendant.event_id)
                && definitely_before(descendant, ancestor, mode)
            {
                conflicts.push(ReplayCausalTimeConflict {
                    ancestor_event_id: ancestor.event_id,
                    descendant_event_id: descendant.event_id,
                    mode,
                });
            }
        }
    }
    conflicts
}

fn ambiguity_tie_breaker(
    first: &ReplayEvent,
    second: &ReplayEvent,
    emitted_first_event_id: EventId,
    emitted_first_position: usize,
    ready_at: &BTreeMap<EventId, usize>,
    time_frontier_boundaries: &BTreeMap<EventId, ExactTime>,
    mode: ReplayMode,
) -> ReplayTieBreaker {
    let emitted_second = if emitted_first_event_id == first.event_id {
        second
    } else {
        first
    };
    let time_frontier_boundary = time_frontier_boundaries[&emitted_first_event_id];
    let emitted_second_is_co_finalized = ready_at[&emitted_second.event_id]
        <= emitted_first_position
        && match mode {
            ReplayMode::ObservedTime => observed_window(emitted_second).0 <= time_frontier_boundary,
            ReplayMode::RecordTime => emitted_second.recorded_at == time_frontier_boundary,
            ReplayMode::WorldTime => emitted_second.world_start() == time_frontier_boundary,
        };
    if !emitted_second_is_co_finalized {
        return ReplayTieBreaker::TraversalReadiness;
    }
    if compare_hlc(first, second).is_eq() {
        ReplayTieBreaker::EventId
    } else {
        ReplayTieBreaker::HybridLogicalClock
    }
}

fn ambiguity_reason(
    first: &ReplayEvent,
    second: &ReplayEvent,
    mode: ReplayMode,
) -> Option<ReplayAmbiguityReason> {
    match mode {
        ReplayMode::ObservedTime => (!definitely_before(first, second, mode)
            && !definitely_before(second, first, mode))
        .then_some(ReplayAmbiguityReason::OverlappingObservedTime),
        ReplayMode::RecordTime => (first.recorded_at == second.recorded_at)
            .then_some(ReplayAmbiguityReason::EqualRecordedTime),
        ReplayMode::WorldTime => (first.world_start() == second.world_start())
            .then_some(ReplayAmbiguityReason::EqualWorldTime),
    }
}

fn select_next(
    ready: &BTreeSet<EventId>,
    events: &BTreeMap<EventId, ReplayEvent>,
    mode: ReplayMode,
) -> (EventId, ExactTime) {
    let time_frontier_boundary = ready
        .iter()
        .map(|event_id| {
            let event = events
                .get(event_id)
                .expect("ready event exists in replay set");
            match mode {
                ReplayMode::ObservedTime => observed_window(event).1,
                ReplayMode::RecordTime => event.recorded_at,
                ReplayMode::WorldTime => event.world_start(),
            }
        })
        .min()
        .expect("non-empty ready set has a temporal frontier");
    let event_id = ready
        .iter()
        .copied()
        .filter(|event_id| {
            let event = events
                .get(event_id)
                .expect("ready event exists in replay set");
            match mode {
                ReplayMode::ObservedTime => observed_window(event).0 <= time_frontier_boundary,
                ReplayMode::RecordTime => event.recorded_at == time_frontier_boundary,
                ReplayMode::WorldTime => event.world_start() == time_frontier_boundary,
            }
        })
        .min_by(|left_id, right_id| {
            compare_stable_tie_breakers(
                events
                    .get(left_id)
                    .expect("ready event exists in replay set"),
                events
                    .get(right_id)
                    .expect("ready event exists in replay set"),
            )
        })
        .expect("finite strict time order has a minimal ready event");
    (event_id, time_frontier_boundary)
}

fn definitely_before(left: &ReplayEvent, right: &ReplayEvent, mode: ReplayMode) -> bool {
    match mode {
        ReplayMode::ObservedTime => observed_window(left).1 < observed_window(right).0,
        ReplayMode::RecordTime => left.recorded_at < right.recorded_at,
        ReplayMode::WorldTime => left.world_start() < right.world_start(),
    }
}

fn observed_window(event: &ReplayEvent) -> (ExactTime, ExactTime) {
    let uncertainty_ns = i128::from(event.clock_uncertainty_ms) * 1_000_000;
    (
        ExactTime(event.observed_at.0 - uncertainty_ns),
        ExactTime(event.observed_at.0 + uncertainty_ns),
    )
}

fn compare_stable_tie_breakers(left: &ReplayEvent, right: &ReplayEvent) -> std::cmp::Ordering {
    compare_hlc(left, right).then_with(|| left.event_id.cmp(&right.event_id))
}

fn compare_hlc(left: &ReplayEvent, right: &ReplayEvent) -> std::cmp::Ordering {
    left.hlc
        .physical_time_ms
        .cmp(&right.hlc.physical_time_ms)
        .then_with(|| left.hlc.logical_counter.cmp(&right.hlc.logical_counter))
        .then_with(|| left.hlc.node_id.cmp(&right.hlc.node_id))
}

fn fixed_id(value: &[u8], field: ReplayIdentifierField) -> Result<[u8; 16], ReplayEventError> {
    let bytes: [u8; 16] = value
        .try_into()
        .map_err(|_| ReplayEventError::InvalidIdentifier(field))?;
    if bytes[6] >> 4 != 7 || bytes[8] & 0b1100_0000 != 0b1000_0000 {
        return Err(ReplayEventError::InvalidIdentifier(field));
    }
    Ok(bytes)
}

fn exact_time(
    value: Option<&prost_types::Timestamp>,
    field: ReplayTimestampField,
) -> Result<ExactTime, ReplayEventError> {
    let value = value.ok_or(ReplayEventError::MissingTimestamp(field))?;
    if !(MIN_TIMESTAMP_SECONDS..=MAX_TIMESTAMP_SECONDS).contains(&value.seconds)
        || !(0..1_000_000_000).contains(&value.nanos)
    {
        return Err(ReplayEventError::InvalidTimestamp(field));
    }
    Ok(ExactTime(
        i128::from(value.seconds) * NANOS_PER_SECOND + i128::from(value.nanos),
    ))
}
