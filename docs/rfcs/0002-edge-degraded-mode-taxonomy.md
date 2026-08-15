# EMP-RFC 0002: Edge degraded-mode taxonomy and recovery

- **Status:** Accepted
- **Implementation task:** `M3-010` (`TODO`)
- **Authors:** Rohan Parmar, Engram contributors
- **Created:** 2026-08-15
- **Accepted:** 2026-08-15
- **Discussion:** [rohanparmar/engram#94](https://github.com/rohanparmar/engram/pull/94)
- **Supersedes:** None
- **Superseded by:** None
- **Normative force:** Accepted degraded-mode taxonomy and recovery contract

## Summary

Before this acceptance, Engram had two conflicting degraded-mode taxonomies.
Product Specification section 15 listed six modes:

- `NORMAL`;
- `LOCAL_ONLY`;
- `CONSERVATIVE`;
- `VERIFY_ALL_PROTECTED`;
- `READ_ONLY_MEMORY`; and
- `STOP_PROTECTED_ACTIONS`.

Task `M3-010` instead requires five modes:

- `NORMAL`;
- `OFFLINE_READY`;
- `VERIFY_ONLY`;
- `ABSTAIN_PROTECTED`; and
- `SAFE_STOP_MEMORY`.

There is no lossless one-to-one rename. In particular, `CONSERVATIVE` has no
bounded operational meaning, and `READ_ONLY_MEMORY` is not equivalent to
stopping all memory-dependent behavior.

This RFC establishes the five `M3-010` names as the canonical Edge
runtime summary. A closed set of reason codes and an explicit operational
envelope preserve the useful distinctions that the older names attempted to
express. The mode is a conservative projection of complete typed health facts;
it never grants Authority, changes a deterministic policy result, or commands
a robot emergency stop.

This RFC changes the canonical specification's degraded-mode names. It changes
no current runtime, protocol, generated binding, requirement, task status, or
deployment. The existing `engramd` process continues to emit only its bounded
`OFFLINE_READY` candidate until the implementation is reviewed separately.

## Motivation

`NFR-SAF-002` requires missing or stale policy, Authority, required models,
calibration, or Evidence to cause configured verify, abstain, or deny behavior.
`M3-010` additionally requires explicit behavior for loss of the Hub, clock,
storage, and sensors, stable reason codes, operator guidance, fault injection,
and recovery only after explicit healthy conditions.

The current daemon hard-codes `OFFLINE_READY` in startup, readiness, health,
metrics, and its exec probe. The reconnecting sync loop discards runtime health
outcomes after choosing a retry delay. Policy, Authority, model, calibration,
Evidence, clock, and sensor owners do not yet publish one shared Edge health
projection.

Implementing either documented list directly would contradict the other source
of truth. Publishing aliases would be worse: callers could believe two names
have identical behavior when the older taxonomy never defined that equivalence.
Because this choice governs physical-action conservatism and operator recovery,
the repository requires an RFC and explicit human approval.

## Detailed design

### 1. Canonical summary modes

The Edge exposes exactly one active summary mode. From least to most
restrictive, the order is:

```text
NORMAL
OFFLINE_READY
VERIFY_ONLY
ABSTAIN_PROTECTED
SAFE_STOP_MEMORY
```

The effective mode is the most restrictive active reason. Configuration may
raise a reason's minimum mode but may never weaken the floors below.

| Mode | Minimum meaning | Operational envelope |
| --- | --- | --- |
| `NORMAL` | The Hub is authenticated and reachable, local durable memory is healthy, and every configured required input is explicitly current. | No additional degraded restriction. Policy, Authority, and commit-time checks still decide every action. |
| `OFFLINE_READY` | Hub connectivity is unavailable, but local durable memory and every configured cached dependency required for offline work remain healthy and current. | Continue bounded local capture, reads, and explicitly offline-capable work. Create no new Authority and never extend expired permission. |
| `VERIFY_ONLY` | A required model, calibration, Evidence input, sensor input, clock bound, backlog, or constrained-storage condition requires independent verification before memory can support action. | Allow capture, reads, and approved verification work. Memory alone cannot support a protected effect. |
| `ABSTAIN_PROTECTED` | Policy or Authority is missing, stale, expired, untrusted, or required verification is unavailable. | Protected effects deterministically abstain or deny. Safe capture and non-protected diagnostics may continue where their own checks permit. |
| `SAFE_STOP_MEMORY` | The ledger or queue is corrupt or unavailable, storage is critical, health facts violate the reducer contract, or Engram cannot preserve its required durable history. | Refuse memory-dependent behavior and new canonical writes. Keep bounded liveness and diagnostic health available. |

`SAFE_STOP_MEMORY` is an Engram memory posture, not a certified robot emergency
stop, motion command, or replacement for an independent safety controller.

### 2. Closed health inputs

One in-process degraded-mode module owns fixed health slots for:

- Hub and synchronization;
- local ledger and queues;
- deterministic policy;
- current Authority;
- required models;
- calibration;
- required Evidence;
- clock bounds;
- required sensors; and
- state-machine integrity.

Each owner submits a typed update for only its slot. It cannot clear another
owner's fault. Missing required inputs initialize fail closed. Repeating an
identical update is idempotent and does not create a transition.

Configuration distinguishes `NOT_REQUIRED` from `UNKNOWN`, `MISSING`, and
`STALE`. A capture-only deployment may mark policy, Authority, or models not
required and expose an envelope that permits no protected action. It may not
mark a dependency not required when any enabled capability depends on it.

The first implementation uses one deep module with three entry points:

```rust
pub struct DegradedModes { /* private fixed slots and reducer */ }

impl DegradedModes {
    pub fn start(config: DegradedConfig) -> Result<Self, DegradedConfigError>;
    pub fn update(&self, update: HealthUpdate) -> Transition;
    pub fn snapshot(&self) -> DegradedSnapshot;
}
```

`DegradedModes` is cloneable for in-process producers. It does not expose a
generic registry, a production fault-injection method, a mutable fault set, or
an external policy engine. A test adapter uses the same typed `update` seam as
real producers.

### 3. Reasons and operator guidance

Reasons and guidance are closed enums with stable uppercase codes and bounded
static text. They never contain Scope identifiers, paths, endpoints, tokens,
certificate material, Event identities, or arbitrary upstream messages.

The initial reason set includes:

```text
HUB_DISCONNECTED
POLICY_MISSING
POLICY_STALE
AUTHORITY_MISSING
AUTHORITY_STALE
REQUIRED_MODEL_UNAVAILABLE
CALIBRATION_STALE
EVIDENCE_UNAVAILABLE
CLOCK_UNCERTAIN
STORAGE_CONSTRAINED
STORAGE_CRITICAL
SENSOR_UNAVAILABLE
STATE_INVARIANT_VIOLATION
```

Each reason owns one recovery condition and one static operator instruction.
Examples include `RESTORE_AUTHENTICATED_HUB`, `LOAD_CURRENT_SIGNED_POLICY`,
`REAUTHORIZE`, `RESTORE_TRUSTED_CLOCK`, and
`REPAIR_STORAGE_PRESERVE_LEDGER`.

Clock uncertainty maps to `VERIFY_ONLY` only while an explicitly configured,
healthy independent verification path exists; otherwise it maps to at least
`ABSTAIN_PROTECTED`. Constrained storage maps to `VERIFY_ONLY` and metadata-only
capture. Critical storage maps to `SAFE_STOP_MEMORY` and permits no new
canonical write.

The snapshot also carries an operational envelope rather than asking callers to
infer behavior from a mode name:

- durable capture posture;
- memory-read posture;
- verification posture; and
- protected-action posture.

These fields are restrictions only. No combination is evidence of permission.

### 4. Degradation and recovery

- A more restrictive typed health update takes effect immediately.
- The reducer retains every active reason in deterministic order.
- Recovery requires an explicit healthy update from every faulted source.
- A reconnect, timeout, elapsed interval, process restart, or operator
  `clear-all` request does not silently clear a reason.
- A healthy Hub update cannot clear policy, Authority, storage, clock, model,
  calibration, Evidence, or sensor faults.
- Restart begins from configured required inputs as unknown and reacquires
  health. Degraded mode is a rebuildable projection, not canonical history.
- Transition generation is monotonic within one process. Repeated identical
  updates do not advance it.

This RFC does not introduce an operator recovery token. Current subsystem
owners already have stronger evidence for their own health than a generic
operator acknowledgement. A later requirement for attended recovery may add a
separate authorization step without weakening the explicit healthy-update
rule. The first implementation therefore recovers after, and only after, every
faulted source explicitly reports healthy; it requires no additional attended
acknowledgement.

### 5. Runtime and operational surfaces

The implementation replaces static health values with one immutable snapshot
shared by the existing loopback handlers.

- `/live` reports only process liveness.
- `/ready` reports whether the local memory path can safely serve its declared
  capability and includes the exact summary mode. `SAFE_STOP_MEMORY` is not
  ready; less restrictive modes remain degraded-ready only for the capabilities
  allowed by their envelope.
- `/health` exposes the mode, transition generation, stable reasons, recovery
  conditions, static guidance, operational envelope, component health, and
  existing build metadata.
- `/metrics` exposes fixed-cardinality one-hot mode gauges, finite reason
  gauges, transition counters, readiness, Hub connectivity, queue pressure,
  and storage pressure. Guidance and dynamic values are never metric labels.
- Startup and readiness receipts derive from the same snapshot instead of
  hard-coded mode strings.

The reconnecting sync loop reports authenticated connection success and stable
failure classes. Storage and queue producers reuse existing ledger/outbox/
Evidence pressure results. Future policy, Authority, model, calibration,
Evidence, clock, and sensor owners adapt their validated facts through the same
typed update seam.

### 6. Legacy taxonomy disposition

With this acceptance, Product Specification section 15 is updated to the five
canonical names and links this RFC. The former names are not emitted as aliases.
Their intended distinctions survive as follows:

| Legacy name | Disposition |
| --- | --- |
| `NORMAL` | Replaced by canonical `NORMAL`. |
| `LOCAL_ONLY` | Replaced by `OFFLINE_READY`, whose local durability and cached-dependency preconditions are explicit. |
| `CONSERVATIVE` | Removed as an underspecified summary; the exact reason set and operational envelope state the restriction. |
| `VERIFY_ALL_PROTECTED` | Represented by `VERIFY_ONLY` plus its protected-action and verification posture. |
| `READ_ONLY_MEMORY` | Removed as a standalone name; the durable-capture and memory-read posture express whether reads remain available for the active reasons. |
| `STOP_PROTECTED_ACTIONS` | Represented by `ABSTAIN_PROTECTED`; deterministic deny and current Authority still dominate. |

This table is a migration disposition, not a runtime alias map.

## Compatibility

No EMP message, generated binding, database row, or configuration schema
currently encodes either complete taxonomy. The bounded daemon emits only
`OFFLINE_READY`, which remains allocated with the same spelling and a stricter
documented meaning.

The health response and metrics are local pre-release interfaces. Their schema must
be versioned when the new fields are implemented. Readers must reject unknown
incompatible schema versions rather than reinterpret a missing operational
envelope. No old mode string is accepted as input.

Rollback restores the prior static `OFFLINE_READY` health projection and omits
the new local response fields. Rollback cannot clear a durable Event, queue
entry, policy denial, Authority expiry, or action record because degraded mode
is not canonical history and grants no effect.

## Security, privacy, and safety

- `NORMAL` and `OFFLINE_READY` never grant permission.
- Deterministic denial, current Authority, and commit-time reauthorization stay
  outside and dominate this projection.
- Missing or stale policy or Authority has a fixed minimum of
  `ABSTAIN_PROTECTED`.
- Critical or corrupt storage has a fixed minimum of `SAFE_STOP_MEMORY`; no
  degradation path deletes Events or Evidence.
- Invalid, missing, replayed, or contradictory producer facts cannot preserve a
  more permissive state.
- Health output is bounded and value-free. It does not expose tenant, site,
  robot, user, Evidence, Event, endpoint, credential, or model-input values.
- Fault injection is test-only through the same typed seam. No unauthenticated
  production admin endpoint is added.
- Operator guidance is informational and does not authorize a repair, physical
  effect, policy activation, credential rotation, or history mutation.

Acceptance records the repository's explicit human approval for this locked
safety taxonomy. It does not certify a safety controller, robot platform, or
deployment.

## Validation and observability

Implementation acceptance evidence must include:

- exhaustive state-machine property coverage over fault combinations and
  update order;
- a fault-matrix integration test reaching every canonical mode;
- proof that one source cannot clear another source's reason;
- proof that stale policy or Authority never yields a mode below
  `ABSTAIN_PROTECTED`;
- proof that critical storage never yields a mode below `SAFE_STOP_MEMORY`;
- process tests for startup, readiness, health, metrics, degradation, explicit
  recovery, and graceful shutdown;
- fixed-cardinality telemetry and redaction tests;
- exact documentation, compatibility, formatting, lint, and affected runtime
  gates; and
- separate later `M3-012` network/restart/offline chaos evidence.

Tests use the module's public typed update/snapshot seam. They do not mutate
private state, add a production fault endpoint, or assert through an unrelated
database side channel.

## Migration

1. Record the required human and maintainer decisions on this RFC.
2. Update Product Specification section 15, the canonical glossary, M3-010
   task report, and degraded-mode operations documentation together.
3. Implement the in-process reducer and focused tests without changing EMP.
4. Replace hard-coded daemon health/readiness/metrics/startup projections with
   the reducer snapshot.
5. Wire only existing truthful producers first; absent future producers remain
   explicitly unknown or not configured, never implicitly healthy.
6. Add M3-011 Inspector rendering and authorized controls against the versioned
   health interface.
7. Run M3-012 chaos only after the complete runtime path exists.

## Alternatives

### Keep the Product Specification's six names

Rejected because the names lack a complete order, trigger
matrix, recovery contract, and direct match to M3-010. It would also discard
the already-running `OFFLINE_READY` spelling.

### Publish both lists as aliases

Rejected because there is no one-to-one semantic mapping. Aliases would hide
material differences around conservative operation and read-only memory.

### Model availability and action posture as two public axes

Attractive for maximum expressiveness, but it creates a new cross-product
taxonomy that neither source specifies. The proposed operational envelope
preserves the useful detail without multiplying public modes.

### Require a generation-bound operator recovery token

Rejected for the first implementation. It adds a second authorization-shaped
object while the subsystem that owns a fault is the source able to prove
recovery. Add attended recovery later only if an accepted requirement needs it.

### Submit complete health snapshots instead of typed slot updates

Rejected for the first implementation because every producer would need to
know every other subsystem's health. Typed fixed-slot updates keep callers
small while the reducer still fails closed for missing required slots.

## Unresolved questions

None for this accepted decision. Implementation evidence and later deployment
approval remain separate gates.

## Decision

Accepted on 2026-08-15 by non-conflicted maintainer Rohan Parmar, who also
provided the specification-required explicit human approval. The accepted
decision is the five-mode total order, closed health inputs and reason codes,
operational envelopes, conservative clock and storage floors, and recovery only
after every faulted source explicitly reports healthy. The six legacy Product
Specification names are removed rather than published as aliases because no
lossless one-to-one mapping exists.

Required review domains were domain semantics, compatibility, security, safety,
and privacy. Rohan Parmar is the maintainer reviewer and human approver for all
five domains. Supporting Codex Standards and Spec reviewers examined the full
PR #94 diff from `origin/main` commit
`9e58a1a282343ddb3e9fe89d81e8d1b996497599`; their exact-head findings and
remediation are recorded on the pull request. Those supporting reviews provide
evidence but do not replace maintainer authority.

Implementation remains owned by `M3-010` and must preserve the validation,
observability, compatibility, safety, and migration obligations above. This
decision does not mark `M3-010` or its dependencies `DONE`, authorize a release
or real-site deployment, or certify `SAFE_STOP_MEMORY` as a robot emergency
stop.
