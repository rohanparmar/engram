# M0-002: bound validation resource accumulation

## 2026-09-15: draft merge preparation

The hosted successor at `c3a9a8e6` is terminal, not running. Its quality job
refused two retained review files because their original bytes end with an
extra blank line. The root job reached Rust linking and failed; its immediate
storage report showed a full filesystem with 23 MiB free. This does not by
itself prove the cause of the linker signal. The successful language matrix,
database, protobuf and golden jobs do not replace either failed required gate.

The two original Standards records now use deterministic gzip/base64 storage.
The review index retains each original path, size and SHA-256 and additionally
binds the stored representation. Both decoded records are byte-identical to
the original `c3a9a8e6` files, including their trailing blank lines. No whitespace
rule, scanner limit or source record is relaxed. To read either record:

```python
import base64
import gzip
from pathlib import Path

packet = Path("docs/task-reports/evidence/m0-002-validation-resources-reviews-20260912")
record = packet / "PREPARATION_STANDARDS.md.gz.base64.txt"
print(gzip.decompress(base64.b64decode(record.read_bytes())).decode(), end="")
```

Local signed squash `a8369c6e` preserves the exact original candidate tree and
uses a compliant task subject. Its original PR history remains available at
`c3a9a8e6`. This local preparation is not a remote merge. The required security
workflow was restored to active on 2026-09-15 after the documented August pause;
the latest hosted jobs cannot start because of the account billing/spending
restriction. Complete merged-source validation and required hosted/security
acceptance remain open. The source-specific records below remain historical.

## Read first: local validation checkpoint

All three focused runtime cases passed on clean, unchanged signed source
`1b66e0c4cb1dadf1b90bf1447e88c6be7ec44531`. Ordinary site-ledger cleanup and both
projection invocations left their exact created container and anonymous volume
absent through normal cleanup, with no manual removal. The external observer
pins the local Docker endpoint, adds an ownership label and forbids image
acquisition; it revalidates identity and substitutes the immutable container ID
for the owned name at removal. These disclosed observer changes do not change
the test assertions.

| Actual selector | Result | Runner duration |
|---|---|---|
| `local_candidate_batch_commits_event_and_outbox_once_and_replays_as_duplicate` | 1 passed, 0 failed, 0 ignored | 12.498603 s |
| `homewalk_generic_supports_cannot_project_without_source_qualification` | 1 passed, 0 failed, 0 ignored | 9.422130 s |
| `generic_correction_cannot_launder_homewalk_origin_across_keys` | 1 passed, 0 failed, 0 ignored | 6.935460 s |

The projection pair used one optimized phase. Its logs contain three compilation
markers in the first invocation and none in the second. These durations include
fixture and observer work; they are not a benchmark or measured disk savings.
The whole modified 35-case launcher has not yet run with real children. Its
cheap witness checks and these two actual child cases remain separate evidence.

Preparation formatter 94 passed unchanged in 4.269461 seconds before the signed
commit; full local lint 95 passed on unchanged `1b66e0c` in 52.103594 seconds.
The lint log SHA256 is
`2bfb5ed4fdc6374598807566870638b448ba8c3649456c1051e8fdc86a4956c6`.
Earlier preparation wording below records the preceding checkpoint, not a
contradictory current result.

The [portable storage index](evidence/m0-002-validation-resources-20260912.storage.json)
names two ordered parts reconstructing the original 6,047,953-byte gzip archive,
SHA256 `d7b27c41e347a1a8823e37821f1fdddb3ed365d522b9457d6bb9e50266bfbfbd`.
All 634 regular members passed exact readback; all 632 input text members passed
the canonical high-confidence secret rules. The two remaining members are the
generated scan result and index. This is not supply-chain acceptance. Original
failed attempts, observer corrections, source bodies, actual runtime commands,
Docker receipts, prior hosted failure and successful companion control are
retained without rewriting their outcomes. Four-MiB storage parts respect the
existing per-file scan limit; no scanner rule or threshold changes.

Independent [Standards](evidence/m0-002-validation-resources-reviews-20260912/PREPARATION_STANDARDS.md.gz.base64.txt)
and [Spec](evidence/m0-002-validation-resources-reviews-20260912/SPEC_REVIEW.md.txt)
reviews report zero new findings in this slice. Their exact records and source
bindings are retained in the [review index](evidence/m0-002-validation-resources-reviews-20260912/INDEX.json).
They do not close inherited branch findings or certify the later packaging.

The next complete `just test` is delegated to the normal hosted root workflow;
no duplicate local full suite or separate persistence run is claimed for this
maintenance successor. Full hosted/security acceptance remains required before
merge, and the migration sibling's volume release has no separate observer run.

## Scope and observed failure

This bounded CI/test-harness follow-up implements M0-002's deterministic-build
objective over `0f8471cf1f29d28bb786c443c4090edd32366074`. M0-002 and its M0-001
dependency remain DONE; no other task or release is promoted. The source of
truth is the exact task graph, `docs/versioning.md`, and
`config/version-metadata.toml`. Public contracts, production storage, toolchain
pins, build profiles, migrations and acceptance assertions are unchanged.

The [preceding root run](https://github.com/rohanparmar/engram/actions/runs/34691209284)
passed all 367 selected site-ledger cases and 35 projection scenarios, then
failed while linking `engram-query-plan-demo`: the linker reported signal 7
(Bus error). Terminal disk usage was 100%, with 6.8M available; the log does not
prove that storage caused the signal. The exact same source tree passed the
[separate conformance workflow](https://github.com/rohanparmar/engram/actions/runs/34691209242),
including the integration test that launches the normal query-plan binary.
Repeating an isolated binary build would duplicate that successful control.

The projection phase emitted 38 version-crate compilation markers. These are
observed log markers, not counts of unique artifacts or measured storage cost.
An earlier real site-ledger observer also retained an anonymous volume after
ordinary container cleanup: subsequent removal of that exact unused volume
succeeded. That is direct evidence of the sibling cleanup omission, not a
measurement of its bytes or total hosted leakage.

## Implementation

- `tests/homewalk_demo/projection_guard_suite.sh` prepares the existing
  build-identity helper once and wraps each whole unchanged child harness. All
  35 selectors, historical seeds and Inspector-build branches remain intact.
  Initially clean source without explicit overrides receives one phase-local
  identity; exact source checks run before and after every child. Dirty source
  and explicit overrides retain the existing passthrough behavior. Temporary
  phase state is removed on normal EXIT, preserving an existing failure status.
- `tests/site-ledger/build_identity.py` maps a directly signal-terminated
  child's negative Python return code to the shell's `128 + signal` status.
  This is not a signal-forwarding implementation.
- Ordinary cleanup in `tests/site-ledger/postgres.sh` and
  `tests/database_migrations.sh` now requests removal of the container's
  anonymous volumes. The dedicated named-volume restart ownership path is
  unchanged. There is no global prune or cleanup of unrelated old resources.
- `scripts/test.sh` adds read-only GitHub Actions disk, inode, target/cache and
  Docker storage observations at four existing phase boundaries. Observation
  failures do not change the actual test result; test order is unchanged.
- `tests/pg_build_identity.py` adds launcher, source-change, explicit-override
  and signal-status coverage. The canonical Homewalk manifest is regenerated
  by its existing generator: the same 416 paths, with five affected hashes.

The public version build retains its dynamic Git sentinel whenever overrides
do not completely own identity. The optimization's scope is only this verified
test phase, not a relaxation of version provenance or event clocks.

## Focused preparation evidence

Original command logs and source snapshots are retained under
`/tmp/engram-hosted-disk-20260912/implementation/`:

- 84/85: the actual matrix launcher first failed to pass child identity, then
  passed after wrapping the children. Its external command witness does not
  execute PostgreSQL or Cargo.
- 86/87: a child terminating itself with SIGTERM first returned 241, then the
  corrected CLI returned 143.
- 88: all 11 helper/launcher tests passed. Existing exact byte, mode, path,
  symlink, Git-redirection and dirty-source checks remain present.
- 89: `just fmt` passed, formatting only `tests/pg_build_identity.py`.
- 90: syntax check passed for `scripts/test.sh`; extra positional filenames
  did not make Bash check those other scripts. 93 subsequently checked all four
  changed shell scripts separately and passed.
- 91/92: canonical manifest generation and unchanged verification passed for
  all 416 entries.

These are source-bound preparation results. Actual ordinary-volume cleanup and
two successive projection cases are pending on the signed clean candidate.
The migrations cleanup omission is source-verified; no separate runtime
reproduction is claimed. Final lint, independent reviews and the next full
hosted root gate are also pending.

## Remaining acceptance

Retain the exact runtime, review and hosted results separately from the failed
predecessor. A narrow pass cannot establish a whole-root resource fix. The
required security-supply-chain workflow remains disabled and blocks merge.
Native parity, real Homewalk capture, physical effects and whole-product
completion remain outside this maintenance result.
