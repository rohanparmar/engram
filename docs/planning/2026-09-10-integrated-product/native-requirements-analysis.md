# Native DimOS requirements analysis for the integrated Engram product plan

Date: 10 September 2026. Status: **PROPOSED PLANNING ONLY**. This is a new supporting planning document; it neither replaces the prior product specification nor authorizes implementation, protocol promotion, model promotion, physical dispatch or deployment.

## What changes in the product

The supplied specification expands Engram from a persistent-memory product with qualified execution integrations into a **memory-native robot application platform**. Application authors would assemble, inspect, run, record, simulate, teleoperate and evaluate a robot application through Engram-owned components. That is substantially more than adding a DimOS adapter. The new product must still expose memory independently to non-Engram runtimes, and a memory-only installation must not pull robot SDKs, CUDA, VR, all simulators or browser development dependencies into its runtime. [Native bundle: `README.md`, “Native means”; `MASTER_SPEC.md` §§1–2; `docs/02_ARCHITECTURE.md`, “Product structure” and “Full-platform identity”.]

The product's differentiated loop is retained: source-qualified evidence → immutable Claims → validation → canonical Beliefs → scoped, freshness-aware context → current authorization and Decision → reserved Execution → local bounded control → independently observed Outcome → reviewed correction. The platform expansion supplies the application/runtime/sensor/control/operator machinery surrounding this loop. A second authoritative object database, task scheduler, permission system or outcome store would undermine that integration. [Native bundle: `MASTER_SPEC.md` §§2, 5–7; `docs/11_EXECUTION_PLAN.md`, “Existing work to preserve”.]

The previous conversational percentage cannot carry forward unchanged: the native bundle creates a larger delivery denominator. Neither “206 capabilities” nor “225 tasks” establishes a percentage, because their effort, maturity and evidence requirements differ greatly. A prototype recorder and 21 families of exact-device qualification are not equal units of work. The integrated plan should report separately (a) accepted reusable memory infrastructure, (b) one complete native reference application, (c) broad native functionality, (d) claimed hardware profiles and (e) production qualification.

## Source identity and observed counts

The source bundle is `/Users/rohanparmar/Downloads/engram_native_dimos_spec_2026-09-07`. In this document “native bundle” and relative source citations resolve under that directory. It is `0.1.0-proposed`, dated 7 September 2026. Its frozen DimOS comparison is `dimensionalOS/dimos@3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6` (tree `328630283c0fe7e6ada3a661219274a7a374f14b`); its old Engram comparison is `rohanparmar/engram@6bffec78cd6a8323bb2131a4e43cf61929e9b77a`. This analysis does not adopt that old Engram revision as today's delivery state; the accompanying integrated plan must reconcile the current repository separately. [Native bundle: `baseline.json`.]

| Inventory | Observed count | Meaning |
|---|---:|---|
| Files | 55 | 54 content files plus `MANIFEST.sha256.json` |
| Capability contracts | 206 | 21 domains; all `PROPOSED`, `NOT_ASSESSED_AS_COMPLETE`, qualification `NOT_RUN` |
| Work packages | 225 | 206 capability tasks plus 19 subsystem integration tasks with `-90` suffix |
| Dependency waves | 14 | Zero-based waves 0–13; dependency feasibility, not calendar duration |
| Registry entries | 312 | 157 blueprint names and 155 module names, all unqualified |
| Hardware matrix rows | 21 | Combined families; not the final number of device/profile/transport claims |
| Acceptance scenarios | 57 | 57 distinct directly referenced capability IDs; additional capability and recipe cases remain necessary |
| Draft object schemas | 12 | Structural JSON Schema contracts, not approved wire protocols |
| Draft HTTP operations | 25 | 13 GET, 12 POST; incomplete public interface inventory |
| Source references | 42 | D01–D35, E01–E06, X01; upstream assertions not independently verified in this analysis |
| Dependency categories | 9 | No category has approved frozen artifact versions |
| Existing bundle tooling tests | 14 | Recorded as passing when bundle was made; not rerun here |

The counts above were read from the full JSON/JSONL inventories and cross-checked with the accompanying catalogs. The existing `evidence/bundle_validation.json` records structural bundle checks only. It explicitly says the actual upstream checkout audit, Engram builds, model inference, physics, hardware and safety certification were not tested. This planning analysis ran none of those tests and did not run the supplied audit or validator tools.

## Preserve, extend and add

| Product responsibility | Direction for the integrated build-out | Native source |
|---|---|---|
| Canonical memory, evidence, identity, temporal history, corrections | Preserve and finish existing implementation and acceptance; qualify native source admission into the same domain | §§2, 6, 11; CAP-REC-09, CAP-PER-10, CAP-MEM-01–10 |
| Existing memory API and CLI | Remain independently usable; add runtime namespaces and retain compatibility | §§2, 9; CAP-DEV-01–03 |
| Current Inspector | Extend/compose into operator workspace with stable evidence/history links | §7; CAP-WEB-09–10, CAP-OBS-03 |
| Fixture-specific process execution | Retain its allowlist and qualified fixture behavior; add a separately accepted public native execution seam | §2, “Deployment and resource isolation”; §5 |
| Application composition | Add metadata-only module discovery, common normalized graph, type/config/resource validation, readiness/lifecycle and Rust supervision | §3; CAP-RT-01–12 |
| Live sensor data | Add bounded streams, clock/frame algebra, Zenoh/shared memory and qualified opt-in transport bridges; avoid a canonical DB transaction per frame | §§2–3; CAP-IO-01–12 |
| Perception and map working state | Add model/sensor packages, identity galleries, mutable maps and localization while preserving source intervals and uncertainty | §4; CAP-MODEL, CAP-PER, CAP-MAP |
| Physical intent and control | Add one local per-resource arbiter, current Decision-linked leases, generation/sequence/deadline checks and embodiment-specific watchdogs | §5; CAP-CTRL-01–10 |
| Navigation and manipulation | Add actual planner/controller families, joint/frame/model constraints, identical preview/dispatch artifacts and observed postconditions | §5; CAP-NAV, CAP-MAN |
| Native application agents | Add provider-neutral sessions, typed skills, MCP, streaming/cancellation and proposal isolation | §6; CAP-AG-01–09 |
| Teleoperation and browser use | Add independent WebTransport relay/SDK/cockpit and hosted-WebRTC-equivalent services under the same control gate | §7; CAP-TEL, CAP-WEB |
| Simulation and scenes | Add actual MuJoCo first, qualified alternate backends, isolated sensor/oracle channels, offline scene cooking and versioned caches | §8; CAP-SIM-01–09 |
| Data and operational learning | Add distinct operator/command/feedback traces, LeRobot/HDF5 exports and external training handoff; retain reviewed memory correction lifecycle | §6; CAP-DATA, CAP-MEM-08 |
| Fleet | Add namespaced robots, per-robot broadcast receipts and one durable commitment/handoff coordinator; compare agentic scheduling against deterministic scheduling | §§6–7; CAP-FLEET-01–06 |
| Distribution and operations | Add optional host profiles, self-hosted public cloud-data equivalents, artifact acquisition, SBOM, backup/restore and exact support claims | §§7–8, 12; CAP-DEV, CAP-VAL |

## Acceptance gates and sequencing

The native bundle uses G0–G6 as product gates. These are distinct from its 14 machine-graph waves and from any calendar phases in the integrated product plan. The table assigns each native domain to the gate at which its primary product behavior first matters; full parity of every required profile and recipe closes only at G6. Earlier reference slices must not be described as completion of a whole capability family.

| Gate | Primary obligations | Demonstrable exit | Earliest related source waves |
|---|---|---|---|
| G0 | GOV-01–08; source, file-level licensing, old/new Engram reconciliation, accepted contract decisions | All in-scope surfaces owned; unresolved conflicts explicitly block affected implementation; no false full-source claim | 0–1 |
| G1 | RT, IO, REC; initial OBS and DEV usability slices | A single application compiles and runs Python plus native modules; bounded IO/TF, recording/replay, crash recovery; DimOS import/service denial test | 2–6 |
| G2 | MODEL, PER, MAP; MEM source/identity/history/context integration; sensor-only HW profiles | Real recorded/live-qualified observations reach existing canonical memory with source, timing, geometry, scope and uncertainty intact | 4–9 |
| G3 | CTRL, NAV, MAN, SIM; procedure binding and effect verification | Actual physics navigation/manipulation under one effect boundary; cancellation, stale commands, missing state, changed scene, restart uncertainty tested | 5–9 |
| G4 | AG, TEL, WEB; unified operator explanation and current permissions | Browser, teleop, agents, MCP and CLI share dispatcher; takeover/dropout/reconnect/hostile-origin and protected-evidence cases pass | 6–11 |
| G5 | Broad HW tuples, DATA, FLEET; cloud-data/identity and site operations | Individually qualified device/recipe receipts, independent dataset readback, bounded handoff, self-hosted data equivalence | 6–10, with external scheduling |
| G6 | All 19 `NP-*-90` integrators plus VAL-01–08 | Complete reviewed source/registry inventory, all required evidence, clean native install, matched comparative campaign, release review and exact limits | 9–13 |

Source: native `docs/11_EXECUTION_PLAN.md`, “Delivery waves”; `tasks/build_order.json`; `tasks/agent_tasks.jsonl`. These are proposed gates, not completed milestones.

The bundle's first vertical trace is a sensible integration anchor: non-actuating camera or replay → typed native stream → recorder → model/identity proposal → admitted canonical memory → compiled context → simulated/fixture skill through the new control interface → observed outcome → operator explanation. Replace fixtures by real recordings, live models, actual physics and approved hardware one seam at a time, retaining separate evidence. Continue the existing memory-only use case throughout. [Native bundle: `docs/11_EXECUTION_PLAN.md`, “First complete vertical trace”.]

### Calendar and parallel-work implications

There is **no calendar estimate in the supplied bundle**. Its capability task durations are null; integration rows omit a duration. The 73 tasks in dependency wave 7 cannot be treated as one sprint or run as 73 independent merges: they share contracts, source models, drivers, physics infrastructure and acceptance prerequisites. The meaningful scheduling units are reviewed vertical slices with shared integration gates and separately reserved hardware/test capacity.

With four agent slots, a practical allocation is one coordinator/integrator plus three independent lanes. Rotate lanes according to the accepted phase: runtime/IO + memory/source qualification + simulator/contracts initially; then control/navigation + manipulation/simulation + operator/agents; then additional device families + data/fleet + deployment/evaluation. An external-input blocker should free a lane for unrelated ready work, but does not disappear from the release boundary. Contracts, migrations, source identity, command/receipt semantics and release claims need one owner. [Native bundle: `tasks/lanes.json`; `docs/11_EXECUTION_PLAN.md`, “Parallel execution”.]

The integrated plan should front-load reproducible packaging, logging and a minimal CLI while full DEV-01–08 acceptance remains later. It should similarly test initial cross-language fixtures and the first fault cases early instead of waiting for the broad VAL tasks. This is additional decomposition for earlier evidence, not removal or retroactive completion of source tasks.

### External campaign dependencies recorded in the native graph

| Native tasks | Explicit external campaign IDs in bundle | Integration consequence |
|---|---|---|
| NP-MEM-01–10 | E-02, E-03, E-04, E-05, E-06, E-07, E-08 | Native memory integration inherits real source, identity, proposal, validation, retrieval and compilation acceptance |
| NP-CTRL-01, 04, 05, 09 | E-09, E-11, E-12, E-14, E-17 | Durable task/procedure execution, recovery, effects and revocation must be qualified before integrated effect acceptance |
| NP-AG-02, 03, 04 | E-10, E-11, E-14, E-15 | Skills/API integration depends on accepted procedures, applicability, effects and SDK surface |
| NP-FLEET-01–06 | E-09, E-10, E-11, E-14, E-17 | Handoff inherits commitments, applicable semantic procedures, observed effects and revocation |

These IDs are dependencies for integrated acceptance, not assertions that they are DONE. The bundles' external lists are broad planning approximations and must be reconciled with the exact current E-task meanings. For example, NP-MEM-07 concerns procedure registry/binding but its broad external list ends at E-08; its actual acceptance also needs the relevant procedure/applicability task. Internal dependencies are likewise coarse: several device tasks list CTRL-01 but not the completed stale-command guard, and some public UI tasks do not explicitly depend on their canonical memory integration. The new graph should add the necessary acceptance edges, not infer authorization from earliest-wave placement.

## Interface review

All twelve object schemas have closed top-level shapes, fixed schema/kind values, and content-hash references. Decimal strings preserve wide generation/sequence/time values across languages. `ModuleManifest` requires a watchdog reference when physically effect-capable; `CommandReceipt` requires effect-verification reference for `EFFECT_VERIFIED`. These are useful structural starting points. They do not verify cryptographic authenticity, current policy, live ownership, bounds, clock order, payload digest, artifact existence or observed physical effects. Zero hashes in the two examples are deliberately non-resolvable structural data. [Native bundle: `schemas/README_INDEX.json`; all `*.schema.json`; `examples/*.json`.]

| Draft object | Primary contract obligation | Semantic promotion work |
|---|---|---|
| ApplicationManifest | Versioned module instances, edges, mode, scope/policy/artifact lock | Unique IDs, graph typing/cycles, enabled dependencies, normalized hash, same mode at every endpoint |
| ModuleManifest | Artifact/language, config digest, typed bounded ports, effects/resources/modes | Metadata-only discovery, signed/approved artifacts, real resource ceilings, service effects, enforced watchdog |
| SampleHeader | Robot/boot/source/stream/sequence, capture/record clocks, frame, origin and hashes | Admitted origin; capture versus receipt; clock resets and uncertainty; calibration/model provenance resolution |
| SkillManifest | Typed arguments/results, effects, resources, retry/cancellation and procedure/binding | Preconditions/timeout/cancellation specifics; actor/robot availability; one dispatcher and current authority |
| ControlLease | Decision/binding, robot/boot/actor/resources, generation/policy epoch, expiry/limits | Server-issued, authenticated current ownership; nonempty resource set; overlapping groups; expiry and offline policy |
| CommandEnvelope | Lease/generation/sequence, Execution/binding, exact encoded payload/deadline/idempotency | Decode bounds and digest equality; robot path/body agreement; monotonic boot; command schema and actuator limits |
| CommandReceipt | Received/admitted/dispatched/controller/effect/rejected/unknown stages | Stage-authority rules, explicit partial/cancelled/stopped states linked to canonical Execution/Outcome |
| MapArtifact | Version/frame/geometry/trajectory/calibration/sources/algorithm/purpose | Usable live-source lineage, absent optional trajectories, known/unknown space, robot footprint compatibility |
| ScenePackage | Source/physics/visual/entity/alignment/license assets and composed caches | Safe loader paths; scene-revision cache binding; unit/up-axis agreement; policy/evaluator oracle isolation |
| ModelArtifact | Weights/processor/code/license/device/privacy/task semantics | Current registry approval, hosted-provider identity, remote-code restrictions, measured fitness and provenance |
| DatasetManifest | Source episodes, format/features/sync, action semantics/shift, transform and consent | No forbidden future leakage; readback; consent through derivatives; complete/incomplete episode rules |
| QualificationReceipt | Implementation/environment/evidence class/result/command/artifacts/skips/profile/time | Exact source/test/operator provenance, stage-specific prerequisites, PASS consistency, skipped required checks |

The HTTP file provides 12 closed POST request shapes plus `OperationReceipt`, `ReadEnvelope` and `ErrorEnvelope`. All operations require bearer authentication and declare a permission name; physical effect remains unestablished by an operation acknowledgment. Reads are generic encoded envelopes rather than complete per-service typed response schemas. All operations carry `PROPOSED_NOT_IMPLEMENTED`.

The 25 operations do not cover the whole narrative product. Contract elaboration still needs lease release/renewal/takeover, complete stream/session/control framing, recording stop/import/replay, simulator lifecycle, map/scene cooking and activation, model download/load/infer/promotion, dataset inspection, device-code authentication, multipart upload part/completion/pull/list/quota, task assignment/renewal and full error/pagination/cancellation semantics. `runEvaluationRequest` names MOCK/REPLAY/PHYSICS/HARDWARE but not CONTRACT/DEPLOYMENT; map/model schemas assume some artifacts that may not exist for every live or hosted-provider path. Resolve those cases explicitly before promotion. [Native bundle: `docs/09_INTERFACES.md`; `schemas/openapi.native-draft.json`.]

## Qualification, hardware and licensing boundaries

Evidence classes remain independent: CONTRACT, MOCK, REPLAY, PHYSICS, HARDWARE and DEPLOYMENT, each PASS/FAIL/NOT_RUN/BLOCKED. The system scenarios contain 17 contract, 17 mock, 13 replay, nine actual-physics and one hardware case; **zero deployment scenarios are supplied**. The 57 cases directly reference 57 distinct capability IDs, leaving 149 without a direct scenario row. All 206 still have capability-level acceptance criteria; 57 is a seed regression campaign, not complete coverage. Expand the exact profile, recipe, positive/negative and deployment matrices before claiming closure. [Native bundle: `acceptance/scenarios.jsonl`; `docs/10_ACCEPTANCE.md`.]

Hardware qualification is per vendor/model/revision/firmware/SDK/host/transport/mode/sensors/calibration/limits/stop-policy tuple. A Go2 WebRTC pass does not qualify DDS or Zenoh; xArm7 does not qualify xArm6; Linux x86 does not qualify ARM/Jetson/macOS. The 21 rows include combined families requiring later expansion. Preflight must be non-actuating. A sensor-only profile must not arm actuators. Physical qualification requires real device evidence and required operator/maintainer approval. None is established here. [Native bundle: `parity/hardware_matrix.json`; `docs/08_HARDWARE_SIMULATION.md`.]

MuJoCo is the initial physics target. Go2/G1, manipulation and mixed assemblies need exact model/policy/assets. Unity, Genesis and Isaac are individually inventoried obligations at their actual demonstrated maturity. A tree entry does not establish a functioning backend; a kinematic animation or scripted successful receipt is not physics. The DimSim public client behavior gets an Engram-owned equivalent. Homewalk reconstructed geometry needs independent geometric/scene qualification and must not leak evaluation ground truth into policy input. [Native bundle: `docs/08_HARDWARE_SIMULATION.md`; D21/D22 source-register notes.]

The dependency register has nine categories: runtime; planning; odometry; models; simulation; media; hardware; data; approved DimOS source ports. Every category is `NOT_YET_APPROVED` for frozen versions. The supplied material says the DimOS root declares Apache-2.0 but expressly does not treat that declaration as licensing all files, model weights, SDKs, datasets, scenes, codecs or external algorithms. FAST-LIO2 and Point-LIO require separate copyleft/linking review. Source porting requires exact source/commit/blob, origin license/notices, modifications and target mapping. This analysis records the bundle's stated release obligations; it does not provide a new legal determination or independently certify upstream licenses. [Native bundle: `dependency_register.json`; `docs/12_LICENSE_SECURITY_OPERATIONS.md`; `source_register.json` D05/D33/D34/X01.]

## Gaps and reconciliation decisions for the new spec

| Finding | Concrete consequence | Required planning treatment |
|---|---|---|
| Upstream full checkout audit was not performed | Registry equality is equality with a transcribed seed; unregistered APIs/extras/native/backend/asset paths can add work | G0 retains exact pinned per-file source and public-symbol census, reviewed blob dispositions and delta ownership |
| Many source references are live docs or repository trees | C++/model/simulator/optional backend behavior is not fully specified by a directory list | Freeze required artifacts and inspect actual symbols before individual task implementation |
| Registry routing is name/domain based | Examples: `fast-lio2` is routed HW/IO/REC/RT without MAP; `point-cloud-self-filter` only IO/RT; planner names can overinclude NAV | Compile each actual upstream child graph and refine per-capability/task evidence links |
| Domain-wide mapping overstates precision | One blueprint can currently link every hardware capability in HW rather than its exact embodiment | Keep all 312 names, replace coarse routing with exact recipe/module/host/mode obligations |
| 225 tasks use generic implementation templates | Draft file names and pytest selectors are proposed, sometimes awkward for Rust recorder or C++ SDK implementation | Reuse actual repository paths and runners; define bounded vertical slices and resource owners |
| Internal DAG ignores external completion in earliest-wave calculation | Wave readiness cannot imply E-task acceptance or physical approval | Use integrated dependency and evidence gates; retain interface-only bounded assignments explicitly |
| 19 integrators depend on all family tasks | Full-family integration can block on a single unavailable device long after software reference path is useful | Add named partial profile releases while keeping full-family integrators open |
| Full DEV and cross-language/evaluation tasks appear late | Deferring install, traceability, golden vectors or negative cases until G6 would add avoidable risk | Build early slices at G0/G1 and retain broader final campaigns |
| Schema validation omits many semantic checks | Parseable lease/payload/profile/receipt is not trusted, current, bounded or valid | Promote contracts with a semantic enforcement checklist, conformance fixtures and responsible service ownership |
| Schema/narrative omissions | Receipt states, temporal uncertainty, model refs, service descriptors and upload/session protocols need exact binding | Treat draft schema names as seam proposals; accepted canonical contracts continue to win |
| Browser/native transport details can drift | Historical LCM, memory2, read-only browser prose and removed components conflict with newer source | Pinned source wins; Zenoh default, opt-in LCM, bounded legacy import mapping, explicit intentional deviations |
| Physical/mapping/model quality remains unmeasured | Contract success cannot establish geometry, identity, safe stop, grasp success, latency or real usefulness | Allocate recorded geometry, live-model held-out trials, actual physics and exact hardware campaigns |
| Scope goes beyond upstream imitation-learning evidence | Dataset export is not a universal robot-policy trainer; agent conversation is not fleet ownership | Keep external training handoff and reviewed model promotion distinct; deterministic fleet baseline first |
| Stored bundle receipt predates manifest closure | `file_manifest` says `NOT_PRESENT_YET` although a manifest is present | Retain old receipt; produce an additive planning integrity check, never relabel it current runtime evidence |

Source anchors: native `README.md`, “Coverage boundary”; `parity/registry_parity.jsonl`; `parity/REGISTRY_INDEX.md`; `tasks/agent_tasks.jsonl`; `tasks/build_order.json`; `schemas/README_INDEX.json`; `evidence/bundle_validation.json`; `tools/audit_upstream.py`; `tools/validate_bundle.py`.

The source-audit tool itself is only a census helper. It verifies HEAD and registry blob, parses literal registries, lists tracked paths, optionally extracts public Python names and checks reviewed dispositions. It does not semantically review methods or inspect all non-Python language APIs. Its strict disposition check verifies known capability links but does not itself require concrete test links, despite the narrative source-closure rule. The planning validator checks IDs/DAG/links/transcribed parity/schema syntax/examples/closed HTTP requests and manifest hashes; it does not validate the actual hardware matrix's successful behavior or completeness of acceptance against every requirement. Keep human/source review and execution evidence as separate obligations.

## Complete capability coverage inventory

All source capability IDs are retained below. The task is the same suffix with `NP-` replacing `CAP-`. Gate assignment is a planning grouping of primary behavior; G6 remains required for full breadth. Source requirements and acceptance text remain in the untouched native `CAPABILITY_CATALOG.md` at the heading named in the first column and in `capabilities.jsonl` at the corresponding ID. No row below implies implementation completion.

| Capability ID | Full source title | Primary native gate |
|---|---|---|
| CAP-GOV-01 | Pinned upstream census | G0 |
| CAP-GOV-02 | Existing Engram reconciliation | G0 |
| CAP-GOV-03 | Native ownership boundary | G0 |
| CAP-GOV-04 | License and artifact register | G0 |
| CAP-GOV-05 | Normative interface promotion | G0 |
| CAP-GOV-06 | Mode and capability qualification | G0 |
| CAP-GOV-07 | Threat and fault model | G0 |
| CAP-GOV-08 | Release claims policy | G0 |
| CAP-RT-01 | Module descriptors | G1 |
| CAP-RT-02 | Typed port and stream API | G1 |
| CAP-RT-03 | Application compiler | G1 |
| CAP-RT-04 | Autoconnect and explicit remapping | G1 |
| CAP-RT-05 | Configuration precedence | G1 |
| CAP-RT-06 | Namespaced multi-instance graphs | G1 |
| CAP-RT-07 | Supervisor and worker placement | G1 |
| CAP-RT-08 | Lifecycle and restart policy | G1 |
| CAP-RT-09 | RPC and structural service discovery | G1 |
| CAP-RT-10 | Plugin discovery | G1 |
| CAP-RT-11 | Rust and C++ native SDKs | G1 |
| CAP-RT-12 | Application graph and attach API | G1 |
| CAP-IO-01 | Canonical sample headers | G1 |
| CAP-IO-02 | Geometry and sensor types | G1 |
| CAP-IO-03 | Zenoh data plane | G1 |
| CAP-IO-04 | LCM compatibility transport | G1 |
| CAP-IO-05 | Shared-memory payloads | G1 |
| CAP-IO-06 | DDS and ROS 2 bridges | G1 |
| CAP-IO-07 | Additional transport reconciliation | G1 |
| CAP-IO-08 | Clock and temporal alignment | G1 |
| CAP-IO-09 | Transform graph | G1 |
| CAP-IO-10 | Codec and framing registry | G1 |
| CAP-IO-11 | Backpressure and cancellation | G1 |
| CAP-IO-12 | Transport diagnostics | G1 |
| CAP-REC-01 | Multi-stream recorder | G1 |
| CAP-REC-02 | Native high-throughput recorder | G1 |
| CAP-REC-03 | Crash recovery and partial artifacts | G1 |
| CAP-REC-04 | Replay clock and isolation | G1 |
| CAP-REC-05 | Queryable observation streams | G1 |
| CAP-REC-06 | Embedding and quality pipelines | G1 |
| CAP-REC-07 | Storage backends and indexing | G1 |
| CAP-REC-08 | Recording catalog and imports | G1 |
| CAP-REC-09 | Evidence admission bridge | G1 |
| CAP-MODEL-01 | Model artifact registry | G2 |
| CAP-MODEL-02 | Text-agent providers | G2 |
| CAP-MODEL-03 | Vision-language providers | G2 |
| CAP-MODEL-04 | Embedding providers | G2 |
| CAP-MODEL-05 | Segmentation providers | G2 |
| CAP-MODEL-06 | Audio providers | G2 |
| CAP-MODEL-07 | Resource and inference scheduling | G2 |
| CAP-MODEL-08 | Model-run evidence and evaluation | G2 |
| CAP-PER-01 | Camera normalization and synchronization | G2 |
| CAP-PER-02 | 2D detection and tracking | G2 |
| CAP-PER-03 | 3D lifting and geometric objects | G2 |
| CAP-PER-04 | Scene object registration | G2 |
| CAP-PER-05 | Persistent visual identity gallery | G2 |
| CAP-PER-06 | Presence and absence reasoning | G2 |
| CAP-PER-07 | Temporal video memory proposer | G2 |
| CAP-PER-08 | Fiducials and calibration | G2 |
| CAP-PER-09 | People and target following perception | G2 |
| CAP-PER-10 | Canonical identity proposal bridge | G2 |
| CAP-MAP-01 | Voxel and occupancy mapping | G2 |
| CAP-MAP-02 | Column-carving and height costmaps | G2 |
| CAP-MAP-03 | Ray-traced and native voxel mapping | G2 |
| CAP-MAP-04 | Lidar inertial odometry modules | G2 |
| CAP-MAP-05 | Visual SLAM path | G2 |
| CAP-MAP-06 | Premap and pose-graph optimization | G2 |
| CAP-MAP-07 | Relocalization and map alignment | G2 |
| CAP-MAP-08 | OSM and external geospatial adapters | G2 |
| CAP-MAP-09 | Map catalog and distribution | G2 |
| CAP-MAP-10 | Traversability proposal integration | G2 |
| CAP-CTRL-01 | Effect capability and control lease | G3 |
| CAP-CTRL-02 | Single command arbiter | G3 |
| CAP-CTRL-03 | Actuator-side stale-command guard | G3 |
| CAP-CTRL-04 | Durable dispatch reservation | G3 |
| CAP-CTRL-05 | Cancellation and stopping semantics | G3 |
| CAP-CTRL-06 | Measured state and limits | G3 |
| CAP-CTRL-07 | Task and multi-group coordinator | G3 |
| CAP-CTRL-08 | Trajectory lifecycle | G3 |
| CAP-CTRL-09 | Effect evidence reconciliation | G3 |
| CAP-CTRL-10 | Controller test harness and tuning | G3 |
| CAP-NAV-01 | Goal API and movement manager | G3 |
| CAP-NAV-02 | Replanning A-star | G3 |
| CAP-NAV-03 | Local planner and obstacle response | G3 |
| CAP-NAV-04 | Path-following controller families | G3 |
| CAP-NAV-05 | 3D and MLS navigation | G3 |
| CAP-NAV-06 | Frontier exploration | G3 |
| CAP-NAV-07 | Patrolling and coverage | G3 |
| CAP-NAV-08 | Semantic and bounding-box navigation | G3 |
| CAP-NAV-09 | Person-following behavior | G3 |
| CAP-NAV-10 | GPS and external route skills | G3 |
| CAP-NAV-11 | Navigation evidence and recovery | G3 |
| CAP-MAN-01 | Robot model and planning groups | G3 |
| CAP-MAN-02 | Independent backend selection | G3 |
| CAP-MAN-03 | RoboPlan and Drake planning paths | G3 |
| CAP-MAN-04 | Pink and Pinocchio inverse kinematics | G3 |
| CAP-MAN-05 | Cartesian servo and joint trajectory control | G3 |
| CAP-MAN-06 | Collision world and robot self-filtering | G3 |
| CAP-MAN-07 | Grasp candidate generators | G3 |
| CAP-MAN-08 | Pick-and-place procedures | G3 |
| CAP-MAN-09 | Dual-arm and mobile manipulation | G3 |
| CAP-MAN-10 | Planning visualization and review | G3 |
| CAP-MEM-01 | Preserve existing canonical domain | G2; G3/G5 downstream |
| CAP-MEM-02 | Qualified live source admission | G2; G3/G5 downstream |
| CAP-MEM-03 | Bitemporal correction semantics | G2; G3/G5 downstream |
| CAP-MEM-04 | Identity and relationship continuity | G2; G3/G5 downstream |
| CAP-MEM-05 | Freshness-aware context compilation | G2; G3/G5 downstream |
| CAP-MEM-06 | Action-linked memory usage | G2; G3/G5 downstream |
| CAP-MEM-07 | Procedure registry and binding | G2; G3/G5 downstream |
| CAP-MEM-08 | Operational correction lifecycle | G2; G3/G5 downstream |
| CAP-MEM-09 | Revocation and retention propagation | G2; G3/G5 downstream |
| CAP-MEM-10 | Cross-session and cross-robot memory | G2; G3/G5 downstream |
| CAP-AG-01 | Agent sessions and provider adapters | G4 |
| CAP-AG-02 | Skill manifests and discovery | G4 |
| CAP-AG-03 | MCP server and client | G4 |
| CAP-AG-04 | Built-in robot skill families | G4 |
| CAP-AG-05 | Multimodal tool results | G4 |
| CAP-AG-06 | Tool streams and reactive workflows | G4 |
| CAP-AG-07 | Multi-agent scheduling | G4 |
| CAP-AG-08 | Prompt-injection and proposal isolation | G4 |
| CAP-AG-09 | Agent trace and evaluation controls | G4 |
| CAP-TEL-01 | Keyboard and joystick control | G4 |
| CAP-TEL-02 | Phone teleoperation | G4 |
| CAP-TEL-03 | Quest controllers and hand tracking | G4 |
| CAP-TEL-04 | WebRTC hosted-equivalent sessions | G4 |
| CAP-TEL-05 | Multi-camera, audio and map streams | G4 |
| CAP-TEL-06 | Session ownership and takeover | G4 |
| CAP-TEL-07 | Deadman and stop chain | G4 |
| CAP-TEL-08 | Command acknowledgments | G4 |
| CAP-TEL-09 | Teleoperation recording and reports | G4 |
| CAP-TEL-10 | Optional posture and gesture actions | G4 |
| CAP-WEB-01 | Self-hosted relay and browser transport | G4 |
| CAP-WEB-02 | Reliable versus latest channels | G4 |
| CAP-WEB-03 | Dynamic robot and channel manifests | G4 |
| CAP-WEB-04 | Interest and subscription management | G4 |
| CAP-WEB-05 | Browser SDK and React hooks | G4 |
| CAP-WEB-06 | Custom codecs and panels | G4 |
| CAP-WEB-07 | Acknowledged shared publication | G4 |
| CAP-WEB-08 | Exclusive publication leases | G4 |
| CAP-WEB-09 | Operator cockpit | G4 |
| CAP-WEB-10 | Inspector integration | G4 |
| CAP-WEB-11 | Remote security and browser qualification | G4 |
| CAP-SIM-01 | Simulator contract and mode isolation | G3 |
| CAP-SIM-02 | MuJoCo engine and shared-memory path | G3 |
| CAP-SIM-03 | Go2 and G1 simulation profiles | G3 |
| CAP-SIM-04 | Manipulator and mobile-manipulator simulation | G3 |
| CAP-SIM-05 | DimSim-equivalent interactive scene service | G3 |
| CAP-SIM-06 | Unity and other simulator paths | G3 |
| CAP-SIM-07 | Scene package schema and loaders | G3 |
| CAP-SIM-08 | Scene cooking pipeline | G3 |
| CAP-SIM-09 | Fault injection and observation separation | G3 |
| CAP-DATA-01 | Episode collection state machine | G5 |
| CAP-DATA-02 | Time alignment and resampling | G5 |
| CAP-DATA-03 | LeRobot v3 export and inspection | G5 |
| CAP-DATA-04 | HDF5 export and inspection | G5 |
| CAP-DATA-05 | Action semantics contract | G5 |
| CAP-DATA-06 | Training-system handoff | G5 |
| CAP-DATA-07 | Consent, deletion and dataset provenance | G5 |
| CAP-OBS-01 | Structured runtime telemetry | G1; expanded G4/G6 |
| CAP-OBS-02 | Transport and resource monitors | G1; expanded G4/G6 |
| CAP-OBS-03 | Incident and attempt timeline | G1; expanded G4/G6 |
| CAP-OBS-04 | Failure case and use-case catalog | G1; expanded G4/G6 |
| CAP-OBS-05 | Passive and interactive evaluations | G1; expanded G4/G6 |
| CAP-OBS-06 | Operator reports and export | G1; expanded G4/G6 |
| CAP-HW-01 | Universal driver lifecycle | G2 sensors; G5 exact devices |
| CAP-HW-02 | Go2 platform | G2 sensors; G5 exact devices |
| CAP-HW-03 | G1 platform | G2 sensors; G5 exact devices |
| CAP-HW-04 | B1 platform | G2 sensors; G5 exact devices |
| CAP-HW-05 | Spot platform | G2 sensors; G5 exact devices |
| CAP-HW-06 | Deep Robotics M20 platform | G2 sensors; G5 exact devices |
| CAP-HW-07 | Galaxea R1 Pro platform | G2 sensors; G5 exact devices |
| CAP-HW-08 | Alfred and Flowbase mobile bases | G2 sensors; G5 exact devices |
| CAP-HW-09 | xArm6 and xArm7 | G2 sensors; G5 exact devices |
| CAP-HW-10 | Piper manipulator | G2 sensors; G5 exact devices |
| CAP-HW-11 | Galaxea A1Z manipulator | G2 sensors; G5 exact devices |
| CAP-HW-12 | A750 manipulator | G2 sensors; G5 exact devices |
| CAP-HW-13 | OpenArm and Damiao motors | G2 sensors; G5 exact devices |
| CAP-HW-14 | OpenYam and dual OpenYam | G2 sensors; G5 exact devices |
| CAP-HW-15 | Mixed arm and mobile assemblies | G2 sensors; G5 exact devices |
| CAP-HW-16 | MAVLink and source drone profiles | G2 sensors; G5 exact devices |
| CAP-HW-17 | Generic and GStreamer cameras | G2 sensors; G5 exact devices |
| CAP-HW-18 | RealSense and ZED cameras | G2 sensors; G5 exact devices |
| CAP-HW-19 | Livox Mid360 and virtual lidar | G2 sensors; G5 exact devices |
| CAP-HW-20 | Force/torque and auxiliary sensors | G2 sensors; G5 exact devices |
| CAP-HW-21 | Embodiment artifacts and calibration | G2 sensors; G5 exact devices |
| CAP-HW-22 | Hardware qualification campaigns | G2 sensors; G5 exact devices |
| CAP-FLEET-01 | Multiple independent robots | G5 |
| CAP-FLEET-02 | Broadcast control parity | G5 |
| CAP-FLEET-03 | Shared world observations | G5 |
| CAP-FLEET-04 | Task commitments and handoff | G5 |
| CAP-FLEET-05 | Cross-embodiment procedures | G5 |
| CAP-FLEET-06 | Team-level evaluation | G5 |
| CAP-DEV-01 | Unified Engram CLI | G1 install/CLI; G5/G6 full |
| CAP-DEV-02 | Runtime plugin SDK packaging | G1 install/CLI; G5/G6 full |
| CAP-DEV-03 | Reproducible host profiles | G1 install/CLI; G5/G6 full |
| CAP-DEV-04 | Data and model artifact acquisition | G1 install/CLI; G5/G6 full |
| CAP-DEV-05 | Cloud data and identity equivalent | G1 install/CLI; G5/G6 full |
| CAP-DEV-06 | Service deployment and operations | G1 install/CLI; G5/G6 full |
| CAP-DEV-07 | Documentation and examples | G1 install/CLI; G5/G6 full |
| CAP-DEV-08 | Supply-chain and resource gates | G1 install/CLI; G5/G6 full |
| CAP-VAL-01 | Cross-language contract qualification | G6; earlier seam checks |
| CAP-VAL-02 | Source-to-native registry closure | G6; earlier seam checks |
| CAP-VAL-03 | Non-regression of canonical memory | G6; earlier seam checks |
| CAP-VAL-04 | Fault and adversarial campaign | G6; earlier seam checks |
| CAP-VAL-05 | Native clean-install campaign | G6; earlier seam checks |
| CAP-VAL-06 | Full recipe qualification campaign | G6; earlier seam checks |
| CAP-VAL-07 | Parity benchmark campaign | G6; earlier seam checks |
| CAP-VAL-08 | Release evidence and maintainer signoff | G6; earlier seam checks |

## Complete work-package wave inventory

The 206 capability tasks above plus the 19 `-90` subsystem integrators below account for all 225 source tasks. Every ID is retained. Primary gate ownership follows its domain in the preceding table; a row containing several domains feeds several product gates. `W0`–`W13` are the source graph's dependency waves, **not weeks**. The proposed integrated schedule must add external E-task/contract/hardware acceptance dependencies before calling work ready.

| Source wave | Task count | Exact task IDs |
|---|---:|---|
| W0 | 1 | NP-GOV-01 |
| W1 | 7 | NP-GOV-02, NP-GOV-03, NP-GOV-04, NP-GOV-05, NP-GOV-06, NP-GOV-07, NP-GOV-08 |
| W2 | 1 | NP-RT-01 |
| W3 | 12 | NP-IO-01, NP-RT-02, NP-RT-03, NP-RT-04, NP-RT-05, NP-RT-06, NP-RT-07, NP-RT-08, NP-RT-09, NP-RT-10, NP-RT-11, NP-RT-12 |
| W4 | 14 | NP-IO-02, NP-IO-03, NP-IO-04, NP-IO-05, NP-IO-06, NP-IO-07, NP-IO-08, NP-IO-09, NP-IO-10, NP-IO-11, NP-IO-12, NP-MODEL-01, NP-REC-01, NP-RT-90 |
| W5 | 20 | NP-CTRL-01, NP-IO-90, NP-MAP-01, NP-MODEL-02, NP-MODEL-03, NP-MODEL-04, NP-MODEL-05, NP-MODEL-06, NP-MODEL-07, NP-MODEL-08, NP-OBS-01, NP-PER-01, NP-REC-02, NP-REC-03, NP-REC-04, NP-REC-05, NP-REC-06, NP-REC-07, NP-REC-08, NP-REC-09 |
| W6 | 36 | NP-CTRL-02, NP-CTRL-05, NP-CTRL-06, NP-CTRL-07, NP-CTRL-10, NP-HW-01, NP-MAN-01, NP-MAP-02, NP-MAP-03, NP-MAP-04, NP-MAP-05, NP-MAP-06, NP-MAP-07, NP-MAP-08, NP-MAP-09, NP-MAP-10, NP-MEM-01, NP-MODEL-90, NP-NAV-01, NP-OBS-02, NP-OBS-03, NP-OBS-04, NP-OBS-05, NP-OBS-06, NP-PER-02, NP-PER-03, NP-PER-04, NP-PER-05, NP-PER-06, NP-PER-07, NP-PER-08, NP-PER-09, NP-PER-10, NP-REC-90, NP-SIM-01, NP-TEL-01 |
| W7 | 73 | NP-AG-01, NP-CTRL-03, NP-CTRL-04, NP-CTRL-08, NP-DATA-01, NP-HW-02, NP-HW-03, NP-HW-04, NP-HW-05, NP-HW-06, NP-HW-07, NP-HW-08, NP-HW-09, NP-HW-10, NP-HW-11, NP-HW-12, NP-HW-13, NP-HW-14, NP-HW-15, NP-HW-16, NP-HW-17, NP-HW-18, NP-HW-19, NP-HW-20, NP-HW-21, NP-HW-22, NP-MAN-02, NP-MAN-03, NP-MAN-04, NP-MAN-05, NP-MAN-06, NP-MAN-07, NP-MAN-08, NP-MAN-09, NP-MAN-10, NP-MAP-90, NP-MEM-02, NP-MEM-03, NP-MEM-04, NP-MEM-06, NP-MEM-07, NP-MEM-08, NP-MEM-09, NP-MEM-10, NP-NAV-02, NP-NAV-03, NP-NAV-04, NP-NAV-05, NP-NAV-06, NP-NAV-07, NP-NAV-08, NP-NAV-09, NP-NAV-10, NP-NAV-11, NP-OBS-90, NP-PER-90, NP-SIM-02, NP-SIM-03, NP-SIM-04, NP-SIM-05, NP-SIM-06, NP-SIM-07, NP-SIM-08, NP-SIM-09, NP-TEL-02, NP-TEL-03, NP-TEL-04, NP-TEL-05, NP-TEL-07, NP-TEL-08, NP-TEL-09, NP-TEL-10, NP-WEB-01 |
| W8 | 28 | NP-AG-02, NP-AG-04, NP-AG-05, NP-AG-06, NP-AG-07, NP-AG-08, NP-AG-09, NP-CTRL-09, NP-DATA-02, NP-DATA-05, NP-DATA-06, NP-DATA-07, NP-DEV-01, NP-FLEET-01, NP-HW-90, NP-MAN-90, NP-MEM-05, NP-NAV-90, NP-SIM-90, NP-TEL-06, NP-WEB-02, NP-WEB-03, NP-WEB-04, NP-WEB-05, NP-WEB-06, NP-WEB-09, NP-WEB-10, NP-WEB-11 |
| W9 | 20 | NP-AG-03, NP-CTRL-90, NP-DATA-03, NP-DATA-04, NP-DEV-02, NP-DEV-03, NP-DEV-04, NP-DEV-05, NP-DEV-06, NP-DEV-07, NP-DEV-08, NP-FLEET-02, NP-FLEET-03, NP-FLEET-04, NP-FLEET-05, NP-FLEET-06, NP-MEM-90, NP-TEL-90, NP-VAL-01, NP-WEB-07 |
| W10 | 7 | NP-AG-90, NP-DATA-90, NP-DEV-90, NP-FLEET-90, NP-VAL-03, NP-VAL-04, NP-WEB-08 |
| W11 | 1 | NP-WEB-90 |
| W12 | 4 | NP-VAL-02, NP-VAL-05, NP-VAL-06, NP-VAL-07 |
| W13 | 1 | NP-VAL-08 |

Each `NP-*-90` requires the full subsystem to run through the application compiler, every mapped registry entry to retain conformance/runtime status, a frozen combined revision and failure-injection evidence. Missing platforms remain `NOT_RUN`; partial evidence does not close all-mode parity. GOV and VAL have no `-90` integrators. [Native bundle: `tasks/agent_tasks.jsonl`, each `-90` row.]

## Complete scenario-to-gate inventory

These rows retain all 57 original scenario IDs/titles and evidence classes. The gate is an analysis assignment; scenarios should be exercised as early as the appropriate seam exists and rerun at the combined release revision. Each original Given/When/Then remains authoritative in the untouched `acceptance/scenarios.jsonl`. Full profile expansion and the 149 capabilities without direct scenario rows remain obligations.

| Scenario ID | Full source title | Evidence class | Capability | Primary gate |
|---|---|---|---|---|
| AC-NATIVE-001 | Graph collision before launch | CONTRACT | CAP-RT-04 | G1 |
| AC-NATIVE-002 | Resolved config agreement | CONTRACT | CAP-RT-05 | G1 |
| AC-NATIVE-003 | Plugin discovery isolation | CONTRACT | CAP-RT-10 | G1 |
| AC-NATIVE-004 | Worker crash containment | MOCK | CAP-RT-07 | G1 |
| AC-NATIVE-005 | Cross-robot namespace | CONTRACT | CAP-RT-06 | G1 |
| AC-NATIVE-006 | Cross-language messages | CONTRACT | CAP-IO-02 | G1 |
| AC-NATIVE-007 | Slow image consumer | MOCK | CAP-IO-03 | G1 |
| AC-NATIVE-008 | Shared memory generation | MOCK | CAP-IO-05 | G1 |
| AC-NATIVE-009 | Nearest TF versus wait | CONTRACT | CAP-IO-09 | G1 |
| AC-NATIVE-010 | Capture clock reset | REPLAY | CAP-IO-08 | G1 |
| AC-NATIVE-011 | Corrupt media boundary | CONTRACT | CAP-IO-10 | G1 |
| AC-NATIVE-012 | SQLite and MCAP equivalence | REPLAY | CAP-REC-01 | G1 |
| AC-NATIVE-013 | Recorder crash prefix | MOCK | CAP-REC-03 | G1 |
| AC-NATIVE-014 | Native recorder compatibility | REPLAY | CAP-REC-02 | G1 |
| AC-NATIVE-015 | Replay cannot actuate | REPLAY | CAP-REC-04 | G1 |
| AC-NATIVE-016 | Backfill-tail boundary | MOCK | CAP-REC-05 | G1 |
| AC-NATIVE-017 | Embedding incompatibility | CONTRACT | CAP-MODEL-04 | G2 |
| AC-NATIVE-018 | Bad VLM output | MOCK | CAP-MODEL-03 | G2 |
| AC-NATIVE-019 | Private local model profile | MOCK | CAP-MODEL-02 | G2 |
| AC-NATIVE-020 | RGB-D calibration mismatch | REPLAY | CAP-PER-01 | G2 |
| AC-NATIVE-021 | Look-alike identity | REPLAY | CAP-PER-05 | G2 |
| AC-NATIVE-022 | Occlusion versus absence | REPLAY | CAP-PER-06 | G2 |
| AC-NATIVE-023 | Correlated evidence | CONTRACT | CAP-MEM-02 | G2–G5 |
| AC-NATIVE-024 | Unknown occupancy | REPLAY | CAP-MAP-02 | G2 |
| AC-NATIVE-025 | Relocalization near tie | REPLAY | CAP-MAP-07 | G2 |
| AC-NATIVE-026 | Scene and frame cache drift | CONTRACT | CAP-MAP-09 | G2 |
| AC-NATIVE-027 | Dual control ownership | MOCK | CAP-CTRL-02 | G3 |
| AC-NATIVE-028 | Delayed command after stop | MOCK | CAP-CTRL-03 | G3 |
| AC-NATIVE-029 | Ambiguous dispatch crash | MOCK | CAP-CTRL-04 | G3 |
| AC-NATIVE-030 | Partial cancellation effects | PHYSICS | CAP-CTRL-09 | G3 |
| AC-NATIVE-031 | Navigation obstacle change | PHYSICS | CAP-NAV-02 | G3 |
| AC-NATIVE-032 | Unreachable goal | PHYSICS | CAP-NAV-06 | G3 |
| AC-NATIVE-033 | Semantic stale target | REPLAY | CAP-NAV-08 | G3 |
| AC-NATIVE-034 | Lost person target | PHYSICS | CAP-NAV-09 | G3 |
| AC-NATIVE-035 | IK failure and stale state | PHYSICS | CAP-MAN-04 | G3 |
| AC-NATIVE-036 | Preview-dispatch identity | CONTRACT | CAP-MAN-10 | G3 |
| AC-NATIVE-037 | Measured grasp effect | PHYSICS | CAP-MAN-08 | G3 |
| AC-NATIVE-038 | Quest re-engagement | MOCK | CAP-TEL-03 | G4 |
| AC-NATIVE-039 | Browser focus loss | MOCK | CAP-TEL-01 | G4 |
| AC-NATIVE-040 | Relay death | MOCK | CAP-TEL-07 | G4 |
| AC-NATIVE-041 | Frozen browser backpressure | MOCK | CAP-WEB-02 | G4 |
| AC-NATIVE-042 | Hostile browser origin | CONTRACT | CAP-WEB-11 | G4 |
| AC-NATIVE-043 | Publish policy separation | CONTRACT | CAP-WEB-07 | G4 |
| AC-NATIVE-044 | Native relay independence | MOCK | CAP-WEB-01 | G4 |
| AC-NATIVE-045 | Simulation oracle isolation | PHYSICS | CAP-SIM-09 | G3 |
| AC-NATIVE-046 | Composed scene mismatch | CONTRACT | CAP-SIM-07 | G3 |
| AC-NATIVE-047 | Dataset action labels | REPLAY | CAP-DATA-05 | G5 |
| AC-NATIVE-048 | Dataset alignment leakage | REPLAY | CAP-DATA-02 | G5 |
| AC-NATIVE-049 | Late correction history | CONTRACT | CAP-MEM-03 | G2–G5 |
| AC-NATIVE-050 | Revoked cached context | MOCK | CAP-MEM-09 | G2–G5 |
| AC-NATIVE-051 | Cross-robot procedure mismatch | PHYSICS | CAP-MEM-07 | G2–G5 |
| AC-NATIVE-052 | Interrupted fleet handoff | PHYSICS | CAP-FLEET-04 | G5 |
| AC-NATIVE-053 | Blind evaluation control | REPLAY | CAP-OBS-05 | G6 |
| AC-NATIVE-054 | Cloud upload scope | MOCK | CAP-DEV-05 | G5/G6 |
| AC-NATIVE-055 | Clean native install | CONTRACT | CAP-DEV-02 | G5/G6 |
| AC-NATIVE-056 | Physical stop qualification | HARDWARE | CAP-HW-22 | G5 |
| AC-NATIVE-057 | Full source closure | CONTRACT | CAP-VAL-02 | G6 |

## Complete draft HTTP operation inventory

All are `PROPOSED_NOT_IMPLEMENTED` and use `actorToken` bearer authentication. Successful GETs return a scoped `ReadEnvelope`; POSTs return `202` `OperationReceipt`, explicitly not establishing physical effects. Common 400/403/409/503 errors use `ErrorEnvelope`; detailed operation errors still need promotion. Paths below omit the common `/native-draft/v1` prefix. [Native bundle: `schemas/openapi.native-draft.json`, `paths` and `components`.]

| Method/path | Operation ID | Required permission | Primary gate |
|---|---|---|---|
| GET /applications | listApplications | READ_RUNTIME | G1; applicable execution G3 |
| POST /applications/compile | compileApplication | COMPILE_APPLICATION | G1; applicable execution G3 |
| POST /runs | startRun | START_APPLICATION | G1; applicable execution G3 |
| GET /runs/{run_id} | getRun | READ_RUNTIME | G1; applicable execution G3 |
| POST /runs/{run_id}/stop | stopRun | STOP_APPLICATION | G1; applicable execution G3 |
| GET /modules | listModules | READ_RUNTIME | G1; applicable execution G3 |
| GET /streams | listStreams | READ_STREAMS | G1; applicable execution G3 |
| GET /recordings | listRecordings | READ_EVIDENCE | G1; applicable execution G3 |
| POST /recordings | startRecording | RECORD_EVIDENCE | G1; applicable execution G3 |
| GET /recordings/{recording_id} | inspectRecording | READ_EVIDENCE | G1; applicable execution G3 |
| GET /skills | listSkills | READ_SKILLS | G4 |
| POST /skills/{skill_id}/invoke | invokeSkill | INVOKE_SKILL | G4 |
| GET /executions/{execution_id} | getExecution | READ_EXECUTION | G3 |
| POST /executions/{execution_id}/cancel | cancelExecution | CANCEL_EXECUTION | G3 |
| POST /robots/{robot_id}/leases | acquireControlLease | ACQUIRE_CONTROL | G3 |
| POST /robots/{robot_id}/commands | dispatchCommand | COMMAND_EFFECT | G3 |
| GET /maps | listMaps | READ_MAP | G2 |
| GET /scenes | listScenes | READ_SCENE | G3 |
| GET /models | listModels | READ_MODEL | G2 |
| POST /datasets/build | buildDataset | EXPORT_DATA | G5/G6 |
| POST /evals/runs | runEvaluation | RUN_EVAL | G3 physics; expanded G5/G6 |
| GET /fleet/tasks | listFleetTasks | READ_TASK | G5/G6 |
| POST /fleet/tasks/{task_id}/handoff | handoffTask | HANDOFF_TASK | G5/G6 |
| POST /uploads | createUpload | UPLOAD_EVIDENCE | G5/G6 |
| GET /uploads/{upload_id} | getUpload | READ_UPLOAD | G5/G6 |

## Complete hardware-family inventory

All six qualification columns in every source row—schema, driver contract, replay, physics, physical, site deployment—are `NOT_RUN`. Sensor-only support first contributes to G2; full exact physical tuples belong to G5 and complete registry qualification to G6. Every row also links CAP-HW-01, CAP-HW-21 and CAP-HW-22 for lifecycle, embodiment/calibration and qualification. These are the 21 seed rows, not 21 already available robots. [Native bundle: `parity/hardware_matrix.json`.]

| Source row | Family | Feature scope | Transport / SDK | Specific capability |
|---|---|---|---|---|
| go2 | Go2 | base, lidar, camera, posture, navigation | WebRTC; DDS/SDK2; Zenoh | CAP-HW-02 |
| g1 | G1 | base, humanoid joints, camera, whole-body policy, manipulation | SDK2/DDS; WebRTC; whole-body bridge | CAP-HW-03 |
| b1 | B1 | base, joystick; experimental | source-discovered experimental connection | CAP-HW-04 |
| spot | Spot | high-level motion, observations; experimental | Boston Dynamics SDK | CAP-HW-05 |
| m20 | Deep Robotics M20 | navigation/control integration | M20 connection and camera relay | CAP-HW-06 |
| r1pro | Galaxea R1 Pro | mobile manipulation, navigation, teleop | source adapter | CAP-HW-07 |
| alfred-flowbase | Alfred and Flowbase | mobile bases; split profiles during census | device-specific and generic twist contracts | CAP-HW-08 |
| xarm6 | xArm6 | 6-joint arm, gripper, planning, teleop | xArm SDK | CAP-HW-09 |
| xarm7 | xArm7 | 7-joint arm, gripper, planning, teleop | xArm SDK | CAP-HW-09 |
| piper | Piper | arm/gripper, IK, collection | Piper SDK/CAN | CAP-HW-10 |
| a1z | Galaxea A1Z | arm/gripper, coordinator | source SDK | CAP-HW-11 |
| a750 | A750 | arm control; host restriction must be retained | source platform-specific SDK | CAP-HW-12 |
| openarm | OpenArm | single/dual arm and gripper | explicit Damiao/CAN mappings | CAP-HW-13 |
| openyam | OpenYam and dual OpenYam | single/dual manipulation | source SDK and motor interfaces | CAP-HW-14 |
| mixed | Mixed assemblies | dual xArm, Piper/xArm, base+arm | manifest composition | CAP-HW-15 |
| drone | MAVLink and discovered drone variants | telemetry, camera, high-level flight actions; no weaponized scope | MAVLink and vendor profiles subject to census | CAP-HW-16 |
| camera-generic | Generic and GStreamer camera | RGB, encoded streams | OpenCV/GStreamer/system/file | CAP-HW-17 |
| realsense | RealSense RGB-D | RGB/depth/intrinsics/extrinsics | RealSense SDK | CAP-HW-18 |
| zed | ZED | RGB-D and applicable odometry | ZED SDK | CAP-HW-18 |
| mid360 | Livox Mid360 and virtual capture | lidar/IMU, FAST-LIO2 and Point-LIO composition | packet/PCAP/IMU; native odometry modules | CAP-HW-19 |
| aux | Force/torque, IMU, GPS and audio | experimental auxiliary streams; no uninspected driver marked supported | exact drivers discovered in source census | CAP-HW-20 |

## Full bundle read-coverage record

All 55 supplied files were inspected as planning sources. Narrative chapters and full capability requirements/acceptance were read. Large JSONL files were read through complete normalized field inventories and their complete companion catalogs, separating shared boilerplate from per-row content; they were not treated as mere counts. All 206 non-integration task objectives and acceptance lists were compared with their capability contracts and matched. All 312 registry names/domain assignments were read; their capability sets were confirmed to contain every capability in the assigned domains, and task sets to contain exactly those domains' `-90` integrators. This confirms the mapping's coarse structure and exposes the need for source-graph refinement; it does not establish actual upstream coverage.

The `MASTER_SPEC.md` body is identical to `docs/01`–`docs/12` after removing blank lines and chapter separators. The normalized SHA-256 for each is `efa01c2548db8b68d336f890506c5c3da312d0f194333115d1b08724fcb3187e`. Every standalone schema, the complete HTTP operation/request/component inventory, source/dependency/hardware registers, examples and all supplied tooling source were read. The source bundle's 54-entry manifest was inspected; source-byte integrity verification belongs to the accompanying new planning receipt, not the stale original validator receipt.

No supplied Python tool, product runtime, model, physics engine, test suite or hardware process was run in this read pass. No source code, prior specification, prior test receipt, canonical contract, task graph or ledger was changed. This new planning artifact is the only file written by this analysis lane.

| Source file | Inspection and planning use |
|---|---|
| `CAPABILITY_CATALOG.md` | All 206 capability requirements, acceptance criteria, sources, task IDs and targets read |
| `CODING_AGENT_START_HERE.md` | Complete source read and incorporated into baseline, scope, handoff or coverage analysis |
| `MASTER_SPEC.md` | All 12 chapters; exact normalized equivalence to full standalone chapters verified |
| `README.md` | Complete source read and incorporated into baseline, scope, handoff or coverage analysis |
| `SOURCES.md` | All 42 source entries and review/pin/qualification boundaries read; upstream claims remain independently unverified |
| `acceptance/scenarios.jsonl` | All 57 Given/When/Then, capability links, classes and evidence/status obligations read |
| `baseline.json` | Complete source read and incorporated into baseline, scope, handoff or coverage analysis |
| `capabilities.jsonl` | All 206 per-ID requirement/acceptance/domain/source/task fields plus unique shared status metadata reviewed |
| `dependency_register.json` | All nine dependency categories and unapproved artifact/license decisions read |
| `docs/01_SCOPE_AND_AUDIT.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/02_ARCHITECTURE.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/03_RUNTIME_IO.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/04_SENSING_PERCEPTION_MAPPING.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/05_CONTROL_NAVIGATION_MANIPULATION.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/06_MEMORY_AGENTS_DATA.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/07_WEB_TELEOP_FLEET.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/08_HARDWARE_SIMULATION.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/09_INTERFACES.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/10_ACCEPTANCE.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/11_EXECUTION_PLAN.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `docs/12_LICENSE_SECURITY_OPERATIONS.md` | Complete chapter read and incorporated into product, gate, interface and acceptance analysis |
| `evidence/bundle_validation.json` | Existing reported result and scope read; no current runtime evidence inferred |
| `evidence/tooling_tests.txt` | Existing reported result and scope read; no current runtime evidence inferred |
| `examples/APPLICATION_RECIPES.md` | Complete example read; conceptual recipes and zero-hash positive/negative structural fixtures only |
| `examples/invalid_effect_module.example.json` | Complete example read; conceptual recipes and zero-hash positive/negative structural fixtures only |
| `examples/module_manifest.example.json` | Complete example read; conceptual recipes and zero-hash positive/negative structural fixtures only |
| `parity/REGISTRY_INDEX.md` | Complete 157 blueprint / 155 module inventory read; not an independent upstream source audit |
| `parity/hardware_matrix.json` | All 21 family profiles, qualification fields and tuple expansion rules read |
| `parity/registry_parity.jsonl` | All 312 mappings through complete registry index and normalized field/link inventories; coarse-domain mapping verified |
| `parity/registry_seed.json` | Complete 157 blueprint / 155 module inventory read; not an independent upstream source audit |
| `parity/source_coverage_rules.json` | Complete source read and incorporated into baseline, scope, handoff or coverage analysis |
| `parity/source_dispositions.example.json` | Complete source read and incorporated into baseline, scope, handoff or coverage analysis |
| `schemas/ApplicationManifest.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/CommandEnvelope.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/CommandReceipt.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/ControlLease.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/DatasetManifest.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/MapArtifact.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/ModelArtifact.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/ModuleManifest.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/QualificationReceipt.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/README_INDEX.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/SampleHeader.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/ScenePackage.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/SkillManifest.schema.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `schemas/openapi.native-draft.json` | Complete draft structural/HTTP contract content read; semantic enforcement and API coverage gaps recorded |
| `source_register.json` | All 42 source entries and review/pin/qualification boundaries read; upstream claims remain independently unverified |
| `tasks/agent_tasks.jsonl` | All 225 tasks: objectives/acceptance, dependencies, external IDs, waves, targets/selectors and shared evidence/completion rules reviewed |
| `tasks/build_order.json` | Complete dependency waves or ownership-lane rules read |
| `tasks/lanes.json` | Complete dependency waves or ownership-lane rules read |
| `tools/audit_upstream.py` | Complete tool source/dependency file read; tools not executed |
| `tools/requirements.txt` | Complete tool source/dependency file read; tools not executed |
| `tools/test_tooling.py` | Complete tool source/dependency file read; tools not executed |
| `tools/validate_bundle.py` | Complete tool source/dependency file read; tools not executed |
| `MANIFEST.sha256.json` | All 54 paths/digests and self-exclusion rule inspected; not a runtime or upstream qualification receipt |

## Inputs the implementation campaign still needs

The integrated product timeline should explicitly reserve: the exact local pinned upstream checkout and completed census; current Engram fixed-revision acceptance; accepted additive contracts/RFCs; actual Homewalk/driver recordings with approved scope and calibration; held-out model/perception datasets; qualified Linux reference compute and optional GPU workers; physics scenes and robot policy assets; exact first mobile-base/manipulator and later device/transport availability; operator test sessions; file/model/SDK/engine/data licensing decisions; and later site/network/deployment access. None should be replaced by invented values, fixed-output stubs or a calendar assumption.

The useful delivery target before full hardware breadth is an independently installable native reference application that can preserve and explain qualified memory across restart, use it in actual-physics tasks, react correctly to changed observations, expose a reliable operator workflow and prove that all command paths honor one current authority boundary. Broader profiles, matched upstream comparisons and production evidence can then be added with explicit retained obligations. Full native parity remains the G6 target, not the name of the first demo.
