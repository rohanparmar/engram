# Engram

> **One memory. Any robot. Every belief traceable.**

Engram is the open memory, validation, compilation, and authorization layer for
Physical AI. It is designed to preserve evidence and history, form defeasible
beliefs, compile scoped memory for different planners, and keep permission
separate from truth.

The repository is being implemented milestone by milestone from the versioned
specification bundle. Its functionality-first localhost spine now exercises
signed evidence, immutable Claims, deterministic Beliefs, scoped query and
memory compilation, commit-time Decisions and Outcomes, and cross-robot Skill
IR. These are working prototype capabilities; formal task acceptance,
production hardening, and physical dispatch remain explicitly separate.

## Local development

Engram is built and run locally. There is no required hosted service or paid
model.

```bash
./scripts/bootstrap.sh   # first run when `just` is not installed yet
just doctor
just bootstrap
just fmt
just lint
just test
./engram version --json
```

`just doctor` is intentionally non-mutating. It reports whether the exact
repository-managed tools are ready and points to the bootstrap command when
they are not. `just bootstrap` downloads a checksum-verified mise binary,
installs only locked tool versions into `.cache/`, and validates every native
lockfile. Once bootstrapped, the `just` recipes automatically execute inside
that managed environment; no global language toolchain is used.

Documentation is built locally with `just docs`, validated with
`just docs-check`, and served only on `127.0.0.1` with `just docs-serve`.
The generated site is written below the ignored `.cache/docs/` boundary.

The PostgreSQL schema is applied to an explicit local connection with
`DATABASE_URL=... just db-up`; `just db-health` checks the exact migration
history, extensions, roles, and RLS posture. `just db-test` builds the locked
Engram database image and runs the destructive acceptance suite only inside a
throwaway container. See [`db/README.md`](db/README.md) before operating on an
existing database.

The complete localhost-only infrastructure stack starts with `just dev` and is
checked with `just dev-health`. It includes PostgreSQL, NATS JetStream, MinIO,
Temporal, and the OpenTelemetry Collector; Engram application services remain
honest `NOT_IMPLEMENTED` placeholders. `just dev-down` preserves named data.
`just reset-dev` permanently deletes only the validated local Compose project's
PostgreSQL/Temporal, NATS, and MinIO volumes. Read the
[`local development stack guide`](docs/local-development.md) before resetting
data or operating from a linked worktree.

## Five-minute unified MVP

Run Engram's complete local product story with one command:

```bash
just demo-mvp
```

From fresh disposable state, the command proves two related but deliberately
separate traces. The core trace admits a signed synthetic Event, preserves
immutable Claims, projects the current Belief, compiles scoped memory, records
Decisions, binds one semantic procedure to two Robot Manifests, executes both
bindings through the bundled out-of-process software fixture, and persists the
Executions and Outcomes. In parallel, the perception trace packages a checked-
in frame into deterministic MCAP, ingests a recorded SmolVLM response as one
traceable `PROPOSED` Claim, and proves that no Belief was written. The Inspector
is then left running with the identifiers and local URLs needed to present the
supported views.

For unattended proof with exact cleanup, run:

```bash
just demo-mvp-smoke
```

`just demo-mvp-clean-state-test` repeats the complete MVP twice from independent
build/runtime state and requires byte-identical receipts.

A pass ends with the stable receipts
`mvp_story=EVENT->CLAIM->BELIEF->MEMORY->DECISION->EXECUTION->OUTCOME`,
`vlm_proposal_story=MODEL_EVENT->PROPOSED_CLAIM->DERIVED_FROM->SOURCE_EVIDENCE`,
`vlm_proposal_evidence=EXACT_MCAP_VERIFIED`, `mvp=PASS`, and `smoke=PASS`. See the
[five-minute MVP walkthrough](docs/tutorials/mvp.md) for the presentation order,
expected screens, and exact trust boundary.

This is the capability-first software MVP. It uses a checked-in model response
and frame, Draft localhost policy/Authority adapters, PostgreSQL in a disposable
container, and two deterministic software robot profiles. It downloads no
model weights, does not command physical hardware, establish production
authorization, or claim live-model quality, safety, benchmark, or release
acceptance.

## Real local VLM candidate

The first real-perception slice runs a pinned SmolVLM model through a pinned
local llama.cpp server and returns a typed, provenance-bound proposal. Hub can
atomically retain the signed model-run Event, one canonical `PROPOSED` Claim,
and a `DERIVED_FROM` edge to the exact source Event Evidence reference. A run
outside the trusted calibration or privacy domain retains only its signed
quarantine Event and creates no Claim or Belief. Neither path can write a
Belief or Authority. The durable store independently re-evaluates a checked-in
exact-byte Draft domain-policy snapshot, requires a scoped `MODEL` Actor and
the referenced Evidence object's matching privacy, and requires the signed
model-run Event to bind the policy epoch and digest; each admitted Claim retains
the same receipt. The checked-in recorded-response and
hostile-output suite runs without downloading model weights:

```bash
just proposal-ingestion-test
just proposal-ingestion-postgres-test
```

See the [local VLM proposer guide](model-plugins/openai-compatible/README.md)
for the exact observed model/runtime artifacts, real-image command, trust
boundary, and retained output. Inspector presentation is the next
capability-first slice.

## Event-ledger localhost demo

Run the functionality-first M1 product spine with one command:

```bash
just demo-event-ledger
```

The command builds the event CLI and HTTP API, creates a fresh temporary SQLite
ledger, ingests the bundled causally closed signed EventEnvelope through the
CLI, and starts the API on `127.0.0.1:8081` plus the Inspector on
`127.0.0.1:4173`. It verifies the capability-protected timeline and exact
event-linked MCAP evidence, stops and restarts the API over the same ledger,
proves exact replay is `DUPLICATE`, and verifies the same event/evidence again.
It prints the fixture IDs, local URLs, and public demo capabilities, then remains
running until Ctrl-C. Shutdown removes only the command's temporary database
and logs.

The event path explicitly opts into the checked-in
`draft-candidate-not-approved` source policy. Its `ACCEPTED` status means only
that the local-candidate SQLite transaction committed; it is not authenticated
policy activation or production admission. Production-shaped ledger append
continues to fail closed until that authority exists.

Run the same path unattended and clean it up immediately with:

```bash
just demo-event-ledger-smoke
```

Ports can be changed with `ENGRAM_DEMO_API_PORT` and
`ENGRAM_DEMO_UI_PORT`; both must be distinct canonical integers from 1 through
65535 and remain bound to literal loopback. Linked worktrees whose Mise trust
has not been established may point `ENGRAM_DEMO_CARGO` and
`ENGRAM_DEMO_PYTHON` at explicit executable paths. Normal runs use the
repository-managed tools through `scripts/mise.sh exec --`.

This is a localhost alpha, not formal M1-011 completion. It uses synthetic and
public-test fixtures only; production identity/authorization, full chaos,
clean-stack acceptance, and the attended screenshot remain deferred. See the
[event-ledger tutorial](docs/tutorials/event-ledger.md) for the deterministic
receipt, Inspector steps, fixture provenance, and exact limitations.

## Ownership-transfer localhost demo

Run the M2 ownership product spine with one command:

```bash
just demo-ownership
```

The command builds `engram-http`, starts a fresh migrated PostgreSQL 18
container on a random loopback host port, and runs one localhost-only canonical
adapter. The adapter admits a signed synthetic Event, creates the blue mug,
Alice, and Bob, appends immutable ownership Claims plus exact `Bob-claim
SUPERSEDES Alice-claim` lineage, and records an open-ended wrong Alice Claim
after Bob. It then admits a signed correction Event and appends a new Bob Claim
with exact `new-Bob-claim CORRECTS late-Alice-claim` lineage without deleting
the original. The resulting projection returns Bob now and Alice then Bob in
history across independent world-time and record-time cuts.

The same command starts the real ownership API with a fresh SQLite ledger and
MCAP root, serves both Inspector pages on loopback, prints every fixture ID and
local URL, and monitors PostgreSQL, API, and UI until Ctrl-C. It removes only
its captured processes, exact container, and validated temporary directory.
Run the deterministic path unattended with:

```bash
just demo-ownership-smoke
```

The demo shares `ENGRAM_DEMO_API_PORT`, `ENGRAM_DEMO_UI_PORT`,
`ENGRAM_DEMO_CARGO`, and `ENGRAM_DEMO_PYTHON` with the M1 demo and additionally
accepts `ENGRAM_DEMO_DOCKER`. Port inputs must be distinct canonical integers;
executable overrides must resolve to one executable. See the
[claims-and-beliefs tutorial](docs/tutorials/claims-beliefs.md) for the exact
fixture, receipts, UI query, and trust boundary.

This is bounded product-spine evidence, not formal M2-012 completion. The
canonical correction flow, deterministic two-run clean-state proof, and root
gates are captured in the
[M2-012 candidate report](docs/task-reports/M2-012.md). Formal dependency
reconciliation, a pristine-host clean-machine run, production Authority and
security hardening, and release evidence remain outstanding.

## Ownership-to-action localhost demo

Run the connected operational loop with one command:

```bash
just demo-action-loop
```

The command reuses the ownership demo's fresh PostgreSQL 18 setup, projects the
blue mug's current owner as Bob, evaluates a low-risk handoff to Bob as `USE`,
and commits one tied `SUCCEEDED` Outcome. It then evaluates the same handoff to
Alice as `INSPECT`, proves commit returns HTTP 409, and verifies no Outcome was
written for that conservative path. The ownership, Event, and action-decision
Inspector pages are served on loopback. Interactive mode prints every fixture
and action receipt ID, both action endpoint URLs, all Inspector URLs, and the
random PostgreSQL port, then monitors the database, API, and UI until Ctrl-C.

Run the same fresh-state proof unattended with:

```bash
just demo-action-loop-smoke
```

The action recipes use the same validated port and executable overrides as
`demo-ownership`; cleanup targets only the captured processes, exact owned
container, and validated temporary directory. See the
[ownership-to-action tutorial](docs/tutorials/action-loop.md) for the exact
HTTP and persistence receipts. This is synthetic localhost product-spine
evidence, not formal M8-010/M8-012 completion or physical dispatch.

## Unified product-spine smoke

Run the complete functionality-first localhost slice with one command:

```bash
just demo-product-spine-smoke
```

From fresh disposable state, this proves the Event/Claim/Belief ownership
trace, trusted parameterized memory query, native three-view memory compiler,
Bob `USE` and tied `SUCCEEDED` Outcome, Alice `INSPECT` and rejected commit,
all Inspector routes, and one semantic procedure bound to two different robot
manifests without transferring body-local commands. It also replays the live
compiled snapshot byte-identically and validates the standalone query,
compiler, and Skill receipts twice. Successful completion prints `smoke=PASS`
and removes its exact PostgreSQL container, listeners, and temporary state.

This target is the capability-first localhost v0 receipt. It is not a formal
task-graph, production-readiness, safety-certification, or physical-robot
acceptance claim; those gates remain intentionally deferred.

## Deterministic simulated two-embodiment procedure pilot

Run the connected procedure path from fresh disposable state with:

```bash
just demo-two-robot-pilot-smoke
```

The pilot projects Bob as the current owner, then evaluates
`put_away_personal_item` once for `robot_a` and once for `robot_b`. That action
requires `robot_id` during `POST /v1/action-proposals:evaluate`; each `USE`
proposal returns the exact `execution_target` receipt authorized by its
Decision. `POST /v1/procedure-runs:execute` accepts only that `proposal_id`,
`decision_id`, the matching `robot_id`, and a stable `idempotency_key`.
Targeted procedure Decisions cannot use the generic Outcome-commit route.

Both executions use the same canonical `put_away_personal_item@7` procedure and
source hash. Robot A binds RGB inspection, parallel-jaw manipulation, and
differential-drive navigation; Robot B binds depth inspection, vacuum
manipulation, and omni-drive navigation. Their manifest versions, local skills,
and binding hashes stay distinct, while both use the shared
`engram-sim/in-process@v0` adapter identity. Robot B deterministically fails its
first grasp attempt, applies the bounded `alternative_grasp` recovery, passes
the `held($item)` checkpoint, and completes. Replaying Robot B with the same
semantic request and idempotency key returns the stored run with
`replayed: true` and does not create a second Outcome. Reservations, simulation
receipts, response receipts, and the Action proposal → Decision → Execution →
Outcome lineage are persisted under the scoped PostgreSQL context.
Reusing that proposal and Decision under an alternate idempotency key is
rejected rather than creating a duplicate execution.

This is a deterministic two-profile software simulation. It does not operate a
real robot, load generated XML in BehaviorTree.CPP, dispatch a ROS action,
exercise hardware, establish a benchmark, or support a production-safety
claim.

## Out-of-process bundled software-fixture pilot

Run the same two-embodiment path with execution outside the Inspector process:

```bash
just demo-two-robot-process-pilot-smoke
```

The smoke builds the deterministic `engram-process-adapter-fixture` beside the
`engram-http` executable and launches it for each authorized Robot A/B run. The
runtime accepts only that canonical sibling filename with the fixed
`engram-sim/process-fixture@v4` identity; arbitrary external executables and
adapter identities fail startup. Reservation, dispatch, the bounded
observation report, Engram-owned checkpoint/postcondition verification, the
run receipt, and the Action Outcome preserve that exact identity. Each
successful process-fixture Outcome also returns four synthetic `fixture://`
evidence references. The fixture cannot declare canonical success. Target
drift stops before launch, malformed or mismatched reports fail closed, and the
existing durable reservation prevents automatic redispatch after an ambiguous
process failure.

The private v4 fixture durably appends each robot-run event before advancing to
later work. A crash before terminalization therefore leaves an immutable local
progress prefix but no central receipt or Outcome. A successful reconnect now
returns that full Engram-validated prefix as explicitly robot-local provisional
progress while the run is `RUNNING` or `CANCEL_REQUESTED`. Its progress version
is independent of the lifecycle cursor, and cancellation intent does not freeze
an in-flight append. No raw adapter event, final status, receipt, or Outcome is
exposed through the active projection. After restart, cancellation terminalizes
exactly that prefix plus the final safe-stop proof; completed or recovered steps
retain their verified effects and evidence while untouched steps remain
cancelled. Reconnect then replays the same partial `CANCELLED` receipt, and the
central service records exactly one Outcome only after the terminal report
exists. A v4 Start without its robot-local journal fails before work rather than
falling back to an indistinguishable in-memory report.

Terminal procedure responses also separate how execution ended from what the
available evidence establishes about its effects. The existing `CANCELLED`
status remains the compatibility Outcome status, while an additive revisioned
operator projection reports `SAFE_STOPPED`, preserves achieved prefix effects,
exposes the aggregate terminal effect verdict, marks unverified suffix and goal
effects `UNKNOWN`, and leaves compensation `UNKNOWN` and unauthorized. The
aggregate remains unknown when unmapped/conflicting evidence cannot be assigned
to a named effect even if every named row is achieved. The immutable terminal
receipt records the terminal-time conclusion; late evidence is explicitly
append-and-reproject and requires fresh authorization for any follow-up action.
The private HTTP Interface now appends actor-attributed assessments and exposes
a capability-bound assessment workspace without rewriting revision 0.
Projection reads, workspace reads, and appends default-deny unless the same
bounded local Draft capability is configured and presented. This capability is
an Interface admission mechanism with `authority_evaluated: false`; it is not
accepted Engram Authority and cannot authorize a physical effect.

The workspace returns the exact terminal receipt, the current projection at a
fixed history snapshot, newest-first immutable history pages, a snapshot-bound
append gate, and a `RECEIPT_ONLY` evidence-reference catalog. PostgreSQL schema
version 7 adds an immutable, RLS-scoped access receipt and receipt hash for each
new assessment. Existing schema-v6 assessment rows remain readable with a null
access receipt, which means only that their historical Draft admission cannot
be reconstructed. An exact assessment replay returns its original assessment
and original nullable access receipt while a separate `latest` envelope reports
the actual current head.

PostgreSQL is the default journal. `ENGRAM_ASSESSMENT_STORE=sqlite` selects an
edge-local journal at the separate path required by
`ENGRAM_ASSESSMENT_SQLITE_PATH`; PostgreSQL still owns the immutable terminal
receipt and revision 0, and the two journals are not replicas and do not
synchronize. The path must be absolute and resolve to a different filesystem
object from the Event ledger; relative, symlink, and hardlink aliases are
rejected. The separate file preserves the Event ledger's exact owned schema.
This bounded private Draft slice may refine
only an existing effect's verdict, required reason, and revision-0
evidence-reference set. It cannot change execution history, termination, the
Outcome or its terminal aggregate, admit evidence, decide or grant Authority,
authorize compensation, or dispatch a physical action. See the
[Inspector API prototype](services/inspector-api/README.md) for configuration,
operator guidance, and the exact workspace/append contract.

This proves an out-of-process software-fixture seam, not a physical robot or
the future public gRPC/ROS/BehaviorTree.CPP protocol. The synthetic references
are test-fixture lineage, not physical evidence. Hardware dispatch still
requires explicit approval, exact endpoints, and the missing runtime-side
idempotency and reconciliation contract.

## Cross-robot Skill IR demo

Run the first body-independent procedure proof with:

```bash
just demo-skill-transfer
```

One immutable `put_away_personal_item@7` semantic procedure binds to Robot A's
RGB, parallel-jaw, and differential-drive skills and Robot B's depth, vacuum,
and omni-drive skills. Both bindings retain the same source-procedure hash but
produce different robot-manifest-bound hashes and BehaviorTree.CPP XML. Memory,
current-authority, and post-effect verification checkpoints are inserted; raw
controller gains, trajectories, and actuator commands stay in each robot's
manifest and are never copied into the portable result.

This is a deterministic prototype slice of M10-001/M10-003/M10-004/M10-010,
not formal completion. It does not persist procedure versions, load the XML in
BehaviorTree.CPP, bind ROS actions, execute recovery, or connect an Outcome.
The exact boundary and receipts are in
[`docs/task-reports/M10-003.md`](docs/task-reports/M10-003.md).

`./engram version --json` reports the development release, exact checkout SHA
and dirty marker, build timestamp, draft EMP compatibility, database schema,
and active model/policy versions. The current empty model and policy inventories
mean no such artifact is active; they are not missing or inferred values. See
the [versioning contract](docs/versioning.md).

The first bootstrap needs Git plus either Docker or curl. Supported hosts,
architecture boundaries, the ROS Python split, and the controlled upgrade
process are documented in
[`docs/supported-platforms.md`](docs/supported-platforms.md).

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

## Functionality-first ownership bridge

The localhost Inspector API can optionally project the fixed `owned_by`
prototype from the accepted PostgreSQL schema. It loads immutable Claims and
`SUPERSEDES` lineage under transaction-local RLS context, delegates all
adjudication to `engram_state::project_ownership`, and persists current/history
Beliefs plus Claim lineage. The existing SQLite event and MCAP evidence routes
still run when ownership is not configured.

Build the API and run the disposable real-PostgreSQL tracer with:

```bash
./scripts/mise.sh exec -- cargo build -p engram-inspector-api
tests/ownership_projection_api.sh
```

The tracer proves Alice-to-Bob current/history, late-recorded input immunity,
stable Belief identity on a material reprojection, and idempotent
`UNCHANGED` replay. See
[`services/inspector-api/README.md`](services/inspector-api/README.md) for the
five required environment variables and exact JSON interface.

This is product-spine evidence only. M2 task statuses remain unchanged, and
the complete validator, outbox, recorded-as-of, evidence-independence,
hardening, and release gates remain future work.

## Contributing and project policy

Engram welcomes focused contributions that preserve its contracts and safety
invariants. Start with [CONTRIBUTING.md](CONTRIBUTING.md), sign every commit under
the [Developer Certificate of Origin](DCO.md), and use the public
[governance](GOVERNANCE.md) and [RFC](docs/rfcs/README.md) processes for semantic
or cross-cutting changes.

- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy and private vulnerability reporting](SECURITY.md)
- [Apache-2.0 license](LICENSE)
- [Attribution notice](NOTICE)
- [GitHub issue templates](.github/ISSUE_TEMPLATE/)
- [Pull request template](.github/pull_request_template.md)

Engram does not bundle third-party model weights. Contributions involving code,
dependencies, data, prompts, models, fixtures, or generated artifacts must record
their source, license, version or digest, and redistribution terms.

## Status

Task progress is authoritative in the task graph and its linked completion
reports. A task is marked `DONE` only after its acceptance evidence is recorded
and the branch has passed the root quality gate.
