# Canonical construction plan owner — 2026-09-17

This SW-14/SW-15 bounded slice connects the pure kernel and separate plan wire
contract to the existing PostgreSQL MissionStore. It does not finish construction,
HTTP/model-tool wiring, physical manipulation, or full campaign acceptance.

## Public seam and authority

`freeze_catalogue(actor, mission, catalogue, key)` is operator-only and append-once.
Its canonical preimage must match its hash, immutable goal/design and every mission
task/requirement. It refuses freezing after work starts. `preview_plan(actor,
intent, nominal)` is a supervisor-only stateless qualification; `accept_plan` takes
the same arguments and appends an accepted revision. `nominal` is a separate
trusted backend input, never part of model intent. Preview and new acceptance verify its canonical hash,
current registered robot UUID/manifest storage hash, nominal combinations and the
kernel's full-goal/revision/started-node rules. `read_plan` returns the frozen
catalogue, optional accepted plan and the same-transaction mission sequence to a
current operator or supervisor. The existing result API recovers the exact plan
receipt by actor/idempotency key without requiring a WorkerIntent.

The transport must supply nominal qualification from trusted CAD/configuration;
this owner does not infer geometry feasibility from a model-supplied flag. Plan
acceptance grants no assignment, lease, policy activation or physical completion.

Every mutation locks the existing mission row, rechecks source policy/session,
appends a separately schema-admitted signed plan Event, and advances the existing
mission sequence/head and original-request receipt in one transaction. Concurrent
exact retries return the same receipt. Changed bytes under a key conflict.
No migration or parallel authority/projection store was introduced. The shared
history replay loop interleaves existing mission/execution Events with plan Events.
It reconstructs accepted plans and revalidates prerequisite/binding restrictions
at historical assignment and skill requests. Task admission also checks the
selected robot's current manifest. A frozen catalogue without an accepted plan
blocks work; missions without a catalogue preserve their previous behavior.

Only Verified prerequisites unlock a dependent node. Reserved, Running and
OutcomeUnknown do not. Started/unknown/verified nodes retain their accepted worker
binding and dependencies across revisions. Fresh supervisor sessions retain the
same history and revisions; old sessions cannot mutate it.

## Observed qualification

The five real owned-PostgreSQL tests passed together in 3.96 seconds (test phase,
excluding setup/build). They cover operator freeze/immutability, source-admission
rollback, exact/concurrent retry, revision conflict, stateless preview, manifest
upgrade refusal, fresh supervisor, cold owner reopen and interleaved rebuild.
Both assignment and skill admission reject an unverified prerequisite.

The native case used actual MuJoCo and 30 admitted observations. Missing evidence
produced canonical UNKNOWN and kept the dependent task blocked. Complete evidence
produced one canonical SUCCEEDED ActionOutcome and Verified predecessor. The
next assignment and skill request then succeeded; its task became Running.
The dependent command was not dispatched: this proves admission unlock, not
physical completion of the second task. Rebuild and cold reopen preserved both.
A changed binding while the predecessor was UNKNOWN was refused. No LIVE calls
or operative policy activation occurred; Cedar inputs were synthetic fixtures.

The archive includes the verification result, actual admitted ActionOutcome Event
bytes, observed evidence/checkpoint, command/configuration, exact source and
command receipts. Private native database/credentials are excluded. Its native
summary pins scene/profile/checkpoint digests. The synthetic source signs its own
observations through the existing authenticated fixture path.

Initial TDD attempts failed because owner/preview methods did not exist. A
separate real-DB mutation check temporarily bypassed the admission guard: the
unverified task was incorrectly assigned and the test failed with a receipt
instead of ResourceBusy. Restoring the guard passed the final suite. Additional
failed attempts are retained: an incomplete two-task test profile, and the old
native gateway fixture omitting repository root from Python paths. The latter
required adding ROOT to both parent sys.path and child PYTHONPATH. No runtime
controller logic changed. Clippy initially reported line-count/docs/name lint
issues; final targeted Clippy passed with -D warnings. Ruff check passed.

## Reproduction and remaining delivery work

From the qualified checkout with existing offline managed dependencies:

```sh
export ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools
export ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64
export CARGO_TARGET_DIR="$PWD/.cache/swarm-cargo-target"
export CARGO_BUILD_JOBS=2
export ENGRAM_SWARM_EVIDENCE_DIR="$PWD/.cache/swarm-evidence/planning-owner-repeat"
./scripts/mise.sh exec -- python -B tests/swarm/planning_owner/run.py
./scripts/mise.sh exec -- cargo clippy --offline --locked -p engram-hub --lib --test swarm_planning -- -D warnings
./scripts/mise.sh exec -- uv run --no-sync ruff check tests/swarm/planning_owner/run.py tests/swarm/execution_owner/gateway_capture.py
```

The runner owns a newly labeled PostgreSQL container and always cleans it up;
never point it at the live demo database. Native capture uses the checkout's
installed `.venv` and existing gateway fixture. No downloads/model access needed.
Three existing regression cases also passed: mission transaction/restart roundtrip,
action/decision/outbox atomic commit, and authenticated failed-report history
without effect success. Their first launcher attempt lacked the required owned
container metadata variables; the corrected command and failure are retained.

Root fmt/lint/test and independent two-axis review belong to the coordinator's
combined frozen delivery checkpoint, not this isolated implementation lane.


## Manifest rotation and exact authorized retry — 2026-09-17

Review correction against source-v1/INTERFACES.md:62: “Exact authorized retry
returns the retained result.” A previously accepted plan is history, not new
manifest authority. `accept_plan` now checks its retained exact-key/digest result
before current-manifest qualification. Current scope, local source candidate,
supervisor identity and generation remain checked first. New acceptance, preview,
assignment and skill admission continue to require current manifests.

The revised real PostgreSQL regression rotates the robot through RobotRegistry,
then expects the original plan receipt. Before the fix it failed with ScopeDenied;
after the fix the receipt matches exactly. Operator retries, new acceptance using
the old nominal inputs, and old-plan assignment/skill remain ScopeDenied. Mission
state is unchanged and rebuild agrees. All four owner scenarios passed (0.50 s
execution), including concurrent idempotency, changed-key payload conflict and
supervisor generation replacement. Native Outcome integration was unchanged and
not rerun for this lookup-order correction. No policy activation or dispatch.

Evidence is in `evidence/plan-retry-20260917.tar.gz`: red/green test outputs, command
receipts, database ownership and verified cleanup, and source SHA-256 values.
The command receipt lists all migration outputs; those ancillary outputs remain
in the isolated worktree `.cache/retry-red` and `.cache/retry-green`. Focused
reproduction uses the same managed variables above and
`python tests/swarm/planning_owner/run.py owner::`. The original red filter was
`source_denial_rolls_back_freeze_and_manifest_rotation_preserves_authorized_receipt`.
The owned DBs were removed after each run. The idle driver target was reused;
coordinator build targets and sources were untouched. Root gates remain owned by
the coordinator under the bounded-lane instruction.
Targeted `cargo clippy --offline --locked -p engram-hub --test swarm_planning --
-D warnings`, focused rustfmt check and `git diff --check` all passed.
