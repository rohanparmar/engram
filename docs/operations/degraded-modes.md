# Edge degraded modes

> **Implementation status:** EMP-RFC 0002 is accepted. A bounded feature-first
> runtime candidate implements the fixed-slot reducer, capture-only startup,
> sync failure producers, versioned health response, readiness, receipts, and
> fixed-cardinality telemetry. Formal M3-010 remains `TODO` until its
> dependencies and production fault/chaos acceptance evidence are complete.

This runbook summarizes the operator contract accepted in
[EMP-RFC 0002](../rfcs/0002-edge-degraded-mode-taxonomy.md). The mode and its
operational envelope only restrict use of memory. Neither grants Authority,
overrides deterministic denial, extends expired permission, or commands a
robot emergency stop.

## Current implementation boundary

- `engramd` currently declares the capture-only capability. After the ledger
  and queues open, it explicitly reports durable memory and the reducer state
  machine healthy, and reports the Hub disconnected. The expected startup mode
  is therefore `OFFLINE_READY` rather than an inferred all-subsystem state.
- Policy, Authority, models, calibration, required Evidence, clock, and sensors
  are `NOT_REQUIRED` for this capability. They are not reported unavailable or
  healthy without an owning producer.
- The bounded local sync client maps transport, retryable, or rejected remote
  protocol traffic to `HUB_DISCONNECTED`, storage failure to
  `STORAGE_CRITICAL`, and only a local protocol/state invariant to
  `STATE_INVARIANT_VIOLATION`. A validated mTLS session reports the Hub
  connected only while that session remains active and reports it disconnected
  after close; plaintext local-development sync never claims authenticated Hub
  reachability.
- Queue and storage pressure remain `UNKNOWN` until real pressure observers own
  those facts. The reducer supports constrained/critical inputs, but the daemon
  does not manufacture them from queue availability.
- `SAFE_STOP_MEMORY` rejects new adapter sink admissions and prevents further
  memory-dependent synchronization work. It cancels the active async session,
  and every daemon sync-store open, read, and write uses the same admission
  boundary as canonical append persistence. Updates that newly restrict either
  operation drain in-flight synchronous work before publication; no later full
  append or sync-store operation enters after the restriction is visible. A
  monotonic stop generation ensures immediate recovery cannot erase the
  cancellation owed by a pre-stop session.
  Hub, policy, Authority, and other updates that leave durable-capture posture
  unchanged do not wait for persistence. The current full-event adapter rejects
  constrained metadata-only posture rather than pretending it can down-convert
  an Event.
- Recovery is available only through a newer healthy typed update from the
  same source. A read-only store probe is not proof that durable writes have
  recovered, so a sync-observed storage fault stays latched until a
  durability-capable owner proves recovery or restart reacquires the fact. No
  production fault endpoint or generic clear operation exists.

## Modes and operational envelope

The active mode is the most restrictive active reason in this total order:

| Mode | Minimum condition | Durable capture | Memory reads | Verification | Protected actions |
| --- | --- | --- | --- | --- | --- |
| `NORMAL` | Hub authenticated and reachable; local durable memory and every configured required input explicitly current | Allowed by normal admission | Allowed by normal policy | Available as configured | Still requires policy, current Authority, and commit-time checks |
| `OFFLINE_READY` | Hub unavailable; local durability and required cached offline inputs healthy and current | Bounded local capture | Bounded cached reads | Available as configured | Only explicitly offline-capable work; no new Authority or permission extension |
| `VERIFY_ONLY` | A model, calibration, Evidence, sensor, clock, backlog, or constrained-storage condition requires independent verification | Allowed where storage posture permits; constrained storage is metadata-only | Allowed | Required before memory supports a protected effect | Memory alone cannot support a protected effect |
| `ABSTAIN_PROTECTED` | Policy or Authority is missing/stale, or required verification is unavailable | Safe capture where its own checks permit | Non-protected diagnostics where permitted | Unavailable or insufficient | Deterministically abstain or deny |
| `SAFE_STOP_MEMORY` | Ledger/queue unavailable or corrupt, storage critical, or reducer integrity violated | No new canonical write | Refuse memory-dependent behavior | Diagnostics only | Refuse memory-dependent behavior |

`SAFE_STOP_MEMORY` is a memory posture, not a certified safety-controller state,
motion command, or robot emergency stop.

## Reason and recovery matrix

Configuration may raise a reason's minimum mode, never lower these floors.
Guidance is static and carries no identifiers, endpoints, paths, credentials,
Evidence values, Events, or upstream error text.

| Reason code | Minimum mode | Explicit recovery condition | Operator guidance |
| --- | --- | --- | --- |
| `HUB_DISCONNECTED` | `OFFLINE_READY` | `RESTORE_AUTHENTICATED_HUB` | Restore the authenticated Hub path; do not infer permission from reconnect. |
| `POLICY_MISSING` | `ABSTAIN_PROTECTED` | `LOAD_CURRENT_SIGNED_POLICY` | Load and validate a current signed policy bundle. |
| `POLICY_STALE` | `ABSTAIN_PROTECTED` | `LOAD_CURRENT_SIGNED_POLICY` | Replace the stale policy with a current validated bundle. |
| `AUTHORITY_MISSING` | `ABSTAIN_PROTECTED` | `REAUTHORIZE` | Obtain current scoped Authority through its owning workflow. |
| `AUTHORITY_STALE` | `ABSTAIN_PROTECTED` | `REAUTHORIZE` | Reauthorize against the current Authority epoch. |
| `REQUIRED_MODEL_UNAVAILABLE` | `VERIFY_ONLY` | `RESTORE_REQUIRED_MODEL` | Restore the pinned required model or keep independent verification. |
| `CALIBRATION_STALE` | `VERIFY_ONLY` | `RECALIBRATE` | Restore current validated calibration. |
| `EVIDENCE_UNAVAILABLE` | `VERIFY_ONLY` | `RESTORE_REQUIRED_EVIDENCE` | Restore the required Evidence path or abstain when verification is unavailable. |
| `CLOCK_UNCERTAIN` | `VERIFY_ONLY` with a healthy configured independent verification path; otherwise at least `ABSTAIN_PROTECTED` | `RESTORE_TRUSTED_CLOCK` | Restore trusted clock bounds and explicitly report them healthy. |
| `STORAGE_CONSTRAINED` | `VERIFY_ONLY` | `RELIEVE_STORAGE_PRESSURE` | Relieve pressure without deleting canonical history; use metadata-only capture. |
| `STORAGE_CRITICAL` | `SAFE_STOP_MEMORY` | `REPAIR_STORAGE_PRESERVE_LEDGER` | Repair storage while preserving the ledger; do not create canonical writes. |
| `SENSOR_UNAVAILABLE` | `VERIFY_ONLY` | `RESTORE_REQUIRED_SENSOR` | Restore the required sensor or use approved independent verification. |
| `STATE_INVARIANT_VIOLATION` | `SAFE_STOP_MEMORY` | `REPAIR_STATE_PRESERVE_HISTORY` | Repair the violated invariant while preserving durable history. |

A required verification path that is itself unavailable raises the effective
mode to at least `ABSTAIN_PROTECTED`.

## Recovery rules

- Every health owner updates only its fixed typed slot.
- A more restrictive update takes effect immediately.
- Every faulted source must explicitly report healthy before its reason clears.
- One source cannot clear another source's reason.
- Reconnect, timeout, elapsed time, process restart, or a generic clear-all
  request does not recover a fault.
- Restart initializes configured required inputs as unknown and reacquires
  health. A dependency configured `NOT_REQUIRED` is distinct from unknown,
  missing, unavailable, or stale.
- Repeating an identical update is idempotent and does not advance the
  transition generation.

## Health and telemetry contract

The runtime derives every surface from one immutable reducer snapshot:

- `/live` reports process liveness only.
- `/ready` uses compatibility schema 1, reports whether local memory can serve
  its declared capabilities, and includes the exact mode.
  `SAFE_STOP_MEMORY` returns HTTP 503; the other four coherent modes return 200.
- `/health` uses schema 3 and reports the mode, transition
  generation, stable reasons, recovery conditions, static guidance,
  operational envelope, component health, bounded artifact-hint observation
  metadata, and existing build metadata. Artifact-hint observation is not a
  readiness or degraded-mode input.
- `/metrics` exposes `engram_edge_ready`, `engram_edge_queues_ready`,
  `engram_edge_hub_connected`, `engram_edge_degraded_transitions_total`, five
  one-hot `engram_edge_degraded_mode` series, 13 finite
  `engram_edge_degraded_reason` series, and bounded queue/storage-pressure
  series. Guidance and dynamic values are never labels.
- Startup and readiness receipts use the same snapshot.

Readers must reject an unknown incompatible health schema instead of inferring
an operational envelope from missing fields. Health output must remain bounded
and value-free.

## Fault injection and escalation guidance

Fault injection is test-only through the same typed update seam used by real
producers. There is no production fault endpoint or generic operator recovery
token. If the reported mode conflicts with a component fact, treat it as a
state-integrity fault, preserve history, stop memory-dependent behavior, and
escalate through the owning subsystem rather than manually clearing the mode.
