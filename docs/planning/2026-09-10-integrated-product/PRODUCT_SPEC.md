# Engram integrated product specification

Version: 0.1 — proposed planning baseline, 10 September 2026.

**Product:** persistent, evidence-grounded memory plus an optional Engram-owned robotics application platform.

**Status:** a new specification for review. This document neither replaces the accepted v1 contracts nor authorizes implementation, physical dispatch, protocol release, policy changes, model promotion or deployment. No earlier specification, report, task status or evidence is superseded by implication.

Companions: [delivery plan](DELIVERY_PLAN.md), [current-state audit](current-state-audit.md), [previous-program crosswalk](prior-buildout-crosswalk.md), [native requirements analysis](native-requirements-analysis.md), and [source inventory](SOURCE_INVENTORY.md).

## 1. Product decision and change in scope

Engram will let a developer retain trustworthy robot experience and use it in applications that can observe, reason, act, recover and improve across sessions and compatible embodiments. A customer can use the memory system with another runtime, or install Engram's native runtime and capability packages to assemble, record, simulate, operate and evaluate a robot application.

The existing product supplies the memory, validation, compilation and authorization substrate. The Homewalk campaign adds a concrete real-capture, fresh-planner, simulated-action and retained-recovery experience. The Native/DimOS specification adds the runtime and broad robotics capabilities needed to own substantially more of that application lifecycle. These are three related scopes with distinct acceptance obligations.

The expanded scope is not a DimOS wrapper. Native means Engram owns supervision, public module interfaces, application composition, skill dispatch, control enforcement, recording, operator interfaces and qualification. Independently reviewed libraries, numerical engines and vendor SDKs are allowed. An installed `dimos` runtime, daemon or Dimensional-hosted service is not a required production dependency.

### 1.1 What changes in the build-out

| Earlier build-out | Integrated product decision proposed here | Consequence for delivery |
|---|---|---|
| Memory API consumed by external planners/runtimes | Keep this product and add optional native application/runtime packages | Preserve independent memory installation and compatibility testing throughout |
| Homewalk owns capture, reconstruction, planner and simulator orchestration | Preserve existing ownership while defining shared Engram runtime/skill contracts | An explicit cross-repository decision is needed before migrating an owner; do not build two authoritative execution systems |
| A bounded simulator adapter extends the software fixture | Add a general native effect gateway, resource arbitration and qualified driver/simulator bindings | The existing fixture remains intact; general physical execution requires a new reviewed contract |
| Reviewed captured observations become durable memory | Add native sensor/model/track inputs through the same admission system | Source-local object tracks do not become a second canonical entity store |
| Inspector explains memory and decisions | Extend/complement it with runtime graph, live streams, operator controls, teleop and fleet sessions | Share identities and trace links; distinguish live state from durable history |
| Three-arm Homewalk memory experiment | Retain it, plus native differential parity and the original flagship benchmark | Three different experiments; one result cannot replace another |
| Finite captured-home demo scope | Add all 206 native capabilities, 225 proposed packages and 312 seeded registry obligations | First releases are smaller milestones within the full scope, not removal of difficult capabilities |

The previous conversational estimate of roughly 40% applied to a smaller and loosely defined product. It is not a baseline for this expanded program. No defensible aggregate percentage exists until the remaining acceptance work has estimates and the source census is closed.

### 1.2 Product outcomes

1. A person teaches or corrects a fact, can inspect the supporting evidence, and gets the appropriate current or historical answer after restart.
2. A new planner retrieves bounded, applicable memory through recorded calls and handles stale, ambiguous or unavailable information explicitly.
3. A developer composes typed modules and runs the same semantic application in declared replay, simulation and separately qualified hardware profiles.
4. A robot task reserves an authorized execution, uses its actual local capabilities, and records observed effects, partial effects or uncertainty.
5. A failed attempt can produce a reviewed, tested strategy that a later session retrieves and rechecks rather than blindly repeating.
6. An operator can inspect, control, stop, reconcile and correct applications without bypassing authorization or losing history.
7. A fleet can transfer task meaning and qualified knowledge while each robot retains its own control limits, bindings and authority.

### 1.3 Users and product surfaces

| User | Primary job | Product surface |
|---|---|---|
| Application developer | Compose sensors, perception, memory and skills; debug deterministic failures | CLI, Python builder, native SDKs, application graph, replay and test profiles |
| Memory integrator | Use canonical memory with an existing robot stack | Existing EMP/API, scoped query/compiler, adapters and durable evidence |
| Homewalk participant/reviewer | Capture a space, teach, inspect identity alternatives and correct mistakes | Homewalk capture/Studio plus linked Engram review and evidence |
| Robot operator | Observe progress, intervene, teleoperate, understand uncertain outcomes | Operator workspace integrated with Inspector and local control status |
| Robotics integrator | Qualify exact hardware, calibration, physics and stop behavior | Driver profiles, preflight, qualification matrix and replay/physics/hardware suites |
| Site/fleet owner | Govern access, deploy and update profiles, recover incidents, compare outcomes | Site operations, task commitments, artifact management and privacy-aware reports |

## 2. Verified starting point

The local `main` checkout was clean at `8488338cd957e4026722558edaf4d3eb5f3de21a` during planning. Local refs and files were inspected; no fresh remote audit or product tests were run. See the [audit](current-state-audit.md) for exact evidence and limitations.

| Baseline | What may be credited | What may not be inferred |
|---|---|---|
| Canonical task graph | 11 DONE foundation tasks out of 172; 161 TODO | TODO does not mean no code exists; DONE task count is not an effort percentage |
| Existing localhost product | Signed Events/evidence, ledger, Claims, bitemporal projection/correction, scoped memory, Decision/Execution/Outcome, software procedure bindings and Inspector demonstrations | Production identity/authorization, physical control, trained model quality or full milestone acceptance |
| Delivered `3efe9691bd0848f99db1f8853d0d029eab524277` | Retained clean fmt/lint/test/persistence evidence, 162 actual PostgreSQL cases, four-language conformance, 256 property histories, seven explicit persistence cases | Later branch behavior or real Homewalk/device/scene/model acceptance |
| Native receiving on main | Original DOCUMENT/MCAP verification, current consent, optional HTTP composition, retained imports ending at REVIEW_PENDING | Complete identity/qualified Claim/Belief effects or consumer adoption |
| Candidate `a7d5353` on `task/E-05-memory-delivery` | Work to evaluate and preserve: startup wiring, mapping, MODEL/HUMAN proposed Claims, projection/source guards, revocation latches, cold-owner and selector evidence, cancellation-test correction | An integrated full-gate pass or main delivery |
| Candidate predecessor `2fe7840` | Recorded passing subsets including 192 actual PG cases, 21 projection-guard scenarios and seven persistence tests | Its full test gate failed in two process-runtime cancellation tests; narrow reruns do not turn it green |
| Native specification's old Engram pin `6bffec78…` | Historical comparison input | Current implementation status; this document adds the reconciliation |

Required first action during a future implementation campaign: recover and freeze the exact candidate tree, recheck branch state, complete independent review and all required gates, then publish a new exact consumer tuple through the normal authorized workflow. Do not reimplement branch work merely because it is absent from main. Do not promote it solely because it is present.

## 3. Source authority and unresolved decisions

### 3.1 Authority order

Existing machine contracts and accepted RFCs remain normative. The canonical product specification, requirements and task graph retain their current status. The Homewalk campaign's originals, reconciliation, approvals and exact implementation receipts remain independent records. The Native/DimOS package is a proposed capability inventory at a frozen source revision. This document is an additive proposed integrated plan.

All original 57 canonical requirements and 172 tasks, all 52 Homewalk campaign tasks and their 304 implementation/acceptance clauses, all A01–A20 cases, and all native capabilities/tasks/scenarios are carried forward through the companion crosswalks. Grouping work under a new milestone neither retires nor marks those obligations complete.

### 3.2 Decision register

These are proposed resolutions, not accepted ADRs/RFCs. The review package is concrete enough to decide before dependent implementation. Existing September campaign approvals remain valid; they are not requested again.

| ID | Conflict or decision | Proposed resolution | Gate blocked until resolved |
|---|---|---|---|
| D-01 | Original locked decision #3 defines a substrate, not a full AgentOS | Accept an RFC for an optional native application platform while preserving independently consumable memory core and all trust invariants | Public native-platform architecture/contract promotion |
| D-02 | EMP Protobuf/gRPC and NATS site bus versus native JSON/OpenAPI drafts and Zenoh | Keep EMP and site event transport; use a separately specified live-stream plane. Reconcile drafts into canonical source contracts; do not make JSON examples authority | Shared runtime/stream/SDK contracts |
| D-03 | Homewalk's Habitat reference and reconstruction locks versus native MuJoCo initial physics | Retain Homewalk's OpenUSD/LiDAR-first/LingBot/Habitat track; add MuJoCo as the initial native physics track with shared semantic interfaces and separate receipts | Any replacement of the Homewalk reference or cross-engine equivalence claim |
| D-04 | Homewalk planner, simulator, cockpit and bridge ownership overlap new native components | Keep existing owners initially; standardize boundary contracts and choose one owner per deployed session. Migration requires a named handoff and preserved compatibility | Cross-repository migration or replacement |
| D-05 | Current fixture-specific process seam versus general native modules/drivers | Add a separately versioned execution binding with qualification and local effect enforcement; preserve original fixture allowlist and receipts | Native external executable/driver dispatch |
| D-06 | Durable commit-time authorization versus high-rate setpoints | Reserve consequential execution durably; issue a bounded server-owned local lease; recheck boot/generation/expiry/limits at the actuator gateway. Specify bounded offline revocation semantics | Effect protocol and any physical activation |
| D-07 | New dependency, weight, scene, codec and vendor artifacts | Review frozen artifacts individually; document source-port changes and required attribution. Root repository license is not blanket clearance | Distribution and affected implementation/qualification profiles |
| D-08 | Unknown device, model, clock, geometry and stop thresholds | Obtain real calibration/held-out qualification and accept profile limits before action-relevant use | Positive qualified memory, physical control and support claims |
| D-09 | Different comparison programs | Preserve Homewalk three arms, canonical flagship four arms, and native parity/benefit experiments as separate protocols | Published comparative claims |
| D-10 | Release scope/support meaning | Publish exact capability/evidence/profile matrix, experimental status and unresolved obligations for each release | Native/full-parity or production-support claims |

The existing canonical glossary remains the single glossary. Names such as ModuleManifest and ControlLease below refer to proposed artifacts in the supplied native bundle, not newly accepted canonical terms. `SAFE_STOP_MEMORY` remains a memory-use restriction, not proof of actuator stop.

## 4. Product boundaries and packaging

| Installation | Required capability | Optional capability | Acceptance boundary |
|---|---|---|---|
| Memory core | Evidence, canonical memory, scoped query/compiler, decision interfaces and Inspector | Existing external runtime/robot integrations | Must remain usable without native robotics stack |
| Native development | Core plus supervisor, typed IO, recording/replay, CLI, SDKs | CPU/platform model packages, browser app | No default physical device discovery or actuation |
| Native simulation | Development plus approved engine, robot and scene profiles | Remote compute, additional engines | Exact physics profile; evaluator truth isolated |
| Qualified robot | Selected native capabilities, driver, local gateway, artifacts and stop/hold policy | Site connection, operator relay, models | Exact device/firmware/SDK/transport/calibration tuple |
| Site/fleet | Selected robot profiles, scoped shared memory, commitments, diagnostics and updates | Engram-controlled remote services and cloud data | Site privacy, deployment and restoration gates |

Memory-only users must not install CUDA, all robot SDKs, VR drivers, every simulator or an always-running fleet service. Public cloud is optional for local critical paths. macOS ARM64 is a development profile; Linux x86_64 is the proposed full software reference; Linux ARM64/edge GPU and remote workers need distinct qualification. A supported profile is a tested tuple, not a generic operating-system badge.

The full native inventory remains in scope, including experimental and source-only functions. Private hosted internals are not claimed known; reproduce documented public behavior with Engram-owned services. Removed/private/placeholder dispositions require actual frozen-source evidence and approval, never a convenience exclusion.

## 5. Architecture and ownership

```mermaid
flowchart TD
    Sources[Phone capture / native sensors / replay] --> Live[Typed live IO and recorder]
    Live --> Proposals[Perception and identity proposals]
    Proposals --> Memory[Canonical admission / Claims / validation / Beliefs]
    Memory --> Context[Scoped context and procedures]
    Context --> Intent[Planner / agent / operator intent]
    Intent --> Decision[Current authorization and durable execution reservation]
    Decision --> Lease[Local lease and resource arbiter]
    Lease --> Driver[Qualified simulator or robot binding]
    Driver --> Observe[Public observations and effect verification]
    Observe --> Memory
    Observe --> History[Execution / Outcome / episode / commitment]
    History --> Context
    Live --> UI[Operator and Inspector]
    Memory --> UI
    History --> UI
```

### 5.1 Five planes

**Live data:** bounded images, point clouds, joint feedback, poses and maps. Capture/clock/source/sequence/frame provenance, explicit QoS and drop accounting. No canonical database transaction for every raw sample.

**Application control:** Rust supervision, module identity, graph compilation, readiness, configuration provenance, placement and lifecycle. Python provides ergonomic application/perception/agent development; Rust and C++ are first-class modules. TypeScript serves browser/client contracts.

**Decision and effect:** one authority/resource gate for every effect path. Durable reservation before consequential dispatch; locally bounded control under an approved lease. No synchronous Hub/database call per servo sample.

**Canonical memory:** existing immutable Events, append-only Claims, lineage/validation, rebuildable Beliefs, independent world/record time, identity review, scoped context, procedures and outcomes.

**Operator:** live streams and durable explanation under the same access scope, with explicit pending, acknowledged, dispatched, cancelled, stopped, achieved and uncertain states.

### 5.2 Ownership rules

- Existing Hub/edge admission and projection owners remain authoritative; native components use supported interfaces.
- Source tracks, embedding galleries, live maps and stream indexes are derived working state. They may be recomputed; canonical history may not be overwritten.
- The local control gateway owns resource arbitration and actuator-facing checks. A network publisher, model, shell, MCP tool or teleoperator cannot bypass it.
- One scheduler owns a task commitment at a time. Optional agentic coordination proposes assignments through that owner.
- Canonical outcomes follow the existing targeted execution semantics. Transport or controller receipts cannot manufacture a verified Outcome.
- Engine-specific geometry, controllers and feedback remain local bindings; procedures retain semantic meaning and applicability across robots.
- An optional coordinator/relay must not become necessary for actuator watchdogs, local permitted execution or core memory installation.

## 6. Integrated functional requirements

The IP identifiers organize the new specification. They are planning references, not replacement canonical task IDs. Each group includes required negative behavior and observable acceptance. The complete inherited capability definitions remain in the linked native analysis and frozen source package.

### 6.1 Evidence, identity and qualified memory — IP-M01–M08

| ID | Requirement | Required acceptance |
|---|---|---|
| IP-M01 | Retain source-bound original evidence, exact retries and visible staged import progress across producer/receiver/process/database restart | Exact reimport produces one logical session and effect set; changed content under one key conflicts; corrupt/missing originals refuse without invented memory |
| IP-M02 | Resolve external/native candidates through canonical identity alternatives, reviewed mappings and compensating reversal | Lookalikes remain ambiguous when warranted; a reversed match preserves original evidence and corrects dependent projections |
| IP-M03 | Keep MODEL proposal, HUMAN teaching/report, review, participant consent and Authority distinct | Explicit source confidence including zero is retained; no borrowed model prior or inferred permission; withdrawal/current-scope races close |
| IP-M04 | Qualify source, geometry, frame, clock, model, evidence independence and applicability before action-relevant projection | Positive qualified cases create explainable Claims/Beliefs; unqualified, correlated, contradictory or stale cases remain restricted/unknown as appropriate |
| IP-M05 | Preserve `owned_by`, `normal_location`, `observed_at`, support/containment, room and temporary-access semantics independently | Teach owner/storage while the object is elsewhere; each answer has its own source/time/validation and survives cold replay |
| IP-M06 | Provide scoped world/history/explanation reads and task compilation with source age, uncertainty, alternatives, policy and artifact versions | Exact temporal cuts, bounded token/item budgets and `USE/INSPECT/ASK/ABSTAIN`; stale location is a search hint, not current truth |
| IP-M07 | Invalidate derived context/indexes/procedures when relevant identity, evidence, consent, authority or artifact versions change | Revoke after retrieval/planning; no fresh protected read/dispatch through cached summaries, thumbnails or stale packs |
| IP-M08 | Preserve append-only history, deny dominance, deterministic rebuild, tenant/site isolation and non-disclosure in all new inputs | Existing invariant tests plus native/HTTP/browser/cross-repository negative cases; no second authoritative truth path |

Source scope: E-01–E-08/E-17, canonical M1/M2/M5/M6/M7, native MEM/PER/GOV; existing Claim/Event/Scope/projection/authorization contracts remain normative.

### 6.2 Runtime, SDKs and application authoring — IP-R01–R06

| ID | Requirement | Required acceptance |
|---|---|---|
| IP-R01 | Declarative manifests and Python builder emit one normalized, versioned application plan | Same effective graph/config/artifact lock; ambiguous producers, invalid edges, unknown fields, cycles without declared buffering and conflicting resources fail before launch |
| IP-R02 | Supervisor supports VALIDATED/STARTING/RUNNING/DRAINING/STOPPED/FAILED, readiness, bounded shutdown and explicit restart policy | Required dependency failure prevents dependent action; restart invalidates ownership generation and cannot resume old commands |
| IP-R03 | Python, Rust and C++ typed modules interoperate without mandatory Python payload relaying; TypeScript consumes client contracts | Golden wire/schema/config/error/lifecycle vectors plus actual mixed-language application execution |
| IP-R04 | Plugins are discovered from approved metadata without import side effects; artifacts/configuration/resource budgets are pinned | Listing performs no camera opening, model download, build or actuation; runtime manifests cannot launch arbitrary build shell commands |
| IP-R05 | RPCs/skills declare effect class, scope, resources, retry and cancellation behavior | Diagnostics cannot be repurposed for control; every effectful path reaches the common dispatcher |
| IP-R06 | CLI preserves existing memory commands and adds inspectable native application/runtime namespaces | Machine-readable errors/status, redacted config, explicit modes and clean memory-only/native installs |

Source scope: all RT, DEV and GOV capabilities; interface exactness is subject to D-01/D-02/D-05.

### 6.3 Streams, time, transforms and recording — IP-I01–I06

| ID | Requirement | Required acceptance |
|---|---|---|
| IP-I01 | Samples bind source, robot/boot, stream, sequence, origin, capture/record clock, frame, calibration/model and payload identity | Forged physical origin, wrong dimensions/units/joint order, clock reset and stale samples cannot silently pass |
| IP-I02 | Zenoh live transport, shared memory and explicit LCM/DDS/ROS compatibility profiles have declared QoS and ownership | Frozen/slow consumers, overflow, loss, expiry and shared-buffer reuse remain bounded and observable |
| IP-I03 | TF uses explicit source-to-target convention, static/dynamic edges, historical nearest-sample tolerance and separate wait deadline | Identity/inverse/chains, clock discontinuity, stale/conflicting/missing TF and namespaced robots; missing transform is never identity |
| IP-I04 | Bounded map/filter/window/throttle/synchronize/quality selection, lazy queries and live backfill release unused producers | Cancellation/refcount disposal stops work; outputs retain source intervals, correlation and selection/gap metadata |
| IP-I05 | Native SQLite/MCAP engines record selected streams and support inspect/replay/query, media sync and bounded legacy imports | Crash prefix, duplicate import, original capture time, hashes, decoding failures and Python/Rust interoperability are verified |
| IP-I06 | Semantic/spatial/embedding indexes accelerate authorized experience retrieval without becoming sole evidence | Rebuild, revoked-source filtering, temporal alignment, changed model dimensions and legacy artifact rejection/migration are explicit |

Source scope: all IO and REC capabilities. Existing MCAP evidence identity must compose with high-rate recording instead of being silently replaced.

### 6.4 Sensors, models, perception and maps — IP-P01–P07

1. **IP-P01:** observation-only drivers cover required cameras/lidar and discovered auxiliary sensors with exact SDK/firmware/calibration/clock profiles. Startup does not arm actuators; unavailable devices remain unsupported for that run.
2. **IP-P02:** provider-neutral text/VLM/embedding/segmentation/grasp workers bind weights, processor, code, configuration, device, privacy and license artifacts separately. CPU/platform/remote GPU modes are explicit; failure never substitutes recorded output labelled live.
3. **IP-P03:** detection, segmentation, tracking and qualified 3D lifting preserve uncertainty and source lineage. A track ID is not a canonical entity. Changed appearance models create distinct gallery namespaces; occlusion is not disappearance.
4. **IP-P04:** operational video/spatial/object memory supports search, temporal windows and candidate restoration without direct Belief or permission writes. Multiple outputs over one frame do not create independent evidence.
5. **IP-P05:** voxel/occupancy/height/ray-based maps, odometry, camera SLAM, lidar-inertial paths and pose-graph optimization retain type, source, calibration, robot footprint and revisions. Unknown cells remain unknown; display meshes cannot substitute for collision maps.
6. **IP-P06:** premapping/relocalization reject missing overlap, changed calibration and ambiguous matches. A failed solve cannot replace the active map. FAST-LIO2 and Point-LIO are separate artifact/review obligations.
7. **IP-P07:** geospatial lookup/GPS/person-following outputs remain advisory observations. Provider/time/frame, offline caches, access limits and tracking-loss behavior are explicit.

Acceptance includes actual held-out calibrated recordings, color/depth mismatch, stale TF, moved/lookalike/occluded objects, correlated model outputs, changed footprint, bad scale, clock shifts, missing overlap and model-domain drift. Numerical performance and physical suitability require empirical qualification beyond interface tests. Scope includes all MODEL/PER/MAP capabilities and their experimental variants.

### 6.5 Control, navigation and manipulation — IP-C01–C08

| ID | Requirement | Required acceptance |
|---|---|---|
| IP-C01 | All planner/agent/CLI/shell/MCP/browser/teleop effects resolve current authority and actual binding through one resource arbiter | Conflicting owners and bypass attempts deny; source or channel permission alone never actuates |
| IP-C02 | Consequential actions reserve durable execution identity before dispatch; local leases bind actor, robot/boot, resource, artifact, policy epoch, generation, sequence, limits and expiry | Duplicate/time-delayed/old-boot/old-owner commands refuse; lease-shaped client JSON grants nothing |
| IP-C03 | Driver checks local deadline, current measured-state age, units, frames, schema/payload identity and qualified limits | Database/relay/model stalls do not block watchdog behavior; authority expiry cannot silently refresh offline |
| IP-C04 | Cancellation and uncertain execution retain prefix effects and reconcile after restart | Death after possible effect produces inspection/status reconciliation, not blind redispatch; stop request and observed stop are separate |
| IP-C05 | Navigation supports pose/relative/semantic goals, replanning, A-star/local/pursuit/holonomic/MLS paths, frontier/patrol/coverage/follow/GPS variants | Dynamic obstruction, no-path, repeated unreachable goals, changed map and tracking loss produce bounded explicit behavior |
| IP-C06 | RobotModel separates world/collision, planner and kinematics/servo backends; ordered joints, limits, groups, frames and grippers are pinned | Stale measured state, unsupported constraints, failed IK and changed start pose block or invoke qualified hold; no silent unconstrained fallback |
| IP-C07 | Joint/trajectory/Cartesian/twist/gripper/grasp/pick-place, dual-arm and mobile manipulation use exact applicable bindings | Preview and dispatch reference the same artifact; synchronized groups share collision/resources; score or controller acknowledgment cannot assert successful possession/place |
| IP-C08 | Stop/hold/link-loss policies are embodiment-specific and run locally | Mobile base, arm and drone profiles have separate real evidence; software stop and memory refusal are never claimed as certified emergency-stop behavior |

Source scope: all CTRL/NAV/MAN capabilities, E-11–E-14/E-17, existing action/procedure and Outcome boundaries. Broad controllers do not waive canonical current-authority requirements.

### 6.6 Experience, procedures, agents and learning — IP-L01–L06

1. **IP-L01:** Episodes project canonical attempts, inputs, retrieved snapshots, failures, recovery, known/unknown effects and residual commitments. Summaries are supplementary; restart retains task meaning, not expired authority.
2. **IP-L02:** Durable procedure versions retain semantic source, preconditions, body requirements, skills, checkpoints, failure recovery and applicability. Proposal, tested candidate, activation and promotion remain separate records.
3. **IP-L03:** A fresh agent session has no inherited conversation/scratch solution. Logged scoped memory calls supply history. Provider-neutral streaming, multimodal inputs, tool discovery, budgets and cancellation operate through authorized interfaces.
4. **IP-L04:** A newly generated bounded recovery strategy is executed in the approved simulator envelope, verified, retained and retrieved after restart. Changed-context and failed-strategy cases test refusal/applicability rather than optimistic reuse.
5. **IP-L05:** Cross-robot transfer tests schema, meaning, embodiment compatibility and actual measured execution independently. Raw trajectories/controller gains are not semantic procedures.
6. **IP-L06:** Operational memory correction, dataset generation, trained weights and learned verification/risk models remain distinct workstreams. The original MemTrust and M14 learned-memory program remains required; dataset export does not complete it.

Source scope: E-09–E-12, H-18–H-21, X-02/X-04/X-06, all native MEM/AG, canonical M8–M10/M14.

### 6.7 Simulation and scenes — IP-S01–S05

- **IP-S01:** simulation has initialize/reset/step/pause/seed/command/observation/time/terminal semantics under exact world/robot/engine artifacts. Replay/simulation configuration cannot select physical endpoints.
- **IP-S02:** MuJoCo is the proposed first native physics implementation, including relevant sensors, shared memory, robot bindings and headless/viewer modes. Actual dynamics/sensor execution is required; animation or successful fixture receipts do not qualify physics.
- **IP-S03:** preserve Homewalk's existing Habitat/reference reconstruction acceptance while qualifying shared semantic adapters. Changing that reference requires D-03; neither engine inherits the other's receipts.
- **IP-S04:** scene packages separate source/OpenUSD, visual/GLB, collision/navigation, entities, alignment and runtime assets. Cook offline; composed caches bind scene, engine, robot, spawn and entity policy. Runtime does not require Blender.
- **IP-S05:** implement the observed public DimSim-equivalent scene service under Engram ownership; inventory Unity/Genesis/Isaac functionality independently. Private evaluator truth, intervention schedule and ground-truth object IDs stay outside planner/perception/bridge access.

Acceptance: scene/robot/cache drift, missing physics assets, hidden-truth probes, real held-out control-point qualification, actual sensor/dynamics output and effect verification. Homewalk A06/A07/A14/A16 and native SIM requirements remain separate checks.

### 6.8 Operator, browser and teleoperation — IP-O01–O06

| ID | Requirement | Required acceptance |
|---|---|---|
| IP-O01 | Extend Inspector with live robot/session, module graph, streams, models/maps, action/procedure/agent progress and correction workspace | An action links to exact context, Claim, Event and source selection or an honest restricted/deleted result |
| IP-O02 | Engram-owned local relay/browser SDK and remote teleop public behavior cover both WebTransport and WebRTC families | Qualified framing/codecs/order/bounds/reconnect across pinned client/server/browser profiles; no required Dimensional service |
| IP-O03 | Framework-neutral TypeScript SDK has typed stores, decoder registries, watch/unwatch/refcount/disposal and optional React hooks/ESM example | Frozen tabs, bad codec, reconnect and discarded subscriptions cannot create unbounded buffers or conceal stale state |
| IP-O04 | Keyboard/joystick/phone/Quest input has explicit engagement, axes, arming, focus/privacy and resource ownership | Blur/hidden-tab/release/tracking loss/dropout clear engagement; re-engagement starts at measured state without old target jumps |
| IP-O05 | Channel/session publish policy is separate from physical authority | Reliable/shared channels cannot bypass control; old sessions/generations and queued reconnect commands refuse |
| IP-O06 | Operator sees requested/admitted/dispatched/acknowledged/observed effect/unknown separately; media load is isolated | Relay death and encoder pressure cannot disable local watchdogs; unauthorized labels/thumbnails/errors do not disclose protected memory |

Scope includes all TEL/WEB capabilities, H-13/H-23 and E-16. Existing scene and memory UI responsibilities remain until D-04 resolves any migration.

### 6.9 Datasets, fleet and operations — IP-F01–F07

1. **IP-F01:** demonstration states include idle/recording/saved/discarded/incomplete. Human input, dispatched commands, controller responses and measured state are separate synchronized streams.
2. **IP-F02:** versioned LeRobot v3/HDF5 export declares anchor, rate, tolerance, joint/feature schema, action shift and consent. Next measured state is labelled as a cloning target, not recorded command truth. Independent readers verify counts/shapes/times/labels and reject future leakage.
3. **IP-F03:** implement Engram-controlled device login/logout/whoami and resumable data upload/list/status/quota/pull public contracts. Scope, completion digests, partial upload and download verification are mandatory; collection and upload consent remain separate.
4. **IP-F04:** namespaced multi-robot graphs and explicit broadcast preserve individual receipts and partial failure. One robot acknowledgment cannot stand for the group.
5. **IP-F05:** richer fleet coordination uses one versioned commitment owner, bounded leases/expiry, coordinate/identity reconciliation and handoff of achieved/unknown effects. Agent messages alone cannot own a task. Decentralized swarm-control maturity is not inferred.
6. **IP-F06:** diagnostics and updates cover module resources, source clocks, queues, models, commands, stop state and evidence trace under privacy scope. Backup/restore includes databases, source policy, journals and artifacts without duplicate dispatch.
7. **IP-F07:** releases carry approved artifacts, lockfiles, SBOM/attribution, compatibility, migration/rollback, support matrix, actual performance, skipped checks and deployment limitations. Enterprise/partner requirements from M13 remain additional gates.

Scope includes all DATA/FLEET/OBS/DEV capabilities plus canonical M12–M14 and relevant campaign persistence/privacy requirements.

## 7. Contract and compatibility plan

The supplied twelve structural schemas are design inputs: ModuleManifest, ApplicationManifest, SampleHeader, SkillManifest, ControlLease, CommandEnvelope, CommandReceipt, MapArtifact, ScenePackage, ModelArtifact, DatasetManifest and QualificationReceipt. The 25 draft HTTP operations are an inventory, not endpoints declared available by this plan.

| Contract family | Existing owner to reconcile | New planning obligation |
|---|---|---|
| Evidence, source and imports | Event/Claim/common/Homewalk proto and existing Hub source/import routes | Native source profiles, sample/evidence selections, exact-wire provenance and qualified mapping |
| App/module/stream | Existing version/artifact/robot/Scope contracts and edge runtime | Typed ports, lifecycle, artifact lock, QoS, clocks/TF and native process ABI |
| Skills/procedures/context | Existing Skill IR, memory/compiler and robot capability contracts | Skill descriptor/binding, applicability, context invalidation and native invocation |
| Lease/command/receipt | Existing authorization, execution, procedure runs and Outcome owner | Issuance/verification, reservation, generation/deadline/state semantics and authoritative transition owners |
| Maps/scenes/models/data | Existing source/evidence/schema/artifact policies | Purpose-specific artifact hashes, provenance, qualification, privacy and transformations |
| Operator/fleet | Existing Inspector/API/scope/commitments | Session/channel semantics, one task owner, resumable uploads and per-robot results |
| Qualification | Existing task reports and evidence archives | Versioned evidence-class receipt referencing actual immutable execution, never schema-only certification |

Before promotion, resolve integer precision, exact timestamp domains, hash domains/canonical serialization, enums, units/quaternions/joint order, optional/unknown fields, additive versioning, error/retry semantics and scope-derived references. Cross-language request **and response** positive/negative goldens are required. Do not hand-edit generated files. Allocate migrations only against the actual implementation head and regenerate canonical snapshots/bindings.

Minimum native error categories include invalid/unknown schemas, incompatible artifact, unqualified source/clock, unavailable frame/evidence/model, stale observation/generation, scope denial, expired authority/command, held resource, limit violation, no path, unreachable IK, overflow, ambiguous execution, unsupported profile and cancellation pending. Safe error detail must not expose protected entities or locations.

The four compiler guidance choices in IP-M06 are not the full authorization API. Preserve all six canonical FR-AUT-002 outcomes: **USE, INSPECT, ASK, IGNORE, ABSTAIN and DENY**, with the existing distinction between hard policy denial and learned routing. Native interfaces must not collapse these states.

The draft HTTP inventory is incomplete. Contract work must also specify lease release/takeover and reconciliation, multipart upload/finalize/pull, device identity/login, scene cooking and simulator lifecycle operations where required by the capability contracts. New operations remain proposals until reviewed and generated from canonical sources.

## 8. Product releases and acceptance

Release IDs below organize product delivery. They do not rename native G0–G6 or canonical M0–M14.

| Release | Observable product result | Required closure | Explicit remaining scope |
|---|---|---|---|
| R0 Reconciled baseline | One known reviewed/tested implementation, source census and accepted boundary decisions | Candidate closure; initial profile inventory; D-01–D-06 as applicable; task/contract/evidence reconciliation | No new physical or full-parity claim |
| R1 Durable captured memory | Real taught object can be imported, reviewed, queried and explained after client/service restart | Homewalk Gate A/X-01, relevant A01–A04/A12/A13/A19/A20; positive qualified memory and actual consumer tuple | Planner/recovery/physics/real robots still separate |
| R2 Native reference application | Mixed-language app observes, records, proposes memory, retrieves context, executes under native interface in actual physics and verifies effect | Native G1 plus bounded G2/G3; explicit source/model/engine modes and local effect isolation | Narrow reference recipe, not all models/devices/recipes |
| R3 Changed-world memory product | Fresh planner discovers hidden change, recovers, retains experience, restarts and transfers semantic strategy to compatible robot B | Homewalk Gates B–D/X-02–X-08; all A01–A20 at required classes; relevant native memory/agent/control/sim/operator gates | Comparative advantage can remain negative/inconclusive even if functional gate passes |
| R4 Qualified native pilot | Selected actual device profile, local/remote operator and one task owner operate with scoped memory and observed effects | Relevant native G3/G4/G5; independent physical/profile approval, fault/stop/restart and deployment trial evidence | Other required hardware profiles remain open, visibly |
| R5 Broad native platform | All 206 capabilities, 225 native packages, 312 seeded registry rows and discovered public surfaces have native implementations/dispositions and required evidence | Native G0–G6, all AC-NATIVE cases, artifact/license/install/operations closure and per-profile evidence | Does not automatically close original learned-model/flagship/enterprise gates |
| R6 Original long-term program | Calibrated MemTrust, full verification/procedure/flagship/release/partner and learned-memory obligations close | Canonical M8–M14 gates and explicitly allocated M0–M7 acceptance from P25 in the delivery plan, with the exact original metrics | Research outcomes, physical support and design-partner results remain evidence-dependent |

### 8.1 Reference user journey

Teach a real object's owner/usual storage while its observed location differs. Verify package and source consent. Review ambiguous identity, import exact bytes, restart services and query independently. Start a fresh planner and show logged context retrieval. In a qualified scene, authorize and perform a bounded task using public observations. Change an object/route only in evaluator state. Let the planner discover the mismatch, inspect/ask/abstain or try a bounded new strategy. Verify effects, retain failures and recovery, restart again and retrieve the exact applicable experience. Bind the same semantic strategy to robot B and reject an incompatible profile. Inspect every link from result to source. Report comparison results including failures.

This journey is delivered first with the required disclosed modes; it is not scripted to guarantee model success. Expanding native capability breadth proceeds alongside the memory journey once shared seams stabilize.

### 8.2 Evidence rules

Maintain independent CONTRACT, MOCK, REPLAY, PHYSICS, HARDWARE and DEPLOYMENT results with PASS/FAIL/NOT_RUN/BLOCKED. No class automatically advances another. Keep live versus recorded model mode explicit. Every receipt binds implementation/source, application/robot/policy/model/map/calibration, OS/architecture, environment, command, exit status, input/output hashes, time, operator and skips. Never combine successful subsets from different revisions into an invented all-green head.

Per implementation slice: exact source/task/dependencies, negative tests at changed seams, narrow checks, `just fmt`, `just lint`, `just test`, any required persistence/hardware/compatibility checks, independent Standards and Spec reviews, task report and append-only ledger evidence. This planning-only document does not claim those implementation checks were run.

The 57 native seed scenarios cover 57 distinct directly referenced capabilities: 17 CONTRACT, 17 MOCK, 13 REPLAY, 9 PHYSICS, 1 HARDWARE and 0 DEPLOYMENT. Their passing would not cover all 206 capabilities, recipe compositions or exact device/deployment profiles. P21 must add capability-specific positives/negatives, boundary interactions, per-recipe and per-profile tests with explicit input artifacts and thresholds. A strict source-tool result alone also cannot prove the required reviewed implementation/test links; its output needs human/agent evidence review.

R2 is a bounded reference integration, not acceptance of all native control tasks. NP-CTRL-01/04/05/09 depend on E-09/E-11/E-12/E-14/E-17, and downstream control work inherits the relevant boundary. Pull the necessary execution/procedure/effect/revocation seams into R2; retain full native capability acceptance until those inherited criteria close. The implementation/acceptance split and missing edges are explicit in the delivery plan.

### 8.3 Experiments stay distinct

| Program | Comparison | Claim gate |
|---|---|---|
| Homewalk retained-memory | No persistent task memory, bounded summary, Engram; matched models/observations/policies/budgets and 40 preregistered held-out triples | Original positive lower 95% paired-confidence bound against both baselines for an advantage claim; retain failures/interventions and no tested truth leak/unauthorized effect |
| Original flagship | Original four conditions, including vector retrieval, and canonical robot/proxy/hidden-change requirements | Exact original M11/requirements; Homewalk's three-arm simulation result is not substitution |
| Native parity | Frozen DimOS versus native Engram under matched inputs/profiles/compute | Declared observable equivalence or approved hardening deviation, complete surface coverage and proper evidence class |
| Native memory/fleet benefit | Native DimOS/simple typed state versus Engram; deterministic coordinator versus optional agentic coordinator where applicable | Preregistered outcomes, uncertainty, repeat failures, human cost, duplication/resource conflicts and verified throughput |
| Learned models | Original MemTrust and M14 training/calibration/structural-shift evaluations | Independent held-out measured qualification and promotion; collection/export or conservative rules are insufficient |

Do not add these experiment counts together as if they were independent implementations of the same gate.

## 9. Performance, security, privacy and reliability

Existing canonical SLOs remain in force at their specified scope; task/data/control planes get separate budgets. New native stress proposal: two 640×480 RGB streams at 15 Hz, a bounded declared lidar workload and 100 Hz synthetic control sampling. These are test inputs, not latency or safety results. Profile-specific p50/p95/p99, sample age, drops/expiry, resource use, recording throughput, UI delay and stop/control deadlines require measured baselines before release.

Untrusted surfaces include media/archives, model outputs, ROS/DDS peers, browser packets, remote tools, plugins/native executables, calibration and scene assets. Bound parsing, isolate risky workers, retain safe diagnostics and protect approved artifacts. Do not load arbitrary Python objects or remote model code by convenience. Process isolation alone is not security sandboxing.

Privacy applies before evidence opens and retrieval, to thumbnails, embeddings, summaries, datasets, graph labels, cloud copies and compiled context. Participant consent is separate from capabilities and physical Authority. Existing retention, deletion/key/tombstone and immutable-history rules need explicit composition, not destructive edits to canonical rows.

Offline continuation is limited by accepted local authority/context/lease profiles. Reconnection reconciles evidence and uncertain execution; it does not replay physical commands after lost acknowledgments. Restore/upgrade tests include exact execution journal and policy state. Model, map, calibration or robot changes invalidate applicability when required without erasing historical evidence.

## 10. Risks, external prerequisites and planning limits

| Risk/dependency | Practical impact | Planned treatment |
|---|---|---|
| Native source census has not been executed against full pinned checkout | 206/225 scope is a lower-bound planning inventory; unregistered surfaces can expand it | NP-GOV-01 first; freeze reviewed per-file/blob dispositions and estimate deltas |
| Candidate integration has no final combined pass | Baseline schedule can slip before new features start | R0 owns integration rather than assuming it is done |
| Source qualification and Homewalk access unavailable locally | Positive memory/real captured-home acceptance cannot be fabricated | Named Homewalk/device owner, exact tuple, real capture and held-out geometry/model receipts |
| Four-agent concurrency versus eighteen native specialist lanes | Shared contracts/reviews/integration dominate after easy parallelism | Three bounded implementers plus coordinator; rotate specialists by dependencies |
| Hardware/SDK/GPU/OS availability | Device families do not have interchangeable qualification | Acquire/provision profiles early; retain blocked rows and use other ready tasks |
| Licensing/artifact packaging unresolved | Some implementations may need different distribution choices | Source/artifact review before integration or port acceptance; do not infer legal clearance here |
| Numerical/model uncertainty | Functional interfaces can pass while performance/benefit fails | Held-out tests, exact approximation/profile labels and honest negative results |
| Platform breadth delays useful memory product | Large inventory can absorb effort without a coherent user journey | R1/R3 acceptance stays a first-class parallel product track |
| Legacy and native operation diverge | Two incompatible identities/outcomes/policies become possible | One canonical chain, shared compatibility fixtures, one task/resource owner and explicit migrations |

This plan estimates work, not measured engineering velocity. Timing assumes future implementation authorization and available staffing; see the [delivery plan](DELIVERY_PLAN.md). All unavailable prerequisites remain visible. No prior source, accepted decision, canonical task or historical evidence is changed by producing this specification.
