# Dependency order and fast integration

37 required implementation/delivery tasks plus three independent scale tasks. Waves below are dependency levels, **not elapsed-day estimates or staffing promises**. Do not run all ready tasks in one writable checkout.

## First target
Run the unchanged reference viewer while the mission owner/contracts and actual MuJoCo worker develop in parallel. Close SW-13 (one live vertical task) before feature expansion is called progress toward a working harness.

## Task inventory

| ID | Lane | Objective | Dependencies |
|---|---|---|---|
| SW-00 | COORDINATOR | Reconcile scope, protect Homewalk and establish executable development targets | None |
| SW-01 | COORDINATOR | Freeze minimal typed mission and worker contracts with role boundaries | SW-00 |
| SW-02 | VIEWER | Run pinned upstream viewer and freeze a distributable prepared world | SW-00 |
| SW-03 | VIEWER | Port the presentation shell without quest or duplicate physics | SW-01, SW-02 |
| SW-04 | PHYSICS | Create the actual CAD/BOM/connector recipe and frozen goal | SW-01 |
| SW-05 | PHYSICS | Cook the prepared splat environment into a correct MuJoCo scene | SW-01, SW-02 |
| SW-06 | PHYSICS | Implement physical worker models and local motion controllers | SW-01, SW-05 |
| SW-07 | MISSION | Implement durable mission/task owner using canonical history | SW-01 |
| SW-08 | MISSION | Implement capability-aware atomic task/resource reservations | SW-07 |
| SW-09 | COORDINATOR | Add an opt-in MuJoCo execution adapter and bounded public mission API | SW-06, SW-07, SW-08 |
| SW-10 | MISSION | Implement public simulated sensors and a canonical effect-verifier path | SW-06, SW-09 |
| SW-11 | COORDINATOR | Connect live Astra and strict worker tools on the earliest vertical slice | SW-07, SW-09, SW-10 |
| SW-12 | VIEWER | Stream authoritative state to the viewer with reconnect integrity | SW-03, SW-09 |
| SW-13 | COORDINATOR | Close G1 with one live model-commanded physical task | SW-10, SW-11, SW-12 |
| SW-14 | COORDINATOR | Connect CAD interpretation and full construction task graph | SW-04, SW-13 |
| SW-15 | PHYSICS | Add pickup, transport, placement and measured cargo custody | SW-06, SW-09, SW-10 |
| SW-16 | PHYSICS | Implement cooperative lifting and actual assembly latches | SW-04, SW-08, SW-15 |
| SW-17 | MISSION | Implement inspection, rework and independent final CAD evaluator | SW-04, SW-10, SW-16 |
| SW-18 | COORDINATOR | Run the six-worker fleet with specialist contexts and concurrent work | SW-14, SW-15, SW-16, SW-17, SW-25 |
| SW-19 | MISSION | Implement energy accounting and conservative assignment feasibility | SW-08, SW-10 |
| SW-20 | PHYSICS | Implement physically gated docking and charging | SW-15, SW-19 |
| SW-21 | PHYSICS | Implement robot-assisted physical battery exchange | SW-15, SW-19, SW-20, SW-25 |
| SW-22 | PHYSICS | Make wear change actual dynamics and diagnostic observations | SW-06, SW-10 |
| SW-23 | PHYSICS | Implement service module replacement and return-to-service test | SW-08, SW-15, SW-22 |
| SW-24 | MISSION | Implement retirement, quarantine and replacement-worker commissioning | SW-22, SW-23, SW-25 |
| SW-25 | MISSION | Implement durable task handoff and cargo-transfer reconciliation | SW-08, SW-09, SW-15 |
| SW-26 | MISSION | Store failure episodes and applicable recovery strategies in Engram | SW-10, SW-14, SW-25 |
| SW-27 | COORDINATOR | Assemble scoped fresh task context and propagate revocation | SW-07, SW-11, SW-26 |
| SW-28 | COORDINATOR | Replace the live supervisor without its conversation or scratch state | SW-18, SW-27 |
| SW-29 | MISSION | Prove API/database restart and uncertain-command reconciliation | SW-07, SW-09, SW-25 |
| SW-30 | PHYSICS | Checkpoint and restore a coherent whole simulation and mission cut | SW-21, SW-23, SW-29 |
| SW-31 | COORDINATOR | Exercise blockage, service contention and hostile failure paths | SW-18, SW-21, SW-24, SW-28, SW-30 |
| SW-32 | VIEWER | Polish event-driven cockpit, CAD overlay and service choreography | SW-12, SW-17, SW-18, SW-21, SW-24, SW-28 |
| SW-33 | COORDINATOR | Package one-command setup, start, stop, replay and evidence export | SW-13 |
| SW-34 | COORDINATOR | Run the canonical LIVE mission and held-out variants | SW-35 |
| SW-35 | COORDINATOR | Freeze implementation and run full regression/security/compatibility gates | SW-31, SW-32, SW-33 |
| SW-36 | COORDINATOR | Deliver continuous demonstration, reproducible bundle and exact readiness verdict | SW-34 |
| SX-01 | COORDINATOR | Measure a 32-body shared-scene showcase | SW-36 |
| SX-02 | COORDINATOR | Measure 1,000 logical workers independently of physics count | SW-36 |
| SX-03 | PHYSICS | Evaluate a thousand-body physics profile as a separate experiment | SX-01 |

## Dependency waves

**Wave 00:** SW-00
**Wave 01:** SW-01, SW-02
**Wave 02:** SW-03, SW-04, SW-05, SW-07
**Wave 03:** SW-06, SW-08
**Wave 04:** SW-09
**Wave 05:** SW-10, SW-12
**Wave 06:** SW-11, SW-15, SW-19, SW-22
**Wave 07:** SW-13, SW-16, SW-20, SW-23, SW-25
**Wave 08:** SW-14, SW-17, SW-21, SW-24, SW-29, SW-33
**Wave 09:** SW-18, SW-26, SW-30
**Wave 10:** SW-27
**Wave 11:** SW-28
**Wave 12:** SW-31, SW-32
**Wave 13:** SW-35
**Wave 14:** SW-34
**Wave 15:** SW-36
**Wave 16:** SX-01, SX-02
**Wave 17:** SX-03

Full behavioral definitions, owned paths, test commands and completion requirements are in TASKS.jsonl. This is a separate campaign graph, not drop-in input to an existing canonical taskctl. `python3 tools/ready_tasks.py SW-00` reports dependency-ready choices given externally verified completed IDs; it does not validate product completion or mutate any ledger.
