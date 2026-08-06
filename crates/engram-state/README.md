# Engram state prototype

`engram-state` currently exposes one pure seam: `project_ownership`. It accepts
the complete immutable claim set for one subject, explicit ownership-transfer
lineage, and an explicit world query time. It returns deterministic validation
receipts, the current ownership belief, and chronological belief snapshots.
The UUID-byte and signed Unix-nanosecond accessors are intentionally the only
adapter additions; PostgreSQL loading, persistence, probability, and JSON trace
construction remain outside this module in `services/inspector-api`.

This is a functionality-first tracer for the core `owned_by` predicate. It is
not a general claim framework, database adapter, validator runtime, or formal
completion of M2-003 through M2-006 or M2-012; those task-graph entries remain
`TODO`.

## Domain choices

- `WorldTime` and `RecordedTime` are different types. Projection order uses
  world-valid time only; recorded time remains immutable claim lineage.
- `ValidTime` is `[start,end)`, with an optional end, matching the protocol and
  relational contract. The projector receives `world_at` explicitly and never
  reads the wall clock.
- `OwnershipTransfer::new(new, old)` means the newer claim supersedes the older
  claim. The explicit names avoid freezing the database's generic `from/to`
  columns into an unreviewed public direction convention.
- A valid later transfer ends the older claim's effective world interval at the
  transfer start. It does not delete or rewrite the older claim.
- Overlapping different owners without transfer lineage produce a `DISPUTED`
  belief with no selected owner. The affected validator receipts return
  `UNKNOWN`; arrival or record order never selects a winner.
- One or more compatible claims produce `PROVISIONAL`, not invented
  corroboration. Supporting and contradicting claim IDs are sorted and retained
  in every snapshot. Projection and adjudicator versions are explicit.

## Edge cases and upgrade triggers

- Identical duplicate claims are idempotently collapsed. Reusing one claim ID
  for different immutable content is a typed structural error, as are dangling,
  self-referential, or cross-subject transfer edges.
- Invalid world intervals return a typed `CONTRADICT` receipt; subject mismatch
  returns `UNKNOWN`. Full schema, signature, source-registration, expiry,
  evidence-independence, scope, privacy, and model-backed validation belongs to
  M2-005 and M5 and must land before release claims.
- Exact prototype time is signed 64-bit Unix nanoseconds. Add the canonical EMP
  Timestamp adapter before accepting dates outside that range; PostgreSQL
  `timestamptz` remains only a microsecond relational projection.
- The focused test compares stable JSON bytes only as an arrival-order receipt.
  It is not the final projection hash or a public wire encoding. Upgrade to
  content-hashed `ArtifactVersion` records when M2-006/M5-011 lands.
- The localhost Inspector API now has one scoped PostgreSQL materialization
  adapter for this fixed predicate. It is prototype evidence, not the general
  recorded-as-of projector, transactional outbox, exact evidence-dependency
  graph, validator runtime, or formal M2 engine. Do not grow this pure module
  into those adapters.
