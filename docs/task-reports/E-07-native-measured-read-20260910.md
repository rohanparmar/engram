# Inspector native measurement explanations

Status: bounded implementation and local aggregate validation complete; delivery under review. Full E-07 and device acceptance remain pending.

[Verified 215-member evidence archive](../campaigns/persistent-memory/evidence/e07-native-measured-read-20260910/FINAL-measured-read-evidence-v2.tar.gz) and [member manifest](../campaigns/persistent-memory/evidence/e07-native-measured-read-20260910/FINAL-measured-read-evidence-v2.manifest.json).

## Final source validation and remaining acceptance

The final executable source is signed commit `cf01b9755bfec1d67e4def7482a2935a79e02b38`. Formatting and the 341-entry generated manifest were verified before that freeze. `just lint` passed in 55.65 seconds. The full `just test` command ran for 2059.82 seconds and **failed** at its final property-report validation. All preceding top-level checks completed successfully under the existing fail-fast script, including the nine registered native measurement cases and cross-language golden-event conformance.

The isolated reproduction established that the shared-cache property executable embedded the previous worktree's `CARGO_MANIFEST_DIR`, writing reports there while validation correctly expected the current worktree. Only the property package's build cache was cleared. A mistyped recipe invocation failed before running tests and is preserved separately. The actual `just property-test` rebuilt the package and passed; a second narrow run recorded complete before/after source identity, environment, script hashes, and recovered report hashes on the same clean commit. Both independent recovery reviews support combining the successful full-run prefix with this corrected final step. This is **recovered aggregate test coverage**, not a passing single `just test` invocation. No product source was changed to obtain recovery, and no report was copied into place to bypass validation.

`just memory-demo-persistence-test` separately passed all seven tests in 92.106 seconds (92.33 seconds runner), on unchanged clean source. The runtime evidence remains synthetic/local. Full E-07, public observation DTO/lineage semantics, canonical native Claim/Belief qualification, Homewalk device acceptance and native architecture approval remain pending. The missing other laptop does not waive those gates.

The historical sections below describe their original checkpoints; subsequent completion of local delivery checks does not retroactively change their recorded failures or acceptance limits.

## Historical implementation checkpoints


Status: real consuming explanation/coordinate tracers GREEN; bounded slice incomplete. Base f27579d1d3f0ac7b22aa161f4fbe00f8f95e27a6. No commit/merge/full E05/E07 or public/native qualification acceptance.

The trusted Inspector owner optionally installs the existing MeasurementProfile. Its MemoryRead transaction composes retained native import IDs with existing ReviewQualification results after reopening previously normalized evidence. Numeric evaluation uses the database clock; candidate world/record selectors cannot supply evaluated_at or configuration. All output stays buffered until final source/controller/consent checks succeed. Existing Import/Review roles, generic native qualification refusal and preparation-before-consent-lock ordering remain unchanged. No read path normalizes or writes canonical truth.

## Observed evidence

External receipts: /tmp/engram-e07-native-measured-read-20260910. Command: `./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh inspector::world_tests::native::measured::inspector_world_native_measurement_explanation_uses_retained_source_and_current_consent`.

- 04-first-tracer: actual semantic RED, zero explanations versus one, after genuine signed SERVICE/native/MCAP setup succeeded.
- 05-first-green: compiled and returned explanation; test expected wrong raw request hash. Canonical V2 domain separation preserved; incorrect test expectation and failed receipt retained.
- 06-domain-expectation:1 test passed in2.04seconds,9.094795875seconds runner; unchanged06 source snapshot. Log SHA256 `7cedf17295cc549130067a8f8bab44a693d93544be32578089227b899e189f08`.

Passed assertions cover exact import/request/source binding and MCAP message root, actual database-time bounds, GeometryContained while native/model UNKNOWN remains, missing canonical Belief, no canonical/import writes (permitted consent-read audit excluded), and whole-read denial after actual consent withdrawal. These are synthetic local PG results. The test-only retained numerical profile uses1e18ns age to allow immutable2023 fixture messages at current DB time; no production profile or empirical freshness threshold changed.

## Outstanding work

Exact signed measurement Event/actor, candidate/source selectors, measured timestamp, artifact references and optional uncertainty are now exposed through existing ReviewQualification. Actual None uncertainty remains None with ClockInputUnavailable and overall UNKNOWN. Wrong installed SERVICE/profile and unselected-message timestamp controls pass. Actual signed candidate-hash/source-selector substitutions refuse the whole read, and genuinely missing normalization remains missing with UNKNOWN and no dependency roots. These controls pass with unchanged canonical/import inventories. The actual during-read consent interleaving now passes: a withdrawal observed waiting on the measured read commits after that read, and the next read denies. Standards found zero source defects on freeze 13; Spec identified this interleaving coverage gap, then accepted the observed freeze 19 resolution with the isolated single-test database limitation. Final affected/full gates, canonical manifest regeneration, formatting/lint/test/persistence and durable signed delivery remain pending. The ledger records this bounded pending-delivery checkpoint. No public DTO, independent-root digest recipe, qualified native Claim/Belief or physical/runtime activation is introduced.

## Subsequent focused evidence

07 observed semantic missing-coordinate RED.08 coordinates passed1 real PG test in2.13s/16.133662541s runner; source unchanged.09 service/profile/time passed4 focused real PG cases in19.015201833s runner, with unchanged09 source; log SHA256 `27716df8fb8c03fa3c5ff57c474d4615ecae7ec9ab9cbf69d282ee21bdc18048`. These are additive observed results, not final-source full-gate acceptance.


10 binding-negatives passed 2 actual PG cases in 13.82268675 s runner; unchanged source, log SHA256 `b856562cdc9decf0e2301d4e1f0c0b5ef85576d8f55ce8493e110e21e94826c6`. 11 missing-normalization stopped before runtime at a missing shell case-arm continuation; the failed receipt is retained. 12 corrected only that registration and passed 1 PG case in 2.01 s / 9.426092709 s runner; unchanged source, log SHA256 `ad12e5fa229e72b111f350ed5a80acf0f74ffdf3fffd50523f875871e5e424d2`. The absent normalization setup skips the Import normalization writer, explicitly verifies zero existing normalized rows, then confirms source/derivation-unavailable UNKNOWN, no roots and no repaired rows. Existing corruption handling remains distinct and unchanged; no new corruption-matrix claim is made.


## Independent review and consent serialization

The original freeze 13 Standards review and Spec P2 acceptance-coverage finding remain verbatim in external `STANDARDS_REVIEW.md` and `SPEC_REVIEW.md`. The finding was missing actual during-call evidence, not a demonstrated production defect. Source bodies and exact hashes preserve both reviewed and tested checkpoints.

18 failed compilation because the new test omitted its `InspectorWorldView` import; the failed source and receipt remain retained. 19 corrected the test import and added a canonical inventory around the interleaving. One actual PostgreSQL case passed in 2.14 s / 10.570495166 s runner on unchanged source; log SHA256 `c73a0bb6fe70910eee3b42fcbedff121ffa53f201343b4b6271ef362808375a5`. No production behavior changed for this test.

The tracer holds the existing evidence-reopen advisory key after normalization setup. It observes the measured reader blocked by the gate PID, then an active waiter blocked by that exact reader PID while the actual withdrawal task is unfinished. Attribution of that waiter relies on the isolated disposable single-test database and its sole concurrent withdrawal writer; the query does not independently tag a withdrawal PID. Both tasks remain pending before release. Gate cleanup and task joins precede assertions. Release yields the exact measured explanation, then a committed withdrawal and denied subsequent read. The inventory permits only the actual withdrawal owner's four consent append tables, plus the shared permitted consent-read audit exclusion; signed withdrawal source admission occurs before that inventory. All other canonical/import tables remain identical. This demonstrates valid read-before-withdrawal serialization, not a claim that blocked withdrawal committed before read authorization.

The new test is registered in the actual default PostgreSQL suite and added to the canonical manifest generator's additive source list. Generator execution and final gate receipts remain pending. Environment preparation receipts 15–17 concern local tools only; they are not correctness tests, build-script approval or source-policy changes. The temporary package-manager workspace suffix was restored by root, with its separate receipt retained.
