# Engram integrated delivery plan

Planning version 0.1, 10 September 2026. Companion to the [new product specification](PRODUCT_SPEC.md).

**Planning only.** No implementation starts, staffing commitments, purchases or physical tests are authorized by this schedule. Earlier task graphs and evidence remain unchanged. T0 is the future date on which implementation is authorized and the stated resources are available; it is not today's date automatically.

## 1. How to interpret the timeline

The useful next product is a complete durable-memory experience, followed by a native reference application and changed-world recovery. Full public DimOS breadth plus the original long-term Engram vision is a substantially larger program. A short agent burst can close bounded software work; it cannot make device availability, cross-repository adoption, empirical qualification or site outcomes happen in parallel by assertion.

The native bundle supplies **no duration estimates**: 206 capability tasks have `estimated_duration: null`; 19 integration tasks omit the field. Its fourteen dependency waves indicate ordering feasibility, not fourteen weeks or fourteen releases. The estimates here are new engineering planning judgments, not measured velocity, contractual commitments or statistical confidence intervals.

The baseline assumes **one full-time accountable engineer/integrator, a maximum of four simultaneous Codex agents, and scheduled access to Homewalk, robotics/operator and infrastructure support**. The main agent coordinates contracts/integration and three agents implement bounded independent slices. Four agents are not treated as four full-time robotics engineers. If the principal is part-time or operator/consumer access is absent, these dates do not apply unchanged.

No answer to the optional staffing question was available when this initial timeline was drafted. This is an explicit working assumption, not an inferred staffing commitment.

### 1.1 Milestone forecast from T0

All ranges are **cumulative elapsed time**, allowing overlap after dependencies clear. They are not durations to add. The upper ends are planning cases with rework, not worst-case bounds; unresolved external dependencies can exceed them.

| Milestone | Principal + four agents | Small team: 3–5 engineers + agents | Staffed team: 6–8 engineers + agents | Confidence before R0 |
|---|---|---|---|---|
| R0: candidate delivered, census/reconciliation and contract decisions | 2–4 weeks | 2–4 weeks | 2–4 weeks | Medium-low; current failures and approvals dominate |
| R1: real capture becomes persistent, reviewed, explainable memory | 6–12 weeks | 4–8 weeks | 4–7 weeks | Low-medium; Homewalk and positive qualification required |
| R2: native mixed-language reference app with real physics | 12–22 weeks | 8–14 weeks | 6–12 weeks | Low; new runtime/control contracts and Linux profile |
| R3: complete changed-world recovery/retention/transfer demo, functional gate | 24–40 weeks | 14–24 weeks | 10–18 weeks | Low; real models/scenes and cross-repo integration |
| R4: first qualified physical-device pilot | 36–60 weeks | 20–36 weeks | 16–28 weeks | Low; assumes device/operator access and applicable approvals |
| R5-S: broad native software coverage with replay/physics qualification, hardware rows still open | 60–100 weeks | 36–60 weeks | 24–44 weeks | Low; source census can expand scope |
| R5: full native parity closure including required profile evidence | 78–156+ weeks | 52–104+ weeks | 36–78+ weeks | Very low; hardware, packaging and deployment dominate |
| R6: original calibrated-model, flagship, partner and learned-memory obligations | Planning horizon 104–208+ weeks | Planning horizon 78–156+ weeks | Planning horizon 52–130+ weeks | Research/program horizon only; no credible completion commitment yet |

R5-S is a planning checkpoint inside R5, not a relabeling of software coverage as full parity. R6 research starts earlier in parallel once data and evaluation infrastructure exist; it is not scheduled to begin after every hardware port. Its successful research outcomes cannot be guaranteed even within the horizon.

The Homewalk comparative-advantage result is a separate empirical gate after preregistration and sufficient trials. R3 can demonstrate correct functional behavior while the advantage result is inconclusive or negative. Likewise a first device pilot is not support for every family or a real-site production release.

### 1.2 Why these ranges are broad

The current candidate contains significant implementation to preserve, but its final combined verification is unfinished. Most of the proposed supervisor, typed live IO, native SDK, effect gateway, physics, browser relay and broad hardware work is new. Sensor/model/identity qualification and cross-repository integration have unknown input availability. The 312 registry mappings are initial routing rather than closed concrete graph equivalence.

The planning model combines: (a) serial contract and gate work; (b) independent implementation streams with only three implementation slots; (c) mandatory integration/review/test cycles; and (d) external qualification queues. It does not divide 225 tasks by agent count. It does not apply the earlier conversational 1.5–2.5× speedup estimate as measured throughput.

After R0, replace these bands with estimates for ready slices and measured cycle time. After two accepted integration cycles, forecast from median and slower-cycle throughput, actual dependency waits and available qualification capacity. Keep optimistic/working/downside forecasts separate; do not backfit a desired launch date.

## 2. The first four weeks, if authorized

| Window | Coordinator / principal | Parallel work A | Parallel work B | Parallel work C | Exit evidence |
|---|---|---|---|---|---|
| Week 1 | Freeze main/candidate, inspect approvals and exact task/source deltas; define one integration target | Audit candidate source/reports and missing gate registration | Obtain pinned DimOS checkout and run/read complete source census | Reconcile Homewalk consumer, capture/scene/model inputs and external owners | Candidate recovery inventory; source delta; concrete contract conflicts; profile/input availability register |
| Week 2 | Resolve accepted boundary decisions; integrate only ready existing work | Candidate defect fixes after reproducible diagnosis | Interface/ABI/clock/effect contract design and cross-language fixture plan | Positive qualified memory test/profile design against actual available sources | Reviewed decisions and dependency graph; no invented qualifications |
| Week 3 | Freeze candidate for full fmt/lint/test/persistence/reviews | Address proven gate failures in isolated successor slice | Non-actuating runtime/app-compiler slice after shared contracts accepted | Source-qualified Claim/projector slice after source/profile decisions | Either an exact delivered baseline or retained failure with named next action |
| Week 4 | Update consumer tuple and R1/R2 estimates; select next ready slices | Public memory reads/compiler integration | Typed stream/recorder/native SDK slice | Homewalk bridge/cold-import compatibility in its authorized repository | R0 closeout or explicit remaining blockers; first source-backed vertical slices |

Week labels are intended sequencing, not permission to bypass an unresolved predecessor. While the main tree is frozen for integration evidence, other agents may work in isolated branches but may not change the tested tree, shared manifests or the claimed revision. If a lane is blocked, move it to another dependency-ready task; keep the original requirement open.

## 3. Integrated work packages

These are planning groupings, not new executable task IDs or replacements for the canonical graphs. Before coding, each group decomposes into reviewable task branches with exact inherited source IDs and acceptance clauses. A group closes only when its full relevant inherited criteria close.

| Package | Product deliverable / acceptance owner | Dependency | Inherited scope | Principal baseline active-work allowance |
|---|---|---|---|---|
| P00 | Freeze/recover candidate and deliver exact verified integration | Current `main`/`a7d5353` audit | Existing pending E-02/E-03/E-04/E-05/E-06 reports | 1–3 weeks, failure-dependent |
| P01 | Close pinned source census, per-file/graph/license inventory and gaps | Access to exact source | NP-GOV-01/02/04, all UP rows and discovered surfaces | 2–4 weeks initially; detailed artifact review continues |
| P02 | Accept architecture/ownership/ABI/effect/profile decisions | P01 initial findings; canonical contracts | NP-GOV-03/05/06/07/08; D-01–D-10; C-02/C-03 | 2–5 weeks initially, shared-contract critical path |
| P03 | Positive qualified reviewed source → identity → Claims → Beliefs | P00/P02; actual qualification inputs | E-02–E-06, native MEM/PER integration | 4–8 weeks; external evidence can extend |
| P04 | Scoped world/history/explanation/compile and invalidation | P03 usable seam; query contracts | E-07/E-08/E-15/E-17; M6/M7; CAP-MEM | 3–6 weeks |
| P05 | Homewalk capture/teaching/export/bridge and cold real-input acceptance | P02/P03/P04; Homewalk owner/device | H-01–H-08/H-12/H-13/H-23/H-24, X-01 | 4–10 weeks in external workstream; rebaseline current Homewalk first |
| P06 | Native app graph/compiler/config/plugin lifecycle/supervisor | P02 accepted contracts | All NP-RT including -90, relevant NP-DEV | 5–9 weeks |
| P07 | Typed IO, native SDKs, QoS, shared memory, clocks/TF | P06 descriptor/plan seam | All NP-IO including -90, NP-RT-11 | 5–10 weeks |
| P08 | Recorder/replay/import/backfill/query and source linkage | P07 header/time/source contract | All NP-REC including -90; canonical M1/M3 seams | 3–6 weeks |
| P09 | Sensor/model/profile registry and initial perception/geometry | P07/P08, approved artifacts and actual inputs | All NP-MODEL/NP-PER/NP-MAP; first bounded profile before full breadth | 6–12 weeks for reference; remaining variants estimated separately |
| P10 | Effect reservation, local leases, resource arbiter and gateway: bounded reference software first; full control acceptance later | P02/P06/P07/P26; current Authority/Execution. Full acceptance also requires P13/P14 and complete inherited E criteria | All NP-CTRL, E-09/E-11/E-12/E-13/E-14/E-17 | 5–9 weeks for reference software; full integrated qualification is later |
| P11 | Actual physics, scene artifacts/cooking/isolation | P07/P10; engine/artifact decision | All NP-SIM; H-09–H-17; separate Habitat and MuJoCo tracks | 5–10 weeks initial reference, excluding unavailable captures/assets |
| P12 | Navigation and manipulation reference bindings | P09/P10/P11; robot model/feedback | All NP-NAV/NP-MAN; H-15/H-17/H-21 | 6–12 weeks initial recipes; full algorithm breadth continues |
| P13 | Complete episodes/procedure store/applicability/new recovery product after early P26 contracts | P03/P04/P26/P10 reference software/P11 | E-09–E-12/E-14; canonical M9/M10; NP-MEM | 4–8 weeks |
| P14 | Fresh agent, authorized skills/MCP, real-model recovery/transfer | P04/P12/P13/P28; actual model and Homewalk planner | NP-AG beyond early AG-01; H-18–H-22; X-02–X-04/X-06 | 4–8 weeks plus empirical trials |
| P15 | Unified operator/Inspector trace and local browser SDK/relay | P06/P07/P10 reference/P27; existing UI/Scope contracts | NP-WEB/NP-OBS; E-16; H-13/H-23 | 5–9 weeks initial product; remaining remote/cockpit breadth continues |
| P16 | Complete keyboard/joystick, phone/Quest and remote session/transport parity | P10/P12/P15/P27; input devices/network profiles | NP-TEL beyond early TEL-01, plus complete TEL integration; remaining NP-WEB | 5–10 weeks software; device/browser/network evidence separate |
| P17 | Demonstration lifecycle and independently verified dataset exports | P08/P10 reference/P13/P27; source privacy | All NP-DATA | 3–6 weeks |
| P18 | Fleet tasks, broadcast, ownership, handoff and shared knowledge | P04/P10/P13/P15/P28 plus HW-01 profile seam, multiple profiles | All NP-FLEET; relevant canonical M3/M9/M13 | 4–8 weeks initial coordination; site trials separate |
| P19 | Hardware drivers and per-tuple qualification | P07/P09/P10/P12; exact device access | All NP-HW; 21 family rows expanded into exact tuples | Per-profile estimate required after census; no credible single allowance |
| P20 | Developer distribution, remote data/identity and operations | P06–P19 as relevant | Remaining NP-DEV/NP-WEB/NP-OBS; M0-011/M12/M13 | 5–10 weeks for first release profile; broader packaging continues |
| P21 | Complete coverage, adversarial/differential/performance and release | Every applicable package + external evidence | All NP-VAL and domain -90; AC-NATIVE-001–057 plus missing coverage; all UP rows | 4–8 weeks initial final campaign plus defect/requalification loops |
| P22 | Homewalk full functional and three-arm memory-benefit campaign | P05/P11/P14/P15; A01–A20 prerequisites | X-01–X-08, 40 held-out matched triples | 3–6 weeks after prerequisites; no success guarantee |
| P23 | Original calibrated MemTrust, verification, flagship and protocol release | Canonical dependencies and real benchmark corpus | M5/M7/M8/M9/M10/M11/M12, all original requirement thresholds | Separate research/acceptance estimates at R0; not covered by native task count |
| P24 | Enterprise/partner program and embodied-memory research | Qualified sites/robots/data/consent/calibration | All M13/M14 requirements | Separate staffed research/field program; funding, data and partners unresolved |
| P25 | Complete original M0–M7 formal acceptance alongside native reuse | Each canonical task's original dependencies; accepted governance mapping | M0-011, all M1–M7 task criteria including ledger chaos, 72-hour offline, workload identity/mTLS, robot adapters, VLM swap/shadow, full validator DAG, compiler forms/SLOs and production Cedar/Authority gates | Allocate per original task at R0; no completion credit solely from a native analogue |
| P26 | Early commitment/procedure/applicability, bounded recovery/cancel, admitted effect and revocation prerequisite contracts | P00/P02/P03/P04; reuse existing execution/Skill IR; no dependency on later native physical runtime | Explicit bounded prerequisite slices of E-09/E-10/E-11/E-12/E-14/E-17, required by control. Full original E acceptance remains later | 3–6 weeks, pulled forward into R2 path; full dynamic recovery excluded |
| P27 | Basic keyboard/joystick intent, engagement and deadman contract for native reference | P07/P10 reference and exact NP-TEL-01 source dependencies | NP-TEL-01; WEB-01 and DATA-01 predecessor | 1–3 weeks initial seam, counted within teleop effort rather than added twice |
| P28 | Basic provider-neutral agent-session interface | P06/P07/P04 MEM-01 seam, P09 MODEL-01 seam and P10 reference CTRL-01 seam; exact NP-AG-01 acceptance dependencies still apply | NP-AG-01; FLEET-01 predecessor, without later agentic recovery requirements | 1–3 weeks initial seam, counted within agent effort rather than added twice |

An active-work allowance describes how long a focused stream may occupy a lane with its principal's review; it is not person-weeks, billable hours, a calendar promise or a per-task benchmark. Rows have shared work and cannot be summed mechanically. P09/P11/P12/P15 first-profile allowances exclude completing every variant, explicitly retained in P19/P21 and the capability register.

P25 is a planned acceptance stream that must receive explicit capacity in the implementation schedule: M1/M2 obligations attach to P03/P04/P08; M3 offline, identity and robot-adapter gates attach to P07/P19 before offline/physical support claims; M4 model-provenance/hot-swap gates attach to P09; M5 full validator DAG attaches to P03/P23; M6 retrieval/compiler forms and privacy/latency attach to P04; M7 production Cedar/Authority policy signing, revocation and races attach to P10/P20 before a production pilot claim. M0-011 supply-chain and hosted CI evidence attach to P20/release. Native reuse closes only the actually shared acceptance criteria, leaving exact original residuals on the named stream. R1–R3 may remain bounded non-production releases while these larger canonical gates are open.

## 4. Preserve both dependency graphs

### 4.1 Memory product critical path

`candidate delivery → qualified source/identity/positive projection → public scoped reads/compiler → real Homewalk bridge/cold import → fresh planner + qualified scene → authorized simulation/effect verification → new recovery → retained procedure/applicability → cold reuse/robot transfer → complete experiment`

Consent/authority/invalidation, public interface compatibility and truth isolation are cross-cutting gates, not end-of-project polish. Early R1 does not require full scene reconstruction; R3 does.

### 4.2 Native platform critical path

`pinned census → accepted additive contracts → app supervisor/descriptors → typed IO/native SDK/clock/TF → recorder + sensor/model profiles → local effect gateway → actual physics + navigation/manipulation → browser/agent/teleop → hardware/fleet/data breadth → per-profile operations + source-coverage closure`

The source graph allows wide work after early contracts, but that is not universal readiness. The current E dependencies remain unresolved until their real acceptance closes. Standalone interface/fixture work may progress under a bounded assignment; integrated production acceptance may not assume E-02–E-17 DONE.

### 4.3 Implementation entry versus integrated acceptance

The P table lists implementation entry dependencies at a coarse level. Some packages must be split into a contract/fixture slice and an integrated acceptance slice to avoid a false circular schedule. P26 supplies the early E-task contract and state-machine prerequisites before P10's bounded reference gateway. P10 reference software then allows P11/P13/P14 to produce actual simulator and recovery evidence; full P10 control capability acceptance closes only after the complete external E requirements do. Early P27 breaks the WEB/TEL dependency cycle; early P28 supplies AG-01 before fleet work.

This is a **proposed decomposition requiring a future explicit bounded implementation assignment**, not a claim that the original NP-CTRL task dependencies are DONE. R2 cannot mark those NP tasks complete while E-09/E-11/E-12/E-14/E-17 remain partial. If the maintainer chooses strict whole-task execution instead of this decomposition, move R2's integrated effect milestone after that E acceptance and reforecast; do not retain the early date by waiving dependencies.

| Integration | Additional mandatory acceptance edges | Treatment in release sequence |
|---|---|---|
| Native control NP-CTRL-01/04/05/09, and dependent control paths | E-09/E-11/E-12/E-14/E-17 | Pull minimum reservation, procedure applicability, recovery/cancel, effect and revocation behavior into R2's reviewed bounded slice. Full capability acceptance waits for the complete inherited criteria through R3 or later |
| Native procedure memory NP-MEM-07 | Relevant E-09/E-10/E-11/E-12 in addition to the bundle's broad E-02–E-08 list | Add missing procedure/episode/applicability edges at R0; world-memory completion is insufficient |
| Agent skills/MCP | E-10/E-11/E-14/E-15 plus current control/profile qualification | Discovery/read-only can land early; effects cannot bypass missing dependencies |
| Fleet commitments/handoff | E-09/E-10/E-11/E-14/E-17 | Read-only/broadcast fixtures first; accepted task transfer after one-owner/unknown-effect/revocation tests |
| Native final VAL-06 and VAL-08 | All required domain integration gates including HW-90 and actual claimed profiles | Missing hardware remains open; R5-S never substitutes for R5 |

The source graph's coarse hardware/UI task edges also need actual command-guard and memory-scope dependencies before integrated acceptance. R0 produces those additive edges explicitly instead of treating earliest-wave membership as authorization.

### 4.4 R2's exact reference acceptance boundary

R0 selects one named application/robot/scene/profile and freezes its artifact list, allowed effect families and source/model modes. R2 requires actual mixed Python/native execution and actual simulator physics for that reference, with the full chain from source through authorized reserved action to admitted observation and Outcome. Its P26 receipt names precisely which E-09/E-10/E-11/E-12/E-14/E-17 clauses are exercised and which broader campaign clauses remain open. There is no blanket E-task completion from that receipt.

The initial R2 matrix must include applicable graph/IO/TF/recording cases AC-NATIVE-001–016; model/source/geometry cases from 017–026 selected by the actual reference and explicitly mark the others pending; control ownership/delayed-command/ambiguous-dispatch cases 027–029; selected real navigation/manipulation physics cases from 031–037; simulator oracle/cache cases 045–046; and late-correction/revoked-context cases 049–050. Partial-effect cancellation needs a real physics case for the selected reference. AC-NATIVE-030 specifically requires grasp before cancellation: run it in R2 if manipulation is selected; otherwise add a navigation-specific partial-effect cancellation case and retain the original grasp case for R3/R5. Add missing positive authorization, evidence qualification, actual-observation effect verification and independent memory-only install regressions. If browser/teleop is included, 039–044 and its real end-to-end control path also apply.

Selection is tied to declared R2 scope, not removal of any case from R5. Contract/mock results retain their class; successful mock stale-command checks do not qualify physical stop. The R2 estimate includes early P26/P27/P28 work where selected, but remains subject to re-estimation after those clauses and fixtures are frozen. A reference that needs full manipulation, multiple engines or unavailable measured input should be reforecast rather than silently downgraded.

### 4.5 Map the supplied native graph to product gates

| Original dependency waves (zero-based) | Main content | Product gate relationship |
|---|---|---|
| 0–1 | NP-GOV-01 then governance/reconciliation/artifact/contracts | R0 / G0; artifact and profile review also continues later |
| 2–4 | RT foundation, broader runtime, IO foundation/SDK and early model/recording | R2 foundations / G1 |
| 5–6 | IO/recording/model/map/perception plus control, sensors/sim/teleop bases | R1/R2 and bounded G2/G3 |
| 7 | Broad sensor/robot/control/navigation/manipulation/memory/sim/teleop and web foundation | R2–R5; wide parallel opportunity after shared contracts |
| 8–9 | Agents, fleet/data, remaining control, developer tools and domain integration | R3–R5 / G3–G5 |
| 10–11 | Further domain integration, validation and web closure | R4/R5, with required external profiles still explicit |
| 12–13 | Final validation then NP-VAL-08 | R5 / G6; cannot pass with unavailable required evidence |

Every original dependency remains binding. Release rows are not permission to take a later wave early. The all-task native table in [native requirements analysis](native-requirements-analysis.md) is the exact membership reference.

## 5. Four-agent execution design

### 5.1 One coordinator, three changing work lanes

| Stage | Coordinator | Lane A | Lane B | Lane C |
|---|---|---|---|---|
| R0 | Canonical decisions, branch reconciliation, evidence and gates | Pending integration | Frozen source/ABI census | Homewalk/profile/acceptance analysis |
| R1/R2 | Shared contracts, migrations, source registry and consumer tuple | Qualified memory/read/compiler | Runtime/IO/recording | Homewalk integration or physics/control after readiness |
| R2/R3 | Integration, artifact pins and fixed-gate review | Control/navigation/manipulation | Episodes/agents/recovery | Operator/scene/consumer integration |
| R4/R5 | Releases, cross-profile evidence and source coverage | Device family/physics qualification | Web/teleop/fleet/data breadth | Remaining algorithms, developer profiles and operations |
| Gate closure | Freeze exact combined source and retain outputs | Independent Standards review | Independent Spec/acceptance review | Isolated verification/evidence validation |

These are roles within a maximum of four active agents, not eighteen concurrent workers. Human robotics expertise, operator oversight and hardware/GPU/site access are resources outside the agent count and are not assumed to appear automatically.

### 5.2 Integration rules

1. Coordinator owns shared proto/API schemas, database migration allocation, registry/manifest generation and consumer handoff. Lanes propose changes at those seams; they do not invent competing versions.
2. Use one exact branch objective with accepted dependencies, explicit exclusions, source anchors and required negative/compatibility evidence. Worktrees isolate writes; agents must not edit one another's files implicitly.
3. Merge only ready vertical slices into the designated integration tree through the normal authorized workflow. Regenerate combined outputs from canonical sources.
4. Freeze source for gates. Preserve failed/interrupted runs and test registration. Any subsequent implementation change needs the affected checks and a truthful new certificate.
5. Independent reviewers do not certify their own implementation. Time for review and fixing findings belongs in the forecast.
6. Hardware or external-input blockers stay open. Reassign spare agent capacity to ready software work without declaring the blocked capability complete.
7. Maintain memory-only compatibility continuously. Native package installation, runtime shutdown or optional fleet-service absence must not break the existing product.

### 5.3 What parallel agents can and cannot accelerate

Good parallel candidates are isolated readers/codecs, fixture families, model-provider adapters, independent driver profiles after base contracts, UI views against stable APIs, negative test matrices and documentation/provenance. Poor candidates are simultaneous command/schema design, migration numbering, shared manifest edits, model qualification without data, multiple owners for one task/resource, or full-gate testing while another agent changes the tested tree.

Do not assume every lane is continuously busy. It is better to finish one coherent reference application than accumulate many incompatible partial branches. Conversely, a real hardware blocker need not idle agents that can close unrelated approved capability work.

## 6. Qualification and external-owner plan

| External input | Needed by | Lead-time action at T0 | Completion evidence |
|---|---|---|---|
| Current Homewalk repository/consumer and owner | P05/P11/P14/P22 | Reaudit its actual head and map all H/X tasks; earlier baseline is historical | Exact producer/consumer revisions and passing joint contract/capture runs |
| Phone, participant consent and real source packages | R1 | Agree device/OS/source profile and capture session | Actual source/export/clock/consent/restart receipts |
| Model artifacts and compute | P03/P09/P14/P22 | Pin weights/code/processor or provider identity; provision compatible execution | Actual model run and held-out qualification, explicit live/recorded mode |
| Qualified home geometry/scene | R3 | Reserve control-point measurement and reconstruction work | Measured metric/collision/nav acceptance, engine-specific assets and source hashes |
| Linux software/CI reference | R2 onward | Provision pinned host/toolchain/test environment | Clean install/full gates and workload receipts on exact profile |
| Initial mobile/manipulation hardware + operator | R4 | Choose exact first tuples, SDK access, calibration and stop/hold procedure | Actual preflight/command/fault/stop/reconcile results under required approval |
| Remaining 21 family inventory and tuple variants | R5 | Per-family availability, firmware/SDK/transport matrix and ownership | Independent profile results, no inherited family-wide PASS |
| Remote network/browser/teleop devices | P16 | Define TLS/origin/cert/session/browser and input-device profiles | Dropout/reconnect/lease/media/stop results, not localhost-only extrapolation |
| Partners and consented learning data | P23/P24 | Identify site owners, conditions, allowed collection and evaluation cohorts | Canonical partner/benchmark/data requirements and real outcomes |

No procurement cost is estimated here because no exact device/host/artifact bill of materials has been selected. No purchase is authorized. A hardware schedule must explicitly include acquisition/access and calibration time before promising dates.

## 7. Scope and progress accounting

Report five dimensions separately each week:

- **Delivered software:** accepted integrated behavior on a named revision.
- **Candidate software:** implemented/reviewed work with remaining gate or integration obligations.
- **Capability coverage:** each CAP/NP/UP surface mapped to actual implementation, tests and evidence class; source discovery denominator versioned.
- **Product scenarios:** R1–R4 and A01–A20 behavior demonstrated at the required input/model/physics level.
- **Qualification/release:** exact device/profile/site/benchmark/packaging gates passed, failed, blocked or unrun.

Once P01/P02 produce sized remaining work, a software progress estimate may use `accepted effort / (accepted effort + estimated remaining effort)` for a frozen scope and evidence level. Keep uncertainty bands, candidate credit and external qualification separate. Do not convert 11/172, 206 capabilities, 225 tasks or test counts into one product percentage. Discovery growth changes the denominator and must be shown rather than hidden.

### 7.1 Weekly report format

Each report should name the exact main/integration SHAs; accepted user-visible behavior; new/closed source and acceptance rows; remaining critical-path dependency; failures/skips and external owner; next ready slices; and revised optimistic/working/downside milestone forecasts with the reason for any change. Review date and actual test date remain distinct.

### 7.2 Release readiness checks

R1–R4 cannot pass with only negative refusal evidence where a positive qualified scenario is required. R5 cannot pass merely because all 57 seed scenarios pass: missing capability-specific, hardware and deployment scenarios must be added and exercised. R6 cannot pass on native parity, datasets or a successful video; it needs the retained original research/flagship/partner evidence.

## 8. Replanning triggers

Rebaseline immediately if the source census adds material APIs/models/recipes, candidate review exposes a canonical invariant conflict, Homewalk ownership/reference decisions change, a required artifact cannot be distributed, a hardware/OS tuple is unavailable, or empirical qualification fails. Preserve the old plan and publish an additive revision; do not rewrite its past estimates as if they were known then.

After two integration cycles, compare actual cycle time and gate-failure burden with assumptions. If integration becomes the bottleneck, reduce concurrent work in shared subsystems and dedicate a slot to verification. If ready independent work exceeds capacity and human review can support it, add qualified human capacity; extra agents alone do not resolve operator, design or acceptance constraints.

The first decision is approval of the product/ownership/contract direction and actual capacity—not a commitment to the broadest calendar range. The first concrete delivery is R0 followed by R1, preserving the native platform path without postponing useful memory indefinitely.
