# Live agents and CAD planning

## 1. Model integration
Use the OpenAI Responses API with `gpt-6-astra` as the configured default, verified against official documentation on 16 September 2026. Do not assume a ChatGPT subscription provides API credentials or spend allowance. Preflight actual model/tool availability in the operator's environment before LIVE. Keep model ID, returned identity where available, SDK version, prompt/tool schema hashes and reasoning effort in the run manifest. Do not guess an immutable snapshot ID that is not documented/available.

Use standard strict function tools and application-owned asynchronous execution. Native advanced async features are optional and must be verified; ordinary concurrent Responses requests plus durable job handles are sufficient. The backend executes tools; the browser does not have the OpenAI key. A secret comes from an explicit environment/secret source and is redacted. Every live run has an explicit operator spend ceiling, maximum wall duration, per-call token/output limit, request timeout and bounded retries. Record actual usage, not only estimates.

Retry model rate/transient errors under a bounded exponential backoff. Tool mutations retain original call/operation IDs. A repeated model tool invocation cannot double-execute. Stale decisions are rejected after state changes; return current scoped state for replanning. Provider denial/timeouts yield MODEL_BLOCKED/UNAVAILABLE; local controllers finish valid bounded work or hold. Never silently substitute another model or a predetermined planner in LIVE.

## 2. Supervisor and workers
One supervisor context owns planning intent, not authority. One logical worker context per physical robot has only its role/capabilities, relevant accepted tasks, permitted local observations, resource state and retrieved experience. Maximum four concurrent model requests initially; idle contexts do not continually reason. Workers wake on assignments, skill results, obstacle/energy/health changes, handoff requests or blocked prerequisites.

Supervisor proposes DAG and assignments. Workers propose local skill sequences, request assistance/service, and report evidence. Engram checks and commits. Select between feasible alternatives under workload, energy and health, but never expose unrestricted code/shell, DB, scene mutation, reset, hidden grader or raw state-array tools.

Message delivery is structured and durably correlated: sender/recipient role, mission/task, referenced state revision, short proposal and evidence refs. Agent messages cannot constitute receipts or transfer ownership. Crew coordination can be a direct tool request; do not create a general social network or all-to-all chat system.

## 3. Minimal tool set
Read: `get_mission_context`, `get_worker_context`, `get_task`, `get_observations`, `query_experience`, `get_execution`, `inspect_cad`, `get_resource_availability`.
Write proposals: `propose_plan`, `request_assignment`, `request_skill`, `request_handoff`, `request_service`, `request_inspection`, `request_cancel`, `propose_recovery`.
The canonical user-intent schemas are narrower than the gateway command. The trusted tool runner injects authenticated scope and current credential; model arguments do not contain trusted actor IDs, authorization grants, resource fences or server timestamps.

A tool returning a job ID means pending, not completed. The worker subscribes/polls bounded observed status and reports the result. Completion requires a verifier result. 'No evidence' is not false and is not success.

## 4. CAD support is real but bounded
Generate an original parameterized design with CadQuery/OCCT or a qualified equivalent, export STEP + GLB + BOM + connector/acceptance manifest. The asset/physics lane chooses one installable pinned toolchain in SW-04, tests it on the target profile, and commits its hash/version. If STEP tooling must run on a separate machine, commit/cache the valid outputs and manifest; the mission runtime does not need to rebuild CAD live.

The model gets typed tools: list assemblies and parts; query dimensions/mass/mates; inspect rendered view; test candidate placements for clearance/reach/support; propose a dependency DAG. Never give it a raw Python evaluator to run arbitrary CAD scripts in the runtime.

Operator accepts the final design/goal once. Astra can sequence and assign work without more approvals inside that accepted goal. Changing required geometry, quantity or acceptance requires a separately visible operator revision. DAG validation checks cycles, all required CAD elements/mates, no missing/duplicate requirements, capability/reach, stock count and nominal feasible dependencies. Runtime reserves resources dynamically rather than pretending static planning proves availability.

Demonstrate at least two permissible sequences/assignments and a held-out layout/initial-energy change. This distinguishes model-driven adaptation from a hardcoded numbered script. Do not count a model narrating a deterministic hidden plan as autonomous coordination.

## 5. Memory and experience
Task/mission context is assembled from Engram's durable current projections with explicit source age, revision, revoked/deleted exclusions and budget. Working model scratch state is ephemeral. Structured task state belongs to the mission owner; relevant experiences are Events/episode projections using existing memory patterns. Do not create an independent vector database merely to make a memory claim.

A recovery candidate stores trigger/evidence, preconditions, permitted skills, intended result, compatible robot capabilities and exact model/procedure version. Try it through normal policy, then retain observed results and limitations. Later retrieval reevaluates applicability; never promote one success into universal truth or automatically train motor weights. The fixed canonical scenario must produce one retained failure/recovery record and later show a fresh supervisor retrieving it when relevant.

Fresh restart receives: immutable goal/run ID plus tools. It receives NO previous provider continuation ID, prompt summary, expected answer, local transcript, generic unlimited filesystem, simulator state or browser presentation feed. Its first actions should discover mission state through Engram. Evidence includes new conversation/request IDs, bounded inputs and actual tool logs. If the model cannot recover, report failure instead of quietly feeding it the old history.

## 6. Modes and honest claims
DETERMINISTIC: controller/scheduler regression tests, no claim of live model behavior.
LIVE: actual configured Astra calls and logged results; required for full demo.
REPLAY: immutable logged state/events and optional recorded tool traces, clearly labeled.
Mode cannot switch invisibly within a run. Recording a LIVE run produces a REPLAY artifact, not another live success.

The product claim after functional acceptance is 'Astra-directed simulated fleet execution using Engram's persistent mission harness.' Claims of better throughput, reduced assistance, novel motor-policy learning or thousand-robot scale require separate matched evaluations. The optional no-memory/summary comparison retains the same safety, skills, physics and input budgets and must report negative or inconclusive results.
