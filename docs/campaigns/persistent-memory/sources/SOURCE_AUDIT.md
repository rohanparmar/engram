# Source audit

Audit date: 5 September 2026. Read-only inspection of the pinned default branches. No repository checkout was executed, no tests were rerun and no unmerged/local work was evaluated.

## Audited heads

- Engram: `86278a18dcb6c4f1537eed77cb47c3c91670dc28`, 22 August 2026, merge #165, “docs: record recorded VLM MVP merge.”
- Homewalk: `fceb11b0879f276d4a7094dfaada74a9c7df1810`, 25 August 2026, merge #46, “Wave 40: ship iPhone guidance and interruption recovery.”

## Source references

| ID | Repository source | What it establishes |
|---|---|---|
| S1 | [Engram README](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/README.md) | Documented MVP chain, recorded perception separation, ownership demo, deterministic two-profile/process-fixture demos and stated limitations. |
| S2 | [Engram agent instructions](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/AGENTS.md) | Source precedence, bounded objectives, tests and approval requirements. |
| S3 | [Homewalk locked decisions](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/HOMEWALK_LOCKED_DECISIONS_v2.0.jsonl) | HWD-001–014: ownership, LingBot role/pin, isolation, no implicit downloads, capture profile, coordinates/time, scene layers and metric qualification. |
| S4 | [Homewalk agent instructions](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/AGENTS.md) | Immutable evidence, model proposals, public bridge, hidden-truth isolation, simulation labeling and task acceptance. |
| S5 | [Engram layout](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/docs/repository-layout.md) | Existing module ownership and generated-code boundaries. |
| S6 | [Hub README](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/services/hub/README.md) | Exact-wire append, model-proposal transaction, local runnable composition, durable evidence catalog and local admission limitations. |
| S7 | [Starter projector](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/crates/engram-state/src/starter.rs) | Inspected first 135 lines: closed starter profile contains only OwnedByV1 and exact projection context. |
| S8 | [Query core](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/crates/engram-query/src/lib.rs) | Inspected first 120 lines: scoped, temporal, entity/predicate-filtered structured queries. |
| S9 | [Execution core](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/crates/engram-execution/src/lib.rs) | Inspected first 155 lines: status/effect distinctions, Step/Recovery/Checkpoint/Postcondition events and canonical run receipts. |
| S10 | [Skill IR](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/crates/engram-skill/src/lib.rs) | Inspected first 140 lines: semantic procedure, failure recovery, embodiment requirements and robot-local skill payload separation. |
| S11 | [Homewalk layout](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/docs/architecture/repository-layout.yaml) | Actual intended package paths and dependency ownership for capture, scene, review, bridge, planner, simulation and evaluator. |
| S12 | [Homewalk ledger](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/HOMEWALK_EXECUTION_LEDGER_v2.0.jsonl) | Inspected rows 59–89: HW04-011/012 and several HW05 tasks DONE; object teaching/review/export TODO; HW05-009/010 TODO despite merged source. |
| S13 | [Capture guidance task](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/docs/tasks/HW05-009/README.md) | Advisory guidance implementation and explicit non-certification/device-accuracy boundary. |
| S14 | [iOS capture README](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/apps/ios-capture/README.md) | Sensor/lifecycle composition and requirements; many modality reports distinguish synthetic/native compilation evidence from real device execution. |
| S15 | [Inspector API README](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/services/inspector-api/README.md) | Local capability scopes, identity review/reversal, database context, separate assessment journal and exact fixture-only adapter configuration. |
| S16 | [Inspector API main](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/services/inspector-api/src/main.rs) | Actual module seams for actions, identity, memory, model proposals, procedure runtime, assessment and evidence. |
| S17 | [Homewalk task index](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/HOMEWALK_TASK_INDEX_v2.0.md) | Canonical task scopes for teaching, ingest, reconstruction, semantics, bridge, simulator, planner and scenarios. Planning scope is not implementation evidence. |
| S18 | [Bridge directory](https://github.com/rohanparmar/Homewalk/tree/fceb11b0879f276d4a7094dfaada74a9c7df1810/services/engram-bridge) | Directory listing at inspected head contains README.md only. |
| S19 | [Planner directory](https://github.com/rohanparmar/Homewalk/tree/fceb11b0879f276d4a7094dfaada74a9c7df1810/python/homewalk_planner) | Directory listing at inspected head contains README.md only. |
| S20 | [Homewalk compatibility policy](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/COMPATIBILITY.md) | Additive/breaking change rules, scene versions, immutable history and migration constraints. |
| S21 | [Teaching marker protocol](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/markers.proto) | Search excerpts verify existing ownership, normal-location and permission marker kinds/payloads. |
| S22 | [Homewalk task runner](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/task_runner.py) | Search excerpt shows product demo plan remains NOT_APPLICABLE. |
| S23 | [Engram database foundation report](https://github.com/rohanparmar/engram/blob/86278a18dcb6c4f1537eed77cb47c3c91670dc28/docs/task-reports/M0-007.md) | Search excerpt documents existing relational tables including procedures, commitments and action outcomes. Do not infer runtime completeness from table presence. |

## Interpretation rules

A README describing a runnable path is documented capability, not a fresh test result. A protocol/schema or directory placeholder is not a working feature. A TODO ledger row is not proof there is no merged implementation. None of these sources establishes the target integrated captured-home demo, physical robot readiness or measured memory advantage.

The file-level task additions in this bundle are proposed design work. They are not represented as existing files, accepted interfaces or executed tests.
