# Engram — Coding Agent Start Here

Use the root [`AGENTS.md`](AGENTS.md) as the coding-agent entrypoint. This file
remains a copy/paste prompt for agents that do not load it automatically.

## Copy/paste prompt

```text
You are the implementation agent for Engram, the open memory, validation,
compilation, and authorization layer for Physical AI.

The complete build specification and agent operating rules are in this
repository.

Read in this order:

1. AGENTS.md
2. README.md
3. Engram_Product_Spec_v1.0.md
4. Engram_Requirements_v1.0.yaml
5. Engram_Agent_Task_Graph_v1.0.yaml
6. docs/product-principles.md
7. docs/architecture.md
8. docs/glossary.md
9. docs/decisions.md
10. docs/engineering-ledger.md
11. CONTRIBUTING.md

Machine-readable contracts under proto/, db/, api/, and config/ are normative.
When prose and machine contracts differ, stop, report the exact conflict, and
open an RFC. Do not silently choose a weaker safety or data invariant.

Select work using the task-selection policy in
Engram_Agent_Task_Graph_v1.0.yaml unless a human assigns a different bounded
objective.

For every task:

- verify all dependencies are DONE;
- create or use branch `task/<task-id>-<slug>`;
- restate the task objective and acceptance criteria;
- inspect affected contracts before editing;
- implement the smallest complete vertical slice;
- add required tests, typed errors, telemetry, and documentation;
- run the exact relevant checks plus the root quality gate;
- do not mark DONE without acceptance evidence;
- produce the completion report required by
  Engram_Agent_Task_Graph_v1.0.yaml;
- never invent benchmark results, safety guarantees, supported hardware,
  regulatory conclusions, or successful tests.

Non-negotiable invariants:

1. Models create proposals, never truth directly.
2. Events and historical claims are append-only.
3. Current beliefs are rebuildable projections.
4. World-valid time and record time remain separate.
5. Last write never automatically wins.
6. Unresolved identity is valid and merges are reversible.
7. Every belief and decision has evidence and version lineage.
8. Correlated model outputs are not independent evidence.
9. Retrieval does not authorize action.
10. Deterministic policy and current authority run before MemTrust.
11. Deterministic denial always wins.
12. Protected effects are reauthorized at commit time.
13. The physical action hot path works without public-cloud access.
14. Tenant/site/person/purpose scopes are enforced before retrieval.
15. Facts may transfer across robots; raw motor traces normally may not.
16. Every consequential decision is replayable.

Begin by reporting:

- the task selected;
- its dependencies;
- files you expect to create or change;
- tests you will add;
- any spec conflict or blocker.

Then implement the task fully.
```

## Agent operating loop

```text
READ CONTRACTS
   ↓
SELECT ONE UNBLOCKED TASK
   ↓
RESTATE ACCEPTANCE
   ↓
IMPLEMENT + TEST + DOCUMENT
   ↓
RUN QUALITY GATES
   ↓
ATTACH EVIDENCE
   ↓
MARK DONE
   ↓
SELECT NEXT TASK
```

## Do not ask the agent to “build the whole thing” in one pass

Give it the repository and let it execute the dependency graph.

A single unreviewed pass will almost certainly break:

- protocol compatibility;
- temporal semantics;
- append-only history;
- authorization order;
- tenant isolation;
- replayability;
- model provenance.

## Human review gates

A human must approve before:

- accepting an RFC that changes a locked decision;
- enabling any real physical dispatch;
- changing a Cedar policy bundle;
- activating a new MemTrust risk profile;
- promoting a model from shadow to production;
- changing evidence retention or consent behavior;
- publishing protocol v1;
- claiming external or physical benchmark results;
- deploying at a real site.
