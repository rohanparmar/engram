# EMP-RFC 0000: Audited synchronization controls

- **Status:** Draft
- **Authors:** Rohan Parmar (proposal owner)
- **Created:** 2026-08-17
- **Discussion:** Pending pull request
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes a distinct command path for the M3-011 Inspector `Pause` and
`Retry` controls. A control is not an extension of the memory-read capability,
a runtime observation, or an inference from robot health. It is a scoped,
authorized command with an immutable request, an audit reference recorded
before dispatch, and append-only dispatch and outcome facts.

The first implementation tranche supplies only the inert durable
request/outcome model and an Evidence-lane Pause command contract. Its
authorization fact is a separate
immutable `sync_control_audit_events` row with the control-specific result
`AUTHORIZED`; the generic `audit_events` memory/action vocabulary cannot stand
in for this fact. Pause stops selection of new Evidence uploads for at most ten
minutes. It does not pause Event metadata, cancel an upload already in flight,
delete or reclassify Evidence, or establish present-tense connectivity.
`Retry` remains unavailable until its exact work identity and duplicate-effect
rules below are implemented.

This proposal does not accept the M3-001 synchronization RFC, publish EMP v1,
enable a production Authority, change retention or consent, authorize a
physical effect, or complete M3-011. Production enablement remains blocked on
accepted workload identity and Authority contracts.

## Motivation

M3-011 requires safe Retry and Pause controls whose use is authorized and
generates audit events. The current Inspector deliberately provides a
capability-protected read projection only. Both controls are disabled because
the read capability cannot safely become write Authority.

The Draft Sync protocol already has a Hub-to-Edge
`PAUSE_EVIDENCE_UPLOAD` backpressure directive with an idempotent Edge
acknowledgement. That mechanism is flow control, not an operator command: its
configuration is process-local, its revision state is not durable, and it has
no operator authorization or audit linkage. There is no equally precise Retry
command. Guessing Retry as reconnect, cursor rewind, arbitrary Event replay,
or Evidence retransmission could duplicate effects or misstate durability.

These choices affect a public API, Authority boundaries, synchronization
semantics, and Evidence flow. They therefore require an RFC rather than only
an ADR.

## Detailed design

### Command identity and scope

Every control request and its paired control-audit fact contains:

- a caller-minted RFC 9562 UUIDv7 command ID used for idempotency;
- exact tenant, site, robot, registered robot boot/head, and lane identity;
- one concrete, non-wildcard purpose;
- the authenticated actor and authorization profile;
- one non-zero 16-byte distributed trace ID shared by audit, request,
  dispatch, and every outcome;
- a bounded human-safe reason;
- whole-millisecond request and expiry timestamps;
- a database-generated canonical request hash; and
- an immutable audit-event ID.

The server authorizes before parsing target-dependent input or accessing
storage. The memory-read capability is never accepted as a sync-control
capability. The database computes the v1 hash from the command identity, exact
Scope, actor, trace ID, lane, command, reason, timestamps, authorization profile,
audit-event ID, and purpose; callers cannot supply or alter that digest. The
registered head and its purpose are independently bound by a composite
foreign key and exact-purpose guard. The audit trigger also requires the
current authenticated actor, a `ROBOT` target actor, and
`authorization_result = 'AUTHORIZED'`. Migration `0026` makes command IDs
unique and binds exact content with the generated request hash, so direct
duplicate insertion fails closed at the relational seam. The next
authenticated writer/API slice must classify an exact replay before insert and
return the original audit/request/outcome identities; reuse of the command ID
with any different field must remain an idempotency conflict.

The initial local-development authorization profile uses a separate
high-entropy capability and records that profile literally. It is not a
production Authority decision. Production use requires a replay-complete
policy/Authority snapshot with actor identity, decision, reasons, policy
version, Authority epoch, expiry, and request hash.

### Audit before dispatch

No operational runtime role can currently admit a control. Migration `0026`
grants `engram_app` `SELECT` only and withholds `INSERT` on all three facts and
`EXECUTE` on `sync_control_request_hash`. A future authenticated Hub writer
and capability-admission function must own the following one-transaction
request admission:

1. validate the separate authorization and exact Scope;
2. append a `sync_control_audit_events` row with
   `authorization_result = 'AUTHORIZED'`;
3. append the immutable command request referencing that audit fact by its
   complete Scope and database-generated canonical hash; and
4. commit before the request becomes dispatchable.

The generic `audit_events` relation is not sufficient for this path. Dispatch
readers only select requests whose dedicated audit fact exists and matches the
same tenant, site, robot, boot/head, actor, trace ID, lane, purpose, command, time
bounds, and authorization result. A dispatch fact and each later outcome are
appended; audit, request, and outcome rows are never updated or deleted.
Denials produce no command and should gain a separate bounded denial-audit
sink before production use.

The public response returns the stable command ID, audit-event ID, and latest
known outcome ID/status. `PENDING_EDGE_CONTACT` means only that an authorized
audited request exists. It does not claim delivery or application.

### Pause Evidence

The first Pause contract has these exact semantics:

- lane is `EVIDENCE` and directive is `PAUSE_EVIDENCE_UPLOAD`;
- lifetime is greater than zero and at most ten minutes;
- the Hub dispatches only on an authenticated, exact-purpose stream for the
  target robot boot and only when the negotiated version supports the
  directive;
- the Edge stops selecting new Evidence for upload until expiry;
- Event metadata and Event synchronization continue;
- an Evidence upload already in flight is not interrupted;
- already durable Evidence, upload tickets, retention class, privacy class,
  consent, and local deletion eligibility are unchanged; and
- the Edge returns `APPLIED`, `REJECTED`, `SUPERSEDED`, or `EXPIRED` using the
  existing exact directive ID and revision acknowledgement; `SUPERSEDED` is
  preserved literally and is never relabeled as rejection or expiry.

Request and expiry times are whole milliseconds, with `expires_at` strictly
after `requested_at` and no more than ten minutes later. A `DISPATCHED` fact
must be observed strictly before `expires_at`; no dispatch is admitted at or
after the deadline. A pre-dispatch `EXPIRED` fact has no delivery fields and is
observed at or after the deadline. An acknowledgement may arrive after the
deadline only when it names the exact dispatch that occurred before the
deadline and its observed time is not earlier than that dispatch. No
acknowledgement can precede dispatch.

An idle or disconnected Edge cannot receive a server-initiated command on the
current transport. The command remains `PENDING_EDGE_CONTACT` until a safe
delivery opportunity or expiry; the UI must disclose this source gap.

### Retry

Retry is a separate command, not the inverse of Pause. It may target only one
exact unresolved `RETRYABLE_ERROR` operation. The command must bind an opaque
retry handle and digest minted by the subsystem that owns that operation. On
retry:

- exact bytes, source sequence, object identity, and prior cursor are
  unchanged;
- the existing idempotency key and durability lookup are reused;
- a cursor is never rewound or advanced from the command itself;
- rejected, quarantined, accepted, or already durable work is not retried;
- an unknown, expired, mismatched, or unsupported handle fails closed; and
- the returned outcome distinguishes duplicate durable success from a newly
  completed retry.

No Retry endpoint or enabled button may ship before a concrete Event or
Evidence owner exposes that exact handle, digest, and safe replay operation.

### Outcome state

The derived command state is the latest valid append-only fact in this order:

`PENDING_EDGE_CONTACT`, `DISPATCHED`, then one primary terminal result of
`APPLIED`, `REJECTED`, `SUPERSEDED`, `EXPIRED`, or `UNSUPPORTED`. `SUPERSEDED`
preserves the existing protocol acknowledgement as a primary terminal fact and
is never relabeled. `CONFLICT` is a non-terminal diagnostic fact: it may be
appended for a conflicting replay, is not counted by the one-terminal
invariant, and never rewrites the primary result.

Ordering uses the recorded timestamp and immutable outcome ID. A terminal
result cannot be followed by another primary result for the same command and
dispatch revision. There is at most one dispatch and at most one primary
terminal outcome.

## Compatibility

The request/outcome tables and Inspector HTTP contract are additive and Draft.
Old readers ignore them. Old Edge or Hub versions that do not advertise the
required exact Sync capability receive no command; the outcome becomes
`UNSUPPORTED` or remains pending until expiry. Generated Protobuf bindings are
changed only if a later Retry message or capability field is approved; the
first Pause tranche reuses existing allocated Draft fields.

Published migrations remain forward-only on rollback. Runtime/API/UI code may
be disabled, but immutable command, audit, dispatch, and outcome facts are
retained and never reinterpreted.

## Security, privacy, and safety

Authorization denial precedes request parsing, query validation, target
visibility checks, and database access. Missing and RLS-hidden targets are
indistinguishable after authorization. The dedicated audit, request, and
outcome relations use `ENABLE ROW LEVEL SECURITY` plus `FORCE ROW LEVEL
SECURITY`; restrictive tenant/site/purpose policies apply to both runtime
roles. `engram_app` has only `SELECT` on the three control-fact relations and
cannot execute `sync_control_request_hash`; `engram_readonly` has only
`SELECT`, and `PUBLIC` has no table or trigger-function privilege. Immutable
triggers reject `UPDATE`, `DELETE`, and `TRUNCATE`. Every write is bound to the
exact tenant/site/purpose context; wildcard command purposes are forbidden.

The PostgreSQL behavior fixture is not an operational exception: only after
the committed ACL matrix verifies those denials does it temporarily grant the
future writer narrow `INSERT` privileges on the three fact tables and
`EXECUTE` on the hash helper. It revokes all four grants before completing its
RLS and privilege-isolation assertions.

Capabilities, request hashes, operation digests, retry handles, session IDs,
and acknowledgement digests are not rendered in the fleet index. Human-safe
reasons are bounded and must not contain secrets. Audit and command rows follow
the existing retention policy; this RFC does not authorize a retention change.

Pause is data-plane flow control, not physical dispatch. It cannot drop Event
metadata, revoke a policy, enter or exit a degraded mode, or change robot
actuation. Runtime-observation provenance and workload mTLS labels never grant
command Authority.

Human review is required to accept this RFC. Separate approval remains
required before production Authority, a retention/consent change, protocol v1
publication, physical dispatch, or real-site deployment.

## Validation and observability

Required evidence includes:

- validator tests for UUID, Scope, purpose, safe reason, lifetime, target lane,
  request hash, and authorization-before-input precedence;
- PostgreSQL tests for one-transaction audit/request admission, exact replay,
  conflict, RLS isolation, append-only enforcement, and audit-before-dispatch;
- Hub tests for exact boot/lease/version delivery, expiry, one dispatch per
  revision, and append-only outcome recording;
- Edge tests proving Pause affects only new Evidence selection and produces an
  exact replay-safe acknowledgement;
- API tests for denied requests, hidden targets, response IDs, and private
  cache/CORS behavior;
- UI tests for sealed confirmation, pending/dispatched/terminal rendering,
  stale-response suppression, disabled Retry, and accessible target labels;
  and
- an end-to-end test proving an authorized Pause has audit, dispatch, and Edge
  outcome facts in that order while Event synchronization continues.

Metrics must distinguish admitted, denied, pending, dispatched, applied,
rejected, superseded, expired, unsupported, conflict, and time-to-outcome
without exposing identifiers as high-cardinality labels.

## Migration

1. Land migration `0026_sync_control_requests.sql`, including the dedicated
   immutable control-audit relation, generated request hash, registered
   robot-boot/head binding, and request/outcome timing guards, with no endpoint
   and no enabled control.
2. Add the separate local-development authorization and Pause request API.
3. Add authenticated Hub dispatch and Edge acknowledgement persistence.
4. Enable the Pause UI only after the end-to-end proof is green.
5. Define and implement an owning-subsystem Retry handle before enabling Retry.
6. Replace the local capability with accepted production Authority and
   workload identity before any production claim.

Rollback disables later readers and dispatchers first. It never removes a
published migration or deletes retained facts. If migration `0026` has a
recorded receipt, its SQL, checksum, audit/request/outcome relations, and
retained rows are not edited or dropped; any correction is a reviewed
forward-only migration. The generated schema snapshot and migration manifest
must be refreshed from the final migration source before publication.

## Alternatives

- **Reuse the memory-read capability:** rejected because observation is not
  Authority and compromise would turn a read token into a writer.
- **Treat process-local backpressure configuration as the command:** rejected
  because it lacks operator identity, durable authorization, audit linkage,
  replay, and outcome history.
- **Make Retry reconnect the robot:** rejected because the current transport
  cannot push to a disconnected Edge and reconnect does not identify safe
  unresolved work.
- **Rewind a cursor:** rejected because it can duplicate effects and contradict
  durable contiguous progress.
- **Update one mutable command-status row:** rejected because it destroys the
  audit sequence and cannot prove audit-before-dispatch.
- **Ship both controls together:** rejected for the first tranche because
  Pause has an existing exact restriction semantic while Retry does not.

## Unresolved questions

- Which accepted policy/Authority owner replaces the local capability?
- Which exact negotiated version/capability advertises operator Pause?
- Does production denial auditing use `audit_events` directly or a dedicated
  bounded security sink that cannot leak hidden target existence?
- Which subsystem first owns a retryable handle: Event append, Evidence
  upload, artifact download, or another lane?
- What retention class and operational SLO apply to command/outcome history?
- What wake-up or polling contract, if any, may deliver commands to an idle
  Edge without inventing present-tense liveness?

## Decision

Pending a non-conflicted maintainer decision and required human review. Until
accepted, this document and its local-development implementation tranches are
`DRAFT_NOT_RELEASED`; they do not authorize production controls or formal
M3-011 completion.
