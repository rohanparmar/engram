# Proposed persistent world-memory profiles

- **Status:** Draft, internal unreleased candidate
- **Authors:** Engram contributors
- **Created:** 2026-09-05
- **Discussion:** Pending maintainer review
- **Supersedes:** None
- **Superseded by:** None

## Summary

Extend the exact starter projector and its existing canonical persistence and
rebuild path with closed, evidence-backed world-memory profiles. Preserve
`owned_by` exact-v1 behavior and artifact bytes. This implements candidate E-06
and supports E-07/E-08 of the assigned persistent-memory campaign; it does not
self-approve C-03, release EMP or complete the captured-home acceptance gates.

## Motivation

The current executable projector, storage checks and replay verifier are
ownership-specific. Generic query filters cannot turn a taught storage
preference into an observed location or materialize either relation. The two
supplied campaign documents require these meanings to remain distinct.

## Detailed design

| Predicate | Closed profile | Scalar value | Meaning |
|---|---|---|---|
| `owned_by` | `OWNED_BY_V1` | Entity | Existing ownership semantics, unchanged |
| `normal_location` | `NORMAL_LOCATION_V1` | Entity | Taught default/preference, never an observation |
| `observed_at` | `OBSERVED_AT_V1` | Entity | Last observed anchor, at the Claim's world-valid start |
| `inside` | `INSIDE_V1` | Entity | Observed direct containment |
| `on` | `ON_V1` | Entity | Observed direct support |
| `in_room` | `IN_ROOM_V1` | Entity | Evidence-backed room membership |
| `traversable` | `TRAVERSABLE_V1` | Boolean | Temporary route/access observation with a finite interval |

All values are unitless. No profile produces another predicate automatically;
an inference must have its own Claim and retained lineage. Observation source
admission/validation must bind the anchor, selected evidence coordinate frame,
capture clock segment and exact observation time before returning schema
support. The pure projector does not resolve frames, call a model or manufacture
validator support. Every new world-profile Claim must have exact retained
Evidence lineage. Scope, trusted validator binding, identity conflicts,
replacement cycles and complete-input bounds retain the starter contract.

The shared world adjudicator is a separately versioned semantic artifact. It
inherits the starter's deterministic half-open timeline, no-last-write-wins
conflict handling and UNKNOWN/PROVISIONAL/DISPUTED vocabulary. Incompatible
profile/predicate/value shapes fail closed. Traversability without an explicit
world-valid end is invalid. Ownership's existing wrapper remains ownership-only.

The existing exact-v1 encoding and generic projection artifact remain unchanged;
new targets and the new adjudicator receipt identify new semantics. Old
ownership input/output bytes must be identical before and after this addition.

Persistence extends the existing current/history/replay-membership tables with
an additive migration. Closed profile checks and deferred revision integrity
checks are extended together. No second belief table or authoritative JSON
store is introduced. Replay selects the profile and artifact from its immutable
revision, reloads all canonical inputs and compares exact bytes and hashes.

Read responses must distinguish world-valid time from record time and include
evidence, source and projection versions, conflicts and alternatives. An old
`observed_at` is a last-seen hint, not an assertion of an unobserved new position.
Freshness is computed for the current task/action request; immutable Claims and
observation timestamps are never rewritten to make memory appear fresh.

## Compatibility

The internal Draft world reader accepts a bounded set of complete keys in
preauthorized scopes and freezes them in one read-only database snapshot. It
shares canonical replay loaders, regenerates typed projections and checks exact
bytes/hashes/artifacts before returning any result. Record-time revision and
world-time segment selection are independent. Current reads also verify the
materialized pointer; unavailable lineage fails the whole read. Its read clock
is not a commit-final knowledge watermark. Public DTOs, current lifecycle
authorization, identity alternatives and source-clock/age presentation remain
separate integration work; the internal reader does not claim those guarantees.

Additive internal Draft behavior only. Existing ownership methods remain strict
and old artifact descriptors, hashes and golden bytes are retained. A public
cross-repository release requires C-03/maintainer acceptance and generated
protocol/SDK conformance. Unknown profiles must fail, not decode as ownership.

## Security, privacy, and safety

Existing tenant/site/purpose/privacy RLS, current parent visibility and immutable
history apply. A missing or hidden source fails the complete projection; it is
not dropped to let a remaining value win. Evidence lineage does not authorize
evidence reads. Neither a preference nor an observed relation grants permission
to move an object. Retrieval remains separate from current dispatch authority.

No policy, consent, retention, physical dispatch or model-promotion rule changes.
Source revocation must invalidate access and derived applicability independently
of historical audit retention, using the campaign's lifecycle work.

## Validation and observability

Require separate-predicate and exact-type tests; unsupported profile rejection;
finite traversability expiry; observation/evidence absence rejection; disputed
alternatives; replacement and permutation replay; old ownership golden-byte
compatibility; scoped PostgreSQL transactional persistence and no-op retry;
old/new revision rebuild; unavailable/hidden input failure; temporal read and
task freshness tests. A fixture gate does not claim real capture, perception,
qualified geometry, robot physics or empirical memory advantage.

## Migration

Allocate the next unused migration at implementation time. Extend checks and
their deferred replay-integrity function without editing historical migrations.
No automatic data backfill, inferred location or ownership rewrite. Apply the
additive migration before new writers; preserve old readers for old profiles.
Rollback is forward-only: stop new writers and retain immutable source/history.

## Alternatives

Reusing `owned_by` for all Entity-valued relations loses meaning and replay
provenance. A generic unconstrained predicate/value projector silently widens
the accepted ontology. A parallel memory database forks canonical authority.
All three are rejected.

## Unresolved questions

Final cross-repo C-03 acceptance, producer frame/clock qualification profiles and
action-specific freshness budgets require the corresponding source/runtime
evidence and maintainer review. This RFC does not invent geometry tolerances,
physical validity, or a production source-policy activation service.

## Decision

Pending a non-conflicted maintainer. No acceptance or locked-decision approval
is inferred from this internal implementation proposal.
