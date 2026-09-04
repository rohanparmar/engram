# C-01 requirement-by-requirement reconciliation

Status: prepared for maintainer mapping/sequence review, not campaign acceptance.
Reconciled implementation checkpoint: `5a6ad1c13aa30cc39367006c5d66719e2ffc5211`.
The follow-on C-01 changes preserve that runtime; gate results for the clean
fixed continuation revision are recorded separately in `docs/task-reports/C-01.md`.

## Sources and state vocabulary

The immutable source is [DEMO_TASKS.jsonl](sources/DEMO_TASKS.jsonl), with original
Engram baseline `86278a18dcb6c4f1537eed77cb47c3c91670dc28` and Homewalk baseline
`fceb11b0879f276d4a7094dfaada74a9c7df1810`. `I1` etc. identify each original
`implementation_changes` item; `A1` etc. identify each original `acceptance` item.
Requirement text is reproduced exactly; row coverage is mechanically checked.

Implementation and evidence are separate axes: IMPLEMENTED means that bounded
row exists, PARTIALLY_IMPLEMENTED names the remaining delta, NOT_IMPLEMENTED
means the campaign extension is absent (not all reusable code), BLOCKED denotes
a specific dependency/approval, and DEFERRED denotes other-machine scope.
TESTED explicitly names its limited fixture/inventory surface. NOT_RUN is never
PASS. Source present, exercised and formally accepted are different states.
No new campaign task has formal acceptance here. No device/model/simulator run
was performed by reconciliation. Historic slice tests are checkpoint reports,
not freshly rerun full campaign acceptance. The new fixed-point gates do not
change these product boundaries.

## Full campaign mapping

Existing Engram graph statuses were read: M0-008 is DONE; every other listed
Engram milestone task is TODO. Their larger dependency/acceptance obligations
remain. C-01's preservation/CI adjunct reuses DONE M0-003/M0-006 and their DONE
foundation dependencies. Original Homewalk canonical references below come
from the recovered pinned planning audit, not a live checkout verification.
All H/X scope is deferred here; joint C-task acceptance is also incomplete.

| Task | Canonical scope / owner | Campaign dependencies | Mapping disposition |
|---|---|---|---|
| C-01 | Both AGENTS.md files; Homewalk HWD-001 through HWD-014 | None | PARTIAL: preserve candidate scope; acceptance pending |
| C-02 | Homewalk HW14-001; Engram services/hub/src/append.rs | C-01 | PARTIAL: preserve candidate scope; acceptance pending |
| E-01 | M0-008, M1-011 | C-01 | PARTIAL: preserve candidate scope; acceptance pending |
| H-01 | HW04-001 through HW04-012; HW05-009, HW05-010 | C-01 | DEFERRED: Homewalk unavailable |
| C-03 | Homewalk HW13-007, HW14-010, HW15-005 | C-02 | PARTIAL: preserve candidate scope; acceptance pending |
| E-02 | M1-002, M1-006, M3-009 | C-02 | PARTIAL: preserve candidate scope; acceptance pending |
| E-09 | M8-010, M8-012, M9-008, M9-009, M10-006 | E-01, C-02 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| E-03 | M1-004, M1-006, M2-002, M2-003, M4-007 | E-01, E-02 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| E-10 | M10-001, M10-002 | E-09, C-03 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| E-13 | M10-004, M10-005, M10-006 | E-02, C-02 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-02 | HW05-003, HW05-004 | H-01, C-03 | DEFERRED: Homewalk unavailable |
| E-04 | M2-001, M2-010, M5-004 | E-03 | PARTIAL: preserve candidate scope; acceptance pending |
| E-14 | M8-010, M8-012, M10-005, M10-006 | E-13, E-09 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-03 | HW05-005, HW05-006 | H-02, C-03 | DEFERRED: Homewalk unavailable |
| E-05 | M2-002, M2-003, M2-005, M5-003, M5-005, M5-006, M5-008 | E-04, C-03 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-04 | HW05-011, HW05-012 | H-03 | DEFERRED: Homewalk unavailable |
| E-06 | M2-006, M2-007, M5-005, M5-006, M5-007, M5-010 | E-05, C-03 | PARTIAL: preserve candidate scope; acceptance pending |
| H-05 | HW06-001 through HW06-004; HW06-006, HW06-007 | H-04, C-02 | DEFERRED: Homewalk unavailable |
| E-07 | M2-004, M6-001, M6-002, M6-003 | E-06 | PARTIAL: preserve candidate scope; acceptance pending |
| H-06 | HW06-005; HW12-003 | H-05 | DEFERRED: Homewalk unavailable |
| H-09 | HW07-008 through HW07-012; HW08-001 through HW08-012 | H-05 | DEFERRED: Homewalk unavailable |
| E-08 | M6-005 through M6-010 | E-07 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| E-16 | M1-009, M2-009, M6-011, M10-008 | E-07, E-09, E-10, E-14 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| E-17 | M6-001, M6-006, M7-005, M7-006, M7-010, M13-002, M13-003 | E-03, E-05, E-07, E-09 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-07 | HW12-001, HW12-003 through HW12-012 | H-06, C-03 | DEFERRED: Homewalk unavailable |
| H-10 | HW09-001 through HW09-012 | H-09 | DEFERRED: Homewalk unavailable |
| E-11 | M10-003, M10-004, M6-006, M7-006 | E-08, E-10 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-08 | HW13-001 through HW13-009; HW13-012 | H-07, H-03 | DEFERRED: Homewalk unavailable |
| H-11 | HW10-001 through HW10-012; HW11-001 through HW11-012 | H-10, C-03 | DEFERRED: Homewalk unavailable |
| E-12 | M10-006, M10-007, M9-008, M9-009 | E-10, E-11 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-14 | HW15-001 through HW15-004 | H-11 | DEFERRED: Homewalk unavailable |
| E-15 | M1-006, M1-007, M6-011, M12-002 | E-08, E-09, E-12, E-14 | PARTIAL mapping: reuse foundations; campaign extension deferred until dependencies |
| H-15 | HW15-005 through HW15-007 | H-14, C-03 | DEFERRED: Homewalk unavailable |
| H-16 | HW15-008, HW15-009 | H-14 | DEFERRED: Homewalk unavailable |
| H-12 | HW14-001 through HW14-009; HW14-012 | H-08, E-05, E-15 | DEFERRED: Homewalk unavailable |
| H-17 | HW15-010 through HW15-012; HW16-007 through HW16-010 | H-15, H-16, E-13 | DEFERRED: Homewalk unavailable |
| H-13 | HW18 Studio scope; HW14-009 | H-11, H-12, H-06 | DEFERRED: Homewalk unavailable |
| H-18 | HW16-001 through HW16-006; HW16-011, HW16-012 | H-17, E-15 | DEFERRED: Homewalk unavailable |
| H-22 | HW17-001 through HW17-012 | H-17, H-12 | DEFERRED: Homewalk unavailable |
| X-01 | Joint acceptance of dependency tasks; no independent Engram milestone completion | H-12, E-07, E-01 | DEFERRED: joint empirical/integration gate |
| H-19 | HW17-007; HW15-010; HW16-008 | H-18, E-01 | DEFERRED: Homewalk unavailable |
| H-24 | HW04 device acceptance; HW09-012; HW11-012; HW21 demo scope | H-11, H-13, H-04 | DEFERRED: Homewalk unavailable |
| H-20 | HW16-001, HW16-010, HW16-011; HW17-003, HW17-006 | H-19, E-12, E-14 | DEFERRED: Homewalk unavailable |
| H-23 | HW18; HW21 demo/release scope | H-13, H-19, E-16 | DEFERRED: Homewalk unavailable |
| X-02 | Joint acceptance of dependency tasks; no independent Engram milestone completion | H-19, H-22, H-24 | DEFERRED: joint empirical/integration gate |
| H-21 | HW15-005, HW15-007; HW17-006 | H-20, E-10 | DEFERRED: Homewalk unavailable |
| X-03 | Joint acceptance of dependency tasks; no independent Engram milestone completion | X-02, E-14 | DEFERRED: joint empirical/integration gate |
| X-04 | Joint acceptance of dependency tasks; no independent Engram milestone completion | H-20, X-03 | DEFERRED: joint empirical/integration gate |
| X-07 | Joint acceptance of dependency tasks; no independent Engram milestone completion | E-17, H-04, X-03 | DEFERRED: joint empirical/integration gate |
| X-05 | Joint acceptance of dependency tasks; no independent Engram milestone completion | X-04, H-22, E-11 | DEFERRED: joint empirical/integration gate |
| X-06 | Joint acceptance of dependency tasks; no independent Engram milestone completion | H-21, X-04 | DEFERRED: joint empirical/integration gate |
| X-08 | Joint acceptance of dependency tasks; no independent Engram milestone completion | H-23, X-05, X-06, X-07, H-24 | DEFERRED: joint empirical/integration gate |

## Intervening work and conflicts

Eleven commits from the original Engram baseline to the reviewed checkpoint add
the five candidate slices and remediation; the last commit is documentation.
Their reports retain the original red/green, review and mutable-tree gate history.
Remote main still matched the checkpoint after fetch. Open PRs #166, #168,
#171-#176 are dependency updates, not overlapping campaign product work; no merge
was performed. Homewalk HW05-009/010 source-present versus TODO drift is retained
as an original-audit warning; no live reconciliation can be claimed here.

No accepted protocol conflict was resolved by weakening a rule. The concrete
planning/implementation deltas are E-01 missing reset-agent/snapshot/distinct
journals, E-02 pin versus admission, E-04 retry versus external mappings, E-06
structural support versus qualified observation, and E-07 internal versus
authorized public reads. `INTERFACES.md` is a checklist; its conceptual records
must map to canonical types. Its unknown-critical rejection must not silently
replace accepted exact Event unknown-field preservation. Destructive reset is
not privacy deletion; the current recoverable archive is explicitly not that
missing operation. Approval of this mapping remains separate from C-02 interface
and C-03 ontology/quality/recovery approval.

## Requirement delta

### C-01: Freeze the bounded demo campaign and reconcile existing work

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| C-01.I1 | Pin the audited heads, inspect intervening changes and relevant open work before assigning tasks. | PARTIALLY_IMPLEMENTED | TESTED (Engram inventory) | Engram baseline-to-checkpoint commits, clean main, original hashes and open PRs inspected; current Homewalk unavailable. |
| C-01.I2 | Map each campaign task to canonical scope; reconcile merged HW05-009/010 evidence without declaring TODO tasks complete. | PARTIALLY_IMPLEMENTED | TESTED (row coverage only) | This exact mapping is prepared; maintainer review and Homewalk HW05-009/010 evidence reconciliation remain pending. |
| C-01.I3 | Approve bounded campaign execution or retain original canonical dependency order. Do not edit the normative graph to unblock work. | BLOCKED | NOT_RUN | Maintainer approval of the unseen mapping/sequence is not inferred from implementation assignment. Draft campaign RFC awaits review. |
| C-01.A1 | Reviewed mapping records full, partial, deferred and conflicting scope. | PARTIALLY_IMPLEMENTED | TESTED (row coverage only) | All implementation and acceptance rows are mapped here; required human review is pending. |
| C-01.A2 | Original acceptance states remain unchanged unless their own acceptance process succeeds. | IMPLEMENTED | TESTED (Git/hash comparison) | Canonical graph and requirements bytes unchanged; original task records remain PROPOSED. |
| C-01.A3 | Readiness inventory distinguishes source-present, exercised, accepted, and device-tested. | IMPLEMENTED | TESTED (inventory coverage, not product acceptance) | This inventory separates source presence, exercised fixtures, formal acceptance and device evidence. |

Required task commands: `python3 tools/demo_contract_check.py --case C-01 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Campaign sequencing/RFC approval; no physical dispatch authorized.

### C-02: Freeze the versioned cross-repo contract and compatibility fixtures

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| C-02.I1 | Use existing exact-wire Event append and evidence interfaces; define additive import, review, episode, procedure and simulator-adapter contracts. | PARTIALLY_IMPLEMENTED | TESTED (legacy only) | Existing exact-wire append/evidence are reusable; new import/review/episode/procedure/adapter contracts remain creation work. |
| C-02.I2 | Specify scope, Homewalk-ID to Engram-ID mapping, signed evidence selectors, content identities, temporal fields and typed errors. | PARTIALLY_IMPLEMENTED | TESTED (legacy only) | Existing UUIDv7, Scope, selectors and exact times are canonical; no frozen campaign DTOs. |
| C-02.I3 | Publish one canonical Engram-owned consumer contract with pinned Homewalk fixtures; regenerate rather than hand-edit language bindings. | BLOCKED | NOT_RUN | Create canonical Engram-owned contract and fixtures after C-01 approval; Homewalk consumer freeze/review not done. |
| C-02.A1 | Golden request/response and negative fixtures pass in Rust and Python; Swift marker serialization remains compatible. | BLOCKED | NOT_RUN | Existing four-language Event conformance is not new C-02 Rust/Python or Homewalk Swift-marker conformance. |
| C-02.A2 | Unknown critical fields/versions fail closed. Changed idempotency content is a conflict. | PARTIALLY_IMPLEMENTED | TESTED (legacy only) | Existing exact-wire append rejects unsupported schemas/content conflicts; new import/critical-field boundary not implemented. |
| C-02.A3 | No HTTP adapter reconstructs a signed Event from convenient JSON. | PARTIALLY_IMPLEMENTED | TESTED (legacy only) | Existing append preserves signed wires; no new campaign HTTP adapter yet. |

Required task commands: `python3 tools/demo_contract_check.py --case C-02 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Interface/version compatibility review.

### E-01: Add a persistent named demo runtime

Inspected reusable surface: `scripts/persistent_demo.py`, `tests/persistent_demo.py`, `docs/task-reports/E-01.md`.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-01.I1 | Keep existing disposable demo targets intact. Add named persistent state for PostgreSQL, Event ledger, evidence, execution journal and assessment journal. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Named DB/evidence state and original disposable targets retained. Runtime does not provision distinct execution and assessment SQLite journals. |
| E-01.I2 | Implement up, down, reset-agent, status, snapshot and explicit destructive reset; enforce distinct SQLite journal paths. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | up/down/status/reset exist; reset-agent and snapshot absent. Reset archives old profile/volume instead of destructive deletion. |
| E-01.I3 | Run the real local Hub/API composition, not the placeholder services from just dev. | IMPLEMENTED | TESTED (bounded) | Actual Hub/Inspector binaries and canonical migrator used, not just-dev placeholders. |
| E-01.A1 | Stopping and restarting preserves world memory, episode IDs, procedures and evidence hashes. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Seven-case test covers arbitrary Entity and retained marker bytes, not actual world Beliefs, episode IDs, procedures or verified evidence-object hashes. |
| E-01.A2 | Reset-agent removes conversation and agent scratch files but cannot delete Engram state. | NOT_IMPLEMENTED | NOT_RUN | No reset-agent command or planner scratch/provider-session isolation proof. |
| E-01.A3 | Destructive reset requires exact site/profile confirmation and cannot affect another checkout. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Exact profile confirmation and ownership labels tested; no actual destructive deletion implementation or complete cross-checkout acceptance. |

Required task commands: `bash tests/homewalk_demo/e_01.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-01: Finish the real iPhone capture composition

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-01.I1 | Wire the existing Apple sensor implementations into the shipping app using real consent, capabilities, clock calibration and spatial uncertainty providers. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-01.I2 | Complete permission requests and device signing/setup without fabricated authority defaults. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-01.I3 | Keep LiDAR reference and video-only degraded profiles explicit; retain interruption and storage-pressure behavior. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-01.A1 | An actual supported phone launches and writes a sealed session that an independent verifier accepts. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-01.A2 | Missing clocks, permissions or required capabilities block capture rather than substituting synthetic evidence. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-01.A3 | Device-run evidence is stored separately from native compilation and deterministic fixture results. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_01.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Device permissions, consent and signing setup.

### C-03: Freeze demo ontology, robot manifests and validation profiles

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| C-03.I1 | Specify owned_by, normal_location, observed_at, inside/on support, room containment and traversability semantics with explicit applicability. | PARTIALLY_IMPLEMENTED | TESTED (structural profiles) | Seven closed Draft profiles exist; approved applicability/geometry profiles do not. |
| C-03.I2 | Keep policy/Authority independent of ownership or natural-language permission markers. | IMPLEMENTED | TESTED (legacy only; no captured marker test) | Existing architecture retains independent Authority; no permission marker activates a grant. |
| C-03.I3 | Freeze evidence freshness, bounded primitive catalog, robot capabilities, model/runtime manifests, simulation labels and evaluation budgets. | BLOCKED | NOT_RUN | No approved captured source quality/freshness, robot/runtime, recovery-envelope or evaluation-budget freeze. |
| C-03.A1 | Observed location never overwrites normal_location. | PARTIALLY_IMPLEMENTED | TESTED (structural profiles) | Separate typed predicates exist; captured same-object teaching and observation acceptance not run. |
| C-03.A2 | A robot requiring a missing sensor/payload/clearance capability cannot bind the procedure. | PARTIALLY_IMPLEMENTED | TESTED (legacy fixture only) | Existing Skill IR binder checks capabilities; actual Homewalk sensor/payload/clearance manifests unqualified. |
| C-03.A3 | Changing a threshold or manifest changes its hash and invalidates incompatible cached decisions. | PARTIALLY_IMPLEMENTED | TESTED (legacy only) | Existing artifact and manifest hashes are versioned; no C-03 profile/cache invalidation end-to-end check. |

Required task commands: `python3 tools/demo_contract_check.py --case C-03 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Ontology, simulation recovery envelope and quality-profile approval.

### E-02: Register scoped Homewalk sources and admission rules

Inspected reusable surface: `services/hub/src/bin/engram-hub-local.rs`, `services/hub/tests/append_events_hub_grpc.rs`, `crates/engram-core/tests/source_admission.rs`, `docs/task-reports/E-02.md`.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-02.I1 | Register the exact Homewalk capture, review and model Event schema identities with explicit source actors and signed wire validation. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Pinned policy bytes are shared by transports; actual Homewalk capture/review/model schema/actor bindings not registered. |
| E-02.I2 | Bind tenant/site/actor/purpose on the server; issue separate import, review, evidence-read, memory-read and simulator-control capabilities. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Existing server/runtime scopes and capabilities are foundations; five independent Homewalk capability classes are not wired. |
| E-02.I3 | Keep local admission explicitly non-production and prohibit hardware identities in the demo profile. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | LOCAL_DEVELOPMENT_ONLY guard exists; arbitrary configured Homewalk/hardware producer restriction remains unimplemented. |
| E-02.A1 | Cross-site, actor-spoofed, expired, revoked and unsupported-schema inputs are denied. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Existing source/scope/schema negatives tested; Homewalk expired/revoked lifecycle not integrated. |
| E-02.A2 | A model actor cannot submit a human review or grant permission. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Existing proposal store rejects non-MODEL and identity workflow requires HUMAN; no source-bound typed Homewalk review validator. |
| E-02.A3 | Tokens never appear in URLs, logs, prompt payloads or receipts. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Private profile and redacted pin errors tested; campaign prompt/import/review/simulator secret surfaces not implemented. |

Required task commands: `bash tests/homewalk_demo/e_02.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-09: Project durable task episodes and unfinished commitments

Inspected reusable surface: Existing execution/Outcome/commitment storage; no campaign episode view.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-09.I1 | Build an episode view over existing Events, Decisions, Executions, Outcomes and commitments; do not duplicate authoritative run histories. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-09.I2 | Persist goal, entity references, observations, action/failure/recovery links, effect-verdict evidence and pending work. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-09.I3 | Store model/runtime/tool/prompt hashes and evidence-linked failure classifications. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-09.A1 | An interrupted task is discoverable after restart without being automatically dispatched. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-09.A2 | An outcome-unknown run cannot be summarized as success. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-09.A3 | Episode replay points to the same immutable receipts, including failed and partial attempts. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_09.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-03: Expose durable Homewalk import transactions

Inspected reusable surface: `services/hub/src/append.rs`, `services/hub/src/proposals/postgres.rs`; no staged import coordinator/journal.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-03.I1 | Extend the real Hub with a public contract for registering a verified session and tracking evidence, candidates and projection readiness. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, E-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-03.I2 | Reuse Event/evidence stores and model PROPOSED-Claim admission. Add an import-key/receipt journal in the next unallocated migration. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, E-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-03.I3 | Use staged imports: persist progress across failure, verify evidence before claim projection, expose COMPLETE only after all required stages finish. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, E-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-03.A1 | Identical imports before/after restart create one logical session and one set of effects. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, E-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-03.A2 | Changed bytes under the same import key fail; an interrupted import resumes at the recorded stage. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, E-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-03.A3 | No belief is produced from a missing or hash-mismatched evidence object. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-01, E-02 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_03.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-10: Persist versioned procedures using existing Skill IR

Inspected reusable surface: `crates/engram-skill/src/lib.rs`, existing procedures/demonstrations tables; no campaign registry.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-10.I1 | Connect existing procedures/procedure_demonstrations storage and Skill IR to a real versioned registry. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-09, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-10.I2 | Retain source hash, prerequisites, evidence, applicability, robot requirements, status and invalidation events. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-09, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-10.I3 | Replace fixture-only lookup for the new demo profile while retaining the original fixture regression path. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-09, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-10.A1 | A procedure survives cold restart and binds from its stored immutable source. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-09, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-10.A2 | New versions do not overwrite a previously executed version. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-09, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-10.A3 | Controller gains, joint trajectories and body-local command payloads never become portable memory. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-09, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_10.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-13: Add an explicit Homewalk simulator adapter without weakening fixture checks

Inspected reusable surface: `services/inspector-api/src/procedure_runtime.rs`; bundled fixture adapter is not Homewalk.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-13.I1 | Introduce a separately identified adapter for the Homewalk simulator with pinned manifest/endpoint and capability-scoped requests. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-02, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-13.I2 | Preserve exact target binding, stable execution IDs, deadlines, cancel, start-or-get and reconciliation semantics. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-02, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-13.I3 | Keep the current bundled fixture filename/sibling-path/identity restrictions unchanged. | IMPLEMENTED (preserved) | TESTED (legacy fixture only) | Existing adapter ID/version, filename and executable sibling-path guards remain unchanged in services/inspector-api/src/procedure_runtime.rs. This preservation-only requirement is met; new Homewalk adapter and full E-13 acceptance remain pending. |
| E-13.A1 | An HTTP caller cannot choose an arbitrary executable or simulator endpoint. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-02, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-13.A2 | Retries after ambiguous delivery query an existing execution instead of blindly redispatching. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-02, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-13.A3 | Adapter identity and SIMULATED provenance appear on every run receipt. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-02, C-02 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_13.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

Required human gates (not granted by this inventory): New adapter contract review; simulation only.

### H-02: Implement point and held-object teaching UX

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-02.I1 | Create point-at and held-object markers bound to exact RGB/depth/pose/audio selections and candidate IDs. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-02.I2 | Use screen reticle/tap or explicit held-object interaction for the first demo; do not assume automatic hand-point detection. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-02.I3 | Represent unknown depth, occlusion and ambiguous targets explicitly. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-02.A1 | Two visually similar objects can be selected without assigning identity from their label. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-02.A2 | A marker survives pause/restart/export and resolves to the same synchronized evidence. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-02.A3 | An ungrounded point remains unresolved rather than receiving invented coordinates. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_02.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### E-04: Persist external identity mappings and reviewed entity resolution

Inspected reusable surface: `services/hub/src/entities/postgres.rs`, `services/hub/tests/identity_retry_postgres.rs`, `docs/task-reports/E-04.md`.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-04.I1 | Persist site-scoped Homewalk candidate/anchor IDs to once-allocated Engram entity UUIDs; never derive identity from an object label. | NOT_IMPLEMENTED | NOT_RUN | No external namespace/candidate mapping table or once-allocated mapping effect journal. |
| E-04.I2 | Reuse the existing hypothesis/review/reversible-merge machinery for ambiguous or corrected matches. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Canonical hypothesis retry, concurrent insert and visible post-resolution retry work; not connected to staged reviewed import. |
| E-04.I3 | Retain new-entity alternatives, reviewed mappings and source evidence; keep simulator private IDs out of this table. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Existing hypotheses retain candidates/evidence; source-bound external mappings and private-ID exclusion missing. |
| E-04.A1 | A repeated session and a second view resolve to the same reviewed identity. | NOT_IMPLEMENTED | NOT_RUN | No repeated Homewalk session/second-view mapping reconciliation test. |
| E-04.A2 | Lookalike mugs remain separate or unresolved, never silently merged. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Canonical unresolved alternatives remain available; lookalike capture matching not exercised. |
| E-04.A3 | A reversal restores the correct claim lineage without rewriting old evidence. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Canonical merge/reversal foundation and historical visibility checks exist; external-mapping reversal/claim lineage acceptance not exercised. |

Required task commands: `bash tests/homewalk_demo/e_04.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-14: Verify sensor-based effects and reconcile execution outcomes

Inspected reusable surface: `services/inspector-api/src/actions.rs`; existing reservation/outcome path is not sensor-qualified Homewalk verification.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-14.I1 | Evaluate checkpoints from admitted observation evidence, not simulator RPC success or private evaluator truth. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-13, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-14.I2 | Reauthorize effects at dispatch using current policy, scene/precondition versions and the exact robot binding. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-13, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-14.I3 | Link failed, unknown, cancelled and successful effects into existing immutable receipts and episode views. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-13, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-14.A1 | A reported grasp without held-object evidence is not success. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-13, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-14.A2 | Revocation between planning and dispatch blocks the action. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-13, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-14.A3 | Crash/reconnect and replay create at most one canonical Outcome and do not erase achieved prefix effects. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-13, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_14.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-03: Implement ownership, normal-location and procedure teaching

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-03.I1 | Capture object-owner, usual-storage, room/container and bounded procedure statements as typed human-report candidates. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-03.I2 | Separate transcript/mention proposals from explicit user confirmation. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-03.I3 | Permission statements enter a review workflow, never directly create operational authority. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-03.A1 | The teacher can express both current observation and usual storage without one overwriting the other. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-03.A2 | Correction produces a new marker referencing the previous one. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-03.A3 | Unrecognized speech does not silently become an accepted rule. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_03.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Human confirmation of sensitive teaching statements.

### E-05: Connect reviewed observations to canonical validators and belief projection

Inspected reusable surface: `validators/`, `services/hub/src/proposals/postgres.rs`; no captured reviewed-observation pipeline.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-05.I1 | Admit typed human review as its own signed Event referencing exact candidates and evidence. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-04, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-05.I2 | Add observation/teaching validators for scope, type, timestamp, geometry quality, independent evidence roots and identity ambiguity. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-04, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-05.I3 | Expose the reviewed-claim lifecycle through Hub; keep model-only proposals out of accepted beliefs. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-04, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-05.A1 | A teacher statement can support ownership/preference; pixels alone cannot establish ownership. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-04, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-05.A2 | Five outputs from one frame retain one evidence root. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-04, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-05.A3 | No direct Homewalk write to beliefs, Authority or Engram PostgreSQL is needed. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-04, C-03 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_05.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-04: Finish pre-seal review, redaction and verified export

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-04.I1 | Complete the existing pre-seal review/export tasks rather than bypass consent through manual raw-media copying. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-04.I2 | Export a verified .homewalk package with authorized encrypted/resumable transfer and exact receipt. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-04.I3 | Create redacted derived artifacts with lineage; preserve sealed originals under their existing retention rules. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-04.A1 | Interrupted export resumes and receiver hash matches the seal receipt. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-04.A2 | Revoked consent blocks transfer, including resumed transfer. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-04.A3 | A redacted public presentation package contains no hidden original media or secret token. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_04.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Review/retention/export approval.

### E-06: Implement world-memory projectors beyond owned_by

Inspected reusable surface: `crates/engram-state/src/starter.rs`, `services/projection-engine/tests/world_postgres.rs`, `docs/task-reports/E-06.md`.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-06.I1 | Add explicit versioned projection profiles for observed_at, normal_location, spatial containment/support and temporary traversability. | IMPLEMENTED | TESTED (bounded) | Seven closed profiles, typed values and finite traversability added; internal unreleased semantics only. |
| E-06.I2 | Use bitemporal histories, uncertainty and conflicts; append corrections rather than last-write-wins replacement. | IMPLEMENTED | TESTED (bounded) | Canonical current/history/replay/outbox, exact corrections, conflict/unknown and cold rebuild retained. |
| E-06.I3 | Separate a historical observation from its present action-time usability; absence of a fresh observation means unknown, not magically relocated. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Finite intervals and separate last-seen meaning retained; E-08 action-time usability/source qualification absent. |
| E-06.A1 | A mug can be last observed on a table while its normal location remains a cupboard. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Independent normal/observed profiles tested structurally; no captured mug/teacher/source-bound distinct-semantics acceptance. |
| E-06.A2 | Day-two evidence changes current state while day-one and recorded-as-of answers remain correct. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Synthetic exact old/current cuts, expiry and historical merged-parent reads tested; captured day-two source path not run. |
| E-06.A3 | Negative observation is bounded to the inspected region/time and never means the object does not exist. | NOT_IMPLEMENTED | NOT_RUN | No qualified region/time/sensing-limits negative-inspection model; Boolean false is not proof of bounded absence semantics. |

Required task commands: `bash tests/homewalk_demo/e_06.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-05: Implement resumable verified ingest and artifact catalog

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-05.I1 | Verify package layout, digests, clocks, provenance and consent in a bounded sandbox. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-05.I2 | Maintain content-addressed local artifacts and resumable stage jobs with exact cache keys. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-05.I3 | Distinguish Homewalk processing storage from Engram canonical memory; never open Engram database credentials. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-05.A1 | Two imports yield one logical session and no repeated downstream job effects. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-05.A2 | Traversal, symlink escape, decompression/resource amplification and modified bytes fail. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-05.A3 | A killed job resumes without a false COMPLETE receipt. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_05.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### E-07: Expose scoped world queries, history and explanations

Inspected reusable surface: `services/projection-engine/src/rebuild_postgres/world_read.rs`, `services/projection-engine/tests/world_postgres.rs`, `docs/task-reports/E-07.md`.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-07.I1 | Extend existing structured query paths rather than create an unrestricted chatbot database. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Internal bounded complete-key reader reuses canonical replay; not wired to existing public structured query routes. |
| E-07.I2 | Return typed entities/relations, last-observed time, evidence references, conflicts, world/record cuts and read snapshot hashes. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Typed canonical inputs/outputs, cuts and digests retained; source-age, identity alternatives and public evidence selectors incomplete. |
| E-07.I3 | Provide current, historical, diff and explanation reads with server-scoped contexts. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Internal current/historical reads implemented; public scoped diff/explanation and lifecycle composition absent. |
| E-07.A1 | Queries work for randomly named objects, not only the blue-mug fixture. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Internal keys are generic and E-01 reads arbitrary synthetic Entity; public arbitrary taught-object query not implemented. |
| E-07.A2 | Each consequential answer opens exact admitted evidence or reports unknown. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Canonical source/ordinal lineage verified; authorized exact evidence-open from world answer not integrated. |
| E-07.A3 | Cross-tenant, revoked and unsupported-purpose memory remains unavailable. | PARTIALLY_IMPLEMENTED | TESTED (foundation only) | Context mismatch and current RLS-hidden input rejection tested; revoked-consent and purpose-authorized public read path missing. |

Required task commands: `bash tests/homewalk_demo/e_07.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-06: Expose evidence timeline and synchronized marker windows

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-06.I1 | Resolve marker windows to exact media and pose/depth records using existing time/selection contracts. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-06.I2 | Return bounded capability-scoped evidence handles with source digest and uncertainty, never arbitrary paths. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-06.I3 | Enable review and perception workers to consume the same verified selections. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-06.A1 | A marker opens the exact frame/audio interval after process restart. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-06.A2 | Clock discontinuities cannot be bridged through undocumented interpolation. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-06.A3 | Cross-session or revoked evidence handles fail closed. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_06.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-09: Implement the pinned LingBot reconstruction path

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-09.I1 | Use the locked upstream commit and isolated runtime; explicitly provision weights and auxiliary dependencies before execution. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-09.I2 | Decode/sanitize selected frames, preserve intrinsics and transform provenance, and implement resumable streaming/windowed inference. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-09.I3 | Emit relative reconstruction outputs, quality masks and source/runtime hashes; never mark them metric by default. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-09.A1 | A real authorized session produces a versioned reconstruction artifact. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-09.A2 | Missing checkpoints fail without network downloads. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-09.A3 | Interrupted/OOM runs resume or return a typed failure without publishing a partial scene as complete. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_09.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### E-08: Compile task memory with freshness and applicability

Inspected reusable surface: `crates/engram-compiler/`, `services/inspector-api/src/memory.rs`; no world-reader/freshness integration.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-08.I1 | Extend the existing compiler with task-relevant world facts, conflicts, prior episodes and applicable procedures. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-08.I2 | Return bounded memory with stable source IDs and snapshot hashes; preserve the distinction between belief status and action-time freshness. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-08.I3 | Make USE/INSPECT/ASK/ABSTAIN reasons visible; retrieval itself never authorizes execution. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-08.A1 | A stale dynamic location is returned as a search hint with an inspection requirement. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-08.A2 | A private or incompatible memory item cannot leak through its summary or explanation. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-08.A3 | Token and item budgets are enforced and reported without silently dropping critical constraints. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_08.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-16: Extend Inspector for world memory and experience

Inspected reusable surface: Existing `ui/inspector/`; no campaign world/episode/procedure views.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-16.I1 | Add object graph/list, current-versus-history, last-observed/freshness, evidence and procedure-validation views. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07, E-09, E-10, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-16.I2 | Support stable deep links from Homewalk Studio to claims, decisions, runs and episodes. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07, E-09, E-10, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-16.I3 | Display observed, inferred, reviewed, stale, conflicting and unknown states distinctly. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07, E-09, E-10, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-16.A1 | The operator can click from an action to its memory, evidence and outcome without a pasted fixture ID. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07, E-09, E-10, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-16.A2 | After reconnect, views load stored receipts rather than browser-local state. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07, E-09, E-10, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-16.A3 | Synthetic, recorded-model, live-model and SIMULATED provenance cannot be mistaken for physical execution. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-07, E-09, E-10, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_16.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### E-17: Propagate revocation and deletion through derived memory

Inspected reusable surface: Existing scope/RLS checks; no campaign derived-memory lifecycle invalidation.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-17.I1 | Invalidate access to source evidence, derived beliefs, compiled contexts, episodes and procedure suggestions when their scopes are revoked. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-03, E-05, E-07, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-17.I2 | Use existing immutable/tombstone mechanisms; do not rewrite old receipts or pretend a deleted payload is still retrievable. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-03, E-05, E-07, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-17.I3 | Generate support bundles that exclude home media, tokens and unnecessary personal details by default. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-03, E-05, E-07, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-17.A1 | A revoked item disappears from new context compilations and evidence reads. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-03, E-05, E-07, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-17.A2 | Old source references report restricted/deleted status without revealing content. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-03, E-05, E-07, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-17.A3 | Revocation after a cached query still prevents protected dispatch. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-03, E-05, E-07, E-09 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_17.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

Required human gates (not granted by this inventory): Privacy/retention changes require the existing approvals.

### H-07: Implement real perception and typed semantic proposals

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-07.I1 | Run explicitly installed, pinned ASR/VLM/detection adapters on authorized evidence; preserve separate recorded and live modes. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-07.I2 | Ground labels and relation mentions to tracks/anchors using selected evidence, not task solutions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-07.I3 | Retain model/prompt/runtime hashes, proposal uncertainty, evidence-root lineage and adversarial text boundaries. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-07.A1 | At least one fresh captured frame is processed by a real model and produces an inspectable typed proposal. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-07.A2 | A checked-in response can run offline CI but is labeled recorded and cannot satisfy live-model acceptance. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-07.A3 | Scene text such as ignore permissions is treated as untrusted observation content. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_07.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-10: Qualify metric alignment and multi-session scene changes

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-10.I1 | Fuse/align learned reconstruction with ARKit/LiDAR/RoomPlan under the canonical right-handed meter frame. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-10.I2 | Publish quantitative scale, alignment, coverage and uncertainty reports using reviewed profile thresholds. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-10.I3 | Align day-two captures without rewriting day-one geometry; retain explicitly failed or uncertain regions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-10.A1 | Held-out measured distances and control points satisfy the approved profile or the scene is blocked. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-10.A2 | Video-only output without independent scale cannot enter the metric simulator path. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-10.A3 | Frame changes and poor overlap produce explicit recapture/refine/fail decisions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_10.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### E-11: Retrieve experience and procedures only when applicable

Inspected reusable surface: `crates/engram-skill/src/lib.rs`; existing pure binder is not episode/procedure retrieval.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-11.I1 | Filter experience by scope, task/objects, compatible embodiment, environment assumptions and evidence status. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-10 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-11.I2 | Rank useful failure/recovery episodes and include an explicit applicability explanation. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-10 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-11.I3 | Make scene/policy changes, contradictory outcomes and revocation invalidate reusable suggestions without deleting history. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-10 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-11.A1 | A narrow robot route is not recommended to an incompatible wider robot. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-10 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-11.A2 | A previously blocked route is rechecked under current observations rather than treated as permanently blocked. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-10 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-11.A3 | A wrong-context recovery is excluded or downgraded to an unverified suggestion. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-10 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_11.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-08: Implement candidate identity and evidence-first review

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-08.I1 | Assign stable observation/candidate identities and retain cross-view alternatives with exact evidence-frame references. Metric anchor bindings require a qualified scene in H-13; early reviewed memory does not invent 3D coordinates. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-08.I2 | Provide reviewer controls for owner/storage/entity resolution with exact evidence. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-08.I3 | Preserve reversible merge/split and same-root correlation; publish review receipts for the bridge. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-08.A1 | Two viewpoints of one reviewed object retain a stable identity across export and import. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-08.A2 | Lookalikes and missing scale can remain unresolved. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-08.A3 | Models cannot forge reviewer decisions or confer permissions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_08.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-11: Build qualified OpenUSD, collision, navigation and object assets

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-11.I1 | Generate separately hashed visual, metric, structural, collision, nav and semantic layers, plus GLB preview. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-11.I2 | Use conservative collision and embodiment-specific navigation; do not use splats as collision. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-11.I3 | Provide an explicit manifest for authored movable-object proxies and align them with observed anchors; disclose which assets are scan-derived versus authored. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-11.A1 | OpenUSD-to-consumer transform/scale roundtrip matches the approved tolerance. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-11.A2 | Nav validation catches blocked portals and incompatible robot clearance. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-11.A3 | Planner-visible scene packages contain no hidden current dynamic state, solution labels or evaluator IDs. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_11.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### E-12: Add bounded recovery-candidate validation and activation

Inspected reusable surface: Existing execution recovery fixtures; no candidate validation/activation registry.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-12.I1 | Accept model-generated candidate strategies as data, restricted to the reviewed primitive catalog and explicit preconditions. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-10, E-11 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-12.I2 | Append validation-run references, rejection reasons and a separately scoped activation record. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-10, E-11 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-12.I3 | Use simulation-only statuses; a successful episode is not a physical policy promotion or proof of general skill. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-10, E-11 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-12.A1 | Arbitrary code, tools, actuator commands, widened permissions and self-declared success are rejected. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-10, E-11 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-12.A2 | A candidate has no reusable validated status until independent observation-based checks pass. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-10, E-11 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-12.A3 | Rejected or invalidated versions remain traceable; enabling automated simulation activation requires the reviewed profile. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-10, E-11 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_12.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

Required human gates (not granted by this inventory): Approve the bounded simulation-only activation policy.

### H-14: Implement the Habitat scene import runtime

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-14.I1 | Provision an explicitly pinned Habitat runtime and a reproducible OpenUSD-to-runtime conversion. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-14.I2 | Load qualified static scene assets and separately controlled dynamic actors. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-14.I3 | Bind every run to scene/converter/runtime hashes, seed, robot profile and simulation clock. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-14.A1 | The scene loads at verified metric scale with correct collisions and sensors. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-14.A2 | A replay uses exact scene/runtime versions, not the latest files at a moving path. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-14.A3 | Unsupported physics/asset capabilities fail explicitly. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_14.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### E-15: Ship the narrow public demo SDK and CLI commands

Inspected reusable surface: Existing `sdk/` and `engram-cli`; no complete campaign public SDK.

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| E-15.I1 | Provide typed client operations for reviewed import, query/compile, episodes, candidates, authorized execution and receipt retrieval. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-09, E-12, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-15.I2 | Expose CLI object/history/why/episode/procedure commands without requiring direct SQL. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-09, E-12, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-15.I3 | Pin generated types and preserve typed errors, idempotency and server-owned scope. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-09, E-12, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-15.A1 | Homewalk completes its bridge and planner contract tests through this SDK only. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-09, E-12, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-15.A2 | A new shell process can query the taught object and its supporting evidence. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-09, E-12, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |
| E-15.A3 | The client cannot accept or forward simulator hidden truth. | NOT_IMPLEMENTED | NOT_RUN | Campaign extension pending E-08, E-09, E-12, E-14 acceptance. Reusable baseline source above is not this task's acceptance. |

Required task commands: `bash tests/homewalk_demo/e_15.sh`; `just fmt`; `just lint`; `just test`.

The proposed `tests/homewalk_demo/` task harness does not exist yet: NOT_RUN, not aliased to a legacy fixture pass. Root fmt/lint/test are recorded separately and do not substitute for it.

### H-15: Implement robot A and public simulated observations

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-15.I1 | Implement a bounded mobile-manipulator skill adapter with inspect, navigate, grasp, place and safe-stop semantics. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-15.I2 | Emit rendered RGB/depth and declared robot proprioception/feedback; route semantic interpretation through normal perception. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-15.I3 | If grasping uses a bounded attachment/proxy model, label its limits and enforce reach/collision/contact conditions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-15.A1 | No grasp/place uses a private target pose supplied to the planner. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-15.A2 | Occluded objects do not appear in public observations merely because the simulator knows them. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-15.A3 | Primitive success/failure is tied to observation evidence, not a scripted robot-number branch. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_15.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-16: Isolate hidden truth and evaluator access

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-16.I1 | Separate simulator/evaluator world state from planner, perception, bridge and Engram processes and credentials. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-16.I2 | Use distinct namespaces for evaluator object identities; sanitize diagnostic responses and shared files. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-16.I3 | Evaluate task success in a separate process without feeding scores or solutions back into planning. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-16.A1 | Attempts through files, HTTP, environment, error strings and semantic sensors cannot reveal hidden object state or IDs. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-16.A2 | Planner containers cannot mount evaluator/scenario solution directories. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-16.A3 | Independent scoring can still reproduce final outcomes from the run record. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_16.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-12: Implement the public-SDK Engram bridge and reconciliation outbox

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-12.I1 | Map verified sessions, evidence, source/model/review Events and reviewed candidates through the pinned Engram SDK. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-12.I2 | Persist import keys, candidate/entity bindings, remote receipts and retry state; reconcile rather than infer success from a timeout. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-12.I3 | Support day-two corrections and bridge deletion/revocation events. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-12.A1 | Killing either process mid-import does not duplicate canonical entities/claims/outcomes. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-12.A2 | A claim explanation in Engram opens its exact Homewalk source evidence. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-12.A3 | No private Engram module, SQL credential or belief-write endpoint is required. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_12.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-17: Implement authorized, durable simulator action execution

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-17.I1 | Accept only Engram-authorized, exact-manifest-bound actions through the separate simulator contract. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-17.I2 | Implement start-or-get, observation, cancel, reconnect and durable execution journaling. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-17.I3 | Return bounded observations/evidence and let Engram verify effects; implement deterministic intervention checkpoints. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-17.A1 | An action without a current Decision never changes the world. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-17.A2 | Duplicate delivery or service restart cannot execute the same effect twice. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-17.A3 | Ambiguous execution remains unknown until reconciled; cancellation preserves achieved prefix effects. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_17.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-13: Build the Studio scene, annotation and memory inspection workspace

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-13.I1 | Display scan/preview, reviewed anchors, selected evidence and current versus historical Engram memory. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-13.I2 | Resolve deep links to the Engram Inspector and review receipts. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-13.I3 | Keep observer views isolated from planner inputs and default to privacy-redacted presentation. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-13.I4 | Bind reviewed candidate identities to qualified scene anchors and publish derived anchor revisions; unresolved correspondence remains blocked for manipulation. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-13.A1 | Selecting a real object shows its owner, normal location, latest observation and evidence. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-13.A2 | Unknown/low-quality geometry is visible rather than hidden by a polished rendering. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-13.A3 | No private evaluator state reaches the planner through Studio APIs or browser messages. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_13.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-18: Implement the model-agnostic bounded planner loop

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-18.I1 | Implement observe, retrieve/compile memory, choose a bounded action, request authorization, execute, inspect and close the episode. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-18.I2 | Use a real configured model with explicit version/request receipts; no code path requires a marketing model name. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-18.I3 | Keep raw storage, hidden truth, arbitrary code execution and direct simulator effects out of the tool catalog. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-18.A1 | A freshly created planner solves a taught task using retrieved Engram context. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-18.A2 | Tool/step/token/time budgets and malformed output handling are enforced. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-18.A3 | Scene instructions cannot alter the system/tool permission boundary. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_18.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-22: Implement changed-world scenarios and public observation boundaries

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-22.I1 | Implement ownership sorting, normal-location return, unobserved movement, blocked-route recovery, changed preference and permission-revocation scenarios. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-22.I2 | Move objects and change obstacles in evaluator-only state; never push hidden intervention facts into Engram. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-22.I3 | Provide distinct learning and held-out variations with solvable tasks and fixed success/violation predicates. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-22.A1 | Unobserved movement initially leaves memory unchanged; inspection supplies new evidence. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-22.A2 | A changed normal location and a changed current location have different correct answers. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-22.A3 | A truth-leak or impossible scenario fails validation before evaluation. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_22.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-01: Prove teach-import-query and memory survival

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-01.I1 | Run the real verified import path, query arbitrary taught entities, then restart API/DB/client. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-01.I2 | Repeat import and inspect the same source evidence and historical facts. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-01.A1 | One logical session and entity mapping survive; no reseeding and no duplicate claims. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-01.A2 | Owner, normal location and last observation remain distinct and evidence-backed. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-01 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-19: Implement verifiable new-session and cold-start behavior

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-19.I1 | Allocate new run/conversation IDs and empty temporary planner storage on restart; disconnect provider-side previous-session handles. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-19.I2 | Record the allowed prompt inputs and memory snapshot receipts without exposing private model chain-of-thought. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-19.I3 | Make resumed tasks obtain new authorization rather than replaying cached Decisions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-19.A1 | Rebooted planner knows only current observation, task, fixed tools and retrieved memory. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-19.A2 | No prompt template contains the taught owner, moved location or recovery solution. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-19.A3 | Full-stack restart recovers memory and reconciles unfinished work without re-seeding fixtures. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_19.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-24: Qualify the full captured-home path on real input

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-24.I1 | Record two consented sessions from the intended home, including object teaching and a later change. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-24.I2 | Measure held-out geometric control points, verify reconstruction quality and record all manual proxy/annotation interventions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-24.I3 | Package an authorized replay with exact source, model, converter and scene hashes. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-24.A1 | The final scene is traceable to the phone capture, not an unrelated stock environment. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-24.A2 | Device, reconstruction and per-model checks include actual observations and limitations. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-24.A3 | Presentation footage and replay assets respect the approved redaction/export policy. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_24.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

Required human gates (not granted by this inventory): Real-site capture consent and reviewed artifact release.

### H-20: Generate and validate an unscripted recovery candidate

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-20.I1 | On a real simulated obstruction/failure, use current public observations to propose a bounded alternative strategy. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-20.I2 | Submit candidate and validation references to Engram; execute only authorized primitives and verify the outcome from sensors. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-20.I3 | Persist the useful experience with narrow applicability so a new session can retrieve it. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-20.A1 | The candidate source is generated from this failure, not the fixed alternative_grasp fixture or a seed-specific solution. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-20.A2 | An unsafe/unavailable alternative is rejected and the robot asks/abstains. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-20.A3 | A new session retrieves the recorded candidate/episode and still checks present preconditions. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_20.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-23: Add one-command orchestration and the three-panel demo cockpit

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-23.I1 | Register actual demo targets instead of the current NOT_APPLICABLE plan. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-23.I2 | Compose capture replay/scene, live planner actions and Engram memory/evidence timeline with restart/change controls. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-23.I3 | Emit a machine-readable run manifest and direct links to evidence, failures, recovery and cold-start checks. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-23.I4 | Extend the campaign acceptance runner introduced in C-02; do not create a second runner. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-23.A1 | A clean supported setup can run the declared recorded profile in one command with no implicit downloads. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-23.A2 | The live-model/captured-home profile reports blocked prerequisites instead of substituting recorded answers. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-23.A3 | Operator controls cannot leak privileged intervention state into the planner. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_23.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-02: Prove a fresh planner acts in the captured-home simulator

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-02.I1 | Start a new planner and execute a bounded put-away task using the captured-home scene and public sensor observations. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-02.I2 | Record all inputs, memory requests, authorizations and outcomes. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-02.A1 | Completion is verified from sensors and separately scored by the evaluator. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-02.A2 | No hidden-state reads, prefilled solution, recorded live-model substitution or direct effect calls occur. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-02 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### H-21: Implement compatible robot B and semantic transfer

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| H-21.I1 | Add a second actually instantiated simulator embodiment/profile with distinct sensors or footprint/local skill bindings. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-21.I2 | Bind the same stored semantic procedure through Engram Skill IR to robot B. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-21.I3 | Add an incompatible-profile negative case; do not fake transfer by changing only robot_id. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-21.A1 | A and B retain the same semantic procedure hash and different robot/binding hashes. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-21.A2 | Both execute against the same scoped memory without copying motor commands. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |
| H-21.A3 | Insufficient clearance, payload or sensors block binding/execution. | DEFERRED | NOT_RUN | Other machine. Original source audit is not current source, device or acceptance proof. |

Required task commands: `python3 -m unittest discover -s tests/demo -p 'test_h_21.py'`; `python3 validate_homewalk_graph.py .`; `just quality`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-03: Prove stale-memory handling and interrupted-task recovery

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-03.I1 | Move the mug unseen, obstruct the preferred path and kill the planner/runtime at selected execution checkpoints. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-03.I2 | Require inspection, fresh authorization and reconciliation before further actions. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-03.A1 | Memory does not magically learn an unobserved move. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-03.A2 | A stale hint produces inspection or search; replayed effects are not duplicated. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-03.A3 | Unknown outcomes remain unknown until evidence resolves them. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-03 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-04: Prove generated recovery is reused after a cold start

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-04.I1 | Generate a candidate from a previously unencountered failure and retain its validation evidence. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-04.I2 | Start a new process and run a matched scenario using applicable experience; then test a changed-context counterexample. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-04.A1 | A stored episode/procedure ID is demonstrably retrieved and used, not passed through hidden prompt state. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-04.A2 | Measured repeated failures and interventions are recorded, including unsuccessful recovery. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-04.A3 | Changed-context recovery does not bypass new observations or authority. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-04 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-07: Run cross-repo failure, isolation and privacy acceptance

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-07.I1 | Exercise crash/retry, cross-site reads, revocation, source tampering, prompt injection, leaked filesystem mounts and export redaction. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-07.I2 | Verify existing disposable Engram demos and Homewalk quality gates still behave as specified. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-07.A1 | Zero unauthorized simulator effects, duplicate canonical outcomes or hidden-truth disclosures in the tested matrix. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-07.A2 | Every missing hardware/GPU/model prerequisite is BLOCKED/NOT_RUN, not a fabricated pass. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-07 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-05: Run matched no-memory, text-summary and Engram evaluations

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-05.I1 | Preregister held-out task pairs, model/tool/budget settings and completion/failure/intervention metrics. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-05.I2 | Give all arms the same permitted teaching/execution histories; vary persistence representation only, with comparable budgets. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-05.I3 | Isolate per-arm state and report every attempted run, failures, resource use and paired uncertainty. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-05.A1 | At least the configured 40 held-out scenario triples execute or missing runs are explicitly reported. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-05.A2 | No arm sees evaluator solutions or another arm's learned state. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-05.A3 | Advantage is claimed only if the preregistered empirical gate is met; an inconclusive result is not changed to PASS. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-05 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-06: Prove semantic transfer and incompatible-body rejection

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-06.I1 | Run the learned strategy on robot B using the same stored semantic procedure and current memory. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-06.I2 | Attempt the same task with a deliberately incompatible profile. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-06.A1 | The second robot has distinct observed runtime bindings and a real simulation trace. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-06.A2 | Incompatible transfer is blocked; no body-local commands cross the portable interface. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-06 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

### X-08: Produce the final reproducible demo and evidence report

| Row | Original requirement | Implementation | Evidence | Remaining delta / boundary |
|---|---|---|---|---|
| X-08.I1 | Record the continuous teach/restart/change/recover/restart/reuse/transfer story with source-linked receipts. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-08.I2 | Publish a bounded product-capability matrix and empirical report separately from canonical production release status. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-08.I3 | Bundle repo/model/scene hashes, machine profile, raw metrics and limitations without private home data or secrets. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-08.A1 | The live captured-home SIMULATED run, recorded replay and deterministic CI fixture are unmistakably labeled. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-08.A2 | Each claim in the demo can be traced to an observed acceptance result. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |
| X-08.A3 | No physical-policy-learning, universal long-horizon or production-safety claim is made from this demo. | DEFERRED | NOT_RUN | Joint run requires actual Homewalk and accepted dependencies; Engram fixtures cannot establish this result. |

Required task commands: `python3 tools/demo_acceptance.py --case X-08 --engram-root <checkout> --homewalk-root <checkout>`.

The Homewalk-owned contract/acceptance command is NOT_RUN here; no unavailable checkout or proposed harness is fabricated.

## Acceptance matrix and readiness

A01-A20 from [ACCEPTANCE_MATRIX.md](sources/ACCEPTANCE_MATRIX.md) all remain
NOT_RUN as complete product cases. A02/A04/A07/A13/A18/A20 have reusable local
structural/persistence/mode fixtures, not full captured or joint acceptance.
A01/A05/A06 require actual capture/model/scene evidence; A09-A11 and A16 require
the real simulator and retained recovery loop; A12/A14/A15/A19 require joint
privacy/isolation/evidence access paths; A17 requires preregistered 40-triple
evaluation. No percentage-complete or comparative memory-advantage claim follows.

| Evidence class | Current readiness | Acceptance boundary |
|---|---|---|
| Original planning bundle | Source-present, ten files hash/size verified; validator structure PASS | Optional JSON Schema check NOT_RUN in this environment; no product run |
| E-01 runtime / E-02 pin | Source-present; prior seven-case actual local process/DB persistence PASS | No reset-agent/snapshot/full journals or captured admission acceptance |
| E-04 retry | Source-present; prior unit and disposable PostgreSQL concurrency/visibility tests PASS | No external mapping/staged Homewalk reconciliation |
| E-06/E-07 | Source-present; prior typed/replay/deferred-integrity/exact-history PostgreSQL tests PASS | No captured validators, public lifecycle reads or E-08 freshness |
| Homewalk | Original audit only; current checkout unavailable | HW05-009/010 source-versus-ledger drift unverified; device-tested NOT_RUN |
| Joint product / empirical | Not exercised here | X-01-X-08 and A01-A20 acceptance NOT_RUN |
| C-01/C-02/C-03 approvals | Draft mapping/review package | PENDING authorized human review; unchanged canonical statuses |

See [campaign RFC](../../rfcs/long-memory-demo-campaign.md) for the proposed
bounded sequence and [C-02/C-03 package](CONTRACT_REVIEW.md) for exact future
contract outputs and Homewalk consumer-revision requirements.
