# Proposed deterministic starter Belief-projection contract

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the internal and eventual public semantics for M2-006.
Engram materializes a rebuildable Belief from immutable canonical Claims,
typed Claim and Evidence lineage, and explicitly bound validator results. The
first profile is deliberately narrow: it projects the `owned_by` predicate for
one exact subject and Scope at one explicit world-evaluation time.

The projector is deterministic, versioned, fail closed, and independent of
arrival order. It produces one current snapshot, the exact prior world-valid
timeline, complete consumed lineage, a stable current-Belief key, an input
hash, and canonical output bytes with a matching SHA-256. A storage service
persists a changed projection, immutable revision history, normalized lineage,
validator snapshots, and an outbox record in one scoped transaction. Repeating
the exact projection is a no-op.

This candidate does not decide truth generally, run validators, establish
independent evidence, grant Authority, or authorize physical action.

## Projection target and complete input

One request binds all of the following:

- canonical subject Entity and the exact `owned_by` predicate;
- exact tenant, Site, purpose, dimensions, visibility groups, privacy class,
  and optional Scope-valid time;
- the `OWNED_BY_V1` adjudication profile;
- an explicit exact world-evaluation timestamp;
- the complete bounded canonical Claim set for that key;
- direct canonical Claim and Evidence relations whose endpoints participate;
  and
- trusted M2-005 results bound to an exact Claim or canonical Claim pair, exact
  evaluation time, validator kind, result version, verdict, and reason set.

The storage adapter must load the complete key in one frozen scoped
transaction. It must not project a page and call the result complete. The
starter service requires 1 through 256 replay-input Claims and buffers at most
1,024 direct lineage edges and 4,096 bound validator results. An all-future
input may still have zero current-segment lineage. Underflow or overflow is a
typed failure; it is not truncation. Before any write, the adapter also enforces
migration-aligned representation limits: at most 1 KiB of stable-key bytes, 64
exact alternative values, 1 MiB per exact value, 4 MiB across alternatives, and
4 MiB each of canonical projection and replay-input bytes. A domain-valid input
that exceeds this narrower persistence envelope fails with the same redacted
typed limit error rather than reaching a database constraint.

Every Claim must match the target subject, predicate, and complete Scope and
must use an Entity-valued ScalarValue without a unit. Every relation endpoint
must be present. An exact-contradiction validator binding additionally names
the exact `CONTRADICTS` Edge. Identical duplicates collapse; reuse of a Claim,
Edge, or validation identity with different immutable content fails closed.
The adapter loads the bounded rows before checking their protected parents.
If any Entity-valued object, Claim endpoint, source Event/admission, proposer
Actor, or exact Evidence Event/admission/reference is missing, merged where a
current Entity is required, or hidden by RLS, the complete request fails. A
visibility failure must never silently remove a Claim or Edge and select a
different remaining owner.

## Eligibility and adjudication

Schema, signature, and source-registration `SUPPORT` are required before a
Claim can participate in any world-valid snapshot. The current snapshot also
requires expiry `SUPPORT` at the requested evaluation time. Historical
snapshots use the Claim's exact retained interval rather than current expiry,
so a Claim that is expired now can remain visible in historical projection.

`CONTRADICT` makes the Claim ineligible for the relevant decision. Missing or
`UNKNOWN` required validation leaves it unresolved and never promotes it.
Validator support proves only the validator's narrow predicate; it does not
establish truth, current policy activation, independent evidence, or action
permission.

The immutable Claim lifecycle also fails closed. `RAW`, `PROPOSED`,
`PROVISIONAL`, `CORROBORATED`, and `DISPUTED` may proceed to validator-based
eligibility. `REJECTED` and `SUPERSEDED` remain in contradictory lineage but
cannot support a value. `STALE` and `REDACTED` remain unresolved and cannot
support a value. A validator result never silently reactivates a terminal
Claim.

For every exact half-open world segment:

- no eligible value yields `UNKNOWN`, no selection, probability zero;
- one exact eligible value yields `PROVISIONAL`, that selected value, and the
  greatest retained initial confidence among its supporters; and
- multiple distinct exact values yield `DISPUTED`, no selected value, ordered
  alternatives, and probability zero.

The starter never emits `CORROBORATED`: M5 must first define evidence-root
independence and calibrated adjudication. Scalar values compare by canonical
Draft `ScalarValue` Protobuf bytes, preserving typed arms, nanoseconds, and
signed zero rather than relying on JSON or language equality.

`CORRECTS` and `SUPERSEDES` mask their target only where the source and target
world intervals overlap and both Claims are otherwise eligible. The source may
start earlier than the target. The starter does not infer permanent deletion,
last-write-wins order, or truth outside the overlap. Replacement cycles fail
closed.

## Timeline and lineage

All exact Claim interval boundaries define a deterministic half-open timeline.
The segment containing `evaluated_at` is current. Completed earlier segments
are returned chronologically as history, including unresolved or disputed
segments; future segments are not called current history.

The durable current materialization has a nondecreasing evaluation time for
one stable key. A request evaluated before the stored current revision fails
with a typed conflict and writes no history or outbox row. A changed input at
the same evaluation time may advance the revision; a later evaluation may
advance it normally. Historical as-of evaluation is a query or isolated
rebuild concern and must not overwrite `beliefs_current`.

Each snapshot retains sorted, deduplicated supporting, contradicting, and
unresolved Claim IDs plus the exact consumed Claim edges, Evidence edges, and
validator bindings. Edge lineage includes immutable Edge identity, append
fingerprint, and exact recorder stamp. Validator lineage includes its canonical
target/time/result binding and stable M2-005 result snapshot. Lineage is audit
evidence, not permission to dereference protected content.

## Hashes and artifact versions

Three identities are intentionally distinct:

1. The stable current-Belief key covers subject, predicate, complete Scope,
   and starter profile. It excludes `evaluated_at`, so later projections update
   the same logical current Belief.
2. The evaluation-target identity adds the exact evaluation timestamp.
3. The projection input hash covers the evaluation target and every canonical
   unique supplied Claim, relation, Evidence relation, and validator binding,
   including inputs that do not contribute to the current segment.

The pure projector exposes the exact versioned canonical input bytes whose
SHA-256 is that input hash. They retain the canonical unique ID/fingerprint/
recorder-time manifest for every supplied Claim and Claim/Evidence relation and
the complete canonical binding for every supplied validator result, including
future or otherwise unconsumed inputs. A changed immutable history revision
stores those exact bytes once and authoritative typed immutable relational
membership for every supplied Claim, Edge, and validator binding. Claim and
Edge membership is native-FK-bound to the exact canonical v1 source version and
purpose Scope; validator membership retains exact target, evaluation time,
contract/version/verdict/reasons, canonical result, and binding hash. Deferred
checks reconcile exact Claim/Edge/validator counts and close the relational
graph: replay Claims match the revision's structured subject/predicate/full
Scope/privacy, exact `OWNED_BY_V1` profile, and starter Entity-value/no-unit
shape; Edge endpoints are replay
Claims; validator target Claim/Edge FKs obey closed kind shapes, canonical pair
order, revision evaluation time, and relation endpoint/kind semantics. A
deterministic parseable
JSON manifest exposes the same locators, fingerprints, timestamps, validation
fields, and unique counts for queries, but it is not the replay source of truth.
Rebuild must reload immutable sources from the typed membership, regenerate the
exact bytes, and compare the stored hash; it must not infer the full input from
current-segment lineage or trust JSON identities.

Canonical projection bytes cover the evaluation target, input hash, current
snapshot, historical timeline, values, statuses, probabilities, versions, and
lineage. `projection_output_sha256` is exactly the SHA-256 of those exposed
bytes; services must persist them directly and must not reconstruct a private
encoding.

Projection and adjudicator versions use the accepted EMP `ArtifactVersion`
shape: stable name, version, and exact content hash. There is no artifact UUID.
The candidate hash basis must be explicit and must change with the bounded
source or semantic artifact it identifies. A version spelling alone is not a
content hash, and changing semantics requires a new version rather than
mutating prior history.

## Atomic persistence and no-op behavior

The concrete service executes one authenticated tenant/Site/purpose
transaction. It installs transaction-local scope, serializes projection for
the subject/key, loads and canonically rehydrates all bounded inputs, verifies
every supplied validator target against that frozen input, and calls the pure
projector.

If the exact projection output hash matches the durable current revision, the
operation returns the existing Belief ID, latest history ID, and revision and
writes nothing. An older evaluation time is rejected before this no-op check,
so an as-of request cannot be mislabeled as the current materialization.
Otherwise the transaction:

1. creates or updates the stable current Belief identity;
2. advances a positive monotonic projection revision;
3. inserts one immutable replay revision containing the full canonical
   projection output, exact hash-bound canonical input bytes, complete
   typed replay-input membership, a parseable query manifest, and query-oriented
   snapshot;
4. writes matching normalized current-segment Claim, unresolved-Claim,
   Claim-edge, and validator lineage for the revision and replaces the
   rebuildable current-lineage view; the exact artifact retains per-segment
   lineage for the complete world timeline;
5. verifies exact declared replay-membership and current-segment lineage counts
   plus current/history equality at deferred constraint time; and
6. emits exactly one outbox row from the immutable history insertion.

All six effects commit or roll back together. Applications cannot manufacture
outbox rows directly. Historical revisions, historical lineage, validator
snapshots, typed replay membership, and outbox rows are append-only. Version-zero bootstrap rows remain
version zero and are not relabeled as canonical. Exact evaluation
seconds/nanoseconds are stored in both current and history rows, participate in
current/history equality, and cannot move backward on an application update.

Serializable conflicts and deadlocks are retried within one
bounded operation. The first-insert same-key race is also retried only when
PostgreSQL identifies the exact stable-key or revision unique constraint;
unrelated unique violations remain database failures. Constraint names and
SQL never cross the redacted public error boundary.

The immutable history revision archives the complete pure output, including
the prior world-valid timeline and each segment's lineage, plus the complete
canonical input preimage, typed replay membership, and query replay manifest.
Its normalized
`belief_history_*` lineage rows index the current segment recorded by that
revision; they are not falsely described as either a normalized copy of every
world segment or the complete input set. Revision history answers which
projection was recorded, while world history answers which value applied over
a world interval. A later Inspector index may normalize every world segment
without changing the authoritative artifact.

## Scope, privacy, and safety

RLS and typed transaction context constrain every read and write to the exact
tenant, Site, and purpose. Parent Entity, Claim, Edge, Event, admission,
Evidence-reference, and Actor visibility must be rechecked through canonical
reader semantics. A hidden parent fails the complete projection rather than
shrinking its input. Stable errors and Debug output must not contain
identifiers, values, hashes, SQL, Scope tokens, or constraint names.

Stored privacy, visibility groups, historical Authority receipts, validator
support, probability, and a `PROVISIONAL` status never grant current Authority
or physical actionability. Current policy, Authority, embodiment, risk,
hardware safety, and commit-time authorization remain mandatory later stages.

## Compatibility and public protocol relationship

The Draft EMP already defines Belief, BeliefStatus, ScalarValue, Scope, and
`ArtifactVersion`, but it does not freeze the deterministic input envelope,
validation binding, projection hash, revision, outbox, or compatibility
semantics proposed here. This internal Rust/database candidate therefore does
not change Protobuf fields or claim released EMP interoperability.

The older `project_ownership` and Inspector materializer remain explicit
prototypes with different IDs, time, validator, and transfer semantics. They
must migrate deliberately and must not be presented as aliases of this exact
candidate. Migration `0015` therefore preserves version-zero defaults on the
four pre-existing current/history/Claim-lineage tables so the retained legacy
writer keeps working, while the exact projector explicitly writes version one
and every newly introduced projection-lineage or replay-membership table is
version-one-only. Raw
`engram_app` access remains a trusted temporary compatibility boundary until
the Inspector migrates to the accepted exact service; no v0 row is relabeled
or granted v1 semantics.

## Validation

Acceptance requires:

- Alice-to-Bob ownership transfer with current Bob and historical Alice;
- identical output under randomized arrival order and exact duplicates;
- exact nanosecond, touching-boundary, unbounded, and signed-zero fixtures;
- missing, `UNKNOWN`, and `CONTRADICT` validator behavior;
- disputed output with no selected value and ordered alternatives;
- overlap-only correction/supersession, including an earlier-starting source;
- Claim, Edge, validation, target, Scope, and identity-conflict failures;
- complete Claim, Evidence, Edge, and validator lineage;
- stable-key separation from evaluation time and reproducible input/output
  hashes;
- exact input-preimage/hash equality, typed relational membership, and
  deterministic replay-manifest query retention of future or otherwise
  unconsumed Claims, Edges, and validator bindings;
- older-evaluation rejection with zero writes, equal-time reprojection, and
  later-evaluation advancement at nanosecond boundaries;
- legacy v0 insert/update compatibility after migration alongside explicit v1
  exact-projector writes;
- atomic changed and exact no-op projection behavior;
- current/history/lineage/outbox consistency, immutability, and RLS;
- rollback, retry, and concurrent same-key projection behavior; and
- full rebuild equality against the recorded projection hash.

Focused pure/static evidence is sufficient only for a feature candidate. Formal
completion additionally requires fresh PostgreSQL runtime, RLS, retry,
concurrency, rollback, and rebuild evidence plus accepted protocol semantics.

## Alternatives

- **Choose the latest arrival:** rejected because record order is not world
  truth and makes replay order-dependent.
- **Promote `UNKNOWN`:** rejected because missing evidence is not support.
- **Select one disputed value:** rejected because conflict must stay visible.
- **Count all agreement as independent:** rejected because correlated Evidence
  roots are not yet modeled.
- **Put evaluation time in the stable key:** rejected because every run would
  create a different logical current Belief.
- **Hash a private reconstruction:** rejected because persistence and replay
  could silently diverge from the pure output.
- **Invent artifact UUIDs:** rejected because EMP `ArtifactVersion` is
  name/version/content-hash and a random identity adds no replay evidence.
- **Persist only the current value:** rejected because it loses world history,
  immutable revision evidence, and consumed lineage.

## Unresolved questions

- Which accepted public message binds projection inputs, output hash, revision,
  and outbox identity without renumbering existing Belief fields?
- Which signed build/release receipt replaces the candidate source-artifact
  hash at release time?
- How will M5 represent validator-run authenticity, dependency DAGs,
  independent roots, and calibrated probability?
- Which compatibility response exposes legacy Belief revisions and gaps
  without inventing exact canonical content?
- Which commit-ordered receipt defines durable projection knowledge time?

## Decision

Pending review and approval by a non-conflicted maintainer. This draft permits
an internal feature candidate but does not complete M2-006, change EMP, or
authorize public, production, or physical-action use.
