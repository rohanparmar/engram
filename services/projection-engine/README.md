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
