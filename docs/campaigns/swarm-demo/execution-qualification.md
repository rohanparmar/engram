# Navigate/park execution owner qualification

Status: **bounded owner implemented; partial SW-09/SW-10 evidence only**. No G1 rehearsal,
LIVE model, physical robot, real-site permission or full task acceptance is claimed.
The immutable source plan and old ownership Decision APIs remain unchanged.

The bounded owner uses PostgreSQL and admitted canonical Events. Assignment is
responsibility. A separate operator-frozen execution profile binds worker/robot,
sensor, driver and verifier identities; exact Procedure, manifest activation,
scene/physics profile and zone; grant identity/epoch; resource fences and limits.
The current authenticated session, source policy and active manifest are checked
inside the mission transaction before a retained receipt may be returned.
The configured target zone must belong to the task's complete resource set;
profile admission and exact profile retries recheck current manifest activation.

The separately selected simulation Decision profile implements a deterministic
memory-independent stage for parameterless operator-frozen navigate/park only.
It admits no supporting Beliefs, Claims, model estimates or memory-dependent
Procedure conditions. A missing or abstaining stage cannot produce USE. Canonical
ALLOW represents that explicit stage, not trained MemTrust. The risk profile is
named `simulation-uncalibrated-conservative`, with conservative bound/budget 1,
no calibrated probability claim and no real-site promotion.

Gateway monotonic time originates in authenticated Hello and is relative to its
boot UUID. It is not a Rust Instant or wall-clock epoch. The owner allocates the
positive bounded deadline once. Grant/Execute must retain exact canonical command
bytes; transit/retry may shorten the lease but never rebase its expiry or allocate
a replacement execution ID after a lost response.

Source observations use the exact registered sensor actor/robot tuple and the
WorldProfile SHA-256. The sensor profile is the declared ideal own-odometry,
ray/contact simulation profile; it is not learned perception or a hardware
calibration claim. Evidence content is the canonical RobotObservation bytes with
`evidence_sha256` cleared, reopened under `evidence/<sha256>.pb`. Command completion
alone cannot prove effect. Verification requires scoped admitted public readings,
an exact execution/run/epoch/robot correlation and a stopped-duration predicate.
UNKNOWN retains responsibility; VERIFIED releases only this slice's robot and
corridor responsibility after the original command is reconciled terminal.

The registered RobotManifest supplies exact sensor capability IDs, modalities
and AVAILABLE status under its pinned active version, digest and generation.
The owner does not invent a robot-name prefix from a WorldProfile hash. Retained
observations are reopened from their admitted canonical Event and private CAS.
All artifact ancestors are opened without following links; files must be owned,
regular, unshared by hard links and bounded (1 MiB public observation, 64 MiB
opaque native cut). Hidden native arrays are never decoded to grade an effect.

The owner retains authenticated driver report history, including STARTED and
the original terminal report. Draft28 carries `produced_at` and
`produced_monotonic_ns` captured once when the gateway publishes each phase
observation, before the cut/journal write. Canonical Outcome `started_at` and
`ended_at` delimit those original STARTED/latest report production observations.
They are not client receipt UTC, a conversion from ticks, or exact control
transition times. Host UTC is uncalibrated; no finite clock-accuracy or
actuation-time bound is claimed. Envelope clock uncertainty keeps its existing
meaning and is not repurposed. Predicate duration and freshness use ticks only.
Missing/invalid producer clocks, reversed UTC, non-increasing monotonic time,
a different boot, or a report beyond the current authenticated gateway clock
fail closed. Replay binds Outcome times to the same retained report values.
No STARTED lineage means no fabricated canonical start. A controller completion
alone never creates an Outcome.

A newly produced reboot UNKNOWN report belongs to the new gateway boot; old
reports keep their original bytes. This initial mission profile pins one boot,
so it refuses new-boot report admission/dispatch/verification while retaining
the original task reservations. Whole-stack restore and new-boot reconciliation
remain later work.

Development logs and exact command/exit/output hashes are retained under
`.cache/swarm-evidence/execution-owner`. Eleven actual PostgreSQL tests passed in
`producer-clock-final-db` (4.31 seconds), covering separate execution authority, append-once profile,
same-key/different-key processes, a process lost after commit, deadline/current
authority checks, rollback, source-bound evidence, report history, UNKNOWN,
and one canonical successful park verification with rebuild. The positive
case uses the real authenticated long-lived gateway, original canonical command,
native observations and fsynced native cut. C1 starts at its declared parking
zone: this qualifies at-target park/control settling and the owner/evidence
transaction, **not travel, fleet autonomy, LIVE or G1 acceptance**.

Missing/corrupt cut, no/short/gapped/stale public intervals retain UNKNOWN and
every reservation. Restoring evidence does not rewrite an earlier exact retry;
a new verification request can append a later result. A failure injected after
canonical Outcome/Event writes rolls the whole transaction back. A successful
verification releases only this slice's robot/corridor/zone responsibility and
preserves fences; it grants no custody or later physical authority.

The owned native gateway needs a short Unix-socket path on macOS. Its private
fixture artifacts live under `.cache/gw/<random-id>`; corresponding `.root`
receipts under the execution evidence directory locate them. Native cut bytes
remain private. The first overlong-path attempt is retained as failed evidence.

The clock regression first reproduced missing-clock admission, a reversed UTC
report being accepted and verification against a stale gateway clock. The
corrected run preserves original production timestamps to nanosecond wire
precision in canonical Outcomes and replay. Contradictory COMPLETED/error reports
are rejected. Source-integrity qualification passed all nine SW-00 checks; the
initial attempt selected the managed base Python without `jsonschema`, and the
retained correction selected this worktree's already provisioned virtualenv.

Development red/green commands, exits and output hashes are retained in the
[receipt archive](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/execution_owner/evidence/development-20260917.tar.gz)
and [manifest](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/execution_owner/evidence/development-20260917.manifest.json).
Only text command outputs and receipts are published; private native cuts,
sensor payloads and bootstrap credentials remain outside the repository.

Fixed-commit checks, independent reviews and combined root gates remain pending.
The coordinator owns final migration manifest, schema/security snapshot, shared
generated interfaces and root gates. Migration 0047 remains byte-identical;
all new lifecycle constraints are additive migration 0048.

The public boundary is `MissionStore::{configure_execution,request_skill,
dispatch_command,admit_observation,record_adapter_report,verify_execution}`.
The caller supplies trusted authenticated sessions and gateway clock state;
model intent contains no actor, grant, canonical state or verdict. This slice
does not provide an HTTP launcher, LIVE provider run, fleet scheduling, cargo
custody, whole-stack restore or full campaign acceptance. Canonical verdicts in
this slice are SUCCEEDED and OUTCOME_UNKNOWN; broader failed-effect and
cancellation/recovery workflows remain partial.

The exact development owner command uses an existing cached canonical database
image and creates a fresh labeled database, then verifies ownership and removes
only that database container:

```sh
env ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
  ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
  ENGRAM_MISE_NO_DOWNLOAD=1 CARGO_NET_OFFLINE=true \
  ENGRAM_DATABASE_TEST_IMAGE=sha256:9d670d41b0959b3b89b15a0a42ad72db06e6b862931d101ca763ab6a653e350f \
  ENGRAM_SWARM_EVIDENCE_DIR=.cache/swarm-evidence/execution-owner/producer-clock-final-db \
  .venv/bin/python tests/swarm/execution_owner/run.py
```

The harness also sets `UV_OFFLINE=1`, `COREPACK_ENABLE_NETWORK=0`,
`ENGRAM_CONFORMANCE_OFFLINE=1`, `PYTHONDONTWRITEBYTECODE=1`,
`CARGO_BUILD_JOBS=2` and this worktree's `.cache/swarm-cargo-target`.
The managed tools observed were Rust/Cargo 1.97.1, Python 3.12.13 and Docker
29.1.3. Development pure checks passed all 17 Decision/mission tests, including
the old Decision API regression, plus the public payload-admission test;
hub/decision/mission all-target clippy passed
with warnings denied. Root `just fmt`, `just lint`, `just test` and the canonical
migration/security snapshot gate are assigned to the coordinator on the combined
checkpoint and are not claimed here.

## Independent review corrections: Procedure reuse and bounded CAS open

The frozen `17ce78af` review identified two independently reproduced defects.
Two bindings sharing an exact canonical Procedure/version failed profile admission
on the immutable key. Admission now compares the entire supported stored shape,
including otherwise-empty fields and scoped access, and reuses only an exact
version without changing its original source Event. Different goal bytes under
the same identity reject and roll back the profile/history transaction. Actual
database tests cover reuse across tasks and later missions.

A FIFO replacing a correctly named owned CAS artifact blocked the open before
the regular-file check. The new regression invokes public observation admission
in an owned child and kills it after three seconds on the red path. Nonblocking
open now reaches the existing descriptor/type/owner/hash validation and returns
`AdmissionDenied` promptly. Only the test's own artifact is restored afterward.
The initial unavailable macOS `rustix::mkfifoat` test attempt is also retained;
the executed regression uses the installed `mkfifo` utility.

The final actual PostgreSQL/native suite passes all 12 tests (4.35 seconds),
and scoped Rust formatting and Hub all-target Clippy pass. Exact commands,
outputs, hashes and red/green exits are retained in
[review receipts](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/execution_owner/evidence/procedure-fifo-review.json.gz).
This correction does not close the independent P1 Cedar-policy finding: a
separate evaluated, current-policy correction and human approval assessment
remain required. No operative policy activation or broader acceptance is claimed.

### Exact Procedure lineage follow-up

Read-only review of `5fe609fc` identified two remaining equality gaps. The
owner regressions reproduced both: a candidate's otherwise unsupported
`content_hash` was ignored, and an empty-lineage candidate reused a canonical
version with a `procedure_source_outcomes` link. The latter test creates its
link to an actual admitted successful native Outcome, preserving both foreign
keys. Admission now rejects nonempty candidate content hashes and requires
canonical source-outcome links to be empty before reuse. Both refusals preserve
the profile/history transaction and the original Procedure source.

All 12 PostgreSQL/native owner tests pass on the correction. Hub all-target
Clippy, scoped Rust formatting and diff checks pass. The first Clippy attempt
reported the expanded integration test's line count; the scoped allowance
documents why its single canonical fixture remains together. Red/green command
receipts and source hashes are in
[lineage evidence](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/execution_owner/evidence/procedure-lineage-review.json.gz).
The red run also retains the independent missing-Cedar-policy failure; the
intermediate green command explicitly skipped that in-progress test. The final
correction checkpoint runs all twelve committed tests with no skip beyond the
owned child-process entrypoint. P1 remains open in this checkpoint.

### Evaluated Cedar correction

The subsequent [policy qualification](execution-policy-qualification.md) records
an actual pinned Cedar evaluator, admitted immutable policy epochs, current-policy
retry/dispatch checks and typed replay receipts. Seventeen actual PostgreSQL/native
owner tests pass, including diagnostic failure dominance and independent policy
update/dispatch processes. It supersedes the earlier hardcoded policy stage;
independent review, combined gates and exact human approval before any operative
policy activation remain separate obligations. No full-task or G1 status changes.
