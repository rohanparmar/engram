# Runtime contracts and ownership

## 1. Contract authority
This file fixes proposed behavior for the bounded simulation demo. Existing EMP/Event/Decision/Outcome contracts retain precedence. New mission messages are additive under `proto/engram/demo/v1/swarm.proto`, with generated Rust/Python/TypeScript consumers and existing required language conformance. Do not hand-edit generated bindings. JSON schemas in this handoff are initial boundary fixtures; compile final HTTP/worker models from reviewed canonical sources. Schema conformance does not validate physical preconditions.

Every record has an exact version, stable ID and scope/lineage where required. Server identities and privileges come from authenticated process/transport configuration, not model JSON. Trusted operator setup binds the local SIMULATED source, driver, verifier and agent-role identities. The agent may not create arbitrary trusted sensors or mint execution authority. No Homewalk registration is needed for a separately declared simulation source.

## 2. Data families
| Family | Authoritative owner | Required meaning |
|---|---|---|
| ScenePackage | Engram asset importer | Hashes of cached splat/mesh/probe/collider/nav/CAD-support assets; declared source kind, units/axes, transform, admissible work zones and provenance |
| DesignManifest | CAD owner, frozen by operator | STEP/GLB/BOM/mates, design hash, fixed final requirements, parts inventory and tolerance profile |
| Mission | Mission transaction owner | Scope/run, goal/design/scene hashes, plan and policy revision, phase, accepted requirement denominator, event cursor |
| Task | Mission transaction owner | Purpose, CAD elements, prerequisites, skill/binding, required resources, expected observations/effects, state, revision, assigned worker/fence, progress and verification |
| RobotManifest | Canonical skill/robot owner | Actual capabilities, bound controllers, payload/reach, sensors, docking/pack/module compatibility; revision/hash |
| RobotObservation | Registered simulator sensor source | Run/epoch/tick, sensor/model identity, receipt/evidence refs, declared age/noise/uncertainty; measured pose/load/voltage/current/health indicators |
| Assignment/ResourceLease | Mission owner/gateway | Task owner and robot control owner kept distinct; generation, server deadline, current policy epoch, resources and safe boundary |
| WorkerIntent | Agent tool API | A narrow proposal with exact expected aggregate revisions and idempotency key; no authority, current physical state or success flags supplied by agent |
| SkillCommand | Execution owner | Stable execution ID, Decision, binding, scene/run/robot/boot, fence, approved arguments, bounds, reservations and lease |
| AdapterReport | MuJoCo adapter | Accepted/started/checkpoint/stop/unknown terminal facts, original execution identity and source observations; not canonical task success |
| VerificationResult | Operational verifier | VERIFIED/FAILED/UNKNOWN, exact predicate/profile and observed evidence with revision; binds accepted execution and goal |
| Handoff | Mission owner | Old/new task owner, fences, achieved/pending/unknown effects, custody, transfer pad and acknowledgments |
| ServiceJob | Mission owner + physical observations | Trigger, recipient/service worker, parts/packs, staged procedure, postchecks and return-to-service or retirement |
| RunCheckpoint | Runtime coordinator | Durable database/command/physics cut, full state and hashes, source/run/epoch/config identities; no old lease reuse |
| PresentationSnapshot | Read projection | Scoped display state, ordered cursor, simulated timestamp, live/recorded mode, body/agent/call counts, no hidden evaluator data for agents |

## 3. States
Mission: CREATED -> PLANNING -> READY -> RUNNING -> VERIFYING -> COMPLETE. Any live state can become PAUSED, RECOVERING, BLOCKED or FAILED. COMPLETE can be disputed by later evidence with an append-only correction; never delete the original result. A task cannot make a parent COMPLETE by assertion.

Task: BLOCKED -> READY -> RESERVED -> RUNNING -> VERIFYING -> VERIFIED. Failures go to NEEDS_REPLAN/FAILED/OUTCOME_UNKNOWN; safe cancellation is a separate result. Handoff sets TRANSFERRING while in-flight work is reconciled. A retry of the same effect retains execution ID; a genuinely new recovery attempt has a new attempt ID referencing the earlier one.

Worker lifecycle: ACTIVE -> DERATED -> SERVICE_REQUIRED -> SERVICING -> REQUALIFYING -> ACTIVE/DERATED, or RETIRED. Emergency HOLD can interrupt any active control state. RETIRED never reenters service by an agent toggle. A replacement worker has its own ID/history.

## 4. Coordinates and time
Canonical simulation scene: meters, right-handed, +Z up. Pose wire = position xyz + quaternion xyzw. MuJoCo uses wxyz at the binding boundary; convert there. Three.js presentation uses +Y up: a default rotation maps scene `(x,y,z)` to view `(x,z,-y)`. Store this as a named `T_view_from_scene`, never scatter per-object axis swaps. Test a known triad, a translated/rotated robot, scene collider, CAD anchor, sensor ray and an attached battery. Imported provider axes and scale are separate explicit transforms; no implicit 180-degree splat fix.

SIM time = run_id, epoch, tick, dt numerator/denominator. Lease expiry = gateway/server monotonic clock + boot generation, with persisted duration and invalidation on reboot. UTC is logging/audit time, not a substitute for simulation ticks or monotonic expiry. Browser interpolation does not advance simulation time. Pausing or seeking replay never extends live capabilities.

## 5. Public local API to implement
Base `/v0/swarm`. All routes are NEW except linked existing evidence/Inspector reads. Binding is loopback only by default. Serve static UI and API same-origin, validate Host/Origin/CSRF, use a local session established by the trusted launcher. Browser credentials are short-lived, never model-readable. Existing API bindings and Homewalk headers remain unchanged.

| Operation | Purpose / request | Result / rejection |
|---|---|---|
| `GET /capabilities` | Discover exact supported demo/model/engine/profile versions | No implied support for untested profiles |
| `POST /scenes:import` | Operator-selected local asset manifest | Validated scene ID or typed missing/mismatched assets |
| `POST /missions` | Frozen scene/design/profile refs, idempotency key | Mission ID, revision, explicit SIMULATED mode |
| `GET /missions/{id}/context` | Task/worker scope, after-cursor, token/item budgets | Current accepted goal, relevant tasks/resources/observations and source refs |
| `POST /missions/{id}/plans:propose` | Typed DAG and plan intent; expected design/plan revisions | Validated candidate or exact structural/feasibility errors |
| `POST /missions/{id}/plans/{plan}:accept` | Operator goal change, or authorized same-goal sequencing | Accepted revision; agents cannot lower final requirements |
| `POST /missions/{id}/assignments:request` | Task + worker + expected task/robot revisions | Lease/reservation or busy/energy/capability/stale denial |
| `POST /missions/{id}/skills:request` | Typed skill args, task/assignment refs | Decision + durable execution ID; never synchronous fabricated success |
| `POST /missions/{id}/handoffs:request` | From/to worker, task, checkpoint, pad | Transfer state; commit only after safe checkpoint and custody proof |
| `POST /missions/{id}/service:request` | Worker, diagnostic refs, requested service | Service job, feasibility reasons and reservations |
| `POST /missions/{id}/verifications:request` | Execution/requirement/evidence refs | Verifier job; request has no `passed` field |
| `POST /missions/{id}/executions/{eid}:cancel` | Stable cancellation ID + reason | Stop requested; stopped only after observation |
| `GET /missions/{id}/events` | Bounded replay after cursor | Durable mission history; latest cursor |
| `GET /missions/{id}/stream` | SSE/WS presentation feed | Snapshot then bounded deltas; gap -> resnapshot |
| `POST /missions/{id}:pause` / `:resume` | Trusted operator | No hidden reset; current authorities refreshed |
| `POST /missions/{id}/supervisor:replace` | Trusted operator | Prior process terminated/fenced; new conversation started |
| `POST /missions/{id}/checkpoints` / `:restore` | Trusted operator and exact checkpoint | Verified checkpoint or restore reconciliation; no arbitrary qpos supplied |

Tool-facing HTTP mutations carry Idempotency-Key and expected aggregate revisions. Exact authorized retry returns the retained result; different payload under the same key gives IDEMPOTENCY_CONFLICT. A lost POST response leads to a read/reconciliation by the original key, never key replacement.

Errors: INVALID_ARGUMENT, SCOPE_DENIED, STALE_REVISION, RESOURCE_BUSY, CAPABILITY_MISMATCH, ENERGY_INFEASIBLE, HEALTH_INELIGIBLE, EVIDENCE_UNAVAILABLE, STALE_OBSERVATION, UNKNOWN_EFFECT, UNSUPPORTED_PROFILE, DEPENDENCY_FAILED, RATE_LIMITED, MODEL_UNAVAILABLE, BUDGET_EXHAUSTED. Errors have stable codes, retryability and correlation IDs without private debug text. Unknown critical fields fail closed.

## 6. Physics transport: do not launch one world per robot
One long-lived MuJoCo host owns the entire canonical scene and steps it once. Rust gateway communicates over a private Unix socket (or an explicitly configured equivalent Windows transport later, not a launch prerequisite). Frames use length-prefixed protobuf: bounded 1 MiB control frames, negotiated version, authenticated local process secret/role, sequence and request IDs. Large evidence lives in scoped content-addressed files, not inline frames.

Methods: Hello, Initialize, Observe, Execute, Cancel, Reconcile, Checkpoint, Restore, Shutdown. Only operator can Initialize/Restore/Shutdown; the agent tool role cannot. Execution carries a current signed/validated local lease, robot binding and generation. The worker has no database credential or model credential.

Existing process.v4 remains unchanged. Add a separately registered `engram-sim/mujoco-swarm-v1` adapter; translate its observations through the canonical execution/outcome owner. Do not pretend `ProcessRobot`'s one-shot fixture executable is already a concurrent world server. The transport adapter and owner interface must support multiple overlapping execution IDs with one physics clock and no independent per-robot copies of the scene.

## 7. Durable effects and handoff
1. Mission owner atomically records accepted Decision/reservation, task transition and command outbox entry.
2. Dispatcher sends the same command identity. Gateway checks current lease/fences and journals acceptance before applying controls.
3. Controller generates motion; effect evidence is committed at a durable physics checkpoint before publishing a final effect report.
4. Engram verifies evidence and appends canonical Outcome and mission projection updates together.
5. Unknown at any boundary remains UNKNOWN until the original execution reconciles. A database unique key alone is not proof of exactly-once dynamics.

Handoff is a state machine: REQUESTED -> TARGET_RESERVED -> SOURCE_CHECKPOINTED -> CUSTODY_VERIFIED -> OWNERSHIP_COMMITTED -> TARGET_RUNNING. If carrying an object, source sets it on the reserved support or participates in a verified transfer. Source old fence cannot command after commit. Concurrent source failure can leave UNKNOWN_CUSTODY; neither worker repeats the original pickup until observation resolves it. Transfer of task responsibility is not automatic physical transfer of cargo.

## 8. Restart modes
**Supervisor replacement:** kill the supervisor process; revoke its generation; retain world and database. Start a fresh provider conversation with no prior response/conversation ID, transcript, summary cache, direct DB/file access or expected solution. It receives the immutable mission goal and fresh scoped Engram tools only. Any retained lesson it uses must be retrieved and cited from Engram.

**API/coordinator restart:** physics may finish only its remaining valid bounded local skill; otherwise hold. New authority generation reconciles active execution IDs before new dispatch. Finalized work stays finalized. Renewed leases are new grants, not reused timestamps.

**Whole stack restart:** checkpoint contains selected mjSTATE_INTEGRATION plus mutable mjModel state (actuator derating, changed parameters), constraint/latch activation, energy/health, controller integrators/FSMs, asset/custody state, RNG, pending commands, report cursor and database watermark. Restore only a mutually consistent durable cut; new boot/fences invalidate old commands. No rollback behind already accepted mission outcomes. An incompatible/incomplete checkpoint refuses, rather than reinitializing a 'fresh' successful world. Numeric trajectory tolerances are frozen per engine/platform; do not claim cross-platform bit identity.

## 9. Observation and grader separation
Robot agents receive declared public sensors: odometry/localization estimate, joint/effort, proximity/ray, visible fiducial object detections, pack telemetry, dock/connector switches and diagnostic tests. Public object detection has range/FOV/occlusion and availability rules. The initial static map and CAD are legitimate inputs; hidden fault schedule, private state arrays and expected final answers are not.

This is an instrumented simulation, not a learned-vision benchmark. Rich splat imagery is presentation-only unless a separately declared vision test uses it. Agents cannot call the presentation/grader endpoints to discover hidden state. Operational verifier uses public evidence; independent evaluator can examine full simulator state only to grade results. At final acceptance the two must agree. Disagreement is a failed gate, not a reason to let the evaluator write success into ordinary memory.

## 10. Delivered context versus revocation
Revocation blocks future reads/actions and future context assembly. It cannot retroactively make an external model or human unsee a prior output. Replace provider conversation state where necessary and omit revoked material from fresh contexts; preserve restricted historical audit records under their own access policy. Never claim full erasure from merely refusing another query.
