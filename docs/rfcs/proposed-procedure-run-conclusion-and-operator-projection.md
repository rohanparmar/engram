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

This Draft changes no accepted EMP enum, Protobuf contract, database enum or
table, and does not change the private child-process protocol from v4. The
prototype does **not** implement evidence attachment, an assessment store,
compensation policy, compensating execution, or physical-world proof. Its code
and fixtures are implementation evidence only; they are not accepted public
semantics.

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
receipt. This Draft does not define a durable store or public read API for
later revisions. `effect_verdict_at_termination` preserves the conclusion's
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
operator-projection revision. Such a revision may change effect verdicts,
compensation need, and current assurance. It cannot change the original
`ActionOutcomeStatus`, execution history, recorded termination, raw trace, or
terminal-time conclusion.

The current prototype only describes this rule through
`apply_as: "APPEND_AND_REPROJECT"`. It supplies no evidence-attachment command,
upload, admission validator, persistence table, assessment fold, or later
revision endpoint.

If compensation is later selected, the compensating action must begin with a
new Action proposal and current Decision, pass commit-time safety, policy,
authority, and memory rechecks, and create a new Execution and Outcome. An
append-only relation may link that Outcome to the original. The original
physical and recorded history remains unchanged. The current prototype does
not select compensation, authorize it, or execute it.

## Compatibility

The prototype preserves these compatibility boundaries:

- `ProcedureRunStatus`, accepted `ActionOutcomeStatus` values, the PostgreSQL
  `action_outcome_status` enum, and existing status strings are unchanged.
- No database table or column is added. The additive conclusion and
  `operator_projection` are currently retained in existing immutable JSON
  receipts linked to the Outcome.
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
opaqely. No legacy-row backfill is proposed: absence means legacy data, not an
implicit revision-0 projection.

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

The prototype supplies focused validation surfaces:

- execution tests cover completed conclusions, safe-stopped cancellation with
  a mixed mapped/unmapped prefix, restart replay, preserved prefix effects and
  evidence, conflicting well-formed evidence, malformed reports, identity,
  ordering, and private protocol v4;
- Inspector API tests cover the exact version-1 JSON shape, deterministic
  effect ordering and reasons, achieved-prefix retention, unexpected effects,
  completed conclusion consistency, exact terminal reconnect replay, and
  legacy responses without a projection;
- UI contract tests cover schema/revision checks, termination/status/evidence
  consistency, contiguous effect sequence, verdict/reason pairings,
  compensation reason ordering, late-evidence constants, fallback for legacy
  responses, escaping, and accessible projection rendering; and
- the simulated demo may assert the same contract, but remains simulation
  evidence only.

Acceptance would additionally require cross-component contract tests against
persisted receipts, old/new reader tests, explicit failure diagnostics, and
approved evidence-admission and compensation-policy tests. Real physical proof
requires separately authorized hardware evidence and is unresolved.

No new metrics or telemetry labels are introduced by this Draft. If added,
they must remain bounded and must not include raw evidence, unbounded effect
text, or high-cardinality evidence references.

## Migration

There is no database or child-protocol migration in the prototype. If this RFC
is accepted, release ordering should be:

1. deploy readers that tolerate absence and validate supported present
   projections;
2. deploy execution and API writers that emit the conclusion and
   `operator_projection` version 1 revision 0;
3. deploy the operator UI; and
4. verify new terminal persistence, reconnect replay, and legacy fallback
   before broad enablement.

Existing rows remain untouched. A later assessment store requires its own
append-only migration, uniqueness/idempotency rules, replay/backfill plan,
PostgreSQL and edge-local SQLite behavior, and rollback that preserves every
assessment. That migration is not specified here.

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
- **Treat the draft `EventEnvelope` as an accepted generic history substrate.**
  Its admission RFC remains Draft, so this proposal cannot depend on it as an
  accepted contract.
- **Implement evidence attachment and compensation immediately.** Their
  admission, authorization, storage, policy, and physical-proof decisions are
  unresolved; pretending otherwise would create unsafe product semantics.
- **Expose only the raw execution trace.** Raw trace remains necessary evidence
  but does not give operators a stable, validated per-effect explanation.

These are prototype trade-offs, not a maintainer's final decision.

## Unresolved questions

1. **Assessment store:** What append-only schema, identity, idempotency key,
   ordering, revision, current-projection API, and PostgreSQL/SQLite
   substitution contract will hold later assessments?
2. **Evidence admission:** Which evidence types may be attached, who may attach
   them, how provenance/integrity is validated, and how purpose, privacy,
   retention, deletion, and access authorization are enforced?
3. **Compensation policy:** Which component may decide compensation is needed,
   which reason codes and effect classes are sufficient, what human approvals
   are required, and how retries, timeouts, cleanup, and compensation chains
   are bounded?
4. **Physical proof:** What sensor, telemetry, postcondition, external-state,
   or human evidence establishes `ACHIEVED`, `NOT_ACHIEVED`, conflict, or
   `UNKNOWN` for real hardware rather than the closed software fixture?
5. Should a public API expose the aggregate terminal effect verdict directly,
   or only the immutable conclusion receipt plus per-effect projection?
6. What precise monotonic and content-binding rules govern projection revisions
   after revision 0, and where are historical projections read?
7. Does evidence attachment itself require a distinct authority object, and
   which follow-up operations require fresh physical-action authorization?
8. When accepted, which terms enter the canonical glossary and which remain
   procedure-specific implementation vocabulary?
9. What support window and negotiation rule applies if a future
   `operator_projection` schema version is not understood?

## Decision

**Pending.** This document is a Draft and records no maintainer acceptance,
human approval, protocol publication, policy decision, or release authority.
The current product-spine implementation is prototype evidence only. A
non-conflicted maintainer must record the final status, date, reviewers,
required approvals, rationale, and follow-up tasks through the RFC process.
