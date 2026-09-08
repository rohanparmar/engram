# E-03: corrected runtime fixed-gate continuation

Implementation: `2fe78406c4919ffa3315a21c9d011e1db3604010`.
Status: fixed integrated full gate FAILED; no campaign acceptance or main promotion.

The original runtime [two-axis review](E-03-runtime-reviews-8fa633a.md) applies
to `8488338` through `8fa633a`. Its no-hard-breach/no-Spec-finding conclusions
do not replace runtime tests: the original full gate failed on the missing
generated 0037 schema snapshot. The [integration report](E-03-reviewed-runtime.md)
retains that failure and the subsequent security-fixture REDs. Independent
followup [Standards and Spec reviews](E-03-runtime-reviews-2fe7840.md) cover the
exact `8fa633a...2fe7840` correction separately: zero findings on both axes,
including supplemental snapshot/fixture execution-context verification.

## Exact correction and narrow evidence

- `27035c6`: mechanically generate `db/schema.sql` through the existing
  migration/snapshot owner. The snapshot adds 584 lines and removes none;
  SHA-256 `9746b0854dc16f247aa584ba65d576dfb0bb946fb01a7975fb5199d097b7675c`.
- `9c1639b` (signed author `95cf190`): add 17 scoped app transaction/setup lines
  around two existing positive security fixtures. No original fixture value,
  assertion, expected SQLSTATE or production/migration line is removed/changed.
- `2fe7840`: regenerate the two changed consumer hashes and record the exact
  boundary. The union still has 260 file identities.

The complete narrow database-migration harness passes on the author fixture
integration with the exact regenerated snapshot. It exercises snapshot restore,
security-catalog equality, original SQL adversarial tests, migration history and
checksum hostility, concurrent bootstrap/migrator serialization, failure atomicity
and all existing replay-manifest probes. That development run is not a clean
combined full-gate pass. Root independently verifies the exact snapshot, unchanged
0037, unchanged runtime/protocol/generated sources, ten original source hashes,
canonical statuses and the 17 setup-only fixture additions.

| Retained development archive under `docs/campaigns/persistent-memory/evidence/` | Bytes | SHA-256 |
| --- | ---: | --- |
| `runtime-schema-fixtures-95cf190-development.tar.gz` | 52133 | `f56a2134f190d65fb6cdae30ef407530541408b1979c620a796864f4119591f2` |
| `runtime-snapshot-fix-development.tar.gz` | 30963 | `8a4501ee364fcaa3394dd6b60cb7858c847d106a878c6f454698305d9f722d62` |

Both extraction-verified archives retain six actual attempts each, including the
original failures, exact output hashes, runner inputs and dirty diffs. Author
format attempt 05 failed because clang-format was absent from its initial PATH;
06 is the actual pinned-tooling pass. No skipped check is relabeled as passed.

## Fixed rerun

All four required commands were run in the unchanged detached checkout
`/tmp/engram-runtime-fixed-rerun.z7y1Ng/checkout`: `just fmt`, `just lint`,
`just memory-demo-persistence-test` and `just test`. Each command records exact
argv/environment, before/after HEAD and status, elapsed time, full output bytes
and SHA-256 outside the checkout. Formatting, lint and seven explicit persistence
tests passed; the full test gate failed in two existing process-runtime
cancellation tests. This document is not a successful full-gate receipt.
The completed command outputs are:

| Command | Exit | Seconds | Output bytes | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `just fmt` | 0 | 5.458 | 2031 | `175bf1fc23ae28e2cfb5e6b2904bef6327dc8757a168b58090423fb4bec2b7ed` |
| `just lint` | 0 | 319.301 | 26860 | `05403e9323b93bdf52f6f1722d81cc3004d9d69c926452927fa9a5397f488d1b` |
| `just memory-demo-persistence-test` | 0 | 87.803 | 202 | `116eb8143506fbadfc8442924d4399c3471686345c1f071456d176057a84b68a` |
| `just test` | 101 | 43748.133 | 679358 | `3be0055edaf679681f8e7093908d649292220f7fe46765b6f17ea5ea75c56e3a` |

Homewalk/Swift, Homewalk native executable, device, model/scene qualification, physical
dispatch and cross-repository acceptance remain NOT_RUN. Actual source-bound
PROPOSED Claims, complete SAME/reversal, qualified validation/projection,
COMPLETE and freshness-aware compilation remain separate continuation work.

## Retained failure and exact diagnostic scope

[Failed fixed-gate archive](../campaigns/persistent-memory/evidence/2fe7840-failed-fixed-gates.tar.gz):
88,352 bytes, SHA-256
`8cb9dc309a648e2837a8a27070c9e3ab34fee294261358a6a7646ffd0816869b`.
All31 extracted files were byte-verified; eight original receipts, complete
outputs, exact source/environment identities, source preservation, the host
clock-gap note and diagnostic runner are retained without rewriting failures.
The success-only sealer and proposed handoff generation were not executed.

The full log proves all192 individually named PostgreSQL cases and all21
fresh projection-guard scenarios (23 Rust executions including two historical
seeds) passed. It also passes100 Homewalk Python cases,260 generated manifest
identities and155 JavaScript tests. Within subsequent ordinary workspace tests,
`process_runtime` reports26 passed and two failed at line534:

- `cancellation_wins_a_delayed_completion_without_a_second_terminal_path`
- `cancellation_winning_a_nonempty_report_preserves_partial_evidence_across_restart`

Both failures say `journal did not reach lifecycle cursor 1`. Remaining
ordinary workspace targets, completion of four-language runtime conformance
and property smoke/report verification were not reached. One ordinary optional
persistence skip is covered by the separate seven-test persistence command;
`pinned_original_example_allows_same_byte_input_path_collision` remains ignored
and NOT_RUN. No later-stage skip is relabeled PASS. The previously known same
failure is independently documented in [M0-009](M0-009.md), not introduced by
this campaign diff.

The elapsed full-gate time includes an observed UTC gap from03:16 to13:21;
its cause was not established and it is not a continuous execution benchmark.
No process, cache, image tag, assertion or fixed source was changed during the
full gate. Subsequent diagnostics preserve their exact distinction:

| Receipt | Observation | Output bytes | SHA-256 |
| --- | --- | ---: | --- |
| 06-process-runtime-repro.json | Narrow Cargo build/rerun, two named tests pass | 1166 | `998c5da3fd6801e5ebafb0ce86d95c124625425a9d96c1f862d54a5fded4173b` |
| 07-process-runtime-original-binary.json | Original test binary, all28 pass | 2166 | `f75ab176c2a40a6ceb10d48f7fd8429362d395c0f0dd216338fd90107d52db68` |
| 08-process-runtime-contention.json | Five sequential and twenty four-way-concurrent binary runs:700 tests pass | 55639 | `ec15ac33041a99eb1bcc1e0a26462356adc234a89d4e645a918acc3555bb176f` |

Receipt06 rebuilds the fixture executable from unchanged2fe source;07/08
retain the original test binary but use that current source-matched fixture,
not a preserved05 executable. Warm reruns do not prove a cold-start cause,
resolve the intermittent failure, or replace a clean full gate. Diagnosis
continues; existing lifecycle and cancellation assertions stay intact. The
Homewalk consumer lock remains at the previously verified3efe969 revision.
