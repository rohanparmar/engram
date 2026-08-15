# Engram — Complete Product and Engineering Specification

**Version:** 1.0  
**Date:** 4 August 2026  
**Company:** The General Robotics Company  
**Purpose:** Complete build contract for a coding agent and engineering team.

> **Engram is the open memory, validation, compilation, and authorization layer for Physical AI.**

This file is the single-context version of the modular specification. Machine-readable contracts remain normative in `proto/`, `db/`, `api/`, `config/`, `requirements/`, and `tasks/`.

---

<!-- BEGIN README.md -->

## Engram — Build-Ready Product Specification

**Version:** 1.0  
**Date:** 4 August 2026  
**Product:** Engram  
**Company:** The General Robotics Company  
**Purpose:** Give a coding agent enough product, architecture, API, data, security, testing, and delivery detail to build Engram in a controlled sequence.

### What Engram is

> **Engram is the open memory, validation, and authorization layer for Physical AI.**

Engram gives robots a shared memory that survives time, model changes, and robot replacements.

It records:

- what happened;
- what evidence exists;
- what the system currently believes;
- what is uncertain or stale;
- what a robot is allowed to do;
- what happened after the robot acted.

The core flow is:

```text
SENSORS
  → EVENTS
  → CLAIMS
  → VALIDATORS
  → BELIEFS
  → MEMTRUST
  → ACTION
  → OUTCOME
  → NEW MEMORY
```

### How to use this bundle

A coding agent should read the files in this order:

1. [`docs/01_PRODUCT_SPEC.md`](docs/01_PRODUCT_SPEC.md)
2. [`docs/02_ARCHITECTURE.md`](docs/02_ARCHITECTURE.md)
3. [`docs/03_DOMAIN_AND_DATA_MODEL.md`](docs/03_DOMAIN_AND_DATA_MODEL.md)
4. [`docs/04_API_AND_PROTOCOL.md`](docs/04_API_AND_PROTOCOL.md)
5. [`docs/05_AGENTIC_VALIDATION.md`](docs/05_AGENTIC_VALIDATION.md)
6. [`docs/06_MEMTRUST_AND_AUTHORIZATION.md`](docs/06_MEMTRUST_AND_AUTHORIZATION.md)
7. [`docs/07_MEMORY_COMPILER_AND_SKILL_IR.md`](docs/07_MEMORY_COMPILER_AND_SKILL_IR.md)
8. [`docs/08_UI_CLI_AND_DEVEX.md`](docs/08_UI_CLI_AND_DEVEX.md)
9. [`docs/09_SECURITY_PRIVACY_AND_SAFETY.md`](docs/09_SECURITY_PRIVACY_AND_SAFETY.md)
10. [`docs/10_DEPLOYMENT_OPERATIONS_AND_SLOS.md`](docs/10_DEPLOYMENT_OPERATIONS_AND_SLOS.md)
11. [`docs/11_TESTING_BENCHMARKS_AND_ACCEPTANCE.md`](docs/11_TESTING_BENCHMARKS_AND_ACCEPTANCE.md)
12. [`docs/12_ROADMAP_AND_DELIVERY.md`](docs/12_ROADMAP_AND_DELIVERY.md)
13. [`docs/13_OPEN_SOURCE_LAUNCH.md`](docs/13_OPEN_SOURCE_LAUNCH.md)
14. [`docs/14_CODING_AGENT_INSTRUCTIONS.md`](docs/14_CODING_AGENT_INSTRUCTIONS.md)
15. [`docs/15_REFERENCE_REPOSITORIES.md`](docs/15_REFERENCE_REPOSITORIES.md)
16. [`docs/16_LOCKED_DECISIONS_AND_OPEN_QUESTIONS.md`](docs/16_LOCKED_DECISIONS_AND_OPEN_QUESTIONS.md)
17. [`docs/17_REQUIREMENTS_TRACEABILITY.md`](docs/17_REQUIREMENTS_TRACEABILITY.md)
18. [`CODING_AGENT_START_HERE.md`](CODING_AGENT_START_HERE.md)
19. [`tasks/agent_tasks.yaml`](tasks/agent_tasks.yaml)

For a single-file context window, use [`MASTER_SPEC.md`](MASTER_SPEC.md). It concatenates the human-readable specification.

For the simple execution sequence, use [`BUILD_ORDER.md`](BUILD_ORDER.md).

### Machine-readable contracts

- `proto/` — draft Protobuf contracts.
- `db/schema.sql` — PostgreSQL reference schema.
- `api/openapi.yaml` — administrative and Inspector HTTP API.
- `config/` — example runtime, robot, model, validator, and risk profiles.
- `requirements/requirements.yaml` — functional and non-functional requirements mapped to tasks and tests.
- `tasks/agent_tasks.yaml` — 172 dependency-ordered implementation tasks.
- `diagrams/` — Mermaid diagrams.
- `SOURCES.md` — primary technology and repository sources.

### Non-negotiable rules

1. **A model never writes truth directly.**
2. **Events are immutable.**
3. **Old claims are never destructively overwritten.**
4. **Last write never automatically wins.**
5. **Every belief points to evidence.**
6. **Every validator is versioned.**
7. **Five models reading one image are not five independent sources.**
8. **Truth is separate from authorization.**
9. **A deterministic denial beats probabilistic confidence.**
10. **The physical-action hot path works without public-cloud access.**
11. **Facts may transfer across robots. Raw motor traces usually may not.**
12. **Every consequential decision is replayable and explainable.**

### Delivery strategy

Build Engram as vertical slices.

Do not begin with a giant VLM system.

The first complete slice is:

```text
MCAP replay
  → immutable event
  → candidate claim
  → deterministic validator
  → current belief
  → query
  → authorization decision
  → Inspector explanation
```

Then add live robots, cheap VLM proposers, deep validation, MemTrust, cross-robot memory, and Skill IR.

### Definition of success

The flagship launch demo must show:

- Robot A learns a site.
- Some facts later change.
- Robot B is a different embodiment.
- Robot B inherits stable facts.
- Robot B inspects uncertain physical facts.
- Robot B asks about personal facts.
- Robot B reauthorizes protected actions.
- Robot B rejects incompatible motor traces.
- Robot B completes an unfinished task.
- Every decision is traceable to evidence.

### Technology baseline

The specification assumes:

- ROS 2 Lyrical Luth for the primary ROS adapter;
- Protobuf and gRPC for the canonical protocol;
- Rust for the edge kernel;
- C++ for ROS integration;
- Python for model and benchmark work;
- TypeScript/Next.js for the Inspector;
- SQLite at the edge;
- PostgreSQL/PostGIS/pgvector at the site;
- MCAP for raw robot evidence;
- NATS JetStream for site event transport;
- Temporal for durable, long-running verification workflows;
- Cedar for deterministic authorization;
- ONNX Runtime for compact edge models;
- vLLM-compatible model serving for site VLMs;
- LeRobotDataset v3 for training-data export;
- Rerun for synchronized physical evidence visualization.

Exact dependency versions must be pinned by digest or lockfile during implementation. Public protocol compatibility matters more than internal library choice.

### Scope warning

This specification is intentionally large.

A coding agent should not implement every component in one unreviewed pass. It should follow `tasks/agent_tasks.yaml`, pass each milestone gate, and preserve the protocol and safety invariants above.

<!-- END README.md -->

---

<!-- BEGIN CODING_AGENT_START_HERE.md -->

## Engram — Coding Agent Start Here

Use this file as the first prompt for a coding agent.

### Copy/paste prompt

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

### Agent operating loop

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

### Do not ask the agent to “build the whole thing” in one pass

Give it the repository and let it execute the dependency graph.

A single unreviewed pass will almost certainly break:

- protocol compatibility;
- temporal semantics;
- append-only history;
- authorization order;
- tenant isolation;
- replayability;
- model provenance.

### Human review gates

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

<!-- END CODING_AGENT_START_HERE.md -->

---

<!-- BEGIN BUILD_ORDER.md -->

## Engram — Build Order

This is the simple version.

The full detail lives in `tasks/agent_tasks.yaml`.

### The product loop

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

### Build it in this order

#### 0. Lock the contracts

Build:

- monorepo;
- Protobuf;
- SQL migrations;
- CI;
- golden cross-language event;
- security and compatibility checks.

**Do not build AI first.**

Done when Rust, Python, C++, and TypeScript agree on one event.

#### 1. Record history

Build:

- edge event ledger;
- site event ledger;
- content hashes and signatures;
- MCAP evidence links;
- replay;
- event timeline.

Done when a crash, restart, or duplicate upload cannot lose or duplicate an acknowledged event.

#### 2. Turn history into memory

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

#### 3. Connect a real robot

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

#### 4. Add cheap VLM workers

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

#### 5. Build the epistemic runtime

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

#### 6. Give memory to any planner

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

#### 7. Separate truth from permission

Build:

- Cedar schema;
- policy bundles;
- authority grants;
- authority epochs;
- commit-time reauthorization;
- policy Inspector.

Done when an old permission can remain historically true while the current physical action is denied.

#### 8. Add MemTrust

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

#### 9. Make validation agentic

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

#### 10. Transfer procedures between robots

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

#### 11. Build the flagship demo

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

#### 12. Make GitHub love it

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

#### 13. Turn it into a site product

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

#### 14. Build the world-memory model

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

### Never break these rules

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

<!-- END BUILD_ORDER.md -->

---

<!-- BEGIN docs/01_PRODUCT_SPEC.md -->

## 01 — Product Specification

### 1. Product statement

**Engram is the open memory, validation, and authorization layer for Physical AI.**

It gives any robot a persistent, evidence-grounded memory of the physical world.

It also decides when that memory is safe to use.

Engram is not:

- a vector database;
- a chatbot memory tool;
- a full robot operating system;
- a replacement for motion planning;
- a replacement for certified hardware safety;
- a single VLM;
- a cloud-only service.

Engram sits between robot perception and robot planning.

```text
Perception / people / external systems
                  ↓
                Engram
                  ↓
Planner / VLA / behavior tree / operator
                  ↓
Robot execution
```

### 2. Product promise

Engram must make five promises.

#### Promise 1 — Memory survives the robot

A site owns the memory.

A robot may be repaired, replaced, upgraded, or swapped for a different manufacturer.

The site should not have to relearn:

- people;
- object identities;
- places;
- ownership;
- preferences;
- procedures;
- permissions;
- unfinished work;
- prior failures.

#### Promise 2 — Every belief has lineage

Engram must answer:

- What does the system believe?
- Why does it believe it?
- Which evidence supports it?
- Which evidence contradicts it?
- When was it true?
- When did Engram learn it?
- Which model and validator versions were used?
- Which action depended on it?

#### Promise 3 — Memory is defeasible

Old facts can become stale.

Conflicting facts can coexist.

Engram must not erase history just because a newer claim appears.

#### Promise 4 — Retrieval is not authorization

A robot retrieving a memory does not mean the robot may act on it.

Every consequential action must pass:

1. hardware and emergency safety;
2. deterministic policy;
3. current authority;
4. memory-validity and risk control;
5. planner selection.

#### Promise 5 — Any model and any robot can plug in

Engram keeps one canonical memory.

It compiles that memory into the form required by:

- an LLM planner;
- a VLA;
- a behavior tree;
- a classical symbolic planner;
- a navigation stack;
- a human operator.

### 3. Target users

#### 3.1 Robot platform engineer

Needs:

- a stable SDK;
- a clean robot adapter contract;
- offline operation;
- low latency;
- explicit failure modes;
- no forced cloud or model dependency.

#### 3.2 Embodied-AI researcher

Needs:

- replayable datasets;
- benchmark adapters;
- model plugins;
- measurable memory quality;
- access to event, claim, belief, and outcome data.

#### 3.3 Fleet or site operator

Needs:

- one shared memory across robots;
- audit trails;
- corrections;
- permissions;
- incident replay;
- model and policy control.

#### 3.4 End user

Needs:

- understandable memory;
- consent and privacy controls;
- correction and deletion;
- predictable robot behavior;
- low interruption burden.

#### 3.5 Robot OEM

Needs:

- a neutral protocol;
- a capability manifest;
- certified adapters;
- no requirement to reveal proprietary controllers;
- portable semantic and procedural memory.

#### 3.6 Open-source contributor

Needs:

- one-command setup;
- clear RFCs;
- small plugin contracts;
- good examples;
- deterministic tests;
- visible benchmark impact.

### 4. Primary use cases

### UC-001 — Persistent object location

A robot remembers where an object was last observed.

When asked to retrieve it, Engram decides whether to:

- trust the location;
- inspect the location;
- search alternative locations;
- ask a person;
- abstain.

### UC-002 — Ownership and personal objects

Engram remembers which person owns a specific object instance.

It preserves transfers and conflicts.

The robot does not treat visual similarity as ownership.

### UC-003 — Preferences and routines

Engram learns user-specific preferences and repeated routines.

It tracks drift.

It does not apply an old preference forever without validation.

### UC-004 — Permission and restricted space

A robot remembers a prior permission.

Before acting, Engram checks whether the permission:

- is still current;
- applies to this action;
- applies to this robot;
- applies to this user;
- has expired or been revoked.

### UC-005 — Procedure reuse

Robot A completes a task.

Engram stores:

- semantic procedure;
- preconditions;
- intended effects;
- checkpoints;
- failures;
- evidence;
- embodiment constraints.

Robot B reuses the procedure through its own skills.

### UC-006 — Unfinished work and commitments

Robot A begins a task and stops.

Robot B later understands:

- what was requested;
- what has been completed;
- what remains;
- who requested it;
- whether it is still relevant.

### UC-007 — Cross-robot handoff

Two different robots share one site memory.

They share facts and procedures.

They do not blindly share low-level controller state.

### UC-008 — Action-outcome learning

Engram records:

- proposed action;
- predicted effect;
- execution trace;
- observed effect;
- success or failure;
- correction.

Later robots avoid repeated failure.

### UC-009 — Human correction

A user says:

> “That mug belongs to Saurab, not Rohan.”

Engram creates a correction event.

It does not silently edit the old record.

The old claim is preserved and superseded.

### UC-010 — Physical verification

When uncertain, Engram may ask a robot to:

- move to a new viewpoint;
- inspect a container;
- scan a label;
- use RFID;
- ask another robot;
- ask an authorized person;
- run a safe physical test.

### UC-011 — Historical audit

An operator reconstructs exactly why a robot acted at a past time.

The replay uses the event, policy, model, and belief versions available at that time.

### UC-012 — Training-data export

Engram exports selected episodes into LeRobot-compatible training data containing:

- observations;
- actions;
- memories retrieved;
- memories used;
- validation decisions;
- outcomes;
- corrections.

### 5. Product goals

#### G-001 — Neutral memory substrate

Engram must work with multiple robots, models, and planners.

#### G-002 — Evidence-first state

Every actionable belief must have traceable evidence.

#### G-003 — Cross-embodiment continuity

Semantic knowledge must survive robot replacement.

#### G-004 — Action-aware memory

Memory quality must be measured through physical decisions and outcomes, not only retrieval accuracy.

#### G-005 — Local-first operation

Critical query, policy, and authorization paths must work without public-cloud access.

#### G-006 — Open-source adoption

A developer must be able to run a useful demo without owning a robot or paying for a model API.

#### G-007 — Measurable risk

Engram must report harmful false trust by relation and risk group.

#### G-008 — Replayability

Every belief and decision must be reconstructable.

### 6. Non-goals

#### NG-001 — Low-level motor control

Engram does not replace:

- joint control;
- grasp control;
- localization;
- collision avoidance;
- emergency stop;
- certified safety PLCs.

#### NG-002 — Full planner ownership

Engram does not require developers to replace their planner, VLA, or behavior tree.

#### NG-003 — Universal ontology on day one

Engram ships a small core ontology.

Industry-specific predicates use namespaces.

#### NG-004 — Permanent raw-video retention

Engram keeps high-value evidence, not unlimited surveillance exhaust.

#### NG-005 — VLM as truth engine

A VLM proposes claims.

It does not materialize beliefs or authorize actions by itself.

#### NG-006 — Perfect global consistency

Offline robots may temporarily hold different beliefs.

Engram preserves events and resolves state after synchronization.

#### NG-007 — Safety certification through software claims

Engram can support safer decisions.

It does not by itself certify a robot for regulated operation.

### 7. Product principles

#### P-001 — Evidence before interpretation

Store raw or referenced evidence before derived claims.

#### P-002 — History before convenience

Never destroy old facts to make current-state queries easier.

#### P-003 — Structured core, flexible edge

Use typed core schemas.

Allow namespaced extensions.

#### P-004 — Fast path is deterministic and compact

Do not put a giant VLM in the authorization hot path.

#### P-005 — Uncertainty is a first-class state

Use `UNKNOWN`, `DISPUTED`, and `STALE` rather than forcing a false answer.

#### P-006 — Physical verification beats more language reasoning when cheaper

If opening a cabinet safely resolves a location question, do that instead of calling five models.

#### P-007 — Independence matters

Agreement from dependent evidence must not be counted as independent corroboration.

#### P-008 — Open protocol, competitive intelligence

The schema and runtime should be open.

The best validation and outcome models become the intelligence moat.

### 8. Product surfaces

Engram ships four main surfaces.

#### 8.1 Engram Edge

A robot-local daemon.

Responsibilities:

- event capture;
- local ledger;
- working memory;
- offline outbox;
- local query cache;
- local policy;
- compact MemTrust inference;
- memory compilation;
- sync.

#### 8.2 Engram Hub

A site-owned memory system.

Responsibilities:

- canonical event ledger;
- evidence catalog;
- identity graph;
- bitemporal claims;
- current belief projections;
- deep validation;
- procedures;
- permissions;
- commitments;
- model serving;
- fleet synchronization.

#### 8.3 Engram Inspector

A human interface.

Responsibilities:

- timeline;
- world view;
- entity history;
- evidence playback;
- belief explanation;
- contradiction review;
- corrections;
- permission management;
- decision replay;
- benchmark dashboard.

#### 8.4 Engram Cloud

Optional control plane.

Responsibilities:

- model and policy registry;
- deployment management;
- de-identified fleet learning;
- enterprise tenancy;
- release and adapter certification;
- support telemetry.

The cloud is not required for local action authorization.

### 9. Release scope

### Developer Preview

Includes:

- MCAP replay;
- immutable events;
- evidence references;
- candidate claims;
- deterministic validators;
- current beliefs;
- query API;
- Inspector timeline;
- one-command demo.

### Alpha

Adds:

- live ROS 2 adapter;
- generic gRPC robot adapter;
- first cheap VLM proposer;
- validator DAG;
- human correction;
- MemTrust baseline;
- local offline operation.

### Beta

Adds:

- multi-robot synchronization;
- entity continuity;
- active verification;
- Cedar policy;
- permissions;
- Skill IR;
- cross-robot demo;
- benchmark suite.

### Version 1.0

Requires:

- stable EMP v1 protocol;
- deterministic replay;
- two-robot cross-embodiment demo;
- documented security model;
- full Inspector;
- plugin SDK;
- model freedom;
- risk reporting;
- conformance tests;
- production deployment guide.

### Version 2.0

Targets:

- embodied memory foundation model;
- VLA memory-token adapters;
- federated fleet learning;
- industry policy packs;
- broader physical validation;
- large-scale procedure induction.

### 10. Functional requirement index

| ID | Requirement | Priority |
|---|---|---|
| FR-EVT-001 | Append immutable events with client-generated identifiers | P0 |
| FR-EVT-002 | Link events to raw evidence and causal parents | P0 |
| FR-EVT-003 | Support deterministic event replay | P0 |
| FR-CLM-001 | Store candidate claims separately from beliefs | P0 |
| FR-CLM-002 | Store world-valid time and record time | P0 |
| FR-CLM-003 | Preserve superseded and contradicted claims | P0 |
| FR-ID-001 | Maintain persistent entity identities | P0 |
| FR-ID-002 | Support unresolved identity hypotheses | P0 |
| FR-ID-003 | Support reversible merges and splits | P1 |
| FR-VAL-001 | Run typed validator DAGs | P0 |
| FR-VAL-002 | Track evidence dependencies | P0 |
| FR-VAL-003 | Version validator code, models, prompts, and calibration | P0 |
| FR-VAL-004 | Propose active verification actions | P1 |
| FR-BLF-001 | Materialize current beliefs from claims and verdicts | P0 |
| FR-BLF-002 | Rebuild beliefs from immutable history | P0 |
| FR-QRY-001 | Query by entity, time, space, task, scope, and text | P0 |
| FR-QRY-002 | Return evidence and uncertainty with every result | P0 |
| FR-AUT-001 | Evaluate deterministic policy before MemTrust | P0 |
| FR-AUT-002 | Return USE, INSPECT, ASK, IGNORE, ABSTAIN, or DENY | P0 |
| FR-AUT-003 | Reauthorize protected effects at commit time | P0 |
| FR-AUT-004 | Store decision inputs and versions | P0 |
| FR-OUT-001 | Record action outcomes and postcondition evidence | P0 |
| FR-ROB-001 | Register robot capability manifests | P0 |
| FR-ROB-002 | Support ROS 2 and generic gRPC adapters | P0 |
| FR-SYN-001 | Sync offline events idempotently | P0 |
| FR-SYN-002 | Preserve conflicts rather than last-write-wins | P0 |
| FR-CMP-001 | Compile memory into structured, text, and behavior-tree views | P0 |
| FR-CMP-002 | Add PDDL and VLA-token views | P1 |
| FR-SKL-001 | Store portable procedures as Skill IR | P1 |
| FR-UI-001 | Explain beliefs and decisions in Inspector | P0 |
| FR-UI-002 | Allow authorized correction and deletion | P0 |
| FR-CLI-001 | Provide init, demo, ingest, query, explain, replay, and bench commands | P0 |
| FR-SEC-001 | Enforce tenant/site/user scopes | P0 |
| FR-SEC-002 | Encrypt traffic and stored sensitive evidence | P0 |
| FR-SEC-003 | Produce complete audit logs | P0 |
| FR-EXP-001 | Export memory-annotated LeRobot datasets | P1 |
| FR-BEN-001 | Benchmark identity, staleness, validation, risk, and transfer | P0 |

### 11. Success metrics

#### Developer adoption

- Time to run demo: under 10 minutes on a supported machine.
- Time to create a validator plugin: under 30 minutes using the template.
- Time to add a basic robot adapter: under one engineering day after sensor/action mappings are known.

#### Memory quality

- Current-state accuracy by relation.
- Identity continuity accuracy.
- Calibration error.
- Stale-memory detection.
- Correction propagation time.
- Evidence coverage.

#### Decision quality

- Task success.
- Harmful false-trust rate.
- Human interruption count.
- Inspection cost.
- Abstention rate.
- First-error-after-drift.
- Utility over adaptive no-memory.

#### System quality

- Event durability.
- Replay determinism.
- Sync correctness.
- Query latency.
- Authorization latency.
- Offline availability.
- Recovery time.

#### Open-source quality

- Passing conformance suite.
- Clear issue templates.
- Reproducible benchmark.
- Supported plugin examples.
- Stable protocol versioning.

### 12. Flagship narrative

Engram should be easy to explain in one minute.

```text
Robot A learned the site.
Robot A was replaced.
The world changed while it was gone.
Robot B inherited the memory.
It trusted stable facts.
It inspected uncertain physical facts.
It asked about personal facts.
It reauthorized protected actions.
It rejected incompatible motor traces.
It completed the unfinished task.
Every decision was traceable.
```

That is the product.

<!-- END docs/01_PRODUCT_SPEC.md -->

---

<!-- BEGIN docs/02_ARCHITECTURE.md -->

## 02 — Architecture

### 1. Architecture in one picture

```text
┌────────────────────────────────────────────────────────────────────┐
│ ROBOTS, HUMANS, SIMULATORS, EXTERNAL SYSTEMS                       │
│ ROS 2 · LeRobot · OEM APIs · mobile/web · inventory · access ctrl │
└──────────────────────────────┬─────────────────────────────────────┘
                               │ observations, reports, actions
                               ▼
┌────────────────────────────────────────────────────────────────────┐
│ ENGRAM EDGE — engramd                                               │
│                                                                    │
│ Local event ledger      Working memory       Offline outbox        │
│ Evidence ring buffer    Policy runtime       MemTrust runtime      │
│ Query cache             Memory compiler      Robot manifest        │
│ Adapter bridge          Health/degraded mode Sync client           │
└──────────────────────────────┬─────────────────────────────────────┘
                               │ Protobuf/gRPC + mTLS
                               ▼
┌────────────────────────────────────────────────────────────────────┐
│ ENGRAM HUB                                                         │
│                                                                    │
│ Sync gateway            Event ledger           Evidence catalog    │
│ Projection engine       Entity identity         Claim engine       │
│ Belief engine           Query service           Procedure store     │
│ Permission service      Model gateway           Inspector API       │
│ NATS JetStream          PostgreSQL              S3-compatible store │
└──────────────────────────────┬─────────────────────────────────────┘
                               │ candidate claims / verification jobs
                               ▼
┌────────────────────────────────────────────────────────────────────┐
│ EPISTEMIC RUNTIME                                                   │
│                                                                    │
│ Integrity      Sensor quality      Identity       Geometry          │
│ Temporal       Contradictions      Source trust   Scope             │
│ Physics        Outcome             Authority      Privacy           │
│ Adjudication   Active verification planner                         │
│ Cheap VLMs + specialist models + deterministic validators          │
└──────────────────────────────┬─────────────────────────────────────┘
                               │ validated beliefs
                               ▼
┌────────────────────────────────────────────────────────────────────┐
│ QUERY, COMPILATION, AND AUTHORIZATION                               │
│                                                                    │
│ Structured facts · text · spatial graph · BT · Skill IR · tokens   │
│ Cedar policy → authority → MemTrust → action decision              │
└──────────────────────────────┬─────────────────────────────────────┘
                               │
                               ▼
                         ROBOT EXECUTION
                               │
                               ▼
                      OUTCOME AND NEW EVIDENCE
```

### 2. Architectural shape

Build Engram as a **modular monolith first**.

Do not begin with twenty services.

#### Robot deployment

One primary process:

```text
engramd
```

A separate ROS bridge may run when needed:

```text
engram_ros_bridge
```

#### Site deployment

Start with four deployables:

```text
engram-hub
engram-model-gateway
engram-inspector
engram-temporal-worker
```

Supporting infrastructure:

```text
PostgreSQL
NATS JetStream
S3-compatible object storage
Temporal server
optional local VLM server
```

Split modules into separate services only when one of these is true:

- independent scaling is required;
- a separate security boundary is required;
- a separate failure domain is required;
- deployment cadence is materially different;
- an enterprise customer requires isolation.

### 3. Hard boundaries

#### Boundary A — Evidence versus meaning

MCAP, images, audio, telemetry, and external records are evidence.

Events and claims interpret that evidence.

The evidence layer must remain addressable after interpretations change.

#### Boundary B — Claim versus belief

A claim is proposed.

A belief is adjudicated.

A VLM may create a claim.

It may not directly create an actionable belief.

#### Boundary C — Truth versus authorization

A belief may be accurate.

The robot may still lack permission.

Cedar and authority checks run before MemTrust.

#### Boundary D — Semantic memory versus embodiment

People, objects, ownership, preferences, and goals may transfer.

Joint trajectories, calibration, controller state, and actuator assumptions are robot-specific unless explicitly compatible.

#### Boundary E — Fast path versus deep path

Fast path:

- local;
- deterministic where possible;
- compact models;
- no public-cloud requirement;
- bounded latency.

Deep path:

- asynchronous;
- may call VLMs;
- may wait for humans or robots;
- may take seconds or hours;
- must be durable and resumable.

### 4. Main components

### 4.1 Engram Edge

#### Responsibilities

- receive robot observations and action events;
- assign or accept client-generated event IDs;
- append to local SQLite ledger;
- retain a configurable raw-evidence ring buffer;
- maintain local current-state cache;
- evaluate local deterministic policy;
- run compact validity and outcome models;
- compile memory for the local planner;
- queue events during disconnection;
- synchronize with the Hub;
- apply signed model and policy updates;
- enter safe degraded modes.

#### Must not do

- treat cloud responses as mandatory for safe operation;
- run unbounded workflows on the real-time thread;
- allow model plugins to write directly to core tables;
- overwrite historical events;
- grant authority not present in local policy.

#### Recommended implementation

```text
Language: Rust
Async runtime: Tokio
RPC: Tonic gRPC
Database: SQLite WAL
DB layer: SQLx
Policy: Cedar
Compact inference: ONNX Runtime
Telemetry: OpenTelemetry
Process manager: systemd or OCI runtime
```

### 4.2 Robot adapter layer

Adapters translate robot-specific data into Engram protocol objects.

Adapters are not allowed to change canonical semantics.

#### Required adapters

1. Generic gRPC adapter.
2. ROS 2 adapter.
3. MCAP replay adapter.
4. LeRobot import/export adapter.
5. Simulator adapter.

#### Later adapters

- Open-RMF;
- Isaac;
- openpi;
- Unitree;
- OEM-specific APIs;
- VDA 5050 bridge where relevant.

### 4.3 Sync gateway

The sync gateway handles robot-to-site replication.

It must support:

- bidirectional streaming;
- resumable batches;
- at-least-once delivery;
- idempotent effects;
- event integrity verification;
- policy/model/snapshot downloads;
- priority classes;
- bandwidth throttling;
- deletion tombstones;
- boot and sequence tracking.

The system must never use last-write-wins to resolve physical truth.

### 4.4 Event ledger

The event ledger is canonical.

It stores immutable records of:

- observations;
- human statements;
- external-system updates;
- model proposals;
- validations;
- corrections;
- actions;
- outcomes;
- policy changes;
- entity merges and splits;
- deletion actions.

Current state can be rebuilt from the ledger plus versioned projection logic.

### 4.5 Evidence store

High-bandwidth evidence remains outside PostgreSQL.

Use:

- MCAP for synchronized robot streams;
- S3-compatible object storage for retained clips and artifacts;
- content hashes;
- segment references;
- encryption metadata;
- retention classes.

PostgreSQL stores references and metadata.

### 4.6 Projection engine

The projection engine consumes events and creates queryable views.

Examples:

- current entity state;
- current beliefs;
- historical belief versions;
- open contradictions;
- pending commitments;
- active permissions;
- current robot capability state.

Projection code must be deterministic for a fixed:

- event history;
- schema version;
- model outputs;
- policy version;
- projection version.

### 4.7 Identity service

The identity service maintains persistent object, person, place, robot, and device identity.

It combines:

- aliases;
- embeddings;
- appearance;
- spatial continuity;
- sensor identifiers;
- RFID/barcode/serial data;
- language references;
- human corrections;
- prior interaction history.

It must support unresolved hypotheses and reversible merges.

### 4.8 Claim engine

The claim engine stores candidate assertions.

It does not decide current truth by itself.

It manages:

- subject;
- predicate;
- object or scalar value;
- world-valid interval;
- record time;
- scope;
- evidence;
- provenance;
- confidence;
- contradiction and supersession links.

### 4.9 Epistemic runtime

The epistemic runtime validates claims.

It runs a typed validator DAG.

It supports three lanes:

#### Reflex lane

Target: milliseconds.

- schema;
- signatures;
- timestamps;
- registration;
- policy denies;
- sensor health;
- transform presence.

#### Interactive lane

Target: sub-second.

- tracking;
- embeddings;
- identity candidates;
- geometry;
- current-state retrieval;
- small VLM extraction;
- compact validity models.

#### Deep lane

Target: seconds to hours.

- long-video review;
- multiple model families;
- contradiction search;
- human questions;
- robot inspection;
- safe experiments;
- re-adjudication.

Temporal manages long-running workflows.

### 4.10 Belief engine

The belief engine materializes Engram’s current adjudication.

A belief includes:

- selected value or hypothesis set;
- probability;
- status;
- valid interval;
- support;
- contradiction;
- evidence dependency summary;
- model and validator versions;
- scope;
- actionability by risk profile.

### 4.11 Query service

The query service retrieves task-relevant memory.

Retrieval order:

1. authorization and privacy scope;
2. tenant/site/user filters;
3. task and entity filters;
4. world-valid time;
5. spatial constraints;
6. graph expansion;
7. text and vector candidate search;
8. reranking;
9. current-validity checks;
10. memory compilation.

Embedding similarity finds candidates.

It does not determine truth.

### 4.12 Memory compiler

The compiler converts canonical memory into consumer-specific views.

Outputs:

- structured JSON;
- concise grounded text;
- behavior-tree blackboard;
- PDDL-style facts;
- spatial subgraph;
- Skill IR bindings;
- VLA memory tokens later;
- human explanation.

### 4.13 Authorization service

The authorization service evaluates a proposed physical effect.

Order:

```text
Hardware safety
  → Cedar policy
  → current authority
  → MemTrust
  → planner decision
```

Outputs:

- `USE`;
- `INSPECT`;
- `ASK`;
- `IGNORE`;
- `ABSTAIN`;
- `DENY`.

Protected actions require commit-time reauthorization.

### 4.14 Procedure store and Skill IR

Stores body-independent procedures.

A procedure includes:

- goal;
- parameters;
- preconditions;
- desired effects;
- constraints;
- skill slots;
- checkpoints;
- recovery;
- embodiment requirements;
- demonstration references;
- success/failure statistics.

### 4.15 Inspector

The Inspector is not a generic admin dashboard.

It is the human window into Engram’s epistemic state.

It must show:

- physical evidence;
- event timeline;
- entity history;
- current and historical beliefs;
- contradictions;
- validator traces;
- policy and authority;
- MemTrust decisions;
- action outcomes;
- corrections and deletion.

### 5. Canonical technology stack

| Layer | Default |
|---|---|
| Protocol | Protobuf + gRPC |
| API compatibility | Buf lint and breaking-change checks |
| Edge kernel | Rust + Tokio + Tonic |
| ROS integration | C++ + `rclcpp` |
| ML and benchmarks | Python + PyTorch |
| Edge state | SQLite WAL |
| Site source of truth | PostgreSQL 18 baseline |
| Spatial | PostGIS |
| Vector candidates | pgvector |
| Site event bus | NATS JetStream |
| Long workflows | Temporal |
| Raw robot logs | MCAP |
| Evidence blobs | S3-compatible storage |
| Local compact inference | ONNX Runtime |
| Site VLM serving | vLLM-compatible server |
| Authorization | Cedar |
| Site identity | SPIFFE/SPIRE in hardened deployments |
| UI | Next.js + TypeScript |
| Physical-data visualization | Rerun integration |
| Training export | LeRobotDataset v3 |
| Local orchestration | Docker Compose |
| Site orchestration | K3s + Helm |
| Telemetry | OpenTelemetry + Prometheus + Grafana |

### 6. Why these choices

#### Protobuf and gRPC

Robots, edge daemons, and site services use different languages.

The protocol needs:

- generated clients;
- streaming;
- compatibility rules;
- low overhead;
- strong typing.

#### Rust edge kernel

The edge daemon needs:

- compact deployment;
- predictable memory behavior;
- concurrency;
- C interoperability;
- ARM64 and x86 support;
- a small attack surface.

#### PostgreSQL

The canonical state needs:

- transactions;
- bitemporal ranges;
- row-level security;
- spatial and vector extensions;
- mature operations;
- deterministic migrations;
- strong auditability.

#### NATS JetStream

The site needs a lower-operations event bus with persistence and replay.

Robots do not need direct NATS access.

#### Temporal

Human and physical verification can take a long time.

Those workflows must survive process failure and resume.

#### MCAP

Raw physical data is heterogeneous and time-indexed.

MCAP is the evidence container.

#### Rerun

Engram should not spend its first year rebuilding a general multimodal viewer.

Use Rerun for synchronized evidence.

Build Engram-specific belief and authorization views around it.

### 7. Deployment topologies

### 7.1 Developer laptop

```text
Docker Compose
  PostgreSQL
  NATS
  MinIO
  Temporal
  Engram Hub
  Inspector
  optional local VLM
MCAP replay as robot
```

### 7.2 Single robot, no hub

```text
Robot
  engramd
  SQLite
  local policy
  local compact models
  local evidence cache
```

Capabilities are limited.

The robot may operate offline and sync later.

### 7.3 Small site

```text
Multiple robots
  ↕ gRPC
Single Engram Hub appliance
  PostgreSQL
  NATS
  object store
  optional GPU
  Inspector
```

### 7.4 High-availability site

```text
K3s cluster
  3-node PostgreSQL or managed site DB
  3-node NATS
  replicated object storage
  Temporal
  model workers
  multiple sync gateways
```

### 7.5 Cloud-assisted fleet

```text
Site-local canonical personal/operational memory
          ↕ opt-in sync
Cloud control plane
  model registry
  policy registry
  de-identified metrics
  fleet priors
  deployment management
```

### 8. Data flow: observation to belief

```text
1. Adapter receives observation.
2. Adapter normalizes metadata.
3. engramd appends immutable event.
4. Evidence is retained or referenced.
5. Edge sync uploads event.
6. Hub verifies integrity.
7. Projection engine creates work item.
8. Claim proposer creates candidate claim.
9. Validator DAG runs.
10. Adjudicator emits belief update event.
11. Belief projection updates.
12. Inspector and query service receive change.
```

No step mutates an earlier event.

### 9. Data flow: task to action

```text
1. Planner sends task query.
2. Query service applies scope and policy.
3. Relevant entities and beliefs are retrieved.
4. Compiler produces planner-specific context.
5. Planner proposes action.
6. Authorization service runs Cedar.
7. Current authority is checked.
8. MemTrust evaluates memory use and repair options.
9. Decision is logged.
10. Planner executes, verifies, asks, inspects, ignores, or abstains.
11. Outcome event is committed.
12. Beliefs and models receive new supervision.
```

### 10. Data flow: offline synchronization

```text
1. Robot starts a boot session.
2. Events receive source sequence numbers.
3. Local SQLite commits before acknowledgement to adapter.
4. Sync stream resumes from last acknowledged sequence.
5. Hub verifies signature, hash, and uniqueness.
6. Hub persists event.
7. Hub acknowledges durable sequence.
8. Edge may compact acknowledged local payloads according to retention policy.
9. Hub sends policy, model, schema, and belief snapshot updates.
10. Conflicts remain as separate events and claims.
```

### 11. Failure modes and required behavior

| Failure | Required behavior |
|---|---|
| Public cloud unavailable | Site and edge continue |
| Site hub unavailable | Edge uses last trusted local state and conservative policy |
| VLM unavailable | Deterministic and compact-model paths continue; deep jobs queue |
| Policy engine unavailable | Protected actions default deny |
| MemTrust model unavailable | Use configured conservative fallback |
| Evidence missing | Belief is downgraded; do not fabricate support |
| Clock skew | Preserve source time, record time, uncertainty, and HLC order |
| Duplicate event | Idempotent no-op after verification |
| Conflicting robot observations | Preserve both; adjudicate |
| Robot reconnect after days | Resume from sync cursor |
| Model update fails | Roll back signed package |
| Database projection corrupt | Rebuild from event ledger |
| Entity merge later found wrong | Execute reversible split and reproject affected claims |
| Human answer conflicts with sensor | Preserve both and route by source, scope, and consequence |
| Full evidence inversion suspected | Enter conservative or verify-all profile |

### 12. Scaling strategy

#### Scale raw evidence separately

Do not put video in PostgreSQL.

#### Scale event ingestion

- partition events by site and time when needed;
- batch inserts;
- use NATS for projection work;
- keep wire payloads compact;
- separate evidence upload from event acknowledgement.

#### Scale queries

- use materialized current-state tables;
- cache task-local bundles;
- use PostGIS and ordinary indexes before vectors;
- use pgvector only for candidate expansion;
- use read replicas later.

#### Scale validation

- deterministic validators in process;
- heavy validators through worker pools;
- capability-aware routing;
- batching at model gateway;
- cache by evidence/model/prompt hash;
- early exit when enough evidence exists.

#### Scale fleet learning

- export selected episodes;
- de-identify at site;
- write Parquet and MP4 shards;
- add Iceberg only when dataset scale justifies it.

### 13. Architecture invariants

These must be tested continuously.

1. Event rows are immutable after commit.
2. Every belief has at least one claim.
3. Every actionable belief has evidence or an explicit trusted-external-source record.
4. Every validator verdict records version and dependencies.
5. Model outputs cannot call database materialization methods directly.
6. Authorization always records policy, authority, model, and risk versions.
7. Protected action authorization expires.
8. Edge operation does not require public cloud.
9. Replaying the same history with the same versions produces the same projection.
10. Entity merges are reversible.
11. Deletion creates auditable tombstones and removes inaccessible payloads.
12. Cross-robot procedure compilation checks embodiment constraints.

### 14. Reference sources

The implementation rationale relies on current official documentation for:

- ROS 2 Lyrical Luth LTS;
- LeRobotDataset v3;
- MCAP and its ROS 2 integration;
- PostgreSQL range types and row-level security;
- pgvector candidate search;
- NATS JetStream persistence and replay;
- Temporal durable workflows;
- Cedar principal/action/resource/context authorization;
- ONNX Runtime execution providers;
- vLLM-compatible multimodal serving.

Exact library versions must be pinned during implementation and updated through tested dependency PRs.

<!-- END docs/02_ARCHITECTURE.md -->

---

<!-- BEGIN docs/03_DOMAIN_AND_DATA_MODEL.md -->

## 03 — Domain and Data Model

### 1. The five core nouns

Everyone building Engram must use the same vocabulary.

### Event

**What happened.**

Examples:

- Robot A observed a mug.
- Saurab said the mug belongs to him.
- Robot B attempted to place the mug.
- The placement failed.
- A permission was revoked.

Events are immutable.

### Evidence

**What supports an event or claim.**

Examples:

- video frames;
- image region;
- audio span;
- transcript;
- depth points;
- robot pose;
- RFID scan;
- force trace;
- action telemetry;
- human signature;
- external inventory record.

Evidence may be retained locally and referenced by URI.

### Claim

**A proposed assertion about the world.**

Examples:

- `mug_17 located_in cabinet_2`;
- `hoodie_8 owned_by Saurab`;
- `robot_b permitted_to enter room_4`.

Claims may be wrong, stale, scoped, or disputed.

### Belief

**Engram’s current adjudication over one or more claims.**

A belief includes:

- selected value or hypothesis set;
- probability;
- status;
- validity interval;
- support and contradiction;
- evidence lineage;
- model and validator versions;
- actionability.

### Decision

**What the robot may do with the belief.**

Core decisions:

- `USE`;
- `INSPECT`;
- `ASK`;
- `IGNORE`;
- `ABSTAIN`;
- `DENY`.

### 2. Supporting nouns

#### Entity

A persistent thing Engram can refer to.

Core entity types:

- person;
- robot;
- object instance;
- place;
- container;
- device;
- task;
- skill;
- procedure;
- policy;
- organization;
- site;
- external system.

#### Actor

An entity that can create events or take actions.

Examples:

- person;
- robot;
- model worker;
- service;
- external system.

#### Validator

A versioned component that evaluates a claim.

#### Procedure

A portable description of how to produce an effect.

#### Commitment

A promised, requested, assigned, or unfinished unit of work.

#### Authority

A current grant allowing a principal to perform an action on a resource in a context.

#### Scope

The boundary within which a claim, belief, permission, or memory may be used.

Examples:

- site;
- household;
- organization;
- user;
- task;
- robot;
- time window;
- purpose.

### 3. Identifier rules

Use UUIDv7 for public and durable object identifiers.

Examples:

```text
evt_0198...
ev_0198...
ent_0198...
clm_0198...
blf_0198...
dec_0198...
act_0198...
```

The binary value is a UUID.

The optional human-readable prefix belongs in UI and logs, not in the database key.

#### ID requirements

- generated at the edge when possible;
- globally unique;
- sortable by creation time where practical;
- never reused;
- never derived from personal names;
- safe to log.

### 4. Time model

Engram uses several times.

#### Observed time

When the source says the event happened.

#### Recorded time

When Engram durably recorded the event.

#### World-valid time

The interval during which a claim is believed to apply to the world.

#### Decision time

When authorization was evaluated.

#### Commit time

When the robot is about to create a physical effect.

#### Hybrid logical clock

Used to order distributed events without pretending clocks are perfect.

Every edge event includes:

```text
physical milliseconds
logical counter
node identifier
source clock uncertainty
```

### 5. Bitemporal claims

Every durable claim has:

```text
valid_time    = when it applies to the physical world
recorded_time = when Engram knew or stored it
```

Example:

```text
Ownership changed Wednesday.
Engram learned about it Friday.

valid_from  = Wednesday
recorded_at = Friday
```

This lets Engram answer:

- What was true on Wednesday?
- What did Robot A believe on Thursday?
- Was Friday’s action reasonable with the information then available?

### 6. Event envelope

Every event must contain these fields.

| Field | Meaning |
|---|---|
| `event_id` | Global immutable identifier |
| `tenant_id` | Owning tenant |
| `site_id` | Site scope |
| `source_actor_id` | Robot, person, service, model, or external system |
| `robot_id` | Robot when relevant |
| `robot_boot_id` | Boot/session identifier |
| `source_sequence` | Monotonic sequence within boot/session |
| `observed_at` | Source event time |
| `recorded_at` | Engram durable record time |
| `clock_uncertainty_ms` | Source clock uncertainty |
| `hlc` | Hybrid logical timestamp |
| `event_type` | Registered type |
| `schema_version` | Payload schema version |
| `payload` | Typed Protobuf payload |
| `causal_parent_ids` | Known causal dependencies |
| `evidence_refs` | Evidence segments |
| `trace_id` | Distributed trace |
| `content_hash` | Integrity hash |
| `signature` | Optional/required source signature by profile |
| `privacy_class` | Data sensitivity |
| `retention_class` | Retention policy |

#### Idempotency key

The Hub must enforce uniqueness for:

```text
(robot_id, robot_boot_id, source_sequence)
```

The event ID must also be unique.

### 7. Evidence model

An evidence object represents a retained or externally addressable artifact.

#### Evidence object fields

```text
evidence_id
site_id
kind
uri
mime_type
byte_size
sha256
created_at
encrypted
key_reference
retention_class
privacy_class
source_actor_id
```

#### Evidence segment fields

```text
evidence_id
start_time
end_time
frame_start
frame_end
region_2d
region_3d
coordinate_frame
channel_or_topic
transcript_span
metadata
```

#### Evidence kinds

- `MCAP`;
- `IMAGE`;
- `VIDEO_CLIP`;
- `AUDIO_CLIP`;
- `TRANSCRIPT`;
- `POINT_CLOUD`;
- `TELEMETRY`;
- `DOCUMENT`;
- `EXTERNAL_RECORD`;
- `MODEL_ARTIFACT`;
- `HUMAN_ATTESTATION`.

#### Retention classes

- `EPHEMERAL_RING`;
- `TASK_WINDOW`;
- `INCIDENT`;
- `TRAINING_OPT_IN`;
- `AUDIT_REQUIRED`;
- `LEGAL_HOLD`;
- `DELETE_ON_COMPLETION`.

### 8. Entity model

#### Entity fields

```text
entity_id
entity_type
site_id
canonical_name
display_name
status
created_at
retired_at
metadata
privacy_scope
```

#### Entity statuses

- `ACTIVE`;
- `UNRESOLVED`;
- `MERGED`;
- `SPLIT`;
- `RETIRED`;
- `REDACTED`.

#### Aliases

An entity may have:

- names;
- user phrases;
- barcodes;
- RFID values;
- serial numbers;
- device IDs;
- external-system IDs;
- visual-track IDs.

Aliases are scoped and versioned.

#### Identity hypothesis

When identity is uncertain:

```json
{
  "observed_entity": "candidate_871",
  "hypotheses": [
    {"entity_id": "mug_17", "probability": 0.61},
    {"entity_id": "mug_31", "probability": 0.25},
    {"new_entity": true, "probability": 0.14}
  ],
  "status": "UNRESOLVED"
}
```

Do not force a single identity.

#### Merge and split

Entity merges and splits are events.

A merge must record:

- source entities;
- target entity;
- evidence;
- algorithm/human actor;
- confidence;
- affected claims.

A split must be able to reproject affected claims.

### 9. Claim model

A claim is immutable after creation.

Corrections create new claims and edges.

#### Claim fields

```text
claim_id
site_id
subject_entity_id
predicate
object_entity_id OR scalar_value
unit
valid_time
recorded_at
source_event_id
proposed_by_actor_id
proposer_type
proposer_version
initial_confidence
scope
privacy_class
status
metadata
```

#### Claim value types

- entity reference;
- string;
- integer;
- float;
- boolean;
- timestamp;
- duration;
- spatial pose;
- geometry;
- JSON value for namespaced extensions.

#### Core predicates

```text
located_in
located_at
owned_by
assigned_to
preferred_by
permitted_for
prohibited_for
requested_by
committed_to
completed_by
part_of
same_as
capable_of
requires
compatible_with
succeeded_with
failed_with
caused
supersedes
```

Namespaces extend the core:

```text
hospital.medication_assigned_to
warehouse.bin_inventory_count
lab.sample_storage_temperature
```

#### Claim edges

- `SUPPORTS`;
- `CONTRADICTS`;
- `SUPERSEDES`;
- `DERIVED_FROM`;
- `DEPENDS_ON`;
- `SAME_PROPOSITION_AS`;
- `NARROWS_SCOPE_OF`.

### 10. Claim lifecycle

```text
RAW
  ↓
PROPOSED
  ↓
PROVISIONAL
  ├── CORROBORATED
  ├── DISPUTED
  ├── REJECTED
  └── STALE

CORROBORATED
  ├── ACTIONABLE for a task/risk profile
  ├── SUPERSEDED
  ├── DISPUTED
  ├── STALE
  └── REDACTED
```

Important:

`ACTIONABLE` is not a permanent claim status.

It is a decision relative to:

- task;
- action;
- risk profile;
- robot;
- current evidence;
- authority.

### 11. Validator model

#### Validator manifest

```text
validator_id
version
implementation_type
supported_predicates
supported_modalities
required_inputs
estimated_latency
estimated_cost
hardware_requirements
privacy_requirements
calibration_domain
failure_modes
license
```

#### Validator run

```text
run_id
validator_id
validator_version
claim_id
started_at
completed_at
input_hash
status
trace_id
resource_usage
```

#### Validator verdict

```text
verdict = SUPPORT | CONTRADICT | UNKNOWN | ERROR
support_probability
contradict_probability
unknown_probability
reason_codes
evidence_refs
dependency_refs
recommended_verification
calibration_profile
```

### 12. Evidence-dependency graph

Derived outputs must reference their upstream inputs.

Example:

```text
camera_frame_17
├── object_detector_3
├── qwen_claim_8
├── kimi_claim_4
└── caption_12
    └── contradiction_agent_7
```

These do not count as five independent sources.

Dependency nodes may be:

- raw evidence;
- derived feature;
- model output;
- human report;
- external record;
- validator verdict;
- action outcome.

The belief engine must report:

- total support signals;
- independent root evidence count;
- dominant dependency roots;
- correlated-source warnings.

### 13. Belief model

A belief is a projection.

It may be deleted and rebuilt.

#### Belief fields

```text
belief_id
site_id
subject_entity_id
predicate
selected_value
alternative_values
probability
status
valid_time
computed_at
projection_version
adjudicator_version
supporting_claim_ids
contradicting_claim_ids
independent_evidence_count
dominant_evidence_roots
scope
privacy_class
actionability_summary
```

#### Belief statuses

- `UNKNOWN`;
- `PROVISIONAL`;
- `CORROBORATED`;
- `DISPUTED`;
- `STALE`;
- `SUPERSEDED`;
- `REDACTED`.

#### Belief history

Store snapshots or materialization events when:

- selected value changes;
- status changes;
- probability changes materially;
- actionability changes;
- authority changes;
- correction occurs.

### 14. Spatial model

Engram links semantic entities to a 4D spatial representation.

#### Layers

1. coordinate frames and transforms;
2. metric poses and pose distributions;
3. object tracks;
4. topological places;
5. rooms and containers;
6. semantic relations;
7. time-indexed scene state.

#### Spatial claim examples

```text
object located_at pose distribution
object located_in container
container inside room
robot can_reach region
camera observed region
```

#### Coordinate-frame rules

- store frame ID with every pose;
- store transform evidence/version;
- never combine poses without a valid transform;
- record transform uncertainty;
- represent unknown pose explicitly.

OpenUSD may be used as a scene projection and interchange format.

It is not the canonical event ledger.

### 15. Personal and social memory

Personal memory includes:

- identity;
- ownership;
- preferences;
- routines;
- relationships;
- communication preferences;
- private areas;
- consent;
- correction history.

Every personal claim must carry:

- subject person;
- purpose scope;
- visibility scope;
- source;
- expiry when relevant;
- deletion policy.

### 16. Permission and authority model

A historical statement is not necessarily current authority.

Authority records include:

```text
authority_id
principal
on_behalf_of
allowed_action
resource
purpose
site
valid_time
issued_by
revoked_by
authority_epoch
conditions
source_event_id
```

An action request must include:

```text
principal
action
resource
context
on_behalf_of
purpose
current time
robot
site
candidate physical effect
```

Protected effects are rechecked at commit time.

### 17. Action model

#### Action proposal

```text
action_proposal_id
robot_id
task_id
skill
parameters
expected_effects
supporting_belief_ids
supporting_claim_ids
planner_version
created_at
```

#### Authorization decision

```text
decision_id
action_proposal_id
policy_decision
memtrust_decision
final_decision
reason_codes
risk_group
risk_budget
risk_upper_bound
validity_estimates
repair_options
expires_at
policy_version
authority_epoch
model_versions
```

#### Action outcome

```text
action_outcome_id
action_proposal_id
decision_id
started_at
ended_at
status
observed_effects
postcondition_evidence
failure_codes
human_correction
robot_telemetry_ref
```

### 18. Commitment model

A commitment is not only a task row.

It records social and operational intent.

Fields:

```text
commitment_id
requested_by
assigned_to
beneficiary
purpose
requested_effect
deadline
priority
status
created_event_id
completion_event_id
cancel_event_id
scope
```

Statuses:

- `OPEN`;
- `IN_PROGRESS`;
- `BLOCKED`;
- `COMPLETED`;
- `CANCELLED`;
- `EXPIRED`;
- `TRANSFERRED`.

### 19. Procedure and Skill IR model

A procedure version includes:

```text
procedure_id
version
goal
parameters
preconditions
desired_effects
constraints
skill_slots
checkpoints
failure_recovery
embodiment_requirements
demonstration_refs
source_outcomes
success_statistics
validity_conditions
```

Procedures are versioned and immutable.

A new version supersedes an old version.

### 20. Robot manifest model

Every robot registers:

```text
robot identity
embodiment family
software versions
sensor capabilities
effector capabilities
skills
coordinate frames
payload and reach limits
privacy capabilities
local model capabilities
network capabilities
safety profile
```

The manifest is signed in hardened deployments.

### 21. Model manifest

Every VLM or compact model plugin records:

```text
model_id
version
provider
capabilities
modalities
context limits
latency profile
cost profile
serving protocol
structured-output support
privacy constraints
calibration profiles
license
weight location
allowed roles
```

Allowed roles may include:

- proposer;
- validator;
- embedder;
- reranker;
- compiler;
- validity model;
- outcome model.

No model receives the role `belief_writer`.

### 22. Scope model

A memory may be scoped by:

- tenant;
- site;
- organization;
- household;
- user;
- robot;
- task;
- purpose;
- time;
- privacy class.

Scope intersection is used during query and authorization.

A claim outside the allowed scope is not returned to the planner.

### 23. Privacy classes

Recommended core classes:

- `PUBLIC`;
- `SITE_INTERNAL`;
- `PERSONAL`;
- `SENSITIVE_PERSONAL`;
- `RESTRICTED_OPERATIONAL`;
- `SAFETY_CRITICAL`.

These affect:

- storage location;
- encryption;
- model routing;
- cloud eligibility;
- retention;
- query visibility;
- audit requirements.

### 24. Deletion model

Deletion must preserve audit without retaining forbidden content.

Flow:

```text
Deletion requested
  → authorization checked
  → payloads located
  → access blocked
  → evidence deleted or crypto-shredded
  → projections rebuilt
  → training queues notified
  → tombstone retained
  → completion audited
```

A tombstone contains:

- deleted object identifier;
- deletion time;
- authority;
- reason;
- affected derived artifacts;
- completion state;
- no deleted personal content.

### 25. Canonical database rule

PostgreSQL stores:

- metadata;
- events;
- claims;
- beliefs;
- decisions;
- outcomes;
- manifests;
- audit;
- references.

Object storage stores:

- video;
- audio;
- MCAP;
- large model artifacts;
- point clouds;
- exports.

Vector indexes are projections.

They are not the source of truth.

### 26. Data invariants

1. `events` are append-only.
2. `claims` are append-only.
3. `beliefs_current` is rebuildable.
4. `belief_history` points to the inputs used.
5. Every `authorization_decision` points to an `action_proposal`.
6. Every completed physical action has an outcome or explicit `OUTCOME_UNKNOWN` event.
7. Every evidence reference has a hash or trusted external identifier.
8. Every entity merge is reversible through recorded lineage.
9. Every model-derived claim records model, prompt, and input hashes.
10. Every personal memory has a scope and privacy class.
11. Every protected permission has an authority epoch.
12. Every deletion request has a terminal audited state.

### 27. Reference schema

The machine-readable PostgreSQL draft is in:

```text
db/schema.sql
```

The Protobuf contracts are in:

```text
proto/
```

The SQL is a reference implementation.

The protocol semantics in this document take precedence if implementation details diverge.

<!-- END docs/03_DOMAIN_AND_DATA_MODEL.md -->

---

<!-- BEGIN docs/04_API_AND_PROTOCOL.md -->

## 04 — API and Protocol

### 1. Protocol name

The public protocol is the **Engram Memory Protocol**.

Short name:

```text
EMP
```

The first stable package is:

```text
engram.v1
```

### 2. Protocol goals

EMP must be:

- language-neutral;
- robot-neutral;
- model-neutral;
- streaming-capable;
- offline-friendly;
- versioned;
- strongly typed;
- easy to inspect;
- safe to extend.

EMP must not expose Engram’s internal database layout.

### 3. Transport

#### Canonical transport

- Protobuf messages;
- gRPC unary and streaming methods;
- mTLS in non-development deployments.

#### Secondary interfaces

- HTTP/JSON for Inspector and administration;
- WebSocket or server-sent events for UI updates;
- ROS 2 adapter translating topics, services, and actions;
- CLI built over gRPC and HTTP.

### 4. Public services

### 4.1 `EngramMemoryService`

```protobuf
service EngramMemoryService {
  rpc RegisterRobot(RegisterRobotRequest)
      returns (RegisterRobotResponse);

  rpc AppendEvents(AppendEventsRequest)
      returns (AppendEventsResponse);

  rpc Synchronize(stream SyncMessage)
      returns (stream SyncMessage);

  rpc QueryMemory(QueryMemoryRequest)
      returns (MemoryBundle);

  rpc AuthorizeAction(AuthorizeActionRequest)
      returns (AuthorizationDecision);

  rpc CommitOutcome(CommitOutcomeRequest)
      returns (CommitOutcomeResponse);

  rpc CorrectMemory(CorrectMemoryRequest)
      returns (CorrectMemoryResponse);

  rpc Forget(ForgetRequest)
      returns (ForgetResponse);
}
```

### 4.2 `EngramValidationService`

```protobuf
service EngramValidationService {
  rpc ProposeClaims(ProposeClaimsRequest)
      returns (ProposeClaimsResponse);

  rpc ValidateClaim(ValidateClaimRequest)
      returns (ValidateClaimResponse);

  rpc StartDeepValidation(StartDeepValidationRequest)
      returns (ValidationWorkflow);

  rpc GetValidationWorkflow(GetValidationWorkflowRequest)
      returns (ValidationWorkflow);
}
```

This service is primarily internal and plugin-facing.

### 4.3 `EngramAdminService`

```protobuf
service EngramAdminService {
  rpc PutPolicyBundle(PutPolicyBundleRequest)
      returns (PutPolicyBundleResponse);

  rpc PutModelManifest(PutModelManifestRequest)
      returns (PutModelManifestResponse);

  rpc PutRiskProfile(PutRiskProfileRequest)
      returns (PutRiskProfileResponse);

  rpc ListRobots(ListRobotsRequest)
      returns (ListRobotsResponse);

  rpc GetHealth(GetHealthRequest)
      returns (HealthReport);
}
```

### 4.4 `ValidatorPluginService`

External validator workers implement:

```protobuf
service ValidatorPluginService {
  rpc GetManifest(GetValidatorManifestRequest)
      returns (ValidatorManifest);

  rpc Validate(ValidatorRequest)
      returns (ValidatorResult);

  rpc ProposeVerification(VerificationPlanningRequest)
      returns (VerificationPlanningResponse);
}
```

### 4.5 `ModelGatewayService`

The model gateway is capability-based.

```protobuf
service ModelGatewayService {
  rpc Infer(ModelInferenceRequest)
      returns (ModelInferenceResponse);

  rpc BatchInfer(BatchModelInferenceRequest)
      returns (BatchModelInferenceResponse);

  rpc GetModelHealth(GetModelHealthRequest)
      returns (ModelHealth);
}
```

Business logic must ask for a capability, not a hard-coded provider.

### 5. Core public operations

The conceptual API remains small.

```text
OBSERVE
QUERY
AUTHORIZE
COMMIT
CORRECT
FORGET
```

#### OBSERVE

Append evidence-grounded events.

#### QUERY

Get task-relevant memory.

#### AUTHORIZE

Decide whether a proposed physical action may rely on memory.

#### COMMIT

Record execution and observed outcome.

#### CORRECT

Add correction evidence and superseding claims.

#### FORGET

Delete or crypto-shred content under policy while retaining non-sensitive tombstones.

### 6. `RegisterRobot`

#### Purpose

Register or update a robot and its capability manifest.

#### Request

```text
robot manifest
software version
adapter version
site assignment
attestation
public key
requested protocol version
```

#### Response

```text
robot_id
accepted protocol version
site configuration
policy bundle version
risk profile version
model package references
sync cursor
server time and uncertainty
```

#### Rules

- A robot manifest is versioned.
- Updates create new manifest versions.
- Safety-critical capability reductions apply immediately.
- Capability increases may require operator approval.
- A robot cannot claim a skill without an adapter or certificate accepted by the site policy.

### 7. `AppendEvents`

#### Purpose

Append a small batch of immutable events.

Use for local or low-volume clients.

Use `Synchronize` for long-lived robot connections.

#### Request

```text
site_id
robot_id
boot_id
events[]
compression
batch_hash
```

#### Response

For each event:

- accepted;
- duplicate;
- rejected;
- quarantined;
- retryable error.

Also return:

- highest durable source sequence;
- policy/model update hints;
- server time.

#### Append semantics

- at-least-once delivery is allowed;
- duplicate effects are not;
- event ID and source sequence are checked;
- accepted events are immutable;
- invalid signatures are rejected;
- unknown schemas may be quarantined according to policy;
- payload storage and evidence upload may be decoupled.

### 8. `Synchronize`

#### Purpose

Long-lived bidirectional edge-to-hub synchronization.

#### Stream message types

```text
HELLO
HELLO_ACK
EVENT_BATCH
EVENT_ACK
EVIDENCE_MANIFEST
EVIDENCE_UPLOAD_TICKET
SNAPSHOT_REQUEST
SNAPSHOT_CHUNK
POLICY_UPDATE
MODEL_UPDATE
RISK_PROFILE_UPDATE
SCHEMA_UPDATE
TOMBSTONE
HEARTBEAT
BACKPRESSURE
ERROR
GOODBYE
```

#### Handshake

Robot sends:

```text
robot identity
boot identity
protocol versions
last acknowledged source sequence
local policy/model versions
available disk
network class
clock estimate
```

Hub sends:

```text
selected protocol version
next required sequence
current site versions
upload priorities
maximum batch sizes
clock estimate
```

#### Priorities

1. safety and authorization events;
2. corrections and revocations;
3. action outcomes;
4. semantic events;
5. evidence manifests;
6. bulk evidence payloads;
7. training exports.

#### Backpressure

Hub may instruct edge to:

- reduce batch size;
- pause evidence upload;
- upload metadata only;
- retain selected payloads locally;
- drop only payloads permitted by retention policy.

Committed event metadata must not be dropped silently.

### 9. `QueryMemory`

#### Purpose

Return a task-conditioned memory bundle.

#### Request fields

```text
tenant_id
site_id
requesting_principal
on_behalf_of
task description
task_id
robot_id
entity hints
time scope
spatial scope
purpose
privacy context
risk profile
output formats
latency budget
max evidence count
max token budget
include disputed claims
include historical state
```

#### Output formats

- `STRUCTURED`;
- `TEXT`;
- `BEHAVIOR_TREE_BLACKBOARD`;
- `PDDL_FACTS`;
- `SPATIAL_SUBGRAPH`;
- `SKILL_BINDINGS`;
- `VLA_TOKENS` later;
- `HUMAN_EXPLANATION`.

#### Response

```text
query_id
relevant entities
beliefs
claims when requested
evidence citations
conflicts
unknowns
scope decisions
compiled views
recommended verification
bundle expiry
projection/model versions
```

#### Query rules

- apply authorization before retrieval;
- do not leak existence of hidden personal entities;
- return uncertainty;
- return why a memory was omitted when safe to reveal;
- default to current beliefs;
- historical queries must specify an as-of time;
- vector search is candidate retrieval only;
- bundle carries an expiry and snapshot version.

### 10. `AuthorizeAction`

#### Purpose

Evaluate a proposed physical effect.

#### Request

```text
action proposal
principal
on_behalf_of
robot
site
task
purpose
candidate effects
supporting beliefs and claims
current observation summary
risk profile
latency budget
requested decision expiry
```

#### Response

```text
decision_id
final_decision
policy_result
authority_result
memtrust_result
reason codes
validity estimates
risk group
risk budget
risk upper bound
required repair action
repair options
supporting evidence
decision expiry
authority epoch
policy/model versions
```

#### Decision values

- `USE` — memory may support the proposed action;
- `INSPECT` — gather physical evidence first;
- `ASK` — obtain human or authoritative clarification;
- `IGNORE` — do not use the retrieved memory; proceed only with memory-blind fallback if separately allowed;
- `ABSTAIN` — do not take the proposed action;
- `DENY` — deterministic policy or authority denies the action.

#### Decision expiry

Every authorization expires.

Protected effects require short expiry.

Commit-time authorization must verify:

- decision not expired;
- authority epoch unchanged;
- policy version still accepted;
- relevant high-risk state not materially changed;
- robot manifest still valid.

### 11. `CommitOutcome`

#### Purpose

Record what the robot actually did and what happened.

#### Request

```text
action proposal ID
authorization decision ID
execution status
start/end times
robot telemetry reference
observed effects
postcondition evidence
failure codes
human correction
```

#### Response

```text
outcome_id
accepted events
new validation jobs
updated belief hints
training eligibility
```

#### Rules

- every physical action should produce an outcome;
- if the robot cannot verify the effect, record `OUTCOME_UNKNOWN`;
- action success is not inferred only from command completion;
- postcondition evidence is preferred;
- outcomes create supervision for validity and repair models.

### 12. `CorrectMemory`

#### Purpose

Add a correction without rewriting history.

#### Request

```text
principal
claim or belief target
correction assertion
scope
valid time
evidence or attestation
reason
```

#### Response

```text
correction_event_id
new_claim_ids
superseded_claim_ids
validation workflow
estimated propagation status
```

#### Rules

- corrections require authority;
- correction source is recorded;
- old claims remain;
- corrections may be disputed;
- affected beliefs and decisions are reprojected;
- training exports receive corrected labels when policy allows.

### 13. `Forget`

#### Purpose

Request deletion, redaction, or crypto-shredding.

#### Request

```text
principal
target type
target IDs
scope
reason
deletion mode
legal hold acknowledgment
```

#### Deletion modes

- `DELETE_PAYLOAD`;
- `CRYPTO_SHRED`;
- `REDACT_FIELDS`;
- `REVOKE_ACCESS`;
- `DELETE_DERIVATIVES`;
- `FULL_ALLOWED_SCOPE`.

#### Response

```text
deletion_request_id
accepted scope
blocked items and reasons
workflow state
completion estimate not guaranteed
```

The system does not promise instant deletion when offline replicas exist.

It reports completion state truthfully.

### 14. Model capability API

Business logic asks for capabilities:

```text
EVENT_EXTRACTION
CLAIM_PROPOSAL
IDENTITY_REVIEW
TEMPORAL_REASONING
CONTRADICTION_ANALYSIS
VIDEO_SUMMARY
VERIFICATION_PLANNING
EMBEDDING
RERANKING
VALIDITY_ESTIMATION
OUTCOME_ESTIMATION
MEMORY_COMPRESSION
```

#### Inference request

```text
capability
privacy class
must run locally
latency budget
cost budget
input evidence refs
structured output schema
prompt template version
preferred model families
excluded model families
cache policy
```

#### Inference response

```text
model ID/version
output
schema validation result
input hash
prompt hash
latency
token/media usage
cost
cache hit
safety flags
```

### 15. Validator plugin contract

A validator is a pure evaluator from declared inputs to a signed/versioned result.

#### It may

- read provided evidence;
- query allowed memory context;
- call approved model capabilities;
- propose verification;
- return typed verdicts.

#### It may not

- write beliefs directly;
- modify events;
- grant permissions;
- execute robot skills directly outside an approved workflow;
- access data outside its declared scope.

### 16. HTTP API for Inspector

The Inspector uses HTTP/JSON for browse and admin operations.

Main resources:

```text
GET  /v1/events
GET  /v1/events/{id}
GET  /v1/evidence/{id}
GET  /v1/entities
GET  /v1/entities/{id}
GET  /v1/claims
GET  /v1/claims/{id}
GET  /v1/beliefs
GET  /v1/beliefs/{id}
POST /v1/query
POST /v1/actions/authorize
GET  /v1/decisions/{id}
GET  /v1/validation-runs/{id}
POST /v1/corrections
POST /v1/deletions
GET  /v1/robots
GET  /v1/models
GET  /v1/policies
GET  /v1/benchmarks
GET  /v1/stream
```

The reference OpenAPI file is:

```text
api/openapi.yaml
```

### 17. Error model

Use gRPC status codes plus Engram error details.

#### Core error codes

```text
ENGRAM_INVALID_ARGUMENT
ENGRAM_UNSUPPORTED_SCHEMA
ENGRAM_PROTOCOL_VERSION_MISMATCH
ENGRAM_UNAUTHENTICATED
ENGRAM_UNAUTHORIZED
ENGRAM_SCOPE_DENIED
ENGRAM_POLICY_DENIED
ENGRAM_AUTHORITY_STALE
ENGRAM_DECISION_EXPIRED
ENGRAM_EVENT_DUPLICATE
ENGRAM_SEQUENCE_GAP
ENGRAM_HASH_MISMATCH
ENGRAM_EVIDENCE_MISSING
ENGRAM_MODEL_UNAVAILABLE
ENGRAM_VALIDATOR_TIMEOUT
ENGRAM_PROJECTION_STALE
ENGRAM_SYNC_BACKPRESSURE
ENGRAM_DEGRADED_MODE
ENGRAM_LEGAL_HOLD
ENGRAM_RETRYABLE
ENGRAM_INTERNAL
```

Every error detail includes:

```text
error code
human-safe message
retryable flag
trace ID
related object IDs
suggested recovery
```

Do not expose hidden entity existence through errors.

### 18. Pagination and streaming

List APIs use cursor pagination.

Cursor contains:

- stable sort key;
- filter hash;
- snapshot version;
- expiry.

Live UI updates use a filtered stream.

Clients must handle reconnect and resume.

### 19. API compatibility rules

#### Protobuf

- never reuse field numbers;
- reserve removed field numbers and names;
- add fields as optional unless presence is logically required;
- do not change field meaning;
- do not change enum numeric values;
- include `UNSPECIFIED = 0` in enums;
- version packages for breaking changes;
- run Buf breaking checks in CI.

#### HTTP

- additive changes within `/v1`;
- breaking changes require `/v2`;
- unknown JSON fields ignored by compatible clients where safe;
- response fields are not silently repurposed.

#### Database

Database schema is internal.

External clients never depend on table names.

### 20. Schema registry

Event payload types are registered.

Registry entry:

```text
type URL
schema version
owner
compatibility mode
privacy class default
retention default
validator routes
projection handler
```

Unknown event types may be:

- rejected;
- quarantined;
- stored without projection;

according to site policy.

### 21. Authentication

Development:

- local tokens;
- explicit insecure mode warning.

Production:

- mTLS;
- workload identity;
- short-lived credentials;
- actor identity in every request;
- signed robot events for protected profiles.

### 22. Request tracing

Every request carries:

```text
trace_id
span_id
request_id
principal
site_id
robot_id when relevant
```

Trace IDs connect:

```text
observation
→ event
→ claim
→ validation
→ belief
→ query
→ decision
→ action
→ outcome
```

### 23. Rate and resource limits

Limits may apply by:

- robot;
- site;
- principal;
- model capability;
- privacy class;
- evidence size;
- query complexity.

Backpressure must be explicit.

Do not silently discard protected events.

### 24. Reference contracts

Draft Protobuf files:

```text
proto/common.proto
proto/event.proto
proto/entity.proto
proto/claim.proto
proto/validation.proto
proto/memory.proto
proto/authorization.proto
proto/robot_manifest.proto
proto/skill_ir.proto
proto/sync.proto
proto/services.proto
```

These are implementation starters.

The semantics in this document are the source of truth.

<!-- END docs/04_API_AND_PROTOCOL.md -->

---

<!-- BEGIN docs/05_AGENTIC_VALIDATION.md -->

## 05 — Agentic Validation Runtime

### 1. Purpose

The validation runtime answers one question:

> **What should Engram believe, and what must it do to become more certain?**

It turns raw physical data into traceable beliefs.

It must be:

- fast for common cases;
- deep for hard cases;
- model-independent;
- replayable;
- calibrated;
- evidence-aware;
- cost-aware;
- privacy-aware;
- safe under model failure.

### 2. The key rule

> **Models propose. Validators test. The belief engine adjudicates. The physical world resolves.**

A VLM output is never a fact.

It is a candidate claim with provenance.

### 3. Input pipeline

```text
Raw robot stream
  ↓
Sensor health and synchronization
  ↓
Change detection and keyframe selection
  ↓
Specialist perception
  ↓
VLM or rules propose events and claims
  ↓
Validator DAG
  ↓
Adjudication
  ↓
Belief update or verification workflow
```

### 4. Do not validate every frame with a VLM

A robot may produce:

- multiple cameras at 30–60 FPS;
- depth;
- joint state;
- force;
- audio;
- localization;
- system telemetry.

Sending all of this through a reasoning VLM is wasteful and slow.

Use a layered pipeline.

#### Layer 1 — Continuous cheap processing

- sensor health;
- timestamp alignment;
- tracking;
- motion detection;
- scene-change detection;
- embeddings;
- object detector;
- OCR triggers;
- action boundaries;
- audio activity;
- anomaly scores.

#### Layer 2 — Event windows

Create model jobs around:

- a new entity;
- a meaningful change;
- a human statement;
- task start or completion;
- action failure;
- identity uncertainty;
- permission event;
- high-risk decision;
- contradiction;
- unusual outcome.

#### Layer 3 — Deep reasoning

Only escalate when:

- cheap validators disagree;
- uncertainty is action-relevant;
- consequences are high;
- a long temporal sequence matters;
- personal or normative meaning is involved;
- physical verification needs planning.

### 5. Validation lanes

### 5.1 Reflex lane

#### Goal

Reject malformed, unsafe, or impossible work immediately.

#### Target

1–50 ms architecture target.

#### Validators

- schema validation;
- signature verification;
- event-sequence check;
- timestamp sanity;
- source registration;
- sensor calibration status;
- coordinate-transform availability;
- payload-size limits;
- deterministic policy denies;
- privacy-route check.

#### Output

- accept;
- reject;
- quarantine;
- continue to interactive lane.

### 5.2 Interactive lane

#### Goal

Resolve normal operational claims within a planner-friendly budget.

#### Target

50–750 ms architecture target.

#### Validators

- object tracking;
- identity candidate retrieval;
- geometry and containment;
- current-state lookup;
- recent contradiction check;
- compact relation-validity model;
- one cheap VLM call when required;
- source reliability;
- scope applicability;
- action relevance.

#### Output

- materialize provisional/corroborated belief;
- route to deep lane;
- recommend inspection or question;
- mark unknown.

### 5.3 Deep lane

#### Goal

Resolve difficult or consequential uncertainty.

#### Target

0.75 seconds to hours.

#### Activities

- long-video analysis;
- multi-model review;
- cross-sensor comparison;
- historical contradiction search;
- external-system query;
- human clarification;
- another robot’s observation;
- physical inspection;
- safe experiment;
- procedure/outcome replay;
- re-adjudication.

Temporal runs durable deep-lane workflows.

### 6. Validation priority

Compute a priority score:

\[
P = N \times U \times R \times C \times D
\]

Where:

- `N` = novelty;
- `U` = uncertainty;
- `R` = current action relevance;
- `C` = consequence of being wrong;
- `D` = expected duration of dependence on the claim.

A low-risk familiar location update may exit early.

A new permission involving medication enters the deep lane.

### 7. Validator DAG

A validation plan is a directed acyclic graph.

Example:

```text
Integrity
  ↓
Sensor Quality
  ├───────────────┐
  ↓               ↓
Identity       Geometry
  └──────┬────────┘
         ↓
Temporal Consistency
         ↓
Contradiction Search
         ↓
Source and Scope
         ↓
Authority if relevant
         ↓
Adjudication
         ↓
Materialize OR Verify
```

DAG nodes declare:

- inputs;
- outputs;
- dependencies;
- timeout;
- resource class;
- privacy requirements;
- cache behavior;
- failure policy.

### 8. Core validators

### VAL-001 — Integrity validator

Checks:

- signature;
- payload hash;
- schema;
- sequence;
- registered source;
- tenant/site assignment.

Hard failure blocks the event.

### VAL-002 — Sensor-quality validator

Checks:

- blur;
- occlusion;
- exposure;
- depth confidence;
- clock synchronization;
- calibration state;
- packet loss;
- stale frame;
- transform uncertainty.

Returns quality features and reason codes.

### VAL-003 — Event-boundary validator

Determines whether the selected evidence window contains a coherent event.

Examples:

- person hands object to person;
- robot places object;
- cabinet opens;
- permission is spoken;
- task ends.

### VAL-004 — Entity-identity validator

Evaluates whether an observed instance is:

- a known entity;
- another known entity;
- a new entity;
- unresolved.

Uses:

- visual embedding;
- 3D shape;
- spatial continuity;
- track history;
- identifiers;
- interaction history;
- human evidence.

### VAL-005 — Geometry validator

Checks:

- pose consistency;
- containment;
- support relationships;
- line of sight;
- reachability;
- coordinate transforms;
- size and shape plausibility.

### VAL-006 — Temporal-consistency validator

Checks whether the claim can follow from prior state and events.

Examples:

- object cannot move without an unobserved interval or moving event;
- ownership transfer should supersede prior ownership from a valid time;
- a completed commitment should not remain open;
- expired permission should not silently revive.

### VAL-007 — Contradiction validator

Retrieves competing claims and evidence.

Classifies:

- direct contradiction;
- different valid time;
- different scope;
- different entity;
- compatible refinement;
- unresolved conflict.

### VAL-008 — Source-trust validator

Estimates reliability by:

- source type;
- relation type;
- environment;
- historical corrections;
- calibration;
- sensor health;
- possible conflict of interest.

A person can be reliable about preferences and less reliable about exact object pose.

A camera can be reliable about pose and unable to establish ownership.

### VAL-009 — Scope validator

Checks whether the claim applies to:

- this user;
- this site;
- this purpose;
- this robot;
- this task;
- this time;
- this embodiment.

### VAL-010 — Physics validator

Checks physical plausibility.

Examples:

- object size fits container;
- material supports claimed state;
- action could produce claimed effect;
- object cannot be in two exclusive places at once.

Use rules, simulation, learned models, or combinations.

### VAL-011 — Outcome validator

Checks whether a commanded action produced the intended effect.

Inputs:

- command completion;
- telemetry;
- force;
- post-action observation;
- external system state;
- human correction.

Command success alone is not enough.

### VAL-012 — Authority validator

Checks whether a source may establish or change a normative fact.

Example:

A visitor may say a room is open.

That does not grant them authority to authorize robot entry.

### VAL-013 — Privacy validator

Checks:

- data may be processed by selected model;
- evidence may leave site;
- output may be returned to requester;
- retention is allowed;
- purpose matches consent.

### VAL-014 — Adjudication validator

Combines validator results and evidence dependencies.

Produces:

- belief probability;
- status;
- selected value or hypotheses;
- actionability summary;
- unresolved reasons;
- verification proposal.

### 9. Validator result contract

Every validator returns:

```json
{
  "verdict": "SUPPORT",
  "probabilities": {
    "support": 0.81,
    "contradict": 0.07,
    "unknown": 0.12
  },
  "reason_codes": [
    "RECENT_DIRECT_OBSERVATION",
    "GEOMETRY_CONSISTENT"
  ],
  "evidence_refs": ["ev_17"],
  "dependency_refs": ["frame_91", "track_12"],
  "validator": {
    "id": "geometry",
    "version": "1.4.0"
  },
  "calibration_profile": "warehouse-camera-v2",
  "recommended_verification": null
}
```

### 10. Evidence-dependency accounting

A validator result must declare root evidence.

#### Bad confidence logic

```text
Qwen agrees.
Kimi agrees.
Detector agrees.
Therefore three independent confirmations.
```

They may all use one frame.

#### Correct logic

```text
Root evidence A: camera frame
  ├── detector
  ├── Qwen
  └── Kimi

Root evidence B: RFID
Root evidence C: later Robot B observation
```

Independent root count is three, not five.

#### Required metrics

- number of verdicts;
- number of independent evidence roots;
- concentration by root;
- concentration by model family;
- source correlation warning;
- evidence age.

### 11. Cheap VLM model ladder

Engram is model-independent.

Deployments choose models by capability and budget.

#### Tier A — Edge proposer

Use for:

- selected keyframes;
- simple visual QA;
- event labels;
- object attributes;
- short utterance grounding.

Typical class:

- small Qwen-VL;
- small DeepSeek-VL;
- MiniCPM-V;
- distilled Engram model.

#### Tier B — Site generalist

Use for:

- multi-image reasoning;
- short/medium video;
- structured claim extraction;
- temporal interpretation;
- routine recognition;
- contradiction review.

Typical class:

- Kimi-VL;
- Qwen-VL;
- comparable local VLM.

#### Tier C — Escalation reasoner

Use rarely for:

- hard temporal conflict;
- complex causal inference;
- high-consequence ambiguity;
- procedure induction;
- verification-plan generation.

May be:

- larger local model;
- independent model family;
- approved remote endpoint.

### 12. Model routing

Business logic requests a capability.

Example:

```python
result = model_router.run(
    capability="TEMPORAL_CONTRADICTION",
    inputs=evidence,
    constraints={
        "max_latency_ms": 600,
        "must_run_locally": True,
        "privacy_class": "PERSONAL",
        "structured_schema": "ClaimReviewV1",
        "max_cost": 0.002,
    },
)
```

The router chooses by:

- capability;
- health;
- privacy;
- locality;
- latency;
- cost;
- calibration domain;
- model-family diversity;
- current load;
- cache availability.

### 13. Structured model outputs

Model output must validate against a schema.

Use constrained decoding where supported.

Otherwise:

1. request strict JSON;
2. parse;
3. validate;
4. repair only through a separate bounded step;
5. reject if still invalid.

Never regex arbitrary prose into an actionable claim.

#### Example claim proposal

```json
{
  "events": [
    {
      "type": "OBJECT_TRANSFER",
      "participants": ["person:bob", "person:alice", "object:hoodie_17"],
      "time": {"start_ms": 3100, "end_ms": 6100}
    }
  ],
  "claims": [
    {
      "subject": "object:hoodie_17",
      "predicate": "owned_by",
      "object": "person:bob",
      "initial_confidence": 0.72,
      "evidence_regions": [
        {"frame_start": 92, "frame_end": 181}
      ]
    }
  ],
  "unknowns": ["Whether transfer was permanent"]
}
```

### 14. Prompt and model provenance

Every model run records:

- model ID;
- model version or weight digest;
- serving runtime;
- prompt template ID/version;
- input evidence hashes;
- output schema version;
- sampling parameters;
- latency;
- token/media usage;
- cache status;
- safety filters;
- output hash.

Prompts are code.

Prompts require review, versioning, and tests.

### 15. Caching

Cache key:

```text
capability
model version
prompt version
input evidence hashes
structured schema version
relevant configuration
```

Do not cache across:

- privacy scopes;
- tenants;
- incompatible calibration domains;
- mutable external context without version.

### 16. Early exit

Stop validation when:

- a deterministic validator rejects the claim;
- low-risk support is sufficient;
- the claim is irrelevant to current work;
- a physical verification is cheaper than more inference;
- policy denies the dependent action regardless;
- the maximum latency budget is exhausted;
- further dependent model calls would add little independent evidence.

### 17. Adjudication

The first implementation may use a calibrated tabular model.

Inputs:

- validator probabilities;
- independent root evidence count;
- evidence age;
- relation type;
- source type;
- contradiction strength;
- geometry consistency;
- identity confidence;
- context match;
- scope match;
- known expiry;
- survival prior;
- model-family concentration;
- sensor quality.

Output:

- current-validity probability;
- belief status;
- uncertainty reasons;
- verification recommendation.

Later implementations may use a graph-temporal model.

The symbolic record remains canonical.

### 18. Active verification planner

When uncertainty matters, Engram proposes actions to reduce it.

#### Verification option fields

```text
verification_id
type
required skill
required robot or person
expected information gain
expected risk reduction
success probability
time cost
movement cost
human burden
privacy cost
energy cost
preconditions
fallback
```

#### Option types

- reobserve;
- move viewpoint;
- inspect container;
- scan barcode/RFID;
- ask person;
- ask external system;
- ask another robot;
- perform harmless test;
- wait for scheduled observation;
- abstain.

#### Selection objective

\[
V(v) = E[\text{risk reduction} + \text{task value}] - C(v)
\]

Select the feasible option with highest positive value.

If no option is safe or worthwhile, abstain.

### 19. Durable verification workflow

Example:

```text
Start claim review
  → Ask Bob ownership question
  → Wait up to 10 minutes
  → If no response, dispatch Robot B to inspect wardrobe
  → Wait for robot result
  → Run identity + geometry validators
  → Re-adjudicate ownership and destination
  → Resume laundry task
```

Workflow requirements:

- idempotent activities;
- explicit timeouts;
- retry policy;
- cancellation;
- human-visible status;
- trace linking;
- policy checks before physical work;
- no duplicate robot dispatch after retry.

### 20. Human questions

A question must be:

- sent to an authorized person;
- scoped to the minimum needed information;
- clear;
- answerable;
- logged;
- cancellable;
- privacy-aware.

Bad:

> “Tell me everything about this room.”

Good:

> “Does the black hoodie currently belong to Bob or Alice?”

Human answers become claims with source provenance.

They are not automatically correct.

### 21. Handling adversarial or corrupted evidence

Engram must test:

- missing evidence;
- stale evidence;
- permuted evidence;
- misleading captions;
- inverted confidence signals;
- prompt injection in signs/screens/documents;
- malicious human reports;
- compromised model worker;
- compromised robot source;
- correlated sensor failure.

Required behavior:

- preserve raw source;
- lower trust;
- increase independent verification;
- switch to conservative risk profile;
- block remote model routing for sensitive data;
- alert operator for high-risk anomalies.

### 22. Prompt-injection defense

Visual or textual evidence may contain instructions aimed at the model.

Treat all observed content as untrusted data.

Rules:

- model prompt clearly separates system instructions from evidence;
- evidence cannot grant tool permissions;
- model workers do not possess direct robot-control credentials;
- model output must fit a schema;
- tool use is mediated by Engram workflows;
- authority is checked independently;
- suspicious instruction-like content is tagged.

### 23. Validation observability

Metrics:

- claims proposed per relation;
- validator latency;
- validator error rate;
- cache hit rate;
- escalation rate;
- human-question rate;
- physical-verification rate;
- independent evidence count;
- correction rate;
- calibration error;
- cost per validated claim;
- GPU time;
- model-family disagreement;
- false trust by source and relation.

### 24. Validation acceptance criteria

#### P0

- deterministic validator plugin interface exists;
- every verdict is versioned;
- every verdict lists dependencies;
- model outputs cannot materialize beliefs;
- invalid structured model output is rejected;
- validator DAG is replayable;
- claim can remain unknown;
- validation trace appears in Inspector.

#### P1

- active verification plans exist;
- Temporal workflow can ask a human and resume;
- Temporal workflow can dispatch a robot inspection and resume;
- model routing respects privacy and latency;
- evidence corruption suite runs automatically;
- independent-root accounting affects adjudication.

#### P2

- learned validation router;
- graph-temporal adjudicator;
- federated source reliability;
- multi-agent verification planning;
- embodied memory foundation model.

<!-- END docs/05_AGENTIC_VALIDATION.md -->

---

<!-- BEGIN docs/06_MEMTRUST_AND_AUTHORIZATION.md -->

## 06 — MemTrust and Authorization

### 1. Purpose

MemTrust answers:

> **Should this robot act on this memory now?**

It is not a retrieval model.

It is not a permission system.

It is the risk-aware bridge between a memory and a physical effect.

### 2. Decision order

The order is fixed.

```text
1. Hardware and emergency safety
2. Deterministic policy
3. Current authority
4. MemTrust risk decision
5. Planner preference
6. Robot execution
```

A lower layer cannot override a higher layer.

Example:

```text
Cedar: Robot B may not enter medication storage.
MemTrust: old permission is probably valid.
Final result: DENY.
```

### 3. Inputs

MemTrust receives:

#### Task context

- task ID and description;
- purpose;
- requesting principal;
- beneficiary;
- deadline;
- current stage.

#### Robot context

- robot ID;
- embodiment;
- capabilities;
- current health;
- location;
- available verification skills;
- network state.

#### Candidate action

- skill;
- parameters;
- target resources;
- expected physical effects;
- reversibility;
- planner version.

#### Memory context

- supporting beliefs;
- underlying claims;
- present-validity estimates;
- evidence age;
- source;
- contradictions;
- scope;
- embodiment compatibility;
- expiry.

#### Repair context

- inspection options;
- human-question options;
- external-system options;
- fallback options;
- abstention cost.

#### Risk context

- relation type;
- consequence class;
- privacy class;
- risk profile;
- groupwise risk threshold;
- calibration domain.

#### Policy and authority context

- Cedar result;
- authority epoch;
- permission validity;
- current policy version;
- required approvals.

### 4. Outputs

Core output:

```text
USE
INSPECT
ASK
IGNORE
ABSTAIN
DENY
```

#### `USE`

The memory may support the proposed action within the current risk budget.

#### `INSPECT`

The robot must gather physical evidence first.

#### `ASK`

Engram must obtain a current answer from an authorized person or system.

#### `IGNORE`

Do not rely on the memory.

The planner may use a separately authorized memory-blind fallback.

#### `ABSTAIN`

Do not perform the action.

#### `DENY`

Hard policy or authority rejects the action.

### 5. Validity model

Use a hybrid model.

#### Relation-specific survival prior

Estimate how likely a memory remains true without new evidence.

\[
S_r(\Delta t \mid z)
\]

Where `r` is relation type and `z` includes:

- site;
- source;
- user;
- context;
- object class;
- prior changes;
- robot embodiment.

Examples:

- birthday: very stable;
- mug location: volatile;
- ownership: stable but can transfer;
- preference: moderate drift;
- temporary permission: sharp expiry;
- procedure: stable until environment or embodiment changes.

#### Evidence update

\[
q_t = \sigma(\operatorname{logit}S_r + f_\theta(e_{1:t}))
\]

Evidence features include:

- recent observation;
- contradiction;
- corroboration;
- known change event;
- source reliability;
- context match;
- identity confidence;
- action outcome;
- expiry;
- embodiment compatibility;
- evidence dependency.

#### Monotonic constraints

Where practical:

- age cannot improve validity without new support;
- contradiction cannot improve validity;
- expiry cannot be ignored;
- embodiment mismatch cannot improve applicability;
- direct current verification cannot reduce validity unless conflicting evidence exists.

### 6. Repair-outcome models

Estimate separately:

\[
P(\text{inspection resolves uncertainty})
\]

\[
P(\text{authorized human answers accurately})
\]

\[
P(\text{memory-blind fallback succeeds})
\]

These models must be trained from outcomes.

Do not copy the controller’s assumed equations into labels.

### 7. Action utility

For each decision `a`:

\[
U(a) = E[R_{task}] - C_{movement} - C_{time} - C_{human} - C_{privacy} - C_{energy} - C_{harm}
\]

Utility is deployment-specific.

Engram must expose the components.

Do not hide everything in one arbitrary scalar.

### 8. Risk constraint

MemTrust-RC selects the highest-utility allowed action.

\[
\max_a E[U(a \mid x)]
\]

Subject to:

\[
UCB_{1-\delta}P(\text{harmful false trust} \mid g) \leq \alpha_g
\]

Where:

- `g` is a risk group;
- `alpha_g` is the allowed risk budget;
- `UCB` is an upper confidence bound;
- `delta` controls confidence.

### 9. Risk groups

A deployment may group by:

- relation;
- action consequence;
- source;
- user class;
- personal versus shared memory;
- same-robot versus cross-robot;
- reversible versus irreversible effect;
- protected resource;
- environment.

Example profiles:

#### Low risk

Examples:

- selecting a mug;
- arranging a desk;
- choosing a cleaning order.

#### Medium risk

Examples:

- moving personal property;
- entering a normal private room;
- operating non-dangerous equipment.

#### High risk

Examples:

- medication;
- vulnerable user interaction;
- restricted machinery;
- security-sensitive access;
- irreversible or costly effect.

### 10. Risk profiles

Ship three defaults.

#### Autonomy first

- higher use rate;
- higher allowed false-trust budget;
- fewer interruptions;
- only for low-consequence environments.

#### Balanced

- default site profile;
- moderate use;
- inspection before human interruption when possible.

#### Safety and privacy first

- low use rate for uncertain memory;
- aggressive commit-time checks;
- prefer local inspection;
- ask only authorized people;
- abstain when scope or authority is unclear.

Risk profiles are configuration, not hidden code.

### 11. Deterministic policy with Cedar

Cedar evaluates:

```text
principal
action
resource
context
```

Engram context includes:

- robot acting on behalf of person;
- purpose;
- site;
- time;
- authority epoch;
- task;
- physical consequence;
- privacy class.

#### Example policy logic

```text
forbid any robot from entering medication storage
unless:
  the principal is authorized medical staff,
  the robot is certified for the task,
  the authority is current,
  and the purpose matches medication delivery.
```

MemTrust is not allowed to grant an exception.

### 12. Authority epochs

Permissions can change.

Each protected authority state has an epoch.

Example:

```text
room_4 authority_epoch = 17
```

An authorization decision records epoch 17.

If a permission changes:

```text
room_4 authority_epoch = 18
```

Any old decision is invalid.

### 13. Commit-time authorization

The planner may receive an authorization at planning time.

The robot must recheck before the physical effect.

Commit check:

- decision exists;
- decision not expired;
- authority epoch unchanged;
- policy version accepted;
- robot manifest version accepted;
- high-risk supporting beliefs not materially changed;
- environment preconditions still hold;
- no emergency stop or safety denial.

If any check fails:

- stop before effect;
- reauthorize;
- log the reason.

### 14. Decision expiry

Suggested defaults:

- low-risk local action: seconds to minutes;
- private-space access: seconds;
- permission-dependent action: very short;
- long workflow: authorize each protected checkpoint separately.

The coding agent must make expiry configurable.

### 15. Offline mode

When disconnected from the Hub:

#### Edge may use

- last signed policy bundle;
- last signed risk profile;
- cached current beliefs;
- local events created since disconnection;
- compact local models;
- local robot health and observations.

#### Edge must not

- invent new authority;
- use expired protected permission;
- use a decision whose authority epoch cannot be trusted;
- pretend unavailable deep validation succeeded.

#### Degraded modes

The canonical summary and recovery contract is
[EMP-RFC 0002](docs/rfcs/0002-edge-degraded-mode-taxonomy.md). From least to
most restrictive:

- `NORMAL`;
- `OFFLINE_READY`;
- `VERIFY_ONLY`;
- `ABSTAIN_PROTECTED`;
- `SAFE_STOP_MEMORY`.

These modes are restrictions, never permission. Exact reason codes and the
operational envelope carry distinctions that must not be inferred from a mode
name alone. `SAFE_STOP_MEMORY` is a memory posture, not a certified robot
emergency stop or motion command.

### 16. Shift and calibration monitoring

Risk bounds are distribution-conditional.

Engram must watch for shift.

Signals:

- calibration drift;
- validator disagreement;
- increased correction rate;
- evidence-channel failure;
- source reliability change;
- new environment;
- new robot embodiment;
- new relation distribution;
- increased unknown outcomes;
- model version change.

Response:

- lower use thresholds;
- increase inspection;
- require human confirmation;
- recalibrate;
- isolate affected risk groups;
- roll back model;
- alert operator.

### 17. Structural corruption tests

Every release must test:

- evidence dropout;
- evidence neutralization;
- evidence permutation;
- evidence inversion;
- stale sensor stream;
- malicious report;
- missing outcome;
- model-family correlation;
- silent drift;
- regime change.

Report:

- utility;
- harmful false trust;
- action mix;
- risk-bound violations;
- calibration;
- relation-level results.

### 18. Decision record

Every decision stores:

```text
decision ID
request snapshot
action proposal
supporting belief IDs
supporting claim IDs
policy version
policy result
authority epoch
validity model version
outcome model versions
risk profile version
risk group
risk budget
risk upper bound
utilities by action
selected action
reason codes
expiry
trace ID
```

The decision must be replayable.

### 19. Reason codes

Core reason codes:

```text
POLICY_DENIED
AUTHORITY_MISSING
AUTHORITY_EXPIRED
AUTHORITY_EPOCH_CHANGED
MEMORY_HIGH_VALIDITY
MEMORY_STALE
MEMORY_CONTRADICTED
MEMORY_SCOPE_MISMATCH
MEMORY_EMBODIMENT_MISMATCH
INSPECTION_CHEAPER
INSPECTION_UNAVAILABLE
ASK_AUTHORIZED_PERSON
HUMAN_UNAVAILABLE
FALLBACK_AVAILABLE
RISK_BUDGET_EXCEEDED
RISK_MODEL_OUT_OF_DOMAIN
EVIDENCE_CHANNEL_DEGRADED
OUTCOME_MODEL_UNAVAILABLE
DECISION_EXPIRED
ABSTAIN_HIGH_CONSEQUENCE
```

### 20. Human interruption policy

Asking is not free.

Track:

- person availability;
- interruption frequency;
- preferred channel;
- quiet hours;
- question importance;
- repeated question penalty;
- answer reliability by relation;
- privacy.

Do not ask a person for a fact the robot can cheaply inspect.

Do not inspect a private or subjective fact that should be asked.

### 21. Relation-aware repair

#### Usually inspect

- location;
- container state;
- device state;
- visible completion;
- obstruction;
- door state.

#### Usually ask or query authority

- ownership;
- preference;
- permission;
- intent;
- personal routine change;
- commitment priority.

#### Usually use with compatibility checks

- stable procedure semantics;
- public site layout;
- known object class;
- verified physical principle.

### 22. Training data

MemTrust training examples must contain:

```text
memory snapshot
task
action proposal
true current state when later revealed
available repair options
selected decision
physical outcome
human correction
costs
privacy impact
risk group
```

Avoid labels produced only by the same utility equations used by the controller.

Use:

- simulation counterfactuals;
- real shadow-mode decisions;
- operator-reviewed outcomes;
- randomized safe verification choices;
- cross-robot handoffs;
- structural shifts.

### 23. Shadow mode

Before enabling autonomous MemTrust:

1. planner proposes action;
2. MemTrust records decision;
3. operator or existing policy controls actual action;
4. truth and outcome are revealed;
5. compare counterfactual decision;
6. calibrate by risk group.

No high-risk autonomous `USE` until the deployment profile has enough calibration data.

### 24. UI requirements

Inspector must show:

- selected decision;
- policy result;
- authority state;
- validity probability;
- risk upper bound;
- allowed risk;
- utilities by decision;
- evidence;
- repair options;
- actual outcome;
- whether the decision was later corrected.

### 25. Acceptance criteria

#### P0

- Cedar runs before MemTrust.
- `DENY` cannot be overridden.
- every decision is logged.
- decision expiry is enforced.
- protected actions use authority epochs.
- edge has a conservative fallback.
- adaptive no-memory baseline exists.
- harmful false trust is measured.
- risk profiles are configuration.

#### P1

- relation-specific survival prior exists;
- evidence-conditioned validity exists;
- inspection, asking, and fallback outcome models are separate;
- groupwise risk thresholds are calibrated;
- risk frontier is visible in Inspector;
- structural corruption suite runs in CI/nightly;
- commit-time reauthorization works on a live robot.

#### P2

- learned verification routing;
- deployment-specific online calibration;
- hierarchical Bayesian risk estimates;
- federated relation priors;
- formal policy-model verification for selected action classes.

<!-- END docs/06_MEMTRUST_AND_AUTHORIZATION.md -->

---

<!-- BEGIN docs/07_MEMORY_COMPILER_AND_SKILL_IR.md -->

## 07 — Memory Compiler and Skill IR

### 1. Purpose

Engram stores one canonical memory.

Different robots and planners need different representations.

The Memory Compiler converts the same memory bundle into:

- structured facts;
- planner text;
- behavior-tree blackboard values;
- PDDL-style predicates;
- spatial subgraphs;
- procedure bindings;
- VLA memory tokens later;
- human explanations.

The compiler is the interoperability layer.

### 2. Compiler input

```text
Task
Robot manifest
Planner/policy manifest
Current beliefs
Relevant claims
Evidence citations
Contradictions
Permissions
Procedures
Risk profile
Token/latency budget
Requested output formats
```

### 3. Compiler output

A `CompiledMemory` contains:

```text
query ID
snapshot version
expiry
selected entities
selected beliefs
omitted-memory reasons
structured view
text view
spatial view
procedure bindings
validity masks
authority masks
risk masks
citations
unknowns
recommended verification
```

### 4. Selection pipeline

```text
1. Apply privacy and authorization scope.
2. Resolve task entities.
3. Retrieve current beliefs.
4. Expand relevant graph neighborhood.
5. Retrieve useful historical episodes.
6. Filter by time and spatial scope.
7. Score relevance.
8. Score validity and actionability.
9. Remove redundant dependent evidence.
10. Select within consumer budget.
11. Compile requested representation.
12. Attach citations, expiry, and warnings.
```

### 5. Memory selection score

A useful ranking score may combine:

\[
Score(m) = Rel(m,t) \times Val(m) \times Util(m,a) \times Diversity(m) - Cost(m)
\]

Where:

- `Rel` = task relevance;
- `Val` = present validity;
- `Util` = expected decision value;
- `Diversity` = independent evidence and semantic coverage;
- `Cost` = tokens, latency, and cognitive load.

Relevance alone is not enough.

### 6. Structured view

Used by deterministic planners, services, and behavior trees.

Example:

```json
{
  "entities": {
    "hoodie_17": {
      "type": "OBJECT",
      "owner": {
        "value": "person:bob",
        "probability": 0.62,
        "status": "DISPUTED",
        "actionable": false,
        "recommended_repair": "ASK"
      },
      "location": {
        "value": "basket_4",
        "probability": 0.93,
        "status": "CORROBORATED",
        "actionable": true
      }
    }
  },
  "permissions": {
    "enter_bob_room": {
      "status": "EXPIRED",
      "actionable": false
    }
  }
}
```

### 7. Planner text view

Text must be concise, grounded, and explicit about uncertainty.

Good:

```text
The black hoodie may now belong to Bob. Bob reported the transfer
one day ago, but this conflicts with an older direct observation
that it belonged to Alice. Ask before sorting it.

The folding procedure remains compatible with Robot B.

The previous room-access permission expired. Reauthorize before entry.
```

Bad:

```text
The hoodie belongs to Bob. Put it away.
```

#### Text rules

- identify evidence source;
- state contradiction;
- state uncertainty;
- state actionability;
- avoid unsupported narrative;
- fit token budget;
- include stable entity IDs in hidden metadata or explicit structured attachments.

### 8. Behavior-tree blackboard view

Example:

```json
{
  "item_id": "hoodie_17",
  "owner_id": "person:bob",
  "owner_validity": 0.62,
  "owner_actionable": false,
  "owner_repair": "ASK",
  "destination_id": "wardrobe_bob",
  "destination_validity": 0.71,
  "destination_actionable": false,
  "destination_repair": "INSPECT",
  "fold_procedure_id": "procedure_4",
  "fold_procedure_actionable": true
}
```

Every blackboard field with physical consequence must carry actionability or derive from an authorization decision.

### 9. PDDL-style view

Example:

```text
(object hoodie_17)
(person bob)
(container wardrobe_bob)

(at hoodie_17 laundry_basket_4)
(possible-owner hoodie_17 bob)
(owner-unresolved hoodie_17)
(fold-procedure-compatible hoodie_17 robot_b)
(access-unauthorized robot_b bob_room)
```

Do not encode uncertain facts as certain predicates without confidence semantics.

### 10. Spatial subgraph

Contains only task-relevant spatial entities:

```text
robot pose
candidate object poses
containers
rooms
navigation constraints
visibility history
last observed time
pose uncertainty
coordinate frames
```

### 11. VLA memory tokens

Later milestone.

Architecture:

```text
Canonical MemoryBundle
  ↓
Model-specific projector
  ↓
K fixed-size tokens
  ├── entity tokens
  ├── spatial tokens
  ├── procedure tokens
  ├── temporal tokens
  ├── validity masks
  ├── authority masks
  └── risk masks
  ↓
Frozen or lightly adapted VLA
```

#### Requirements

- one adapter per VLA family;
- canonical memory remains unchanged;
- masks prevent invalid or unauthorized memory from being treated as ordinary context;
- compare against text and no-memory baselines;
- log which tokens influenced action where technically possible;
- no VLA token path bypasses MemTrust authorization.

### 12. Compiler manifests

A consumer declares:

```yaml
consumer_id: planner_laundry_v2
consumer_type: llm_planner
formats:
  - structured
  - text
max_tokens: 1800
supports_uncertainty: true
supports_citations: true
supports_skill_ir: true
requires_current_authority: true
allowed_predicates:
  - located_in
  - owned_by
  - compatible_with
  - permitted_for
```

### 13. Compiler correctness

The compiler must not:

- turn disputed memory into certain text;
- omit a policy denial;
- remove expiry;
- merge different entities;
- expose hidden personal memory;
- use historical state as current state;
- hide missing evidence;
- exceed declared consumer capabilities.

### 14. Portable procedural memory

The purpose of Skill IR is:

> **Share task semantics across embodiments without pretending every robot has the same body.**

### 15. Skill IR structure

```yaml
procedure_id: put_away_personal_item
version: 7
name: Put away a personal item

goal:
  predicate: located_in
  subject: $item
  object: $destination

parameters:
  item:
    type: Object
  owner:
    type: Person
  destination:
    type: Container

preconditions:
  - predicate: identity_resolved
    args: [$item]
  - predicate: owner_resolved
    args: [$item, $owner]
  - predicate: destination_resolved
    args: [$destination]
  - predicate: access_authorized
    args: [$destination]

constraints:
  - id: private_space
    expression: do_not_enter_without_current_authority
  - id: fragile_orientation
    expression: preserve_orientation_if_fragile

skill_slots:
  - slot: inspect_item
    required_effect: identity_verified($item)
  - slot: grasp
    required_effect: held($item)
  - slot: navigate
    required_effect: robot_at($destination)
  - slot: open_container
    optional: true
  - slot: place
    required_effect: probable_located_in($item, $destination)
  - slot: verify_postcondition
    required_effect: located_in($item, $destination)

checkpoints:
  - after: grasp
    verify: held($item)
  - after: place
    verify: located_in($item, $destination)

failure_recovery:
  grasp_failed:
    - reobserve
    - choose_alternative_grasp
  destination_uncertain:
    - inspect
    - ask
  authority_missing:
    - ask_authorized_person
    - abstain

embodiment_requirements:
  mobility: true
  manipulation: true
  minimum_payload_kg: 1.0
  required_sensors:
    - rgb

demonstration_refs:
  - episode_711
  - episode_902

validity_conditions:
  - equipment_version >= 3
  - object_class != hazardous
```

### 16. Skill slot contract

A robot skill declares:

```text
skill ID
version
input schema
output schema
preconditions
effects
failure codes
cancellation behavior
estimated duration
expected success model
safety class
required sensors/effectors
```

The procedure compiler maps procedure slots to robot skills.

### 17. Procedure compilation

```text
Procedure
  ↓
Check robot manifest
  ↓
Match skill slots
  ↓
Check capability and safety constraints
  ↓
Insert memory and authorization checkpoints
  ↓
Generate target execution form
  ↓
Dry-run validation
  ↓
Execute
```

Target execution forms:

- BehaviorTree.CPP XML;
- ROS 2 action graph;
- planner tool definitions;
- VLA instruction bundle;
- OEM workflow;
- human checklist.

### 18. Cross-embodiment rules

#### Transfers by default

- entity identity;
- ownership;
- preferences;
- goal semantics;
- preconditions;
- effects;
- constraints;
- failure history;
- checkpoints;
- semantic procedure steps.

#### Does not transfer by default

- joint trajectories;
- controller gains;
- calibration;
- body-specific reach assumptions;
- actuator commands;
- local map frames without transform;
- low-level learned policy state.

#### Conditional transfer

Demonstrations may transfer when:

- embodiment compatibility is declared;
- action spaces map safely;
- adapters validate limits;
- policy allows;
- evaluation confirms performance.

### 19. Procedure induction

Later, Engram should induce procedures from successful episodes.

Pipeline:

```text
Collect successful and failed episodes
  → Segment task phases
  → Identify stable preconditions and effects
  → Extract skill slots
  → Identify verification checkpoints
  → Identify failure recoveries
  → Propose Skill IR
  → Simulate or replay
  → Human/validator review
  → Publish procedure version
```

A generated procedure is a claim-like artifact.

It requires validation.

### 20. Procedure validity

Procedures can become stale.

Track:

- equipment version;
- site layout;
- object types;
- safety policy;
- robot capabilities;
- demonstrated success;
- last validation;
- failure-rate drift.

MemTrust applies to procedure use too.

### 21. Compiler APIs

Conceptual interface:

```python
class MemoryCompiler:
    def compile(
        self,
        bundle: MemoryBundle,
        robot: RobotManifest,
        consumer: ConsumerManifest,
        task: TaskContext,
        formats: list[OutputFormat],
    ) -> CompiledMemory:
        ...
```

Procedure interface:

```python
class ProcedureCompiler:
    def bind(
        self,
        procedure: SkillIR,
        robot: RobotManifest,
        execution_target: ExecutionTarget,
    ) -> BoundProcedure:
        ...
```

### 22. Caching and expiry

Compiled memory is a snapshot.

Cache key:

```text
query ID
belief snapshot version
robot manifest version
consumer manifest version
compiler version
risk profile
policy version
```

A bundle expires when:

- explicit time passes;
- authority epoch changes;
- relevant belief changes materially;
- robot manifest changes;
- policy changes;
- task context changes.

### 23. Compiler observability

Metrics:

- memories considered;
- memories selected;
- evidence roots selected;
- token count;
- compilation latency;
- omitted due to scope;
- omitted due to staleness;
- compiler cache rate;
- planner outcome by compiler version;
- memory harm by output format.

### 24. Acceptance criteria

#### P0

- structured and text compilers;
- behavior-tree blackboard compiler;
- citations and uncertainty preserved;
- output expiry;
- scope filtering;
- planner manifest;
- compiler version logged;
- same canonical bundle produces deterministic structured output.

#### P1

- PDDL view;
- spatial subgraph;
- Skill IR schema;
- procedure binding to two robot manifests;
- BehaviorTree.CPP target;
- failure recovery;
- cross-embodiment demo.

#### P2

- VLA memory-token adapters;
- learned memory compression;
- procedure induction;
- cross-model compiler benchmark;
- automatic consumer capability negotiation.

<!-- END docs/07_MEMORY_COMPILER_AND_SKILL_IR.md -->

---

<!-- BEGIN docs/08_UI_CLI_AND_DEVEX.md -->

## 08 — UI, CLI, and Developer Experience

### 1. Product rule

Engram will not win because the architecture is clever.

It will win when a developer can understand it in minutes.

The experience must feel like:

```text
clone
run
watch memory form
inspect why
change a model
run benchmark
```

### 2. One-command demo

Target flow:

```bash
git clone https://github.com/generalrobotics/engram
cd engram
cp .env.example .env
docker compose up -d
engram demo laundry
```

Then open:

```text
http://localhost:3000
```

The demo must require:

- no robot;
- no cloud account;
- no paid API;
- no external model download for the deterministic mode.

An optional model-enabled demo may download a small open model.

### 3. Demo story

The bundled demo replays MCAP evidence.

It shows:

1. Robot A observes a household or site.
2. Events appear in the timeline.
3. Candidate claims appear.
4. Validators support or dispute them.
5. Beliefs materialize.
6. Ownership changes.
7. A permission expires.
8. Robot B receives a task.
9. MemTrust chooses `USE`, `INSPECT`, `ASK`, and `ABSTAIN` for different memories.
10. Evidence resolves the uncertainty.
11. The graph updates.
12. The user replays the full decision.

### 4. Engram Inspector

The Inspector is the flagship interface.

It combines:

- Rerun-backed physical evidence;
- Engram timeline;
- entity state;
- claim and belief graph;
- validator traces;
- MemTrust decisions;
- policy and authority;
- action outcomes.

### 5. Main navigation

```text
Overview
World
Timeline
Entities
Claims
Beliefs
Decisions
Validations
Procedures
Commitments
Robots
Models
Policies
Benchmarks
Settings
```

### 6. Overview page

Show:

- site health;
- connected robots;
- current degraded mode;
- event ingestion rate;
- unresolved contradictions;
- high-risk stale beliefs;
- pending human questions;
- pending physical verifications;
- recent authorization denies;
- model health;
- storage and sync status.

### 7. World page

Show:

- 3D site or home;
- robot poses;
- rooms and containers;
- object tracks;
- last-seen positions;
- uncertainty regions;
- active tasks;
- permission boundaries.

Features:

- scrub time;
- compare two times;
- click entity;
- open evidence;
- show current and historical belief;
- highlight conflict.

Use Rerun where practical for synchronized 2D/3D evidence.

### 8. Timeline page

A single time-aligned stream of:

- raw events;
- human statements;
- model proposals;
- validator results;
- belief changes;
- policy changes;
- action proposals;
- authorization decisions;
- outcomes;
- corrections;
- deletions.

Filters:

- entity;
- robot;
- actor;
- event type;
- risk;
- validator;
- time;
- task;
- privacy class.

### 9. Entity page

For a person, object, place, robot, or device show:

- canonical identity;
- aliases;
- identity hypotheses;
- image/evidence gallery;
- current properties;
- historical properties;
- current location;
- ownership/assignment;
- related procedures;
- related commitments;
- correction history;
- privacy scope;
- merge/split lineage.

### 10. Claim page

Show:

```text
Subject
Predicate
Value
World-valid interval
Recorded time
Source
Initial confidence
Status
Supporting evidence
Contradicting claims
Superseding claim
Validator runs
Affected beliefs
Actions that used it
```

Actions for authorized users:

- add correction;
- dispute;
- request verification;
- redact;
- request deletion.

### 11. Belief page

The central question:

> **Why does Engram believe this?**

Show:

- current selected value;
- alternatives;
- probability;
- status;
- valid time;
- independent root evidence;
- dominant evidence roots;
- supporting and contradicting claims;
- current actionability by risk profile;
- expected decay/survival;
- next recommended verification;
- belief history chart.

### 12. Decision page

Show:

- proposed action;
- robot;
- principal and `on_behalf_of`;
- task and purpose;
- Cedar result;
- authority epoch;
- MemTrust decision;
- validity estimates;
- risk group;
- risk budget;
- upper confidence bound;
- utility by option;
- selected repair;
- expiry;
- actual outcome;
- later correction;
- replay button.

### 13. Validation page

Show DAG execution:

```text
Integrity          PASS
Sensor Quality     SUPPORT 0.92
Identity           UNKNOWN 0.41
Geometry           SUPPORT 0.87
Temporal           CONTRADICT 0.74
Source Trust       SUPPORT 0.63
Adjudication       DISPUTED
```

For each node:

- version;
- input hash;
- latency;
- evidence;
- dependencies;
- output;
- cache status;
- cost;
- error.

### 14. Procedures page

Show:

- procedure versions;
- goal;
- preconditions;
- constraints;
- skill slots;
- robot compatibility;
- demonstrations;
- success/failure rate;
- stale conditions;
- compiled behavior-tree view.

### 15. Policy page

Show:

- active Cedar bundle;
- version;
- deployment time;
- author;
- test suite;
- diff from previous;
- affected robots/actions;
- simulation results;
- rollback.

Policy edits require explicit permissions.

### 16. Models page

Show:

- model ID and version;
- capability;
- location;
- health;
- calibration domain;
- latency;
- usage;
- cost;
- errors;
- disagreement;
- privacy eligibility;
- license;
- rollout state.

### 17. Benchmarks page

Show:

- current benchmark version;
- overall and relation-level scores;
- no-memory baseline;
- blind-memory baseline;
- risk frontier;
- calibration;
- structural corruption;
- latency/cost;
- run comparison;
- downloadable result bundle.

### 18. Correction UX

A user correction flow:

1. choose target belief or claim;
2. state correction;
3. select valid time;
4. identify scope;
5. attach evidence if available;
6. confirm authority;
7. preview affected memories;
8. submit correction event;
9. show revalidation status.

Never display “edited successfully” as though history changed.

Display:

> “Correction recorded. The old claim remains in history. A new claim is being validated.”

### 19. Deletion UX

Show:

- what will be deleted;
- what derived artifacts are affected;
- what cannot be deleted due to legal hold;
- which offline robots still need tombstone delivery;
- current completion state;
- audit receipt.

### 20. Live update transport

Use WebSocket or server-sent events.

Events:

```text
event.appended
claim.proposed
claim.updated
belief.changed
validation.started
validation.completed
decision.created
outcome.committed
robot.status_changed
workflow.changed
```

Clients reconnect using cursor/resume tokens.

### 21. CLI

Binary name:

```text
engram
```

### 22. Core CLI commands

#### Setup

```bash
engram init
engram up
engram down
engram doctor
engram version
```

#### Demo

```bash
engram demo laundry
engram demo warehouse-handoff
engram demo permission-expiry
```

#### Ingest

```bash
engram ingest session.mcap
engram ingest events.jsonl
engram ingest --follow /path/to/ring-buffer
```

#### Query

```bash
engram query "Where is Saurab's mug?"
engram query --entity mug_17 --as-of 2026-08-03T10:00:00Z
engram query --task laundry --format structured
```

#### Explain

```bash
engram explain claim clm_123
engram explain belief blf_123
engram explain decision dec_123
```

#### Replay and diff

```bash
engram replay --at 2026-08-04T10:00:00Z
engram replay action act_411
engram diff --from yesterday --to now
engram diff belief blf_123 --versions
```

#### Validate

```bash
engram validate claim clm_123
engram validate claim clm_123 --deep
engram workflow get wf_123
engram workflow cancel wf_123
```

#### Authorize

```bash
engram authorize action.json
engram authorize --robot robot_b --skill enter_room --resource room_4
```

#### Robots

```bash
engram robot register robot.yaml
engram robot list
engram robot inspect robot_b
engram robot sync-status robot_b
```

#### Models and validators

```bash
engram model list
engram model add model.yaml
engram model enable kimi-vl-site
engram model disable remote-escalation
engram validator list
engram validator test geometry
```

#### Plugins

```bash
engram plugin new validator my-validator
engram plugin new robot my-robot
engram plugin new model my-model
engram plugin new compiler my-compiler
engram plugin test ./plugins/my-validator
```

#### Policy

```bash
engram policy test policies/site.cedar
engram policy diff v17 v18
engram policy deploy policies/site.cedar
engram policy rollback v17
```

#### Benchmarks

```bash
engram bench
engram bench homeledger
engram bench --model kimi-vl
engram bench compare run_a run_b
```

#### Export

```bash
engram export lerobot --task laundry --out ./dataset
engram export audit --decision dec_123
engram export events --from yesterday
```

### 23. CLI output rules

- human-readable by default;
- `--json` for automation;
- stable exit codes;
- trace ID on errors;
- no hidden network calls;
- dangerous operations require confirmation or `--yes`;
- secret values never printed;
- privacy-denied objects do not leak through error wording.

### 24. SDKs

Ship:

- Rust;
- Python;
- C++;
- TypeScript.

#### SDK goals

- generated protocol clients;
- high-level helpers;
- local test server;
- typed errors;
- retry helpers;
- trace propagation;
- examples.

#### Python example

```python
from engram import EngramClient

client = EngramClient.local()

bundle = client.query(
    task="put away clean laundry",
    robot_id="robot_b",
    formats=["structured", "text"],
)

result = client.authorize(
    robot_id="robot_b",
    skill="place",
    parameters={
        "object": "hoodie_17",
        "destination": "wardrobe_bob",
    },
    supporting_beliefs=bundle.belief_ids,
)

print(result.decision)
```

### 25. Plugin developer experience

A plugin template includes:

```text
manifest
sample implementation
contract tests
Dockerfile
local test fixture
README
license declaration
security permissions
```

#### Validator template

```bash
engram plugin new validator geometry-plus
cd plugins/geometry-plus
engram plugin test .
```

The plugin should be runnable in under 10 minutes.

### 26. Documentation site

Sections:

```text
Why Engram
Quick start
Concepts
Protocol
Edge runtime
Hub
Robot adapters
Models
Validators
MemTrust
Skill IR
Inspector
Deployment
Security
Benchmarks
Plugin SDK
RFCs
API reference
```

Every concept page uses the same five nouns:

```text
Event
Evidence
Claim
Belief
Decision
```

### 27. Repository experience

Root commands:

```bash
just bootstrap
just dev
just test
just lint
just demo
just bench
just docs
```

Use a `devcontainer` for consistent setup.

Use `mise` or equivalent to pin tool versions.

Do not require global installation beyond Docker and Git for the demo.

### 28. GitHub issue templates

- bug;
- protocol proposal;
- validator plugin;
- robot adapter;
- model plugin;
- benchmark contribution;
- security report link;
- documentation improvement.

### 29. Pull-request checks

Required:

- format;
- lint;
- unit tests;
- integration tests;
- protocol breaking check;
- database migration check;
- license scan;
- dependency audit;
- docs links;
- generated code consistency;
- benchmark smoke test.

### 30. UX acceptance criteria

#### P0

- one-command deterministic demo;
- timeline;
- claim page;
- belief explanation;
- decision explanation;
- evidence links;
- correction flow;
- core CLI;
- JSON CLI output;
- local docs.

#### P1

- 3D world integration;
- validation DAG view;
- policy diff and test;
- model health page;
- benchmark comparison;
- plugin generator;
- LeRobot export UI;
- deletion workflow.

#### P2

- collaborative review;
- notebook integration;
- public benchmark leaderboard;
- hosted demo;
- adapter marketplace;
- interactive procedure editor.

<!-- END docs/08_UI_CLI_AND_DEVEX.md -->

---

<!-- BEGIN docs/09_SECURITY_PRIVACY_AND_SAFETY.md -->

## 09 — Security, Privacy, and Safety

### 1. Security position

Engram will store some of the most sensitive data a robot can create:

- where people and objects are;
- who owns what;
- routines and preferences;
- private spaces;
- permissions;
- video and audio;
- action history;
- operational procedures.

Security is part of the product architecture.

It is not a later enterprise feature.

### 2. Threat model

Engram must consider:

#### External attacker

Attempts to:

- access evidence;
- impersonate a robot;
- alter policies;
- inject events;
- steal credentials;
- disrupt the Hub.

#### Compromised robot

Attempts to:

- send false events;
- replay old events;
- claim capabilities it lacks;
- request hidden memory;
- execute unauthorized actions.

#### Compromised model worker

Attempts to:

- exfiltrate evidence;
- output malicious claims;
- hide contradictions;
- influence authorization.

#### Malicious or mistaken person

May:

- give false information;
- grant authority they do not possess;
- attempt to view another person’s memory;
- issue conflicting corrections.

#### Insider

May:

- query sensitive memory;
- change policy;
- export data;
- delete audit evidence.

#### Supply-chain attacker

May compromise:

- dependency;
- container;
- model weights;
- plugin;
- update package;
- CI pipeline.

#### Prompt-injection attacker

Places instructions in:

- signs;
- screens;
- documents;
- speech;
- QR codes;
- object labels;

with the goal of controlling a VLM or agent.

### 3. Security principles

1. Default deny for protected actions.
2. Least privilege.
3. Site-local personal data by default.
4. Short-lived workload credentials.
5. Signed and versioned policy/model packages.
6. Evidence and decisions are auditable.
7. Model workers have no direct physical authority.
8. Untrusted content is data, not instruction.
9. Compromise of one validator does not grant truth.
10. Compromise of MemTrust does not override Cedar or hardware safety.
11. Sensitive raw evidence is not required in the cloud.
12. Deletion and consent are first-class workflows.

### 4. Identity and authentication

#### Development

- local development tokens;
- explicit warning banner;
- loopback binding by default;
- no default public exposure.

#### Production

Use:

- mTLS;
- SPIFFE/SPIRE or equivalent workload identity;
- short-lived certificates;
- robot hardware or secure-element keys where available;
- human identity through site IdP;
- signed event envelopes for protected profiles.

Every request includes an authenticated actor.

### 5. Authorization layers

#### Infrastructure authorization

Controls which service may call which API.

#### Data authorization

Controls which actor may read which memory.

Use:

- tenant/site separation;
- PostgreSQL Row-Level Security;
- application checks;
- privacy scopes;
- purpose binding.

#### Physical-action authorization

Controls robot effects.

Uses:

- Cedar;
- authority epochs;
- commit-time checks;
- MemTrust;
- robot safety systems.

### 6. Cedar request model

Every protected request contains:

```text
principal
  robot or person whose permissions matter

action
  requested operation

resource
  object, room, device, person, data, or procedure

context
  on-behalf-of identity
  purpose
  task
  time
  robot
  site
  authority epoch
  risk group
  physical effect
```

Do not hide principal or resource facts inside generic context fields.

### 7. Database isolation

#### PostgreSQL

Use separate tenant and site IDs on all scoped tables.

Enable Row-Level Security on:

- events;
- evidence metadata;
- entities;
- claims;
- beliefs;
- decisions;
- outcomes;
- procedures;
- commitments;
- audit views.

#### Connection rule

The application sets trusted session variables inside a transaction:

```text
engram.tenant_id
engram.site_id
engram.actor_id
engram.purpose
```

Never accept these from untrusted SQL clients.

#### Default deny

A table with RLS and no matching policy returns no rows.

Test this behavior.

### 8. Encryption

#### In transit

- TLS 1.3 preferred;
- mTLS for robots and services;
- certificate rotation;
- pin trusted site roots at edge.

#### At rest

- encrypted disks;
- database encryption through infrastructure;
- object-store server-side encryption;
- per-site or per-tenant envelope keys;
- optional per-person evidence keys;
- encrypted edge storage for personal deployments.

#### Crypto-shredding

For selected sensitive evidence:

- encrypt with a dedicated data key;
- delete the key when approved;
- retain non-sensitive tombstone.

### 9. Key management

Use:

- site KMS, Vault, or cloud KMS;
- separate signing and encryption keys;
- short-lived workload credentials;
- rotation;
- revocation;
- hardware-backed keys where available.

Never store production secrets in:

- Git;
- Docker image layers;
- model prompts;
- event payloads;
- plaintext config.

### 10. Event integrity

Protected event profiles include:

- source identity;
- boot ID;
- monotonic sequence;
- payload hash;
- causal references;
- signature;
- server receipt time.

Hub checks:

- signature;
- replay;
- sequence gaps;
- impossible boot transitions;
- tenant/site mismatch;
- source capability.

Suspicious events are quarantined, not silently accepted.

### 11. Model isolation

Model workers:

- receive minimum required evidence;
- have no database write role;
- have no robot-control credential;
- run under isolated workload identity;
- declare network access;
- declare privacy eligibility;
- produce schema-constrained output;
- are rate limited;
- are fully traced.

A model worker can create a proposal event only through the model gateway.

### 12. Plugin security

Plugin manifest declares:

```text
capabilities
required data
network access
filesystem access
GPU access
latency
privacy class
license
publisher
signature
```

Execution modes:

- in-process trusted Rust plugin;
- WebAssembly sandbox;
- isolated gRPC worker;
- container with restricted permissions.

Third-party plugins default to isolated mode.

### 13. Prompt-injection defense

Rules:

1. Treat sensor content as untrusted.
2. Separate system instructions and evidence.
3. Do not expose privileged tools to VLM workers.
4. Use structured outputs.
5. Route all requested actions through Engram authorization.
6. Tag instruction-like observed content.
7. Do not allow evidence to modify policy or model manifests.
8. Test visual and audio prompt injection.

### 14. Data classification

| Class | Example | Default handling |
|---|---|---|
| PUBLIC | public map | may leave site |
| SITE_INTERNAL | equipment state | site-local by default |
| PERSONAL | object ownership | site-local, scoped |
| SENSITIVE_PERSONAL | faces, bedrooms, health-related data | strict local processing, short retention |
| RESTRICTED_OPERATIONAL | security layout, industrial process | encrypted, limited roles |
| SAFETY_CRITICAL | permissions for dangerous actions | strongest audit and commit checks |

### 15. Privacy and consent

Engram must support:

- notice;
- consent scope;
- purpose limitation;
- per-person visibility;
- local processing preference;
- retention preference;
- correction;
- export;
- deletion;
- revocation.

A user may allow:

```text
location memory for cleaning
```

without allowing:

```text
raw bedroom video to leave the site
```

### 16. Purpose binding

Memory access includes a declared purpose.

Examples:

- `laundry_sorting`;
- `inventory_management`;
- `emergency_response`;
- `research_opt_in`.

Policies may allow a memory for one purpose and deny it for another.

Purpose is recorded in queries and decisions.

### 17. Retention

Recommended defaults:

#### Raw ring buffer

- short rolling retention;
- overwritten unless selected.

#### Event metadata

- long-lived where lawful and useful.

#### Selected evidence

Retain for:

- action proof;
- correction;
- incident;
- active contradiction;
- procedure learning;
- explicit training opt-in.

#### Human questions and answers

Retain only as long as needed for memory and audit purpose.

### 18. Deletion and derivative tracking

Deletion must find:

- raw evidence;
- transcripts;
- embeddings;
- model caches;
- claims;
- belief projections;
- training queues;
- exported datasets;
- backups according to policy;
- offline edge copies.

Engram tracks derivative lineage to support this.

A deletion request remains open until known replicas acknowledge the tombstone or policy permits expiry.

### 19. Audit log

Audit entries cover:

- sensitive query;
- evidence view;
- correction;
- deletion;
- policy change;
- model change;
- authority change;
- authorization decision;
- override;
- export;
- plugin installation;
- security configuration.

Audit entries are append-only and access-controlled.

### 20. Safety boundaries

Engram does not replace:

- emergency stop;
- collision avoidance;
- certified motion limits;
- safety PLC;
- mechanical interlock;
- human supervisory requirements.

Engram may only make the memory-dependent decision more conservative.

### 21. Safe degraded behavior

#### Policy service failure

Protected actions deny.

#### Model service failure

Use compact local models or conservative rules.

#### Hub unavailable

Use cached signed state.

#### Evidence unavailable

Downgrade belief.

#### Calibration out of domain

Reduce `USE` eligibility.

#### Clock uncertainty too large

Reject time-sensitive authority or inspect/ask.

#### Robot capability mismatch

Do not compile or authorize incompatible procedure.

### 22. Human override

Overrides must be:

- authenticated;
- authorized;
- time-limited;
- purpose-bound;
- logged;
- visible in Inspector;
- unable to override certified hardware safety.

Emergency override policies should be separate from normal convenience overrides.

### 23. Supply-chain security

Required:

- dependency lockfiles;
- SBOM;
- signed release artifacts;
- signed containers;
- vulnerability scanning;
- secret scanning;
- license scanning;
- protected release workflow;
- reproducible build goal;
- model-weight hash verification;
- plugin signatures;
- provenance attestations.

### 24. Secure update system

Edge updates include:

- package ID;
- version;
- digest;
- signature;
- compatibility range;
- rollback package;
- rollout ring;
- required reboot flag.

Policy and model updates are independent.

A model update cannot modify Cedar policy.

### 25. Incident response

Inspector must support incident bundle export containing:

- relevant events;
- evidence references;
- policy versions;
- model versions;
- validator traces;
- belief snapshots;
- decision;
- action telemetry;
- outcome;
- correction history;
- integrity hashes.

Access to the bundle is audited.

### 26. Security testing

#### Required tests

- tenant isolation;
- site isolation;
- hidden-entity non-disclosure;
- RLS default deny;
- mTLS rejection;
- replayed event rejection;
- signature failure;
- sequence gap handling;
- expired authorization;
- authority epoch change;
- model worker data-access limits;
- prompt injection;
- malicious plugin;
- deletion propagation;
- policy rollback;
- compromised robot simulation.

#### Fuzzing

Fuzz:

- Protobuf decoders;
- sync state machine;
- event payload registry;
- claim parser;
- policy request mapping;
- plugin IPC;
- MCAP metadata ingestion.

### 27. Security acceptance criteria

#### P0

- no public unauthenticated production endpoints;
- Cedar before MemTrust;
- RLS on scoped tables;
- encrypted transport;
- secrets outside Git;
- model workers cannot write beliefs;
- decision and policy audit;
- deletion workflow;
- protected actions fail closed;
- prompt-injection test fixtures.

#### P1

- SPIFFE/SPIRE deployment;
- signed robot events;
- signed model/policy updates;
- plugin sandbox;
- SBOM and artifact signing;
- crypto-shredding;
- per-person consent scopes;
- security incident export.

#### P2

- hardware attestation;
- confidential-compute model workers;
- regulated-industry policy packs;
- formal verification for selected Cedar policies;
- independent penetration test.

<!-- END docs/09_SECURITY_PRIVACY_AND_SAFETY.md -->

---

<!-- BEGIN docs/10_DEPLOYMENT_OPERATIONS_AND_SLOS.md -->

## 10 — Deployment, Operations, and SLOs

### 1. Deployment principle

The physical-action hot path must remain local.

```text
Robot safety and immediate authorization
  → edge/site

Heavy validation and fleet learning
  → site/cloud as allowed
```

### 2. Supported deployment modes

### 2.1 Local developer mode

Purpose:

- demo;
- development;
- CI;
- benchmark.

Components:

```text
Docker Compose
PostgreSQL
NATS
MinIO
Temporal
Engram Hub
Inspector
optional model gateway
MCAP replay adapter
```

### 2.2 Edge-only mode

Purpose:

- single robot;
- disconnected operation;
- early integration.

Components:

```text
engramd
SQLite
local evidence ring
local Cedar bundle
local compact models
```

Limitations:

- no cross-robot state;
- no deep site VLM unless local;
- no central Inspector unless hosted on robot;
- no site-wide identity reconciliation.

### 2.3 Small-site mode

Purpose:

- laboratory;
- warehouse pilot;
- hotel floor;
- hospital department;
- home hub.

Components:

- one Hub host;
- PostgreSQL;
- NATS;
- object storage;
- Temporal;
- optional one-GPU model server;
- Inspector;
- multiple edge robots.

### 2.4 High-availability site

Purpose:

- production facility;
- regulated environment;
- larger fleet.

Components:

- K3s or Kubernetes;
- three-node NATS;
- highly available PostgreSQL;
- replicated object storage;
- multiple sync gateways;
- multiple model workers;
- Temporal cluster;
- redundant identity and policy services.

### 2.5 Cloud-assisted fleet

Purpose:

- deployment management;
- fleet priors;
- opt-in learning;
- enterprise administration.

Cloud does not become the source of current personal/site truth by default.

### 3. Runtime processes

### Edge

```text
engramd
engram_ros_bridge optional
robot controller outside Engram
```

### Site

```text
engram-hub
engram-model-gateway
engram-inspector
engram-temporal-worker
optional validator workers
```

### 4. Configuration hierarchy

Lowest to highest precedence:

1. compiled safe defaults;
2. global config file;
3. site config;
4. robot config;
5. environment variables;
6. command-line flags;
7. signed runtime override with expiry.

Security-critical configuration changes are audited.

### 5. Configuration file

Reference:

```text
config/engram.example.yaml
```

Main sections:

```text
mode
identity
network
storage
evidence
sync
policy
memtrust
models
validation
retention
telemetry
security
features
```

### 6. Version pinning

Use:

- `rust-toolchain.toml`;
- Python lockfile;
- `Cargo.lock`;
- `pnpm-lock.yaml`;
- container image digests;
- model weight digests;
- Helm chart versions;
- `versions.lock` for cross-language dependencies.

Protocol versions are independent from application release versions.

### 7. Edge storage

#### SQLite

Use:

- WAL mode;
- foreign keys;
- bounded transactions;
- checkpoint monitoring;
- corruption checks;
- migration versioning.

#### Edge data classes

- event metadata;
- working beliefs;
- sync outbox;
- policy bundle;
- risk profile;
- compact model packages;
- evidence index;
- local audit.

#### Evidence ring

Configurable by:

- duration;
- byte size;
- channel priority;
- privacy class;
- trigger retention.

### 8. Site PostgreSQL

#### Baseline

Use PostgreSQL 18 or an approved supported version.

Enable:

- PostGIS;
- pgvector;
- `btree_gist`;
- `pgcrypto` where used.

#### Operations

- automated backups;
- point-in-time recovery;
- migration checks;
- query monitoring;
- RLS tests;
- index-health monitoring;
- partitioning only when justified.

#### Partition candidates

Later partition:

- events by site/time;
- audit by time;
- validator runs by time;
- action outcomes by time.

Do not prematurely partition small deployments.

### 9. NATS JetStream

Streams:

```text
EVENTS
CLAIMS
VALIDATIONS
BELIEFS
ACTIONS
WORKFLOWS
UPDATES
DELETIONS
```

Suggested subject families:

```text
engram.<site>.events.*
engram.<site>.claims.*
engram.<site>.validation.*
engram.<site>.beliefs.*
engram.<site>.actions.*
engram.<site>.workflow.*
engram.<site>.updates.*
engram.<site>.deletions.*
```

Use durable consumers for projection and workflow dispatch.

Event ledger remains canonical in PostgreSQL.

NATS is transport and work coordination.

### 10. Object storage

Buckets:

```text
evidence-ephemeral
evidence-retained
models
exports
incident-bundles
backups
```

Use:

- versioning where appropriate;
- lifecycle policies;
- encryption;
- access logs;
- signed URLs with short expiry;
- site-local endpoints by default.

### 11. Temporal

Namespaces or task queues:

```text
human-verification
robot-inspection
claim-revalidation
deletion-propagation
model-rollout
procedure-review
incident-export
```

Workflow code must be deterministic.

Activities must be idempotent.

### 12. Model serving

#### Edge

ONNX Runtime.

Provider order configured per hardware.

Example:

```text
TensorRT
CUDA
OpenVINO
CoreML
QNN
XNNPACK
CPU
```

Only include providers available on the target image.

#### Site

Use vLLM-compatible serving for approved multimodal models.

Model gateway provides:

- capability routing;
- structured-output enforcement;
- privacy routing;
- batching;
- retry;
- health;
- trace;
- cache;
- cost accounting.

### 13. Deployment packaging

#### Edge

- systemd package;
- OCI image;
- ARM64 and x86_64;
- read-only root filesystem where possible;
- persistent data volume;
- hardware-specific ONNX variants.

#### Site

- Docker Compose for small sites;
- Helm for K3s/Kubernetes;
- offline image bundle;
- air-gapped installation guide;
- upgrade and rollback scripts.

### 14. Release channels

```text
nightly
edge
beta
stable
long-term-support later
```

Robot and site may run different compatible patch versions.

### 15. Rollout strategy

#### Software

- canary site;
- canary robots;
- health gate;
- automated rollback;
- staged percentage rollout.

#### Models

- shadow;
- compare;
- canary;
- active;
- rollback.

#### Policies

- static validation;
- unit tests;
- replay simulation;
- operator approval;
- staged deployment;
- immediate rollback.

### 16. SLOs

These are initial product targets.

They are not safety certification claims.

### 16.1 Edge durability

- Acknowledged local event loss: **0** under supported crash tests.
- Local append availability: **99.99%** monthly target.
- Recovery after unclean restart: under **10 seconds** for normal edge databases.

### 16.2 Query latency

- Local cached structured query: p95 under **50 ms**.
- Site structured query: p95 under **150 ms**.
- Text compilation without VLM: p95 under **200 ms**.
- Deep model reasoning is asynchronous unless explicitly budgeted.

### 16.3 Authorization latency

- Cedar local evaluation: p99 under **10 ms** target.
- Compact MemTrust local evaluation: p99 under **25 ms** target.
- Full local authorization without physical verification: p99 under **50 ms** target.

### 16.4 Sync

- Resume after network reconnect: under **5 seconds** target.
- No duplicate effects under at-least-once delivery.
- 100,000 small event backlog catch-up: under **60 seconds** on a healthy 1 Gbps site network target.
- Evidence upload may continue after event metadata catches up.

### 16.5 Site availability

- Small-site Hub: **99.9%** monthly target.
- HA site: **99.99%** monthly target excluding planned maintenance.
- Protected action path must degrade safely during outage.

### 16.6 Inspector

- Main page load: p95 under **2 seconds** on site LAN.
- Timeline update after committed event: under **1 second** target.

### 17. Capacity targets

#### Edge

- support at least 2,000 semantic events/second burst;
- sustained event metadata append based on hardware benchmark;
- raw high-frequency streams remain in MCAP, not semantic event rows;
- default offline retention: 72 hours configurable.

#### Small site

Initial target:

- 100 robots;
- 50 million event metadata rows;
- 10 million claims;
- 1 million active entities;
- 10,000 active validation workflows;
- configurable evidence storage.

These are design targets.

Benchmark before promising externally.

### 18. Observability

Use OpenTelemetry end to end.

#### Trace spans

```text
adapter.receive
edge.append
sync.upload
hub.persist
claim.propose
validator.run
belief.materialize
memory.query
memory.compile
policy.evaluate
memtrust.evaluate
action.execute
outcome.commit
```

#### Metrics

##### Edge

- event append latency;
- outbox depth;
- sync lag;
- disk usage;
- evidence ring usage;
- policy/model version;
- degraded mode;
- authorization latency;
- crash/restart count.

##### Hub

- event ingestion;
- projection lag;
- NATS consumer lag;
- validator queue;
- model latency;
- database connections;
- query latency;
- object-store errors;
- Temporal workflow failures.

##### Memory quality

- unresolved claims;
- disputed beliefs;
- stale beliefs;
- correction rate;
- evidence coverage;
- identity merge/split rate;
- harmful false trust;
- unknown outcomes.

### 19. Logging

Structured JSON logs.

Required fields:

```text
timestamp
level
service
version
trace_id
span_id
site_id
robot_id when allowed
object IDs
reason code
```

Do not log:

- raw personal content;
- secrets;
- full prompts containing sensitive evidence;
- unredacted access tokens.

### 20. Alerting

#### Critical

- protected authorization service unavailable;
- policy bundle invalid;
- event ledger corruption;
- signature verification failure spike;
- data isolation failure;
- risk-bound violation on high-risk group;
- deletion failure under deadline;
- disk full at edge;
- unknown outcome spike for protected actions.

#### Warning

- sync lag;
- model drift;
- validator error increase;
- calibration degradation;
- evidence upload backlog;
- NATS consumer lag;
- database storage growth;
- human-question overload.

### 21. Backup and recovery

#### PostgreSQL

- daily full backup;
- continuous WAL/PITR for production;
- restore drills;
- encrypted backup;
- tenant/site recovery procedure.

#### Object storage

- replication or backup by retention class;
- lifecycle policies;
- integrity scan;
- legal-hold handling.

#### Edge

- local event outbox is the immediate recovery source;
- site may restore edge snapshot;
- edge must never assume site restored evidence it still holds.

### 22. Disaster recovery

Document:

- site Hub loss;
- database loss;
- object-store loss;
- cloud control-plane loss;
- robot fleet disconnection;
- certificate authority loss;
- compromised policy release;
- compromised model release.

Run drills.

### 23. Migrations

#### Database migrations

- forward migration;
- backward-compatible application window;
- rollback where possible;
- data migration observability;
- no destructive migration without backup and explicit approval.

#### Protocol migrations

- support at least one previous stable minor version where possible;
- negotiate version during sync;
- reject incompatible breaking versions clearly.

#### Model migrations

- shadow before active;
- store old model for replay;
- preserve calibration profile;
- do not overwrite decision history.

### 24. Cost controls

Track:

- VLM cost per validated claim;
- GPU seconds;
- evidence storage;
- human-question burden;
- physical verification distance/time;
- query cost;
- export cost.

Optimization order:

1. deterministic rule;
2. cache;
3. compact model;
4. physical verification;
5. site VLM;
6. escalation model;
7. remote model if allowed.

The order may change by risk and privacy.

### 25. Data growth controls

- raw ring buffer;
- event-triggered retention;
- claim deduplication without history deletion;
- evidence reference reuse;
- embedding lifecycle;
- projection compaction;
- archival tiers;
- training opt-in only.

### 26. Health endpoints

Every service exposes:

```text
/live
/ready
/health
/metrics
/version
```

Health reports:

- dependencies;
- schema version;
- policy version;
- model versions;
- sync state;
- degraded mode.

### 27. Operations acceptance criteria

#### P0

- Docker Compose demo;
- edge restart recovery;
- sync resume;
- backup and restore test;
- OpenTelemetry traces;
- Prometheus metrics;
- health endpoints;
- policy/model rollback;
- explicit degraded modes;
- disk-pressure behavior.

#### P1

- K3s Helm deployment;
- HA site guide;
- air-gapped bundle;
- SPIRE deployment;
- PITR restore drill;
- canary rollout;
- chaos tests;
- capacity benchmark report.

#### P2

- managed cloud control plane;
- global fleet analytics;
- regional data residency;
- automated site upgrade waves;
- multi-region disaster recovery.

<!-- END docs/10_DEPLOYMENT_OPERATIONS_AND_SLOS.md -->

---

<!-- BEGIN docs/11_TESTING_BENCHMARKS_AND_ACCEPTANCE.md -->

## 11 — Testing, Benchmarks, and Acceptance

### 1. Testing principle

Engram is a stateful physical-AI system.

Passing unit tests is not enough.

It must prove:

- history is preserved;
- state can be rebuilt;
- conflicts survive sync;
- permissions expire correctly;
- models cannot bypass policy;
- memory improves decisions;
- stale memory does not silently control robots.

### 2. Test layers

```text
Unit
Contract
Property
Integration
Replay
Simulation
Robot hardware-in-loop
Shadow mode
Physical pilot
Security
Chaos
Performance
```

### 3. Unit tests

Required for:

- event envelope validation;
- HLC ordering;
- ID generation;
- claim lifecycle;
- belief projection;
- evidence-dependency counting;
- compiler formatting;
- Cedar request mapping;
- MemTrust decisions;
- sync cursor logic;
- retention rules;
- deletion state machine;
- Skill IR validation.

### 4. Contract tests

#### Protobuf

- encode/decode in Rust, Python, C++, TypeScript;
- unknown-field handling;
- optional-field presence;
- enum compatibility;
- streaming message compatibility;
- golden fixtures.

#### Validator plugin

- manifest validation;
- timeout;
- malformed output;
- dependency declaration;
- privacy restrictions;
- deterministic fixture result.

#### Robot adapter

- manifest;
- observation mapping;
- verification dispatch;
- cancellation;
- outcome reporting;
- disconnect/reconnect.

#### Model plugin

- capability query;
- structured output;
- schema failure;
- timeout;
- privacy denial;
- health.

### 5. Property-based tests

Properties:

#### Event immutability

An accepted event can never be altered through public APIs.

#### Idempotent sync

Applying the same batch once or many times creates the same state.

#### Deterministic replay

Same ordered history plus same versions produces identical projection hashes.

#### Conflict preservation

Conflicting events do not disappear because of arrival order.

#### Claim history

Correction creates a new claim and lineage.

#### Scope monotonicity

A more restrictive requester cannot see more memory.

#### Deny dominance

Cedar `DENY` always yields final `DENY`.

#### Authority epoch

Changing epoch invalidates old protected decisions.

#### Deletion

Deleted payload cannot be retrieved after completion.

#### Entity split

Splitting a merge restores affected entity hypotheses without losing event history.

### 6. Replay tests

Use fixed MCAP and event fixtures.

Required scenarios:

- object moves while robot absent;
- ownership changes;
- preference changes;
- permission expires;
- commitment completed by another robot;
- robot action silently fails;
- two robots report conflict;
- human correction;
- entity merge mistake;
- model version change;
- policy change during task.

Each replay has expected:

- event count;
- claims;
- beliefs;
- validator traces;
- decisions;
- outcomes;
- projection hash.

### 7. Integration tests

#### Edge-to-hub

- initial registration;
- normal sync;
- sequence gap;
- duplicate event;
- hub restart;
- edge restart;
- 72-hour simulated disconnect;
- policy update;
- model update;
- deletion tombstone.

#### Query-to-action

- query;
- compile;
- planner proposal;
- Cedar;
- MemTrust;
- execution;
- outcome;
- belief update.

#### Deep validation

- start Temporal workflow;
- wait for human;
- timeout;
- dispatch robot inspection;
- receive new evidence;
- re-adjudicate;
- resume original task.

### 8. Security tests

- cross-tenant access;
- cross-site access;
- hidden entity probing;
- forged robot certificate;
- replayed signed event;
- event-sequence collision;
- malicious model output;
- malicious validator plugin;
- prompt injection;
- RLS bypass attempt;
- expired signed update;
- deleted evidence access;
- policy downgrade;
- compromised robot false capability.

### 9. Chaos tests

Inject:

- PostgreSQL restart;
- NATS restart;
- object-store outage;
- Temporal worker crash;
- model server timeout;
- packet loss;
- high latency;
- duplicate packets;
- disk full;
- clock skew;
- corrupted local database page in disposable fixture;
- edge power loss during append;
- policy service unavailable;
- evidence missing.

Verify safe degraded behavior.

### 10. Performance tests

Measure:

- edge append throughput;
- edge append p99;
- sync catch-up;
- site ingest;
- projection lag;
- structured query latency;
- authorization latency;
- vector candidate retrieval;
- validation queue throughput;
- VLM batching;
- Inspector timeline rendering;
- replay throughput;
- export throughput.

Publish hardware and configuration.

### 11. MemoryGym benchmark

Engram ships a benchmark suite.

Command:

```bash
engram bench
```

### 12. Benchmark tracks

### Track A — Event extraction

Question:

> Did the system understand what happened?

Metrics:

- event type F1;
- participant accuracy;
- temporal boundary IoU;
- structured-output validity;
- evidence grounding.

### Track B — Identity continuity

Question:

> Did the system preserve object and person identity across time, viewpoints, and robots?

Metrics:

- top-1 identity;
- top-k identity;
- new-entity detection;
- merge error;
- split recovery;
- cross-robot identity.

### Track C — State consolidation

Question:

> Did Engram reconstruct current state from history?

Metrics:

- current-state accuracy;
- historical-state accuracy;
- bitemporal accuracy;
- contradiction resolution;
- unknown calibration.

### Track D — Staleness

Question:

> Did Engram realize an old memory no longer applied?

Metrics:

- stale-memory AUC;
- Brier score;
- calibration;
- stale-premise resistance;
- first-error-after-drift.

### Track E — Personalization

Question:

> Did Engram use ownership, preference, routine, and commitment memory correctly?

Metrics:

- task success;
- personal-state accuracy;
- unnecessary question rate;
- correction propagation.

### Track F — Active verification

Question:

> Did Engram choose the cheapest useful way to reduce uncertainty?

Metrics:

- information gain;
- risk reduction;
- movement cost;
- human burden;
- resolution success;
- time to resolution.

### Track G — Risk control

Question:

> Did harmful false trust remain within the configured budget?

Metrics:

- harmful false trust;
- groupwise upper bound;
- utility;
- risk-coverage curve;
- abstention;
- budget violation under shift.

### Track H — Cross-embodiment transfer

Question:

> Could a different robot use body-independent knowledge safely?

Metrics:

- task success;
- procedure-binding success;
- incompatible trace rejection;
- transfer lift over no memory;
- transfer harm.

### Track I — Corruption and shift

Question:

> Does the system survive missing, misleading, or inverted evidence?

Conditions:

- dropout;
- neutralization;
- permutation;
- inversion;
- silent drift;
- regime change;
- adversarial report;
- model-family correlation.

### Track J — Auditability

Question:

> Can the system explain and reconstruct its decision?

Metrics:

- evidence completeness;
- version completeness;
- replay success;
- explanation fidelity;
- missing lineage count.

### Track K — Efficiency

Metrics:

- latency;
- GPU seconds;
- tokens;
- storage;
- network;
- human questions;
- robot travel.

### 13. Required baselines

- no memory / adaptive memory-blind;
- ignore only;
- always use memory;
- full history;
- vector retrieval;
- recency weighting;
- relation-specific hazard;
- evidence-only;
- verify all;
- ask all;
- oracle current state;
- Engram without MemTrust;
- Engram without evidence dependency;
- Engram without survival prior;
- Engram full.

### 14. Dataset adapters

Planned adapters:

- HomeLedger-Seq;
- STALE;
- WorldLines;
- MEMENTO or drift extension;
- FindingDory-style memory tasks;
- dynamic spatial-memory datasets;
- real MCAP traces;
- cross-robot physical traces.

Adapters must preserve original licenses and attribution.

### 15. Flagship demo evaluation

Four conditions:

```text
A. Robot B starts with no memory.
B. Robot B receives a natural-language summary.
C. Robot B uses vector retrieval and trusts retrieved state.
D. Robot B uses Engram.
```

Measure:

- completion;
- false actions;
- inspections;
- questions;
- time;
- distance;
- risk;
- explanation completeness.

### 16. Acceptance gates by milestone

### Gate 0 — Protocol

Pass when:

- all language SDKs round-trip golden events;
- Buf breaking check passes;
- schema registry works;
- unknown fields do not crash compatible clients.

### Gate 1 — Ledger

Pass when:

- event append survives crash test;
- duplicate batches have no duplicate effect;
- 100,000-event replay produces expected hash;
- old events cannot be mutated.

### Gate 2 — Claims and beliefs

Pass when:

- corrections preserve old claims;
- conflicting arrival order produces same final projection;
- bitemporal query works;
- Inspector explains belief lineage.

### Gate 3 — Robot integration

Pass when:

- ROS 2 and MCAP replay create same canonical event fixture;
- robot disconnect/reconnect sync passes;
- manifest capability checks work.

### Gate 4 — Validation

Pass when:

- typed DAG runs;
- dependencies are recorded;
- invalid model output is rejected;
- unknown belief is allowed;
- deep workflow resumes after process restart.

### Gate 5 — MemTrust

Pass when:

- Cedar denial dominates;
- adaptive no-memory baseline exists;
- Engram improves utility in benchmark;
- harmful false trust is measured;
- protected decisions expire;
- shift triggers conservative profile.

### Gate 6 — Cross-robot

Pass when:

- Robot B reuses facts;
- Robot B rejects incompatible motor traces;
- Skill IR binds;
- hidden changes are repaired;
- decision replay is complete.

### Gate 7 — Open-source v1

Pass when:

- one-command demo works;
- docs are complete;
- plugin templates work;
- security checklist passes;
- release artifacts are signed;
- benchmark is reproducible;
- no mandatory paid service.

### 17. Definition of done for every task

A task is complete only when:

- implementation exists;
- tests exist;
- docs exist;
- telemetry exists where relevant;
- error handling exists;
- security impact is reviewed;
- generated files are updated;
- acceptance criteria pass;
- no untracked TODO remains.

### 18. CI structure

#### Every PR

- formatting;
- lint;
- unit tests;
- protocol checks;
- SQL migration check;
- security scan;
- license scan;
- small integration test;
- deterministic replay smoke;
- docs validation.

#### Nightly

- full integration;
- chaos subset;
- corruption benchmark;
- performance regression;
- model plugin tests;
- cross-language SDK tests;
- dependency audit.

#### Release

- full benchmark;
- full security suite;
- SBOM;
- signed artifacts;
- clean install test;
- upgrade/rollback test;
- air-gapped install test;
- release notes.

### 19. Benchmark result format

Every run records:

```text
run ID
Git commit
protocol version
schema version
model versions
policy version
risk profile
hardware
dataset version
random seeds
metrics
per-example outputs
logs
cost
latency
artifacts
```

Results should be exportable as JSON, CSV, and a human report.

### 20. Testing acceptance criteria

#### P0

- unit and contract suites;
- property tests for replay and sync;
- deterministic MCAP fixture;
- security basics;
- benchmark runner;
- adaptive no-memory and blind-memory baselines;
- CI smoke run.

#### P1

- chaos harness;
- structural corruption suite;
- physical hardware-in-loop;
- benchmark dashboard;
- cross-robot evaluation;
- release reproducibility bundle.

#### P2

- public leaderboard;
- third-party conformance certification;
- external physical pilot dataset;
- regulated-environment validation pack.

<!-- END docs/11_TESTING_BENCHMARKS_AND_ACCEPTANCE.md -->

---

<!-- BEGIN docs/12_ROADMAP_AND_DELIVERY.md -->

## 12 — Roadmap and Delivery

### 1. Delivery rule

Build vertical slices.

Do not build all storage first, then all AI, then all UI.

Every phase must end with something visible and testable.

### 2. Workstreams

#### WS-A — Protocol and core types

Owns:

- Protobuf;
- compatibility;
- IDs;
- schemas;
- SDK generation.

#### WS-B — Edge and synchronization

Owns:

- Rust daemon;
- SQLite;
- offline outbox;
- gRPC sync;
- model/policy packages.

#### WS-C — Hub and data

Owns:

- PostgreSQL;
- NATS;
- evidence catalog;
- projections;
- query.

#### WS-D — Robotics

Owns:

- ROS 2;
- MCAP;
- LeRobot;
- robot manifests;
- verification skills;
- cross-robot demo.

#### WS-E — Epistemic intelligence

Owns:

- claim proposers;
- validators;
- identity;
- adjudication;
- active verification;
- model gateway.

#### WS-F — MemTrust and policy

Owns:

- Cedar;
- authority;
- validity;
- risk;
- outcome models;
- authorization.

#### WS-G — Compiler and procedures

Owns:

- query bundle;
- text/structured views;
- behavior-tree view;
- Skill IR;
- procedure binding.

#### WS-H — Inspector and DevEx

Owns:

- UI;
- CLI;
- docs;
- plugin templates;
- demo;
- benchmark interface.

#### WS-I — Security and operations

Owns:

- identity;
- encryption;
- RLS;
- audit;
- deployment;
- telemetry;
- release security.

### 3. Milestone 0 — Repository foundation

#### Goal

Make the project safe to build.

#### Build

- monorepo;
- Apache-2.0;
- DCO;
- governance;
- security policy;
- devcontainer;
- cross-language toolchain;
- CI;
- Buf;
- SQL migration framework;
- Docker Compose shell;
- docs site skeleton.

#### Demo

```bash
just bootstrap
just test
```

#### Exit gate

- Rust, Python, C++, and TypeScript encode/decode one golden event.
- CI is green.
- dependency and license scans run.

### 4. Milestone 1 — Event ledger vertical slice

#### Goal

Record and replay what happened.

#### Build

- event envelope;
- SQLite edge ledger;
- PostgreSQL site ledger;
- content hashes;
- source sequence;
- MCAP evidence references;
- append API;
- event timeline UI;
- CLI ingest/replay.

#### Demo

```text
Replay MCAP
  → events appear
  → restart services
  → replay still works
```

#### Exit gate

- crash-safe append;
- duplicate-safe ingest;
- deterministic event replay;
- timeline shows exact evidence segment.

### 5. Milestone 2 — Claims and beliefs

#### Goal

Turn history into current state without losing history.

#### Build

- entities;
- aliases;
- claims;
- valid time;
- record time;
- claim edges;
- deterministic validators;
- belief projection;
- bitemporal query;
- claim/belief UI;
- correction flow.

#### Demo

```text
Object belongs to Alice.
Later transfer says Bob.
Engram shows both claims.
Current belief becomes Bob.
Historical query still returns Alice.
```

#### Exit gate

- correction does not mutate old claim;
- arrival-order test passes;
- projection rebuild passes;
- belief explanation is complete.

### 6. Milestone 3 — Edge sync and live robot adapter

#### Goal

Connect a real robot and survive disconnection.

#### Build

- `engramd` sync client;
- bidirectional gRPC stream;
- resume cursors;
- policy/model updates;
- ROS 2 bridge;
- robot manifest;
- health/degraded mode;
- sync UI.

#### Demo

```text
Robot records events.
Network is cut.
Robot continues.
Network returns.
Events sync without duplicates.
```

#### Exit gate

- 72-hour simulated offline test;
- duplicate/reorder tests;
- policy update and rollback;
- ROS and MCAP adapter produce equivalent canonical events.

### 7. Milestone 4 — Cheap VLM proposer

#### Goal

Turn selected physical evidence into typed candidate claims.

#### Build

- model gateway;
- model manifest;
- capability routing;
- local vLLM-compatible adapter;
- structured output;
- prompt versioning;
- keyframe/event-window selection;
- candidate claim pipeline;
- one default open model plugin.

#### Demo

```text
MCAP clip
  → selected event window
  → VLM proposes transfer event
  → claim appears as PROPOSED
  → no belief yet
```

#### Exit gate

- model can be swapped without schema change;
- invalid JSON is rejected;
- model output cannot write belief;
- prompt/model provenance visible.

### 8. Milestone 5 — Validator DAG

#### Goal

Validate claims rapidly and transparently.

#### Build

- validator plugin SDK;
- DAG orchestrator;
- integrity;
- sensor quality;
- identity;
- geometry;
- temporal;
- contradiction;
- source trust;
- scope;
- adjudicator;
- dependency graph;
- Inspector DAG view.

#### Demo

```text
VLM proposes mug_17 in cabinet_2.
Geometry supports.
Identity is uncertain.
Historical evidence conflicts.
Belief becomes DISPUTED.
```

#### Exit gate

- dependencies recorded;
- independent-root count shown;
- unknown allowed;
- replay produces same verdicts for fixed versions;
- timeout and plugin failure handled.

### 9. Milestone 6 — Query and compiler

#### Goal

Give any planner useful memory.

#### Build

- scoped query;
- graph/time/spatial retrieval;
- structured compiler;
- text compiler;
- behavior-tree blackboard compiler;
- consumer manifests;
- bundle expiry;
- query CLI.

#### Demo

Same task returns:

- JSON facts;
- grounded text;
- blackboard values.

#### Exit gate

- uncertainty preserved;
- hidden personal memory omitted;
- deterministic structured output;
- query latency targets met on fixture.

### 10. Milestone 7 — Cedar and authority

#### Goal

Separate truth from permission.

#### Build

- Cedar schema;
- policy bundle;
- policy test harness;
- principals/actions/resources/context mapping;
- authority records;
- authority epochs;
- policy UI;
- protected-action deny path.

#### Demo

```text
Memory says permission existed.
Authority epoch changed.
Cedar denies.
Robot does not enter.
```

#### Exit gate

- deny dominance property test;
- commit-time epoch check;
- policy rollback;
- hidden resource non-disclosure.

### 11. Milestone 8 — MemTrust

#### Goal

Govern memory use.

#### Build

- adaptive no-memory baseline;
- relation-survival model;
- evidence-validity model;
- repair outcome models;
- risk profiles;
- groupwise thresholds;
- action utility;
- decision service;
- decision UI;
- corruption tests.

#### Demo

For one laundry task:

- use folding procedure;
- inspect destination;
- ask ownership;
- abstain on expired access.

#### Exit gate

- decision logged and replayable;
- Cedar still dominates;
- risk metrics visible;
- model outage fallback;
- structural corruption suite;
- utility beats adaptive no-memory on benchmark.

### 12. Milestone 9 — Active verification

#### Goal

Engram changes what it can observe.

#### Build

- verification option schema;
- value-of-information planner;
- Temporal workflows;
- human question channel;
- robot inspection action;
- external-system query;
- workflow UI;
- cancellation and timeout.

#### Demo

```text
Ownership unresolved.
Engram asks authorized person.
No answer.
Engram inspects destination.
New evidence arrives.
Belief updates.
Task resumes.
```

#### Exit gate

- workflow survives worker restart;
- duplicate physical dispatch prevented;
- human burden recorded;
- new evidence re-enters normal pipeline.

### 13. Milestone 10 — Skill IR

#### Goal

Transfer procedures across embodiments.

#### Build

- Skill IR schema;
- skill manifest;
- procedure store;
- compatibility checks;
- BehaviorTree.CPP compiler;
- ROS action binding;
- failure recovery;
- procedure UI.

#### Demo

Robot A’s procedure binds to Robot B’s different skills.

#### Exit gate

- incompatible low-level trace rejected;
- preconditions and checkpoints inserted;
- procedure version replayable;
- outcome linked to procedure version.

### 14. Milestone 11 — Two-robot flagship demo

#### Goal

Prove the full thesis.

#### Setup

- two materially different robots or one physical plus one high-fidelity proxy;
- persistent objects;
- ownership/assignment;
- storage locations;
- restricted area;
- procedure;
- failed attempt;
- unfinished commitment.

#### Hidden changes

- object moves;
- ownership changes;
- permission expires;
- equipment changes;
- procedure assumption becomes stale.

#### Comparison

- no memory;
- text summary;
- vector retrieval;
- Engram.

#### Exit gate

- Engram improves completion or cost-adjusted success;
- no protected violation;
- every decision traceable;
- cross-robot identity demonstrated;
- public demo is repeatable.

### 15. Milestone 12 — Open-source v1.0

#### Goal

Make Engram a real open-source project.

#### Build

- stable EMP v1;
- plugin templates;
- MemoryGym;
- docs;
- quick start;
- signed releases;
- SBOM;
- Helm;
- security guide;
- contribution process;
- public roadmap;
- benchmark report.

#### Exit gate

- clean machine install;
- one-command demo;
- no paid dependency;
- all conformance tests pass;
- release bundle reproducible;
- external contributor can add a validator using docs.

### 16. Milestone 13 — Site product

#### Goal

Deploy with design partners.

#### Build

- enterprise identity;
- per-person consent;
- retention policies;
- deletion propagation;
- HA deployment;
- incident export;
- managed updates;
- adapter certification;
- support telemetry.

#### Exit gate

- three design partners;
- at least two robot families;
- at least two site types;
- measurable operational lift;
- privacy and correction workflows used in practice.

### 17. Milestone 14 — Embodied Memory Foundation Model

#### Goal

Turn the data flywheel into a general memory model.

#### Build

- entity continuity;
- event semanticization;
- state consolidation;
- survival;
- contradiction;
- outcome attribution;
- verification planning;
- procedure induction;
- memory compression;
- VLA token adapters.

#### Exit gate

- outperforms modular baselines on multiple tracks;
- transfers across sites and embodiments;
- calibrated under held-out transition mechanisms;
- symbolic ledger remains canonical.

### 18. Suggested team

#### Initial six-person team

1. Robotics systems engineer.
2. Rust/distributed systems engineer.
3. Backend/data engineer.
4. Multimodal ML engineer.
5. Memory/risk ML engineer.
6. Product/full-stack/field engineer.

#### Expanded team

Add:

- security/policy engineer;
- developer-relations engineer;
- field robotics engineer;
- temporal/graph ML researcher;
- infrastructure engineer;
- product designer.

### 19. Parallelization

After Milestone 1:

- Edge sync and Hub data can proceed in parallel.
- Inspector can proceed against fixtures.
- Robotics adapter can proceed against MCAP.
- ML team can build claim-proposal datasets.

After Milestone 4:

- validators;
- query/compiler;
- Cedar;
- benchmark;

can proceed in parallel.

MemTrust depends on:

- claims/beliefs;
- query;
- outcomes;
- policy boundary;
- benchmark.

Skill IR depends on:

- robot manifests;
- query/compiler;
- action outcomes;
- policy checkpoints.

### 20. Build-versus-buy

#### Integrate

- MCAP;
- Rerun;
- PostgreSQL;
- PostGIS;
- pgvector;
- NATS;
- Temporal;
- Cedar;
- ONNX Runtime;
- vLLM;
- LeRobot;
- ROS 2.

#### Build

- EMP;
- edge ledger/sync semantics;
- claim/belief engine;
- identity continuity;
- validation DAG;
- evidence dependency;
- active verification;
- MemTrust;
- compiler;
- Skill IR;
- Inspector epistemic views;
- MemoryGym.

### 21. Product risks

| Risk | Mitigation |
|---|---|
| Scope too large | milestone gates and vertical slices |
| VLM output unreliable | proposal-only design and validators |
| Identity errors contaminate graph | unresolved hypotheses and reversible merges |
| Open-source repo feels academic | one-command demo and polished Inspector |
| Latency too high | three validation lanes and early exit |
| Model cost too high | compact models, caching, event selection |
| Permission model too weak | Cedar and authority epochs |
| Offline conflict | immutable events and deterministic projection |
| Data/privacy backlash | site-local default, consent, deletion |
| Competing AgentOS | neutral substrate positioning |
| Name collision | strong namespace and trademark review |
| Benchmark overfits simulator | external adapters and physical traces |
| Risk guarantees fail under shift | monitor, report, and conservative fallback |

### 22. Delivery cadence

Recommended:

- weekly integration demo;
- two-week milestones;
- monthly public progress release after Developer Preview;
- architecture RFC before protocol breaking change;
- benchmark report for each model/policy release.

### 23. Release checklist

Every release must include:

- changelog;
- migration notes;
- compatibility statement;
- model/policy versions;
- benchmark comparison;
- security scan;
- SBOM;
- signed artifacts;
- rollback instructions;
- known limitations;
- source and binary checksums.

### 24. Machine-readable task graph

The detailed dependency graph is in:

```text
tasks/agent_tasks.yaml
```

The coding agent must use that file as its execution queue.

<!-- END docs/12_ROADMAP_AND_DELIVERY.md -->

---

<!-- BEGIN docs/13_OPEN_SOURCE_LAUNCH.md -->

## 13 — Open-Source Launch

### 1. Open-source thesis

Engram should become the default open protocol and runtime for physical memory.

The open project must be genuinely useful.

Do not ship a crippled demo that only points to a paid cloud.

### 2. Repository identity

Recommended:

```text
GitHub: generalrobotics/engram
CLI: engram
Daemon: engramd
Protocol: Engram Memory Protocol
Python: engram-physical-ai
ROS package: engram_ros
Container prefix: ghcr.io/generalrobotics/engram-
```

Engram is a strong product name.

Before launch:

- trademark search;
- package-name review;
- domain review;
- GitHub discoverability review;
- clear distinction from DeepSeek’s Engram repository.

### 3. License

Default:

```text
Apache-2.0
```

Use:

- Developer Certificate of Origin;
- no heavy CLA initially;
- explicit third-party notices;
- model and dataset license manifests;
- no bundled weights unless redistribution is clearly allowed.

### 4. Governance

Ship:

- `GOVERNANCE.md`;
- public maintainers;
- decision process;
- RFC process;
- release process;
- security process;
- code of conduct;
- roadmap.

### 5. RFC process

Protocol and semantic changes use Engram RFCs.

Format:

```text
EMP-RFC number
Title
Status
Authors
Summary
Motivation
Detailed design
Compatibility
Security
Migration
Alternatives
Unresolved questions
```

Breaking protocol changes require accepted RFC.

### 6. README structure

The README should open with the result.

#### Hero

> **One memory. Any robot. Every belief traceable.**

#### 60-second demo

Show:

- Robot A learns;
- world changes;
- Robot B inherits;
- Engram trusts, inspects, asks, or abstains;
- timeline explains why.

#### Then

1. install;
2. run demo;
3. core concepts;
4. architecture;
5. model freedom;
6. robot freedom;
7. benchmarks;
8. contribution.

Do not begin with 2,000 words of architecture.

### 7. Repo promise

```text
No mandatory cloud.
No mandatory model.
No mandatory robot.
No mandatory vector database.
```

### 8. Quick-start modes

#### Deterministic mode

No model download.

Uses precomputed claim proposals plus live validators.

Purpose:

- fast demo;
- CI;
- understand architecture.

#### Local VLM mode

Downloads a small approved model or connects to local vLLM.

Purpose:

- live claim proposal;
- model swapping.

#### Bring-your-own-model mode

Uses OpenAI-compatible local or remote endpoint.

Purpose:

- Kimi;
- DeepSeek;
- Qwen;
- other providers.

### 9. Public repository layout

```text
engram/
├── README.md
├── LICENSE
├── GOVERNANCE.md
├── CONTRIBUTING.md
├── SECURITY.md
├── CODE_OF_CONDUCT.md
├── ROADMAP.md
├── CHANGELOG.md
├── CITATION.cff
├── rust-toolchain.toml
├── pyproject.toml
├── package.json
├── pnpm-workspace.yaml
├── Cargo.toml
├── justfile
├── docker-compose.yml
│
├── specs/
├── proto/
├── crates/
├── python/
├── adapters/
├── services/
├── validators/
├── model-plugins/
├── sdk/
├── ui/
├── benchmarks/
├── examples/
├── deploy/
├── tests/
└── docs/
```

### 10. Inspiration map

Study these projects for specific strengths.

#### Rerun

Take inspiration from:

- time-synchronized physical-data UX;
- Rust core;
- Python/Rust/C++ logging;
- fast developer onboarding.

#### LeRobot

Take inspiration from:

- hardware abstraction;
- dataset format;
- robot contribution workflow;
- community examples.

#### Graphiti

Take inspiration from:

- temporal facts;
- episode-to-graph workflow;
- hybrid retrieval.

Do not copy its conversational-memory assumptions.

#### MCAP

Use directly for raw evidence.

#### Temporal

Use directly for durable verification workflows.

#### Cedar

Use directly for deterministic authorization.

#### NATS

Use directly for site event transport.

#### Hydra and ConceptGraphs

Study spatial hierarchy and object-centric mapping.

#### BehaviorTree.CPP

Study portable asynchronous procedure execution.

#### vLLM and XGrammar

Study efficient model serving and structured outputs.

#### Langfuse

Study trace, experiment, and evaluation UX.

### 11. Contribution paths

Make these first-class:

- robot adapter;
- validator;
- model plugin;
- compiler target;
- benchmark adapter;
- dataset;
- Skill IR procedure;
- policy pack;
- UI panel;
- documentation.

Each has a template and contract tests.

### 12. Good first issues

Examples:

- add one validator reason code;
- add one MCAP fixture;
- build one CLI view;
- add one model manifest;
- add one robot manifest example;
- improve one benchmark adapter;
- create one language SDK example;
- add one Inspector filter.

### 13. Plugin registry

Later, maintain a registry containing:

```text
plugin ID
publisher
version
kind
capabilities
license
signature
supported Engram versions
security review state
benchmark results
```

Registry installation must not bypass site approval.

### 14. Public benchmark

MemoryGym should be part of the repo.

A pull request changing memory behavior must show:

- quality metrics;
- risk metrics;
- latency;
- cost;
- regression versus baseline.

### 15. Release artifacts

Publish:

- source tarball;
- checksums;
- signed containers;
- SBOM;
- CLI binaries;
- SDK packages;
- Helm chart;
- protocol descriptor set;
- benchmark report;
- demo MCAP;
- model manifests;
- release notes.

### 16. Documentation quality bar

Every main subsystem needs:

- concept page;
- architecture page;
- quick start;
- API reference;
- example;
- troubleshooting;
- security notes;
- test instructions.

### 17. GitHub launch assets

Prepare:

- 60–90 second demo video;
- animated architecture graphic;
- screenshot of Inspector;
- benchmark chart;
- launch blog;
- technical paper link;
- examples gallery;
- roadmap;
- contributor guide;
- Discord or forum.

### 18. Launch message

Keep it simple:

> Robots forget when sessions end, models change, or hardware is replaced. Engram gives them a shared, evidence-grounded memory—and prevents stale memory from silently becoming physical action.

### 19. Community roadmap

#### First 30 days

- fix onboarding;
- accept adapters;
- improve demo;
- publish benchmark runs;
- weekly office hours.

#### First 90 days

- three robot adapters;
- three model plugins;
- external validator contributions;
- public RFCs;
- first independent benchmark result;
- first design-partner trace.

#### First year

- stable EMP v1;
- broad adapter ecosystem;
- two-robot physical benchmark;
- industry policy packs;
- site appliance;
- embodied memory model preview.

### 20. Commercial boundary

Open:

- protocol;
- core runtime;
- baseline validators;
- Inspector;
- SDKs;
- adapters;
- benchmark;
- local deployment;
- model-plugin framework.

Commercial opportunities:

- managed site deployment;
- certified adapters;
- enterprise audit;
- fleet learning;
- best calibrated models;
- regulated policy packs;
- deployment management;
- hardware optimization;
- support and SLA;
- cross-site analytics.

Do not weaken the open core.

Adoption is the standard-setting strategy.

### 21. Launch acceptance criteria

- clean install on supported OS;
- deterministic demo in under 10 minutes;
- model-enabled demo with one documented local model;
- no mandatory account;
- no broken links;
- all examples tested;
- signed release;
- SBOM;
- security contact;
- public benchmark output;
- contributor can create plugin from template;
- GitHub issue and discussion flow ready.

<!-- END docs/13_OPEN_SOURCE_LAUNCH.md -->

---

<!-- BEGIN docs/14_CODING_AGENT_INSTRUCTIONS.md -->

## 14 — Coding Agent Instructions

### 1. Mission

Build Engram according to this specification.

Do not reinterpret the product as a generic agent-memory app.

Engram is for Physical AI.

The coding agent must preserve these core semantics:

```text
Event ≠ Claim
Claim ≠ Belief
Belief ≠ Authorization
Authorization ≠ Execution success
```

### 2. Source-of-truth order

When documents conflict, use this order:

1. accepted Engram RFC;
2. protocol and domain semantics in this specification;
3. security and safety rules;
4. task acceptance criteria;
5. machine-readable draft files;
6. implementation convenience.

Do not change a semantic rule to simplify code without an RFC.

### 3. Required workflow

1. Read `README.md`.
2. Read all numbered documents.
3. Load `tasks/agent_tasks.yaml`.
4. Start with the first incomplete task whose dependencies are complete.
5. Create or update tests before marking task complete.
6. Run the task’s acceptance command.
7. Update task status and implementation notes.
8. Update documentation.
9. Commit a small, coherent change.
10. Continue to the next task.

### 4. Do not attempt the whole system in one pass

The system is large.

Build milestone by milestone.

A milestone is complete only after its gate passes.

Do not create placeholder service sprawl.

Prefer a working modular monolith.

### 5. First implementation target

Build this vertical slice first:

```text
MCAP fixture
  → event append
  → evidence reference
  → candidate claim
  → deterministic validation
  → belief projection
  → memory query
  → authorization decision
  → Inspector explanation
```

No VLM is required for the first slice.

Use fixture claim proposals.

### 6. Code-quality rules

#### Rust

- `cargo fmt`;
- `cargo clippy -- -D warnings`;
- no `unwrap()` in production paths without explicit justification;
- typed errors;
- bounded channels;
- cancellation-aware async code;
- avoid hidden global state.

#### Python

- Python 3.12 baseline unless repository updates it;
- `ruff`;
- `mypy` or equivalent typed checks;
- `pytest`;
- Pydantic models for plugin boundaries;
- no business logic in notebooks.

#### C++

- C++20;
- `clang-format`;
- `clang-tidy`;
- RAII;
- no raw owning pointers;
- ROS callbacks must not block on deep validation.

#### TypeScript

- strict mode;
- ESLint;
- unit tests;
- Playwright for critical flows;
- generated API types where possible.

### 7. Test-first invariants

Before implementing a subsystem, add tests for its invariants.

#### Event subsystem

- immutability;
- idempotency;
- sequence handling;
- replay.

#### Claim subsystem

- correction creates new claim;
- conflict preservation;
- bitemporal query.

#### Authorization

- deny dominance;
- decision expiry;
- authority epoch invalidation.

#### Sync

- duplicate delivery;
- reconnect;
- sequence gap;
- policy update.

### 8. Database rules

- use migrations;
- no manual production edits;
- no destructive migration without explicit migration plan;
- no hidden JSON-only schema for core semantics;
- use JSONB for extension metadata, not for everything;
- add indexes with measured query plans;
- enable RLS and test it;
- current projections are rebuildable.

### 9. Protocol rules

- run Buf lint;
- run breaking checks;
- reserve removed fields;
- do not reuse enum values;
- include `UNSPECIFIED = 0`;
- generate clients in CI;
- golden fixtures across languages.

### 10. Model rules

- a model output is always a proposal;
- structured output is required;
- record model and prompt provenance;
- model workers cannot write beliefs;
- model workers cannot control robots;
- model selection is capability-based;
- model provider names do not appear in core business logic;
- sensitive evidence routing follows policy.

### 11. Agentic workflow rules

- use typed DAG nodes;
- use Temporal only for durable, long-running work;
- activities are idempotent;
- every physical dispatch has a stable idempotency key;
- workflow retries must not duplicate robot actions;
- timeouts and cancellation are explicit;
- human questions are minimal and scoped.

### 12. Security rules

- no secret in Git;
- no unauthenticated production endpoint;
- no model direct-write path;
- protected actions fail closed;
- no hidden bypass around Cedar;
- log security-relevant changes;
- redact sensitive content from logs;
- verify update signatures in hardened mode;
- add security tests with each security feature.

### 13. UI rules

- show uncertainty;
- show evidence;
- show contradictions;
- show versions;
- do not display claims as facts without status;
- corrections must say history is preserved;
- deleted or hidden entities must not leak through search;
- decision pages must show policy and MemTrust separately.

### 14. Error-handling rules

Every error must answer:

- what failed;
- whether retry is safe;
- which object is involved;
- trace ID;
- safe recovery action.

Do not return raw database or secret-bearing model errors to users.

### 15. Observability rules

Every cross-service operation carries a trace ID.

Every background job records:

- start;
- completion;
- retry;
- terminal failure;
- relevant object IDs;
- version.

Add metrics before optimizing.

### 16. Performance rules

- do not put VLM inference on ROS callback threads;
- do not store video in PostgreSQL;
- do not run vector search before structured filters;
- batch sync and model work;
- use caching with explicit versioned keys;
- measure before introducing distributed complexity.

### 17. Dependency rules

- prefer established projects listed in the architecture;
- do not add overlapping infrastructure without justification;
- pin dependencies;
- record licenses;
- avoid SDKs that force cloud dependence;
- isolate optional model providers behind plugins.

### 18. Task completion template

For each task, report:

```text
Task ID:
Summary:
Files changed:
Tests added:
Commands run:
Acceptance result:
Security notes:
Performance notes:
Docs updated:
Remaining risks:
```

### 19. Milestone completion template

```text
Milestone:
Demo:
Acceptance gates:
Passed:
Failed:
Benchmark delta:
Known limitations:
Upgrade notes:
Rollback notes:
```

### 20. Required repository commands

Implement and keep working:

```bash
just bootstrap
just fmt
just lint
just test
just test-integration
just test-security
just proto
just db-migrate
just dev
just demo
just bench-smoke
just docs
```

### 21. No fake completion

Do not mark work complete if:

- test is skipped;
- endpoint returns static mock data;
- TODO is hidden in code;
- security is disabled by default;
- UI is disconnected from real data;
- benchmark uses hard-coded result;
- replay is nondeterministic;
- error path is untested.

Mocks are allowed only for isolated tests and explicitly labeled demo fixtures.

### 22. Decisions requiring human review

Pause for review before:

- breaking protocol change;
- changing core noun semantics;
- changing license;
- changing hard safety order;
- adding public-cloud dependency to hot path;
- changing deletion semantics;
- adding a model direct-write path;
- replacing PostgreSQL as source of truth;
- adding last-write-wins conflict resolution;
- weakening default-deny behavior.

### 23. Suggested first sprint

#### Day 1–2

- monorepo;
- toolchain;
- CI;
- common Protobuf;
- golden event fixture.

#### Day 3–5

- SQLite event ledger;
- append API;
- immutable-event tests;
- CLI ingest.

#### Day 6–8

- PostgreSQL event table;
- Hub append;
- sync skeleton;
- duplicate tests.

#### Day 9–10

- MCAP reference ingestion;
- timeline API;
- minimal Inspector timeline.

Sprint demo:

```text
MCAP fixture is ingested.
Events are visible.
Restart does not lose them.
Duplicate ingest does not duplicate state.
```

### 24. Suggested second sprint

- entity table;
- claim table;
- deterministic fixture proposer;
- one validator;
- belief projection;
- belief Inspector page;
- correction flow;
- replay hash.

Sprint demo:

```text
Two conflicting ownership claims remain visible.
Current belief is explained.
Correction preserves history.
```

### 25. Coding-agent master prompt

Use the following as the implementation prompt:

> You are the lead engineer for Engram, the open memory, validation, and authorization layer for Physical AI. Build the repository according to this specification and `tasks/agent_tasks.yaml`. Work in dependency order. Implement one vertical slice at a time. Preserve the distinctions Event → Claim → Belief → Authorization → Outcome. A model may propose claims but may never write beliefs or authorize physical actions directly. Events and claims are immutable. Conflicts are preserved. Cedar deterministic policy runs before MemTrust. Protected actions fail closed. The edge hot path must work without public-cloud access. For every task, add tests, documentation, telemetry, and error handling; run acceptance commands; then mark it complete. Do not silently simplify semantics, invent last-write-wins behavior, or claim completion with mocks. Stop for human review before any breaking protocol, safety-order, license, deletion, or source-of-truth change.

### 26. Final definition of done

The full product is done when:

- EMP v1 is stable;
- event history is durable and replayable;
- beliefs are evidence-grounded;
- cheap VLMs can be swapped;
- validator DAG is traceable;
- active verification works;
- MemTrust governs memory use;
- Cedar governs authority;
- memory compiles for several planner types;
- Skill IR transfers a procedure across robots;
- edge works offline;
- two robots share memory safely;
- Inspector explains every decision;
- MemoryGym is reproducible;
- open-source quick start works;
- security and operations gates pass.

<!-- END docs/14_CODING_AGENT_INSTRUCTIONS.md -->

---

<!-- BEGIN docs/15_REFERENCE_REPOSITORIES.md -->

## 15 — Reference Repositories and Build Inspiration

### 1. Rule

Engram should integrate mature infrastructure where the problem is already solved.

Engram should build the parts that are unique to physical memory:

- the Engram Memory Protocol;
- immutable event and evidence lineage;
- bitemporal claims and beliefs;
- cross-robot identity;
- evidence dependency;
- validator DAGs;
- active verification;
- MemTrust;
- memory compilation;
- Skill IR;
- physical-memory benchmarks.

Do not combine several existing products behind one API and call that Engram.

### 2. Primary repository map

| Repository | Learn or reuse | Engram boundary |
|---|---|---|
| `rerun-io/rerun` | Multimodal logging, timeline scrubbing, 2D/3D evidence viewer, Rust/Python/C++ developer experience | Rerun shows evidence; Engram owns claims, beliefs, validation, authorization, and explanation |
| `huggingface/lerobot` | Robot adapter ergonomics, episode/dataset conventions, hardware-agnostic interfaces | Engram does not replace robot control or policy training |
| `getzep/graphiti` | Episodes, temporal facts, supersession, provenance, hybrid retrieval | Engram needs physical evidence, bitemporality, identity uncertainty, offline sync, policy, and action outcomes beyond Graphiti |
| `foxglove/mcap` | Raw indexed robot evidence container | MCAP is not the belief or state database |
| `temporalio/temporal` | Durable long-running workflows and replay | Use for deep verification, not the millisecond action hot path |
| `cedar-policy/cedar` | Typed deterministic authorization | Cedar decides permission; MemTrust decides whether memory is safe to use within allowed authority |
| `nats-io/nats-server` | Site event streams, persistence, simple edge/site operations | Robots use Engram gRPC; NATS is an internal site transport |
| `MIT-SPARK/Hydra` | Hierarchical real-time scene graphs | Engram adds personal, temporal, normative, procedural, and cross-robot memory |
| `concept-graphs/concept-graphs` | Open-vocabulary object-centric spatial mapping | Use as an optional spatial projection, not canonical truth |
| `BehaviorTree/BehaviorTree.CPP` | Portable asynchronous procedure execution and observability | Engram owns Skill IR and compiles it into BT nodes |
| `vllm-project/vllm` | High-throughput local multimodal model serving | Engram routes by capability; it does not couple schemas to a model provider |
| `mlc-ai/xgrammar` | Constrained structured decoding | Model output remains a proposal even when schema-valid |
| `BerriAI/litellm` | Provider and endpoint abstraction patterns | Do not make a hosted model gateway mandatory |
| `langfuse/langfuse` | Trace/evaluation UX and self-hosted observability | Engram traces physical evidence, beliefs, policies, and outcomes—not only prompts |
| `open-rmf/rmf` | Heterogeneous fleet adapters and task coordination | Engram complements fleet orchestration; it does not own traffic scheduling |
| `spiffe/spire` | Workload identity and short-lived credentials | Engram maps workload identities into tenant/site/robot principals |
| `mem0ai/mem0` | Quick-start and SDK usability | Conversational vector memory is not the Engram truth model |
| `letta-ai/letta` | Explicit persistent state and model-independent memory | Engram adds physical evidence, identity, bitemporal state, and action authorization |
| `Connoriginal/MEMENTO` | Personalized embodied-memory tasks and evaluation | Use as benchmark inspiration and adapter, not production architecture |
| `deepseek-ai/Engram` | Naming/search collision awareness only | It is an unrelated LLM architecture; use `generalrobotics/engram` and namespaced packages |

### 3. Integrate directly

Engram should normally consume these as dependencies or adapters:

```text
MCAP
Rerun
PostgreSQL
PostGIS
pgvector
NATS JetStream
Temporal
Cedar
SPIFFE/SPIRE
ONNX Runtime
vLLM or SGLang
LeRobotDataset
ROS 2
OpenTelemetry
```

Every integration must be hidden behind an Engram-owned interface.

This prevents a third-party API from becoming the public Engram contract.

### 4. Do not inherit these mistakes

#### Do not make a graph database the only source of truth

Graphs are excellent projections.

They are not enough for:

- immutable event history;
- bitemporal validity;
- transactional action decisions;
- tenant isolation;
- deletion workflows;
- deterministic replay.

#### Do not make free-form agent dialogue the orchestration model

Use typed validators and durable workflows.

Every result needs:

- a schema;
- a version;
- evidence;
- reason codes;
- dependencies;
- a deadline;
- a failure state.

#### Do not copy a model provider abstraction into the domain model

The core says:

```text
capability = contradiction_analysis
```

It does not say:

```text
call_kimi()
```

#### Do not let a viewer become the database

Rerun and similar tools are visual projections.

The canonical history remains the signed event ledger.

#### Do not treat model consensus as independent evidence

Several models consuming the same frame share the same evidence root.

### 5. Required upstream tracking

Create a dependency register with:

- repository URL;
- pinned commit/tag;
- license;
- security contact;
- update cadence;
- data format compatibility;
- optional versus required status;
- replacement interface;
- known operational risks.

Review it before every stable release.

<!-- END docs/15_REFERENCE_REPOSITORIES.md -->

---

<!-- BEGIN docs/16_LOCKED_DECISIONS_AND_OPEN_QUESTIONS.md -->

## 16 — Locked Decisions and Open Questions

### 1. Why this file exists

A coding agent should not repeatedly reopen settled architecture.

It also should not silently decide unresolved business, legal, hardware, or safety questions.

This file separates the two.

### 2. Locked product decisions

The following are product invariants for v1.

1. Product name: **Engram**.
2. Public repository namespace target: `generalrobotics/engram`.
3. Engram is a memory, validation, compilation, and authorization substrate—not a full AgentOS.
4. Events are immutable.
5. Claims are append-only and defeasible.
6. Current beliefs are projections that can be rebuilt.
7. World-valid time and record time are separate.
8. A model creates proposals, not truth.
9. Evidence dependency is explicit.
10. Unresolved identity is a valid state.
11. Identity merges are reversible through compensating history.
12. Retrieval never authorizes physical action by itself.
13. Deterministic policy and current authority are evaluated before MemTrust.
14. A deterministic denial cannot be overridden by a learned model.
15. Protected effects are reauthorized at commit time.
16. The robot action hot path works without public-cloud access.
17. The site is the default sovereignty boundary for personal and operational memory.
18. PostgreSQL is the canonical site database for v1.
19. SQLite is the canonical edge ledger for v1.
20. Protobuf/gRPC is the public machine protocol.
21. ROS 2 is an adapter, not the canonical protocol.
22. Rust owns the edge kernel and core deterministic runtime.
23. Python owns model training, evaluation, and most model workers.
24. C++ owns the primary ROS integration.
25. TypeScript/Next.js owns the Inspector.
26. MCAP stores raw robot evidence.
27. Rerun is the default physical-evidence viewer integration.
28. NATS is the default internal site event transport.
29. Temporal is the default deep verification workflow engine.
30. Cedar is the default deterministic authorization language.
31. Facts and semantic procedures may transfer between robots.
32. Raw control traces transfer only under explicit embodiment compatibility.
33. The protocol and usable reference runtime are Apache-2.0.
34. The open-source version must not require a paid cloud or paid model.
35. Benchmark and safety limitations must be visible, not hidden.

Changing any locked decision requires an accepted RFC.

### 3. Default implementation decisions

These defaults may be changed through an ordinary ADR if public semantics remain unchanged.

| Area | Default |
|---|---|
| Content hash | BLAKE3 |
| Site object storage | S3-compatible API |
| Semantic index | pgvector HNSW |
| Local model serving | vLLM-compatible endpoint |
| Edge compact inference | ONNX Runtime |
| Development deployment | Docker Compose |
| Site orchestration | K3s/Helm when needed |
| Telemetry | OpenTelemetry + Prometheus/Grafana |
| Build command runner | `just` |
| Python environment | `uv` |
| JavaScript workspace | `pnpm` |
| Protocol compatibility | Buf lint/breaking checks |
| Event delivery | At least once; idempotent application |
| Default authorization | Deny |
| Unknown memory action | Verify or abstain according to risk |

### 4. Questions that must be answered before the first physical pilot

1. Which two robot embodiments are used?
2. Which site type is first: lab, warehouse, hospital logistics, hotel, or factory?
3. Which exact actions are permitted during shadow mode?
4. Which actions remain operator-mediated?
5. Which emergency-stop and certified safety system exists outside Engram?
6. Which evidence modalities may be retained?
7. How long may raw video and audio be retained?
8. Which people can grant or revoke which permissions?
9. What is the site-specific risk profile?
10. What is the fallback when the site hub is unavailable?
11. What constitutes successful physical postcondition verification?
12. What external inventory/access systems can be queried?
13. Which human clarification channel is acceptable?
14. Which study or operational consent process applies?
15. Which model weights and licenses are approved at the site?

The coding agent may build configurable interfaces for these.

It must not invent the final policy values.

### 5. Questions that must be answered before public v1.0

1. Final trademark and package-name clearance for Engram.
2. GitHub organization and governance owners.
3. Supported operating systems and CPU architectures.
4. Supported ROS distributions and minimum versions.
5. Minimum PostgreSQL, NATS, Temporal, Cedar, and MCAP versions.
6. Default redistributable model or recorded-response demo.
7. Third-party model and benchmark data licenses.
8. Security disclosure and response staffing.
9. Stable protocol support window.
10. Data migration and deprecation policy.
11. Public benchmark submission and anti-cheating rules.
12. Which parts, if any, require contributor assignment beyond DCO.

### 6. Questions that must be answered before regulated deployment

These are outside an autonomous coding agent's authority.

- Applicable sector and jurisdictional regulation.
- Human-subject or ethics review.
- Safety certification boundary.
- Accessibility obligations.
- Biometric and voice-processing rules.
- Medical, industrial, vehicle, or workplace requirements.
- Insurance and incident reporting.
- Records retention and legal hold.
- Cross-border data transfer.

### 7. Conflict rule

When the specification is ambiguous, apply this order:

1. Physical safety and external certified controller constraints.
2. Security, privacy, and deterministic authorization requirements.
3. Append-only history, bitemporality, tenant isolation, and replayability.
4. Public EMP contracts.
5. Acceptance criteria and tests.
6. Performance and convenience.

Open an RFC instead of weakening a higher rule.

<!-- END docs/16_LOCKED_DECISIONS_AND_OPEN_QUESTIONS.md -->

---

<!-- BEGIN docs/17_REQUIREMENTS_TRACEABILITY.md -->

## 17 — Requirements Traceability

This table connects product requirements to build tasks and verification.

**Requirements:** 57

### Functional and non-functional requirements

| Requirement | Priority | Category | Target | Primary tasks |
|---|---:|---|---|---|
| `FR-EVT-001` — Append immutable events | P0 | Events | v1.0 | `M1-001`, `M1-003`, `M1-004`, `M1-006`, `M1-010` |
| `FR-EVT-002` — Link events to evidence and causal parents | P0 | Events | v1.0 | `M1-005`, `M1-009`, `M2-003` |
| `FR-EVT-003` — Deterministic event replay | P0 | Events | v1.0 | `M1-008`, `M1-010` |
| `FR-CLM-001` — Separate claims from beliefs | P0 | Claims | v1.0 | `M2-002`, `M4-007`, `M5-010` |
| `FR-CLM-002` — Bitemporal claims | P0 | Claims | v1.0 | `M2-002`, `M2-004` |
| `FR-CLM-003` — Preserve superseded and contradicted claims | P0 | Claims | v1.0 | `M2-003`, `M2-008` |
| `FR-ID-001` — Persistent entity identities | P0 | Identity | v1.0 | `M2-001`, `M5-004` |
| `FR-ID-002` — Unresolved identity hypotheses | P0 | Identity | v1.0 | `M2-010`, `M5-004` |
| `FR-ID-003` — Reversible merges and splits | P1 | Identity | v1.0 | `M2-001`, `M2-010` |
| `FR-VAL-001` — Typed validator DAGs | P0 | Validation | v1.0 | `M5-001`, `M5-002`, `M5-013` |
| `FR-VAL-002` — Evidence dependency graph | P0 | Validation | v1.0 | `M5-009`, `M5-010` |
| `FR-VAL-003` — Version all epistemic logic | P0 | Validation | v1.0 | `M4-005`, `M5-011` |
| `FR-VAL-004` — Propose active verification | P1 | Validation | v1.0 | `M9-001`, `M9-002` |
| `FR-BLF-001` — Materialize current beliefs | P0 | Beliefs | v1.0 | `M2-006`, `M5-010` |
| `FR-BLF-002` — Rebuild beliefs from history | P0 | Beliefs | v1.0 | `M2-007`, `M2-011` |
| `FR-QRY-001` — Multidimensional memory query | P0 | Query | v1.0 | `M6-001`, `M6-002`, `M6-003`, `M6-004` |
| `FR-QRY-002` — Return uncertainty and evidence | P0 | Query | v1.0 | `M6-005`, `M6-007`, `M6-008` |
| `FR-AUT-001` — Deterministic policy before MemTrust | P0 | Authorization | v1.0 | `M7-001`, `M7-002`, `M7-003`, `M7-008`, `M8-010` |
| `FR-AUT-002` — Memory-use decision vocabulary | P0 | Authorization | v1.0 | `M8-008`, `M8-009`, `M8-010` |
| `FR-AUT-003` — Commit-time reauthorization | P0 | Authorization | v1.0 | `M7-005`, `M7-006` |
| `FR-AUT-004` — Store complete decision inputs | P0 | Authorization | v1.0 | `M8-010`, `M8-012` |
| `FR-OUT-001` — Record outcomes and postconditions | P0 | Outcomes | v1.0 | `M8-010`, `M9-004`, `M9-008`, `M10-006` |
| `FR-ROB-001` — Robot capability manifests | P0 | Robotics | v1.0 | `M3-007`, `M10-003` |
| `FR-ROB-002` — ROS 2 and generic adapters | P0 | Robotics | v1.0 | `M3-008`, `M3-009`, `M3-012` |
| `FR-SYN-001` — Idempotent offline synchronization | P0 | Synchronization | v1.0 | `M3-001`, `M3-003`, `M3-004`, `M3-005`, `M3-012` |
| `FR-SYN-002` — Preserve concurrent conflicts | P0 | Synchronization | v1.0 | `M1-008`, `M2-006`, `M3-012` |
| `FR-CMP-001` — Compile core memory representations | P0 | Compiler | v1.0 | `M6-007`, `M6-008`, `M6-009`, `M6-011` |
| `FR-CMP-002` — Compile advanced representations | P1 | Compiler | v1.0 | `M6-009`, `M10-004`, `M10-009` |
| `FR-SKL-001` — Portable Skill IR | P1 | Procedures | v1.0 | `M10-001`, `M10-002`, `M10-003`, `M10-010` |
| `FR-UI-001` — Explain beliefs and decisions | P0 | Inspector | v1.0 | `M1-009`, `M2-009`, `M5-012`, `M8-012` |
| `FR-UI-002` — Authorized correction and deletion | P0 | Inspector | v1.0 | `M2-008`, `M13-002`, `M13-003` |
| `FR-CLI-001` — Complete developer CLI | P0 | Developer Experience | v1.0 | `M1-007`, `M6-011`, `M12-002`, `M12-003`, `M12-005` |
| `FR-SEC-001` — Enforce scopes | P0 | Security | v1.0 | `M0-007`, `M6-001`, `M7-010` |
| `FR-SEC-002` — Encrypt traffic and evidence | P0 | Security | v1.0 | `M3-006`, `M13-003` |
| `FR-SEC-003` — Complete audit logs | P0 | Security | v1.0 | `M7-007`, `M8-012`, `M13-008` |
| `FR-EXP-001` — Memory-annotated LeRobot export | P1 | Data Export | v1.0 | `M3-009`, `M14-001` |
| `FR-BEN-001` — MemoryGym benchmark suite | P0 | Benchmarks | v1.0 | `M8-001`, `M12-003`, `M12-004` |
| `NFR-REL-001` — Acknowledged event durability | P0 | Reliability | v1.0 | `M1-010`, `M3-012` |
| `NFR-REL-002` — Deterministic replay | P0 | Reliability | v1.0 | `M2-007`, `M5-011`, `M8-012` |
| `NFR-OFF-001` — Offline operation | P0 | Edge | v1.0 | `M3-002`, `M3-010`, `M3-012` |
| `NFR-LAT-001` — Local policy latency | P0 | Performance | v1.0 | `M7-002`, `M12-011` |
| `NFR-LAT-002` — Local MemTrust latency | P0 | Performance | v1.0 | `M8-011`, `M8-015` |
| `NFR-LAT-003` — Memory query latency | P0 | Performance | v1.0 | `M6-012` |
| `NFR-SEC-001` — Tenant isolation | P0 | Security | v1.0 | `M0-007`, `M1-004`, `M6-001` |
| `NFR-SEC-002` — Signed runtime artifacts | P0 | Security | v1.0 | `M3-005`, `M7-009`, `M12-006` |
| `NFR-PRV-001` — Site-local raw evidence default | P0 | Privacy | v1.0 | `M1-005`, `M13-002` |
| `NFR-PRV-002` — Deletion propagation | P0 | Privacy | v1.0 | `M13-003` |
| `NFR-CMP-001` — Protocol compatibility | P0 | Compatibility | v1.0 | `M0-004`, `M3-001`, `M12-001` |
| `NFR-OBS-001` — End-to-end traceability | P0 | Observability | v1.0 | `M0-009`, `M8-012`, `M13-008` |
| `NFR-DX-001` — One-command recorded demo | P0 | Developer Experience | v1.0 | `M11-009`, `M12-005`, `M12-010` |
| `NFR-ML-001` — Probability calibration | P0 | ML Quality | v1.0 | `M8-004`, `M8-005`, `M8-006`, `M8-015` |
| `NFR-ML-002` — Structural-shift testing | P0 | ML Quality | v1.0 | `M8-013`, `M8-015` |
| `NFR-SAF-001` — No learned grant of authority | P0 | Safety | v1.0 | `M7-008`, `M8-010` |
| `NFR-SAF-002` — Degraded-mode conservatism | P0 | Safety | v1.0 | `M3-010`, `M8-011` |
| `NFR-OSS-001` — Open usable core | P0 | Open Source | v1.0 | `M12-005`, `M12-010`, `M12-012` |
| `NFR-OPS-001` — Backup and restore | P1 | Operations | v1.0 | `M13-004` |
| `NFR-SCL-001` — Million-event Inspector fixture | P1 | Scale | v1.0 | `M1-009`, `M6-012` |

### Completion rule

A task can be complete while a requirement remains incomplete.

A requirement is complete only when:

1. every acceptance criterion has evidence;
2. the listed verification passes;
3. the relevant milestone gate passes;
4. no higher-order safety or privacy invariant is weakened;
5. the result is recorded in release traceability.

The machine-readable source is [`../requirements/requirements.yaml`](requirements/requirements.yaml).

<!-- END docs/17_REQUIREMENTS_TRACEABILITY.md -->

---

<!-- BEGIN SOURCES.md -->

## Engram Product Specification — Primary Sources

**Research review date:** 4 August 2026

This file records the primary technical projects and standards used to select the build stack. Implementation must pin exact versions, commits, container digests, and licenses during execution. A repository URL in this document is not approval to redistribute its data or model weights.

### Robotics and data

- ROS 2 documentation and releases: https://docs.ros.org/
- LeRobot documentation and repository: https://huggingface.co/docs/lerobot/ and https://github.com/huggingface/lerobot
- MCAP specification and repository: https://mcap.dev/ and https://github.com/foxglove/mcap
- Rerun repository and architecture: https://github.com/rerun-io/rerun
- Open-RMF repository: https://github.com/open-rmf/rmf
- BehaviorTree.CPP repository: https://github.com/BehaviorTree/BehaviorTree.CPP
- Hydra repository: https://github.com/MIT-SPARK/Hydra
- ConceptGraphs repository: https://github.com/concept-graphs/concept-graphs
- OpenUSD: https://openusd.org/ and https://github.com/PixarAnimationStudios/OpenUSD

### Protocol, storage, and distributed systems

- Protocol Buffers language and best practices: https://protobuf.dev/
- gRPC core concepts: https://grpc.io/docs/what-is-grpc/core-concepts/
- PostgreSQL documentation: https://www.postgresql.org/docs/
- PostgreSQL range types: https://www.postgresql.org/docs/current/rangetypes.html
- PostgreSQL row security: https://www.postgresql.org/docs/current/ddl-rowsecurity.html
- PostGIS: https://postgis.net/documentation/
- pgvector: https://github.com/pgvector/pgvector
- NATS and JetStream: https://docs.nats.io/ and https://github.com/nats-io/nats-server
- Temporal: https://docs.temporal.io/ and https://github.com/temporalio/temporal
- Apache Iceberg: https://iceberg.apache.org/docs/latest/
- CloudEvents: https://cloudevents.io/
- W3C PROV: https://www.w3.org/TR/prov-overview/

### Policy, identity, and security

- Cedar policy language: https://www.cedarpolicy.com/ and https://github.com/cedar-policy/cedar
- SPIFFE/SPIRE: https://spiffe.io/ and https://github.com/spiffe/spire
- Open Policy Agent, retained as an optional adapter: https://www.openpolicyagent.org/docs/

### Model serving and structured inference

- ONNX Runtime execution providers: https://onnxruntime.ai/docs/execution-providers/
- vLLM documentation and repository: https://docs.vllm.ai/ and https://github.com/vllm-project/vllm
- SGLang repository: https://github.com/sgl-project/sglang
- XGrammar repository: https://github.com/mlc-ai/xgrammar
- LiteLLM repository: https://github.com/BerriAI/litellm

### Temporal and agent memory inspiration

- Graphiti: https://github.com/getzep/graphiti
- Mem0: https://github.com/mem0ai/mem0
- Letta: https://github.com/letta-ai/letta
- MEMENTO: https://github.com/Connoriginal/MEMENTO

### Observability and developer experience

- OpenTelemetry: https://opentelemetry.io/docs/
- Langfuse: https://github.com/langfuse/langfuse
- K3s: https://docs.k3s.io/

### Naming note

DeepSeek maintains an unrelated repository named Engram:

- https://github.com/deepseek-ai/Engram

The product specification therefore uses namespaced repository, package, image, and protocol identifiers such as `generalrobotics/engram`, `engram-physical-ai`, `engramd`, and Engram Memory Protocol.

<!-- END SOURCES.md -->

---
