# Engram Inspector localhost prototype

The Inspector is a dependency-free browser UI for the functionality-first
product spine. Serve it locally from the repository root:

```bash
python3 -m http.server 4173 --bind 127.0.0.1 --directory ui/inspector
```

Open `http://127.0.0.1:4173/` for the product-spine overview. It maps the
consequential loop from Event/Evidence through Claim/Belief, Decision/Outcome,
and portable Procedure, links to every Inspector view, and probes the exact
localhost `/healthz` receipt. The page labels these as working prototype
capabilities while keeping formal roadmap and production readiness separate.

To build the real API, create disposable PostgreSQL state, exercise every
connected capability, verify the Inspector routes, and clean up automatically,
run `just demo-product-spine-smoke` from the repository root.

Then open
`http://127.0.0.1:4173/app/events/`, enter the Hub API base URL, and query a
robot and boot UUID. The current Hub prototype exposes:

- `GET /v1/events?robot_id=...&boot_id=...&after_sequence=...`
- `GET /v1/evidence/lookup?file=...&log_time_ns=...`

The ownership explanation view is available at
`http://127.0.0.1:4173/app/ownership/`. It consumes the optional PostgreSQL
ownership adapter through:

- `POST /v1/ownership:project` with exact `subject_entity_id` and `world_at`
  strings;
- `GET /v1/ownership/{subject_entity_id}` for the persisted projection.

The view answers “Why does Engram believe this?” with the current owner or an
explicit `UNKNOWN`/`DISPUTED` result, world-time history, immutable claims,
validator reasons, versions, and source-event links. It keeps Event, Claim,
and Belief visually distinct and does not imply authorization or fabricate
missing evidence.

The action decision view is available at
`http://127.0.0.1:4173/app/decisions/`. It consumes:

- `POST /v1/action-proposals:evaluate` with exact subject, intended recipient,
  action, action-specific robot target, and available inspection/authorized-
  person repair fields;
- `POST /v1/action-outcomes:commit` with the evaluated proposal and decision
  IDs plus exact execution times, status, and observed effects.

The view answers “Should this robot act on this memory now?” in the fixed order
Safety → Policy → Authority → Memory → Planner. Higher-stage denial leaves all
lower stages visibly `NOT_EVALUATED`. It preserves exact proposal, decision,
Belief, history, Claim, version, epoch, hash, reason, and expiry receipts.
Commit controls are available only for `USE`; `INSPECT`, `ASK`, `ABSTAIN`, and
`DENY` do not imply an Execution. An Outcome appears only after a successful
commit whose receipt matches the evaluated proposal, decision, and snapshot.
When a `USE` proposal carries a non-null `execution_target`, the Decision view
keeps generic Outcome commit disabled and directs the operator to the Procedure
Inspector's `/v1/procedure-runs:execute` path.

The portable-procedure view is available at
`http://127.0.0.1:4173/app/procedures/`. Its live form sends:

```json
{
  "proposal_id": "<server proposal UUIDv7>",
  "decision_id": "<server decision UUIDv7>",
  "robot_id": "robot_a|robot_b",
  "idempotency_key": "<stable exact key>"
}
```

to `POST /v1/procedure-runs:execute`. The form requires a proposal produced by
evaluating `put_away_personal_item` with the same required `robot_id`; that
proposal carries the procedure/source/binding/manifest/adapter
`execution_target` authorized by its Decision. Generic `handoff_item`
evaluation omits `robot_id` and returns `execution_target: null`.

The lifecycle controls use the resulting `execution_id` to call:

- `POST /v1/procedure-runs:reconnect` with exact `execution_id` and an
  `after_cursor` canonical unsigned 64-bit decimal string; and
- `POST /v1/procedure-runs:cancel` with exact `execution_id`, a canonical UUIDv7
  `cancel_request_id`, and an exact non-empty `reason` of at most 256
  UTF-8 bytes with no NUL; and
- `GET /v1/procedure-runs/{execution_id}/projection` through **Load latest
  assessment**, after an immutable terminal receipt is available.

When execute returns HTTP 503
`ENGRAM_EXECUTION_RECONCILIATION_REQUIRED`, the Inspector enters lifecycle
recovery only if the preserved error is retryable and
`error.related_object_ids` contains exactly one canonical Execution UUIDv7. It
copies that ID into the lifecycle form, resets the resume cursor to decimal
string `"0"`, and renders `RECONCILIATION_REQUIRED`, so the operator can
reconnect or request cancellation. Other error codes and missing, multiple, or
malformed related IDs remain ordinary errors; their IDs are never treated as
Executions.

The Inspector renders `RUNNING`, `CANCEL_REQUESTED`,
`RECONCILIATION_REQUIRED`, and `TERMINAL` as distinct server states while
preserving every active or terminal decimal resume cursor as a string. Each
successful session response advances the reconnect form to that exact cursor.
`RUNNING` and `CANCEL_REQUESTED` require a full validated
`ROBOT_LOCAL`/`provisional: true` progress snapshot. The Inspector replaces the
entire prior snapshot on reconnect without a second cursor or delta cache, and
renders its independent decimal progress version plus ordered step attempts,
effects/evidence, recovery actions, and checkpoints under
`ROBOT-LOCAL PROVISIONAL PROGRESS — NOT AN OUTCOME`.
`RECONCILIATION_REQUIRED` and `TERMINAL` reject that active-progress field.
`CANCEL_REQUESTED` always carries the exact durable `cancel_request_id`, but it
means only that the request is durable; it is neither a verified safe stop nor
an Outcome. Only `TERMINAL` contains and renders the existing execution
receipt and persisted Outcome. Reconnect observes durable state and never
starts a new run. `RECONCILIATION_REQUIRED` may include the exact
`cancel_request_id` when
the central cancellation intent is durable but runtime acknowledgement and the
execution start state remain unconfirmed; the Inspector validates and renders
that ID without implying a safe stop.

The live receipt renders the exact proposal → Decision → Execution → Outcome
lineage, procedure and source hash, target binding, the returned
`engram-sim/in-process@v0` simulator or `engram-sim/process-fixture@v4`
out-of-process adapter identity, ordered local skill steps, checkpoints,
recovery, observed effects, status, timestamps, and two distinct replay states.
`runtime_replayed` records whether the robot-local runtime
returned an existing durable receipt without another software-fixture dispatch;
`replayed` records whether Inspector returned its already-persisted central
response without another Outcome. Robot A and Robot B execute one canonical
`put_away_personal_item@7` source procedure with different local skills,
manifest versions, and binding hashes. Robot B's deterministic first-grasp
failure is shown as bounded `GRASP_FAILED` → `alternative_grasp` recovery at
attempt 1. The UI labels central Outcome replay separately from robot-local
runtime reconciliation and preserves both labels when a reconciled run is later
replayed from central storage.

New terminal receipts also carry an additive `operator_projection`. The
Inspector renders its `COMPLETED` or `SAFE_STOPPED` termination separately from
the legacy Outcome status. It also renders the aggregate terminal effect verdict
before the ordered `ACHIEVED`, `NOT_ACHIEVED`, and `UNKNOWN` effect rows, so an
unmapped or conflicting observation cannot disappear merely because every
named expected effect was observed. A failed attempt without explicit
postcondition evidence stays unknown; command failure alone does not prove
physical non-achievement. Achieved effects remain visible after cancellation.
Compensation is displayed as unknown and unauthorized, and late evidence is
described as append-and-reproject: it may refine a later projection revision but
cannot rewrite the Outcome, execution history, or recorded termination. Any
follow-up action requires fresh authorization. The renderer accepts legacy
persisted receipts that lack the field, but does not infer effect quality from
their status. **Load latest assessment** reads the server's hash-bound latest
cursor, validates the returned assessment/projection against the immutable
terminal receipt, and overlays that projection on a clone for rendering. The
stored receipt remains revision 0 and is never mutated. Revision 0 must have
`latest_assessment: null`; later cursors must name an assessment at the same
revision.

After **Load latest assessment** succeeds, the browser exposes one bounded
**POST-RUN ASSESSMENT / DRAFT RFC** form. It generates a read-only caller
UUIDv7 from the current millisecond plus secure browser randomness. The
operator may select exactly one existing effect, one `ACHIEVED`,
`NOT_ACHIEVED`, or `UNKNOWN` later verdict, and one or more checkboxes populated
only from evidence references already present in the immutable revision-0
projection, including safe-stop evidence. The browser derives the required
later reason code from the verdict and canonicalizes the selected references
into revision-0 first-seen order; it accepts no reason-code or
evidence-reference free text. If UUID generation is unavailable, the validated
latest projection remains rendered but assessment authoring stays disabled.

On first submit, the browser seals the API target, UUID, cloned immutable
receipt and loaded snapshot/cursor, effect, verdict, and evidence selection.
The form becomes `aria-busy`; its API and decision controls plus the competing
**Execute**, **Reconnect**, **Load latest assessment**, and **Request
cancellation** actions stay disabled while that exact attempt is pending. This
prevents another UI path from discarding the sealed attempt. Submission uses
the sealed `(revision, projection_hash)` cursor with
`POST /v1/procedure-runs:assess`. If a dispatched request ends ambiguously due
to a network failure, retryable API error, or response-protocol failure, the UI
exposes **Retry exact post-run assessment** and resends only those sealed
inputs. It does not recapture changed controls or silently construct a new
command.

The response must match the submitted Execution, assessment identity, cursor,
and canonical refinement before its projection is overlaid on a clone for
display. The original receipt remains revision 0. An exact replay is labeled as
such. A successful append or replay consumes the loaded snapshot and requires
another latest read before a further assessment. A stale cursor or
changed-content identity conflict clears and hides the form, requiring a new
read and explicit assessment; neither is blindly rebased or retried.

This control appends an actor-attributed projection refinement; it does not
establish who is permitted to assess, evaluate or create Authority, attach or
admit evidence, expose full history, decide compensation, resume an Execution,
or dispatch an Action. The current Node contract suite passed all 60 tests,
including the exact authoring request, deterministic UUIDv7 shape, pending-state
action blocking/`aria-busy` contract, preservation of controls owned by another
in-flight request, and fail-closed invalid-input cases before dispatch. A
2026-08-06 real-browser smoke used the persistent local PostgreSQL,
API, Inspector UI, and process fixture for Execution
`019fd5ac-5c47-7893-bd91-a578fb175caa`. The browser appended revision 1. An
offline POST then failed with `net::ERR_INTERNET_DISCONNECTED` while UUID
`019fd5b1-b69e-7877-9ef8-5889a5d4566d` and the disabled decision/API controls
remained sealed; one online **Retry exact** POST returned HTTP 200 and recorded
revision 2. After an external revision 3 and a new latest read, one stale
browser POST returned HTTP 409 and the form disappeared. The captured request
sequence contained the failed POST, one retry POST 200, the latest GET, and one
stale POST 409, with no automatic rebase or second POST. This is software-only
interaction evidence, not accessibility, cross-browser, hardware, physical,
authorization, or safety proof.

Below the live form, the preserved static compatibility explanation reads the
checked-in exact JSON receipt emitted by the `engram-skill` two-robot demo at
source commit `770e1ea1e00b4607cc16954d352f0680823c36f2`. It shows:

- one `put_away_personal_item@7` semantic procedure and source hash;
- compatible Robot A and Robot B manifests with distinct local skill bindings
  and binding hashes;
- portable preconditions, constraints, validity, Memory/Authority guards,
  checkpoints, and recovery;
- exact empty omitted-slot arrays and the fact that source episode references
  are not serialized in `BoundProcedure`; and
- a separate reduced-manifest failure example with the exact typed
  incompatibility reasons.

The transfer and live-run banners are intentionally explicit: controller gains,
joint trajectories, calibration, and actuator commands stay robot-local. A
successful binding is not itself an execution or Outcome. The live path accepts
the default deterministic two-profile simulator and the fixed
`OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT` bundled software fixture at
`engram-sim/process-fixture@v4`, rendering the exact adapter identity returned
by the server. A cancelled v4 receipt may preserve one contiguous attempted
prefix before its effect-free `CANCELLED` suffix, or place the cancellation
boundary after every binding was attempted. The UI requires the Outcome effects
to exactly deduplicate that prefix, requires ordered evidence only for prefix
steps that emitted observed effects, and requires the exact safe-stop evidence
last before displaying **SAFE STOP VERIFIED** and the
reported-prefix / achieved-before-safe-stop boundary. This boundary does not
order cancellation intent against in-flight effects: cancellation intent may
predate effects reported before safe stop. The Outcome also
renders exact synthetic fixture references; the simulator may return an empty
list. In the lost-response fixture case, the
first call returns retryable reconciliation-required state, the identical retry
records the already-completed robot-local receipt with `runtime_replayed: true`,
and a later central replay retains that provenance. This proves software-fixture
receipt recovery, not physical execution. The bundled pilots remain
software-only; they do not operate a real robot, execute BehaviorTree.CPP,
dispatch a ROS action server, provide a hardware benchmark, or support a
production-safety claim.

The memory compiler view is available at
`http://127.0.0.1:4173/app/compiler/`. It sends the exact request:

```json
{
  "task_id": "UUIDv7",
  "entity_hints": ["UUIDv7"],
  "predicates": ["owned_by"],
  "world_at": "2026-08-05T12:34:56.123456789Z",
  "max_items": 12,
  "max_text_bytes": 4096,
  "formats": ["STRUCTURED", "PLANNER_TEXT", "BEHAVIOR_TREE_BLACKBOARD"]
}
```

to `POST /v1/memory:compile`. One native `CompiledMemory` response is rendered
as tied structured, grounded-text, and behavior-tree-blackboard views with its
exact snapshot/version/expiry receipt, citations, validity/actionability/
Authority masks, omissions, conflicts, unknowns, and recommended verification.
`DISPUTED`, `UNKNOWN`, stale, superseded, redacted, or non-current memory is
never presented as actionable, even if a malformed backend mask says otherwise.
Open `http://127.0.0.1:4173/app/compiler/?fixture=1` for the deterministic
desktop/mobile fixture without an API. The pure response currently does not
echo tenant, site, or principal scope, so the Inspector shows the submitted
HTTP scope separately and does not invent those fields.

All sequence and nanosecond values stay as decimal strings. An event evidence
reference can select its exact start time, but the current `EventEnvelope`
reference does not carry an MCAP relative path or authoritative MCAP log-time
mapping. Configure the relative file separately; the Inspector never invents
or rounds a locator.

This is a localhost alpha, not formal `M1-009`, `M2-009`, `M6-011`, `M8-012`,
or `M10-008` completion. Generic procedure storage/history, source-episode
linkage, full compatibility reports, calibrated risk inputs/frontier/budget
visualization, full entity/claim routes, record-time scrubbing, corrections,
evidence attachment/traversal, assessment authorization and full-history
pagination, compensation execution, type/time filters, million-event
virtualization, and performance evidence remain deferred. The browser never
invents Authority, risk, evidence, execution, or procedure lineage fields that
its source contracts did not return.
