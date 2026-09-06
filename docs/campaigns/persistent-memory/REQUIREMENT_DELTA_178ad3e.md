# E-02–E-05 requirement delta at 178ad3e

Implementation: `178ad3e831370f716bc693211fddca7a0652d515`. This updates the
[historical 24-row inventory](REQUIREMENT_DELTA_094122a.md), preserving the
original order and requirements from `sources/DEMO_TASKS.jsonl`: I1–I3 are
implementation changes; A1–A3 are acceptance requirements. C-01's original
304-row reconciliation, all ten source files, baseline hashes and canonical
task statuses remain unchanged. No complete campaign task is accepted here.

“Implemented/tested” below is scoped to the named Engram owner or local test;
it does not accept the whole requirement. “Partial” means missing Engram work.
“NOT_RUN” identifies unexecuted end-to-end/external evidence. No row is blocked
on a further maintainer approval. Actual Homewalk execution and unavailable
qualified native/model/scene inputs cannot be supplied by local fixtures.

## Evidence index

- **AD:** `services/hub/src/homewalk/admission/`,
  `services/hub/src/http/homewalk.rs`, `tests/homewalk_demo/e_02.sh`:
  explicit v1 five-entry and v2 nine-entry source policies, role/grant/current
  scope checks and complete original retained schema receipts.
- **IM:** `services/hub/src/homewalk/admission/imports.rs`,
  `db/migrations/0031_homewalk_import_journal.sql`,
  `db/migrations/0034_homewalk_verified_import_journal.sql`:
  version-separated routes/receipt domains and durable permanent-key journal.
- **ID:** `db/migrations/0033_homewalk_external_identities.sql`,
  `db/migrations/0035_atomic_identity_correction.sql`,
  `services/hub/src/homewalk/identities/evidence.rs`,
  `tests/homewalk_demo/e_04.sh`: storage constraints, actual MCAP normalization,
  canonical transaction owners and reversible correction prerequisites.
- **QV:** `services/hub/src/homewalk/admission/qualification.rs`,
  `services/hub/src/homewalk/admission/review.rs`,
  `validators/homewalk-demo/mod.rs`,
  `tests/homewalk_demo/e_05.sh`: retained HUMAN teaching, SERVICE measurements,
  explicit retained numeric profiles, actual media roots and conservative
  qualification reports. Reports are not reusable access or action permits.
- **GT:** [fixed receipt](evidence/178ad3e.json) and
  [delivery report](../../task-reports/E-03-reviewed-owner-gate-178ad3e.md):
  all eight checks PASS on the same clean revision, 101 actual PostgreSQL
  scenarios, 30 Python contract tests, four-language Event conformance,
  256 property cases and seven explicit persistence tests. This is local
  execution evidence, not native/device/model or cross-repository acceptance.

## E-02 — scoped sources and admission

| Original requirement | Implemented and tested at this revision | Partial / blocked / not run |
| --- | --- | --- |
| I1 Exact capture/review/MODEL schemas, actors and signed wire | AD adds explicit v2 admission of observed declarations, measurements and HUMAN teaching; retains complete five/nine-entry receipts. Mixed-profile model binding reads remain compatible. | Production model activation, Homewalk keys and actual Swift/capture serialization NOT_RUN. Admission is not qualification. |
| I2 Server scope and separate import/review/evidence/memory/simulator capabilities | AD retains distinct scoped capabilities; four v2 source/review/import/read routes execute alongside four unchanged v1 routes. Current role, scope, expiry and revocation are checked. | Operator provisioning and downstream evidence/memory/simulator consumers remain partial. Grant enumeration is not an implemented downstream path. |
| I3 Explicit non-production admission, no hardware identities | Existing local-only profile, exact pins, empty default simulator allowlist and hardware/robot negatives preserved and tested in GT. | No physical deployment or real hardware acceptance. No identity or key provisioned automatically. |
| A1 Deny cross-site/spoofed/expired/revoked/unsupported inputs | AD tests actual signed store/HTTP positives and independently re-signed negatives, exact profile dispatch and current policy. | Full Homewalk transport acceptance NOT_RUN. |
| A2 MODEL cannot author HUMAN review or permission | HUMAN teaching/review and BRIDGE/SERVICE declarations/measurements have distinct ceilings. MODEL teaching and caller-authored mapping effects are denied. | Actual model execution and cross-repository acceptance NOT_RUN. No public Authority/grant-issuance route added. |
| A3 No tokens in URLs/logs/prompts/receipts | Existing header-only and redacted token boundaries preserved; local HTTP/receipt regressions pass. | Homewalk logs and prompt construction NOT_RUN; no universal end-to-end acceptance claimed. |

## E-03 — durable import transactions

| Original requirement | Implemented and tested at this revision | Partial / blocked / not run |
| --- | --- | --- |
| I1 Public verified-session contract and evidence/candidate/projection tracking | IM adds real v2 POST/GET journal routes, exact outer request/version domain and retained source/review prerequisites; v1 preserved. | Complete native verification, candidate/identity/Claim and projection stage composition remain missing Engram code. |
| I2 Reuse canonical Event/evidence/MODEL proposal admission; durable keys/receipts | IM reuses admitted exact signed sources and canonical MCAP evidence. Migration0034 adds v1/v2 journal identity without editing0031; shared permanent keys reject changed content. | MODEL NewClaim translation, canonical validator receipt and transaction composition are not implemented. Model binding is not Claim creation. |
| I3 Persist stages across failure; evidence before projection; gate COMPLETE | Pending/quarantine stage history, version-aware retry, source-byte verification and current authorization are tested. COMPLETE remains intentionally unreachable. | Recovery across native/identity/Claim/projection stages NOT_RUN because those stages remain unimplemented. |
| A1 Repeated import and restart produce one session/effect set | Durable journal reconnect, alias keys, exact/concurrent retries and wrong-version reads are locally tested. GT independently exercises general persistent-runtime restart. | Complete reviewed-import process restart and downstream effect uniqueness NOT_RUN. General E-01 restart does not replace this scenario. |
| A2 Changed bytes conflict; interrupted import resumes | IM tests shared v1/v2 key conflicts, source arrival, real MCAP pending/quarantine and current-scope rollback. | Complete downstream-stage failure/recovery acceptance NOT_RUN. |
| A3 Missing or changed evidence yields no Belief | Actual missing/corrupt MCAP paths fail closed; QV additionally proves UNKNOWN/CONTRADICT cannot commit fresh normalization prefixes even when the outer transaction commits. | Positive qualified Claim/projection path still absent; negative safety evidence is not full import acceptance. |

## E-04 — external identity mappings

| Original requirement | Implemented and tested at this revision | Partial / blocked / not run |
| --- | --- | --- |
| I1 Scoped candidate/anchor IDs map to once-allocated UUID, never labels | ID adds constrained external-identity storage and actual source-linked Segment normalization; canonical allocation/transaction prerequisites are tested. | No actual Homewalk external mapping owner or native-origin proof composition exists. A table and normalized evidence do not allocate a qualified observed identity. |
| I2 Reuse hypotheses/review/reversible merges for corrections | Forward0035 supports exact HUMAN reversal plus fresh corrected SAME on the original observed Entity; deferred integrity and immutable lineage are tested. | Actual Homewalk mapping/correction composition remains partial. CONFIRM_NEW correction is not enabled. |
| I3 Retain alternatives, reviewed mappings and source evidence; exclude private simulator IDs | Existing alternatives and new storage constraints are retained. Real MCAP normalization preserves exact selectors/source policy, aggregate ten-second deadline and 65,536-message work budget. | Actual reviewed mapping persistence and native-kind qualification are not complete. No simulator/private-ID scenario acceptance inferred from storage shape. |
| A1 Repeated session and second view resolve the same reviewed identity | Canonical exact/concurrent retries and normalized evidence reuse are tested prerequisites. | Full Homewalk mapping scenario NOT_RUN. |
| A2 Lookalike mugs stay separate or unresolved | Existing canonical ambiguity/visibility safeguards and conservative UNKNOWN qualification remain tested. | Captured lookalike and complete imported-identity scenario NOT_RUN. |
| A3 Reversal restores Claim lineage without rewriting evidence | Canonical HUMAN reversal/corrected-SAME transaction tests preserve original Claim and source bytes. | Homewalk mapping reversal and Claim reprojection composition NOT_RUN. |

## E-05 — source-bound validation and projection

| Original requirement | Implemented and tested at this revision | Partial / blocked / not run |
| --- | --- | --- |
| I1 Distinct signed HUMAN review references exact candidates/evidence | AD/QV retain complete original receipts and actual admitted review/teaching sources, candidate/batch/evidence correlation and all ten native-document ordinals under current policy. | An admitted native success assertion is not an executed/recomputed native verifier. Native and full lifecycle composition remain partial. |
| I2 Check scope/type/time/geometry/independent roots/identity ambiguity | QV now checks explicit retained clock/frame/quality artifacts, SERVICE measurement ownership, timestamps and deterministic numerical containment/support limits; actual selected MCAP bytes supply content/message roots. Three public savepoint tests prevent committed failed prefixes. | Numeric consistency is not empirical frame/clock/model/geometry qualification. Missing native/model/identity and teaching-correction owners remain UNKNOWN; complete validator receipts/lifecycle are absent. |
| I3 Hub reviewed-Claim lifecycle excludes model-only accepted Beliefs | Hub-owned source qualification report and final controller recheck are implemented; no direct client Belief or Authority write path added. | Reviewed Claim transitions, canonical validator receipt persistence and projection composition remain unimplemented. Reports confer no reusable permit. |
| A1 Teacher supports ownership/preference; pixels cannot establish ownership | Explicit signed HUMAN predicate teaching is now locally admitted and evaluated separately from identity review; source-bound tests preserve the pixels-only denial. | Qualified accepted ownership/preference Belief and complete teacher-correction path NOT_RUN. |
| A2 Five outputs from one frame retain one root | QV now derives and deduplicates real MCAP content/channel/message/time roots; repeated outputs/selections are not five independent observations. Count-boundary tests charge repeated work separately. | Empirical sensor independence and complete native/Claim/projection scenario NOT_RUN. |
| A3 No direct Homewalk Belief/Authority/PostgreSQL writes | Existing routes and new qualification owner use Hub-owned canonical transactions; local tests need no client DB/Authority endpoint. | Complete reviewed Homewalk flow remains NOT_RUN. |

## Remaining sequence and handoff

C-02's exact unreleased [Homewalk tuple](HOMEWALK_HANDOFF.json) now pins
descriptor13, 18 proto files and 58 consumer/configuration digests at this
implementation. C-02 joint Swift/native compatibility and C-03 actual profile
qualification remain open, not unapproved. Separate native reader/index/AR/
archive/tree development is outside this revision and GT's results.

Continue actual E-03 native stage composition, E-04 mappings and remaining E-05
validator/lifecycle work, connect preserved E-06/E-07 foundations, then E-08
freshness-aware compilation. E-08–E-17 campaign implementation/acceptance remains
outstanding. No meaningful whole-campaign completion percentage is inferred.
