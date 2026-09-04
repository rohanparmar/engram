# Engram + Homewalk: persistent-memory demo implementation specification

**Planning baseline:** 5 September 2026. **Status:** proposed implementation, not shipped functionality.

| Repository | Inspected default-branch commit | Commit date |
|---|---|---|
| `rohanparmar/engram` | `86278a18dcb6c4f1537eed77cb47c3c91670dc28` | 22 August 2026 |
| `rohanparmar/Homewalk` | `fceb11b0879f276d4a7094dfaada74a9c7df1810` | 25 August 2026 |

This is a source-and-contract inspection of those heads, not an execution audit. No repository build, test, physical-device run, reconstruction or benchmark was run in preparing this specification. Unmerged branches and local working trees are outside the baseline. Before implementation, reconcile intervening changes and open work under C-01. Sources and exact inspected paths are listed in `SOURCE_AUDIT.md`.

## 1. Target and boundary

Deliver one continuous, observable product demonstration:

> Teach objects and relationships during a real phone walkthrough. Persist them in Engram. Start a genuinely new planner session. Perform a task in a simulator derived from that home. Change the environment without secretly updating memory. Observe a failure, recover using a newly generated bounded strategy, retain the verified experience, and show a later session retrieving it. Bind the same semantic procedure to a compatible second simulated robot. Measure the result against reasonable memory baselines.

The target is **captured-home input + real-model reasoning/perception + simulated robot execution**. It is not a physical-robot demonstration, autonomous training of motor-control model weights, or a production authorization release. Physical deployment is a separate approval and integration program.

The demo must not collapse into either a 3D viewer with a question-answering overlay or a scripted fixture that was destined to succeed. Its product claim is that retained, grounded experience can improve subsequent robot task behavior.

### Ownership remains unchanged

| Component | Owner | Required boundary |
|---|---|---|
| Phone capture, `.homewalk`, teaching markers, review UX | Homewalk | Preserve source evidence and consent; emit proposals/review receipts. |
| Reconstruction, metric qualification, OpenUSD/GLB, collision and navigation | Homewalk | Geometry is not semantic truth; visual geometry is not collision geometry. |
| Public-protocol bridge and candidate mappings | Homewalk producer / Engram receiver | No direct Engram SQL or private belief/projection imports. |
| Durable Events, evidence references, entities, Claims, Beliefs, memory queries and compilation | Engram | Existing canonical stores and invariants remain authoritative. |
| Episodes and reusable procedures | Engram | Build on existing execution history, commitments, procedure tables and Skill IR. |
| Task planner and simulator orchestration | Homewalk | Use scoped Engram APIs; no hidden truth or direct unapproved effects. |
| Decisions, current-authority checks, verified Outcomes | Engram | Retrieval and model output are not authorization. |
| Simulator dynamics and independent scoring | Homewalk | Private state is inaccessible to planner, perception, bridge and Engram. |
| Product cockpit | Homewalk Studio + Engram Inspector | Studio owns the scene; Inspector owns canonical memory explanations. |

This follows Homewalk HWD-001 and the existing repository layouts. Do not create a third repo or replace the foundations to deliver the demo. [S3, S5, S11]

## 2. What the current code does—and does not establish

| Area | Inspected evidence | Implementation implication |
|---|---|---|
| Engram end-to-end MVP | `README.md` documents Event → Claim → Belief → Memory → Decision → Execution → Outcome using synthetic data and deterministic software robots. Its recorded VLM trace remains PROPOSED and does not produce a Belief. | Reuse the chain. Replace its demo inputs and connect validated observations to it; do not call the recorded trace live perception. |
| Engram actual ingress/evidence | `services/hub/README.md` describes exact-wire append, a runnable local Hub, durable MCAP catalog and a transactional model-proposal store. | Extend this code. Do not build an unrelated evidence upload/database service. The `just dev` placeholders are not the actual product runtime. |
| World projection | `StarterProfile` in `crates/engram-state/src/starter.rs` contains only `OwnedByV1`. The older projector is also ownership-specific. | Add explicit location, usual-storage and relevant spatial/state profiles. Generic query filters alone do not create these semantics. |
| Query | `StructuredMemoryQuery` already includes scope, entity/predicate filters, temporal cuts and unresolved/disputed options. | Extend projection and compiler outputs; retain the existing scoped query model. |
| Identity | Inspector API documents candidate review and reversible human merges. | Reuse the resolution semantics rather than add label-based identity or irreversible merges. |
| Execution | `engram-execution` already models Steps, Recovery, Checkpoints, Postconditions, cancellation, unknown effects and receipts. | Project episodes from these records; do not invent another authoritative execution ledger. |
| Adapter | The local procedure runtime only accepts the bundled process fixture under exact identity/path/version rules. | Introduce a separately versioned simulator adapter. Do not relax the fixture allowlist or point it at an arbitrary program. |
| Procedure | `Procedure` already has preconditions, slots, checkpoints, `failure_recovery`, embodiment requirements and validity conditions. Database migrations already include procedures and demonstrations. | Implement durable registry/application behavior using these structures. Persisting a field is not evidence of autonomous learning. |
| Homewalk capture | The app contains sensor/lifecycle/clock/MCAP, consent/room, health and guidance work. Documentation carefully distinguishes native compilation/synthetic checks from actual device evidence. | Finish the shipping composition and verify it on the intended phone. Do not rebuild the capture core or assume device readiness from the ledger. |
| Homewalk teaching | The ledger has TODO entries for object teaching, ownership/usual-location/procedure UX and review/export. Marker contracts already include the relevant kinds. | Finish the interfaces against existing marker/evidence contracts. Inspect each task before deciding whether to complete or extend existing code. |
| Homewalk acceptance drift | HW05-009/010 remain TODO in the checked ledger; guidance source and merged wave-40 work exist. | Track source-present, exercised, and formally accepted as separate states. No blanket percentage-complete estimate is justified. |
| Homewalk bridge/planner | The inspected directories `services/engram-bridge` and `python/homewalk_planner` contain only README files. | These are real new implementations, not configuration changes. |
| Canonical future scope | HW14–HW17 already specify bridge, simulator, governed planning and day-two scenarios. `tools/task_runner.py` still reports no registered product demo. | Implement bounded vertical slices and then register real targets; retain canonical task acceptance requirements. |

Sources: S1–S16. No absence claim here is inferred merely from a task marked TODO.

## 3. Non-negotiable design decisions

### 3.1 Keep the three kinds of memory distinct

**World memory** answers what was observed, where and when, what is currently believed, who owns an object, and where it normally belongs. **Experience memory** records attempts, failures, corrections, achieved effects and unfinished work. **Procedural memory** contains versioned strategies and references to robot-local skills, with prerequisites and validation evidence.

A world observation, a personal preference and a policy authorization are different records. “This mug belongs in the cupboard” is not evidence that the mug is currently there. “This is my mug” is not permission for every robot to move it.

### 3.2 Preserve the existing trust path

```
Captured evidence + source Event
        ↓
Typed model/human-report candidate
        ↓
Identity resolution + review + applicable validators
        ↓
Immutable canonical Claim and validation lineage
        ↓
Deterministic Belief projection
        ↓
Scoped task memory
        ↓
Proposed action → current authorization → dispatch
        ↓
Observed effects → verified Outcome → episode/experience
```

A model cannot write Beliefs, declare a successful effect, activate a robot policy, or grant authority. A human review is itself an attributed source event, not a reason to bypass type, evidence, scope or conflict handling.

### 3.3 Do not confuse persistence with a long prompt

`reset-agent` must create a new conversation and clear planner scratch state. It must not reuse a provider conversation handle, cached solution prompt, previous model continuation or private scenario file. Retained task information must come from a logged Engram query/compiled memory request or the explicitly defined baseline memory interface.

There are two restart tests: planner-only cold start, and a complete service restart retaining the owned durable state. Unfinished work survives as a commitment and execution state; it does not survive as a still-valid authorization.

### 3.4 A failure can produce reusable experience without training new motor weights

The first learned unit is a **bounded task strategy**, for example: inspect an alternate entrance and approach a reachable storage surface when the normal route is obstructed. The planner composes permitted existing primitives from current observations. Engram stores the candidate, its applicability, its validation history and the resulting episode.

This is different from changing a VLA or controller's weights. No ARC benchmark, model marketing name or general reasoning score is an acceptance substitute for this loop. The existing deterministic `alternative_grasp` fixture remains useful as a regression test but cannot establish learned recovery.

### 3.5 Keep the locked reconstruction path

Use the existing LiDAR-first reference profile and the locked LingBot-Map source/runtime boundary. Learned reconstruction stays relative until metric qualification passes against ARKit/LiDAR/RoomPlan. OpenUSD stays canonical; GLB stays a preview; Habitat stays the reference simulator. [S3]

Use a small qualified portion of the real home for the first complete demonstration: two connected areas, two potential routes, a support surface and an accessible storage target. An open cupboard or accessible shelf avoids making articulated-door manipulation the critical dependency. A manually authored movable-object proxy is acceptable only with an explicit asset/provenance label; it is not automatic reconstruction of a physically validated grasp model.

### 3.6 Keep geometry, dynamic truth and observations separate

The planner may use the same permitted static map in all evaluation arms. It must not read current private object transforms, privileged semantic segmentation IDs, scenario solutions or intervention schedules. Day-two movements happen in the simulator/evaluator state only. The robot discovers them through its normal observation pipeline.

Do not hand the planner an updated scene file containing the answer. Do not let a scene viewer, debug endpoint, error message or shared filesystem become a side channel.

### 3.7 Demonstrate the actual simulator abstraction honestly

A rendered simulator with bounded pick/place primitives is stronger than the current deterministic process fixture, but it is still simulated execution. If a grasp uses a reach/contact-checked attachment model rather than realistic gripper contact dynamics, disclose that. Require sensors and postcondition checks either way. Never call a teleport-to-known-ground-truth operation a successful manipulation demo.

### 3.8 Use the existing stores before adding tables

Engram already has canonical Events, Claims, Beliefs, execution/Outcome data, procedures, demonstrations and commitments. Add an import reconciliation journal, external-identity mappings, episode views, procedure validation/activation history and missing indexes only after inspecting the current schema. Allocate new migration numbers at implementation time; do not edit accepted historical migrations or guess that schema version 7 is the database's newest migration everywhere.

### 3.9 Maintain explicit modes

| Mode | Required evidence | Allowed claim |
|---|---|---|
| `fixture-ci` | Checked-in inputs and deterministic model responses | Contract/regression behavior only. |
| `captured-replay` | Verified real phone recording; explicitly recorded or real perception mode | Reproducibility of the disclosed captured pipeline. |
| `captured-live-model-sim` | Real capture, actual pinned model execution, qualified scene and simulator execution | The target product demonstration. |
| `physical-robot` | Not implemented by this campaign | No readiness claim. |

A failed live-model setup must not silently fall back to recorded responses. Missing GPU, model artifact, device consent or calibrated geometry means BLOCKED/NOT_RUN.

### 3.10 Make capability gates separate from empirical claims

A correct implementation can still fail to beat the summary baseline. That is an experimental result, not a reason to alter evaluation seeds or silently change the success metric. The final report must distinguish “pipeline works,” “this scenario works,” and “measured memory advantage.”

## 4. Exact Engram change sets

`DEMO_TASKS.jsonl` contains file-level proposed additions, dependencies and acceptance for every task below. Existing files/directories are distinguished from proposed paths; proposed names do not assert those files already exist.

| Tasks | Change | Existing seam to extend | Required result |
|---|---|---|---|
| E-01 | Persistent demo profile | `scripts/`, `justfile`, local Hub/Inspector runtime | Up/down/restart retain named state; reset is explicit. |
| E-02–E-05 | Source admission, reviewed import and identity mapping | `services/hub/src/append.rs`, `src/proposals/postgres.rs`, identity workflow, validators | A real reviewed Homewalk capture becomes canonical evidence-backed memory through supported interfaces. |
| E-06–E-08 | World projection, temporal reads and task compilation | `engram-state`, `engram-query`, `engram-compiler`, Inspector memory service | Observed location, normal location, time, conflict and freshness are usable outside the ownership fixture. |
| E-09 | Episode and commitment views | Existing execution/Event/Outcome/commitment storage | A cold-start planner can retrieve what failed, what succeeded, and what remains unfinished. |
| E-10–E-12 | Durable procedure registry, applicability and recovery lifecycle | `engram-skill`, existing procedure tables and compiler | A newly generated strategy can be validated, retrieved, invalidated and bound without copying motor commands. |
| E-13–E-14 | Explicit Homewalk runtime adapter and observation verification | `engram-execution`, `procedure_runtime.rs`, `actions.rs` | Real simulation effects use durable execution identity, fresh authorization and evidence-based postconditions. |
| E-15–E-16 | Narrow SDK/CLI and Inspector | `sdk/`, `engram-cli`, `ui/inspector` | Homewalk integrates without private imports/SQL; users can inspect arbitrary entities and episodes. |
| E-17 | Revocation and deletion propagation | Hub, query/compiler and existing lifecycle mechanisms | A revoked memory cannot survive through a cached context, summary, procedure or evidence link. |

### World-memory semantics

C-03 freezes final public predicate names and value types against the canonical contracts. The required logical relations are:

- **`owned_by(object, person)`**: supported by the appropriate human report/review, with conflicts and history retained.
- **`normal_location(object, place)`**: a taught preference/default, independent of actual location.
- **`observed_at(object, anchor)`**: an observation with a source frame/coordinate binding and time; not an eternal current-location guarantee.
- **Containment/support and room membership**: `inside`, `on` or equivalent existing ontology terms, with the inference/evidence chain retained.
- **Temporary traversability/access observations**: local, time-bounded observations used for planning, not permanent world facts.

Read responses include evidence references, world-valid time, record time, observation age, identity alternatives, conflict state and source/projection versions. Action-time freshness is an evaluation view, not a destructive rewrite of an immutable observation. The existing belief status vocabulary should be preserved unless a reviewed version change is necessary.

### Experience semantics

An episode binds a task and run to observed inputs, retrieved memory snapshots, authorized actions, failures, attempted recovery, verified/unknown effects and residual commitments. A generated narrative is supplementary; the canonical record is the linked evidence and execution history.

A procedure version binds the semantic source, preconditions, allowed skill slots, body requirements and validity conditions. Validation and activation records are append-only. Do not give a candidate `VALIDATED_SIM` just because the model claims its plan is good. Do not use a successful simulator rollout as physical safety validation.

## 5. Exact Homewalk change sets

| Tasks | Change | Existing seam to extend | Required result |
|---|---|---|---|
| H-01–H-04 | Finish capture composition, object teaching, review and export | `apps/ios-capture`, marker/evidence contracts | Real phone walkthrough with source-bound ownership/storage teaching and verified export. |
| H-05–H-08 | Verified ingest, timeline, perception and candidate review | `services/ingest`, `homewalk-evidence`, `homewalk_semantics`, `homewalk-review` | Replayable source selections and reviewed identity/relationship candidates, not free-text assertions. |
| H-09–H-11 | Reconstruction, metric qualification and scene assets | `homewalk_lingbot`, reconstruction service, reconstruction/scene crates | A qualified scene of the captured home with separate visual/collision/nav/semantic assets. |
| H-12 | Implement the currently README-only bridge | `services/engram-bridge` | Durable outbox, public SDK calls, stable mappings and timeout reconciliation. |
| H-13 | Studio object/scene/memory workspace | `apps/studio-web`, `services/studio-api` | Select an observed object and see its memory plus exact evidence. |
| H-14–H-17 | Simulator, robot A, isolated evaluator and durable actions | `services/simulation`, simulation crate, evaluator modules | Actual rendered observations, authorized effects and independent scoring. |
| H-18–H-20 | Implement the currently README-only planner | `python/homewalk_planner` | A real model retrieves, acts, verifies, recovers and persists useful experience. |
| H-21 | Robot B and incompatible-profile test | Simulation robot adapters + Engram Skill IR | Same semantic strategy, distinct real runtime bindings, no motor-command copying. |
| H-22 | Day-two intervention/scenario library | `scenarios/`, evaluator | Changes become known only through observations; held-out variants are distinct from learning runs. |
| H-23–H-24 | One-command demo and captured-home qualification | `Justfile`, `tools/task_runner.py`, Studio, capture evidence | A repeatable operator flow with real input, mode labels and actual device/scene receipts. |

### New planner loop

```
receive task + current public observation
  → retrieve task-scoped memory
  → inspect stale/ambiguous facts when needed
  → propose one bounded next action
  → request fresh Engram decision for exact robot/target
  → execute through authorized simulator adapter
  → acquire public observations
  → verify effects and append outcome/episode links
  → continue, recover, ask, abstain or safely stop
```

No tool may read arbitrary files, execute arbitrary code, query evaluator state, directly manipulate simulator objects, or write Engram beliefs. A model backend is selected through an explicit pinned configuration. Provider/version/API compatibility must be verified when that backend is implemented; this specification does not assume a particular unverified model identifier is available.

### Recovery loop

1. Observe a failure or unmet checkpoint, not just an RPC exception.
2. Retrieve relevant prior experience, including failed alternatives and applicability limits.
3. Propose a typed strategy using the reviewed primitive catalog and current observations.
4. Reject invalid, unavailable or unauthorized actions before testing.
5. Test within the approved simulator envelope; independently verify effects from allowed sensor evidence.
6. Persist the candidate and validation receipts. Make narrowly verified experience retrievable; activation requirements remain separate and reviewed.
7. Restart the planner. Require an explicit retrieval of the stored episode/procedure on the next applicable task.
8. Change the context and verify the strategy is rechecked or rejected rather than blindly reused.

For this campaign, “learned recovery” means new evidence-linked task-strategy memory. It does not mean a new low-level controller has been trained.

## 6. Proposed public interface and storage work

`INTERFACES.md` is the cross-repo contract checklist. Existing exact-wire append remains the ingress foundation. New routes below are proposed additions, not claims of currently available endpoints:

| Proposed operation | Ownership | Key constraint |
|---|---|---|
| Register/reconcile reviewed Homewalk import | Engram Hub | References verified/admitted source evidence; idempotent staged receipt. |
| Resolve external candidates to entities | Engram Hub + existing identity workflow | Site-scoped durable mapping; no label-derived IDs. |
| Query/compile world, episode and procedure memory | Engram public interface | Server-derived scope; no unrestricted SQL or raw store access. |
| Submit recovery candidate / append validation / request activation | Engram | Model proposal and activation authority remain separate. |
| Execute/get/cancel simulator run | Homewalk runtime under Engram adapter | Exact Decision, execution identity and robot/scene version; durable reconciliation. |
| Fetch observations/evidence | Public sensor/evidence interface | No private current transforms or evaluator IDs. |
| Score run / perform hidden intervention | Isolated evaluator | Not in planner tool catalog or shared credentials. |

Keep the existing `POST /v1/action-proposals:evaluate` and `POST /v1/procedure-runs:execute` semantics unless an accepted contract change is required. Do not repurpose generic Outcome commit for procedure execution; preserve the existing targeted-run boundary.

New migrations are additive and allocated after schema inspection. The likely additions are import receipts/progress, external identity bindings, episode projection/index metadata, and procedure validation/activation records. Reuse existing authoritative Events, Claims, Beliefs, procedure versions and run/Outcome records.

## 7. Build sequence and gates

The machine graph is authoritative for the proposed campaign order; existing repo rules remain authoritative for permission to execute. The graph has 52 proposed tasks, not 52 completed features.

### Gate A: real capture becomes durable memory

C-01–C-03 establish the bounded campaign, contracts and profiles. Implement persistent runtime and reviewed ingress in parallel with capture/teaching/export. Finish H-12 against E-15's public SDK. X-01 proves import, arbitrary-entity query, evidence explanation and cold persistence.

**Show:** point at a real mug, teach its owner/usual storage, restart the client and query it. A full reconstructed scene is not necessary for the earliest memory-only checkpoint, but it remains required for the final captured-home simulation demo.

### Gate B: a fresh planner acts in the captured home

Build the reconstruction/scene and simulator paths. Isolate evaluator truth, implement the real planner, and qualify actual phone input. X-02 proves observation → memory → authorization → simulation → verified outcome.

**Show:** the planner starts with no previous conversation and chooses the correct item/storage target from persisted teaching.

### Gate C: changed-world behavior and recovery

Implement stale-location handling, runtime reconciliation and the recovery candidate lifecycle. X-03 and X-04 establish observation-driven updates, new strategy generation, persistence and reuse after a cold start.

**Show:** the robot discovers that its remembered location/route is stale, investigates, recovers and stores the supported experience. Do not push the unseen change into memory from the operator control.

### Gate D: transfer, comparison and operator-ready evidence

Run X-05–X-08. Test robot B and an incompatible body. Run the matched baselines and privacy/failure matrix. Publish the actual result—including an inconclusive or negative comparison if that is what occurs.

**Show:** same semantic procedure with different body binding, and measured results whose runs can be inspected.

## 8. Acceptance and benchmark rules

See `ACCEPTANCE_MATRIX.md` for the exact externally observable cases. Functional acceptance and evidence-integrity gates are deterministic where possible. Model behavior and performance comparisons are empirical and must not be fabricated as deterministic PASS receipts.

### Three arms

**No persistent task memory:** same model, current observation, permitted static map, fixed tools and policy; historical teaching/experience is unavailable after reset. **Text summary:** receives a bounded persisted summary of the same permitted teaching and prior execution history, including recovery information. **Engram:** receives scoped structured/compiled memory and applicable evidence-linked experience.

Give all arms the same opportunity to observe the teaching and learning phases. The summary baseline must not be deliberately deprived of recovery information. All arms retain the same independent safety/authorization policy and public navigation substrate; otherwise the comparison confounds memory with control or safety. Separate trial namespaces and learning snapshots prevent cross-arm contamination.

Pin model/backend/version or best available provider identifier, prompt/tool schemas, total budgets, public observations, robot/scene/runtime versions and intervention schedule. Record nondeterminism; fixed model settings do not guarantee bit-identical live generations.

### Proposed evaluation plan

Use 40 preregistered held-out scenario triples across taught ownership/storage, unobserved changes, recovery, incomplete tasks and changed-context counterexamples. Keep candidate-development seeds separate. Report completion within budget, repeated failed attempts, human interventions, unsupported claims, prohibited actions, latency and token usage. Report paired differences and uncertainty, not just a cherry-picked video.

The proposed empirical claim gate is a positive lower 95% paired-confidence bound for completion improvement against both baselines, with zero tested unauthorized actions/truth leaks. This is a deliberately falsifiable release criterion, not an expected result or an industry standard. Finalize the metric, confidence method and sample plan before running evaluations. Functional demo readiness can pass while the memory-advantage claim remains inconclusive.

### Failure and security matrix

Test exact retry after timeout, different content under the same key, process death before/after effect, ambiguous terminal state, policy revocation after planning, stale dynamic observations, candidate identity ambiguity, corrupted media, clock/coordinate discontinuity, missing model/GPU, unavailable robot skill, hidden-truth access attempts and observation prompt injection.

A task outcome is not successful solely because the runtime returned HTTP 200. A cancelled/unknown run is not success, and an apparently successful simulator trajectory is not physical evidence.

## 9. Final demo runbook

1. **Teach.** Show the real capture/teaching interaction and verified source package. Inspect object, owner, usual storage and current observation separately.
2. **Restart.** Reset the planner process/provider session. Display a new run ID and empty conversation state; query the retained memory.
3. **Act.** Request a bounded put-away task. Show public observation, retrieved memory, authorization and verified simulated outcome.
4. **Change.** Move the object and obstruct the expected route in evaluator-only state. Do not tell the planner the new position. It may search from last-seen hints, but must not claim a new location without evidence.
5. **Recover.** Let the actual planner propose a valid alternative from current observations, execute within policy and retain the verified episode/strategy. Show failed attempts as well as the successful one.
6. **Restart again.** Show a newly created planner retrieving that exact episode/procedure and checking its applicability. Record whether it reduces repeated failure in the matched scenario.
7. **Transfer.** Bind the same semantic strategy to robot B; display distinct manifest/binding hashes and the incompatible-body rejection test.
8. **Compare.** Show the preregistered baseline results and link to the run/evidence report.

The cockpit has three synchronized panels: the scene/public camera, current action/run trace, and Engram memory/evidence history. A spectator-only wider scene view must be isolated from model inputs. CLI queries remain a useful explanation surface, not the entire product demonstration.

## 10. Scope discipline and unresolved inputs

No fleet scheduler, generalized physical robot driver, motor-policy training framework, cloud SaaS control plane, multimillion-object benchmark, factory reconstruction or full product release is required by this demo. Existing safety, consent, identity and provenance requirements are not waived by that scope limit.

The implementation must supply real device/OS qualification, installed model/checkpoint/runtime artifacts, accepted geometry tolerances, supported Habitat embodiment/physics features and approved local capability profiles. These are explicit blocked prerequisites until observed—not values to invent in a spec. Start with the existing locked dependencies and accept changes only through their declared review process.

### Using the task bundle safely

`DEMO_TASKS.jsonl` is a dependency-ordered planning overlay. Its task IDs are C-*, E-*, H-* and X-*; they are not canonical Homewalk task IDs, and this file is not accepted by `homewalk_taskctl.py`. C-01 must map work to the canonical program and obtain any sequencing/RFC approvals. A bounded slice passing does not mark every linked canonical task DONE.

New paths and test commands in the task file are implementation instructions. They do not claim the paths/commands exist today. The supplied validator verifies this bundle's structure and dependencies only; it does not validate product functionality.

