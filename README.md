# Engram

> **One memory. Any robot. Every belief traceable.**

Engram is the open memory, validation, compilation, and authorization layer for
Physical AI. It is designed to preserve evidence and history, form defeasible
beliefs, compile scoped memory for different planners, and keep permission
separate from truth.

The repository is being implemented milestone by milestone from the versioned
specification bundle. The current foundation contains the cross-language
workspace and developer command surface; it does not yet claim product runtime
behavior.

## Local development

Engram is built and run locally. There is no required hosted service or paid
model.

```bash
just doctor
just bootstrap
just fmt
just lint
just test
```

`just doctor` is intentionally safe to run before the toolchain is installed:
it lists the foundation tools currently checked by the repository and gives a
local installation hint for each missing tool. `just bootstrap` is strict and
stops until the required tools are present.

## Source specification

- [`Engram_Product_Spec_v1.0.md`](Engram_Product_Spec_v1.0.md) — complete
  product and engineering specification.
- [`Engram_Requirements_v1.0.yaml`](Engram_Requirements_v1.0.yaml) — 57
  traceable v1.0 requirements.
- [`Engram_Agent_Task_Graph_v1.0.yaml`](Engram_Agent_Task_Graph_v1.0.yaml) —
  dependency-ordered implementation tasks and acceptance gates.
- [`Engram_Build_Order.md`](Engram_Build_Order.md) — milestone overview.
- [`docs/engineering-ledger.md`](docs/engineering-ledger.md) — durable record
  of task completion, evidence, decisions, edge cases, and future work.

## Repository map

The workspace has explicit boundaries for Rust, Python, C++, TypeScript,
services, adapters, contracts, generated code, tests, examples, deployment, and
documentation. See [`docs/repository-layout.md`](docs/repository-layout.md).

## Core invariants

- Models propose claims; they never write truth.
- Events and historical claims are append-only.
- Current beliefs are rebuildable projections.
- World-valid time and record time are distinct.
- Conflicts are preserved; last write does not become truth automatically.
- Retrieval does not authorize action.
- Deterministic policy and current authority run before MemTrust.
- Protected physical effects are reauthorized at commit time.
- Every consequential decision is replayable.

## Status

Task progress is authoritative in the task graph and its linked completion
reports. A task is marked `DONE` only after its acceptance evidence is recorded
and the branch has passed the root quality gate.
