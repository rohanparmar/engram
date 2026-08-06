# Architecture overview

Engram begins as a modular monolith with explicit contract and failure
boundaries. Components split into independent services only for real scaling,
security, failure-domain, deployment-cadence, or isolation needs.

```text
robots, humans, simulators, external systems
                       |
                       v
             Engram Edge (engramd)
      event ledger | evidence | policy | sync
                       |
                 EMP / gRPC + mTLS
                       |
                       v
                  Engram Hub
 events | evidence catalog | projections | beliefs
 PostgreSQL | NATS JetStream | object storage | Temporal
                       |
                       v
              Epistemic runtime
 deterministic validators | specialist models | active verification
                       |
                       v
      query -> compilation -> authorization
                       |
                       v
          execution -> outcome -> evidence
```

## Initial deployment shape

The robot runs `engramd`; a separate ROS bridge is optional. The initial site
has four application deployables: `engram-hub`, `engram-model-gateway`,
`engram-inspector`, and `engram-temporal-worker`. PostgreSQL, NATS JetStream,
S3-compatible object storage, Temporal, and an optional local model server are
supporting infrastructure.

All development and product surfaces can run locally. Public-cloud access is
never mandatory for critical query, policy, or authorization behavior.

OpenTelemetry trace context follows cross-service operations over gRPC and
NATS. Default telemetry is a lossy operational view, not evidence or canonical
history: it carries keyed identity pseudonyms, bounded object references, and
stable reason codes, never raw evidence or tenant-controlled baggage. See the
[observability contract](observability.md).

## Hard boundaries

### Evidence versus meaning

Images, audio, MCAP, telemetry, and external records are evidence. Events and
claims interpret them. Evidence stays addressable when interpretations change.

### Claim versus belief

A claim is proposed; a belief is adjudicated. A model may propose a claim but
cannot directly materialize an actionable belief.

### Truth versus authorization

An accurate belief does not imply permission. Deterministic policy and current
authority run before MemTrust and before a planner selects an action.

### Semantic memory versus embodiment

People, objects, ownership, preferences, and goals may transfer. Calibration,
joint trajectories, controller state, and actuator assumptions remain
embodiment-specific unless compatibility is explicit.

### Fast path versus deep path

The fast path is local, bounded, compact, and deterministic where possible. The
deep path is asynchronous, durable, resumable, and may involve models, humans,
or physical verification over seconds or hours.

## Canonical data flow

1. An adapter records an observation as immutable evidence and an event.
2. Projection and validation propose claims with lineage.
3. The belief engine preserves support, contradiction, uncertainty, and time.
4. Query and compilation produce a scoped memory bundle for a consumer.
5. Policy, authority, and MemTrust determine whether memory may inform action.
6. The physical outcome becomes new evidence and closes the replay loop.

See the generated [protocol and API reference](reference/index.md) for the
current machine-readable contract inventory.
