# Proposed append-only Claim-lineage contract

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the missing public semantics for M2-003. Claim lineage is
immutable evidence about why Claims relate; it never rewrites either Claim and
does not materialize a current Belief. The contract supports Claim-to-Claim
relations, Claim-to-exact-admitted-evidence relations, complete generator
provenance, database-owned record time, exact retries, bounded direct traversal,
and concurrency-safe rejection of semantic cycles.

The current draft EMP `ClaimEdge` is not sufficient: it has no `CORRECTS` kind,
evidence target, generator Actor/model receipt, purpose binding, Authority
receipt, or retry identity. Until this RFC is accepted, the implementation may
use explicit internal typed fields and forward-only relational migrations, but
must not edit generated code, silently reinterpret legacy rows, or claim EMP
interoperability.

## Meaning and direction

Every Claim-to-Claim edge has one precise direction:

| Relation | Direction |
|---|---|
| `SUPPORTS` | supporting Claim to supported Claim |
| `CONTRADICTS` | canonical lower Claim ID to higher Claim ID; meaning is symmetric |
| `SUPERSEDES` | new Claim to old Claim |
| `CORRECTS` | correcting Claim to corrected Claim |
| `DERIVED_FROM` | derived Claim to upstream Claim |
| `DEPENDS_ON` | dependent Claim to prerequisite Claim |
| `SAME_PROPOSITION_AS` | canonical lower Claim ID to higher Claim ID; meaning is symmetric |
| `NARROWS_SCOPE_OF` | narrower Claim to broader Claim |

`SUPERSEDES` and `CORRECTS` do not require the new Claim's world-valid start to
be later. Late-arriving evidence may correct earlier world history. Neither
relation changes a stored status or deletes a Claim.

Claim-to-evidence edges use a focal Claim plus an exact evidence-reference key.
For `SUPPORTS` and `CONTRADICTS`, the evidence supports or contradicts the
Claim. For `DERIVED_FROM` and `DEPENDS_ON`, the Claim derives from or depends on
the evidence. Other relation kinds cannot target evidence.

## Exact evidence identity

M1-005's lossless admitted evidence identity is the composite
`(EventId, reference_ordinal)` in `event_mcap_evidence_references`. It retains
the admitted MCAP selector, including exact nanosecond and frame bounds. An old
`EvidenceSegmentId` is not equivalent and must not be substituted.

Lineage traversal may return this composite key after proving the edge and
reference are visible. It does not return evidence bytes, a presigned URL, or
authorization to open the evidence. Evidence access performs its own policy and
catalog checks.

## Edge identity, provenance, and retry

Every new edge has a UUIDv7 Edge ID and binds:

- tenant, Site, and one exact purpose;
- one focal/source Claim;
- one target Claim or exact admitted evidence reference;
- relation kind;
- source Event, whose visible admission sidecar is required;
- generating Actor, which equals the authenticated Actor;
- generator type and version;
- model artifact ID, version, content hash, input hash, and prompt hash exactly
  when model-generated;
- optional historical `{authority_id, authority_epoch}` receipt;
- bounded canonical metadata; and
- a database-owned record time.

The Authority receipt records historical context only. It is not a grant and
cannot bypass current Cedar, current Authority, MemTrust, decision expiry, or
action-time reauthorization.

All caller-owned fields participate in one append fingerprint. Record time is
the only excluded field. Under a scoped Edge-ID lock, an exact retry returns the
original record time and fingerprint; reuse of an Edge ID with different
content is a nondisclosing conflict. Retry classification precedes current-parent
checks because a once-valid parent may later become unavailable without making
the original immutable append invalid.

## Scope, visibility, and privacy

An edge cannot widen either endpoint. Admission requires every Claim, Event,
Event-admission record, Actor, and evidence reference to be visible in the same
authenticated tenant, Site, and exact purpose. Traversal returns an edge only
when every parent required to interpret it remains visible in that transaction.

Purpose-scoped RLS is necessary but not sufficient for privacy. Privacy class,
visibility-group entitlement, consent, and redaction policy remain separate
authorization work. A lineage edge never grants access to a hidden Claim or
evidence payload.

## Cycle and symmetry rules

Self-loops are always invalid. Symmetric `CONTRADICTS` and
`SAME_PROPOSITION_AS` edges store endpoints in canonical UUID-byte order, so
reversed inputs have one endpoint representation. Separate Edge IDs may still
record distinct immutable assertions of that relation.

Directed cycle checks operate within semantic families:

- replacement: `SUPERSEDES`, `CORRECTS`;
- dependency: `DERIVED_FROM`, `DEPENDS_ON`;
- epistemic support: `SUPPORTS`; and
- scope narrowing: `NARROWS_SCOPE_OF`.

A new edge is rejected when its target already reaches its source within the
same family. Families are not merged: a Claim may derive from another Claim
that independently supports it. Symmetric edges do not participate in directed
cycle traversal.

The persistence guard takes one transaction advisory lock for the authenticated
tenant, Site, purpose, and family before recursive reachability. Endpoint-only
locks are insufficient because two concurrent inserts with disjoint endpoints
can close one longer cycle. The coarse family lock is the simple correctness
choice until measured throughput justifies a more granular algorithm.
Cycle-checked appends require `READ COMMITTED`: the procedural recursive query
then refreshes its snapshot after any advisory-lock wait and observes the
winning transaction. Fixed-snapshot isolation is rejected rather than risking
write skew.

## Persistence and compatibility

Existing tuple-keyed Claim edges remain immutable contract version zero. No
Edge ID, record time, generator provenance, exact evidence selector, or retry
receipt is inferred for them. New writes use contract version one and cannot opt
back into the legacy contract.

Because PostgreSQL enum values added inside a transaction cannot be used safely
until commit, `CORRECTS` is introduced in a dedicated migration before the
lineage-shape migration. The version-one shape permits exactly one target:

- a canonical version-one target Claim; or
- an admitted Event evidence reference identified by Event ID and ordinal.

Versioned domain-separated internal canonical-envelope bytes and their SHA-256
receipt, plus exact record-time sidecars, remain authoritative. The internal
envelope is deliberately not described as Protobuf or released EMP wire.
Relational metadata/time/endpoint fields are checked query projections.
Existing RLS and UPDATE/DELETE/TRUNCATE rejection remain in force. Indexes
cover Edge ID, outgoing/incoming Claim adjacency, evidence targets, and family
reachability.

## Bounded traversal

The first public storage seam returns only direct incident edges in deterministic
Edge-ID order. Pages return at most 16 rows and buffer at most 17. The cursor is
exclusive and is not a transaction-wide graph snapshot. A caller may follow a
visible neighboring Claim ID with another independently authorized request.

Unbounded recursive graph responses, general evidence-dependency DAGs, derived
feature lineage, validator dependencies, and independent evidence-root
calculation belong to M5-009.

## Proposed EMP changes

After acceptance, update canonical Protobuf additively to:

1. add `CLAIM_EDGE_TYPE_CORRECTS` without renumbering existing values;
2. represent a target as one of Claim ID or exact Event evidence-reference key;
3. add generator Actor/type/version and conditional model receipt;
4. add exact purpose and optional Authority receipt;
5. define retry/fingerprint and canonical-metadata semantics; and
6. preserve unknown fields for forward compatibility.

Exact field numbers and whether Claim/evidence lineage uses one extended
`ClaimEdge` or a sibling message remain part of RFC review. Generated bindings
must be rebuilt from canonical Protobuf; no generated file is hand-edited.

## Validation

Acceptance requires:

- constructor and fingerprint mutation coverage for every relation and target;
- symmetric canonicalization and self-loop rejection;
- complete generator/model provenance tests with redacted diagnostics;
- exact retry and conflicting retry tests;
- hidden, dangling, cross-Site, wrong-purpose, and sidecarless-parent tests;
- original-Claim readability after supersession/correction;
- two-node, long, same-family, and permitted cross-family cycle fixtures;
- concurrent cycle-closing writers where exactly one commits;
- UPDATE, DELETE, and TRUNCATE rejection;
- exact Event/reference-ordinal traversal into M1-005; and
- bounded deterministic adjacency paging, rollback, and restart proof.

## Alternatives

- **Use only `SUPERSEDES` for correction:** rejected because replacement and
  correction have different epistemic meaning and M2-008 explicitly requires
  both to be replayable.
- **Use legacy EvidenceSegment IDs:** rejected because they discard the exact
  admitted MCAP selector and cannot prove the same evidence slice.
- **Store provenance in metadata:** rejected because generator identity and
  model receipts are core replay semantics, not extensions.
- **Run one global cycle DAG:** rejected because it forbids valid cross-family
  relations and conflates epistemic, dependency, replacement, and scope edges.
- **Mutate Claim status:** rejected because Claim history is append-only and a
  projector may derive current state from immutable lineage.

## Unresolved questions

- Whether edge metadata should remain a generic Struct after public protocol
  review or become a closed reason/verdict vocabulary.
- Whether Authority receipts belong on every generated edge or only relations
  later used directly in action-relevant decisions.
- The complete privacy/visibility inheritance and redaction-receipt behavior.
- Whether direct traversal needs a frozen-snapshot cursor in M2-004.
- How legacy tuple-keyed edges appear in a complete mixed-version export.

## Decision

Pending review and approval by a non-conflicted maintainer. This draft permits
an internal feature candidate but does not change EMP, satisfy formal
dependencies, authorize deployment, or mark M2-003 complete.
