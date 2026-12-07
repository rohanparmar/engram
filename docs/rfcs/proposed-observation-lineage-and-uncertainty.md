# EMP-RFC proposed: Observation lineage and explicit unknown uncertainty

- **Status:** Draft — Pending review; unaccepted
- **Authors:** Codex, prepared for maintainer review
- **Created:** 2026-09-10
- **Discussion:** Pending pull request; permanent RFC number unassigned
- **Supersedes:** None
- **Superseded by:** None

This additive proposal follows the [RFC process](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/GOVERNANCE.md#rfc-process).
It does not amend existing RFCs, glossary definitions, machine contracts,
independence counts, task statuses or approvals. Named logical records and the
proposed v2 wire representation below are recommendations, not accepted EMP
semantics. No canonical write, public activation or native qualification is
implemented by this document.

## Summary

Use the canonical evidence-dependency owner assigned to M5-009 to issue immutable, scoped **original-observation lineage records**, link derived outputs through an acyclic graph, and produce a separate versioned correlation assessment. The public digest identifies an exact receiver-authored original-observation statement. It does **not** mean that the observation is independent of other observations, fresh, qualified, or currently permitted.

Do not reinterpret the current C02 `independent_root_sha256` field silently. Introduce an additive versioned observation explanation with an accurately named lineage digest and explicit uncertainty presence. Preserve v1 decoding/validation and starter independent count zero. First implementation, if separately assigned, should establish one raw-frame lineage through an actual supported receiver and one consuming internal explanation; full empirical independence adjudication remains gated by M5-009 dependencies and policy inputs.

## Motivation

[FR-VAL-002](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/Engram_Requirements_v1.0.yaml) requires derivation dependencies
and same-frame correlation. [M5-009](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/Engram_Agent_Task_Graph_v1.0.yaml)
assigns derivation edges, correlated groups, cycles and independent-root counts;
it remains TODO, dependent on M4-007 and M5-002. M5-010 owns subsequent calibrated
adjudication. This assigned documentation prerequisite does not mark dependencies
DONE or authorize their implementation. The product specification, section 10
on evidence independence, requires root concentration, model-family concentration,
correlation warnings and age: five model outputs on one original are not five
independent observations. Its additional camera/HUMAN/Outcome cases remain future
acceptance obligations, not satisfied by the first raw-frame profile.

The following source conflicts/gaps motivate an explicit versioned design:

| Existing contract | Consequence for this proposal |
|---|---|
| [Database projection contract](../database.md) and [0015 migration](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/db/migrations/0015_belief_projection.sql) | Starter independent count remains zero; normalized versioned roots and graph semantics are deferred to M5-009. |
| [Public Homewalk observations](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/proto/engram/v1/homewalk_operations.proto), `HomewalkObservationView` | `independent_root_sha256` requires a digest, but does not define a canonical original-statement recipe. No silent reinterpretation is permitted. |
| [Signed observation measurement](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/proto/engram/v1/homewalk_review_inputs.proto), `HomewalkObservationMeasurement` | Optional `clock_uncertainty_ns` preserves absence and forbids caller root IDs/qualification flags. |
| [Rust](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/crates/engram-core/src/homewalk_operations.rs) and [Python](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/python/engram/homewalk_operations.py) observation validators | Current populated public observations require uncertainty even for UNKNOWN freshness. Missing uncertainty cannot truthfully become a zero Duration. |
| [Existing dependency coordinates](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/services/hub/src/homewalk/admission/qualification/evidence.rs) | Retained content/channel/order/log-time coordinates are explicitly not an independent-root count. Container identity is not original-observation identity. |
| Campaign interfaces (`docs/campaigns/persistent-memory/sources/INTERFACES.md`) and implementation requirements (`docs/campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md`) | C02/C03 and E05/E07 need honest observation age, source/projection versions and alternatives; an absent Belief cannot be populated with candidate measurements. |

The [claim lineage proposal](proposed-claim-lineage-contract.md) also defers the
broader graph; it is Draft, not approval for a digest recipe. The structural
[operations fixture generator](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/tests/homewalk_demo/generate_operations.py)
uses repeated `0x33` root bytes, which are not a derivation fixture. This proposal
adds a decision artifact alongside the [persistent-world proposal](proposed-persistent-world-memory.md)
and does not replace either. The campaign approval (`docs/campaigns/persistent-memory/APPROVALS.md`)
authorizes bounded design work, not stable EMP publication, changed retention,
model/policy promotion or native architecture approval.

## Detailed design

### Four distinct owned records

The following are proposed logical schemas, not committed EMP declarations or new glossary entries. UUIDs follow canonical UUIDv7 identity; digests are SHA256; scope uses canonical Scope. Exact source selections reuse existing admitted Event/ordinal and normalized Segment types.

| Record | Required content | Owner and meaning |
|---|---|---|
| `OriginalObservation` | root_id; exact Scope; admitted origin assertion Event ID; receiver origin-profile artifact; acquisition identity; original payload digest; media/sample type; source timestamp and clock domain; uncertainty state | Hub evidence-dependency owner verifies original source proof and issues the root. It names one original acquisition unit, not every container holding it. |
| `ObservationBinding` | root_id; admitted Event/ordinal; Segment ID; exact original/container digest; exact selector; receiver-verified equivalence proof references | Append-only links from available retained evidence to the same root. Adding a new authorized remux binding does not change the original root statement or create corroboration. |
| `Derivation` | node_id; node kind; output Event/Claim/verdict identity; sorted unique parent node/root IDs; transformation/model/validator artifact IDs; exact output digest | Canonical dependency owner verifies admitted inputs and creates immutable edges. Detector/caption/model/validator outputs are derived nodes, never new raw roots by declaration. |
| `CorrelationAssessment` | assessment_id; sorted subject root IDs; graph snapshot identity; policy artifact; outcome `UNASSESSED`, `CORRELATED`, or `ASSESSED_GROUPS`; optional explicit grouping; reasons and supporting evidence | Versioned adjudicator determines grouping under a reviewed policy. Distinct raw roots are not automatically independent. No count is reported for UNASSESSED. |

For the first bounded profile, acquisition identity is the receiver-verified capture/session + stream/sensor + capture-generation + original sample identity, all bound by a signed origin assertion and exact origin-profile artifact. These fields are not accepted just because a producer supplies them. The profile must specify their proof source, uniqueness, restart behavior and relation to retained original bytes. Existing imports without that proof remain **lineage unavailable**; their exact MCAP dependencies remain inspectable as dependency coordinates, not promoted roots.

Do not generalize raw video identity to HUMAN reports or action Outcomes in the first tracer. Those are distinct original-source kinds requiring their own signed provenance profiles. Existing HUMAN consent, teaching, review and Authority roles stay distinct.

### Ingestion, identity and graph rules

1. The supported receiver validates source identity, scope, original proof and artifact profile, then allocates/reuses a scoped original root. No model or caller can supply an authoritative root ID, group ID, independence boolean or count. Original root records are immutable; corrected attribution is a compensating record with explicit effects on future assessments.
2. Exact retry of the same verified acquisition identity and original payload returns the same logical root. Changed original bytes under that identity conflict; no overwrite or second independent root. Retry identity and source-content checks occur in the actual transaction, not just request parsing.
3. Remux/transcode/reimport can bind to an existing original only with receiver-verifiable provenance linking the new representation to the same acquisition. Byte equality alone is insufficient to prove different acquisitions; different container hashes alone are insufficient to prove independent acquisitions. Missing equivalence proof stays unresolved/UNASSESSED. The system may retain an unresolved binding attempt as evidence under its existing admission rules, but must not invent canonical root equivalence or increase an independence count.
4. The receiver resolves parent IDs from admitted records under exact scope, stores normalized edges, and rejects self-edge/cycles, nonexistent parents, crossed-source proof and content substitution. A hidden parent causes non-disclosing refusal; it is not dropped from the graph to make an output appear independent. Parent sets are bounded, sorted and immutable; limits must be chosen from existing canonical storage conventions in the reviewed implementation contract, not invented as performance evidence here.
5. Five derived outputs referencing the same verified original resolve to one root before any independence assessment. Distinct originals can still be correlated by acquisition geometry, common event, copied media or model-dependent error. The correlation owner explicitly assesses those relationships or leaves them UNASSESSED. Root reachability and policy independence are separate computations.
6. A derived node's root set is computed by the owner from its exact graph snapshot, never accepted from a model summary. New assessments append and reference their policy/version and graph inputs. Current views invalidate/re-evaluate as required; historical statements are not rewritten.
7. The dependency owner's narrow interface enforces a server-installed whole-operation work budget: maximum distinct visited nodes, inspected edges, traversal depth, bytes loaded and elapsed time. Work is charged across the complete requested root/descendant set, including overlapping paths and cycle validation, rather than reset per parent or output. A visited set avoids repeatedly expanding shared DAG ancestors; inspecting an edge is still charged even when its destination is already visited. The implementation contract must freeze accounting units and trusted limits before writes; this proposal invents no numeric capacity claim. Cancellation/deadline is checked throughout fetch/expansion and before returning any assessment or committing a graph mutation.
8. Cycle validation and edge insertion belong to one owner transaction with reviewed concurrency control over the affected graph, so concurrent insertions cannot each pass against stale reachability and jointly create a cycle. The canonical schema/transaction review must choose and test that control before the first write; independent preflight cycle checks are insufficient. Budget exhaustion, cancellation or an unprovable cycle check refuses the complete mutation and rolls it back. A read returns typed `DependencyWorkUnavailable` (or the existing whole-operation error mapped to that condition), with no partial roots/grouping/count. It never truncates reachable roots and then assesses independence. Partial diagnostic counters may be returned only if bounded and non-disclosing; they are not a successful graph result.

### Exact proposed public digest referent

The new digest is `original_statement_sha256`: the hash of the immutable, receiver-authored `OriginalObservation` statement, **excluding** mutable collections of later bindings, graph descendants and correlation assessments. The root UUID is the normalized internal reference. The digest names exact statement bytes for replay/verification; it does not replace UUID foreign keys or current authorization.

Proposed canonical profile: `engram.original-observation-statement/v1`. Its canonical payload is a dedicated message with fixed numbered fields corresponding to the first schema row, no maps/floating-point values, canonical existing Scope and Artifact references, explicit optional presence, and explicit byte-order/time forms. The encoder must follow the repository's canonical-envelope conventions: unique fields in increasing order, canonical varints/lengths, explicit handling of defaults, rejection of unknown/duplicate fields, and exact decode/re-encode equality. Cross-language golden vectors define the final bytes. Do not rely on a library's unspecified generic deterministic serialization.

Proposed digest expression is `SHA256(domain || canonical_statement_bytes)`, where the **proposed, not accepted** domain is the UTF-8 bytes `ENGRAM\0ORIGINAL_OBSERVATION_STATEMENT\0V1\0` with actual NUL separators. This is a concrete recommended profile for review, not an authoritative existing recipe. It must not be implemented before compatibility/design review freezes exact fields and byte rules. Event/ordinal, content, channel/order/log-time tuple hashing is expressly not the referent. Package Merkle hashes remain integrity proofs of packages.

No cross-tenant global root lookup is proposed. Scope belongs in the authenticated statement; dedup within another tenant's inaccessible state must not expose existence. Equivalent physical origin across separately authorized scopes requires an explicit owner-mediated relationship if ever needed, not a globally discoverable digest oracle.

### Unknown uncertainty and observation v2

Recommend an additive `HomewalkObservationExplanationV2` consumed only through a versioned C02 response contract. Keep existing v1 observations unchanged. Its observation-time structure has an explicit oneof:

- `known_uncertainty`: canonical nonnegative Duration, including a genuinely asserted zero;
- `unknown_uncertainty`: a closed reason, initially `NOT_PROVIDED` or `UNQUALIFIED_CLOCK`.

Exactly one variant is required. Neither variant is represented by a missing oneof or sentinel numeric value. Source capture time and trusted `evaluated_at` remain exact timestamps; age is exact signed arithmetic, never clamped to zero. A future source timestamp outside the known uncertainty or an unqualified clock yields UNKNOWN/unusable under the applicable reviewed rule; the raw time remains visible if authorized. No threshold is fixed by this proposal.

The explanation has an explicit lineage oneof: `verified_original` containing root UUID + statement profile + digest, or `lineage_unavailable` with a closed reason and the already validated dependency selections. It has an explicit correlation assessment reference or UNASSESSED status. It retains source/profile versions and current authorization evaluation separately from historical world/record cuts. It is not a populated canonical Belief and does not itself grant action use.

For eventual public WorldRead composition, keep canonical Belief items and candidate/source explanations in separate versioned response sections. A missing Belief stays missing. A real populated Belief must retain its own verified observation/projection owner linkage. A v1 client cannot represent unknown uncertainty or unverified lineage: return the established unsupported/unavailable response for unsupported representations rather than synthesizing zero or root bytes. A server must not downgrade a v2 unavailable value into a v1 qualified-looking value.

## Security, privacy, and safety

Hub's canonical dependency owner writes/validates lineage; projector consumes qualified lineage/assessment inputs; Inspector consumes immutable explanation data under its existing MemoryRead subject and current Scope. No dependency graph library grants permission. Raw evidence may be reopened only through the supported evidence/current-consent owner. Prepare original I/O before held consent locks; preserve owner lock order, final current consent/source/controller/MemoryRead checks and the whole-read deadline. Buffer complete output until those checks succeed. Every response reference is usable only after fresh authorized evidence access; cached digest/root/explanation is not a reusable capability.

Read-only explanation must never normalize/repair missing lineage, insert roots, adjudicate new groups or create Claims/Beliefs. If required state is absent, return explicit unavailable/UNASSESSED without mutating it; corrupted state refuses. Public complete response budgets include explanations/lineage/alternatives, unlike the current internal canonical-only byte accounting.

## Compatibility

Version negotiation, exact message placement and field numbers must be reviewed
before implementation. Recommend additive v2 request/response support with strict
capability/version selection; old readers and writers retain v1 behavior. An
unsupported v2 representation returns the established unavailable/unsupported
outcome, never coerces unknown uncertainty into zero, synthesizes digest bytes,
or attaches explanations as observations of a missing Belief. v1 known values
remain governed by the existing validators. No generic deterministic serializer,
partial decode, hidden downgrade or reinterpretation of stored v1 digests is
permitted. Regenerate Rust/Python and every affected canonical client/fixture
from the frozen schema; do not hand-edit generated bindings. Support/deprecation
windows remain an explicit maintainer decision, with no deprecation in this RFC.

## Validation and observability

All following cases are proposed acceptance, **NOT RUN** for this draft. Tests
must cross the actual supported writer and consuming read, not a report-only
endpoint. Retain exact source, commands, failures, replay inputs and output
hashes. Emit bounded owner-stage/refusal reason, work counters and trusted
elapsed time; never log raw private media, capability secrets or hidden-parent
identities. Correlation count and calibration claims require genuine evidence.

| Required case | Observable acceptance |
|---|---|
| One original, five outputs | One lineage reached; derived outputs cannot create independent corroboration. |
| Retry/reimport/remux/copy | Proven same acquisition reuses root; conflicting bytes refuse; missing equivalence remains unavailable/UNASSESSED. |
| Second source/HUMAN/Outcome | Separately approved source profiles and empirical correlation assessment precede nonzero projection counts. |
| DAG mutation | Cycles, hidden/missing parents, substituted scope/source and concurrent cycles refuse atomically. |
| Whole-operation work | Deep, wide and shared-ancestor graphs charge total nodes/edges/bytes/depth/time; cancellation/exhaustion rolls back writes and returns no partial assessment. |
| Time/uncertainty | Exact nanos and signed age survive; absent differs from known zero; future time/clock qualification follows reviewed UNKNOWN/refusal rules. |
| Current authorization | Committed-before-final-check withdrawal denies buffered output; valid lock serialization is documented, not forced into an impossible oracle. |
| Cold read/replay/version | Stable root bytes and graph references; no normalization/repair; old/v2 readers preserve explicit unavailable states and complete response budgets. |

A successful design review is not test, hardware or release evidence. Required
root implementation gates, independent Spec/Standards review, canonical manifest
and DCO delivery apply to the separately assigned implementation.

## Migration

1. Review this narrow design against canonical M5-009 dependencies (M4-007/M5-002), M5-010 adjudication, existing evidence/Claim lineage contracts and C02/C03. Pin a single synthetic original-frame proof profile and its source owner. Record unresolved policy inputs. No dependency becomes DONE by assignment.
2. **Before any canonical write**, freeze record ownership, acquisition uniqueness/retry/conflict rules, exact canonical statement fields/encoding/digest fixtures, whole-traversal accounting/limits, transaction and concurrent-cycle control, append-only schema/RLS, and compatibility/rollback semantics through the repository's applicable design process. Cross-language golden bytes and schema source must be reviewable at this gate. Source-only examples may precede it but are not canonical lineage and must never be persisted as authoritative provisional roots. Implement reviewed additive storage/types only after this gate; regenerate bindings. No guessed-origin backfill, and no existing row/digest reinterpretation.
3. Under a separately assigned bounded prerequisite using that frozen schema, create one canonical original lineage through the supported writer and consume it internally; real tracer RED then green. Prove exact retry, same-frame five-derived-output dedup, conflict/cycle/missing-proof refusal, work-budget exhaustion and cancellation rollback, concurrent cycle insertion, and no read repair. Preserve all existing independence counts at zero. Existing records without proof remain unavailable. Avoid a generic plugin framework or broad graph-query API.

4. Implement v2 uncertainty/lineage shape and strict Rust/Python compatibility vectors, keeping v1 unchanged. Verify old-client refusal, v2 unknown versus known-zero round trips, unknown-field handling, digest tampering and full response budget refusal. No public activation until route/authentication/evidence ownership is independently reviewed.
5. Introduce correlation assessments only when the policy and genuine inputs are available. A later explicitly versioned projection may compute nonzero independence; do not relax the starter constraint early. Exercise reversal/revocation/rebuild/current-time races and cold replay before claiming action-relevant projection.
6. Rollback disables the new writer/consumer installation and selects the previous supported route version. Retained original/derivation/assessment rows stay append-only; do not delete them or reinterpret old digests. Readers lacking v2 support fail unavailable, preserving canonical history. Schema rollback must never drop lineage referenced by admitted outputs.

Required observed acceptance includes one original/five outputs; second original versus copied/remuxed source; correct known-zero and absent uncertainty; exact nanos/future-time handling; duplicate/source/cycle/hidden-parent refusal; deep/branching/shared-parent traversal limits, cancellation and concurrent-cycle rollback; scope/current-withdrawal interleavings; stable cold replay; no read writes; and explicit version refusal. These are proposed tests, not observed results. Full root gates, canonical manifests, source-frozen evidence, independent Spec/Standards reviews and signed delivery remain mandatory for any implementation.

## Alternatives

- Hash the MCAP selector tuple into the current public field: rejected because
  container coordinates establish exact dependency selection, not original
  acquisition or empirical independence, and remux can alter them.
- Use one record/digest for original, derivation and assessment: rejected because
  later bindings/assessments would change the purported original identity or
  require rewriting immutable history.
- Infer independence from distinct Event IDs or model agreement: violates the
  same-frame requirement and permits copied-source corroboration.
- Fill absent uncertainty with zero or relax v1 validators in place: rejected
  because it changes meaning for existing readers without version negotiation.
- Build a generic graph/plugin framework immediately: unnecessary before the
  supported origin proof and M5 dependencies exist. A narrow canonical owner
  and one actual writer/consumer tracer are the recommended first increment.
- Retain internal dependency explanations only: safe interim behavior and the
  current fallback; insufficient for a truthful populated public observation
  adapter once that separate product requirement is implemented.

## Unresolved questions

- Which authoritative capture-generation/sample proof is actually available for each supported source, including remux/transcode provenance? If absent, the first profile must stay unavailable rather than borrowing container position as acquisition identity.
- What temporal/viewpoint/common-cause evidence supports a correlation grouping? The product's camera/RFID/later-observation examples constrain behavior but do not establish empirical independence thresholds or calibrated probability.
- Which existing canonical-envelope profile can encode the scoped statement without new incompatible semantics, and how will C02 negotiate v2? Final field numbers/domain and response placement require review.
- Which source clock/frame qualification owner supplies justified uncertainty and transforms? A configured numeric bound or matching frame label is not empirical qualification.

These questions do not block preserving raw dependency explanations or bounded current-identity reads. They block claiming authoritative independent evidence counts or a complete truthful populated public observation adapter. Existing bounded campaign design approval authorizes preparing this proposal; it supplies none of the missing decisions or empirical evidence.

### Approval questions

Before an acceptance decision, the maintainer must identify domain, security,
privacy, safety and compatibility reviewers and record answers to: which source
proof profile is supportable; what exact schema/encoding and graph transaction
control are frozen before writes; how v2 is negotiated and supported; what
correlation/clock qualification policy is empirically justified; and whether any
locked decision changes require separate explicit human approval. No decision is
inferred from authoring or merging this Draft. Native architecture, stable EMP
release, deployment and model/policy promotion remain separate approvals.

## Decision

**Pending.** No acceptance, rejection or withdrawal recorded. A non-conflicted
maintainer must record status, date, reviewers, required human approvals,
rationale and follow-up tasks under GOVERNANCE.md. Existing contracts remain
normative until that process and the required implementation/release gates
complete. Source provenance and documentation checks are retained in the
task report (`docs/task-reports/M5-009-observation-lineage-rfc-20260910.md`).
