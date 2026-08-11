# Proposed deterministic event replay semantics

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes a bounded, deterministic replay model for an identical set of
admitted `engram.v1.EventEnvelope` values. Explicit causal parents are hard
ordering edges. Causally ready events are then selected by the chosen time mode,
the event HLC, and raw event ID bytes. Stable linearization never converts an
unknown causal relationship into a known one: the result carries deterministic
pairwise ambiguity receipts whenever the selected time domain cannot establish
an order.

The candidate exposes two event-time modes:

- **record time**, based on the exact immutable `recorded_at` value; and
- **observed time**, based on `observed_at` plus a proposed symmetric source-clock
  uncertainty interval.

It does not call observed time **world-valid time**. Engram's canonical glossary,
product specification, and `Claim` machine contract reserve world-valid time for
the interval during which a Claim applies to the physical world. An
`EventEnvelope` has no world-valid interval. The M1-008 task graph currently asks
for a world-time event replay mode, so that requirement remains a source gap
requiring an authorized decision rather than an implementation alias.

This document is a proposal only. It makes no protocol, API, database, release,
or task-completion claim. M1-008 remains `TODO`: its M1-003 and M1-004
dependencies remain `TODO`, both ledger implementations are explicitly local
candidates, this RFC is unaccepted, and the world-time source gap remains open.

## Motivation

M1-008 requires replay of the same event set independently of arrival order,
using causal dependencies, observed time with uncertainty, HLC, and stable
tie-breakers. It also requires unresolved causal ambiguity to remain visible and
causal cycles to be rejected and explained. FR-EVT-003 separately requires
random permutations to produce an identical replay hash and to surface
ambiguous order explicitly.

The existing sources do not define enough detail for interoperable behavior:

- no source defines the interval represented by `clock_uncertainty_ms`;
- the HLC fields exist, but their complete comparator is not specified;
- no stable final tie-break field is selected;
- replay mode is not defined as selection, ordering, or both;
- missing or out-of-window causal parents have no replay rule;
- no public ambiguity, cycle explanation, or replay receipt shape exists; and
- "world-time" conflicts with the Claim-specific meaning of world-valid time.

The current M1-007 CLI does not settle these questions. It orders one robot boot
by source sequence and optionally filters by `recorded_at`; its task report
explicitly says that this is not causal replay.

An RFC is required because these choices affect public replay semantics and
downstream M1-009 timelines, M2 projections, compatibility, and replay hashes.
An implementation-local ADR cannot redefine the public meaning of time or
ambiguity.

## Detailed design

### Scope and non-goals

The candidate is a pure ordering operation over a finite, caller-authorized set
of exact admitted event envelopes. It does not:

- admit, authenticate, authorize, mutate, repair, or fetch events;
- infer truth, Claim validity, or physical-action Authority;
- reconstruct exact envelopes from relational projections;
- define pagination, a public EMP message, an HTTP response, or a public hash
  encoding; or
- assign world-valid intervals to Events.

The caller performs tenant, site, purpose, privacy, retention, and admission
checks before invoking replay. The replay core reads no wall clock and performs
no database or network I/O.

### Input authority and exactness

Each input event is supplied as the exact admitted `EventEnvelope` wire together
with enough owning admission metadata to prove that the bytes are canonical for
the caller's candidate scope. Every event in one replay operation must belong to
the same authorized tenant and site.

For the PostgreSQL candidate, `event_admission_records.protobuf` is the exact
source. The ordinary `events.observed_at` and `events.recorded_at` columns are
microsecond query projections and must not replace exact Protobuf
seconds/nanoseconds. The normalized `event_causal_parents` relation is useful for
querying membership but cannot reconstruct an exact envelope. For the SQLite
candidate, the exact stored `protobuf` value is the source.

A sidecar-less legacy PostgreSQL event, a missing exact SQLite envelope, a
stored row/envelope identity or scope mismatch, a stored/current schema-receipt
mismatch, a duplicate event ID, or conflicting replay metadata for one event ID
fails before ordering. The current Hub adapter does not compare the ordinary
microsecond relational time projections to the exact wire, so it makes no
projection-consistency claim. The candidate never fabricates missing exact
data.

### Caller-owned resource bounds

The caller supplies and enforces explicit non-negative limits for:

- event count;
- total exact input bytes;
- total causal edge count; and
- causal parents per event;
- total unordered pairwise relations evaluated; and
- pairwise ambiguity receipt count.

This RFC does not propose global numeric values. Different callers have
different latency and memory budgets, and fixed product limits require evidence.
The same successful event set has the same semantic result regardless of a
higher limit. Exceeding a limit returns a typed error before any partial replay
result. Counts use checked arithmetic. The pairwise-work bound is checked before
graph traversal or diagnostic allocation, and the ambiguity-receipt cap may be
stricter than that work bound.

One closed cycle witness is bounded by the accepted event limit, so cycle
explanation does not require a second truncating cap.

### Identity and causal closure

The replay set is keyed by the raw 16-byte `event_id`. Input order, database row
order, batch position, and causal-parent repeated-field position have no replay
meaning.

For every `(child, parent)` named by `child.causal_parent_ids`, the exact parent
must also be present in the selected replay set. This is **exact causal
closure**. A missing parent returns `MISSING_CAUSAL_PARENT` with the
lexicographically first missing `(child_event_id, parent_event_id)` witness and
no replay order. The core does not fetch or silently treat a missing parent as
already satisfied.

The strict rule also applies when an adapter selects a time-bounded set. If a
selected child names a parent excluded by that selection, the result is an
incomplete replay window, not a history with the dependency erased. A future
boundary-certificate design may support closed prefixes or externally satisfied
parents, but it is outside this candidate.

Each causal parent creates the hard directed edge `parent -> child`. Transitive
causal reachability is semantic precedence. Clock values and stable tie-breakers
never reverse a causal edge. The canonical byte ordering currently required for
`causal_parent_ids` is envelope encoding; it does not order parents relative to
one another.

### Time modes

The pure candidate orders the complete fixed set supplied by its caller. It
does not select by time or expose a cutoff. A storage or API adapter that later
adds a cutoff must first select a fixed set, preserve causal closure, and then
pass that whole set to this planner; cutoff and snapshot semantics remain a
separate contract.

#### Record-time mode

In `RECORD_TIME`, among causally ready events, an earlier exact `recorded_at`
has priority. Equal record times fall through to HLC and event ID.

This mode reconstructs the durable record chronology represented by the input.
It does not claim the earlier-recorded event happened first in the physical
world, caused a later event, or was true before it. Later Hub receipt, queue,
replication, and projection times are not substitutes for `recorded_at`.

#### Observed-time mode

In `OBSERVED_TIME`, each event's proposed closed interval is:

```text
earliest_observed = observed_at - clock_uncertainty_ms
latest_observed   = observed_at + clock_uncertainty_ms
interval          = [earliest_observed, latest_observed]
```

Arithmetic is exact in `i128` integer nanoseconds; one uncertainty millisecond
is exactly 1,000,000 nanoseconds. The complete admitted Protobuf timestamp range
plus maximum `u32` uncertainty remains within this representation. The interval
is deliberately symmetric and closed in this proposal. Neither choice is
attributed to the current product specification.

For two causally ready events `a` and `b`, `a` is definitely observed before `b`
only when:

```text
a.latest_observed < b.earliest_observed
```

Touching or overlapping intervals do not establish observed order. The
EventEnvelope `clock_uncertainty_ms` is used for this interval. The distinct HLC
`source_clock_uncertainty_ms` value is preserved but does not alter this
candidate comparator.

`OBSERVED_TIME` is not named `WORLD_TIME`. Event observation time can support an
event timeline, but it is not the Claim `valid_time` interval.

### HLC and stable tie-breakers

When the selected time domain cannot choose among causally ready events, the
candidate compares HLC values lexicographically by:

1. signed `physical_time_ms`;
2. unsigned `logical_counter`; and
3. unsigned bytewise `node_id`.

If the complete HLC values are equal, raw 16-byte `event_id` values are compared
in unsigned bytewise lexicographic order. UUIDv7 timestamp fields are not parsed
for this comparison. The event ID is only a stable final tie-breaker.

Neither HLC order nor event-ID order creates a causal edge or resolves an
ambiguity receipt. They provide a deterministic linearization after higher
semantic evidence is exhausted.

### Deterministic causal linearization

After exactness, limits, closure, and cycle validation, replay uses a stable
Kahn-style topological traversal:

1. Construct the graph from `parent -> child` edges.
2. Maintain the causally ready set containing every remaining zero-indegree
   event.
3. In `RECORD_TIME`, retain the ready events with the minimum exact
   `recorded_at`.
4. In `OBSERVED_TIME`, retain each ready event for which no other ready event is
   definitely observed before it.
5. Select one retained event by the HLC comparator and then raw event ID.
6. Emit it, remove its outgoing edges, and repeat.

All set, map, node, and edge iteration that can affect output uses raw-byte-sorted
event IDs. Arrival order and database plan order are never inputs to a semantic
choice.

This traversal keeps causality dominant without creating clock-derived graph
cycles. If an explicit causal path conflicts with the selected time domain, the
causal path wins and the result includes a deterministic
`CAUSAL_TIME_CONFLICT` diagnostic for the affected pair.

### Pairwise ambiguity receipts

Before flattening the result, the candidate evaluates every unordered pair of
events under the caller's pair-count bound. Pairs related by causal reachability
are not ambiguous, although they may receive a causal/time conflict diagnostic.

For a causally incomparable pair, the result contains an ambiguity receipt when:

- `RECORD_TIME`: the two exact `recorded_at` values are equal; or
- `OBSERVED_TIME`: the two proposed observed-time intervals touch or overlap.

Each receipt contains only:

- the two raw event IDs in ascending byte order;
- the replay mode;
- `EQUAL_RECORD_TIME` or `OVERLAPPING_OBSERVED_INTERVAL`;
- which event the deterministic linearization emitted first; and
- whether HLC, event ID, or traversal readiness supplied that choice.

`TRAVERSAL_READINESS` means the two ambiguous events were not in the same
time-priority frontier when the first was emitted—for example, the other event
was still waiting on an ancestor. It prevents a post-hoc pairwise clock
comparison from falsely claiming that HLC or event ID caused the linearization.

Receipts are sorted by their event-ID pair. They are part of replay outcome
equality. A caller must not drop them while presenting the flattened event
order, because doing so would turn deterministic presentation into an invented
causal claim.

This pairwise representation is intentionally simple and exact. It is quadratic
in the event count, which is why the caller owns an explicit receipt bound. A
future accepted representation may compress receipts into frontiers without
changing their meaning.

### Causal cycles and explanation

Cycle validation considers only explicit causal edges. Time and tie-break fields
never manufacture graph edges.

If any cyclic residual graph exists, replay returns `CAUSAL_CYCLE`, emits no
partial order, and reports one deterministic closed causal path. Traversal
begins from the smallest residual event ID, follows the smallest residual
parent at each step, removes any non-cyclic prefix, rotates the discovered cycle
to its smallest member, and repeats that member at the end. The witness is a
real cycle, independent of arrival order, and bounded by the event limit.
Reporting every cyclic strongly connected component and every internal edge
remains a possible future public error shape rather than a claim of this
candidate.

Although current admission rejects an event naming itself as a parent, replay
checks self-edges defensively because legacy or corrupted inputs must not evade
cycle rejection.

### Outcome and hash boundary

A successful candidate outcome consists of:

- replay semantic profile identifier;
- time mode;
- ordered event IDs referring to the unchanged exact envelopes;
- pairwise ambiguity receipts; and
- causal/time conflict diagnostics.

A failure contains a typed reason and deterministic bounded evidence, but no
partial event order. No current accepted source defines a public canonical
encoding or digest for this outcome. Tests must first compare the complete
structured outcome directly. A public replay receipt encoding and hash suite
remain an unresolved RFC decision; a test-only digest must be labeled as such.

### Risks and failure behavior

- A stable flattened order can be mistaken for causality. Pairwise ambiguity and
  causal/time-conflict diagnostics therefore remain part of the outcome rather
  than optional debug data.
- Source clocks and HLC values may be wrong or adversarial. Explicit causal edges
  remain dominant, and clock order grants no trust or Authority.
- Pairwise ambiguity evaluation is quadratic. Caller-owned bounds reject work
  before receipt allocation instead of truncating evidence or exhausting the
  process.
- Strict closure can reject useful pages and record-time windows. Relaxing it
  without an authenticated boundary proof would silently erase dependencies, so
  this usability cost is retained in the candidate.
- Exact-wire-only replay excludes legacy rows. Fabricating missing bytes would
  be a larger integrity failure than returning an explicit unsupported result.
- Changing any proposed interval, comparator, or receipt rule can change replay
  hashes. Candidate results must carry their semantic profile and must not be
  relabeled after a rule changes.

## Compatibility

This proposal adds no Protobuf field, service method, HTTP route, database
migration, generated binding, or released replay receipt. It can therefore be
evaluated as a local candidate without changing current wire compatibility.

Compatibility requirements for a future implementation are:

- preserve exact admitted EventEnvelope bytes and admission receipts;
- do not reconstruct replay input from lossy PostgreSQL timestamp projections;
- do not reinterpret source-sequence replay as causal replay;
- do not silently rename existing M1-007 `RECORD_TIME` output as this complete
  semantic profile;
- reject sidecar-less legacy data for exact replay instead of backfilling it; and
- return a typed unsupported/source-gap result for a requested `WORLD_TIME`
  event mode until an accepted RFC resolves the conflict.

Changing the uncertainty interval, HLC comparator, final tie-breaker, closure
rule, ambiguity meaning, or outcome encoding changes replay results and requires
profile/version negotiation. An accepted successor must preserve old profile
implementations while their support window remains active.

## Security, privacy, and safety

Replay operates only after authenticated scope and admission filtering. The
caller must enforce tenant, site, person, purpose, privacy, retention, and
authorization boundaries before loading exact envelopes or causal parents.
Missing or unauthorized parents use the same non-disclosing failure class; the
replay core must not reveal whether an inaccessible cross-scope event exists.

Bounds are checked before graph and pairwise allocation to prevent event-count,
edge-count, and quadratic diagnostic-work exhaustion. Exact integer arithmetic
prevents timestamp wraparound. A limit failure, malformed exact envelope,
stored row/envelope identity or scope mismatch, stored/current schema-receipt
mismatch, missing parent, or cycle fails closed without partial output.

Replay order is not truth, authorization, permission, or physical dispatch.
Observed time is source-asserted and may be wrong. HLC and UUID order provide
determinism, not trust. Ambiguity and clock-conflict receipts must remain
available to downstream projections and interfaces so that a stable order does
not become an unsupported certainty claim.

The candidate adds no retention behavior and never copies payload or evidence
content into diagnostics. Diagnostic identifiers remain within the caller's
authorized scope and follow the same logging and retention policy as the
underlying events.

No physical-pilot, deployment, protocol-release, or locked-decision approval is
granted by this Draft.

## Validation and observability

Formal evidence must map to M1-008 and FR-EVT-003 as follows:

| Obligation | Required evidence |
|---|---|
| Same set, random arrival orders, same result | Property tests permute exact input wires and assert equality of ordered IDs, ambiguity receipts, conflict diagnostics, and typed failures. |
| Replay hash | After an outcome encoding/hash is accepted, every permutation produces the same hash. Until then, compare the complete structured outcome and label any test digest non-public. |
| Causal precedence | Parent precedes child under conflicting observed time, record time, HLC, UUID creation time, and arrival order. The conflicting clock produces a diagnostic rather than reversing the edge. |
| Clock skew | Fixtures cover zero uncertainty, disjoint intervals, touching endpoints, overlap, maximum unsigned uncertainty, and the admitted timestamp extremes without overflow. |
| Distinct uncertainty fields | Changing only HLC uncertainty does not change this candidate's observed interval; changing envelope uncertainty does. Both remain visible to callers. |
| HLC ordering | Fixtures cover signed physical time, logical-counter boundaries, opaque node-byte ordering, complete HLC equality, and event-ID fallback. |
| Ambiguity preservation | Overlapping/equal-time incomparable pairs produce the same sorted receipts under every permutation; HLC, event-ID, and traversal-readiness provenance do not remove them. |
| Exact closure | Missing parents, duplicate IDs, conflicting identity reuse, and sidecar-less legacy events fail deterministically with no partial order. |
| Causal cycles | A cyclic graph returns one identical deterministic closed path under every input permutation and no partial order. Complete multi-SCC evidence remains future work. |
| Record-time mode | Exact immutable `recorded_at` priority extends causal order; a caller owns any snapshot or cutoff selection. |
| Observed-time mode | Definite interval precedence extends causal order, followed by HLC and event ID; a caller owns any snapshot or cutoff selection. |
| World-time requirement | Remains unmet until an accepted decision supplies Event world semantics or corrects M1-008 to observed-time replay. |
| Downstream projection determinism | Same accepted replay outcome plus the same artifact versions produces identical projection hashes; this does not replace proof of ordering correctness. |

Property generators must stay under explicit caller limits and include graphs
with disconnected components, long chains, diamonds, overlapping intervals,
equal HLCs, and delayed parents. Failure tests must prove that limit and cycle
errors contain no partial order.

Implementations may expose counts and durations for successful replay,
ambiguity, causal/time conflicts, missing parents, cycles, and limit rejection.
Metric names and cardinality budgets are not fixed by this RFC; raw event IDs
must not become unbounded metric labels.

## Migration

The proposed rollout order is:

1. Resolve the questions below through the RFC process, including the
   world-time/observed-time conflict.
2. Complete and accept M1-003 and M1-004 with authenticated production authority
   and exact replay inputs.
3. Implement the pure bounded replay core behind an explicit candidate profile,
   with no public API claim.
4. Run the complete permutation, clock-skew, ambiguity, closure, and cycle
   evidence matrix against exact SQLite and PostgreSQL candidate inputs.
5. Define and review any public replay outcome, cursor, canonical encoding,
   hash, and profile negotiation before exposing them through EMP, HTTP, CLI, or
   Inspector surfaces.
6. Update the task report and task graph only after every dependency,
   implementation requirement, acceptance criterion, and required test has
   evidence.

No data backfill is proposed. Existing exact envelopes remain immutable.
Sidecar-less events remain legacy/unverified rather than receiving invented
wire bytes or receipts.

Rollback disables the candidate replay adapter and restores the prior reader.
Because the candidate performs no writes and adds no migration, rollback does
not mutate or delete event, admission, outbox, quarantine, evidence, or Claim
history. Preserve any replay evidence produced under a named candidate profile;
do not relabel it as evidence for a different comparator.

## Alternatives

### Use arrival or database row order

Rejected because it directly violates arrival-order independence and changes
under replication, query planning, and retry timing.

### Sort one composite tuple and ignore the causal graph

Rejected because any clock or UUID tuple can place a child before its explicit
parent. Causal dependencies are hard edges, not a high-weight suggestion.

### Use source sequence as universal replay order

Rejected because source sequence is scoped to one robot boot/session and does
not order non-robot, cross-robot, or cross-boot events. It remains useful for
bounded source reads and acknowledgements, not general causality.

### Treat `observed_at` as world-valid time

Rejected because it collapses Event observation time into the Claim-validity
interval and weakens a locked bitemporal distinction.

### Use HLC or event ID silently for every incomparable pair

Rejected because it produces a stable list by erasing the required ambiguity.
The candidate uses those values for presentation order while retaining an
ambiguity receipt.

### Reconstruct envelopes from normalized database columns

Rejected because PostgreSQL timestamp projections lose nanoseconds and current
normalized causal/evidence tables do not reconstruct exact repeated content.

### Automatically fetch or assume missing parents

Rejected for the candidate because hidden I/O makes the event set, scope, and
failure behavior caller-dependent. Strict closure gives one deterministic
boundary. A future authenticated boundary certificate is a separate design.

### Emit only topological frontiers

Credible but not selected for the minimal candidate. Frontiers preserve
incomparability but do not by themselves provide the total deterministic event
order required by current acceptance wording. Pairwise receipts preserve exact
ambiguity alongside one stable flattening.

### Emit unbounded pairwise receipts

Rejected because ambiguity output is quadratic for a fully incomparable set.
The caller-owned bound makes the cost explicit and fails rather than silently
truncating evidence.

## Unresolved questions

1. Will maintainers correct M1-008 from `world-time` to `observed-time` for Event
   replay, or define a distinct source-backed Event world-time contract?
2. Is the proposed symmetric closed observed interval correct? Should touching
   intervals remain ambiguous, and how should the HLC uncertainty participate?
3. Do record/observed modes control selection and ready-event priority exactly as
   proposed, or should filtering and ordering be independent options?
4. Will maintainers accept HLC ordering by signed physical time, unsigned logical
   counter, and unsigned opaque node bytes, followed by raw event ID bytes?
5. Is strict closure required for every replay, or may an authenticated boundary
   certificate identify parents satisfied outside a selected prefix or page?
6. Are pairwise ambiguity receipts the accepted public meaning, and may a future
   compressed frontier representation be proven equivalent?
7. What public EMP/API error and receipt types, canonical bytes, digest suite,
   semantic profile identifier, and negotiation rules are required?
8. Which caller-owned default limits and operational profiles have benchmark and
   threat-model evidence? Must any limits become public interoperability bounds?
9. Must every cyclic SCC and internal edge be reported, or is one deterministic
   closed cycle path enough for a public error while complete evidence remains
   internal?
10. What support policy applies to exact candidate envelopes, legacy events
    without admission sidecars, and replay outcomes produced under superseded
    profiles?
11. Is first-durable-recorder ownership of immutable `recorded_at` accepted for
    every edge, direct-Hub, relay, and import path, or will the EventEnvelope RFC
    choose another model?
12. Which domain, protocol, database, compatibility, security, privacy, and
    safety reviewers are required before acceptance?

## Decision

**Pending.** No non-conflicted maintainer decision, permanent RFC number,
required-reviewer set, accepted replay outcome contract, world-time resolution,
or locked-decision human approval has been recorded. M1-003, M1-004, and M1-008
remain `TODO`. This Draft must not be described as accepted EMP semantics, task
acceptance, a released replay profile, deployment authority, or permission to
reinterpret Event observed time as Claim world-valid time.
