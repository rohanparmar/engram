# Mission test resource cleanup

This bounded SW-35 follow-up starts at merged main
`e4c53310a19cef9275d8dad0fb0807226c265f44`. It corrects the P3 identified by the
first integration Standards review: mission database setup ran outside the
runner's cleanup scope, so a readiness, migration or login failure could leave
the test's Docker container and anonymous database volume behind.

The public reproduction runs `tests/swarm/mission/run.py` against the existing
local image `sha256:271d7aa0284676f458e187e8cc4cc5d27b550762d4104b661b655a0239d86563`,
with `--pull=never`. An authored Docker forwarding fixture appends `SELECT 1 / 0`
to the actual PostgreSQL setup statement. The original runner failed and left
its container and volume present. The regression's independent teardown checked
the ownership label and removed that exact test resource; its absence is retained.

`setup()` now owns cleanup until it successfully returns its receipt. The runner
then owns cleanup through its ownership check, environment preparation and test
commands. Both paths use one helper that checks the freshly created ownership
label and removes the inspected immutable container ID with its volumes. A failed
start's absent container is accepted only after a successful Docker listing
confirms absence. Supplied database receipts remain caller-owned, including when
the subsequent environment write fails. Cleanup failure remains visible; this
does not promise cleanup after uncatchable process termination or daemon loss.

Observed validation on 2026-09-17:

- Actual SQL-failure red: leaked owned container and volume, 2.307 s. Green: both
  absent, 2.038 s.
- Final three-case CLI suite: PASS, 3.215 s (3.125 s test time). It covers SQL
  setup failure, an actual failed container start after partial creation, and a
  valid borrowed receipt whose later filesystem write fails without deleting its
  container or volume. Preliminary rejected-receipt evidence is also retained.
- Normal mission runner: PASS, 43.546 s. Three reducer tests, one public payload
  test and two PostgreSQL/process tests passed; its cleanup completed and the
  container is absent.
- Scoped Ruff checks PASS. Root `just fmt` PASS, 6.248 s; root `just lint` PASS,
  113.769 s. A later test-only line-wrap failure and correction are retained;
  the final scoped formatter and lint checks pass.
- All ten failure-fixture containers and associated volumes were independently
  checked absent after test teardown. No shared database or writable Cargo
  target was used.

Exact commands, terminal outputs, earlier failures, baseline/final source bytes,
source hashes and cleanup observations are in the
[evidence archive](https://github.com/rohanparmar/engram/blob/58bfcdeef911a96d818108c2fb83c201a62eb2c3/tests/swarm/mission/evidence/setup-cleanup-20260917.tar.gz)
and its
[manifest](https://github.com/rohanparmar/engram/blob/58bfcdeef911a96d818108c2fb83c201a62eb2c3/tests/swarm/mission/evidence/setup-cleanup-20260917.manifest.json).
These are original synthetic local qualification fixtures, not production robot
data or LIVE acceptance. No dependency, canonical contract, migration, protected
catalog or policy changed. Full root `just test` is coordinator-owned while its
unrelated main-version assertion is reconciled; it was not rerun in this lane.
Independent review and combined acceptance remain separate from this checkpoint.

## Independent review follow-up

Spec review of `58bfcdee` closed the production finding but identified the same
partial-start gap in the borrowed-resource test fixture's own setup. A new outer
CLI regression uses the existing fault injector to make that fixture's actual
Docker start fail after container/volume allocation. The red failed in 0.615 s
with both resources present; the outer test's ownership-checked teardown removed
them. Fixture creation now starts inside its cleanup scope and removal uses the
inspected immutable container ID.

All four CLI lifecycle tests pass in 3.476 s; scoped Ruff format/lint pass. All
five resources created during this follow-up and their anonymous volumes are
verified absent. The production harness, runner and Docker fault injector are
byte-unchanged from `58bfcdee`. Final combined root gates remain coordinator-owned.
The separate `tests/swarm/mission/evidence/borrowed-fixture-cleanup-20260917.tar.gz`
archive and adjacent manifest retain the red, green, source diff and resource
proofs; the original 313-entry evidence archive remains unchanged.
