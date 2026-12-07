# Engram — Build Order

This is the simple version.

The full detail lives in [`Engram_Agent_Task_Graph_v1.0.yaml`](Engram_Agent_Task_Graph_v1.0.yaml).

## The product loop

```text
ROBOT SEES SOMETHING
        ↓
ENGRAM RECORDS THE EVENT
        ↓
MODELS PROPOSE CLAIMS
        ↓
VALIDATORS CHECK THEM
        ↓
ENGRAM FORMS A BELIEF
        ↓
A PLANNER ASKS FOR MEMORY
        ↓
CEDAR CHECKS PERMISSION
        ↓
MEMTRUST CHECKS WHETHER THE MEMORY IS SAFE TO USE
        ↓
USE / INSPECT / ASK / IGNORE / ABSTAIN / DENY
        ↓
ROBOT ACTS
        ↓
ENGRAM RECORDS THE OUTCOME
```

## Build it in this order

### 0. Lock the contracts

Build:

- monorepo;
- Protobuf;
- SQL migrations;
- CI;
- golden cross-language event;
- security and compatibility checks.

**Do not build AI first.**

Done when Rust, Python, C++, and TypeScript agree on one event.

### 1. Record history

Build:

- edge event ledger;
- site event ledger;
- content hashes and signatures;
- MCAP evidence links;
- replay;
- event timeline.

Done when a crash, restart, or duplicate upload cannot lose or duplicate an acknowledged event.

### 2. Turn history into memory

Build:

- entities;
- claims;
- claim lineage;
- world time;
- record time;
- deterministic validators;
- current beliefs;
- correction;
- historical queries.

Done when Engram can say:

```text
Alice owned this before.
Bob owns it now.
The robot learned that later.
Here is the evidence.
```

### 3. Connect a real robot

Build:

- `engramd`;
- offline queue;
- gRPC sync;
- mTLS identity;
- robot manifest;
- ROS 2 adapter;
- generic adapter;
- degraded modes.

Done when the robot works offline and syncs later with no loss or last-write-wins corruption.

### 4. Add cheap VLM workers

Build:

- model manifests;
- model gateway;
- capability routing;
- strict structured outputs;
- keyframe selection;
- one Kimi/Qwen/DeepSeek-compatible proposer;
- prompt and model provenance.

Done when models can be swapped without changing Engram's core schemas.

Remember:

> The VLM proposes. It does not write truth.

### 5. Build the epistemic runtime

Build:

- validator SDK;
- validator DAG;
- integrity checks;
- sensor-quality checks;
- identity;
- geometry;
- time;
- contradiction;
- source trust;
- scope;
- evidence dependency;
- adjudication.

Done when every actionable belief has a full, versioned evidence trail.

### 6. Give memory to any planner

Build:

- scoped query;
- structured retrieval;
- time and spatial retrieval;
- graph expansion;
- text and vector candidate retrieval;
- snapshot hashes;
- structured compiler;
- grounded-text compiler;
- behavior-tree and PDDL views;
- consumer manifests.

Done when the same memory works as JSON, text, and a behavior-tree blackboard without losing uncertainty.

### 7. Separate truth from permission

Build:

- Cedar schema;
- policy bundles;
- authority grants;
- authority epochs;
- commit-time reauthorization;
- policy Inspector.

Done when an old permission can remain historically true while the current physical action is denied.

### 8. Add MemTrust

Build:

- honest baselines;
- survival priors;
- current-validity model;
- inspection/asking/fallback models;
- calibration;
- risk profiles;
- utility routing;
- risk-controlled USE;
- decision service;
- edge ONNX inference;
- corruption tests;
- shadow mode.

Done when governed memory beats adaptive no-memory and all decisions are replayable.

### 9. Make validation agentic

Build:

- verification options;
- value-of-information planner;
- Temporal workflows;
- robot inspection;
- human clarification;
- external-system queries;
- cancellation and compensation;
- task resumption.

Done when Engram can actively find out instead of merely saying “uncertain.”

### 10. Transfer procedures between robots

Build:

- Skill IR;
- procedure versions;
- compatibility checks;
- BehaviorTree.CPP compilation;
- ROS skill binding;
- checkpoints;
- failure recovery;
- conservative procedure induction;
- VLA adapter interface.

Done when Robot B can reuse Robot A's procedure without inheriting unsafe motor assumptions.

### 11. Build the flagship demo

Show:

- Robot A learns a site;
- facts change while it is absent;
- Robot B has a different body;
- stable facts transfer;
- uncertain physical facts are inspected;
- personal facts are asked;
- permissions are refreshed;
- incompatible trajectories are rejected;
- unfinished work is completed.

Compare:

1. no memory;
2. text summary;
3. vector retrieval;
4. Engram.

### 12. Make GitHub love it

Ship:

- EMP v1;
- one-command recorded demo;
- plugin templates;
- MemoryGym;
- docs;
- signed releases;
- SBOM;
- Compose and Helm;
- external contributor test;
- transparent benchmark report.

### 13. Turn it into a site product

Add:

- SSO;
- consent;
- privacy scopes;
- retention and deletion;
- HA and disaster recovery;
- managed signed updates;
- OEM certification;
- incident export;
- design-partner deployment playbook.

### 14. Build the world-memory model

Train:

- entity continuity;
- event understanding;
- temporal evidence graphs;
- state consolidation;
- stale-memory detection;
- contradiction;
- outcome attribution;
- active verification;
- procedure induction;
- VLA memory adapters;
- cheap distilled edge models.

The learned model gets better.

The symbolic ledger stays canonical.

## Never break these rules

```text
NO MODEL WRITES TRUTH DIRECTLY.
NO DESTRUCTIVE HISTORY REWRITE.
NO LAST-WRITE-WINS TRUTH.
NO RETRIEVAL-TO-ACTION BYPASS.
NO LEARNED OVERRIDE OF POLICY.
NO PROTECTED ACTION WITHOUT CURRENT AUTHORITY.
NO FAKE INDEPENDENT EVIDENCE.
NO CLOUD REQUIREMENT ON THE ACTION HOT PATH.
NO UNIVERSAL CLAIM FOR BODY-SPECIFIC MOTOR DATA.
NO CONSEQUENTAL DECISION WITHOUT REPLAY.
```
