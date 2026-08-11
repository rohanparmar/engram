# Projection engine

`engram-projection-engine` owns one bounded operation: project an exact scoped
`owned_by` key from canonical Claims and explicitly bound validator results, then
persist the changed result in one serializable transaction.

The bounded loaders retain the complete exact-key Claim/lineage candidate set,
then fail with redacted `NotFound` if the set contains no Claim or if a Claim's
source Event, matching Event admission, proposer Actor, Entity-valued object, or
any canonical lineage parent is hidden. A nonempty future-only or all-expired
Claim set remains valid projection input. Persistence representation sizes,
including the exact 1-byte through 4-MiB projection-input archive, are checked
against migration `0015` before any persistence read or write.

Every changed v1 history row stores `projection_input_v1_bytes`, whose digest is
the existing `projection_input_sha256`. The immutable `belief_history.snapshot`
JSON includes a parseable replay-input manifest of the canonical unique request:
the exact target plus all Claims, Claim/Evidence relations, and bound validator
results, including future or otherwise unconsumed inputs. The manifest records
exact identities, append fingerprints, record times, structured validator
evidence, and counts, but is a query projection rather than replay authority.
Three immutable `belief_history_replay_*` tables retain the complete typed
Claim/Edge/validator membership. Native source and same-revision target FKs,
closed target shapes, full projection-profile/Scope/domain matching, and exact
deferred Claim/Edge/validator counts close that graph independently of
zero-capable current-segment lineage. The manifest binds to the input digest
without copying the raw input bytes as JSON hex.

The snapshot JSON and `canonical_v1_bytes` also retain current plus prior
world-valid output segments, including each segment's supporting,
contradicting, and unresolved Claim IDs, Claim/Evidence edges, and validator
bindings. The normalized
`belief_history_*` lineage tables intentionally index only the revision's current
world segment; they must not be presented as the lineage for every historical
segment embedded in that revision.

An unchanged canonical output writes nothing. Current projection time may stay
equal or advance but cannot regress. Snapshot-free transaction-local scope is
installed before the first MVCC statement; that statement takes the subject
lock with `NOWAIT`, before loading Claims. Subject-lock contention, serialization
failures, deadlocks, and only the exact current-key/history-revision unique races
are retried without sleeps for at most four total attempts; exhaustion returns
the redacted `ProjectionError::Conflict`. This defines a serializable boundary,
not a claim that current includes inputs committed after its transaction order.
Semantic conflicts, including projection-time regression and Claim-store
conflicts, return immediately; other database failures are not retried.
PostgreSQL runtime, RLS, rollback, and concurrency evidence remains required
before this candidate can be called formally complete.

## Correction projection

`PostgresCorrectionProjector` is a receive-only post-commit adapter for the
bounded M2-008 `owned_by` correction. Its caller supplies one explicit
evaluation time and the trusted validator-result batch for that time. The
adapter loads the exact committed correcting Claim and `CORRECTS` edge, runs
the existing projection transaction, then opens a fresh scoped read. It reports
`PROJECTED` only when the durable current Belief points at that exact revision,
selects the correcting Entity value, and retains the correcting Claim and edge
in current-segment lineage. Every unproven outcome remains pending.

There is no production correction-specific validator loader or durable retry
handoff yet. Callers must preserve accepted canonical correction history,
surface `ACCEPTED_PENDING_PROJECTION`, and retry through an authorized exact
correction invocation rather than treating an accepted append as truth.

## Isolated rebuild verification

M2-007 adds a second deep operation, `rebuild_beliefs`, without widening the
projection writer. It opens one scoped `SERIALIZABLE READ ONLY DEFERRABLE`
snapshot, selects exact-v1 immutable history heads for current or record-time
verification, reloads all replay Claims, Claim/Evidence Edges, and validator
bindings through typed `belief_history_replay_*` membership and native source
rows, validates the stored projection/adjudicator receipts and structured
target, and invokes the same pure projector.

The module compares regenerated canonical input/output bytes and hashes and,
for a current rebuild, the complete current key/pointer/revision/output set. It
stops at the first collision-safe ordered divergence and signs either a
verified-current, verified-historical, or divergent report under the Draft
report-specific Ed25519 domain. Persisted report wires have an independent
bounded parser/verifier; JSON is not part of the hash or signature basis.

The operation is read-only. It does not delete current rows, append history,
emit outbox events, or implement privileged promotion. A verified-current
report may gate a future separately authorized repair contract; a historical
or divergent report may not. The complete Draft semantics and limitations are
in `docs/rfcs/proposed-belief-rebuild-report.md` and the M2-007 task report.
The current CLI transport uses `NoTls` and therefore accepts only explicit
numeric loopback or Unix-socket PostgreSQL endpoints.
