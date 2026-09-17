# Full buildout status snapshot — 2026-09-18

Fixed integrated source: `c07c4a08` (PR #265 checkpoint). The system has an
observed native-to-canonical execution path and substantial construction/service
components. The complete demonstration remains unfinished. This report records
capabilities and acceptance separately; it changes no task status.

Upcoming owner correction `defee86d` and route candidate `cc6917be` are separate,
reviewed sources, not part of that integrated pin. Their partial run/diagnostic
evidence is identified below. Progress may advance after this snapshot; later
receipts must retain their own exact source and tuple identities.

## Capability and acceptance

| Area | Implemented and observed | Remaining end-to-end acceptance |
| --- | --- | --- |
| Canonical execution and LIVE vertical slice | Exact G1c completed Codex-login reasoning, authorization, actual C1 navigation, canonical VERIFIED/SUCCEEDED and headed browser presentation. | G1c approval covers only its exact retained navigation candidate. Full construction/service LIVE requires its own exact approval and qualification. |
| World, CAD and launcher | Seven native robot bodies, original 28 CAD parts, 34 construction/inspection parents and 96 requirements. Full-v9 startup provisions 89 tasks/739 bindings; browser shows 81 native poses and 98,684 Gaussian primitives. | Whole-run visual/performance acceptance and reproducible continuous delivery. Startup shows five active/two parked robots. |
| Physical construction and routes | Pickup, cooperative handling, transport, placement and scoped empty-arm stow exist. A fresh v8 prefix completed 49 stages and placed both rack bases. | Next solar-base departure contacted parked C3. Upcoming v10 clears eight legs in a retained-world diagnostic only. Fresh full-route and all 28 parts at their accepted configuration remain open. |
| Canonical staged construction | Bounded DAG, Verified-only predecessors, original identities and UNKNOWN reconciliation are integrated. Upcoming owner correction releases its lock between complete operations; its frozen partial fixture receipt shows five of 24 first-parent stages VERIFIED. | Complete the first canonical parent and then the original construction sequence. Partial stages do not complete their parent or the mission; that actual fixture was still running. |
| Six-worker orchestration | Scoped workers, supervisor contexts, four-call concurrency cap, recovery wakeups and installed fleet plumbing; synthetic scheduler tests pass. | Six workers must contribute useful work and at least two useful jobs must overlap in actual simulation time. Latest integration review identifies no useful installed C2 binding. Real six-worker LIVE coordination remains unproved. |
| Energy, docking and battery exchange | Energy accounting and contact-gated charging have native component evidence. Full-v9 battery service passes native execution, signed evidence, canonical VERIFIED and identical retry Outcome in 177.104 fixture seconds. | Causal low-energy rejection/handoff before reserve violation, canonical docking/charging and required service behavior in the continuous mission. |
| Wear, repair and replacement | Modeled wear and isolated physical module exchange with finite inventory, retained old wear, load test and measured-motion/support negatives. | Full-scene canonical maintenance/custody, capability rebinding, lease invalidation, energy accounting, operational requalification, retirement and C3 commissioning. Mechanical completion deliberately leaves ordinary dispatch blocked. |
| Inspection and final acceptance | Public inspection sensing/predicate, signed collector and independent CAD evaluator components; inventory and negative cases are covered. | Fully assembled original stock, canonical inspection Outcomes and independent evaluator agreement. No unresolved required UNKNOWN/rework, orphaned cargo, conflicting reservations or unfinished service may remain. |
| Persistence, recovery and memory handoff | Canonical history/replay, original-key retry, cold-owner reads, stage progress and checkpoint commitments exist. | Active API/DB restart; coherent physics/controller/energy/custody restore while servicing/carrying/resting; verified strategy retrieval; fresh LIVE supervisor using Engram only; revocation propagation and blocked-route recovery. |
| Qualification and delivery | Fixed-source reviews, narrow native/HTTP/browser qualifications, failure archives and launcher tooling exist; fmt/lint have passing checkpoints. | Full-root PASS is absent: repeated runs retain the pre-existing Homewalk ReceiptMismatch, with newer runs pending. Canonical LIVE 0/3 and held-out variants 0/5. Accepted recording, export/reinstall/replay/resume and exact final readiness verdict remain open. |

## Critical path

1. Finish canonical first-parent qualification with the owner correction and
   qualify v10 from original starts.
2. Complete the original construction objective, useful six-worker concurrency
   and final inspection/evaluator agreement.
3. Integrate energy handoff, canonical maintenance, retirement and full recovery.
4. Freeze the combined tuple, finish required regression evidence and obtain its
   exact operative approval; then run three consecutive LIVE missions and five
   declared variants before continuous delivery.

Read-only inspection of `~/.local/share/engram/swarm/live-budget.json` found
limit 1,800,000,000,000 ns, charged 46,506,900,833 ns and one window:
**1,753.493099167 seconds remain**. This is available cumulative allowance,
not authorization for a changed candidate. No budget file was modified.

Fresh parsing at the fixed source gives **172 core Engram tasks: 11 DONE and
161 TODO**. The separate immutable swarm source plan has **40 records: 37
required SW-00–SW-36 tasks and three optional scale experiments**, all imported
with PROPOSED status. These are distinct planning/acceptance records, not an
implementation percentage. The optional 32-body, 1,000-context and 1,000-body
experiments do not follow from the seven-body demo. Homewalk, eleven-phone
capture, LingBot and general physical-world qualification remain separate work.

## Primary sources

- [Original scope and gates](../campaigns/swarm-demo/source-v1/BUILD_PLAN.md),
  [40-task swarm plan](../campaigns/swarm-demo/source-v1/TASKS.jsonl) and
  [core task graph](../../Engram_Agent_Task_Graph_v1.0.yaml).
- [Integrated v9 checkpoint](SW-16-release-service-integration-20260918.md),
  [fixed integration review](SW-18-checkpoint-review-20260918.md) and
  [fleet integration](SW-18-fleet-integration-20260917.md).
- [G1 LIVE qualification](../campaigns/swarm-demo/g1-live-qualification.md),
  [full-v9 canonical service](SW-21-full-v9-canonical-service-20260918.md),
  [docking component](SW-20.md) and
  [physical repair component](SW-23-module-repair-component-20260918.md).
- [Independent evaluator component](SW-17-combined-evaluator-20260917.md) and
  [stage-progress scope](SW-25-stage-progress-20260917.md).
- Upcoming fixed-source reports: owner operation yield at `defee86d`,
  `docs/task-reports/SW-18-owner-operation-yield-20260918.md`; southern departure
  at `cc6917be`, `docs/task-reports/SW-16-southern-empty-departure-v10-20260918.md`.

This is a read-only evidence audit plus a documentation commit. No runtime test
was repeated and no pending gate is upgraded to PASS. Root owns the subsequent
integration and final delivery verdict.
