# Memory and dependency integration candidate

Status: reviewed slices composed; complete combined gates pending. This is a
stacked candidate above `0d88f9baf5f39c919b38bbeb4a83da153f09f910`, not a
main release, E-07 completion or native architecture acceptance.

## Result and fixed inputs

The next integration joins atomic canonical world-memory comparisons with the
reviewed Cryptography and UUID updates. The comparison reads both exact record
cuts in one snapshot, preserves whole-request failure and bounds duplicate key
allocation after validation. Dependency updates preserve explicit pins and
reconcile their complete Python, root Cargo and separate fuzz lock graphs.

| Slice | Reviewed delivery | Focused evidence |
|---|---|---|
| Cryptography 50.0.1, PR190 | `7c6be164272c1f60899910bff484b949bbbad334` | 136 Python tests, backend and exact golden evidence; both independent source reviews clear |
| Atomic world diff, PR191 | `e42849e3fda4c971b8d664786caec0b8544d68f7` | Five distinct new tests including real concurrent writer and failure cases; final constructor repeat and Clippy; both final reviews clear |
| UUID 1.26.0, PR192 | `6fd7a2a580ed24e5deff80e9e5987fd9454cd4ff` | 50 Rust tests, four direct CLI refusals and separate fuzz compilation; both source reviews clear |

Source composition is `e4e74ce5ddb333b06fb514e64540346f5f8d251b`. Signed merge
commits are `146baa2`, `b3b6b58` and `e4e74ce`. All three manual conflicts were
only the engineering ledger. Each resolution proves both sides retain the
common-ancestor prefix and preserves our complete content plus the exact incoming
suffix. No historical entry or prior specification is overwritten.

All 24 changed non-documentation paths outside the shared C-02 manifest are
byte-identical to their reviewed inputs: three Cryptography, ten world-reader
and eleven UUID paths. Canonical generation verifies all 333 manifest members,
including both new world-reader test modules. Regeneration introduced no further
diff; default suites retain all three PostgreSQL comparisons and the signed
Homewalk qualification-refusal case. No generated binding or machine contract
semantics changed through conflict resolution.

## Evidence and verification limits

The [composition archive](../campaigns/native-runtime/evidence/memory-dependencies-integration-20260910.tar.gz)
and [member manifest](../campaigns/native-runtime/evidence/memory-dependencies-integration-20260910.manifest.json)
retain exact ledger resolutions, source equivalence, Cryptography independent
reviews and coordinator checks of both subsequent deliveries. Each safe regular
archive member matches the original receipt bytes. Slice runtime evidence remains
in its original additive report and archive:

- [Cryptography report](M0-011-cryptography-50-0-1-20260910.md).
- [Atomic world-read report](E-07-atomic-world-diff-20260910.md).
- [UUID report](M0-011-uuid-1-26-0-20260910.md).

These existing results are not relabeled as new combined executions. Preserved
failures include the world-read test scheduling policy rejected by its guard,
the corrected test-length lint diagnostic and UUID's missing-image startup;
the corrected runs and source identities are separately recorded.

Required combined `just fmt`, `just lint`, `just test` and persistence checks
remain pending on this candidate. The earlier integration is still being tested
on its separate frozen source. No duplicate full suite is started solely to
recheck documentation or archival composition. This candidate remains draft
until its exact combined gates and independent composition review are complete.

Repository-aware documentation links and the strict MkDocs build passed using
the existing installed documentation environment. These are narrow composition
checks, not the pending frozen-environment combined gates.

## Remaining product boundaries

World-memory current-access consumption, complete qualified source observation
provenance, E05-to-E06 qualification, public C-02/C-03 acceptance and the full
E-07 product experience remain open. An atomic snapshot is not current consent
or permission for later evidence access or dispatch. Native architecture
approval remains pending; publishing the existing draft RFC does not accept it.
Homewalk on the other laptop, live models, physics and device qualification
remain outside these local receipts. No policy, retention rule, Authority,
model promotion or physical action is activated.
