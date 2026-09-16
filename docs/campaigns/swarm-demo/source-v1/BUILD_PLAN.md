# Build plan: one repository, one mission, one physics authority

## 1. Locked scope for this handoff
**In:** a prepared interactive splat environment; CAD-linked construction; live Astra supervisor and worker contexts; real MuJoCo dynamics; concurrent task execution; durable attribution and handoff; finite battery inventory, docking and physical battery exchange; usage-driven wear, module repair, requalification, retirement and replacement; fresh-supervisor and backend restart; evidence-linked UI and final verification.

**Out of the critical path:** changes to Homewalk, eleven-phone capture/fusion, LingBot, precise real-site reconstruction, cloud world generation during the show, embodied policy training from scratch, arbitrary construction engineering, full humanoid locomotion research, cross-platform industrial robot support, distributed physics and thousand-body scalability. These remain distinct future goals, not completed or silently dropped original features.

One prepared world is sufficient. The default stage is a **generated/authored sci-fi worksite** based on the reference setup. It must have an actual validated construction pad and navigable service area. An open pad added outside the reference scene is labeled authored and must have coherent visuals/collision. A second Marble worksite is an offline asset replacement, not an application redesign or a mandatory paid API integration. Never describe it as reconstructed from the eleven phones.

## 2. Definition of the full functional demo
Six initial workers: C1/C2 carriers, A1 assembly manipulator, L1 lift/assembly assistant, I1 mobile inspector, S1 service manipulator. C3 is a parked replacement carrier. A replacement has a different robot identity; it inherits an assignment, not the old robot's hardware history.

Frozen CAD objective: four solar-module assemblies (base, mast, rail, panel each) and two compute-rack frames (base, two side frames, top rail, two trays each): **28 movable construction parts**, plus batteries and service modules. Components are premanufactured. This is assembly logistics, not mining, welding, powered data-center commissioning or engineering certification.

All final assemblies must meet the accepted part/mate/pose/stability checks, pass inspection, and have no unresolved rework or required UNKNOWN effects. Workers end parked, charging, safely isolated in service, or verifiably retired. No orphaned cargo, conflicting reservations or unfinished required service/recovery operations.

The run must include a causal battery-driven handoff, docking, robot-assisted pack replacement, observed wear degradation, a module repair and successful requalification, retirement/replacement, a blocked-route response, and a fresh Astra supervisor recovering from Engram only. Those are required behavioral gates, not optional cinematic clips.

## 3. Architecture
`Astra agents -> Engram mission API -> Decision/reservation + command outbox -> MuJoCo skill host -> public observations -> Engram verifier/outcome -> memory/context -> agents`.
The browser subscribes to a separate presentation feed from Engram. It can request operator actions under its own role, but has no simulator or database credentials.

### Existing source to reuse
- `crates/engram-decision/`: evaluate/commit and independent outcome semantics.
- `crates/engram-execution/src/{lib,process}.rs`: procedure events, cancellation, unknown effects, exact request identities. Process v4 stays compatible; it is not silently made generic.
- `crates/engram-skill/`: Procedure, RobotManifest, binding and compatibility checks.
- `services/hub/`, `crates/engram-ledger/`, `crates/engram-evidence/`, `db/migrations/`: canonical history, evidence and append-only schema policy.
- `crates/engram-compiler/`: bounded context building and dependencies; do not depend on the ownership-only starter HTTP compiler.
- `services/inspector-api/`, `ui/inspector/`: existing operator explanations remain available and linked.

### Proposed new paths, all in Engram
| Path | Role |
|---|---|
| `crates/engram-mission/src/` | Pure mission/task/resource/health policy reducers and validators |
| `services/hub/src/mission/` | Transaction owner and durable projections using existing PostgreSQL and Event admission patterns |
| `services/inspector-api/src/swarm/` | Bounded opt-in `/v0/swarm` HTTP/stream routes; composition only |
| `crates/engram-execution/src/swarm.rs` | Separately registered simulation adapter and verified-result conversion |
| `proto/engram/demo/v1/swarm.proto` | Additive demo messages, generated through existing tooling |
| `api/swarm-demo-v1.openapi.yaml` | Local demo API, explicitly unreleased |
| `python/engram_swarm/{sim,controllers,agents,cad,assets,evaluator}/` | Distinct processes/roles, not one all-privileged agent module |
| `ui/swarm/` | TypeScript/Vite/Spark viewer, independently built; no Inspector framework rewrite |
| `sdk/python/swarm-demo/` | Typed public demo client and model-tool adapter |
| `demo/swarm/` | Explicit profiles, CAD template, asset manifests and synthetic test worlds |
| `tests/swarm/` | Contract, DB/process, MuJoCo, live-model, browser and restart tests |
| `tools/swarm/`, `docs/campaigns/swarm-demo/` | Launcher, asset prep, evidence, instructions and separate campaign execution ledger |

These paths are NEW proposals, not claims about files already present. The agent reconciles equivalent newer code before creating duplicates. Preserve root Rust/Node/Python versions and lock policies. Add a dependency group/workspace entry only as needed; do not import the reference project's root package-manager version or Biome configuration over Engram's managed root.

## 4. Persistence without a second truth store
Canonical Events and existing execution/outcome owners remain authoritative. New mission tables are task commitments, operational reservations and rebuildable projections referencing those records. A reducer event and its projection/reservation updates commit in one database transaction. Use a published transaction seam into the existing owner; do not write an in-memory game state and mirror it asynchronously as the authority.

Initial additive schema concepts: missions; tasks; assignments; resources/reservations; asset custody; worker lifecycle; service jobs; command outbox; processed observation IDs; run checkpoints; verifier results. Allocate migration numbers from implementation HEAD, never preassign/rewrite an accepted migration. RLS/scope applies throughout. Unique constraints prevent multiple current owners and duplicate effects. Agent thought logs are diagnostic artifacts, not canonical task authority.

Concurrency: compare-and-set the affected aggregate revisions, not one global revision for every robot heartbeat. A transaction locks required resources in sorted order and reserves all or none. The mission has a global event cursor for readers, but unrelated jobs can progress concurrently. One current coordinator generation fences assignment changes; durable worker leases are separately bounded.

## 5. Fast delivery gates
| Gate | Observable outcome | Exit criterion |
|---|---|---|
| G0 Build/visual foundation | Unchanged reference example runs; selected scene has valid rights and frozen assets; Engram baseline is known | SW-00 to SW-03 baseline artifacts and platform preflight; no runtime claims from schemas |
| G1 Live vertical task | One live Astra request moves one actual MuJoCo robot through Engram; result and source appear in viewer | Shared IDs, current authorization, real dynamics, observed effect, durable outcome, failed-path test |
| G2 Construction crew | Six workers concurrently deliver/assemble/inspect the 28-part CAD objective | Real CAD + validated DAG, no duplicate custody/work, independent verification |
| G3 Self-maintaining crew | Docking, service-robot pack exchange, wear, physical module repair, requalification and retirement/replacement | Required service acceptance matrix, with finite inventory and no state teleportation |
| G4 Persistent mission | Blockage, lost response, worker failure, fresh supervisor, API/DB restart and full-stack checkpoint recovery | No duplicate accepted effect; uncertainty preserved; compatible continuation and source trace |
| G5 Launch-ready | Polished continuous scene and all required behavior in live canonical runs | Three consecutive LIVE rehearsals, adversarial/held-out suite, fixed-head root gates and complete evidence |

G1 intentionally precedes most feature completion. Do not code all mission logic before testing its real adapter, and do not finish all visual polish before connecting MuJoCo.

## 6. Three parallel lanes plus coordinator
Coordinator owns task selection, protocol source, manifest/lock changes, runtime composition, live-agent tool loop and integration. Lane M owns mission reducer/database API. Lane P owns physics/controllers/CAD/service mechanics. Lane V owns scene import/viewer/lighting/browser QA. Separate worktrees, path ownership and test resource namespaces. A single agent executes the same dependency graph serially; more agents do not justify shared writable state.

The first contracts cover only what G1 needs, with versioned extensions for later services. SW-01 still defines final field meanings so later workers do not invent incompatible IDs/times. Tests and implementation expand together. Never pause all lanes because a provider key, GPU or review result blocks only one path.

## 7. Performance and cost targets, not claimed results
Initial profile: CPU MuJoCo, 0.002 s step, 50 Hz local control, 10 Hz public telemetry, 20 Hz presentation snapshots; bounded interpolation in a 1080p viewer. Aim for p95 rendered frame <= 33.3 ms and real-time factor >= 0.9 for the canonical scene on the actual launch machine. Measure and publish achieved values; revision-controlled reductions in visual LOD are allowed, reductions in required robot behavior are not.

Live model calls are event-driven, not per tick. Default maximum four concurrent requests; supervisor HIGH effort, workers MEDIUM, configurable and reported. LIVE requires explicit spend ceiling and current model preflight. Every event-driven wakeup uses current state/version checks. Model failure never silently swaps to a scripted driver.

Record wall time, sim time, real-time factor, pause reason, network waiting and replay speed separately. Do not pause physics invisibly to hide API latency. Pending work reaches a local safe hold and waits when no bounded valid command remains. Wall-clock authorization continues to expire during simulation pause.

## 8. Scale without misrepresentation
Required functional gate: six active + one parked replacement, all real interacting simulated bodies. Implement the parameterized roster/layout rather than hardcoding seven in algorithms. Separately measure 32 bodies as SX-01; 1,000 logical worker contexts as SX-02; a 1,000-body shared-physics experiment as SX-03. These are explicitly separate outcomes, not implied by G5. Do not label ghost meshes, inactive identities or batched independent worlds as a physical swarm.

## 9. Failure priority
Missing API access: finish deterministic physics and tool tests, mark LIVE gate blocked. Missing asset rights: do not redistribute them; port licensed renderer code and use original procedural test assets while resolving a permitted splat. A scene that cannot support the CAD/traffic layout must be replaced or visibly extended offline, not patched with invisible floors. If service mechanics fail, repair mechanics before cinematics. If a task route is unknown, inspect/replan instead of lowering safety checks. A source report is evidence to evaluate, not automatic acceptance.
