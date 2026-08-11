# Engram state projection seams

`engram-state` now exposes two deliberately separate pure APIs:

- `starter::project_owned_by` is the exact-v1 M2-006 candidate. It consumes
  canonical `engram-core` Claims, Claim relations, Evidence relations, and
  explicitly bound M2-005 validator results. It produces a current Belief,
  chronological history, complete consumed lineage, exact canonical input
  bytes whose SHA-256 is the input hash, and exact canonical output bytes whose
  SHA-256 is the projection hash.
- `project_ownership` remains the legacy Inspector prototype. Its local IDs,
  signed Unix-nanosecond time, validation receipts, and transfer rules are
  preserved for compatibility while its adapters migrate.

The legacy `project_ownership` seam accepts
the complete immutable claim set for one subject, explicit ownership-transfer
lineage, and an explicit world query time. It returns deterministic validation
receipts, the current ownership belief, and chronological belief snapshots.
The UUID-byte and signed Unix-nanosecond accessors are intentionally the only
adapter additions; PostgreSQL loading, persistence, probability, and JSON trace
construction remain outside this module in `services/inspector-api`.

Neither seam owns database transactions, outbox delivery, clocks, or validator
execution. Those belong to their services. Formal task completion still
depends on the task report, persistence/outbox acceptance evidence, and human
review required by the task graph.

## Exact-v1 decisions

- The target explicitly binds subject, predicate, exact Claim scope,
  `OwnedByV1` profile, and evaluation timestamp. Every input Claim and edge is
  checked against it; validation results bind an exact Claim or canonical Claim
  pair, and exact-contradiction results additionally bind the relation Edge ID.
- Projection requires at least one canonical input Claim. A nonempty all-future
  or all-expired Claim set remains valid and may yield `UNKNOWN` with no
  current-segment lineage.
- Schema, signature, and source-registration `SUPPORT` are required for any
  eligible Claim. Current selection additionally requires expiry `SUPPORT` at
  `evaluated_at`; historical snapshots use the Claim's exact world-valid
  interval, so a now-expired Claim remains auditable history.
- Claim lifecycle is fail-closed before validators: `RAW`, `PROPOSED`,
  `PROVISIONAL`, `CORROBORATED`, and `DISPUTED` may be evaluated; `REJECTED`
  and `SUPERSEDED` are contradicted; `STALE` and `REDACTED` are unresolved and
  cannot contribute a selected value.
- `UNKNOWN` never promotes a Claim. One eligible exact value is
  `PROVISIONAL`; multiple different values are `DISPUTED`; absence of an
  eligible value is `UNKNOWN`. Corroboration is not inferred without an
  independence policy.
- `CORRECTS` and `SUPERSEDES` mask the target only where source and target
  intervals overlap. An earlier-starting source is valid, and no permanent
  replacement or non-overlap revival rule is guessed.
- Scalar values compare by their pinned Draft Protobuf bytes, retaining typed
  arms and signed zero. Claim, edge, Evidence, and validator inputs are sorted
  and exactly deduplicated; conflicting identity reuse fails closed. Edge IDs
  are global across Claim and Evidence relation kinds, while same-kind exact
  duplicates remain idempotent.
- The target key, complete canonicalized input, and canonical output each have
  SHA-256 identities. `input_hash` and `projection_hash` are always the digests
  of the exact bytes returned by `canonical_input_v1_bytes` and
  `canonical_v1_bytes`; services can archive, persist, and outbox those
  artifacts without reconstructing a private encoding. The canonical input
  retains every supplied Claim, edge, and validator binding, including future
  inputs that are not consumed by current or historical output lineage.
- Projection and adjudicator receipts use the accepted EMP `ArtifactVersion`
  identity shape: stable name, version, and content hash, with no invented
  UUID. Their SHA-256 constants digest exact newline-terminated semantic
  descriptor bytes covering input, output, timeline, canonicalization, and
  adjudication policy. A semantic change requires a new version and digest.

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
