# Engram deterministic replay candidate

`engram-replay` is a pure, bounded planner over replay-critical metadata from
immutable `EventEnvelope` values. It reads no clock, database, network, policy,
or process state. Storage adapters remain responsible for authorization,
admission provenance, exact-wire verification, and selecting one fixed,
same-tenant/site event set.

The public seam is `plan(ReplayRequest)`. Successful plans identify the Draft
`engram.event-replay/draft-m1-008-v1` semantic profile and selected mode. Causal
parents are hard precedence. Among causally ready events, the planner preserves
definite time precedence and uses HLC physical time, logical counter, opaque
node bytes, and event ID to produce one stable total extension. Inputs and graph
operations use ordered standard-library collections, so hash or arrival
iteration cannot choose the result.

`ReplayMode::ObservedTime` uses the symmetric interval
`observed_at +/- clock_uncertainty_ms`. It is deliberately **not** Engram
World-valid time: World-valid time applies to Claims, and this candidate does
not project or adjudicate Claims. `ReplayMode::RecordTime` uses exact immutable
`recorded_at`, including nanoseconds. `ReplayMode::WorldTime` makes the source
gap representable but returns `ReplayError::UnsupportedWorldTime` before
resource or event-set validation; it does not invent Event world-time semantics.

When causally unrelated observation intervals overlap, or causally unrelated
record times are equal, the total plan remains deterministic but returns each
ambiguous pair explicitly in event-ID order. Each receipt records the mode,
event emitted first, and whether HLC, event ID, or traversal readiness supplied
the linearization. A selected time that definitely reverses a causal path is
reported as a sorted ancestor/descendant conflict while causal order still
wins. Caller-provided limits bound event count, aggregate causal edges, parents
per event, unordered pairwise relation work (and therefore the maximum possible
conflict receipts), and ambiguity receipts as a tighter output cap. `UUIDv7`
shape and replay-critical envelope metadata are checked before planning. Missing
parents, duplicates, equivocation, mixed scope, resource overflow, and causal
cycles are typed failures. Cycle evidence is one deterministic closed causal
path; complete cyclic-SCC evidence and time cutoffs remain outside this bounded
implementation.

This is an M1-008 candidate, not formal task completion. M1-003 and M1-004 are
still task dependencies, and Hub/edge storage adapters are outside this crate.
