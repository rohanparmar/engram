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

`ReplayMode::ObservedTime` orders producer observations using their clock
uncertainty windows. `RecordTime` orders immutable nanosecond record times.
`WorldTime` orders the start of each independently supplied Claim validity
interval. Attach the interval with `ReplayEvent::with_world_interval` and
use `recorded_claim_at` if the Claim was learned after the source Event.
`ReplayRequest::at_cut(world_ns, record_ns)` includes Claims valid at the
world instant and known by the inclusive record horizon. Use `add_claim_interval`
for Events that source multiple Claims. Each Event appears once, ordered by
the earliest valid start among its visible Claims. An absent interval
returns `UnsupportedWorldTime`.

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
path; complete cyclic-SCC evidence remains outside this bounded implementation.

This is an M1-008 candidate, not formal task completion. M1-003 and M1-004 are
still task dependencies, and Hub/edge storage adapters are outside this crate.
