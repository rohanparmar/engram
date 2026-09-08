# E-03: corrected runtime fixed-gate continuation

Implementation: `2fe78406c4919ffa3315a21c9d011e1db3604010`.
Status: fixed integrated gates running; not campaign acceptance or main promotion.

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

All four required commands are being rerun in the unchanged detached checkout
`/tmp/engram-runtime-fixed-rerun.z7y1Ng/checkout`: `just fmt`, `just lint`,
`just memory-demo-persistence-test` and `just test`. Each command records exact
argv/environment, before/after HEAD and status, elapsed time, full output bytes
and SHA-256 outside the checkout. Formatting, lint and seven explicit persistence
tests have passed; full tests remain running. This document is not a successful
full-gate receipt. The completed command outputs are:

| Command | Exit | Seconds | Output bytes | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `just fmt` | 0 | 5.458 | 2031 | `175bf1fc23ae28e2cfb5e6b2904bef6327dc8757a168b58090423fb4bec2b7ed` |
| `just lint` | 0 | 319.301 | 26860 | `05403e9323b93bdf52f6f1722d81cc3004d9d69c926452927fa9a5397f488d1b` |
| `just memory-demo-persistence-test` | 0 | 87.803 | 202 | `116eb8143506fbadfc8442924d4399c3471686345c1f071456d176057a84b68a` |

Homewalk/Swift, native executable, device, model/scene qualification, physical
dispatch and cross-repository acceptance remain NOT_RUN. Actual source-bound
PROPOSED Claims, complete SAME/reversal, qualified validation/projection,
COMPLETE and freshness-aware compilation remain separate continuation work.
