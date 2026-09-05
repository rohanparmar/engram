# C-02 / C-03 contract and approval package

Status: approved design inventory, not a full machine contract/interface freeze.
Update: the maintainer's [explicit campaign approval](APPROVALS.md) satisfies
the requested human gates for this bounded design; implementation review, frozen
artifacts and empirical qualification remain work to perform.
Checkpoint inspected: `5a6ad1c13aa30cc39367006c5d66719e2ffc5211`.
The original checklist is [sources/INTERFACES.md](sources/INTERFACES.md).
It assigns creation work; it is not a finalized OpenAPI schema.

## C-02: Engram owns the missing canonical outputs

After C-01's mapping/sequence review, create the additive canonical consumer
contract under `api/homewalk-demo-v1.openapi.yaml` and `specs/homewalk-demo/v1/`.
Those are proposed output paths, not existing supported endpoints. Define any
new EMP payload in `proto/` and regenerate bindings through `just proto`;
do not hand-edit `gen/` or put competing Event/Claim/Skill IR records in JSON.
Reuse existing canonical types where they express the operation. Adding a
closed payload schema does not by itself register a trusted Homewalk producer.

| Checklist surface | Existing source of truth to reuse | C-02 output / compatibility fixture requirement |
|---|---|---|
| Signed ingress | `proto/engram/v1/event.proto`, `services/hub/src/append.rs`, `api/openapi.yaml`; accepted EMP-RFC 0003 | Preserve exact Event wires and signed repeated-field order. Golden opaque-wire pass-through and wrong signature/schema/version/oversize/unknown-critical negatives in Rust and Python. Do not decode JSON and reconstruct a signed Event. |
| Reviewed import | Existing Event/evidence stores and proposal transaction | Versioned bounded begin/get/reconcile DTOs, server-derived scope, stable caller key, exact request digest and explicit revision. Model partial durable stages and receipts; COMPLETE requires all stages. Changed content under one logical key conflicts even if a new digest is supplied. |
| Typed review | Existing HUMAN actor identity and Event admission | Review payload binds exact candidate/batch digest, source Event/evidence ordinal, decision and alternatives. A HUMAN signature alone is not review of arbitrary bytes. MODEL cannot submit review or confer Authority. |
| External identity | Existing hypothesis/review/reversible merge | Preserve opaque Homewalk namespace/candidate identity; allocate Engram UUIDv7 once. Map to observed identity and hypothesis lineage, not a mutable final merge winner. Scope, changed-key conflict, second-view and reversal fixtures. Never labels or private simulator IDs. |
| World query/compile | `Claim`, `ScalarValue`, `TimeInterval`, existing query Scope and exact world reader | Distinct normal/observed location; exact seconds/nanos world and record cuts; source age, uncertainty, alternatives, versioned snapshot/evidence selectors; deny before interpretation and fail whole unavailable lineage. Unknown fields/versions fail closed at the new contract, without changing accepted opaque Event relay rules. |
| Episodes | Canonical Decisions, reservations, Executions, Outcomes, commitments | Read projection, not client-authored verified narratives. Pending/outcome-unknown survives restart and cannot become success or implicit redispatch. Retain task/session/model/tool/prompt and receipt lineage. |
| Procedures | `proto/engram/v1/skill_ir.proto`, `engram-skill`, existing procedure tables | Candidate and append-only validation/activation operations; retain exact source/binding hashes and independent observation receipts. Lifecycle labels remain versioned demo projections, not silent changes to canonical enums. |
| Simulator adapter | Existing targeted execution, reservation and reconciliation contracts | Separately named/versioned SIMULATED adapter with pinned robot/scene/runtime/profile/target digests, bounded parameters, deadline, start-or-get/get/cancel/get-observations. Preserve process-fixture v4 and generic Outcome targeted-run rejection. No caller-controlled executable/endpoint. |
| Privacy/errors | Canonical Scope, privacy/retention classes, error enums and capability checks | Separate import/review/evidence/memory/simulator capabilities; secret-free receipts and no secret URLs. Scope/digest/consent/evidence/identity/geometry/freshness/body/decision/runtime errors, bounded no-store responses. Restriction/revocation never falls back to successful preview. |

Hash algorithms stay domain-specific: the source-bundle SHA-256 manifest does
not replace canonical Event integrity, projection or procedure hash suites.
Exact source times/selectors are not reduced to PostgreSQL microseconds, and
record/import time cannot refresh an old observation. Canonical accepted
unknown-field preservation and a new closed critical-field checklist are
different layers; do not reject or rewrite old signed wires globally.

The one canonical contract must carry a version, exact contract/file digests,
generator/config identity, provenance for every synthetic fixture, and an
explicit unreleased status until compatibility review. Cross-language tests
must share golden/negative bytes, not generate mutually self-confirming fixtures.
Swift compatibility requires Homewalk's actual marker serializer and retained
fixtures from its pinned checkout; Engram cannot substitute a locally fabricated
Swift pass. Schema conformance is not endpoint implementation or import acceptance.

## C-03: qualification, not inferred validator support

Preserve the existing Draft `owned_by`, `normal_location`, `observed_at`,
`inside`, `on`, `in_room`, `traversable` profiles and old ownership artifact bytes.
The [world-memory RFC](../../rfcs/proposed-persistent-world-memory.md) is still
Draft. Source-bound validation remains missing; fixture SUPPORT is not geometry
or capture qualification.

| Approval object | Proposed bounded choice / required input | Freeze condition |
|---|---|---|
| Ontology | Seven existing profiles; Entity values except Boolean finite-interval traversability. Preferences, observations and permission remain separate; negative inspection is region/time/sensor bounded. | Maintainer ontology approval plus distinct-predicate, historical and negative-observation fixtures; no blanket acceptance from structural profile tests. |
| Freshness/clock/frame | Versioned task/action profile, qualified source observation time and clock segment, anchor/frame transform receipt and sensing limits. Missing qualification requires INSPECT/ASK/ABSTAIN, never an invented fresh timestamp. | Approved source/quality profile with measured thresholds and exact manifests. No numeric geometry/freshness tolerance invented in this turn. |
| Robot/primitive catalog | Exact sensors, payload, clearance, skill slots, bounded parameters and embodiment-local bindings; no portable actuator trajectories. | Reviewed robot manifests and missing-capability negatives. Changing thresholds/manifests changes hashes and invalidates affected applicability/decision caches. |
| Recovery envelope | Simulation only; model submits candidate data, independent admitted observations validate effects, separate scoped activation. | Explicit approval of bounded simulation-only activation policy and actual simulator qualification; no self-validation or physical promotion. |
| Runtime/evaluation | Pinned model/runtime/scene, SIMULATED labels, fixed budgets and preregistered held-out matched trials. | Actual installed/qualified artifacts and approved budget/metric plan before empirical runs; no measured advantage asserted from fixtures. |

The proposed profile outputs are `config/demo/world-memory-profile.json` and
`config/demo/recovery-profile.json`; Homewalk owns scene quality and robot
manifests. Their accepted values and activation receipts do not yet exist here.
Do not enable captured/live mode by removing E-01's fail-closed guard.

## Approval register and next action

| Gate | Status | Authority/evidence still required |
|---|---|---|
| C-01 mapping and bounded sequence | APPROVED | Exact maintainer approval is recorded in APPROVALS.md; canonical/joint acceptance remains separate. |
| C-02 interface/version compatibility | HUMAN APPROVAL RECORDED; PARTIAL IMPLEMENTATION | Import/review slice delivered at b322ccb with clean local gates and two-axis review in C-02.md. Remaining contract families/response tests are incomplete; actual Homewalk Swift/consumer receipts remain NOT_RUN. |
| C-03 ontology, recovery and quality | HUMAN APPROVAL RECORDED; NOT FROZEN | Implement exact conservative profiles and retain measured qualification inputs. Approval does not manufacture those measurements. |
| E-12 simulation activation | BOUNDED HUMAN APPROVAL RECORDED | Actual current scoped policy, independent validation and qualification are still required before simulation activation. |
| E-13 new adapter | BOUNDED HUMAN APPROVAL RECORDED | Implement/review the separately versioned simulation-only adapter; preserve fixture restrictions. |
| E-17 privacy/retention changes | NO CHANGE IN THIS SLICE | Preserve current authority and consent/retention semantics; no weakening or new retention operation is implemented. |
| Protocol release / physical deployment | OUT OF SCOPE | No such authority requested or inferred. |

This is not a request for a replacement specification or repeated approval.
Continue C-02's missing machine schemas/fixtures, then C-03 profile work.
Unavailable Homewalk does not prevent Engram-local contract development.

## Exact Homewalk handoff boundary

For baseline inspection, Homewalk must consume Engram revision
`5a6ad1c13aa30cc39367006c5d66719e2ffc5211`, its existing `api/openapi.yaml`,
`proto/engram/v1/` types and accepted EMP-RFC 0003—not treat the proposed
`/v1/homewalk/imports` as implemented. Original Homewalk audit baseline remains
`fceb11b0879f276d4a7094dfaada74a9c7df1810`; its current checkout was not inspected.

There is **no complete C-02 consumer freeze yet**. The import/review-only
[C-02 delivery](../../task-reports/C-02.md) records its exact revision/tuple;
the machine-readable [Homewalk handoff](HOMEWALK_HANDOFF.json) pins
`b322ccb50b332d550abe4549a93bdec529d51fe0` for that contract-only slice. No new
HTTP route is implemented there. The baseline above remains historical;
it must not be mistaken for the remaining contract families. Before H-12/HW14 implementation,
the Engram C-02 delivery must supply a full 40-hex implementation revision,
canonical contract and fixture manifest SHA-256 digests, exact generated-binding
identity, Rust/Python receipts and explicit compatibility approval. Homewalk
must record that tuple in its own proposed `config/demo/engram-contract-lock.json`,
run its Swift and bridge checks, and retain its own actual revision/outputs.
Local Engram fixtures cannot establish joint X-01 or other cross-repo acceptance.
