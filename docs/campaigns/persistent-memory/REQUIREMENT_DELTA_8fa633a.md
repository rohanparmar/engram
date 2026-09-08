# Reviewed runtime requirement delta at 8fa633a

Implementation: `8fa633aafe253aa673f9728973b8536e9346b8a6`; reviewed integration
base `8488338cd957e4026722558edaf4d3eb5f3de21a`. This continues the
[previous delta](REQUIREMENT_DELTA_3efe969.md), preserving reviewed checkpoint
`5a6ad1c`, the original 304-row [C-01 reconciliation](RECONCILIATION.md), all ten
recovered sources and baseline hashes. Canonical task statuses remain unchanged.

This is a bounded Engram runtime checkpoint, not campaign-task acceptance.
I1–I3 and A1–A3 identify the original implementation and acceptance requirements
in [DEMO_TASKS.jsonl](sources/DEMO_TASKS.jsonl). TESTED below means the actual
local development evidence retained in the [integration report](../../task-reports/E-03-reviewed-runtime.md)
and individual author reports; it is not a complete joint acceptance run.
The frozen integrated formatting, lint and seven explicit persistence tests
pass. Independent review has no hard Standards violation and no Spec finding;
two nonblocking Standards observations are retained. The full gate FAILED at
the stale generated schema snapshot for additive migration 0037. Its exact
output is retained; the ensuing shared PostgreSQL matrix, guard matrix,
four-language runtime conformance and property checks were NOT_RUN in that
attempt. This draft promotes no receipt or consumer lock. Snapshot and legacy
security-fixture integration are being corrected without changing the migration
or weakening existing assertions; a new clean revision must rerun all gates.

## C-02 and C-03

| Requirement | Implemented / tested local delta | Partial / blocked / not run |
| --- | --- | --- |
| C-02 I1 | Separate exact signed HUMAN admission route and closed immutable local startup configuration reuse original Event/import/review contracts. | Complete world/compiler, episode, procedure and simulator runtime operation families remain partial. |
| C-02 I2 | Native SUBJECT/OBJECT mapping composes actual source selectors, source-bound MODEL/HUMAN Events, canonical Entity owners and signed mapping-effect IDs. | Real proposed Claims, value-slot mapping and complete reviewed import stages remain partial. |
| C-02 I3 | Canonical consumer manifest mechanically records 260 file identities. Descriptor14 and generated four-language bindings are unchanged. | New integrated Homewalk handoff requires final gates and review; Homewalk's consuming revision is not inspected. |
| C-02 A1 | Rust/PostgreSQL HUMAN, startup, mapping and guard cases plus 100 independent Homewalk Python tests pass in retained development evidence. | Actual Swift marker/bridge/native compatibility and the joint command are NOT_RUN. |
| C-02 A2 | Closed startup JSON and exact HUMAN version, permanent import-key conflicts and distinct five/nine/one-entry registries remain fail closed. | All operation families are not implemented or exercised. |
| C-02 A3 | HUMAN admission consumes a separately signed whole Event; native HTTP retains original signed bytes. | Actual Homewalk bridge execution is NOT_RUN. |
| C-03 I1 | Seven existing predicate profiles remain unchanged; native mapping admits only the documented SUBJECT/OBJECT meaning. | Source-qualified geometry and complete imported predicate applicability remain partial. |
| C-03 I2 | Source capability, participant consent, HUMAN review, ownership and physical Authority remain distinct. Startup provisions none of them. | Physical dispatch is NOT_RUN and not enabled by this checkpoint. |
| C-03 I3 | Existing profile/artifact identities remain pinned; new receiving limits are explicitly local resource bounds. | Measured scene/body/frame/clock/model/runtime inputs remain unavailable, not replaced by invented qualification. |
| C-03 A1 | Existing normal/observed-location distinction is preserved. | Positive qualified imported teaching plus observation is NOT_RUN. |
| C-03 A2 | Existing capability/Skill IR restrictions are preserved. | Captured scene and actual robot applicability are NOT_RUN. |
| C-03 A3 | Startup rejects changed pin bytes and never hot-reloads them as authority. | Complete scene/policy/cache/dispatch invalidation remains partial; approvals are recorded, not missing. |

## E-02 through E-05

| Requirement | Implemented / tested local delta | Partial / blocked / not run |
| --- | --- | --- |
| E-02 I1 | A separately signed HUMAN teaching assertion has its own explicitly mounted route and one-entry receiver; exact prior confidence, including zero, is retained. Original registries are unchanged. | Homewalk serializer and real model activation are NOT_RUN. |
| E-02 I2 | Server-scoped REVIEW checks run before body polling and after blocking writes in the same append transaction. Startup requires existing exact policy and separate least-privilege app/consent-receiver logins. | Complete evidence/memory/simulator capability composition remains partial; startup is not capability issuance. |
| E-02 I3 | Default launch is unchanged. New startup is explicitly local-only and creates no roles, Actors, keys, grants, source policy or participant enrollment. | Hardware deployment is NOT_RUN. |
| E-02 A1 | Ten HUMAN and ten startup PostgreSQL cases exercise exact signatures, current denial, source/policy restrictions, hostile files/credentials and process restart. | Whole producer/consumer acceptance is NOT_RUN. |
| E-02 A2 | MODEL cannot use HUMAN admission. BRIDGE cannot submit client-authored mapping effects; the trusted owner signs actual effects. | Actual producer/model execution is NOT_RUN. |
| E-02 A3 | Header capabilities and value-free failures are preserved. New startup DSN/HMAC files are bounded and private; no credential enters the consumer lock. | Homewalk logs/prompts and universal end-to-end token exclusion are NOT_RUN. |
| E-03 I1 | The real local Hub now composes the optional native owner and optional HUMAN route from one exact startup file; ordinary launch remains unchanged. | Native startup does not install reviewed mappings. Stages beyond REVIEW_PENDING remain incomplete. |
| E-03 I2 | Optional Rust mapping composition creates real canonical Entity/hypothesis/HUMAN resolution and signed SERVICE mapping effects in the existing consent-locked transaction. | Canonical proposed Claims and qualified validator/projection composition remain missing at this revision. |
| E-03 I3 | Existing EVIDENCE_PENDING resume and final source/consent checks remain. New mapping effect receipts remain REVIEW_PENDING. | COMPLETE stays unreachable; downstream stage/crash recovery remains NOT_RUN. |
| E-03 A1 | Actual process DOCUMENT restart/retry and MCAP selection pass; mapping retries retain exact IDs and effect sets locally. | One complete mapping/Claim/projection effect set across restart is NOT_RUN. |
| E-03 A2 | Existing import-key conflicts are preserved; mapping checks actual current key/policy/model/consent after waits and source reads are budgeted. | Interrupted unimplemented downstream stages are NOT_RUN. |
| E-03 A3 | Missing/corrupt originals deny import; source guard also prevents generic or legacy SQL from projecting unqualified Homewalk-origin Claims. | A positive source-qualified imported Claim/Belief path remains missing; refusal alone is not acceptance. |
| E-04 I1 | Native candidate/AR IDs allocate canonical site Entities once, without label-derived IDs; exact real signed mapping Events and 0033 indexes are retained. | ENTITY_VALUE/native PLACE mapping and full second-view SAME remain partial. |
| E-04 I2 | Existing hypothesis/HUMAN resolution owners handle CONFIRM_NEW, REJECT and UNRESOLVED. The nonempty affected-Claim merge guard is unchanged. | Positive SAME requires genuine Claims; correction/reversal is not widened. |
| E-04 I3 | Actual original package/AR/MCAP evidence and MODEL/HUMAN provenance bind the mapping; BODY/UNKNOWN cannot become an OBJECT. | Full corrected mapping and downstream Claim reprojection remain partial. |
| E-04 A1 | Repeated imports preserve actual canonical mapping IDs and effect receipts. | Same-reviewed-identity second-view SAME is NOT_RUN; its original failing experiment is retained, not registered as green. |
| E-04 A2 | Two original synthetic lookalike anchors with distinct actual MCAP selectors remain distinct under HUMAN CONFIRM_NEW or unresolved under abstention; both actual shared PG cases pass. | Real captured/model/device second views are NOT_RUN. |
| E-04 A3 | Original immutable evidence and canonical reversal guards remain unchanged. | Native reversal, genuine compensation evidence and correct Claim reprojection are NOT_RUN. |
| E-05 I1 | Separate HUMAN assertion admission stores the exact attributed prior; it neither borrows MODEL confidence nor creates Claims or Beliefs. | Candidate/evidence correlation and complete reviewed teaching lifecycle remain partial. |
| E-05 I2 | Original numerical/root checks remain. Additive 0037 refuses genuine or ambiguous Homewalk origin through complete bounded Claim/Edge/Event lineage, hidden sources, correction links and unknown visibility policies. | Refusal is not a source-qualified validator; empirical quality and positive qualified projection remain unavailable/incomplete. |
| E-05 I3 | Generic owner, rebuild/world reads and deferred SQL guards cannot launder unqualified sources into current/history Beliefs. Real generic/legacy Inspector and historical compatibility cases pass locally. | Full source-bound Claim lifecycle and qualified E-06/E-07 integration remain missing. |
| E-05 A1 | Explicit HUMAN confidence and pixels-only ownership restrictions remain; generic Supports do not qualify Homewalk teaching. | Positive accepted teacher-supported ownership/preference and correction lifecycle are NOT_RUN. |
| E-05 A2 | Existing exact MCAP content/message roots remain; repeated model output is not new independent observation. | Positive imported Claim/root/projection qualification remains NOT_RUN. |
| E-05 A3 | Only canonical local owners write actual effects. No Homewalk PostgreSQL, Belief or Authority endpoint is introduced. | Complete actual reviewed Homewalk flow is NOT_RUN. |

## E-06/E-07 and remaining order

E-06 I1–I3/A1–A3 and E-07 I1–I3/A1–A3 retain their previously documented
working foundations and partial acceptance. This checkpoint adds only
source-refusal protection and historical compatibility checks, not a new
qualified projection/read path. Existing seven-profile historical assertions are
preserved; current reads still require the exact current pointer, while history
does not depend on visibility of unrelated mutable current state.

Continue genuine proposed Claims and staged reviewed import → remaining native
external mappings/SAME/correction → source-bound validators → qualified E-06/E-07
composition → freshness-aware E-08 compilation. E-08 and later episode,
procedure, simulator and lifecycle requirements remain incomplete. The E-08
design is read-only, not executable acceptance: unknown clock quality cannot be
zero, ingestion time is not observation age, byte budgets are not token budgets,
and retrieval is not Authority. Cross-repository, Swift, native executable,
device, real model, scene and robot qualification remain NOT_RUN here.
