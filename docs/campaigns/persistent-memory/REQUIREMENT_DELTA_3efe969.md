# Native receiving requirement delta at 3efe969

Implementation: `3efe9691bd0848f99db1f8853d0d029eab524277`, based on current
main `4ecbcf09a7fcc758219ac9ba968ae8186dda0d64`, preserving reviewed checkpoint
`5a6ad1c`. This continues the [previous delta](REQUIREMENT_DELTA_d757743.md)
and C-01's original 304-row [reconciliation](RECONCILIATION.md). The ten recovered
sources, their baseline hashes and all canonical task statuses remain unchanged.

The table uses the original task's three implementation requirements (I1–I3)
and three acceptance requirements (A1–A3), in their original order. “Tested”
means observed local execution at the revision in the linked evidence, not
complete task acceptance. Separate in-progress branches are not this revision.

## C-02 and C-03

| Requirement | Implemented / tested | Partial / blocked / not run |
| --- | --- | --- |
| C-02 I1 | Existing exact-wire source/import/review and operation contracts preserved; separate explicit HUMAN teaching-prior contract added. | Full runtime operation families remain partial. |
| C-02 I2 | HUMAN prior is explicit, finite and zero-valid; native MCAP selectors and original signed ordering remain exact. | Actual native reviewed mapping/Claim effects remain partial. |
| C-02 I3 | Descriptor14 and four-language generated bindings; 211 canonical consumer-manifest entries. | Homewalk must pin the delivered tuple and record its own consuming revision. |
| C-02 A1 | Independent Rust/Python positives and negatives, including new HUMAN and native AR consistency vectors. | Swift/native producer compatibility and joint test command NOT_RUN. |
| C-02 A2 | Closed HUMAN contract/resource bounds; permanent import-key conflicts and original registry precedence preserved. | Every runtime family is not yet exercised. |
| C-02 A3 | Optional native HTTP owner forwards exact retained v2 bytes; no JSON Event reconstruction. | Actual Homewalk bridge execution NOT_RUN. |
| C-03 I1 / A1 | Seven-predicate semantics and independent normal/observed location foundations preserved. | Source-qualified imported projection remains partial. |
| C-03 I2 | Ownership, HUMAN review, participant consent and physical Authority remain distinct. | Physical dispatch NOT_RUN and not enabled. |
| C-03 I3 / A2 / A3 | Existing closed local profiles, capability checks and exact hash identities preserved. | BLOCKED on absent measured scene/body/frame/clock/model/runtime/qualification inputs; full cache/dispatch integration partial. Approval is recorded, not missing. |

## E-02 through E-05

| Requirement | Implemented / tested local scope | Partial / blocked / not run |
| --- | --- | --- |
| E-02 I1 | Exact original five/nine-entry source registries preserved; separate HUMAN teaching contract does not widen either registry. | Actual HUMAN-prior admission is on a separate in-progress branch; Homewalk serializer/model activation NOT_RUN. |
| E-02 I2 | Scoped current controller and participant-consent checks now compose through an explicitly supplied native HTTP owner. | Startup and downstream evidence/memory/simulator capability composition partial. |
| E-02 I3 | Existing local-only profiles and no automatic actor/key/robot provisioning preserved. | Hardware deployment NOT_RUN. |
| E-02 A1 | Six actual HTTP PG cases exercise original verification, missing/tampered evidence, withdrawal, pre-body checks and revocation during body reading. | Whole producer/consumer transport acceptance NOT_RUN. |
| E-02 A2 | Existing MODEL/HUMAN/BRIDGE ceilings preserved; no new client mapping-effect ingress. | Actual producer/model execution NOT_RUN. |
| E-02 A3 | Header-only capabilities, pre-body authorization, redacted diagnostics and read deadline preserved. | Homewalk prompts/logs and universal end-to-end proof NOT_RUN. |
| E-03 I1 | Native owner is explicitly composable on the existing v2 HTTP route; old constructor is unchanged. | Binary startup and stages beyond REVIEW_PENDING remain partial. |
| E-03 I2 | Actual native whole-member MCAP catalog opens exact original signed selector and raw object; final effects-transaction policy/visibility rechecks added. | Canonical mapping/Claim/validator/projection composition remains partial. |
| E-03 I3 | Native missing-catalog EVIDENCE_PENDING is retained and resumes the same import ID; missing/corrupt originals and current consent remain fail closed. | COMPLETE remains unreachable; downstream recovery NOT_RUN. |
| E-03 A1 | HTTP/native MCAP exact retry and reopen pass author PG tests; original DOCUMENT regression remains passing. | One complete mapping/Claim/projection effect set across restart NOT_RUN. |
| E-03 A2 | Fourteen MCAP PG cases include changed raw bytes, unavailable catalog/file, selector axes, current scope/privacy/policy and withdrawal races. | Interruption through unimplemented downstream stages NOT_RUN. |
| E-03 A3 | Extra catalog bytes charged before I/O; missing/mismatched evidence does not create a Belief. | A positive qualified Claim/projection path remains absent; denial alone is not acceptance. |
| E-04 I1 | Pure native AR binding verifies actual generic package entry, parent, session, privacy and selected native anchor/kind. | Durable native declaration/candidate mapping owner is on a separate in-progress branch. |
| E-04 I2 | Existing canonical hypotheses/reviews/reversible merge and correction prerequisites preserved. | Homewalk mapping/correction composition partial. |
| E-04 I3 | AR binding retains BODY/UNKNOWN meaning; it cannot manufacture an OBJECT or grant permission. | Actual signed mapping-effect Event and once-allocated native mapping effects remain missing at this revision. |
| E-04 A1 | Existing canonical exact/concurrent retries and normalized evidence reuse remain prerequisites. | Full repeated-session/second-view native identity scenario NOT_RUN. |
| E-04 A2 | Nineteen independently rebuilt AR/package vectors test wrong parent/session/anchor/kind and privacy failures. | Actual imported lookalike mapping scenario NOT_RUN. |
| E-04 A3 | Existing canonical reversal lineage and original evidence preservation unchanged. | Native mapping reversal plus Claim reprojection NOT_RUN. |
| E-05 I1 | Separate HUMAN source-prior payload does not borrow MODEL confidence; original HUMAN review/teaching distinction preserved. | Actual HUMAN-prior admission and source-qualified lifecycle remain partial. |
| E-05 I2 | Original conservative source-bound numerical/root/identity checks retained; local unqualified inputs remain UNKNOWN. | Empirical qualification unavailable; immutable profile hashes and approvals do not supply it. |
| E-05 I3 | No client Belief/Authority writes added; native import still stops before canonical Claim/projection effects. | Qualified persistence/projection remains missing. Generic projector downgrade guard is separate in-progress work, not present here. |
| E-05 A1 | Explicit zero confidence is preserved and pixels-only ownership remains unsupported. | Positive accepted ownership/preference and teaching-correction lifecycle NOT_RUN. |
| E-05 A2 | Selected native MCAP selectors remain exact; repeated reads are charged and content/message roots retain existing deduplication. | Empirical independence and full imported Claim/projection scenario NOT_RUN. |
| E-05 A3 | New optional HTTP path uses the Hub owner; no direct Homewalk PostgreSQL/Belief endpoint introduced. | Complete reviewed Homewalk flow NOT_RUN. |

## Evidence and remaining dependency order

The [joined report](../../task-reports/E-03-native-joined.md) contains author
archives, both independent review axes and the original failed fixed gate.
The earlier a82b3f6 full gate failed at a test-harness startup race, despite
passing formatting/lint/persistence; it is not a full-gate pass. The corrective
TCP-readiness regression has a genuine RED/GREEN and an actual narrow PG pass.
The [fixed 3efe969 delivery receipt](evidence/3efe969.json) now records all four
requested gates PASS on unchanged clean HEAD: formatting, lint, full tests
(162 distinct actual PostgreSQL cases) and seven explicit persistence tests.
Its [delivery report](../../task-reports/E-03-native-gate-3efe969.md) reconciles
the exact skipped-test inventory. This tests the prerequisites above, not the
unimplemented or external acceptance requirements.

E-06/E-07 foundations are preserved, not rewritten or accepted through these
prerequisites. Continue HUMAN admission and staged reviewed import, actual
external mappings, source-bound qualification/Claims and guarded projection;
then connect world/history/explanation reads and freshness-aware E-08 compilation.
E-08 must retain unknown/stale search hints, source IDs, privacy/applicability,
explicit USE/INSPECT/ASK/ABSTAIN and real token/item budgets. It cannot treat
retrieval as Authority. Later episode/procedure/simulator/lifecycle work remains.

Homewalk, Swift, current native execution, actual models/geometry/robot runtime,
physical deployment and cross-repository acceptance are NOT_RUN here. No
campaign completion percentage or completion date is inferred from this slice.
