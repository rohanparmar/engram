# Engram-only construction swarm demo
Version 1.0 · 16 September 2026 · implementation handoff, not completed software

## Decision
Modify **rohanparmar/engram only**. Leave Homewalk's repository, application, contracts, branches, task graph and runtime untouched. Import a prepared local world directly into Engram. Reuse Isaac Mason's scifi-fetch-quest rendering/lighting/asset-loading pattern; MuJoCo, not its game physics, owns robot and workpiece dynamics.

This scope replaces the earlier two-repository capture dependency for THIS demo. It does not claim the eleven-iPhone/LingBot reconstruction requirement has been completed. It does not remove construction, charging, battery exchange, wear, repair, retirement, handoff or supervisor continuity. The environment is a prepared generated/authored simulation environment, not a certified reconstruction of Rohan's site.

## Final result
An operator loads a cached splat worksite and CAD assembly, gives a construction goal to live GPT-6 Astra, and watches six active robot workers plus one replacement complete four solar-module assemblies and two compute-rack frames. Work is concurrent and attributed. The fleet docks, swaps a pack using a service robot, repairs a replaceable module, retires an unserviceable worker, discovers a blocked route, and finishes after a genuinely fresh supervisor takes over. Engram owns all commitments, authorization, history and verified task transitions. MuJoCo executes actual simulated dynamics. The viewer only presents state.

## Read order
1. AGENT_PROMPT.md (copy into the coding agent).
2. BUILD_PLAN.md (scope, release gates, architecture and implementation sequence).
3. SOURCE_AUDIT.md (what was actually inspected, existing versus new paths).
4. INTERFACES.md and SIMULATION_AND_SERVICE.md (contracts, dynamics, custody, restart).
5. VIEWER_AND_ASSETS.md and ASTRA_AND_CAD.md.
6. TASKS.jsonl and ACCEPTANCE.jsonl (exact dependency and behavior checklist).
7. RUNBOOK.md (commands to implement, operator and rehearsal procedures).

The JSON schemas and examples are **handoff contract candidates**, not released EMP or evidence of working endpoints. Preserve existing machine contracts. Implement canonical messages under Engram's normal source/generator policy before claiming runtime conformance. The agent is explicitly assigned this bounded simulation objective; do not require unrelated Homewalk tasks or the entire optional native-platform program to finish first.

## Known source pins
Engram inspected: 09b8c0c53069e9cc9315429ff124c9ba33a797ad.
Reference viewer inspected: isaac-mason/scifi-fetch-quest at 187b94b209011b53b9a7fe8ea231b0a95f4a7956.
Reconcile any newer main/overlapping branch before coding. Never reset the user's checkout or discard existing work.

## Deliverables and validation
This bundle supplies an executable *plan validator*, not a runnable swarm. Run:
`python3 tools/validate_plan.py`
The validation checks graph consistency, contract examples and negative fixtures, requirement coverage and integrity. Product tests are all NOT_RUN at handoff. No model API, physics run, device benchmark, repository root gate or provider purchase was executed while authoring this plan.

## Priority rule
Prove a real end-to-end path immediately. Do not finish a week of interfaces in isolation and defer integration. Parallelize narrow owned paths, integrate frequently, and publish a fixed-revision evidence manifest. No unmeasured calendar promise is made. A pretty animation, green unit tests or a complete task list is not the final demo.
