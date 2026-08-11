# Proposed non-destructive memory-correction contract

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes a bounded internal implementation candidate for M2-008. One
currently authorized Actor may correct exactly one canonical version-one
`owned_by` Claim whose value is an Entity. The operation appends one admitted,
signed correction Event, one immutable Claim, one `CORRECTS` edge directed from
the correcting Claim to the corrected Claim, and one row in the
correction-specific immutable `engram.memory_correction_audit` table. It never
rewrites the original Claim. The original remains retrievable, including after
the corrected value becomes the current projected Belief.

The candidate deliberately does not support general predicates, multiple
targets, Belief targets, deletion or redaction, or replacement through
`SUPERSEDES`. It has no production current-Authority adapter. Its authorization
interface denies by default, and a historical Authority receipt is context
only, never a grant.

The canonical history commits before projection. A successful post-commit
projection returns `PROJECTED`; a canonical append whose projection cannot yet
be proven returns `ACCEPTED_PENDING_PROJECTION`. An exact retry neither
duplicates history nor changes identifiers and may retry projection.

This proposal does not change the Draft EMP, approve a correction Event source
policy, or claim public interoperability. The existing Draft messages cannot
express every candidate input, and the public `ClaimEdgeType` lacks
`CORRECTS`. Those remain RFC questions.

## Motivation

FR-CLM-003 requires correction to create lineage rather than delete history,
and requires both the original Claim to remain queryable and the current
Belief to change through new history. FR-UI-002 requires correction to be
authorized. M2-008 additionally requires purpose, Actor, rationale, optional
Evidence, reprojection, and an audit entry recording who corrected what and
why.

Several current contracts leave material choices unresolved:

- Draft `CorrectMemoryRequest` allows repeated Claim and Belief targets but
  does not carry caller-selected new Claim or Edge IDs.
- Draft `ClaimEdgeType` has `SUPERSEDES` but not `CORRECTS`, while the internal
  canonical lineage contract and database distinguish them.
- Draft `EvidenceReference` does not identify the lossless admitted evidence
  key `(EventId, reference_ordinal)`.
- the checked-in local source policy currently admits only
  `engram.evidence.image.observed`, not a correction Event;
- a historical Claim or edge Authority receipt does not evaluate current
  correction Authority; and
- the exact ownership projector requires trusted validator results, but no
  production correction-specific validator-result loader is established.

An RFC is therefore necessary even for a narrow candidate. Silently treating
stored receipts as grants, interpreting `SUPERSEDES` as `CORRECTS`, or claiming
that the current Draft gRPC request is lossless would weaken Engram's immutable
history, Authority, and interoperability invariants.

## Detailed design

### Candidate boundary

One correction invocation targets exactly one Claim and no Belief. The target
must be a canonical storage-contract version-one Claim that:

- has predicate exactly `owned_by`;
- has an Entity-valued object and no unit;
- is visible to the authenticated Actor in the transaction's exact tenant,
  Site, and purpose; and
- is eligible to be loaded as part of the `OWNED_BY_V1` projection profile.

The correcting Claim has the same subject, predicate, and complete Scope as
the target, including tenant, Site, purpose, visibility groups, privacy class,
and any Scope-valid time. Its Claim world-valid interval is the caller's exact
correction interval, must overlap the target Claim's interval, and may describe
earlier world history. Its object is
exactly one Entity value. The operation does not infer a subject, predicate,
Scope, purpose, or interval from partial input.

Acceptance of canonical correction history proves that a currently authorized
Actor appended an assertion. It does not prove the assertion true, grant
physical-action Authority, make it actionable, or bypass the validator rules
of the ownership projector.

### Command, signed Event, and retry identity

The internal correction interface accepts:

1. one fully formed, signed `EventEnvelope` whose caller-selected Event ID is
   an RFC 9562 UUIDv7;
2. one caller-selected canonical Claim UUIDv7;
3. one caller-selected canonical Claim-edge UUIDv7;
4. one exact target Claim UUIDv7;
5. the corrected owner Entity, exact Claim-valid interval, exact Scope,
   authenticated purpose, and non-empty bounded rationale; and
6. optionally, one already-admitted evidence key `(EventId,
   reference_ordinal)` and its caller-selected evidence-edge UUIDv7.

The signed Event payload is the exact serialized Draft `CorrectMemoryRequest`
for this correction. It contains exactly one `target_claim_ids` element, no
`target_belief_ids`, the matching subject, `owned_by` predicate, Entity-valued
corrected value, exact Scope, Claim-valid interval, and rationale. The
candidate requires `evidence_refs` to be empty because that public field cannot
identify the lossless admitted Event/ordinal key. Optional Evidence is carried
by the internal typed input and is immutably bound by its canonical evidence
edge.

The authenticated tenant, Site, Actor, purpose, and trace must agree across the
transport identity, request context, Event envelope, exact Scope, and target
Claim wherever the corresponding field is present. In particular, the Event's
source Actor and the new Claim's proposing Actor are the authenticated Actor;
caller-provided identity fields cannot substitute a different Actor.
The request-context trace is exactly the Event trace. Delegated correction is
not admitted: `on_behalf_of_id` must remain empty until an accepted Authority
and audit contract can validate and retain that claim.

The Event must pass the complete registered schema, integrity, source-policy,
and durable-admission path. A proposed registration would use a distinct
correction Event type and the exact `CorrectMemoryRequest` payload type; this
RFC does not select or activate the public event-type spelling, schema version,
source capability, key, or policy epoch.

All caller-owned fields, including every supplied ID and optional evidence
key, participate in one versioned operation fingerprint. Database-owned record
times do not. After current authorization, an exact retry returns the original
canonical Event, Claim, edge, audit, and record-time identities without new
writes. Event identity serialization precedes retry lookup. When an accepted
audit already exists, its original Authority ID/epoch is reloaded for immutable
fingerprint comparison; a later current grant never rewrites that historical
receipt. Reusing any operation ID with different content is a nondisclosing
conflict. If canonical history already exists but projection is absent or does
not yet reflect it, the exact retry proceeds directly to another projection
attempt.

The existing Draft gRPC request cannot carry the new Claim ID, correction-edge
ID, optional evidence-edge ID, or exact evidence Event/ordinal. The internal
candidate therefore is not the released `CorrectMemory` wire contract.

### Current authorization

Authorization is evaluated before any write and before returning protected
retry information. The correction module depends on one
`CorrectionAuthorizationPolicy` interface with two explicit stages. A
target-blind `TargetDiscovery` decision runs before protected target lookup;
only a grant may reveal `NotFound`. A second `CorrectTarget` decision evaluates
the loaded Claim, authenticated Actor, exact tenant/Site/purpose Scope,
requested corrected value and interval, and current policy/Authority state
immediately before canonical work. The first receipt is discarded and cannot
authorize the write. The production default denies both stages.

The request's `principal_id`, Actor fields, purpose, Scope, and any Claim or
edge Authority receipt are claims to validate, not permission. Delegation is
rejected while its production grant and accepted-audit semantics are unresolved.
A historical Authority receipt records which Authority context accompanied an
immutable record. It never supplies current correction Authority. Missing,
expired, revoked, wrong-epoch, wrong-purpose, wrong-Site, or unavailable
current Authority fails closed with zero canonical writes.

Tests may supply an explicit allow adapter to exercise the authorized flow.
That adapter is test evidence for orchestration only; it is not a production
Authority implementation and must not be reachable through production
configuration.

### Claim and lineage semantics

The correcting Claim is a new canonical version-one Claim whose source Event
is the admitted correction Event and whose proposing Actor is the authenticated
Actor. Its immutable provenance, Scope, value, interval, status, record time,
and append fingerprint follow the Draft Claim contract and canonical storage
profile.

The operation appends exactly one Claim-to-Claim relation:

```text
correcting Claim --CORRECTS--> corrected Claim
```

`CORRECTS` means the source Claim asserts that the target Claim was factually
wrong over their overlapping world-valid interval. `SUPERSEDES` means ordinary
replacement by newer history. They remain distinct. A factual correction does
not append both relations, does not mutate either Claim's lifecycle status,
and does not infer permanent replacement outside the overlap. Existing
replacement-family self-loop and cycle guards apply.

The original Claim and its Event, Evidence, provenance, record time, and
lineage remain queryable subject to the caller's current visibility and
privacy authorization. Correction does not grant access to previously hidden
history.

### Optional Evidence

The bounded candidate accepts at most one optional exact evidence key. It must
already exist as a visible row in `event_mcap_evidence_references`, addressed
by `(EventId, reference_ordinal)`, with a visible admitted parent Event in the
same tenant, Site, exact purpose, and compatible Scope. A raw Evidence ID, URI,
selector copied from the Draft request, or newly invented reference is not an
equivalent substitute.

When present, one immutable Claim-to-Evidence relation binds the correcting
Claim to that exact reference. Its caller-selected Edge ID and all provenance
participate in the correction fingerprint. Evidence supports audit and later
validation; its presence alone does not establish truth or Authority.

### Atomic canonical persistence and audit

After authorization, canonical persistence runs in one authenticated,
RLS-scoped PostgreSQL `READ COMMITTED` transaction. The isolation level matches
the canonical Claim-lineage replacement-family cycle guard. The transaction
either commits all of the following or none:

1. exact Event ledger append and its schema, integrity, source-policy, and
   admission receipts;
2. the new canonical Claim;
3. the `CORRECTS` Claim edge;
4. the optional exact Claim-to-Evidence edge; and
5. one row in `engram.memory_correction_audit`.

The correction-specific table records the authenticated Actor, target and new
Claim IDs, lineage-edge IDs, tenant/Site/purpose, Authority ID and epoch, trace,
database-stamped acceptance time, and exact correction Event content hash. The
table name supplies the operation kind; it does not
mislabel current Authority as a generic memory-use `decision_kind`. The signed
correction Event retains the complete rationale. Its admitted exact protobuf,
ID and content hash plus the new Claim/edge source-Event bindings make who
corrected what and why reconstructible without copying potentially sensitive
free-form rationale into operational logs. The audit row is an accepted-correction
receipt, not a standalone signed current-Authority decision artifact. Audit,
Event, Claim, and edges remain append-only.

An insert trigger additionally binds the audit receipt to the exact new
canonical Claim's source Event, proposing Actor, purpose, and original
Authority receipt, and to the Event's source Actor, content hash, trace, and
purpose. Edge existence alone cannot manufacture a misleading immutable audit
row.

The application role has no table-wide `INSERT` grant or privilege over
database-derived fields. A fixed-search-path constrained function accepts only
typed identities and context; the trigger derives the Event digest from
admitted immutable history and stamps acceptance time. Exact-retry comparison
re-derives its operation fingerprint from the admitted Event protobuf plus
immutable Claim/Edge fingerprints and the original Authority receipt; it does
not trust an application-supplied audit digest. Both digest derivation and the
parent trigger require the exact internal correction event type, Draft schema
version, and `CorrectMemoryRequest` payload URL; these candidate identifiers
remain non-public and inactive in production source policy.
The admission sidecar must additionally carry the exact Draft descriptor and
correction-validator manifest digests produced by the existing trusted schema
parser. The trigger independently rechecks that both Claim parents share the
bounded `owned_by` subject and exact Scope/privacy, have differing Entity
owners, and overlap in world-valid time.

Authorization denial writes none of these canonical records. Whether a
separate immutable denied-attempt security audit is required belongs to the
complete audit-log work and is not silently added to this candidate.

### Projection outcome

Projection starts only after the canonical transaction commits. A projector
failure never rolls back, deletes, or marks invalid the accepted correction
history. The operation returns exactly one propagation state:

- `PROJECTED` only when the exact `OWNED_BY_V1` projection has durably advanced
  and its current segment selects the corrected Entity with the correction
  Claim and `CORRECTS` edge in its lineage; or
- `ACCEPTED_PENDING_PROJECTION` when canonical history committed but that
  durable projection equality is not proven.

`ACCEPTED_PENDING_PROJECTION` is an accepted append, not accepted truth. It may
mean required validator results are not yet available, a complete projection
input cannot yet be loaded, the projection conflicted, or persistence failed.
Because those causes are distinct, CLI output reports revalidation as not
proven rather than inferring a pending-validation workflow from propagation
state.
An exact retry reauthorizes, recognizes the existing canonical history, and
retries the projection without appending duplicate history. Deterministic
projector no-op behavior makes repeating an already projected correction safe.

Production autonomous retry, ordering, and crash recovery require a durable
projection handoff or outbox contract. The candidate response and caller retry
semantics do not by themselves satisfy that unresolved operational contract.

## Compatibility

This RFC proposes an internal Rust/PostgreSQL candidate only. It does not edit
Protobuf or generated bindings and does not claim released EMP compatibility.
Unknown-field tolerance cannot repair missing semantic fields.

The Draft `CorrectMemoryRequest` remains useful as the exact signed correction
assertion, but it cannot express all idempotency and lossless Evidence inputs.
The Draft `CorrectMemoryResponse.superseded_claim_ids` name also does not
distinguish a corrected Claim from an ordinarily superseded Claim. The Draft
public `ClaimEdgeType` cannot encode `CORRECTS` at all. No implementation may
map `CORRECTS` to public `SUPERSEDES` or put the missing semantics in generic
metadata and call that interoperable.

Old readers retain immutable Event and Claim history. They may not understand
the internal correction receipt or `CORRECTS` edge and therefore must not claim
a complete current view. Version-zero Claims and tuple-keyed edges remain
legacy records and are never relabeled canonical version one by inference.

## Security, privacy, and safety

- Authentication and current correction authorization precede all writes and
  protected retry disclosures. The default adapter denies.
- RLS plus typed checks enforce the exact tenant, Site, purpose, Scope, Actor,
  Claim, Entity, Event, admission receipt, and optional Evidence reference.
- Hidden or cross-scope parents fail closed without disclosing which parent
  exists. Stable errors and default debug output omit identifiers, values,
  rationale, hashes, Scope tokens, SQL, and constraint names.
- The corrected Claim inherits the target's exact Scope. Correction cannot
  widen visibility, lower privacy, change retention, or bypass consent or
  redaction policy.
- A signed Event, authorized append, historical Authority receipt, validator
  result, projected `PROVISIONAL` Belief, or `PROJECTED` response does not grant
  permission for a physical action. Current action policy and commit-time
  reauthorization remain mandatory.
- Correction is not deletion. Privacy-preserving deletion, redaction, legal
  hold, replica completion, and derivative cleanup remain M13 work.

## Validation and observability

Implementation-candidate evidence requires at least:

- an authorized Alice-to-Bob ownership correction proving the old Claim is
  unchanged and retrievable, the new Claim is immutable, and the only
  replacement edge is `new --CORRECTS--> old`;
- exact Scope, purpose, subject, predicate, Entity-value, interval, canonical
  version, and target-count rejection tests;
- default-deny and explicit unauthorized tests proving zero Event, admission,
  Claim, edge, Evidence-edge, and audit writes;
- exact retry, conflicting ID reuse, concurrent correction, transaction
  rollback, and restart tests;
- audit reconstruction from `engram.memory_correction_audit` of the
  authenticated Actor, target, purpose, Authority receipt, rationale via the
  correction Event, and source Event bindings;
- optional exact admitted Event/ordinal Evidence success plus raw-ID,
  sidecarless, hidden, and wrong-purpose rejection;
- `PROJECTED` proof against the durable current Belief and lineage;
- `ACCEPTED_PENDING_PROJECTION` proof with preserved canonical history, plus a
  later exact retry that projects without duplicate history; and
- immutable UPDATE, DELETE, and TRUNCATE rejection for every appended record.

Telemetry distinguishes authorization denial, canonical conflict, canonical
commit, projection success, and accepted-pending projection with bounded stable
reason codes. It never labels an accepted append as accepted truth and never
includes correction content or rationale.

Focused pure and static tests are feature-candidate evidence only. Formal
completion requires fresh PostgreSQL RLS, transaction, concurrency, rollback,
restart, admission, audit, projection, and rebuild evidence, plus the required
human approvals for the public and policy decisions below.

## Migration

1. Implement the internal default-deny correction interface and pure validation
   without activating a production route.
2. Add only the forward-compatible `engram.memory_correction_audit` table and
   guards needed for an atomic canonical correction audit binding; preserve
   every old row and do not overload `audit_events.decision`.
3. Validate the bounded flow with a test-only explicit authorization adapter
   and registered test correction source.
4. Approve and issue the production Authority, schema registry, source-policy,
   and signing-key contracts before enabling any production adapter.
5. Amend canonical Protobuf and regenerate bindings only after an accepted RFC
   resolves the public questions.

Rollback disables new correction entry points and projection workers. Already
committed Events, Claims, edges, Evidence lineage, audits, and Belief revisions
remain immutable and readable; rollback never deletes or rewrites history.

## Alternatives

- **Mutate or delete the target Claim:** rejected because it destroys record
  history and violates FR-CLM-003.
- **Use `SUPERSEDES` for factual correction:** rejected because replacement
  and correction have different epistemic meaning. `SUPERSEDES` remains for
  ordinary replacement.
- **Append both `CORRECTS` and `SUPERSEDES`:** rejected because it records two
  meanings for one assertion and makes replay ambiguous.
- **Support arbitrary predicates and multiple targets now:** rejected because
  their equivalence, partial-failure, authorization, and projection semantics
  are not specified. One ownership Claim is the smallest complete M2 vertical
  slice.
- **Treat RequestContext or a historical Authority receipt as permission:**
  rejected because caller assertions and historical context are not current
  Authority.
- **Invent a production correction-grant table in this task:** rejected because
  the Authority action/resource vocabulary, issuance, expiry, epoch, and
  revocation contract require an authorized decision.
- **Roll back correction history when projection fails:** rejected because a
  rebuildable projection is not canonical history and validator or projector
  availability must not erase an authorized assertion.
- **Copy free-form rationale into audit reason codes or logs:** rejected because
  the signed Event is the immutable source and operational copies create an
  unnecessary privacy surface.
- **Record current correction Authority as `USE` or `INSPECT` in
  `audit_events.decision`:** rejected because those values govern memory use,
  not current correction authorization. The typed accepted-correction receipt
  preserves the distinction without claiming a complete audit-chain design.

## Unresolved questions

- Which production Authority action and resource authorize correction, where
  are current grants loaded, and how are delegation, expiry, revocation, and
  Authority epochs evaluated?
- Which correction Event type, schema version, validator registration, source
  capability, signing key, and policy epoch may be issued and activated?
- Which trusted validator-result loader supplies the complete correction
  projection input, and what exact validation state makes a correction Claim
  eligible to change the current Belief?
- Which durable handoff/outbox and worker ownership guarantee autonomous
  post-commit projection, ordering, retries, and crash recovery?
- Should public `CorrectMemoryRequest` add explicit Event, new Claim,
  Claim-edge, optional Evidence-edge, and admitted Event/ordinal IDs; should it
  narrow repeated targets; and how should public retry fingerprints be
  exposed?
- Should public `ClaimEdgeType` add `CORRECTS`, and should
  `CorrectMemoryResponse.superseded_claim_ids` be replaced or supplemented by
  an explicit corrected-Claim field and a closed propagation-state enum?
- What signed or tamper-evident current-Authority decision artifact, denied
  attempt policy, audit-chain linkage, and incident-export integration must
  complement `engram.memory_correction_audit` before production use? The typed
  table intentionally records accepted corrections only; it does not complete
  FR-SEC-003 or redefine `audit_events.decision`.
- What later RFC extends correction beyond canonical-v1 `owned_by` Entity
  Claims without conflating factual correction, supersession, identity merge,
  redaction, and deletion?

## Decision

Pending review and approval by a non-conflicted maintainer. No semantic,
protocol, Authority, source-policy, or deployment decision is accepted by this
document. This Draft may guide an internal implementation candidate only; it does not
authorize a production correction adapter, change public EMP, satisfy formal
M2-008 dependencies, or mark M2-008 complete.
