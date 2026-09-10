# Engram current-state audit for the integrated product plan

Date: 2026-09-10. Status: planning evidence, not implementation acceptance.

This document records a read-only audit of the local Git checkout and retained source reports. No implementation, test execution, live service check, remote fetch, device test, commit, or promotion was performed for this audit. Statements that checks passed describe the linked historical receipts at their specified revisions. The worktree was clean on `main` before the planning documents were created.

## 1. Exact starting point

| Item | Verified local identity | Planning meaning |
|---|---|---|
| Checked-out `main` and locally cached `origin/main` | `8488338cd957e4026722558edaf4d3eb5f3de21a` | Delivered repository baseline. Cached remote equality is not a fresh GitHub verification. |
| Last delivered combined implementation gate | `3efe9691bd0848f99db1f8853d0d029eab524277` | Source-fixed formatting, lint, full-test and explicit persistence PASS recorded. Later main changes are publication/handoff documentation. |
| Latest local integration candidate | `a7d5353` on `task/E-05-memory-delivery`, `task/E-05-memory-integration`, and `task/C-02-human-source-python` | One shared candidate, not three independent implementations. Not merged into main; no successful combined full gate established by its retained reports. |
| Native/DimOS bundle's historical Engram reference | `6bffec78cd6a8323bb2131a4e43cf61929e9b77a` | Main is 64 commits beyond it. Reconcile against actual current main and candidate before choosing reuse work. |
| Frozen public DimOS comparison | `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6` | Supplied bundle's comparison source. No fresh full upstream checkout audit performed here. |

The candidate has 47 commits not on main. Its diff against main comprises 178 files, 21,827 insertions and 94 deletions, including tests, generated snapshots, source and retained evidence. These counts describe integration size; they are not completion, value or effort measures.

Source: local `git status`, `git rev-parse`, `git for-each-ref`, `git log`, `git rev-list`, `git diff`; [delivered gate report](../../task-reports/E-03-native-gate-3efe969.md); native bundle `baseline.json`.

## 2. What exists and what it earns

A capability can have useful implementation without task acceptance. Conversely, a green contract or fixture does not establish model, physics or hardware quality. The integrated plan must retain both facts.

| Product subsystem | Delivered main evidence and useful implementation | Candidate credit beyond main | Remaining product obligation and native relationship |
|---|---|---|---|
| Build and repository foundation | Eleven of twelve M0 tasks DONE; locked toolchains, cross-language generated bindings, local infrastructure, database migration framework, observability, documentation and version metadata. | New migration/snapshot and test registration work accompanies memory integration. | M0-011 supply-chain acceptance remains TODO. Final provenance/license/aggregate-image and hosted exact-source evidence must be rechecked, not assumed from historical reports. Native packaging, native dependency provenance and new host profiles add scope. |
| Event and Evidence backbone | Signed Events, exact-wire handling, immutable ledger, SQLite/PostgreSQL paths, MCAP evidence, deterministic replay, local CLI/API/timeline and exact retries. | Source reopening and full transaction/retry assertions strengthen native Claim composition. | Production source-policy activation, complete required failure/chaos acceptance and native multistream recording/query/backfill remain. Reuse this backbone for selected evidence; do not write every sensor frame as a canonical transaction. |
| Entity, Claim and Belief core | Canonical identity/hypothesis, immutable Claims/Edges, temporal projection, ownership/correction history and bounded world profiles. Local software MVP demonstrates a complete synthetic trust chain. | Real native Entity and signed mapping effects, MODEL/HUMAN proposed Claims, source downgrade refusal and additional database latches. | Positive source-qualified native validation/projection, native correction/reversal and full identity continuity remain. A stored PROPOSED Claim is not validated memory. Native trackers must submit hypotheses to these owners. |
| Homewalk receiving | Verified retained native DOCUMENT/MCAP import, source/material/selector binding, current controller/consent checks, optional HTTP owner and resumable evidence-pending imports. Main ends at REVIEW_PENDING. | Explicit local receiving startup, separate HUMAN assertion route, actual SUBJECT/OBJECT mapping, genuine unqualified Claim effects, exact selector budgets and cold owner reconstruction tests. | Full staged import through COMPLETE across actual process restart, current-source qualification, real producer/Swift compatibility, PLACE/value mapping coverage and complete correction remain. |
| World memory and retrieval | E-06 structural projection/persistence for closed profiles; E-07 exact scoped world and historical read seam; generic query/compiler and Inspector prototypes. | Generic and legacy SQL source-refusal guards, rebuild/history compatibility and race exclusion. | Connect qualified native effects to public world/history/explanation reads and E-08 freshness-aware compilation. Correct source ages, unknown/stale results, task/context versions, actual token/item budgets and USE/INSPECT/ASK/ABSTAIN remain essential. |
| Models and perception | Pinned local OpenAI-compatible VLM proposer, recorded-response reproducibility, traceable proposed Claim ingestion, model/source Inspector; original response cannot directly make a Belief. | Actual MODEL source-bound proposed Claim composition for native imports. | Full source-qualified sensing/perception, provider breadth, resource scheduling, calibrated 3D lifting, object tracking/gallery, absence reasoning and held-out quality evidence are predominantly additional work. |
| Edge and synchronization | Draft sync and Edge persistence, scoped cursor application, bounded Event/Evidence transfer, workload-identity adapter, degraded modes and read-only sync Inspector. | Controller currentness and direct revocation exclusion strengthened within native receiving. | Production identity integration, all subsystem health producers, complete offline/chaos/72-hour acceptance, public profile activation and runtime rollout remain. Historical local identity fixtures are not a deployed identity service. |
| Robot interfaces | Bounded ROS2 intake/exact-wire relay, generic gRPC/LeRobot intake and manifest-registry candidates. | No general native hardware activation added. | ROS intake is not full conventional ROS message translation, qualified TF/clock ownership or service/action invocation. Native driver families, typed live streams, transforms, clocks and profile evidence remain. |
| Decision, execution and Skill IR | Prototype decision precedence and commit rechecks, cross-robot semantic binding, durable reservations and Outcomes, private software fixture lifecycle/cancellation/reconnect. | Deterministic test/fixture correction for lifecycle observation timing included. | Accepted general runtime/effect contracts, local resource arbiter, leases, actuator deadline/generation guards, measured-state checks and observed physical effects. Keep the current sibling-fixture allowlist; its removal is not a native runtime implementation. |
| Native application runtime and transport | No `crates/engram-runtime`, `crates/engram-streams`, or `crates/engram-control` target directory on main. Existing runtime-related primitives are in the Edge/execution/core services. | Candidate is memory integration, not the proposed native supervisor. | Application manifests/compiler, registry/plugins, Rust supervisor, Python/native SDKs, Zenoh/shared-memory default paths, opt-in compatibility transports, lifecycle, resource isolation and typed diagnostics are substantially new. Target paths remain proposals subject to reuse review. |
| Navigation, manipulation and simulation | Semantic procedure/binding and deterministic process fixture, with partial campaign contracts. | No qualified native physics or hardware system added. | Actual physics, scene cooking, map/localization families, navigation/controller families, independent collision/planning/IK backends and observed-effect verifiers remain. A software fixture cannot close MuJoCo or physical-device evidence. |
| Operator experience | Local Inspector for Events/evidence, identity/ownership, model proposals, compiled memory, decisions, procedures/manifests and sync. | New receiving operations are not a complete operator experience. | Finish campaign E-16; compose live graph/media/map/agent/control/incident/correction surfaces with existing Inspector. Native browser SDK, local WebTransport relay and hosted-equivalent WebRTC sessions add major work. |
| Episodes, procedures, recovery and data | Existing task/procedure/outcome primitives and limited demo flows. | Source/revocation safeguards reduce integration risk, but do not complete these workflows. | E-09 through E-14 and E-17, dataset episode lifecycle, time alignment, LeRobot v3/HDF5 exports and provenance/readback remain. Training handoff is separate from training/promotion qualification. |
| Fleet, cloud equivalent and operations | Early scoped robot/sync views and cross-robot fixture binding. | No measured fleet throughput or production cloud service added. | One authoritative task commitment owner, handoffs, coordinate/source-qualified shared observations, per-robot broadcast results, device login/data service equivalence, install/recovery and supported-profile qualification. |

Primary delivered sources: [README](https://github.com/rohanparmar/engram/blob/9e93795/README.md), [campaign README](../../campaigns/persistent-memory/README.md), [3efe969 requirement delta](../../campaigns/persistent-memory/REQUIREMENT_DELTA_3efe969.md), task reports [M0-011](../../task-reports/M0-011.md), [M3-005](../../task-reports/M3-005.md), [M3-006](../../task-reports/M3-006.md), [M3-008](../../task-reports/M3-008.md), [M3-010](../../task-reports/M3-010.md), [M3-011](../../task-reports/M3-011.md), [M4-006](../../task-reports/M4-006.md), [M4-007](../../task-reports/M4-007.md), [M6-007](../../task-reports/M6-007.md), [M10-003](../../task-reports/M10-003.md), [E-06](../../task-reports/E-06.md), [E-07](../../task-reports/E-07.md). Native scope: supplied `MASTER_SPEC.md` chapters 2–12 and `CAPABILITY_CATALOG.md`.

## 3. Pending branch inventory

This inventory distinguishes feature content from branch count. Several source branches were cherry-picked or reconciled into another history; “not a Git ancestor” is not proof their feature is missing. Merge logs, task reports and source diffs must be read together. Do not automatically merge all remaining branch names.

| Branch / fixed revision | Material content | Relationship to current integration |
|---|---|---|
| `task/E-03-reviewed-runtime` / `2fe7840` | Local startup, separate HUMAN admission, reviewed native mappings, projection-source guard, regenerated 0037 snapshot and scoped legacy security fixtures. | Ancestor of candidate. Last clean full attempt at this revision failed. |
| `task/E-03-runtime-delivery` / `2cf5235` | Retains corrected runtime gate failure and narrow diagnostics. | Ancestor of candidate; evidence, not a new passing gate. |
| `task/E-03-native-startup` / `4dd166b` | Explicit local-only receiving owner from pinned bounded configuration. | Reconciled by candidate commit `78780f8` and runtime integration; not extra independent feature credit. |
| `task/E-02-human-assertion-admission` / `9070f57`; `task/E-02-human-joined` / `1d5287e` | Separately signed HUMAN teaching admission and its database matrix. | Reconciled by `9dd564c` / `a0c6c83` and later candidate work. |
| `task/E-04-native-reviewed-mapping` / `9dca23b` | Canonical native mapping and lookalike identities. | Reconciled in `393834a` / `4815716` plus subsequent genuine Claim work. |
| `task/E-05-homewalk-projection-guard` / `4f7b8a4` | Refusal of unqualified Homewalk-origin projection; historical/current independence. | Equivalent patches present in candidate. Refusal is not a positive qualified projector. |
| `task/E-03-native-proposed-claims` / `faf0cc9`; `task/E-03-claim-integration` / `33c883f` | Genuine canonical MODEL normal_location PROPOSED Claims, real affected-Claim SAME, disjoint selectors and source/budget/rollback proof. | Ancestors of candidate. Still no positive qualification, native reversal or COMPLETE. |
| `task/E-05-rc-edge-exclusion` / `7ffcf76`; `task/E-05-source-claim-integration` / `8ae759d` | All-Edge insertion scope latch, correction NOWAIT/restart tests and guard matrix. | Ancestors of candidate. Does not supply a reusable current-use qualification permit. |
| `task/E-03-multiselector-integration` / `616e4fb` | Reviewed selector evidence; 215 shared PG cases registered at that checkpoint. | Ancestor of candidate. Registration is not execution of the later combined head. |
| `task/E-03-native-cold-owner` / `025e15e` | Reconstructs fresh receiving/catalog/consent/mapping owners over persisted state; exact retry/denial tests. | Ancestor of candidate. Explicitly not OS-process restart evidence. |
| `task/E-05-controller-revocation-proof` / `16a26fc`; `task/E-05-controller-revocation-latch` / `3167eb4` | Reproduced direct-writer exclusion gap and additive 0039 latch; fixed implementation `403be64`. | Ancestors of candidate; local receiving revocation enforcement, not full E-17 propagation. |
| `task/E-05-human-source-claims` / `046cb3d` | Exact separately signed HUMAN provenance to PROPOSED Claim, currentness/retry/selector assertions, signed-zero preservation. | Ancestor of candidate. Clean focused author matrix at `6f80144`, not a combined delivery gate. |
| `task/E-06-process-cancellation-wait` / `8c68895` | Test polling budget aligned with existing adapter deadline, deterministic delayed-Start regression. | Ancestor of candidate; no general runtime protocol/policy change. |
| `task/E-05-memory-delivery` / `a7d5353` | Union of these memory and gate prerequisites. | Integration starting point to assess, not approved merge instruction. |

Older unmerged E/C source branches and dependency-update branches also exist. This audit did not classify them as net-new native-platform implementations. The bounded source integrations above account for the material recent runtime/memory work; a future integration owner must reconcile remaining patch differences and shared-file registrations against the chosen fixed head.

Candidate evidence is inspected through local Git objects, e.g. `git show a7d5353:docs/task-reports/E-03-runtime-gate-2fe7840.md`. Relevant reports within that tree are `E-03-reviewed-runtime.md`, `E-03-native-claim-integration.md`, `E-03-multiselector-integration.md`, `E-03-native-cold-owner.md`, `E-05-controller-revocation-latch.md`, `E-05-human-source-claims.md`, and `E-06-process-cancellation-wait.md`. These paths are not falsely linked to main files that do not yet exist there.

## 4. Exact verification ledger and gate closure

| Revision | Observed recorded result | Limit |
|---|---|---|
| Delivered `3efe969` | `just fmt`, `just lint`, `just test`, and explicit persistence PASS; 162 distinct actual PG cases, 90 Homewalk Python tests, 155 Inspector JS tests, Python/Rust/TypeScript/C++ Event conformance, 256 property histories, 1,024 arrival replays and three regressions; seven explicit persistence cases. | External pinned original native example and configured official Rerun CLI case NOT_RUN. Homewalk/Swift/device/model/scene/geometry/physics/hardware/cross-repo qualification NOT_RUN. No rerun in this audit. |
| Candidate precursor `8fa633a` | Formatting/lint/seven persistence PASS; full gate FAILED on missing generated 0037 reference snapshot. | Original failure preserved. Subsequent correction is separate evidence. |
| Corrected precursor `2fe7840` | Formatting/lint/seven persistence PASS; full gate FAILED in two process-runtime cancellation tests, each reporting `journal did not reach lifecycle cursor 1`. Prior stages passed 192 individually named PG cases, 21 projection-guard scenarios (23 Rust executions), 100 Homewalk Python and 155 JS tests. | Remaining ordinary targets and completion of conformance/property stages not reached. Full elapsed time included an unexplained UTC clock gap and is not a continuous benchmark. |
| `2fe7840` diagnostics | Two named reruns, original test binary rerun and 25 warm sequential/concurrent binary runs passed; 700 tests in the latter. | Rebuilt source-matched fixture used in diagnostics. No cold-launch cause established; warm passes do not replace failed full gate. |
| HUMAN source `6f80144` | All 45 actual HUMAN PG cases passed, one test and zero ignored per invocation; three legacy public-owner regressions, signed-zero vectors, strict Hub Clippy and documentation passed. | Focused author evidence; complete candidate root matrix/review not established. |
| Revocation implementation `403be64` | Archive retains 12 distinct actual PG passes, migration/snapshot/privilege tests and fixed narrow reruns. | Root combined gates/manifest registration remain separate. |
| Cancellation correction `8c68895` | Deterministic delayed-Start RED/GREEN; all 29 process-runtime tests, all 42 execution-crate tests, formatting and full lint pass in development. | Corrects test synchronization; does not establish historical cold-delay cause or validate latest combined source. |
| Final union `a7d5353` | Integration commits exist and retain above evidence. | No successful clean combined full-test/persistence certificate established. Main and Homewalk consumer handoff remain at delivered baseline. |

The two failed full-gate tests at `2fe7840` are `cancellation_wins_a_delayed_completion_without_a_second_terminal_path` and `cancellation_winning_a_nonempty_report_preserves_partial_evidence_across_restart`.

The integration gate closure is a concrete work package:

1. Freeze the chosen candidate and verify all intended source branch content, current generated identities, migration snapshots and preserved original files.
2. Reconcile all late HUMAN, cold-owner, controller-latch and execution cases with actual shared-gate registration. A discovered but unregistered test does not count as a full-suite guarantee.
3. Complete independent Standards and Spec review against one fixed baseline/range; distinguish lane review from the final union review. Retain every failure and review correction.
4. Run narrow changed-surface checks, then `just fmt`, `just lint`, `just test` and `just memory-demo-persistence-test` on one unchanged clean implementation revision. Record every actual/ignored/unavailable test and complete the stages not reached by the earlier failure.
5. If implementation changes, freeze a new head and repeat required gates for that head. Do not sum successful runs from different revisions into one certificate.
6. Publish a bounded task report and requirement delta, update exact Homewalk consumer pins only after verified delivery, and preserve old receipts and canonical task statuses until their actual acceptance is satisfied.

This package may expose additional integration failures. Its schedule is not bounded by the six-second formatting run or the narrow cancellation test; main promotion also requires the repository's review and delivery workflow. No merge, test run or implementation is authorized by this planning document alone.

## 5. Accounting and meaningful progress

The canonical graph contains 172 tasks: 11 DONE and 161 TODO. Milestone task counts are M0=12, M1=11, M2=12, M3=12, M4=10, M5=13, M6=12, M7=10, M8=15, M9=11, M10=10, M11=10, M12=12, M13=10, M14=12. All DONE tasks are in M0. Those statuses measure formal acceptance and cannot be used as an implementation percentage.

The native bundle contains 206 capability rows and 225 work packages, all PROPOSED; 312 registry parity rows; and 57 proposed system scenarios, all NOT_RUN. These sets overlap the old task graph and campaign. Do not add their totals or count them as equal units of effort.

The earlier conversational “about 40%” estimate concerned a narrower practical memory product and was not a measured statistic. It must not be carried into the broader native robotics scope. Current evidence supports “substantial implemented memory/software foundations; incomplete real captured-memory integration; native platform expansion largely ahead.” It does not support a defensible single new percentage.

Use an acceptance dashboard with separate implementation, integrated runtime, source/model qualification, physics, hardware-profile and deployment evidence. Report achieved end-to-end gates and remaining blockers. A weighted estimate can be recalculated only after task reconciliation, scope-specific effort estimation and explicit treatment of reused code.

## 6. Critical path and parallel work from this baseline

The first product gate is a continuous trace: retained actual capture or non-actuating source → exact typed observation → source-qualified proposal → reviewed identity → validated canonical memory → bounded fresh context → reserved simulated execution → independently observed effect → explanation and correction across restart. The trace must identify its evidence class at each seam. A fixture trace is an integration milestone, not final captured/model/physics acceptance.

Two prerequisite tracks can proceed independently after an implementation assignment:

- **Memory baseline track:** close `a7d5353` integration; complete current-use qualification, native mappings/correction and positive E-05/E-06; finish E-07 public reads and E-08 freshness; carry actual Homewalk producer/Swift pins and captured-input qualification alongside them.
- **Native foundation track:** exact upstream census and file-level dispositions; source/license inventory; reconcile new contracts with current canonical owners; implement typed runtime/IO/clock/TF/recording contracts and a non-actuating application. Independent fixtures may proceed under a bounded assignment without treating E-tasks as DONE.

The tracks join at source admission, qualified task context, capability binding and outcome lineage. Control/leases/driver stale-command guards then gate any autonomous, teleop, shell, RPC or MCP physical path. Actual physics/scene qualification can overlap upper operator/agent/data work once contracts are stable. Broad hardware profiles, remote network/browser behavior, install/recovery, dataset readback and fleet comparisons each need their own environment and evidence.

With four concurrent agent slots, reserve one coordinator/integration owner and at most three implementation lanes. Useful early lanes are (1) memory/qualification, (2) native runtime/IO/recording, and (3) control/simulation contracts and harnesses; rotate review capacity before merges. Perception providers, hardware and operator work can expand once shared schemas stabilize. Running all 225 packages simultaneously is neither dependency-feasible nor reviewable.

The likely serial constraints are shared machine contracts/migrations, exact source qualification, coordinated root gates, current-authority/dispatch integration and access to actual devices. Calendar estimates must name staffing, hardware/OS access, upstream census outcomes and review assumptions. Neither coding concurrency nor passing fixtures eliminates those constraints.

## 7. External and unresolved inputs

- Actual Homewalk consuming revision, Swift/native command output and byte-compatible producer/consumer acceptance.
- Approved, measured scene/body/frame/clock/model/runtime qualification inputs. Prior bounded campaign approval exists; absent empirical evidence is a different blocker from missing permission.
- Actual sensor/robot models, firmware, SDK artifacts, OS/architecture, calibration, local stop policies, device access and operator scheduling.
- Upstream full pinned checkout census. The supplied bundle expressly records whole-checkout audit NOT_RUN; targeted source research is not full discovery closure.
- New schema/RFC acceptance where locked contracts would change; existing protocol, physical dispatch, policy/retention/consent, model promotion and deployment approval boundaries persist.
- Current release security/licensing status and actual hosted evidence. Historical “Actions unavailable through 2026-08-31” statements must not be presented as verified current availability on 2026-09-10.

No external acceptance is silently dropped because the local macOS development machine cannot exercise it. Preserve memory-only operation and optional native packages so existing users do not inherit mandatory robot, CUDA, VR, browser-build or simulator dependencies.
