# Operator review lifetime repair — 2026-09-17

Bounded SW-33 repair against main `1b3b382e`. The launcher coupled operator
review to a hard-coded 1800-second deadline and created only a one-hour source
identity. A delayed exact approval therefore arrived after its native boot had
been destroyed. LIVE preparation now uses the existing canonical 86400-second
identity ceiling; deterministic launch retains 3600 seconds. Startup prints
`candidate_not_after_unix_seconds` explicitly. Review does not reserve LIVE time.

The launcher still refuses a stopped native host, mismatched approval, or elapsed
identity before backend startup. Cancellation exits the native context. Expiry
returns `OPERATOR_APPROVAL_CANDIDATE_EXPIRED`; no automatic replacement or approval
transfer exists. Canonical runtime freshness checks and its min(remaining validity,
1800-second) lifetime remain unchanged, as does the cumulative LIVE budget owner.
No operative policy was activated and no candidate was prepared for real approval
while qualifying this patch.

## Evidence

The evidence archive retains red/green output, unchanged-budget output, native
launcher output, and exact changed source. Before the fix, the two-hour review
regression returned `OPERATOR_APPROVAL_WAIT_EXPIRED`; after it, all five lifecycle
cases passed in 0.010 seconds. These tests use a synthetic clock/native context and
stop at backend entry; they do not prove elapsed wall time or LIVE integration.
The existing native-launch suite passed five cases in 0.440 seconds, including
actual compiled constructor/bind, MuJoCo boot and socket cleanup with 86400-second
identity. Its installed binary predates this patch; no Rust changed here.
Seven unchanged LIVE-budget tests passed in 2.034 seconds. Ruff check passed on
all three modified Python files; Ruff formatted the new regression file.
An initial test-harness attempt failed on macOS `/var` symlink traversal; resolving
the temporary path fixed that harness issue before the recorded red reproduction.

Managed command prefix (from this worktree):

```sh
export ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools
export ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64
export PYTHONPATH=.:python:gen/python
export ENGRAM_SWARM_LAUNCH_BINARY="$PWD/.cache/swarm-cargo-target/debug/engram-swarm"
PY=/Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python
./scripts/mise.sh exec -- "$PY" -B -m unittest discover -s tests/swarm/g1 -p test_approval_wait.py -v
./scripts/mise.sh exec -- "$PY" -B -m unittest discover -s tests/swarm/g1 -p test_launch.py -v
./scripts/mise.sh exec -- "$PY" -B -m unittest discover -s tests/swarm/agents -p test_budget.py -v
./scripts/mise.sh exec -- uv run --no-sync ruff check tools/swarm/launch.py tests/swarm/g1/test_approval_wait.py tests/swarm/g1/test_launch.py
```

Root fmt/lint/test, current-binary rebuild, DB integration, independent two-axis
review, real elapsed waiting and LIVE acceptance are not run in this bounded
lane; coordinator owns frozen combined qualification. This is not SW-33 completion.

## Next operational step

Driver worktree was fast-forwarded from `2fd14aa7` to main `1b3b382e`, restoring
current migration ancestry. Existing private g1a/g1b setup configurations refer
to expired runs. Coordinator must prepare a new private configuration with a new
workspace and approval path, preserving the existing shared budget path. Rebuild
installed artifacts at the intended delivery revision before setup. Use:

```sh
./scripts/mise.sh exec -- "$PY" -B -m tools.swarm.local_setup setup --config /absolute/new-setup.private.json
./scripts/mise.sh exec -- "$PY" -B -m tools.swarm.local_setup up --config /absolute/new-setup.private.json
```

With explicit LIVE mode, `up` prints the exact candidate/digest/deadline and waits.
Only an exact new human approval permits activation; old approval receipts must
never be copied. Stop via the existing cancellation/down path if review exceeds
one day or the boot is no longer valid.
