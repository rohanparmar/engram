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
`http://127.0.0.1:4173/app/events/`, enter the local API base URL, and query a
robot and boot UUID. The current local API exposes:

- `GET /v1/events?robot_id=...&boot_id=...&mode=observed|record&event_type=...&from_ns=...&through_ns=...&page_cursor=...`
- `GET /v1/events/{event_id}`
- `GET /v1/events/{event_id}/evidence/{reference_ordinal}`
- `POST /v1/events/{event_id}/evidence/{reference_ordinal}:open-rerun`

Timeline reads require the independently entered local capability in
`X-Engram-Timeline-Capability`; evidence reads use
`X-Engram-Evidence-Capability`. An exact Event detail opened from a Claim uses
the separate `X-Engram-Memory-Capability`. All three remain only in page memory
and are never placed in a URL or local storage. The timeline renders deterministic
observed-time or record-time order over one causally closed local snapshot of
at most 64 events, exact type/time filters, fixed opaque pagination, causal
parents, trace identity, and complete-snapshot ambiguity/conflict receipts.
The returned scope value is labelled as a configuration fingerprint, never
authorization, and the page visibly reports `LOCAL DEVELOPMENT ONLY` and
`authority_evaluated: false`.

Selecting an event's evidence button sends only its canonical event UUID and
signed reference ordinal plus the evidence capability. The Inspector does not
ask the caller for an MCAP filename or timestamp and does not reconstruct
topic, time, or frame selectors in the browser. It binds the response back to
the requested event and ordinal, then renders event/reference/evidence
identity, selector profile, privacy, the signed start/end/frame selector,
server-verified content SHA-256, file size, topic, and exact message coordinates
without inventing payload sequence or message-data hashes. A newer timeline or
evidence request cannot be overwritten by a slower earlier response.

The event-linked route has mutually exclusive local-catalog and Hub-backed
modes. Local mode uses the absolute `--evidence-catalog`, required absolute
`--evidence-root`, and `ENGRAM_LOCAL_EVIDENCE_CAPABILITY`. Hub-backed mode keeps
that browser capability, requires neither local Evidence argument, and adds a
distinct server-only loopback Hub origin, Hub capability, and bounded timeout.
The Evidence request URL/header contract is unchanged: the browser calls
Inspector only and never receives the Hub capability, object locator,
bucket/key, presigned URL, or raw payload. See the
[Inspector API README](../../services/inspector-api/README.md) for exact
configuration and startup limits.

The timeline route is available only when all six
`ENGRAM_LOCAL_TIMELINE_*` values documented by the API are configured. Its
cursor fixes membership for one 15-minute lifetime and excludes later arrivals
while the current scoped boot remains inside the 64-event/4-MiB local bound.
Crossing that bound fails closed; this page is not the formal million-event
timeline. Rerun opening is available only from validated exact Event detail,
not from the local SQLite timeline.

The central exact Event route is available only when the PostgreSQL memory
adapter and `ENGRAM_LOCAL_MEMORY_CAPABILITY` are configured. From a Claim, the
browser opens this exact-mode URL:

```text
/app/events/?event_id=<canonical-uuidv7>[&evidence_ordinal=<0-through-255>]
```

The page rejects missing, duplicate, noncanonical, or out-of-range targets.
`evidence_ordinal` has no leading zero and must identify a signed reference with
a matching normalized central MCAP projection. The API request itself is
`GET /v1/events/{event_id}` with no query string; browser-only target parameters
are never forwarded to it.

An exact reference with a matching normalized projection offers “Open exact
selection in Rerun” only when the exact Event response says the local opener is
available. The browser sends only Event ID and signed ordinal, using
`X-Engram-Evidence-Capability`; the memory capability cannot authorize raw
Evidence. Hub-backed metadata mode leaves this action hidden because it has no
accepted Hub-to-local raw-artifact contract. In local mode the server passes
the opener an exact admitted Event wire and ordinal, never browser-supplied
selectors or paths, and returns no locator. Rerun is native-loopback and
ephemeral; persistence is disabled by omitting `--persist-state`. The generic
profile is a raw exact MCAP view and does not claim decoded video, depth,
point-cloud, or 3D semantics.

The current exact Event Draft envelope adds `rerun_available`. A current browser
connected to an earlier Draft server treats the missing field as unavailable;
deploy an older browser and current Hub-mode API together only if accepting that
the older UI may still render a known-failing local Rerun action.

This remains a localhost/Draft capability profile. Hub-backed mode now proves a
bounded server-side path to the durable Hub catalog, including its configured
local or presigned reader, but not production authentication/authorization,
privacy/retention Authority, decoded media, or semantic Rerun playback.

The linked memory-lineage views are available at:

- `http://127.0.0.1:4173/app/robots/`
- `http://127.0.0.1:4173/app/sync/`
- `http://127.0.0.1:4173/app/models/`
- `http://127.0.0.1:4173/app/proposals/`
- `http://127.0.0.1:4173/app/entities/`
- `http://127.0.0.1:4173/app/claims/`
- `http://127.0.0.1:4173/app/beliefs/`

The Entity, Claim, and Belief lineage pages each accept one canonical UUIDv7,
an in-memory local memory capability, and optional independent exact RFC 3339
`world_at` and `recorded_as_of` cuts. They call the matching
`GET /v1/entities/{id}`, `GET /v1/claims/{id}`, or `GET /v1/beliefs/{id}` route
with `X-Engram-Memory-Capability`. The Entity page can also call query-free
`GET /v1/entities` to render the deterministic bounded registry and open one
exact Entity. Capabilities are password inputs, remain only in page memory, and
are never placed in URLs or local storage.

Models and Proposals are separate query-free exact Event views. Each accepts a
model-run Event UUID and the in-memory local memory capability, then calls
`GET /v1/model-proposals/{model_run_event_id}` with
`X-Engram-Memory-Capability`; they do not accept bitemporal cuts. The optional
evidence capability is separate and is used only when the operator opens a
verified exact Evidence reference.

The Robot registry is a query-free list view rather than a bitemporal Entity
lookup. It renders each active immutable manifest version and activation
generation, sensor/effector/skill/frame/privacy/model/network/safety facts, and
the explicit absence of defined offline-capability and canonical-signature
semantics. It never upgrades declared hashes or a present signature assertion
to verified integrity. Every capability and network value is labelled as a
retained declaration rather than runtime availability or connectivity.

Each active card can lazily load one robot's bounded retained version history
into a single shared panel. Activated versions are ordered by generation,
never-activated versions remain visibly distinct, and the active marker is
explicitly `ACTIVE AT READ`. Adjacent compatibility classifications are
recomputed by the server's current Draft classifier; the UI labels them as
classification-only and not activation approval, a recorded historical
decision, Authority, or physical proof. The panel is a bounded safe summary
and explicitly names omitted software, detailed limits, procedure, transform,
and secret byte fields. It has no activation or approval controls. Capability
transport is restricted to literal loopback hosts; changing scope cancels and
clears both reads, and older overlapping registry or history responses cannot
replace the latest result. Protobuf `uint64` values remain exact decimal
strings in the browser contract.

The Model trace and Proposal Inspector are two presentations of the same exact
query-free Draft read:

```text
GET /v1/model-proposals/{model_run_event_id}
X-Engram-Memory-Capability: <local capability>
```

The Models view is deliberately a run trace, not a model-registry or live-health
claim. It shows the exact model and projector artifacts, input hash, serving
runtime, calibration domain, prompt template and hash, Event/output schema
versions and schema hash, sampling parameters, token/media usage, latency,
direct provider cost in micro-US dollars, cache status, safety-filter receipt,
policy epoch/digest, and immutable Event identity. The Proposals view renders
the model output separately, including its initial confidence, explicit empty
alternatives under the current at-most-one-Claim profile, full-frame evidence region,
and the signed source Event/Evidence window.

Both views fail closed unless the response says `model_output_kind: PROPOSAL`,
`belief_status: NOT_A_BELIEF`, and
`direct_belief_materialization_allowed: false`. An in-domain run with candidate
output explicitly says that Claim materialization is not independently verified
by this Event read view; an empty output reports no candidate Claims. A
quarantine remains inspectable model output but is labelled
`QUARANTINED_NO_CLAIM`. Neither page asserts that a
Belief exists. “Open exact source Evidence” includes the signed ordinal, while
the reference-only “Open signed Evidence reference” opens only the canonical
source Event because the existing Event view rejects an unavailable ordinal.
The model region remains visible in the Proposal page and is not silently
promoted into a decoded media or spatial-semantics claim.

The Sync Inspector is a query-free fleet read over `GET /v2/sync`. It renders
bounded persisted Hub heads, exact session/cursor facts, durable Event-result
counts, and the Evidence ticket/observation/durability lifecycle. The v1 route
remains available for clients that require the draft-v1 persisted-Hub-facts
shape. For the exact active session v2 can also render a persisted Edge heartbeat or explicit clean
Goodbye with separate source-observed and Hub-recorded times, authenticated
transport provenance, exact Event/Evidence backlog counts and bytes, available
disk bytes, the complete Edge-owned degraded mode/reasons/envelope, and bounded
artifact-version declarations labelled `DECLARED_ASSERTION`.

`ONLINE` means only that the selected retained lifecycle fact is a heartbeat;
`OFFLINE` means only that it is an explicit Goodbye. Missing observations,
abrupt transport loss, and ambiguous multi-boot robot summaries remain
`UNKNOWN`. A head update remains only a head update, never a heartbeat or
last-seen signal, and elapsed time never changes these source facts. The current
reconnect daemon does not open an idle stream solely to emit a heartbeat, so
this is sync-session lifecycle evidence rather than continuous presence.
Retry and Pause remain visible but disabled; the page has no mutation handler
and explains that an authorized, append-only audited control endpoint does not
yet exist. Changing the API base or in-memory capability clears the prior
result, and an older overlapping response cannot replace the latest scoped
projection.

When one boot has rejected or quarantined Event results, the page can lazily
read
`GET /v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors`. The capability
remains in the request header. The response groups only the latest 64 persisted
error results by the six stable Event admission reason codes, reports how many
results were included, and says when older errors exist. It exposes no Event,
message, or batch identity, wire digest, payload, path, token, actor, or private
message. Counts are explicitly recent-window counts rather than lifetime
totals; timestamps are Hub persistence times rather than liveness evidence.
Selecting another boot, changing scope, or reloading the fleet invalidates the
older drill-down request. This explanation remains observational and does not
make Retry or Pause safe or authorized.

The pages share one validated rendering contract while keeping their focus
distinct:

- **Entity** renders the current names and status, privacy and purpose scope
  separately, aliases, unresolved identity hypotheses and probabilities,
  hypothesis evidence, merge/split history, Claims, Belief, conflicts, and
  corrections. Each returned hypothesis links to the existing identity-review
  workflow. Under a record cut the API marks its mutable projection header
  unevaluated and redacts it; the UI must preserve that source gap rather than
  substitute the current row.
- **Claim** renders the immutable typed assertion, half-open world validity,
  record time, source Event, proposer, confidence, scope/privacy, versions, all
  Claim Edges, affected Beliefs, exact Evidence references, and preserved
  correction history.
- **Belief** answers “Why does Engram believe this?” with the current segment,
  explicit absence of a selection, every alternative, probability, versions,
  current normalized Claim/Edge lineage, Evidence roots, ordered history,
  validator/change reasons, conflicts, and correction propagation.

Belief Claim IDs link to Claim pages. Claim source Events open the exact
central admitted Event detail. An optional verified Evidence ordinal focuses
only that signed reference; references without an exact normalized MCAP
projection remain visible but are not rendered as evidence actions. A matching
central projection permits the page to offer an Evidence action; it does not
prove that the separately configured local catalog can open the segment. The
action calls the existing exact
`GET /v1/events/{event_id}/evidence/{reference_ordinal}` route with
`X-Engram-Evidence-Capability`; an Event without a verified Evidence tuple is
not presented as evidence.

The current private event-plus-ordinal Evidence route is not the product
specification's accepted `GET /v1/evidence/{id}` resource. Exact Event detail
shows causal-parent IDs but does not yet make them navigable, and this UI slice
does not add graph-wide cycle proof.

World and record scrubbers use the exact strings returned in history. The world
axis comes from `evaluated_at`; the record axis comes from the distinct
database `recorded_at` under basis
`DATABASE_PRE_COMMIT_RECORDER_STAMP`. Applying one changes only its own query
field. Browser `Date` parsing and `computed_at` substitution are deliberately
avoided so nanoseconds and the two temporal meanings are not collapsed.

The renderer validates the complete envelope before replacing the result.
`DISPUTED` must have no selected value and at least two visible alternatives;
malformed exact times, UUIDv7s, scopes, lineage, conflicts, and result shapes
fail closed. A newer request supersedes any slower previous response. Returned
text is escaped, status/result regions announce updates, and the three semantic
pages share labelled controls and keyboard-reachable native elements.

This remains a dependency-free localhost Draft, not the final Next.js and
TypeScript Inspector. Static accessibility and Node contract checks plus one
live installed-Chrome Belief-page desktop/mobile/scrubber inspection are not
all-route browser automation, screen-reader, axe, declared WCAG-level,
cross-browser, performance, live PostgreSQL, Authority, or release proof.
Decoded/semantic Rerun media, browser embedding/deep links, long-history
virtualization, and the accepted public API remain future work.

The exact Event mode has Node/static DOM contract coverage, including hiding
Rerun when the backend exposes metadata only, but it is not included in the
three-page M2-009 Python accessibility contract or the earlier live Chrome
inspection. The current Inspector process acceptance uses a strict loopback
Hub-shaped server; a single attended browser plus real Inspector, real Hub,
fresh PostgreSQL, and presigned object-store run remains future evidence.

The Entity route is currently an `owned_by` / `OWNED_BY_V1` explanation, not a
general current/historical properties or location view. Entity-level privacy
class is not returned by the current database contract and is shown as a source
gap rather than inferred from related Claim or Belief records.
Because mutable Entity projection fields have no append-only record history,
`projection_record_time_evaluated: false` accompanies their redaction whenever
`recorded_as_of` is present. This does not claim a historical Entity status,
name, scope, privacy, or alias reconstruction.

The identity-review workflow is available at
`http://127.0.0.1:4173/app/identity/`. It consumes the bounded Draft routes:

- GET `/v1/identity-hypotheses/{id}`;
- POST `/v1/identity-hypotheses/{id}:review`; and
- POST `/v1/entity-merges/{id}:reverse`.

All three use `X-Engram-Identity-Capability`, retained only in page memory and
never placed in a URL or local storage. The browser renders the immutable
hypothesis, observed Entity and Event, every known candidate plus `NEW_ENTITY`,
probabilities, Evidence segment IDs, explicit human resolution, merge/split
lineage, and the exact returned receipt. It never preselects a candidate.

Review requires caller-supplied UUIDv7 identities for the resolution and its
already-admitted Event, plus a bounded reason. `REMAIN_UNRESOLVED` and
`CONFIRM_NEW_ENTITY` send no candidate identity. `MERGE_EXISTING_ENTITY` sends
exactly the operator-chosen `candidate_entity_id`; the server owns membership
and probability verification. Reversal is offered only when the response binds
an unreversed `HUMAN` merge to the current resolution. The browser then sends
only the caller-supplied split UUIDv7 and already-admitted compensation Event
UUIDv7. `AUTOMATIC` merges remain visible but are not exposed through the human
reversal control; their compensating split history remains visible as well.
Review controls remain disabled until a current unresolved case without any
resolution or merge history has loaded.

The renderer requires contract `engram.identity-review/draft-v1`, access
profile `engram.local-identity-capability/v1`, and
`authority_evaluated: false`. It fails closed on malformed probability mass,
candidate/outcome pairings, merge provenance, compensation, receipts, UUIDs,
times, and hostile text. This local capability is Interface admission, not
human authentication or production Authority.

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
- `GET /v1/procedure-runs/{execution_id}/assessment-workspace` through **Load
  assessment workspace**, with the local Draft capability after an immutable
  terminal receipt is available; and
- `GET /v1/procedure-runs/{execution_id}/projection` through the read-only
  **Legacy latest projection** compatibility action, with that same capability.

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
their status.

The operator enters the exact terminal Execution and the private local Draft
capability, then chooses **Load assessment workspace**. The capability travels
only in `X-Engram-Assessment-Capability`; the password input is not rendered as
Authority. The browser validates and renders:

- the exact immutable terminal receipt at revision 0 and the current projection
  at one fixed snapshot cursor;
- a visible **DRAFT LOCAL CAPABILITY / NOT AUTHORITY** boundary and append gate,
  including actor, Draft policy/configuration hashes, expiry, and
  `authority_evaluated: false`;
- immutable assessment history newest first, with at most 25 rows per page and
  an opaque next-older-page cursor; and
- a `RECEIPT_ONLY` catalog of revision-0 evidence references, receipt origins,
  and later reuse counts through that snapshot.

Each history page must preserve the terminal receipt, snapshot, append gate,
and catalog. Rows must form one contiguous projection-hash chain within and
across pages, without duplicate revisions. Concurrent appends after page one
do not leak into its fixed pagination sequence; reload the workspace to observe
a new head. A recorded access receipt is validated against its assessment and
shown with its receipt hash. A null receipt renders as
`LEGACY_MISSING`: actor attribution remains, but the historical Draft admission
cannot be reconstructed. The separate **Legacy latest projection** action is a
compatibility read only and never unlocks history or authoring.

After a workspace succeeds, the browser exposes one bounded **POST-RUN
ASSESSMENT / DRAFT RFC** form. It generates a read-only caller UUIDv7 from the
current millisecond plus secure browser randomness. The operator may select
exactly one existing effect, one `ACHIEVED`, `NOT_ACHIEVED`, or `UNKNOWN` later
verdict, and one or more checkboxes populated only from the `RECEIPT_ONLY`
catalog. The browser derives the required later reason code, canonicalizes the
selected references into revision-0 first-seen order, and submits the exact
workspace gate hash. It accepts no reason-code or evidence-reference free text.
If UUID generation is unavailable or revision 0 contains no reference, the
validated workspace remains rendered but assessment authoring stays disabled.

On first submit, the browser seals the API target, capability, UUID, cloned
immutable receipt, loaded snapshot/cursor, gate hash, effect, verdict, and
evidence selection. The form becomes `aria-busy`; its inputs and the competing
**Execute**, **Reconnect**, **Load assessment workspace**, **Legacy latest
projection**, and **Request cancellation** actions stay disabled while that
exact attempt is pending. An ambiguous dispatched network, retryable API, or
response-protocol failure exposes **Retry exact post-run assessment** and
resends only those sealed inputs.

The response must match the submitted Execution, assessment identity, cursor,
canonical refinement, and gate-bound access receipt. A new append must include
its access receipt. An exact replay is labeled separately and may carry a null
receipt only for a legacy assessment. Replay returns the original immutable
assessment/receipt while the separate `latest` envelope must identify the
actual current head. A successful append or replay consumes the loaded
workspace and requires another workspace load before a further assessment.
`ENGRAM_ASSESSMENT_GATE_STALE`, `ENGRAM_PROJECTION_STALE`, and changed-content
identity conflict clear authoring state and require a new workspace plus an
explicit decision; none is blindly rebased or retried.

This bounded private Draft control appends an actor-attributed projection
refinement. It does not establish accepted Authority, admit or retrieve
evidence, prove a physical effect, decide compensation, resume an Execution, or
dispatch an Action. Its contract and browser tests are software-only evidence,
not accessibility, cross-browser, hardware, physical, authorization, or safety
proof.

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

All sequence and nanosecond values stay as decimal strings. The Inspector sends
only event identity and signed reference ordinal; the server-owned local
catalog supplies the stable MCAP locator and expected digest. The UI neither
accepts nor invents a relative file, URL, topic, timestamp, or frame selector.

This is a localhost alpha, not formal `M1-009`, `M2-009`, `M6-011`, `M8-012`,
or `M10-008` completion. Generic procedure storage/history, source-episode
linkage, full compatibility reports, calibrated risk inputs/frontier/budget
visualization, full entity/claim routes, record-time scrubbing, corrections,
evidence attachment/traversal, accepted assessment Authority and history
retention/export, compensation execution, million-event virtualization, and
performance evidence remain deferred. The browser never
invents Authority, risk, evidence, execution, or procedure lineage fields that
its source contracts did not return.
