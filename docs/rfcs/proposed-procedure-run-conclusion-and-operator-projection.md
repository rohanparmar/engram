# EMP-RFC PROPOSED: Procedure-run conclusion and operator projection

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-06
- **Discussion:** To be assigned
- **Supersedes:** None
- **Superseded by:** None
- **Normative force:** None until accepted by the RFC process

## Summary

This RFC proposes separating two facts that the existing one-dimensional
procedure status cannot express independently:

- **termination** records how execution ended: `COMPLETED` or verified
  `SAFE_STOPPED`; and
- **effect quality at termination** records what the available evidence
  establishes about the intended effect: `ACHIEVED`, `NOT_ACHIEVED`, or
  `UNKNOWN`.

The current product-spine prototype materializes that split in an immutable
procedure-run conclusion while retaining the accepted
`SUCCEEDED`/`FAILED`/`CANCELLED`/`OUTCOME_UNKNOWN` status as a lossy
compatibility projection. It also adds an optional `operator_projection` JSON
object with `schema_version: 1` and initial `revision: 0`. That projection
shows termination, ordered per-effect verdicts and reasons, deliberately
non-authorizing compensation guidance, and the proposed append-and-reproject
boundary for later evidence.

This Draft changes no accepted EMP enum, Protobuf contract, or database enum,
and does not change the private child-process protocol from v4. This
product-spine slice adds a private append-only assessment journal and
deterministic append/latest/workspace HTTP Interfaces. Its trust/history
follow-on default-denies those routes behind a local Draft capability, records
immutable access receipts, and exposes fixed-snapshot history plus a
`RECEIPT_ONLY` evidence catalog. PostgreSQL is the default journal; edge-local
SQLite may substitute for assessment revisions while PostgreSQL continues to
supply the immutable terminal receipt and revision 0. The two Adapters are not
replicas and do not synchronize. The slice does **not** implement accepted
Authority, admit new evidence, define an accepted assurance vocabulary, select
compensation policy, authorize compensating execution, or establish
physical-world proof. Its code and fixtures are implementation evidence only;
they are not accepted public semantics.

The current Procedure Inspector also exposes a bounded browser authoring
control over that private Interface. It can inspect immutable history and
append one refinement of one existing effect using only revision-0 evidence
references after local Draft admission. That admission records
`authority_evaluated: false`; it is not an accepted assessment-Authority
policy. The control adds no evidence admission, compensation, resumption, or
physical action.

## Motivation

The glossary defines an Outcome as the observed result of an Execution,
including achieved effects, failures, timing, evidence, and lineage. Command
completion alone does not prove a successful Outcome. The previous
`ProcedureRunStatus::Cancelled` representation nevertheless overloaded two
different questions:

1. Did execution end through verified safe stop?
2. What effects were achieved, not achieved, or unresolved when it stopped?

A safe-stopped run may have a verified achieved prefix, a positively failed
attempt, unattempted suffix effects, and well-formed but unmapped evidence at
the same time. Treating all of those facts as merely `CANCELLED` hides useful
effect information. Rejecting the receipt because `CANCELLED` cannot also say
`OUTCOME_UNKNOWN` loses a valid safe-stop fact and its verified prefix.

FR-OUT-001 requires action execution, achieved and failed effects, telemetry
evidence, and corrections to re-enter the normal memory pipeline. M9-009 also
requires compensation without rolling back physical history, while M10-006
requires expected-versus-achieved effects. A precise split is therefore needed
before late evidence or compensation can be designed without rewriting the
original receipt or Outcome.

## Detailed design

### 1. Domain boundary

The proposal uses these scoped terms pending acceptance and any corresponding
glossary update:

- A **procedure termination** records how the robot-local run reached its
  terminal boundary. `SAFE_STOPPED` is a positive, evidenced termination fact;
  it is not an effect verdict.
- A **procedure effect verdict at termination** is the conservative assessment
  supported by evidence available when the terminal receipt was frozen.
- A **procedure-run conclusion** contains exactly one termination and one
  effect verdict at termination.
- A **terminal receipt** is immutable execution evidence. It supports, but is
  not a replacement for, the canonical Outcome.
- An **operator projection** is a rebuildable presentation of immutable
  history. It is not canonical history, evidence, authority, or a new Outcome.
- A **post-run assessment** is an immutable, actor-attributed refinement of
  existing effect assessments. It names the exact projection revision and
  content hash on which it is based. It is not new evidence or an Outcome.
- A **projection cursor** is the pair `(revision, projection_hash)`. It prevents
  silent last-writer-wins ordering and content-binds every later assessment.
- **Compensation** is a separate, freshly authorized Execution intended to
  mitigate or counter an earlier effect. It cannot erase the earlier Execution
  or Outcome.

`UNKNOWN` is a valid conservative verdict, not a malformed-report error.
Malformed lineage, ordering, identity, or safe-stop proof remains an error.

### 2. Procedure-run conclusion

The prototype exposes these Engram-owned execution types:

```rust
pub enum ProcedureRunTermination {
    Completed,
    SafeStopped {
        cancellation_id: String,
        evidence_ref: String,
    },
}

pub enum ProcedureEffectVerdict {
    Achieved,
    NotAchieved,
    Unknown,
}

pub struct ProcedureRunConclusion {
    termination: ProcedureRunTermination,
    effect_verdict_at_termination: ProcedureEffectVerdict,
}
```

`ProcedureRunReceipt::conclusion()` exposes the conclusion. The existing
`ProcedureRunStatus` and serialized `status` remain for compatibility and are
derived with this exact mapping:

| Termination   | Effect verdict at termination | Compatibility status |
| ------------- | ----------------------------- | -------------------- |
| `Completed`   | `Achieved`                    | `SUCCEEDED`          |
| `Completed`   | `NotAchieved`                 | `FAILED`             |
| `Completed`   | `Unknown`                     | `OUTCOME_UNKNOWN`    |
| `SafeStopped` | `Achieved`                    | `CANCELLED`          |
| `SafeStopped` | `NotAchieved`                 | `CANCELLED`          |
| `SafeStopped` | `Unknown`                     | `CANCELLED`          |

The mapping is one-way. A consumer cannot reconstruct effect quality from
`CANCELLED`, and must not infer a conclusion from the compatibility status
alone.

A completed run is `Achieved` only when all required bindings completed, all
checkpoints passed, and the goal effect was observed. A well-formed unmapped or
conflicting observation makes the terminal effect verdict `Unknown`. Other
known incomplete or failed cases are `NotAchieved`.

A safe-stopped report requires one terminal safe-stop fact whose cancellation
identifier and evidence reference match the audited cancellation request and
robot-local lineage. Any mapped prefix effects and evidence references remain
in their original order. Uncertainty about effect quality does not invalidate
that verified termination. Bad identity, malformed evidence references,
impossible event order, duplicate terminal facts, or mismatched safe-stop proof
still fail closed.

### 3. Additive `operator_projection` version 1

New terminal procedure responses may contain this optional object:

```json
{
  "operator_projection": {
    "schema_version": 1,
    "revision": 0,
    "termination": {
      "kind": "COMPLETED | SAFE_STOPPED",
      "cancellation_id": "present only for SAFE_STOPPED",
      "evidence_ref": "present only for SAFE_STOPPED"
    },
    "effect_verdict_at_termination": "ACHIEVED | NOT_ACHIEVED | UNKNOWN",
    "effects": [
      {
        "sequence": 1,
        "effect": "exact semantic effect",
        "expected": true,
        "verdict": "ACHIEVED | NOT_ACHIEVED | UNKNOWN",
        "reason_code": "stable reason",
        "evidence_refs": []
      }
    ],
    "compensation": {
      "needed": "UNKNOWN",
      "reason_codes": ["NO_COMPENSATION_POLICY_DECISION"],
      "action_authorized": false
    },
    "late_evidence": {
      "apply_as": "APPEND_AND_REPROJECT",
      "fresh_authorization_required": true,
      "may_change": [
        "EFFECT_VERDICTS",
        "COMPENSATION_NEEDED",
        "CURRENT_ASSURANCE"
      ],
      "cannot_change": [
        "ACTION_OUTCOME_STATUS",
        "EXECUTION_HISTORY",
        "RECORDED_TERMINATION"
      ]
    }
  }
}
```

`revision: 0` is the terminal-time projection created from the immutable
receipt. Later assessment records may derive revision 1 and above without
rewriting revision 0. `effect_verdict_at_termination` preserves the conclusion's
aggregate effect quality even when unresolved evidence cannot be assigned to a
named expected effect. Per-effect counts therefore do not replace the aggregate
verdict.

#### Effect ordering

The `effects` array is non-empty and uses contiguous one-based `sequence`
values. Its deterministic order is:

1. expected effects in first-occurrence procedure-binding order, deduplicated;
2. the procedure goal, if it was not already an expected binding effect; then
3. unexpected observed effects in receipt observation order, deduplicated.

Evidence references for an effect retain first-seen trace order and are
deduplicated. The projection never invents an evidence reference.

#### Per-effect verdicts and reasons

The version-1 projection uses this exact matrix:

| Condition                                                             | Verdict        | Reason code                           |
| --------------------------------------------------------------------- | -------------- | ------------------------------------- |
| Expected effect has a supported, unconflicted observation             | `ACHIEVED`     | `EXPECTED_EFFECT_OBSERVED`            |
| Expected effect was observed only on a failed or outcome-unknown step | `UNKNOWN`      | `EFFECT_EVIDENCE_UNRESOLVED`          |
| Expected effect was attempted but not verified before safe stop       | `UNKNOWN`      | `EFFECT_EVIDENCE_UNRESOLVED`          |
| Expected effect was not verified before safe stop                     | `UNKNOWN`      | `SAFE_STOPPED_BEFORE_EFFECT_VERIFIED` |
| Completed conclusion is unknown and expected effect is missing        | `UNKNOWN`      | `EFFECT_EVIDENCE_UNRESOLVED`          |
| Completed conclusion is not achieved and expected effect is missing   | `NOT_ACHIEVED` | `EXPECTED_EFFECT_NOT_ACHIEVED`        |
| Unexpected effect was observed                                        | `ACHIEVED`     | `UNEXPECTED_EFFECT_OBSERVED`          |

A failed command or skill attempt alone does not prove that a physical effect
did not occur. An effect reported only by a failed or outcome-unknown step is
therefore conflicting evidence and remains `UNKNOWN`; an independent supported
observation for the same effect takes precedence. It also remains `UNKNOWN`
after safe stop unless explicit postcondition or effect evidence supports a
stronger verdict. A completed `Achieved` conclusion with a missing expected
effect is invalid stored state, not a projection that may be guessed into
existence.

#### Compensation guidance

Version 1 does not decide whether compensation is needed. It always emits
`needed: "UNKNOWN"` and `action_authorized: false`. Reason codes use this
stable order, omitting inapplicable entries:

1. `ACHIEVED_EFFECTS_REMAIN` when at least one effect is achieved;
2. `EFFECTS_UNRESOLVED` when the aggregate terminal effect verdict is `UNKNOWN`
   or at least one effect row is `UNKNOWN`; and
3. `NO_COMPENSATION_POLICY_DECISION`, always and last.

These fields are operator guidance only. They do not create an Action proposal,
Decision, authority, dispatch, cleanup action, or compensating Execution.

### 4. Immutable history, later evidence, and compensation

The terminal receipt, its trace, its recorded termination, and the original
Outcome are immutable. The initial response receipt containing projection
revision 0 is replayed exactly after reconnect; it is not rewritten to display
a later assessment.

If a later RFC admits evidence attachment, new evidence about the original
Execution must be appended with its own identity, provenance, scope, recorded
time, and idempotency rule. A projector may then derive a later assessment and
operator-projection revision. The revision-0 late-evidence declaration reserves
effect verdict, compensation need, and current assurance as possible future
refinement axes. It does not implement or authorize all three. This slice
implements effect refinements only; compensation need remains `UNKNOWN` and
current assurance has no field or accepted vocabulary. No later revision can
change the original `ActionOutcomeStatus`, execution history, recorded
termination, raw trace, or terminal-time conclusion.

The current assessment-journal prototype implements the append, fold, and
latest-projection mechanics described below. It still supplies no evidence
upload, evidence-admission validator, external synchronization protocol, or
compensation command.

If compensation is later selected, the compensating action must begin with a
new Action proposal and current Decision, pass commit-time safety, policy,
authority, and memory rechecks, and create a new Execution and Outcome. An
append-only relation may link that Outcome to the original. The original
physical and recorded history remains unchanged. The current prototype does
not select compensation, authorize it, or execute it.

### 5. Append-only post-run assessment journal

The private assessment Module owns canonical command hashing, validation,
revision assignment, folding, projection hashing, and compensation-reason
recomputation. Its HTTP Interface exposes
`POST /v1/procedure-runs:assess` to append one assessment and
`GET /v1/procedure-runs/{execution_id}/projection` to read the deterministic
latest projection. The bounded trust/history follow-on also exposes
`GET /v1/procedure-runs/{execution_id}/assessment-workspace` for an auditable,
fixed-snapshot operator view. All three routes require the same local Draft
capability. Callers do not assign revisions, fold records, implement database
races, or choose PostgreSQL-specific versus SQLite-specific semantics.

An append command contains:

- a caller-generated, globally unique UUIDv7 `assessment_id`, used as its
  idempotency identity;
- the UUIDv7 `execution_id`;
- the exact `(revision, projection_hash)` cursor observed by the caller; and
- the exact `assessment_gate_hash` issued for that cursor and Draft access
  configuration; and
- one or more effect refinements, each naming an existing one-based effect
  sequence, a verdict, a bounded reason code, and non-empty evidence references.

The actor, tenant, site, purpose, projector identity/version, assigned
revision, and recorded time are server-owned. The command's canonical content
is hashed before time-dependent fields are created.

Refinement-array order and each refinement's evidence-list order carry no
semantic meaning for command identity. The command hash orders refinements by
effect sequence and evidence identifiers lexically. When storing a new record,
the server separately orders refinements by sequence and their evidence
references by first-seen revision-0 trace order. Returned refinement evidence
lists are therefore ordered subsequences of revision-0 evidence order; clients
validate that relationship instead of assigning meaning to caller ordering.

Revision order, rather than recorded time or assessment identifier, is the
only fold order. The first append receives revision 1. Every later record must
name the immediately preceding revision and projection hash, and assigned
revisions must be contiguous. Concurrent commands based on the same cursor
therefore have one winner; the loser receives a stale-projection conflict and
must read the current cursor before deciding whether to retry.

Revisions are JSON numbers bounded at `9007199254740991`, the largest integer
represented exactly by supported JavaScript readers. PostgreSQL and SQLite
enforce the same ceiling. Exhausting that bound fails closed; it never wraps.

Replaying an `assessment_id` for its original scoped Execution with identical
canonical command content returns the exact originally stored assessment and
its original nullable access receipt, even if newer revisions now exist.
Reusing that identity for different content is an idempotency conflict. Neither
case appends a row. Replay requires a currently valid Draft capability but
deliberately skips comparison with the current append gate: it recovers the
original receipt instead of making a new append decision.

The append response returns `replayed`, the immutable assessment record, its
original access receipt, and a separate `latest` projection envelope. `latest`
always reports the actual current head, so an old replay cannot masquerade as a
latest read. A new append has a non-null access receipt; only a legacy
schema-v6 row may return null. A stale cursor is HTTP 409
`ENGRAM_PROJECTION_STALE` with the actual current cursor in the error metadata;
it is not safe to retry without a new operator decision. Changed content under
an existing identity is HTTP 409 `ENGRAM_IDEMPOTENCY_CONFLICT`; a mismatched
append gate is HTTP 409 `ENGRAM_ASSESSMENT_GATE_STALE`. The latest read returns
the current cursor and projection plus `latest_assessment`, which is `null` at
revision 0. Cross-scope absence is indistinguishable from not found.

The version-1 fold freezes all revision-0 execution facts: schema version,
termination, effect verdict at termination, effect identity/order/expected
flags, Outcome/status, trace, and late-evidence safety boundary. A refinement
may change only a named effect's current verdict, reason, and evidence-reference
set. It cannot add or remove effects, add evidence bytes or previously unknown
references, change the terminal-time aggregate verdict, broaden scope, set
`action_authorized: true`, or cause an Action, Decision, Execution, Outcome,
resumption, or compensation.

Compensation need and current assurance remain reserved future permissions in
revision 0, not implemented refinement axes. The fold keeps compensation need
`UNKNOWN` and authorization false, recomputes only its reason codes from the
current effect rows, and has no `current_assurance` field.

This bounded prototype recognizes three later-assessment reason codes:

| Current verdict | Required reason code               |
| --------------- | ---------------------------------- |
| `ACHIEVED`      | `LATE_EVIDENCE_SUPPORTS_EFFECT`    |
| `NOT_ACHIEVED`  | `LATE_EVIDENCE_CONTRADICTS_EFFECT` |
| `UNKNOWN`       | `LATE_EVIDENCE_INCONCLUSIVE`       |

Every referenced evidence identifier must already occur in revision 0. This
allows the journal and ordering semantics to work before evidence admission is
designed, while preventing this endpoint from inventing or uploading evidence.
The resulting projection remains an observational read model, not physical
proof.

#### Browser authoring prototype

The Procedure Inspector uses the capability-bound workspace and append HTTP
Interface. The authoring form remains hidden until the operator supplies the
local Draft capability and loads a workspace whose exact terminal receipt,
fixed current snapshot, append gate, history, access receipts, and evidence
catalog all validate. It then exposes exactly one existing effect, one later
verdict, and a checkbox list populated only from the `RECEIPT_ONLY` catalog. If
revision 0 contains no evidence reference, the control remains disabled. The
older latest-projection action remains a read-only compatibility path and does
not unlock authoring.

The browser generates the caller's UUIDv7 from the current millisecond and
secure browser randomness. If UUID generation fails, the validated latest
workspace remains rendered but authoring is disabled. On first submit, the
browser seals the API target, capability, UUID, cloned immutable receipt,
loaded snapshot/cursor, gate hash, effect, verdict, and evidence selection. It derives the
required reason code from the selected verdict and sorts selected references
into revision-0 order before sending the sealed cursor to
`POST /v1/procedure-runs:assess`. The form is `aria-busy`; its API and decision
controls and the competing Execute, Reconnect, Load workspace, Legacy latest,
and Cancel actions remain disabled while an exact attempt is pending. This
prevents another UI path from discarding the sealed attempt. The form accepts
no free-form reason code or evidence reference.

If a dispatched request has an ambiguous network failure, a retryable API
error, or a response-protocol failure, the Inspector exposes **Retry exact
post-run assessment** and resends only the sealed attempt; it does not recapture
edited controls. The returned assessment must match the submitted identity,
Execution, cursor, canonical refinement, and gate-bound access receipt. A new
append must return a receipt; an exact legacy replay may return null. The
separate `latest` envelope must pass immutable-revision-zero validation and
name the actual current head before the Inspector renders it on a clone.

After an append or exact replay, the browser consumes the loaded workspace and
requires another workspace load before a further assessment.
`ENGRAM_ASSESSMENT_GATE_STALE`, `ENGRAM_PROJECTION_STALE`, and
`ENGRAM_IDEMPOTENCY_CONFLICT` clear and hide the form, requiring a fresh
workspace plus an explicit operator decision; the browser does not silently
rebase or retry them. Older-history navigation validates one contiguous
newest-first chain and never changes the fixed head or append decision. This is
actor-attributed private Draft authoring, not an accepted rule for who may
assess. It neither evaluates nor creates Authority and cannot attach evidence,
decide compensation, resume an Execution, or dispatch an Action.

PostgreSQL and SQLite are local-substitutable journal Adapters behind that
Seam, not concurrent replicas. PostgreSQL is selected by default and uses the
existing tenant/site/purpose RLS context, an append-only table, unique scoped
revision identity, globally unique assessment identity, and a transaction-
scoped global-assessment-ID advisory lock followed by a per-Execution advisory
lock in fixed order. Assessment appends use `READ COMMITTED` so a waiter takes
a fresh snapshot after acquiring those locks and reports a stale cursor or
idempotency conflict instead of a serialization failure. Setting
`ENGRAM_ASSESSMENT_STORE=sqlite` substitutes a `STRICT` edge-local journal at
the separate `ENGRAM_ASSESSMENT_SQLITE_PATH`; the path is required and must
be absolute and resolve to a different filesystem object from the Event ledger
passed as `--database`. Relative paths plus symlink and hardlink aliases are
rejected. This preserves each Module's exact owned schema. The assessment
journal uses `BEGIN IMMEDIATE`, the same logical uniqueness rules, append-only triggers, WAL, and
`synchronous = FULL`. SQLite mode still uses PostgreSQL to scope and load the
immutable terminal receipt and revision 0. Both Adapters use the same command
codec, projection hash, validation, and fold. No replication,
disconnected multi-writer merge, store switching, or cross-store reconciliation
is claimed; those require an accepted synchronization contract.

#### Draft access, append gates, and receipts

This follow-on is a bounded private Draft prototype. It does not select or
implement accepted assessment Authority. The server defaults assessment access
to deny. The local mechanism is enabled only when all four inputs are present:

- `ENGRAM_ASSESSMENT_CAPABILITY_TOKEN`;
- `ENGRAM_ASSESSMENT_CAPABILITY_POLICY_VERSION`;
- `ENGRAM_ASSESSMENT_CAPABILITY_EXPIRES_AT`; and
- `ENGRAM_ASSESSMENT_HISTORY_CURSOR_KEY`.

All four absent leaves access denied; a partial configuration fails startup.
The token and cursor secret must each contain at least 32 UTF-8 bytes, the
expiry is RFC 3339, and the server's existing tenant/site/actor/purpose scope
must be complete. Clients present the opaque token only in
`X-Engram-Assessment-Capability`. The token is hashed in server memory and is
not serializable response material.

Authorization produces a short-lived permit for one of append, latest read,
history read, or evidence-provenance read. The visible append gate binds the
tenant, site, actor, purpose, Execution, `DRAFT_LOCAL_CAPABILITY_V1` mechanism,
Draft policy/configuration identity, current projection cursor, and canonical
revision-0 evidence-reference set. Evaluation time is excluded so independent
GET and POST requests can reproduce the same gate before expiry. The gate and
every access receipt state `authority_evaluated: false`.

Only a genuinely new append compares the submitted gate with the current
server-derived gate. Its assessment row and access receipt commit in one
transaction. The immutable flat receipt records `ALLOWED`, the Draft mechanism,
server-owned scope/actor/purpose, append operation, Execution, policy version,
evaluation and expiry, configuration hash, and assessment gate hash. A
canonical receipt hash detects stored mutation. On every read, the receipt hash
and scope are checked, and the historical gate is recomputed from that
assessment's `based_on` cursor plus canonical revision-0 references so a valid
receipt cannot be reassigned to another assessment revision.

PostgreSQL schema version 7 adds
`procedure_assessment_access_receipts`, a forced-RLS, insert/select-only,
immutable table with a scoped foreign key to the assessment journal. SQLite
uses an equivalent private immutable table. Schema-v6 assessment rows are not
backfilled: a missing joined receipt is an explicit legacy state, not proof of
access. New append success cannot produce that state.

#### Fixed-snapshot workspace and receipt-lineage catalog

The assessment-workspace response contains the exact terminal receipt,
snapshot cursor/current projection, current append gate, newest-first history,
and evidence catalog. History pages contain at most 25 records. The first page
freezes the current cursor; an opaque keyed cursor retrieves older records from
that same prefix even if later appends occur. Cursor material is bound to
tenant, site, actor, purpose, Execution, snapshot, and an expiry no later than
15 minutes or the Draft permit expiry. Tampering, expiry, scope drift, gaps,
hash-chain drift, or a missing frozen prefix fails closed. A fresh first-page
request is the only way to observe a newer head.

Every history item pairs its assessment with the nullable access record at the
same revision. The catalog enumerates each reference in the immutable terminal
receipt, preserving its `EFFECT` sequence and/or `SAFE_STOP` origins, later
reuse count, and latest reuse revision through the frozen snapshot. Its status
is exactly `RECEIPT_ONLY`: it proves only that the identifier appears in the
validated receipt lineage. It returns no evidence bytes and makes no claim
about availability, admission, integrity, access permission, confidence, or a
physical effect.

The selected operator workflow is load workspace → inspect fixed snapshot and
visible Draft boundary → make one assessment decision → append with the exact
gate. A stale gate, stale projection, or identity/content conflict requires a
fresh workspace and explicit decision. The only automatic retry case is
re-sending an already dispatched, byte-equivalent sealed attempt. Page cursors
are transient navigation capabilities, not durable history identifiers.

## Compatibility

The prototype preserves these compatibility boundaries:

- `ProcedureRunStatus`, accepted `ActionOutcomeStatus` values, the PostgreSQL
  `action_outcome_status` enum, and existing status strings are unchanged.
- PostgreSQL schema version 6 adds the append-only
  `procedure_run_assessments` table. Schema version 7 adds its scoped
  assessment key and the append-only
  `procedure_assessment_access_receipts` table. Existing terminal receipt,
  Outcome, status, enum, and assessment rows are untouched. Edge-local SQLite
  adds private equivalent journals without changing accepted EMP storage
  contracts.
- No EMP message or generated binding changes.
- The private child-process protocol remains
  `engram.execution.process.v4`. The child continues reporting completed or
  cancelled terminal state and raw observations; Engram owns classification.
- `operator_projection` is optional when deserializing stored terminal
  responses. A legacy response without it round-trips without synthesizing
  facts that were never recorded.
- New terminal responses emit schema version 1, revision 0. Reconnect returns
  the exact stored projection rather than recomputing it from possibly changed
  code.

Legacy clients may continue displaying the compatibility status and existing
step/Outcome fields when the projection is absent. They must not claim
per-effect verdicts by inference. Clients that receive a present projection
must validate its schema and invariants before rendering it. JSON consumers
that reject unknown additive fields need an explicit rollout test or reader
update before new writers are enabled.

Rollback must not delete or rewrite already stored response receipts. A
rollback reader must tolerate the additive field or replay the stored JSON
opaquely. No terminal-projection or access-receipt backfill is proposed:
absence means legacy data, not an inferred decision. Rollback also preserves
every assessment and assessment-access-receipt row; an older reader may ignore
the journals but must not rewrite revision 0 or down-migrate schema version 7
by dropping immutable history.

## Security, privacy, and safety

The conclusion and operator projection are observational. Neither can grant
authority, override denial, start a physical action, or authorize
compensation. The projection makes that boundary machine-readable through
`action_authorized: false` and `fresh_authorization_required: true`.

Safe-stop classification remains contingent on exact cancellation lineage and
evidence. Separating effect quality must not weaken safe-stop verification,
authorization order, replay protection, idempotency, or failure-closed handling
of malformed reports. Unknown evidence remains `UNKNOWN`; it is never promoted
to achievement for presentation convenience.

The prototype carries evidence references, not evidence blobs. Future
attachment or retrieval must independently enforce tenant/site scope,
purpose, privacy, retention, integrity, deletion, and read authorization. A
visible reference does not grant access to its target.

The assessment routes derive tenant, site, actor, and purpose from the server
context. They never accept those fields from JSON. With no Draft capability
configuration they deny access; partial configuration fails startup. The
presented token is neither serialized nor persisted, and history cursors are
keyed, scope/snapshot/expiry bound, and rejected on tamper or drift. Cross-scope
absence is reported as not found, and a supplied evidence reference must
already occur in the frozen revision-0 projection. An access receipt proves
only that this private Draft mechanism allowed an append under the recorded
configuration. It neither proves the referenced evidence nor grants access to
it, and must not be presented as accepted assessment Authority.

Operator strings and reason codes are validated against bounded shapes and
known sets where applicable, and UI rendering escapes projected text. A
malformed present projection fails closed rather than falling back to a more
confident interpretation.

All current evidence comes from deterministic in-process or software-fixture
adapters. It is not hardware, regulatory, or real-site proof. The Inspector
must preserve the visible statement that software-fixture evidence is not
hardware proof. This RFC does not define how real sensors establish physical
effects.

## Validation and observability

The earlier terminal-projection slice records focused execution, Inspector API,
UI contract, and PostgreSQL/SQLite process-smoke results in the M10-008 task
report and engineering ledger. Those historical results do not validate the
new assessment journal.

The assessment implementation includes focused validation surfaces:

- core test cases for canonical hashes, exact idempotent replay, identity
  conflict, stale cursors, contiguous revision folds, unknown effects,
  previously unknown evidence references, and immutable revision-0 fields;
- SQLite Adapter test cases for append/replay and persistence/immutability
  behavior; and
- Inspector contract tests for loading the hash-bound latest projection onto a
  clone, constructing the exact one-effect append command from revision-0
  evidence, preserving the immutable receipt, and generating the expected
  UUIDv7 shape from injected clock/randomness; blocking competing actions with
  an `aria-busy` exact-retry state; and rejecting unavailable UUID generation,
  empty evidence, and unknown effect sequences before dispatch.

**Assessment-slice local execution status: observed.** The final local slice
passed 52 Inspector API unit tests plus one HTTP test, all 55 Inspector
JavaScript contract tests, and all 11 version-contract tests. `just db-verify`,
Rust formatting, shell syntax, diff hygiene, and focused new-surface Clippy
passed. The final full dual-store out-of-process smoke passed. In both
PostgreSQL and SQLite, its same-cursor race produced exactly one revision-2
append and one HTTP 409 stale loser, then an old revision-1 replay returned the
exact revision-1 result while latest remained revision 2. The exact receipts
were `assessment_postgres_concurrent_same_cursor=ONE_APPEND_ONE_STALE`,
`assessment_sqlite_concurrent_same_cursor=ONE_APPEND_ONE_STALE`,
`assessment_postgres_old_replay=EXACT_REVISION_1_LATEST_STAYS_REVISION_2`, and
`assessment_sqlite_old_replay=EXACT_REVISION_1_LATEST_STAYS_REVISION_2`. Its
PostgreSQL global same-ID race across two Executions produced one append, one
`ENGRAM_IDEMPOTENCY_CONFLICT`, and exactly one stored row, recorded as
`assessment_postgres_global_identity=ONE_APPEND_ONE_IDEMPOTENCY_CONFLICT` and
`assessment_postgres_global_identity_rows=1`. This is software-fixture evidence
only, not physical proof, accepted public semantics, or production/safety
readiness.

**Browser-authoring follow-on status: observed at the Node contract Seam and in
one real-browser software-fixture smoke.** The complete Inspector JavaScript
suite passes 60/60 tests. Five authoring contracts prove the exact one-effect
POST body, deterministic UUIDv7 shape under injected clock/randomness,
pending-state action blocking/`aria-busy` behavior, preservation of controls
owned by another in-flight request, and fail-closed
UUID/empty-evidence/unknown-effect inputs before dispatch. On 2026-08-06, the
persistent local demo used real PostgreSQL, API, Inspector UI, and
process-fixture processes for Execution
`019fd5ac-5c47-7893-bd91-a578fb175caa`. The browser appended revision 1. An
offline POST then failed with `net::ERR_INTERNET_DISCONNECTED` while UUID
`019fd5b1-b69e-7877-9ef8-5889a5d4566d` and the API/decision controls remained
sealed and disabled; one online **Retry exact** POST returned HTTP 200 and
recorded revision 2. After an external revision 3 and a new latest read, one
browser stale POST returned HTTP 409 and the form disappeared. The captured
request sequence contained exactly the failed POST, one retry POST 200, the
latest GET, and one stale POST 409; there was no automatic rebase or second
POST.

**Trust/history follow-on status: observed at database, core/Adapter, and
Inspector contract Seams.** `just db-verify` and `just db-test` passed the exact
schema-v7 migration source plus fresh/no-op apply, snapshot/catalog equality,
RLS/ACL/immutability, concurrency, corruption, and failed-migration atomicity.
The focused Inspector API assessment suite passed 20/20 tests, including
default-deny/exact Draft capability matching, gate and receipt-to-assessment
binding, legacy null compatibility, cursor tamper/expiry/scope, frozen
pagination under concurrent append, provenance, both Adapters, exact replay,
and immutable history. The Procedure Inspector contract passed 55/55 tests,
including one-load workspace, visible Draft boundary, receipt audit state,
`RECEIPT_ONLY` catalog, cross-page hash-chain validation, exact gate append,
legacy receipt rendering, and old-replay/actual-latest separation.

The browser smoke and trust/history contract evidence do not prove visual
correctness, accessibility, cross-browser
behavior, UUID collision freedom or monotonic ordering, assessment Authority,
hardware behavior, physical evidence, or safety readiness. Still unobserved in
that predecessor slice are cross-scope live HTTP probing, injected
persistence/disk-full and corrupt-history recovery, backup/restore, and remote
exact-head integration gates. The trust/history follow-on adds bounded
pagination contracts but does not by itself prove high-volume history,
cursor-key rotation, backup/restore, or fault recovery. The repository-wide
strict Clippy profile also remains baseline-red in older unrelated Modules and
is not claimed here.

Acceptance would additionally require cross-component contract tests against
persisted receipts, old/new reader tests, explicit failure diagnostics, and
approved evidence-admission and compensation-policy tests. Real physical proof
requires separately authorized hardware evidence and is unresolved.

No new metrics or telemetry labels are introduced by this Draft. If added,
they must remain bounded and must not include raw evidence, unbounded effect
text, or high-cardinality evidence references.

## Migration

The private child protocol remains unchanged. PostgreSQL migration 0006 creates
the append-only assessment journal with RLS, scoped foreign keys, unique
assessment/revision identities, immutable triggers, hashes, provenance, and
stored resulting projections. Migration 0007 advances database schema version
to 7 and adds immutable RLS-scoped access receipts plus a scoped assessment
foreign-key target. Existing rows require no backfill and appear as legacy null
access receipts. If this RFC is accepted, release ordering should be:

1. deploy readers that tolerate absence and validate supported present
   projections;
2. deploy execution and API writers that emit the conclusion and
   `operator_projection` version 1 revision 0;
3. deploy schema version 6 and assessment readers before enabling appenders;
4. deploy schema version 7 and readers that tolerate legacy null access
   receipts before enabling capability-gated writers;
5. configure all four Draft capability inputs or intentionally retain
   default-deny, then deploy the operator UI; and
6. verify new terminal persistence, assessment replay/fold, access-receipt
   binding, fixed-snapshot pagination, reconnect replay,
   PostgreSQL/SQLite behavior, and legacy fallback
   before broad enablement.

## Alternatives

The prototype did not select these alternatives:

- **Keep `CANCELLED` as the only fact.** This hides achieved prefix effects and
  unresolved effect quality.
- **Add Cartesian status values such as `CANCELLED_UNKNOWN`.** This expands
  accepted enums, couples orthogonal axes, and creates a compatibility and
  migration burden.
- **Change the accepted status or database enum now.** The two-axis conclusion
  can be additive while existing consumers continue using the lossy status.
- **Infer effect quality in the UI from step labels.** The UI lacks the
  canonical trace-validation context and would create divergent semantics.
- **Rewrite the original receipt or Outcome when evidence arrives.** This
  destroys provenance and replayability.
- **Treat accepted `EventEnvelope` admission as a generic procedure-outcome
  contract.** EMP-RFC 0003 does not register this proposal's procedure payloads
  or accept its conclusion semantics.
- **Implement evidence attachment and compensation immediately.** Their
  admission, authorization, storage, policy, and physical-proof decisions are
  unresolved; pretending otherwise would create unsafe product semantics.
- **Expose only the raw execution trace.** Raw trace remains necessary evidence
  but does not give operators a stable, validated per-effect explanation.

These are prototype trade-offs, not a maintainer's final decision.

## Unresolved questions

1. **Evidence admission:** Which evidence types may be attached, who may attach
   them, how provenance/integrity is validated, and how purpose, privacy,
   retention, deletion, and access authorization are enforced?
2. **Compensation policy:** Which component may decide compensation is needed,
   which reason codes and effect classes are sufficient, what human approvals
   are required, and how retries, timeouts, cleanup, and compensation chains
   are bounded?
3. **Physical proof:** What sensor, telemetry, postcondition, external-state,
   or human evidence establishes `ACHIEVED`, `NOT_ACHIEVED`, conflict, or
   `UNKNOWN` for real hardware rather than the closed software fixture?
4. Should a public HTTP Interface expose the aggregate terminal effect verdict
   directly, or only the immutable conclusion receipt plus per-effect
   projection?
5. What accepted public history retention/export and cursor-key rotation rules
   replace this private bounded pagination prototype, and when may assessment
   records synchronize across disconnected stores?
6. Does evidence attachment itself require a distinct authority object, and
   which follow-up operations require fresh physical-action authorization?
7. When accepted, which terms enter the canonical glossary and which remain
   procedure-specific implementation vocabulary?
8. What support window and negotiation rule applies if a future
   `operator_projection` schema version is not understood?

## Decision

**Pending.** This document is a Draft and records no maintainer acceptance,
human approval, protocol publication, policy decision, or release authority.
The current product-spine implementation is prototype evidence only. A
non-conflicted maintainer must record the final status, date, reviewers,
required approvals, rationale, and follow-up tasks through the RFC process.
