# Cross-repo interface contract checklist

These are proposed additive contracts to implement under C-02, not current endpoint documentation. Existing canonical protocol, database and accepted RFC contracts take precedence. Use existing public message types and exact-wire Event APIs wherever they already express the operation.

## 1. Producer/import contract

Homewalk verifies the `.homewalk` source, applies export/consent policy and submits signed source events using Engram's existing exact-wire append mechanism. It never recreates a signature over a lossy decoded/re-encoded event. Evidence objects are admitted and bytes verified through the existing Hub/evidence mechanisms.

A proposed `POST /v1/homewalk/imports` begins or reconciles a staged reviewed import. Its body identifies:

```
contract_version
source_session_id
source_package_digest
source_manifest_digest
source_event_ids
source_evidence_references
reviewed_candidate_batch_digest
review_receipt_event_ids
external_identity_mapping_version
```

Authentication/scope are server-derived and checked against the signed sources, not accepted because an arbitrary body contains tenant/site fields. The idempotency identity binds site, producer, source session, package digest and the imported revision. Reusing the same caller-supplied key with changed content conflicts.

An import may have already admitted immutable events before later stages fail. Do not pretend a cross-process multi-stage ingest can roll back all previously committed history. Instead persist:

```
import_id
phase = STARTED | EVIDENCE_PENDING | REVIEW_PENDING |
        READY_TO_PROJECT | COMPLETE | QUARANTINED | FAILED
accepted_event_ids
verified_evidence_ids
entity_mappings
claim_ids
projection_receipt_ids
retryable_reason
source_digest
receipt_digest
```

`COMPLETE` means all required stages are verified, not merely that an HTTP request was received. Resumption must reconcile remote receipts before creating effects. A subsequent correction is a new immutable revision, not changed data under the old key.

## 2. Identity binding

Map `(tenant/site, producer namespace, external candidate identity)` to a once-allocated Engram entity identity. Preserve the Homewalk ID unchanged in the external mapping and retain Engram's canonical ID form; do not truncate/rehash labels into UUIDs.

A mapping record contains source/review event references, mapping version, resolution state, alternatives and reversal lineage. Semantic anchors are not simulator hidden-truth IDs. A failed or uncertain cross-session match remains unresolved until appropriate evidence/review resolves it.

Use the existing identity-hypothesis and human-review interfaces for compatible resolution operations; add only the producer mapping layer and missing public operations.

## 3. World observation/read model

A conceptual observation has:

```
subject_entity_id
predicate + typed_value
source_event_id + evidence_selector
world_valid_interval
recorded_at
source_clock/frame + transform_receipt
observation_uncertainty
identity_hypothesis_receipt
validator/review_receipts
privacy/purpose/retention bindings
```

These concepts must map to existing Claim/evidence fields, not become a competing blob-only memory record. Exact event/evidence ordinals and signed selectors remain available to explanations.

Current reads distinguish:

- Latest supported observation and its source timestamp.
- Normal/preferred location and the teaching that established it.
- Current projected belief/conflict/unknown status.
- Action-time freshness/applicability evaluation and its policy/version.

A negative inspection means “not detected in this inspected region during this interval under these sensing limits,” not “the object no longer exists.” An unseen move does not create a new memory fact.

## 4. Episodes

Proposed episode reads index existing canonical history. Do not let a client post arbitrary success/failure summaries as verified execution history.

```
episode_id, task_id, planner_session_id
scope and purpose bindings
goal + referenced entities
initial_observation_refs
memory_snapshot_ids + retrieved_item_ids
model/runtime/prompt/tool-schema hashes
ordered decision/execution/outcome references
observed failure classification + supporting evidence
candidate/recovery references
achieved/unknown effects
unfinished commitment references
```

Summaries must cite these records. Model-generated explanations remain proposals/inferences when not directly supported by observation evidence.

## 5. Procedure candidate and validation

Reuse `engram_skill::Procedure`: goal, parameters, preconditions, constraints, skill slots, checkpoints, failure recovery, embodiment requirements, demonstrations and validity conditions. New API operations submit candidates and append validation/activation history rather than mutate executed procedures.

Suggested lifecycle projections are:

```
CANDIDATE → VALIDATING → VALIDATED_SIM → ACTIVE_SIM
          ↘ REJECTED                     ↘ INVALIDATED
```

These labels are proposed demo projections, not permission to change canonical enums without compatibility review. `ACTIVE_SIM` is scoped to approved simulation use. It is not a physical policy/model promotion. Status derives from immutable validation/activation records; the proposing model cannot set it.

A validation record binds the exact candidate hash, test context, independent admitted observation references, actual effect checks, robot manifest, scene/runtime versions, limits and failures. Repeated analysis of one source frame does not create independent evidence roots.

Applicability includes environment/task conditions, compatible capabilities, risk class, freshness and current policy. Contradiction or changed conditions can invalidate current use while preserving past successful evidence.

## 6. Planner contract

Allowed logical tools:

```
observe(public sensor request)
query_memory / compile_task_memory
get_episode / get_applicable_procedures
propose_action / evaluate_action
execute_authorized_procedure
get_execution / cancel_execution
submit_recovery_candidate
request_help / abstain / safe_stop
```

Not allowed: raw SQL, arbitrary filesystem/network access, evaluator calls, direct physics/object setters, arbitrary process execution, manual Belief writes or model-authored authorization.

A planner session records a new process/conversation identity, allowed input manifest, prompt/tool configuration hash and retrieval receipts. It must not retain previous provider-thread handles during the cold-start test. Capture visible requests/responses and decisions as permitted; do not require access to a model's private internal reasoning.

## 7. Simulator execution contract

Add a separately named, versioned Homewalk adapter; leave the process-fixture v4 contract and its executable restrictions unchanged. The canonical actor asks Engram to evaluate an action, and the runtime accepts an exact authorized target:

```
execution_id
proposal_id + decision_id
idempotency_key
robot_manifest_digest
source_procedure_digest + binding_digest
scene/runtime/profile digests
authorized bounded parameters
deadline + cancellation/reconciliation contract
```

The client cannot choose an arbitrary executable, endpoint, private object ID or evaluator transform. Scene and target drift are checked at dispatch, along with current policy/authority.

Runtime operations must include `start-or-get`, `get`, `cancel` and `get-observations`. Durable local state binds execution identity and command digest before effect. After ambiguous delivery, query/reconcile the existing execution; do not create a new key and try again. Responses distinguish durable acceptance, dispatch, provisional progress, terminal status and verified effects.

All observations and outcomes carry `SIMULATED` provenance. Physics engine state can drive simulation internally; public outputs are scoped sensor/robot observations. Independent evaluator success checks do not automatically become Engram sensor evidence.

## 8. Privacy, transport and failures

Use independently scoped local capabilities with no secret-bearing URLs. Loopback defaults remain closed; an actual phone export must use the approved export mechanism, not exposure of the localhost Inspector to the Internet. Any nonlocal transport requires its own reviewed credential, encryption and origin configuration.

Typed failure categories include unsupported contract, untrusted source, revoked consent, scope mismatch, digest conflict, missing evidence, ambiguous identity, unqualified geometry, stale precondition, incompatible robot, expired decision, outcome unknown and unavailable model/runtime. Reuse existing canonical reason enums when applicable.

A recovery or preview path must not turn a fail-closed condition into success. Redaction/deletion propagates to compiler caches, summary memory, episode narratives and procedure suggestions derived from the source, not only to the original media file.
