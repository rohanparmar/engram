# Glossary

The terms below preserve the vocabulary used by the canonical specification.
Implementations should not silently substitute weaker meanings.

| Term | Meaning |
|---|---|
| Action proposal | A requested physical effect and its target, parameters, context, risk, and required authority. |
| Authority | A current, scoped, and epoch-versioned right to perform or permit an action. Learned models cannot create it. |
| Belief | Engram's current defeasible adjudication over claims, including probability, status, validity, lineage, and actionability. |
| Claim | A proposed assertion about the world. It may be wrong, stale, disputed, or scoped. |
| Decision | The recorded result governing use of memory, such as `USE`, `INSPECT`, `ASK`, `IGNORE`, `ABSTAIN`, or `DENY`. |
| Degraded mode | The conservative Edge runtime summary `NORMAL`, `OFFLINE_READY`, `VERIFY_ONLY`, `ABSTAIN_PROTECTED`, or `SAFE_STOP_MEMORY`. It restricts memory behavior and never grants Authority or commands a robot emergency stop. |
| Edge | The robot-local Engram runtime responsible for durable capture, bounded query/policy behavior, offline operation, and synchronization. |
| EMP | Engram Memory Protocol, the versioned Protobuf/gRPC contract between implementations. |
| Entity | A durable identity hypothesis for a person, object, place, robot, organization, or other world participant. |
| Event | An immutable record of what happened, including source, time, scope, payload, and evidence references. |
| Evidence | Addressable support for an event or claim, such as an image region, audio span, pose, force trace, signature, or external record. |
| Evidence reference | A content-hashed or trusted-external identifier plus metadata that points to evidence stored outside canonical relational state. |
| Execution | An authorized attempt to realize an Action proposal after its Decision passes the required commit-time rechecks. It is distinct from both the Decision and the subsequently observed Outcome. |
| HLC | Hybrid logical clock: physical milliseconds, logical counter, node identifier, and source clock uncertainty used for distributed ordering. |
| Hub | The site-level source of truth and projection runtime for synchronized events, evidence metadata, entities, claims, beliefs, and decisions. |
| MemTrust | The risk-aware memory-validity gate evaluated after deterministic policy and current authority. It does not grant permission. |
| Operational envelope | Restriction-only postures for durable capture, memory reads, verification, and protected actions. An operational envelope never confers permission. |
| Outcome | The recorded observed result of an Execution, including achieved effects, failures, timing, evidence, and lineage to the governing Action proposal and Decision. Command completion alone does not prove a successful Outcome. |
| Projection | Rebuildable state derived from append-only history. A projection is not the canonical source event. |
| Recorded time | When Engram learned or durably stored a fact. It is distinct from world-valid time. |
| Robot Manifest | An immutable, versioned declaration of one robot's sensor, effector, skill, frame, privacy, model, network, and safety capabilities. It is an input to compatibility and verification, not proof that a physical capability currently works. |
| Manifest Version | One immutable Robot Manifest identity. Reusing the version for different retained bytes is a conflict; activating another version advances the robot's cache generation. |
| Compatibility Diff | A conservative comparison of two manifests for the same robot. Additive, restrictive, mixed, or opaque changes inform activation and invalidation but do not grant Authority. |
| Scope | The tenant, site, user, robot, task, place, or other boundary within which data or authority applies. |
| Source-policy match | A deterministic, snapshot-bound result that a schema-valid signed event matches one registered tenant/site/source/optional-robot binding, key lifecycle, validity interval, and event-type capability. It is not source admission or ledger eligibility until the append transaction confirms the receipt digest and epoch against current authenticated policy. It never grants truth or physical-action Authority. |
| Skill IR | A portable procedure representation that separates semantic intent from embodiment-specific execution. |
| Validator | A deterministic or model-backed worker that evaluates a claim and records a versioned verdict with evidence. |
| World-valid time | The interval during which a claim applies to the physical world. |

When a new public term changes protocol or safety semantics, use the
[RFC process](rfcs/README.md). Purely local implementation terminology can use
an [ADR](adr/README.md).

## Draft persistent-memory vocabulary

These meanings are proposed in the [world-memory RFC](rfcs/proposed-persistent-world-memory.md),
not a self-approved C-03 or released EMP contract.

| Term | Meaning |
|---|---|
| Normal location | A taught storage default or preference, independent of observed position and ownership. |
| Observed anchor | The place/anchor linked to an exact source observation; it is a last-seen hint, not proof of an unobserved current position. |
| Direct containment/support | A source-grounded `inside`/`on` relation without automatic transitive inference. |
| Temporary traversability | A finite-interval Boolean observation about a route/region; it does not confer permission or establish compatibility with every robot. |
| Action-time freshness | A view evaluated for a particular task/action from retained source time; it never rewrites an immutable observation to appear fresh. |
| Clock correspondence | An explicit, source-scoped declaration linking two clock identities and segments. It preserves both original identities; it does not establish measured accuracy or a UTC epoch. |
