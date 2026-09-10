# Engram integrated product: prior-buildout crosswalk

**Date:** 10 September 2026. **Status:** proposed planning reconciliation; no implementation, release, protocol promotion, or physical activation is authorized by this document. This is a new document. All original specifications, graphs, approval records, and acceptance evidence remain authoritative in their existing scope and remain unchanged.

## 1. What the added implementation layer changes

The previous build-out makes Engram the durable memory, validation, compilation, and authorization substrate for other robot runtimes. The Homewalk campaign supplies a concrete captured-home application of that substrate. The Native/DimOS bundle adds an Engram-owned application runtime and a broad robotics capability library: streams, recording, perception, mapping, navigation, manipulation, operator controls, simulation, hardware profiles, datasets, and fleet coordination.

This is a major addition to product ownership. It does not remove the unfinished memory work. The correct integrated product has an independently usable memory core and an optional native robotics layer that consumes that same core. Homewalk remains a capture/reconstruction/application integration until a reviewed ownership decision explicitly changes its responsibilities.

The new denominator contains three overlapping requirement sets, not one additive task count:

| Source | Obligations retained | Interpretation |
|---|---|---|
| Canonical Engram v1.0 | 15 milestones, 172 tasks, 57 requirements | The long-term memory product, open-source release, site deployment, and learned memory model remain in scope. |
| Persistent-memory campaign | 52 tasks, 304 individual implementation/acceptance clauses, 20 acceptance cases | A bounded captured-home, actual-model, simulated-execution application; it does not close every linked canonical task. |
| Native/DimOS 2026-09-07 | 206 capability contracts, 225 proposed work packages, 312 seeded registry rows, additional source-discovery obligations | Native functional breadth and exact profile qualification; capability, task, registry row, and empirical evidence are different units. |

No task counts are converted into a completion percentage. Duplicate responsibilities are implemented once and mapped to each source's independent acceptance obligation. A full source census may add Native scope. The Native research explicitly did not obtain or audit the entire upstream checkout.

## 2. Sources, authority, and status interpretation

Paths below are relative to `/Users/rohanparmar/Desktop/engram` unless marked otherwise.

| Source key | Exact source | Use in this crosswalk |
|---|---|---|
| P | `Engram_Product_Spec_v1.0.md` | Product use cases, architecture and trust boundaries; chapters 06, 07, 09, 10, 11, 12, 16 and 17; all milestone exit gates. |
| R | `Engram_Requirements_v1.0.yaml` | All 57 requirements and original acceptance/verification obligations. |
| T | `Engram_Agent_Task_Graph_v1.0.yaml` | All 172 task identities, milestone membership, canonical dependency and completion rules. |
| C | `docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl` | All 52 task records, all 304 `implementation_changes`/`acceptance` clauses, canonical references and dependencies. |
| I | `docs/campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md` | Full bounded product story, ownership, modes, locked reconstruction path and empirical design. |
| A | `docs/campaigns/persistent-memory/sources/ACCEPTANCE_MATRIX.md` | A01–A20 and 40-triple comparative gate. |
| B | `docs/campaigns/persistent-memory/sources/BUILD_ORDER.md` | The original 20 dependency waves. These are not duration estimates. |
| F | `docs/campaigns/persistent-memory/sources/INTERFACES.md` | Import, identity, world reads, episodes, procedure lifecycle, planner, simulator and privacy boundaries. |
| Q | `docs/campaigns/persistent-memory/RECONCILIATION.md` | Original 304-row implementation/evidence reconciliation. Its old approval-pending language is superseded by the approval record below. |
| U | `docs/campaigns/persistent-memory/APPROVALS.md` | Maintainer's 5 September bounded campaign approval; no repeated request is necessary for the same scope. |
| D | `docs/campaigns/persistent-memory/REQUIREMENT_DELTA_3efe969.md` | Delivered checkpoint limits, especially E-02–E-05 and still-unqualified Homewalk/model/scene integration. This is checkpoint evidence, not the current branch inventory. |
| K | `docs/campaigns/persistent-memory/CONTRACT_REVIEW.md`; `CONTRACT_REMAINING.md`; `HOMEWALK_HANDOFF.json` | Exact contract ownership, compatibility seams and approved-versus-qualified distinctions; historical statements must be read with later task reports. |
| N | `/Users/rohanparmar/Downloads/engram_native_dimos_spec_2026-09-07/MASTER_SPEC.md` and its matching `docs/01`–`docs/12` chapters | Native product and integration requirements. In particular architecture, control, memory, simulator, interfaces, acceptance and execution plan. |
| NC | Same Native root: `CAPABILITY_CATALOG.md`, `capabilities.jsonl`, `tasks/agent_tasks.jsonl`, `parity/registry_parity.jsonl` | Native capability IDs and mapping targets. Native internal source citations D01–D35, E01–E06 and X01 resolve through that bundle's `SOURCES.md`/`source_register.json`. |
| G | `docs/glossary.md`, `docs/agents/domain.md`, `docs/rfcs/README.md`, `GOVERNANCE.md` | Canonical terminology and RFC routing. This document does not create a competing glossary. |

Source snapshots are deliberately not collapsed: the Homewalk plan used Engram `86278a18dcb6c4f1537eed77cb47c3c91670dc28` and Homewalk `fceb11b0879f276d4a7094dfaada74a9c7df1810`; the Native plan used Engram `6bffec78cd6a8323bb2131a4e43cf61929e9b77a` and DimOS `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`. The new current-state inventory must supply the actual current checkout and unmerged-branch evidence. None of those earlier reports are treated as tests performed on 10 September.

Implementation status, integration status and qualification status remain separate. SOURCE_PRESENT, exercised fixture, merged delivery, actual device/model/physics result, and formally accepted requirement cannot substitute for one another. `NOT_RUN` and `BLOCKED` never become PASS because the available subset is green.

The mappings below are planning destinations. They do not mark the original tasks DONE, waive dependencies, or activate the Native task overlay. The existing task graph permits a human-assigned bounded objective; implementation sequencing outside it still needs the applicable assignment/accepted decision.

## 3. Invariants that every new lane inherits

| Boundary | Required carryforward | Sources |
|---|---|---|
| Evidence and truth | Preserve exact signed Event bytes and ordering; selected evidence remains source-addressable. Native tracks, summaries, embeddings and live maps do not write canonical Beliefs. | P chapters 02–05; R FR-EVT-001–003, FR-CLM-001–003, FR-VAL-002; F §§1–3; N §§2, 4, 6. |
| Time | Retain world-valid and recorded time, original source capture time, uncertainty and qualified frame/clock receipts. Import time and replay time cannot refresh an observation. | R FR-CLM-002, FR-SYN-002; K world-read precision boundary; N §§3, 6. |
| Identity | Source-local track IDs and Homewalk IDs map to durable scoped hypotheses; labels do not establish identity. Preserve NEW_ENTITY/unknown alternatives and reversible merge/split lineage. | R FR-ID-001–003; C E-04, H-02, H-08; NC CAP-PER-10, CAP-MEM-04. |
| Ownership/location/permission | `owned_by`, `normal_location`, `observed_at`, `inside`, `on`, `in_room`, and `traversable` retain distinct semantics. A taught preference is not current position or Authority. | C C-03, E-05–E-08; K C-03; G. |
| Qualified knowledge | Multiple outputs from one frame do not create independent roots. HUMAN source priors do not borrow MODEL confidence. A successful parser or a hashed profile is not empirical sensor/model qualification. | R FR-VAL-002–003, NFR-ML-001; D E-05; N §§4, 6. |
| Authority | Hardware safety → deterministic policy → current Authority → MemTrust → planner preference → execution. Learned systems cannot override denial or mint grants. | P chapter 06 §2; R FR-AUT-001–004, NFR-SAF-001. |
| Dispatch | Reserve stable Execution identity before possible effect; recheck current policy/epoch, robot, context, target and preconditions. Unknown delivery reconciles the same identity, never blind redispatch. | R FR-AUT-003, FR-OUT-001; C E-13–E-14; NC CAP-CTRL-01–09. |
| Leases and local control | A ControlLease enforces a bounded admitted Decision; it does not replace it. Driver-side boot/generation/sequence/deadline/state checks and qualified local watchdogs remain independent of model, browser and Hub availability. | N §§2, 3, 5, 7, 9; NC CAP-CTRL-01–06, CAP-TEL-06–08. |
| Outcome | Accepted command, controller acknowledgment, task termination, achieved effect, achieved prefix and unknown remainder are distinct. Only admitted observations establish verified effects. | G Execution/Outcome; C E-09, E-14, H-17; N §§5–7. |
| Safety posture | `SAFE_STOP_MEMORY` is a memory restriction, not an emergency stop, landing action or arm hold. Native embodiment stop/hold/landing behaviors need their own qualified contracts. | P chapter 06 §15; accepted `docs/rfcs/0002-edge-degraded-mode-taxonomy.md`; G; N §5. |
| Portable procedures | Preserve semantic source hashes, prerequisites, validity, checkpoints and append-only validation/activation; controller gains, joints and raw trajectories remain body-specific. | R FR-SKL-001; P chapter 07; C E-10–E-12, H-21; N §§5–6. |
| Scope and privacy | Authenticate actor, derive scope server-side, authorize retrieval/evidence/derived context and effects separately. Revocation/deletion reaches caches, embeddings, summaries, exports, episodes, procedures and offline copies under existing policy. | R FR-SEC-001–003, NFR-PRV-001–002; C E-17; N §§6, 7, 12. |
| Replay and truth isolation | Replay cannot actuate a real device; private evaluator state, ground-truth IDs, solutions and intervention schedules are inaccessible to planner/perception/bridge/Engram. | C H-16, H-22, X-07; A A14; N §§8, 10. |
| Compatibility | Existing EMP Protobuf/gRPC and domain-specific integrity hashes remain normative. Draft JSON schemas and SHA-256 bundle manifests do not redefine signed Event or procedure hashing. Never hand-edit generated bindings. | P chapter 04; R NFR-CMP-001; K; N §9. |
| Optionality | Memory-only installation remains useful without robot SDKs, CUDA, VR, browser builds, paid cloud or every simulator. Native capability packs and cloud services are explicit profiles. | R NFR-OSS-001, NFR-DX-001; N §§2, 8, 12. |
| Evidence provenance | Reports bind exact code, runtime, model, robot, scene, profile, artifact, command and evidence-class identities; disclose skips and actual measurements. No composite green revision assembled from incompatible checkpoint tests. | T definition of done; A run receipt; N §10. |

## 4. Proposed decisions and conflicts requiring explicit resolution

These are proposed decisions to make the new product coherent. They do not modify a locked decision or constitute an accepted RFC.

| Decision | Exact old/new tension | Proposed integrated treatment | Approval/closure boundary |
|---|---|---|---|
| PD-01 Product scope | P chapter 16 locked decision 3 says memory/validation/compilation/authorization substrate, “not a full AgentOS”; N §1 requests native robot applications, agents, controllers and fleet services. | Define Engram Core as the interoperable substrate and Engram Native as optional Engram-owned runtime/capability packs. Expand product ownership while retaining external-runtime consumers. | Accepted material product/architecture RFC before implementation crosses the locked boundary. Current user instruction authorizes planning only. |
| PD-02 Homewalk ownership | I §1 assigns planner and simulator orchestration to Homewalk, durable decisions/effects to Engram, scene cockpit to Studio. N §§2, 6–8 adds Engram agent/runtime/operator/simulator ownership. | Keep Homewalk capture, teaching, reconstruction, Studio and its reference campaign; make native runtime an additional consumer of shared Engram contracts. Propose extraction/reuse of generic runtime functions only with explicit repo owners and migration plan. | Cross-repository ownership decision and relevant RFC. No unilateral reassignment of H-14–H-20 or creation of a third authoritative history. |
| PD-03 Simulator references | I §3.5 locks LiDAR-first, LingBot-Map boundary, OpenUSD canonical, GLB preview and Habitat reference. N §8 specifies MuJoCo as initial native physics and an Engram-owned DimSim-equivalent service. | Maintain two named reference tracks: Homewalk captured-scene/Habitat and Native MuJoCo. Share scene provenance, transforms, robot manifests, commands and observations where compatible. Qualify each converter/engine separately. | Changing Homewalk's reference or replacing either acceptance suite needs accepted owner/RFC decision. MuJoCo passing does not pass H-14/H-24. |
| PD-04 Transport and schema planes | P locked decisions 20/28 fix EMP Protobuf/gRPC and NATS site transport; N prefers Zenoh/shared memory for high-rate live IO and supplies JSON schemas. | Zenoh belongs to a new bounded live plane; retain EMP at canonical interfaces and NATS site events. JSON schemas remain proposed structural contracts until mapped to canonical messages and reviewed. | Normative interface promotion under NC CAP-GOV-05; compatibility and cross-language fixtures. No silent transport replacement. |
| PD-05 Module launch versus fixture boundary | Current process fixture has exact sibling-path/name/identity rules; N needs external native workers and hardware drivers. | Add separately named, versioned, allowlisted runtime/adapter contracts. Keep the fixture path and C E-13 simulation contract working with their old identities. | Public execution contract and security review before activating external modules. U already approves only the bounded simulation design. |
| PD-06 Leased setpoints | R FR-AUT-003 requires immediately-before-dispatch current checks; N avoids a cloud/database request per servo tick via leases. | Define admitted action reservation plus bounded local lease, authority-epoch distribution, local expiry and exact invalidation behavior. Each setpoint checks current locally enforceable lease/state. Protected checkpoints still reauthorize. | Reviewed effect/authority RFC must define offline revocation limits and qualified timing. A disconnected robot cannot promise instant remote revocation or renew itself. |
| PD-07 State ownership | Upstream live maps/trackers/stream memories mutate; canonical history is immutable and replayable. | Mutable operational indexes are disposable/rebuildable, qualified source ranges and map versions feed admitted canonical claims. Never attach a second canonical object database. | Contract/model review and correction/rebuild tests; no relaxation of append-only invariants. |
| PD-08 Evaluation claims | P M11/M11-005 has four conditions including vector retrieval and two materially different robots or physical+high-fidelity proxy; Homewalk X-05 has three arms and simulation; N §10 compares DimOS/typed baseline/Engram plus fleet strategies. | Retain three separately preregistered experiments with shared receipt infrastructure. A comparative Native or Homewalk result cannot close canonical M11 by substitution. | Explicit approved amendment if any original gate changes; no post-result gate editing. |
| PD-09 Full ML scope | N §6 primarily supplies collection/export and training handoff. P M8 requires trained validity/survival/repair models and calibrated risk; M14 requires an embodied memory foundation model. | Keep M8 and M14 as dedicated later research/qualification tracks. Conservative freshness rules and an exported dataset are useful dependencies, not completion. | Model promotion, calibration, empirical gate and release review remain explicit. |
| PD-10 Fleet coordination | N includes broadcast parity and optional multi-agent strategy; P M13 requires real design partners and operational lift. | One authoritative commitment coordinator per task/resource; deterministic strategy first and baseline. Separate broadcast results from verified task handoff and from site outcomes. | Ownership contract and real-site approval; no inherited deployment claim. |
| PD-11 Consent and hosted equivalents | N adds device login, uploads, cloud-data services, audio and remote teleop; existing default is site-local raw evidence and scoped consent. | Implement Engram-controlled optional service contracts, keeping collection/upload/evidence/actuation permissions independent. Keep credentials out of manifests/prompts/URLs. | Existing consent retained; new retention, data transfer or deployment rules require their own approvals and evidence. |
| PD-12 Supported hardware and host scope | Native lists many devices/backends; current local development and software fixtures do not qualify them. | Preserve every hardware family and source-discovered profile; qualify exact model/firmware/SDK/transport/OS/sensor/limits tuple. Publish CONTRACT/REPLAY/PHYSICS/HARDWARE/DEPLOYMENT separately. | Physical preflight, operator, current vendor documentation and required local approval. Unavailable hardware stays an open obligation. |

### Approval carryforward

U records the maintainer's 5 September “I give you all my approvals” for the disclosed Engram-only C-01 mapping/sequence and C-02/C-03 bounded design, including simulation-only recovery/adapter design. That approval persists. Missing implementation, frozen artifacts, empirical thresholds, current consent, compatibility or qualified simulator evidence are engineering/evidence gaps, not reasons to ask for the same approval again.

That approval does not cover Native platform expansion, a stable EMP release, weakened consent/retention, physical dispatch, production policy/model promotion, public service exposure or real-site deployment. This new specification can make those decisions concrete for review, but cannot self-approve them.

## 5. All canonical milestones and all 172 tasks carried forward

Each inclusive task range below covers every task in that milestone. **All implementation requirements, acceptance criteria, required tests, dependencies and artifacts of every listed task remain obligations.** The native destination is an overlap map, not permission to close a whole range when a single new capability passes. The count column totals 172.

| Canonical milestone / exact tasks | Count | Existing product obligation | Integrated destination / new Native overlap | Acceptance retained |
|---|---:|---|---|---|
| M0, M0-001–M0-012 | 12 | Repository/toolchain, licenses/DCO, generation, conformance, CI, migrations, local infra, telemetry, docs, supply chain, metadata. | Shared foundation; NC CAP-GOV-01–08, CAP-DEV-02–03/08, CAP-VAL-01/05/08. M0-011 remains a release-foundation gap. | Four-language golden Event and CI; license/dependency/security baseline, all individual task gates. 11 DONE tasks remain DONE; this plan does not alter M0-011. |
| M1, M1-001–M1-011 | 11 | Immutable signed Event ledgers, evidence, append API, CLI/timeline, deterministic replay, crash/dedup demo. | Canonical recording/admission foundation; C E-01–E-03; NC CAP-REC-01–09, CAP-MEM-01–02, CAP-WEB-10. | Crash-safe duplicate-safe ingestion, original signed bytes, deterministic replay, exact evidence; native stream recorder adds no waiver. |
| M2, M2-001–M2-012 | 12 | Entities/Claims/lineage/time/validators/projection/rebuild/correction/UI/identity hypotheses/property tests. | C E-04–E-07; NC CAP-MEM-01/03/04, CAP-PER-10. | Non-destructive correction, arrival-order invariance, full rebuild, evidence explanation, ambiguity. |
| M3, M3-001–M3-012 | 12 | Sync/Edge/outbox/mTLS/manifests/ROS/generic/LeRobot/degraded modes/UI/offline chaos. | Native supervisor integrates existing Edge; NC CAP-IO-01–12, CAP-HW-01–22, CAP-DEV-06, CAP-MEM-02. | 72-hour declared offline simulation, no acknowledged-event loss/duplicates, policy rollback and ROS/MCAP canonical equivalence. Live IO alone does not pass sync. |
| M4, M4-001–M4-010 | 10 | Model manifests, gateway/router, structured outputs, event selection, prompts, local proposer, provenance, shadow swap, adversarial tests. | C E-05/H-07; NC CAP-MODEL-01–08, CAP-PER-01–10, CAP-AG-01/08. | Model swap without canonical schema change; malformed outputs fail; proposal-only isolation; exact model/prompt provenance. |
| M5, M5-001–M5-013 | 13 | Validator SDK/DAG, integrity/quality/identity/geometry/time/conflict/trust/scope, evidence dependencies, calibration, replay and fault gate. | C E-05–E-06; NC CAP-PER-03–10, CAP-MAP-10, CAP-MEM-02–04, CAP-VAL-03–04. | Versioned actionable-belief validation traces; one source root per correlated frame; UNKNOWN/timeout semantics, reproducible verdicts. |
| M6, M6-001–M6-012 | 12 | Scoped multidimensional retrieval, ranking/compression, snapshots/expiry, multiple compiler views, consumers, CLI/UI and privacy/latency. | C E-07–E-08/E-11/E-15–E-17; NC CAP-MEM-05–06, CAP-REC-05–07, CAP-WEB-10. | Structured/text/blackboard consistency with uncertainty, privacy, deterministic snapshots and measured latency; PDDL/spatial/VLA interfaces retained. |
| M7, M7-001–M7-010 | 10 | Cedar schema/context/policy, lawful grant materialization, epochs, commit recheck, UI, deny dominance, signed rollout and races. | Every native effect surface; NC CAP-CTRL-01–06, CAP-AG-02–04/08, CAP-TEL-06–08, CAP-WEB-07–08/11. | Deterministic denial, current authority, TOCTOU non-disclosure/race tests, signed policy rollback. Native leases enforce rather than replace these checks. |
| M8, M8-001–M8-015 | 15 | Benchmark/baselines, survival/validity/repair learning, calibration/risk/utility/USE, authorization, compact inference, UI/replay, corruption/shadow and empirical gate. | Core governance plus NC CAP-MEM-05–06/08, CAP-CTRL-04/09, CAP-OBS-03–06, CAP-VAL-07. | Full calibrated MemTrust and adaptive-no-memory comparison; replayable decisions, model-outage fallback, held-out risk/shift and edge inference results. |
| M9, M9-001–M9-011 | 11 | VOI/option/workflow contracts, Temporal, robot inspection, authorized human/external query, UI, re-entry/resumption, cancellation/compensation, burden and gate. | C E-09/E-12/E-14; NC CAP-AG-04–06, CAP-MEM-08, CAP-CTRL-05/09. | Durable inspect/ask across worker restart, no duplicate physical dispatch, evidence re-entry, measured human burden. Native agent loop alone is insufficient. |
| M10, M10-001–M10-010 | 10 | Skill IR, append-only registry, body compatibility, BehaviorTree.CPP/ROS binding, recovery, conservative induction, UI/VLA interfaces, transfer. | C E-10–E-14/H-20/H-21; NC CAP-MEM-07/10, CAP-AG-02/04, CAP-MAN-08–09, CAP-FLEET-05. | Exact semantic source and body-specific binding, incompatible trace rejection, checkpoints, immutable version/outcome linkage. |
| M11, M11-001–M11-010 | 10 | Flagship site, Robot A, hidden changes, Robot B, four comparison conditions, scoring, UI, safety/privacy, reproducibility, public report. | Homewalk A–D are preceding bounded proofs; NC CAP-SIM-09, CAP-MEM-10, CAP-FLEET-05–06, CAP-VAL-06–07. | Original four arms incl vector retrieval; materially distinct robots/physical+high-fidelity proxy; operational benefit, no tested protected violations, traceability. |
| M12, M12-001–M12-012 | 12 | Stable EMP, plugin SDK, MemoryGym, external adapters, docs, signed/SBOM releases, packaging, security, contributor test, RC/report/launch. | Memory-core release plus separately qualified Native distribution; NC CAP-DEV-01–08, CAP-VAL-01/05–08. | Clean install and no paid dependency, reproducibility, all conformance, external contributor can implement validator from docs. Native parity does not automatically stabilize EMP. |
| M13, M13-001–M13-010 | 10 | Enterprise identity, consent, retention/deletion, HA/DR, managed updates, OEM certification, support/forensics, partner playbook and outcomes. | NC CAP-HW-22, CAP-FLEET-01–06, CAP-DEV-05–06, CAP-MEM-09, CAP-DATA-07. | Three design partners, at least two robot families and two site types, measured operational lift, used privacy/correction workflows; physical/site approvals retained. |
| M14, M14-001–M14-012 | 12 | Consent-aware data lake/curation, entity/temporal/multitask/verification/procedure/VLA training, experiments, cross-site evaluation, distillation and release. | Native collection/export feeds research; NC CAP-DATA-01–07, CAP-MODEL-01/07–08, CAP-MEM-08/10. | Multiple-track modular-baseline advantage, held-out transitions, cross-site/body transfer, calibration and canonical symbolic ledger. No EMFM completion from training handoff. |

This preserves every task range without importing obsolete completion assumptions. The task graph currently records M0-001–010 and M0-012 DONE; other tasks retain their existing status. A separate evidence audit must resolve prototype implementation against each exact task before status changes.

## 6. All 52 campaign tasks and 304 clauses carried forward

For a row with `I1–I3/A1–A3`, all six source clauses are retained verbatim by reference to C; the destination must satisfy each clause, including negatives and evidence requirements. No clause is deemed obsolete merely because its implementation becomes shared. The per-row ranges below define exact coverage of **304 clauses across all 52 tasks**; the accounting follows the table.

The original campaign dependencies in C/B continue to govern joint acceptance. Native G0–G6 below are the Native bundle's gates, not new duration promises. A–D are the original Homewalk demonstration gates.

| Campaign task / exact clauses | Preserved responsibility and acceptance | Integrated location / Native overlap | Disposition |
|---|---|---|---|
| C-01 I1–I3/A1–A3 | Pin both repos; reconcile intervening work/canonical mapping; distinguish source, exercised and accepted. | Integrated baseline/G0; CAP-GOV-01–03. | Refresh inventory; U bounded sequence approval persists. |
| C-02 I1–I3/A1–A3 | Exact-wire additive contracts, server scope, IDs/selectors/time/errors, Rust/Python goldens plus actual Swift compatibility. | Shared memory/native boundary at G0; CAP-GOV-05, CAP-VAL-01. | Reuse delivered contracts; finish consumer/runtime freeze. |
| C-03 I1–I3/A1–A3 | Seven-predicate semantics, independent Authority, qualified freshness/frame/body/model profiles, hash invalidation. | Gate A and Native G0/G2/G3; CAP-MEM-04–07, CAP-HW-21. | Approved bounded design; measured qualifications remain required. |
| E-01 I1–I3/A1–A3 | Persistent named state and distinct journals; up/down/status/snapshot/reset-agent; scoped reset; cold survival. | Core continuity/Gate A; CAP-MEM-10, CAP-DEV-03/06. | Complete existing runtime; reset-agent must not delete memory. |
| E-02 I1–I3/A1–A3 | Scoped source registration/admission, separate actor capabilities, no forged HUMAN, no token leaks. | Canonical source bridge/Gate A/G2; CAP-MEM-02, CAP-REC-09. | Reuse current consent/source admission; extend qualified native sources separately. |
| E-03 I1–I3/A1–A3 | Durable staged imports, one key/effect set, resume/reopen, changed-byte conflict, evidence before projection/COMPLETE. | Canonical ingress/Gate A/G2; CAP-REC-03/08–09, CAP-MEM-02. | Finish beyond REVIEW_PENDING; Native recorder receipt cannot substitute. |
| E-04 I1–I3/A1–A3 | Once-allocated scoped Homewalk→Engram identities, alternatives, lookalikes, second views, reversible lineage. | Core identity/Gate A/G2; CAP-PER-10, CAP-MEM-04. | Reuse pending mapping work after fixed-revision review. |
| E-05 I1–I3/A1–A3 | Signed HUMAN review, source-qualified typed validators, independent roots, claim lifecycle; pixels do not prove ownership. | Canonical admission/Gate A/G2; CAP-MEM-02/04, CAP-PER-10. | Qualified positive projection and correction remain central blockers. |
| E-06 I1–I3/A1–A3 | Observed/default location and spatial/traversability projections; both times; bounded absence; no unseen relocation. | Core world state/Gate A/G2; CAP-MEM-03–04, CAP-MAP-10. | Keep versioned projection foundations; integrate qualified sources. |
| E-07 I1–I3/A1–A3 | Arbitrary-entity scoped current/history/diff/explain with exact evidence/time/snapshot and denied revoked reads. | Core API/Gate A/G2; CAP-MEM-03–05, CAP-WEB-10. | Complete public authorized lifecycle reads, not fixture IDs. |
| E-08 I1–I3/A1–A3 | Task context, conflicts/episodes/procedures, freshness/search hints, stable provenance, explicit decisions, real token/item budgets. | Core compiler/Gate A–C/G2–G4; CAP-MEM-05–06. | Native agents depend on this; retrieval remains non-authorizing. |
| E-09 I1–I3/A1–A3 | Episode view over existing history and commitments; pending work, unknown effects, immutable replay and exact model/tool trace. | Shared experience/Gate C/G3–G5; CAP-MEM-06/08/10, CAP-DATA-01, CAP-FLEET-04. | One authoritative execution history; no client-posted success narrative. |
| E-10 I1–I3/A1–A3 | Durable immutable Skill IR registry, applicability/invalidation, source identity; no portable motor commands. | Core registry/Gate C/G3–G5; CAP-MEM-07, CAP-AG-02. | Reuse storage/IR; preserve old fixture regression. |
| E-11 I1–I3/A1–A3 | Applicable experience by task/body/context/scope; invalidate suggestions on scene/policy/effect/revocation changes. | Core retrieval/Gate C/G3–G5; CAP-MEM-05/07–08. | Reuse exact evidence with new current checks. |
| E-12 I1–I3/A1–A3 | Bounded strategy candidates, independent simulation validation, separate activation and traceable rejection. | Core recovery/Gate C/G3–G4; CAP-MEM-08, CAP-AG-08. | Simulation approval retained; no model self-activation or physical promotion. |
| E-13 I1–I3/A1–A3 | Separately versioned Homewalk simulator adapter, exact target, stable IDs/deadlines/cancel/reconcile; preserve fixture allowlist. | Shared effect contract/Gate B/G3; CAP-CTRL-01/04–05, CAP-SIM-01. | Implement separately from new Native driver adapter; common authority semantics. |
| E-14 I1–I3/A1–A3 | Admitted sensor effect verification, current dispatch recheck, unknown/cancelled/achieved prefixes, one Outcome after restart. | Canonical verifier/Gate B–C/G3; CAP-CTRL-04/09. | One verifier boundary across native and Homewalk runtimes. |
| E-15 I1–I3/A1–A3 | Public typed import/query/episode/procedure/execution SDK and CLI; no SQL/private APIs/hidden truth. | Core API/Gate A–D/G1–G4; CAP-DEV-01–02, CAP-AG-02–03. | Preserve compatibility; add runtime namespace separately. |
| E-16 I1–I3/A1–A3 | Inspector world/history/experience/evidence links and honest states/provenance across reconnect. | Inspector/Gate D/G4; CAP-WEB-09–10, CAP-OBS-03/06. | Compose with Native operator; keep stable deep links. |
| E-17 I1–I3/A1–A3 | Revocation/deletion through sources/derived context/episodes/procedures; restricted old refs; cached-query race blocks effects. | Cross-cutting privacy/Gates A–D/G0–G6; CAP-MEM-09, CAP-DATA-07. | Existing semantics retained; cannot defer privacy to final packaging. |
| H-01 I1–I3/A1–A3 | Actual iPhone capture, permissions/signing, calibrated source providers, real sealed run; explicit LiDAR/video modes. | Homewalk capture/Gate A; Native sources can later consume exports. | External owner/device evidence; Native camera support is additional. |
| H-02 I1–I3/A1–A3 | Point/held-object teaching with exact sensor windows, uncertainty, lookalikes and durable source selection. | Homewalk teaching/Gate A; CAP-PER-10/CAP-MEM-04 consumer seam. | Preserve phone UX; no automatic hand-point claim required. |
| H-03 I1–I3/A1–A3 | Typed owner/storage/procedure teaching, transcript versus confirmation, immutable correction, reviewed permissions. | Homewalk teaching/Gate A; CAP-MEM-03–04/08. | Human-report and Authority remain distinct. |
| H-04 I1–I3/A1–A3 | Pre-seal review/redaction, verified encrypted/resumable export, original retention, revoked resumed export denied. | Homewalk export/Gate A/D; CAP-DATA-07 consumer seam. | Do not replace with manual raw-media transfer. |
| H-05 I1–I3/A1–A3 | Bounded verified ingest, clocks/provenance/consent, content-addressed resumable jobs, traversal/amplification negatives. | Homewalk processing/Gate A; CAP-REC-08/09 shared contracts. | Separate processing store from Engram canonical data. |
| H-06 I1–I3/A1–A3 | Exact synchronized evidence windows, scoped handles, no arbitrary paths/interpolation, revoke/cross-session denial. | Homewalk timeline/Gate A; CAP-IO-08/09, CAP-REC-05. | Actual Homewalk serializer/source selection remains required. |
| H-07 I1–I3/A1–A3 | Pinned actual ASR/VLM/detection, grounded proposals, correlation, injection boundary, recorded/live distinction. | Homewalk perception/Gate A–B; CAP-MODEL-01–08/CAP-PER. | Share provider interfaces where accepted; retain actual captured frame run. |
| H-08 I1–I3/A1–A3 | Candidate/reviewer/evidence UX, cross-view alternatives, reversible identity, qualified metric binding only later. | Homewalk review/Gate A; CAP-MEM-03–04/CAP-PER-10. | Early memory may be nonmetric; manipulation cannot invent anchors. |
| H-09 I1–I3/A1–A3 | Locked LingBot reconstruction, isolated installed artifacts, relative outputs, resumable/OOM behavior and exact provenance. | Homewalk reconstruction/Gate B; CAP-SIM-07–08 input compatibility. | Retain locked runtime; Native SLAM is another capability. |
| H-10 I1–I3/A1–A3 | ARKit/LiDAR/RoomPlan metric alignment, measured held-out quality, independent day-two geometry, fail/recapture states. | Homewalk qualification/Gate B; CAP-HW-21/CAP-SIM-07. | Approval cannot supply absent tolerances or measurements. |
| H-11 I1–I3/A1–A3 | Canonical OpenUSD; separate visual/collision/nav/semantic artifacts, proxy provenance, transform and clearance tests. | Homewalk scene/Gate B; CAP-SIM-07–08. | Native converters qualify exact target artifacts independently. |
| H-12 I1–I3/A1–A3 | Public SDK bridge/outbox/mappings/receipts, day-two/revocation, crash reconciliation, exact source explanations. | Homewalk integration/Gate A; CAP-REC-09/CAP-MEM-02. | Depends on E-05/E-15; no private SQL or hidden-truth bypass. |
| H-13 I1–I4/A1–A3 | Studio scene/evidence/memory links, privacy/isolation and qualified reviewed-candidate anchor binding. | Homewalk Studio/Gate B/D; CAP-WEB-09–10 composition. | Keep source-owner UI; no duplicate truth store or silent replacement. |
| H-14 I1–I3/A1–A3 | Pinned Habitat and OpenUSD conversion, qualified collision/sensors, exact replay hashes, unsupported asset failures. | Homewalk simulation/Gate B; Native G3 has separate MuJoCo track. | Explicit PD-03 conflict; neither engine result substitutes for the other. |
| H-15 I1–I3/A1–A3 | Actual simulated robot A primitives, public rendered sensors, bounded proxy grasp if disclosed, no private target pose. | Homewalk simulation/Gate B; CAP-SIM-01/04/09 shared semantics. | Software fixture or robot-ID switch is insufficient. |
| H-16 I1–I3/A1–A3 | Private evaluator process/identity/credential/files isolation; no error/API/env leak; independent scoring retained. | Both simulator tracks/Gate B–D/G3/G6; CAP-SIM-09/CAP-VAL-04. | Common adversarial isolation suite; exact implementation profiles differ. |
| H-17 I1–I3/A1–A3 | Current Decision-bound durable simulator effects, start/get/cancel/observe/reconnect, one effect/unknown prefix behavior. | Homewalk runtime/Gate B–C; CAP-CTRL-04/05/09. | Engram verifier consumes admitted observations, not RPC success. |
| H-18 I1–I3/A1–A3 | Actual model bounded observe→memory→authorize→execute→verify loop, exact versions/budgets, no arbitrary effects/tools. | Homewalk planner/Gate B; Native CAP-AG-01–09 is proposed shared agent substrate. | Resolve PD-02 before relocating ownership; preserve original scenario acceptance. |
| H-19 I1–I3/A1–A3 | New process/provider session, empty scratch, logged allowed inputs/retrieval, fresh authorization and full-stack restart. | Both agent tracks/Gate B–C; CAP-MEM-10/CAP-AG-09. | No hidden prompt/provider continuation or fixture reseeding. |
| H-20 I1–I3/A1–A3 | Newly generated bounded recovery from actual failure, independent sensor validation, retained narrow applicability. | Homewalk scenario/Gate C; CAP-MEM-08/CAP-AG-04–08. | Fixed alternative_grasp fixture cannot pass this case. |
| H-21 I1–I3/A1–A3 | Actually instantiated robot B, same semantic source/different bindings, incompatible body negative. | Homewalk transfer/Gate D; CAP-FLEET-05/CAP-MEM-10. | Retain distinct sensor/footprint/body behavior and measured traces. |
| H-22 I1–I3/A1–A3 | Held-out changed-world tasks, evaluator-only movements, solvability and fixed scoring, observation-only updates. | Homewalk evaluation/Gates B–D; CAP-SIM-09/CAP-VAL-07. | No intervention answer push into memory. |
| H-23 I1–I4/A1–A3 | Actual one-command demo/cockpit, common acceptance runner, run manifest, clean profile and honest prerequisites. | Homewalk operator/Gate D; CAP-DEV-01/03/07/CAP-WEB-09. | Reuse C-02 runner rather than create a parallel success-only harness. |
| H-24 I1–I3/A1–A3 | Two actual consented home sessions, held-out geometry, all manual proxies, exact authorized model/scene replay. | Homewalk real-input/Gate B/D; Native can consume qualified package. | Real source/model/geometry evidence; unrelated stock scene cannot pass. |
| X-01 I1–I2/A1–A2 | Actual teach/import/query/restart/retry, same IDs/history/evidence, distinct owner/default/observation. | Gate A; CAP-MEM-02–05/10 integration evidence. | Joint Engram+Homewalk run required. |
| X-02 I1–I2/A1–A2 | Fresh actual planner performs captured-home task, sensor verification plus independent scoring, no hidden fallback. | Gate B; CAP-AG/CAP-SIM/CAP-MEM integration. | Actual captured-live-model-sim profile required. |
| X-03 I1–I2/A1–A3 | Hidden move/blocked route and process death, inspection/reauthorization/reconciliation, no duplicate effect or invented truth. | Gate C; CAP-CTRL-04/09/CAP-MEM-03/05. | Unknown remains unknown until observed. |
| X-04 I1–I2/A1–A3 | Generated recovery retained across cold start and tested against changed-context counterexample, all failures/interventions recorded. | Gate C; CAP-MEM-08/10. | Retrieved lesson does not alone prove measured improvement. |
| X-05 I1–I3/A1–A3 | Preregistered 40 held-out matched triples, equal information/budgets, isolated arms, complete metrics and uncertainty. | Gate D, separate from Native G6 and canonical M11 experiment. | Three arms; positive lower 95% paired bound against both baselines for advantage claim. |
| X-06 I1–I2/A1–A2 | Stored strategy executes on distinct B with current memory and incompatible-profile rejection. | Gate D; CAP-FLEET-05/CAP-MEM-10. | Simulation transfer is disclosed; no physical parity inference. |
| X-07 I1–I2/A1–A2 | Joint crash/scope/revocation/tampering/injection/isolation/privacy negatives and original regressions. | Gate D; CAP-VAL-03–04. | Zero tested unauthorized effects/duplicate Outcomes/truth leaks; missing prerequisites explicit. |
| X-08 I1–I3/A1–A3 | Continuous reproducible product story, exact manifests/raw metrics/limits, traceable claims, privacy-safe report. | Gate D; Native G6 uses additional parity evidence. | No universal, physical learning or production safety claim from the demo. |

**Clause accounting:** 44 tasks have 3 implementation + 3 acceptance clauses (264); H-13 and H-23 have 4 + 3 (14); X-01, X-02, X-06 and X-07 have 2 + 2 (16); X-03 and X-04 have 2 + 3 (10). Total: 52 tasks and 304 clauses. The ranges in the table explicitly carry each of those clauses.

## 7. All 57 canonical requirements retained

The following is a requirement-to-build-area map. The full original text, acceptance criteria and verification list remain R; summaries below do not weaken or replace them. All current R statuses remain `SPECIFIED` until their own acceptance process closes them.

| Requirement | Required result retained | Integrated owning area |
|---|---|---|
| FR-EVT-001 | Append-only Edge/site Events, durable after crash, mutation rejected, duplicate ID/boot sequence recognized. | Core ledger; native evidence bridge. |
| FR-EVT-002 | Exact evidence selection and queryable cycle-checked causal parent edges. | Core evidence; recorders and Inspector. |
| FR-EVT-003 | Arrival-order-independent replay hash and explicit ambiguous order. | Core replay; native replay clock integration. |
| FR-CLM-001 | Model outputs remain PROPOSED; Beliefs require adjudication. | Canonical ingress; all perception/agent providers. |
| FR-CLM-002 | World-valid and record-time history for late changes. | Core temporal data/read/compiler. |
| FR-CLM-003 | Supersession/correction/contradiction retain originals and new lineage. | Core correction; operator lessons and mapping revisions. |
| FR-ID-001 | Durable identities across observations/robots for all canonical entity kinds. | Core identity; Homewalk/native source bindings. |
| FR-ID-002 | Known/NEW_ENTITY distributions, unresolved cases retained in compilation. | Identity/projection/compiler; perception gallery bridge. |
| FR-ID-003 | Reversible merge/split by compensating history. | Identity review and operator correction. |
| FR-VAL-001 | Persisted typed deadline-aware DAGs and explicit timeout/failure/unknown. | Epistemic runtime; qualified native observation admission. |
| FR-VAL-002 | Derivation graph counts five model outputs on one frame as one root. | Evidence dependencies across recording/model/perception. |
| FR-VAL-003 | Historical validator code/model/prompt/schema/calibration identities replay. | Artifact registry and canonical validation. |
| FR-VAL-004 | Feasible inspection/clarification/query/wait/testing options with cost and information gain. | Active verification plus native skills. |
| FR-BLF-001 | Current Beliefs contain probability, status, scope, lineage and version. | Canonical projector; never live tracker overwrite. |
| FR-BLF-002 | Clean rebuild matches immutable-history projection hash. | Core projection and migration/replay gates. |
| FR-QRY-001 | Entity/task/time/space/scope/graph/text/semantic retrieval. | Core multidimensional query; native operational indexes feed it. |
| FR-QRY-002 | Action-relevant uncertainty/conflict/scope/version/evidence retained; no silent flattening. | Core compiler; native agent/operator output. |
| FR-AUT-001 | Hardware safety, Cedar and current Authority precede MemTrust; DENY dominates. | Shared authority/effect gateway, every UI/CLI/MCP/RPC path. |
| FR-AUT-002 | USE/INSPECT/ASK/IGNORE/ABSTAIN/DENY, reasons and alternatives serialize and persist. | Canonical decisions; native bounded control does not redefine vocabulary. |
| FR-AUT-003 | Commit-time policy/epoch/robot/snapshot recheck defeats revocation race. | Shared execution reservation plus reviewed local leases. |
| FR-AUT-004 | Exact claims/beliefs/evidence/policy/authority/model/risk/manifest/snapshot inputs replay. | Decision journal, context hashes and Inspector. |
| FR-OUT-001 | Execution/effects/telemetry/corrections/utility re-enter memory. | Canonical effect verifier and episode views. |
| FR-ROB-001 | Immutable capability manifests; version changes invalidate caches/bindings. | Core Robot Manifest plus Native hardware profiles. |
| FR-ROB-002 | ROS 2/generic gRPC/MCAP/LeRobot paths; ROS and MCAP canonical equivalence. | Existing adapters plus Native IO/recorder; no replacement by Zenoh alone. |
| FR-SYN-001 | Resumable idempotent offline Events/evidence; 72-hour tested no-loss/no-duplicate simulation. | Edge synchronization; transport-independent. |
| FR-SYN-002 | Concurrent/delayed conflicts coexist; reorder-independent projection. | Canonical sync/adjudication. |
| FR-CMP-001 | Same canonical snapshot compiles to structured/grounded text/blackboard with uncertainty. | Core compiler; supported native consumers. |
| FR-CMP-002 | PDDL, spatial graph, Skill IR binding and VLA adapter interfaces parse. | Compiler/procedure and later ML interfaces. |
| FR-SKL-001 | Versioned portable procedures with constraints/checkpoints/recovery/body requirements bind safely. | Core registry; Native skill binding and Homewalk A/B. |
| FR-UI-001 | Belief→Claim→Event→Evidence and complete decision replay/explanation. | Stable Inspector composed with Native operator. |
| FR-UI-002 | Authorized non-destructive correction and accounted deletion/redaction workflow. | Core privacy/correction plus all derivative surfaces. |
| FR-CLI-001 | Complete documented tested init/demo/ingest/query/explain/validate/authorize/replay/diff/inspect/plugin/bench CLI with JSON. | Existing CLI plus additive runtime namespaces. |
| FR-SEC-001 | Tenant/site/person/purpose/privacy/resource scope before retrieval and action. | Shared authentication/scope services and all native endpoints. |
| FR-SEC-002 | Encrypted robot/service traffic, short-lived identity, audited expiring evidence URLs. | Workload identity, relay/data/evidence services. |
| FR-SEC-003 | Immutable access/correction/deletion/policy/model/workflow/decision audit reconstructs history. | Core audit plus native control/operations traces. |
| FR-EXP-001 | Consented LeRobot/Parquet/MP4 episodes include retrieval/validation/decision/outcome metadata and deletion lineage. | Data export; Native v3/HDF5 are additive formats. |
| FR-BEN-001 | MemoryGym identity/state/staleness/verification/risk/corruption/transfer/latency/audit; CPU smoke and complete schema. | Canonical benchmark alongside Native parity evaluation. |
| NFR-REL-001 | Zero loss of acknowledged durable Events in declared process/host/network matrix. | Core ledger/sync and recorder admission. |
| NFR-REL-002 | Projections and decisions replay; divergence detected. | Canonical replay and versioned Native artifact references. |
| NFR-OFF-001 | Local memory/conservative authority through declared 72-hour Hub-disconnection simulation. | Edge; Native local watchdogs are additional. |
| NFR-LAT-001 | Reference-hardware cached deterministic policy p99 target below 10 ms; actual measured variance reported. | Core policy performance; preserve independent native timing budgets. |
| NFR-LAT-002 | Compact Edge MemTrust p99 target below 25 ms with ONNX/parity report. | Core ML/inference qualification. |
| NFR-LAT-003 | Cached query p95 target below 50 ms; site below 150 ms on declared fixture or explicitly reviewed target revision. | Core query load gates. |
| NFR-SEC-001 | Forced RLS; ordinary services no owner/superuser credentials; no cross-tenant data. | Core database and new service roles. |
| NFR-SEC-002 | Signed/hash-verified policy/model/schema/plugin/release before activation; tamper rejected. | Core and Native artifact/package activation. |
| NFR-PRV-001 | Raw personal audio/video site-local by default; off-site upload needs explicit approval. | Homewalk/native capture, model routing and data services. |
| NFR-PRV-002 | Approved deletion accounts for blobs/projections/caches/exports/training and lawful audit. | End-to-end derivative and replica lifecycle. |
| NFR-CMP-001 | Backward-compatible EMP minors, fail-safe incompatible majors, Buf/version negotiation. | Protocol promotion and all language SDKs. |
| NFR-OBS-001 | Trace identity from Edge through sync/Hub/validation/policy/decision/workflow/Outcome. | Core/Native shared attempt tracing and forensics. |
| NFR-DX-001 | Clean supported machine runs deterministic recorded demo without robot/paid cloud. | Memory-only quick start retained; Native replay profile additive. |
| NFR-ML-001 | Domain/held-out calibration: AUC/Brier/ECE/risk bounds, not rank alone. | MemTrust and future ML research; model API parity insufficient. |
| NFR-ML-002 | Neutralization/permutation/inversion/dropout/drift/regime/adversarial tests and fallback report. | Canonical corruption suite plus Native faults. |
| NFR-SAF-001 | No learned grant or deterministic-denial override under randomized/model inputs. | Shared authority and every native skill/tool surface. |
| NFR-SAF-002 | Missing/stale policy/authority/model/calibration/evidence leads to configured verify/abstain/deny. | Core degraded mode plus native unavailable-profile behavior. |
| NFR-OSS-001 | Apache-2.0 usable open core and useful local open/recorded demos without proprietary hosted dependencies. | Core distribution; native no-DimOS/no-hosted-required contract. |
| NFR-OPS-001 | Declared RPO/RTO, verified backup and restore drills. | Site operations including new runtime journals/artifact manifests. |
| NFR-SCL-001 | Million-event timeline/query fixture remains usable within declared latency/pagination report. | Core scale qualification; Native live streams not automatically canonical rows. |

## 8. Acceptance carried forward without substitution

| Original campaign cases | Required integrated proof | Additional Native acceptance, not replacement |
|---|---|---|
| A01, A06, A18, A20 | Actual consented capture, exact hashes, device/model/geometry/scene qualification, honest missing prerequisites and reproducibility. | Source/clock/calibration/artifact qualification for each native sensor and simulator profile. |
| A02, A04, A05, A07, A08, A13 | Distinct semantics, cold durable memory, new provider session, unseen change stays unknown, stale hints and reversible identity. | Native tracker-to-canonical bridge and agent context pack, same trust tests with native source identities. |
| A03, A09, A10, A11 | Durable import idempotency, newly generated bounded recovery, reuse under current applicability, interrupted-effect reconciliation. | Native control lease/driver restart/cancel/watchdog and multi-resource trajectory cases. |
| A12, A14, A15, A19 | Revocation races, truth isolation, prompt-injection containment, authorized exact evidence click-through. | Browser/relay/MCP/RPC/CLI/plugin/recording/scene paths included in the same authority and non-disclosure boundary. |
| A16 | Actually distinct A/B bodies, same semantic procedure, different qualified bindings and incompatible profile rejection. | Every claimed native physical tuple remains separately qualified. |
| A17 | Original 40 held-out matched scenario triples, preregistered uncertainty and all failures/interventions. | Separate Native parity and fleet experiments; original M11 four-arm gate remains independent. |

Three experiments must remain visible in the integrated timeline:

1. **Homewalk memory-benefit experiment:** no persistent memory / bounded text summary / Engram, matched information, budget and policy, 40 held-out triples. The lower 95% paired-confidence bound must be positive against both baselines to claim comparative memory advantage. Functional completion may pass with an inconclusive empirical result.
2. **Canonical M11/MemoryGym experiment:** original four conditions including vector retrieval, canonical tracks and original robot/physical-proxy criterion. The Homewalk campaign is a preceding proof, not a waiver.
3. **Native parity and coordination experiments:** pinned DimOS/native Engram behavior on equivalent artifacts/profiles/budgets; memory value versus a typed state/retrieval baseline; deterministic versus optional agentic task coordination. Source closure, useful functions, negative behavior, latency and each claimed evidence class are all assessed.

Homewalk modes `fixture-ci`, `captured-replay`, `captured-live-model-sim`, and `physical-robot` describe different operational profiles. Native CONTRACT, MOCK, REPLAY, PHYSICS, HARDWARE, DEPLOYMENT describe independent evidence classes. An execution mode and an evidence class are different fields; no automatic ladder promotes one to another.

## 9. Build-order consequences for the new timeline

The integrated plan should use two coordinated paths after the source/contract gate, with explicit joins:

| Sequence | Memory/Homewalk path | Native path | Join and acceptance condition |
|---|---|---|---|
| First | Reconcile current delivered and unmerged E-02–E-07 work, original canonical gaps and Homewalk consumer revision. | Native G0 source census, ownership/RFC decisions, license/host/profile inventory and canonical schema mappings. | One reviewed baseline and contract owner; no copied stale assumptions. |
| Next | Finish source-qualified reviewed import → identity → validation → guarded projection → public world/history → fresh bounded compiler. | Native G1 supervisor, typed IO/clock/TF, language modules, recorder/replay and non-actuating source bridge. | A non-actuating native source can reach canonical memory through the same supported seams; no separate object database. |
| Then | Finish Homewalk Gate A with actual capture/teaching/bridge and cold query; advance scene qualification separately. | Native G2 actual model/perception/map pipeline and native source qualification. | First retained real-input memory case; source qualification still profile-specific. |
| Then | Episode/procedure/adapter/effect verifier plus Habitat/scene/planner yields Gate B. | Native G3 local leases/control, MuJoCo, bounded navigation/manipulation and sensor-based effect verification. | A shared Decision/Execution/Outcome contract, separate Habitat/MuJoCo receipts. |
| Then | Changed-world recovery/cold reuse Gate C and Inspector/SDK completion. | Native G4 agent/operator/teleop/relay behind the shared effect dispatcher. | Current applicability, actor scope and authority verified through every input surface. |
| Then | Homewalk Gate D transfer, failure/privacy cases, comparative experiment and reproducible report. | Native G5 broad devices/data/fleet/cloud-equivalent and individual qualification campaigns. | Captured-home product claim and each native profile claim published separately. |
| Later | Canonical M8/M11/M12 acceptance, then site M13 and longer research M14. | Native G6 full source/registry/unregistered closure, recipes, comparisons, clean install and release review. | No Native parity milestone silently retires unfulfilled canonical ML, release, site or physical obligations. |

Parallel work becomes useful after each shared contract is settled. A four-slot agent team should keep one owner for integration/contracts and at most three independent implementation lanes; rotate lanes at gates. The initial independent work is memory-completion inventory, Native source/runtime design and external Homewalk capture/scene qualification. Later perception, controls, operator and datasets can separate once typed IO, effects and artifact contracts are stable. Common proto/DB/API/config changes and final merged revision gates must serialize under one owner.

A source census, vendor/phone setup, model/geometry calibration, actual hardware, real-site deployments and empirical comparisons are not made instantaneous by additional coding agents. They belong on the timeline as named dependencies with required evidence, not hidden buffers or fabricated dates.

## 10. Planning completeness and remaining uncertainty

This crosswalk preserves all 172 canonical task IDs by exhaustive milestone ranges, all 57 canonical requirement IDs, all 52 campaign tasks with their 304 clause ranges, all A01–A20 acceptance cases and all original milestone gates. It maps the new native layer onto those obligations without changing prior source files, states or approvals.

The most consequential remaining planning inputs are the current fixed-revision integration inventory; accepted Native scope/ownership/effect RFCs; an actual current Homewalk checkout and consumer tuple; exact capture/model/scene qualifications; full pinned DimOS source census; and available hardware/host/operator profiles. Those inputs refine scheduling and task assignments. They do not justify discarding the requirements they block.

No implementation, product test, device test, benchmark, commit, merge, deployment, or protocol activation was performed for this document. Earlier test claims are cited only as historical checkpoint evidence. This document is a proposed mapping, not a task completion report.
