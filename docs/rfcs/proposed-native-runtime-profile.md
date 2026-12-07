# Proposed optional native runtime profile

- **Status:** Draft; no acceptance or profile activation
- **Authors:** Engram contributors; prepared by Codex for maintainer review
- **Created:** 2026-09-10
- **Discussion:** Pending maintainer review; no public discussion URL assigned
- **Supersedes:** None
- **Superseded by:** None

## Summary

Propose an optional Engram-owned robot application runtime around the independently
usable memory, validation, compilation and authorization core. A memory-only
installation keeps its existing dependency and service boundaries. The native
runtime stays disabled by default; installing or discovering a package does not
start a supervisor, discover devices, download models or enable effects.

The proposal seeks a scoped extension of locked product decision **3**, a separate
live-stream transport architecture, and a distinct native MuJoCo simulation
profile. It does not replace EMP, NATS, the Homewalk Habitat reference, existing
consent rules or current-authority checks. Neither this Draft nor the general
implementation objective records acceptance of a locked decision.

## Motivation

The [canonical product specification](https://github.com/rohanparmar/engram/blob/9e93795/Engram_Product_Spec_v1.0.md), section
16, locked product decision 3, states:

> Engram is a memory, validation, compilation, and authorization substrate—not a full AgentOS.

The integrated [product specification](../planning/2026-09-10-integrated-product/PRODUCT_SPEC.md)
proposes native application supervision, IO, robot capabilities, simulation and
operator interfaces. Its decisions D-01–D-03 explicitly require reconciling that
expansion with the existing locks. The [delivery plan](../planning/2026-09-10-integrated-product/DELIVERY_PLAN.md)
places source reconciliation and accepted boundary decisions before dependent
public runtime contracts.

The supplied Native/DimOS specification archive (`docs/campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz`)
contains the relevant requirements in members `docs/01_SCOPE_AND_AUDIT.md`,
`docs/02_ARCHITECTURE.md`, `docs/03_RUNTIME_IO.md`, `docs/08_HARDWARE_SIMULATION.md`
and `tasks/agent_tasks.jsonl` (NP-GOV-02/03/05, NP-IO-03 and NP-SIM-02).
The archive manifest (`docs/campaigns/native-runtime/sources/native-dimos-spec-20260907.manifest.json`)
preserves exact source hashes. Archive retention is not adoption of proposed
contracts or approval of third-party artifacts.

Under [domain routing](../agents/domain.md) and the [RFC process](https://github.com/rohanparmar/engram/blob/9e93795/GOVERNANCE.md#rfc-process),
this is material public architecture and a locked-product boundary change, so
an ordinary implementation ADR cannot settle it.

## Detailed design

### Proposed decision scopes

| Scope | Proposed decision | Approval boundary |
|---|---|---|
| D-01: optional native product profile | Extend decision 3 to permit an optional Engram-owned application platform; the default core remains a memory, validation, compilation and authorization substrate independently consumable by other runtimes. | Explicit human approval of this bounded locked-decision extension and recorded RFC acceptance. |
| D-02: live-stream evaluation only | Evaluate Zenoh and shared memory within nonpublic, optional test profiles for high-rate observations, explicit peers and bounded QoS. EMP Protobuf/gRPC remains the public protocol; NATS remains the default site event transport. | No public stream wire, SDK, effect lease or setpoint permission is approved here. Any public carrier/protocol extension requires a separate explicit review against locked decisions 20, 21 and 28 before promotion. |
| D-03: native physics profile | Qualify MuJoCo as the first native physics track while preserving Homewalk's LiDAR-first/LingBot/OpenUSD/Habitat reference and its acceptance obligations. | Explicit acceptance of the additional native engine/profile scope; separate review is required to replace a Homewalk reference or assert cross-engine equivalence. |

Proposed wording for the decision-3 extension, for a maintainer to accept or
revise: “Engram's default core is an independently usable memory, validation,
compilation and authorization substrate. An optional, explicitly enabled
Engram-owned robot application platform may compose that core without weakening
its trust boundaries or imposing its runtime dependencies on core consumers.”
This text does not edit or supersede the canonical locked decision while Draft.

The requested human decisions are **D-01 architectural direction** (the bounded
decision-3 extension) and **D-03 architectural direction** (an additional native
physics track). D-02 requests evaluation scope only, not a new public protocol.
A maintainer may accept, reject or defer each scope separately. Any eventual
record must identify this exact RFC revision, the approved and deferred scopes,
required reviewers, explicit human approval, date, rationale and follow-up tasks.
Neither an architecture decision nor a successful evaluation marks a capability
DONE or supplies implementation, deployment or empirical qualification evidence.

### Ownership and installation

The existing Edge owns durable local admission, bounded policy/context behavior,
and synchronization; Hub owns canonical site state and projections. Native Rust
supervision owns module lifecycle, scheduling and resource enforcement. Capability
workers may run perception, planning, models, simulation and hardware adapters.
Those workers produce observations and proposals; they do not directly write
canonical Beliefs or grant Authority. Language responsibilities in locked
choices 22–25 remain applicable.

An optional runtime installation must run without importing `dimos`, invoking a
DimOS daemon or requiring Dimensional services. Declared third-party libraries,
engines and SDKs may remain dependencies after individual artifact review. A
rename around an unchanged upstream service does not meet native ownership.

One deployed session has one explicit owner for each robot resource, task and
operator connection. Existing Homewalk planner/simulator/cockpit ownership stays
in place until a named compatibility-preserving handoff is reviewed. This RFC
sets a boundary; it does not silently transfer cross-repository responsibilities.

No existing Homewalk ownership transfers under the requested decision. Initial
native evaluation uses separately named sessions and resources. Before shared
runtime contract promotion or any shared operation, the receiving profile must
name the authoritative session/resource allocator, task arbitrator, operator
connection owner and authorized release/takeover actor, including generation and
failure behavior. A compatibility-preserving handoff requires its own reviewed
agreement and consumer evidence; installing a supervisor cannot claim ownership.

Core startup and ordinary package listing must remain usable without Zenoh,
robot SDKs, CUDA, Blender, MuJoCo or a browser build toolchain. Runtime activation
requires an explicit selected profile and resolved artifact/configuration lock.
Network peers and device capabilities are explicit opt-ins, not consequences of
importing a module. Disabling the profile must not erase canonical history.

### Planes, contracts and evidence

Live samples carry source/robot/boot identity, stream sequence, capture clock,
receipt time, frame, calibration/schema/artifact identity and origin class.
Preview drops, backpressure and freshness failures are visible. High-rate stream
state is disposable working state; selected evidence and consequential lifecycle
transitions enter the existing Event → Claim → Validation → Belief path.
A live occupancy update is not a destructive update of a canonical Claim.

The application plane compiles declarations into a validated bounded plan before
starting workers. Listing metadata executes no plugin code. Runtime state,
readiness, unknown configuration, restart generations, worker failures and
cancellation have explicit contracts. Proposed ModuleManifest/ApplicationManifest
names remain proposal vocabulary; the [canonical glossary](../glossary.md) is
unchanged by this RFC.

EMP stays defined by canonical [Protobuf sources](https://github.com/rohanparmar/engram/tree/9e93795/proto/engram/v1) and
existing compatibility policy. JSON/OpenAPI drafts in the archive are design
inputs; they must be reconciled into accepted canonical contracts and generated
bindings. They cannot introduce second authoritative Event, Claim, Decision,
Execution or Outcome models. Existing [HTTP projections](https://github.com/rohanparmar/engram/blob/9e93795/api/README.md)
retain their declared scope and authentication limitations.

The D-02 evaluation is nonpublic. Describing Zenoh as a separate plane does not
exempt an externally consumed stream payload, carrier or API from canonical
protocol review. Public stream messages, discovery and SDK interfaces require
an explicit accepted contract and compatibility decision, including any necessary
extension of locked decision 20; ROS remains an adapter under decision 21.
No JSON draft becomes normative through this RFC. Any evaluation involving
setpoints is confined to non-actuating test inputs; publishing protected effects
or issuing leases remains blocked by the separate D-05/D-06 gates below.

The effect plane must preserve current policy/Authority before MemTrust,
commit-time reauthorization and durable Execution identity. A future bounded
local lease could carry admitted execution to fresh high-rate setpoints, but
lease issuance, offline revocation, resource arbitration, boot/generation checks
and qualified stop/hold behavior require the separate D-05/D-06 contract review.
This architecture approval would not activate arbitrary executables, broaden the
existing fixture allowlist or authorize a physical command.

### Distinct simulation references

The Homewalk implementation source (`docs/campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md`),
section 3.5, retains LiDAR-first metric qualification, LingBot-Map's source/runtime
boundary, canonical OpenUSD, GLB preview and Habitat reference simulation.
The native profile proposes actual MuJoCo dynamics and declared sensor/control
bindings, independently qualified against its own robot/scene/engine tuple.

Shared semantic interfaces may describe observations, actions and Outcomes;
engine-specific geometry, dynamics, contact and sensor results keep separate
receipts. A Habitat result cannot qualify MuJoCo; a MuJoCo fixture cannot qualify
captured Homewalk geometry. Evaluation ground truth stays inaccessible to agent
observations. Scene cooking is offline; runtime packages must identify source,
collision/visual/navigation frames, artifact hashes, approximations and engine
compatibility. Missing measured tolerances remain unresolved profile evidence.

## Compatibility

Existing memory consumers must not need new native packages or services. Preserve
old Event wires, identifiers, error semantics, fixtures and current storage
projections. New runtime contracts use explicit version/capability negotiation;
old readers reject unsupported effects or schemas visibly rather than guessing.
Unknown origin/frame/clock/model or compatibility profile cannot become a
qualified action input.

Canonical contract changes precede regenerated Rust/Python/C++/TypeScript bindings
and compatibility checks. No hand-edited generated files, implicit import-name
migration or duplicate canonical store is permitted. New live streams do not
replace durable NATS/EMP delivery semantics. Transport receipt, controller
acknowledgment and observed Outcome stay distinguishable.

Disabling native writers is the initial rollback action. Retain immutable Event,
Claim, Execution and Outcome records, manifests and migration evidence. Schema
rollback follows existing forward-compatible/forward-migration policy; never
remove retained history to make an older runtime appear compatible.

## Security, privacy, and safety

### Existing approval versus new decisions

The 2026-09-05 approval record (`docs/campaigns/persistent-memory/APPROVALS.md`)
records Rohan Parmar's approval following the C-01 handoff at
`4a0cbb3b54797824b45ac6cbbff59a235da1b731`. It covers that bounded Engram-only
campaign, additive interfaces, seven-predicate ontology, conservative
quality/freshness design, simulation-only recovery/adapter work and review gates.
That approval remains valid and is not requested again here.

It does not document approval of a new public native application platform,
a live-stream architecture outside EMP/NATS, arbitrary executable/driver binding,
or changing a locked simulator reference. C-02/C-03 implementation and
qualification remain separate from the previously satisfied sequencing approval.
This RFC leaves D-01–D-03 pending a scoped decision; it does not reinterpret the
September approval as blanket future authority.

### Enforcement and privacy boundaries

Deterministic denial is final; models and operator interfaces cannot override it.
Current authorization must be enforced at every privileged path, including SDK,
RPC, MCP, shell, teleoperation and local driver access. Read permission does not
imply execute permission. Process isolation alone is not a security sandbox;
filesystem/network/device restrictions and least privilege need explicit profiles.

The site remains the default sovereignty boundary. Live previews, recordings,
embeddings and derived artifacts inherit current source consent, purpose and
visibility constraints. Revocation must prevent new access and action-relevant
use, including cached results; historical audit retention follows the existing
policy rather than automatic deletion or unauthorized indefinite copying.
No new retention duration, consent exception or export permission is approved.

The robot action hot path remains local. Loss of Hub/cloud connectivity cannot
refresh authority or silently replay a possibly dispatched command. A memory
restriction such as SAFE_STOP_MEMORY is not proof of actuator stopping. Physical
operation, site deployment, policy/model promotion and stable EMP publication
retain their own human approvals and evidence gates.

### Artifact and license effects

The canonical usable reference runtime's Apache-2.0 and no-paid-cloud/model
requirements remain. Repository root licensing is not clearance for engines,
vendor SDKs, codecs, weights, scenes, recordings or transitive native libraries.
Before incorporating/distributing affected artifacts, freeze source versions,
licenses/notices, origin, build instructions, allowed uses and compatibility;
record unknown or unavailable rights explicitly. No source port, artifact
license approval or redistribution decision is made by this Draft.

## Validation and observability

### Architecture decision prerequisites

Before recording a scoped architecture decision, identify the required domain,
security, safety, privacy and compatibility reviewers under GOVERNANCE; retain
the public discussion/PR and their disposition. A non-conflicted maintainer must
record each accepted, rejected or deferred D scope with rationale and explicit
human approval for the locked-decision extension. Preserve original decisions
and link accepted successor text. These governance steps are pending. They do
not depend on claiming that the proposed runtime has already been implemented.

### Later implementation and profile qualification gates

The following require independently retained implementation evidence. They remain
mandatory after architectural direction is decided; none is satisfied or waived
by that decision. Dependent implementation must respect task prerequisites or an
explicit reviewed bounded assignment.

1. Complete NP-GOV-01's pinned per-file source/disposition and registry graph
   mapping, including non-Python/CLI/asset surfaces; reconcile NP-GOV-02 existing
   contracts and missing qualification. A partial census is not full parity.
2. Prove a clean memory-only install/startup with native packages absent and
   runtime disabled. Prove native ownership with DimOS imports blocked and
   Dimensional service access denied, while declared optional libraries remain
   separately identified.
3. Qualify native canonical contracts across four languages, old fixture bytes,
   unsupported versions, malformed input and generated bindings. Check scope,
   unauthorized RPC/teleop, restart, cancellation, stale source and revocation.
4. Exercise explicit local/remote peer configuration, discovery containment,
   producer loss, queue overflow, stale frames, decoder failure and slow readers.
   A stalled preview must not starve a qualified effect/watchdog path. Retain
   actual latency/resource limits only after measurement, not guessed values.
5. Run actual MuJoCo state evolution and sensor/control fixtures on declared
   engine/robot/scene versions; retain separate Homewalk Habitat and captured
   geometry acceptance. Qualify frame transforms, ground-truth isolation,
   scene-cache invalidation and explicit approximation/fallback reporting.
6. Before any protected native effect, close D-05/D-06 with authority, execution
   reservation, lease expiry, boot/generation, uncertain dispatch and stop/hold
   evidence for the exact device/profile. No physical success follows from a
   contract/mock/replay/physics result.
7. Complete artifact/source/SBOM/notice/security review, narrow checks and required
   `just fmt`, `just lint`, `just test` at one immutable implementation revision.
   Preserve every skipped or unavailable integration and release check.

Telemetry and receipts distinguish CONTRACT, MOCK, REPLAY, PHYSICS, HARDWARE and
DEPLOYMENT with PASS/FAIL/NOT_RUN/BLOCKED. Bind implementation/source, input/output
hashes, runtime/profile/artifacts, policy/authority versions, environment, command,
exit status, time and operator where applicable. Transport acknowledgment is
never presented as task achievement. This Draft supplies acceptance requirements;
none of these runtime or qualification results has been executed by writing it.

## Migration

First obtain the scoped architecture decision and reconcile task/contract
ownership. Then introduce additive disabled-by-default package/profile interfaces
on dependency-ready branches. Preserve the existing approved persistent-memory
work independently. Promote accepted contracts, generated clients and clean
installation evidence before enabling opt-in local replay/simulation.

Physical/native executable activation follows its own accepted effect protocol,
artifact and profile qualification. Cross-repository ownership migrations require
named handoff and consumer tests. No automatic source backfill, authority creation,
consent migration, retention change or Homewalk engine replacement is proposed.
Release/support windows and concrete package flags remain unresolved until the
accepted packaging contract; this RFC does not fabricate versions or deadlines.

## Alternatives

- **Remain substrate-only and use external runtimes:** preserves decision 3 with
  least expansion, but does not meet the requested Engram-owned platform breadth.
  It remains a supported consumer integration for the independent memory core.
- **Mandatory unified robotics installation:** simplifies some deployment choices
  but imposes simulator/GPU/device dependencies on memory consumers. The proposal
  favors optional profiles with explicit resource and service boundaries.
- **Wrap the DimOS runtime:** offers reuse but fails NP-GOV-03 native ownership
  and creates a runtime/service dependency excluded by the supplied requirements.
- **Replace all transport with Zenoh:** conflates high-rate stream QoS with
  canonical memory/event delivery and changes locked EMP/NATS choices. A separate
  optional plane can be evaluated without that replacement.
- **Choose one engine and discard the other campaign's acceptance:** reduces
  engines to support but invalidates existing reference obligations. Separate
  profiles retain comparability without assuming cross-engine equivalence.

These are evaluated alternatives, not accepted rejections or permission to remove
existing supported behavior.

## Unresolved questions

- Exact wording, scope, reviewers and acceptance of the decision-3 extension.
- Canonical profile/configuration and stream wire versions, ownership boundaries,
  supported QoS mappings and measured resource limits.
- Initial OS/architecture, robot and scene tuples; actual artifact availability,
  rights, engine versions, calibration and qualification thresholds.
- Separate D-05/D-06 execution/lease protocol, offline revocation bounds and
  qualified resource-specific stop/hold policies.
- Named Homewalk/native session ownership and any future cross-repository handoff.
- Whether future cross-engine comparisons are required and their empirical
  protocol; neither engine's reference role changes under this Draft.
- Distribution/notice obligations and release/support window after source and
  dependency review.

## Decision

**Pending.** A non-conflicted maintainer must record status, date, reviewers,
explicit human approval scope, rationale and follow-up tasks under the canonical
RFC process. This document assigns no permanent RFC number, accepts no locked
decision, activates no profile and changes no policy, contract or task status.
