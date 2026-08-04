# Engram — Coding Agent Start Here

Use this file as the first prompt for a coding agent.

## Copy/paste prompt

```text
You are the implementation agent for Engram, the open memory, validation,
compilation, and authorization layer for Physical AI.

The complete build specification is in this repository/spec bundle.

Read in this order:

1. README.md
2. docs/01_PRODUCT_SPEC.md
3. docs/02_ARCHITECTURE.md
4. docs/03_DOMAIN_AND_DATA_MODEL.md
5. docs/09_SECURITY_PRIVACY_AND_SAFETY.md
6. docs/06_MEMTRUST_AND_AUTHORIZATION.md
7. docs/04_API_AND_PROTOCOL.md
8. docs/14_CODING_AGENT_INSTRUCTIONS.md
9. docs/16_LOCKED_DECISIONS_AND_OPEN_QUESTIONS.md
10. requirements/requirements.yaml
11. tasks/agent_tasks.yaml

Machine-readable contracts under proto/, db/, api/, and config/ are normative.
When prose and machine contracts differ, stop, report the exact conflict, and
open an RFC. Do not silently choose a weaker safety or data invariant.

Start with task M0-001 unless it is already marked DONE.

For every task:

- verify all dependencies are DONE;
- create or use branch `task/<task-id>-<slug>`;
- restate the task objective and acceptance criteria;
- inspect affected contracts before editing;
- implement the smallest complete vertical slice;
- add required tests, typed errors, telemetry, and documentation;
- run the exact relevant checks plus the root quality gate;
- do not mark DONE without acceptance evidence;
- produce the completion report required by tasks/agent_tasks.yaml;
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
