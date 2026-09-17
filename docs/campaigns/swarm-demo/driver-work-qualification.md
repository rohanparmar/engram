# Trusted driver discovery

Status: **bounded Rust owner seam; synthetic qualification only**. The launcher
can recover committed work after a lost callback or process restart through
`MissionStore::read_driver_work(&mut self, actor, mission,
after_request_sequence, max_items) -> Result<DriverWorkPage, MissionError>`.
This method is intended for the trusted Rust driver. It adds no model/HTTP
operation, authority store, migration, dependency or protobuf contract.

`DriverWorkPage` contains the current `mission_sequence`, `items`,
`next_after_request_sequence` and `has_more`. Each item contains only the
original `execution_id`, `robot_id`, exact retained participant roster and binding
digest, `requested_sequence`, current `CommandDeliveryState`, `last_report_cursor`
and the Rust-only `stage_verified` scheduling projection. No admitted report means cursor
zero. PENDING, DISPATCHED, ACKNOWLEDGED and UNKNOWN remain discoverable until the
task is VERIFIED. Denied requests without commands are excluded. The driver
must still use the existing current-authority dispatch, original-ID native
reconciliation, admitted report and canonical verification seams.

The authenticated session must match the immutable profile's driver actor and
the current mission generation, tenant, site and purpose. The owner's current
source candidate and exact driver reporting source must remain authorized;
driver-key expiry refuses discovery. Unrelated sensor/verifier expiry remains
a dispatch/verification barrier without hiding reconciliation work. A scoped
repeatable-read transaction holds the existing mission shared lock, validates original admitted
request/profile correlation and the actual last driver report's source, ID,
cursor, boot/run and command-clock lineage, then returns existing projections.
Changed Cedar policy, changed manifest and expired command leases remain
dispatch barriers while their unresolved original execution stays discoverable.
The read does not release a grant, acknowledge a command or infer success.

Zero `max_items` selects 16; the maximum is 64. A cursor beyond the current
mission head refuses. Pages use the original mission-local request sequence,
with one validated lookahead item. **Start every polling sweep at zero.**
Dispatch and report updates do not change an original request sequence, so
continuing indefinitely from a previous sweep's last cursor would miss changes.
An empty final page preserves the supplied cursor. Discovery is a bounded
snapshot, not a reservation or guarantee that later dispatch is eligible.

For execution profile v6, `stage_verified` is true only when canonical replay
has verified the original command's exact stage under the same execution ID.
Missing or mismatched staged state refuses the read; RUNNING and UNKNOWN stages
are false. Older profiles and standalone commands remain false. This field does
not remove a work row or change pagination, delivery state, canonical history,
authority checks or the accepted Outcome. It permits the launcher to omit only
redundant result/evidence processing for that finalized stage.

The driver still reconciles every discovered original execution. In particular,
loss of a retained native checkpoint can append a later UNKNOWN report and block
new native grants and execution even while the accepted historical stage remains
VERIFIED. The stage projection must never suppress this retained-cut guard.
The actual native/owned-database regression and its compatibility limits are
recorded in [the stage scheduling report](../../task-reports/SW-18-verified-stage-scheduling-20260918.md).

## Observed checks

The final unfiltered owned-database command passed all 26 owner tests in 8.42
seconds (13.014 seconds for the Cargo command). Four new cases exercise current
scope/actor/role/generation, source expiry, original-ID lifecycle visibility,
two simultaneous database commands and pagination, typed inconsistent last
report refusal, unchanged durable rows and row versions, rebuild, cold OS-process
recovery and a Send-required service task. The expanded native public-evidence
and durable-cut case confirms that UNKNOWN stays discoverable and actual
VERIFIED success removes the execution. The two-command pagination fixture
qualifies database discovery; it does not claim simultaneous native motion.

Scoped Rust formatting, Hub all-target Clippy with warnings denied, payload
admission, Python Ruff lint/format and `git diff --check` pass. The missing-method
compiler red, two corrected test setup failures (unregistered replacement actor
and duplicate synthetic source key), and test-length lint correction are
retained. No immutable row, source policy or trigger was changed to obtain a
pass. Migrations 0047–0049 remain byte-exact.

The execution runner now delegates cleanup to the reviewed mission harness.
`tests/swarm/mission/harness.py` is byte-exact from main `f32ce93b`, SHA256
`9127623af290125c2b89c7c692257bd5ec9313837a09694a693a2e0de39975ce`.
Every started database run retained its inspected owner-ID cleanup receipt.

Exact commands, exits, output hashes, environment declarations, source snapshots
and synthetic cold-process artifacts are in
`tests/swarm/execution_owner/evidence/driver-work-review.json.gz` and its
manifest. The final run is
`.cache/swarm-evidence/execution-owner/driver-work-06-fixed`; it uses the managed
tool cache, its own Cargo target and the cached database image with all network
switches offline. No private native cut, sensor payload or bootstrap credential
is published; recorded setup arguments contain the fixed synthetic DB login.

Root `just fmt`, `just lint`, `just test`, independent fixed-commit review and
launcher composition remain coordinator-owned. This checkpoint grants no
operative policy approval and claims no LIVE, G1 or full campaign acceptance.

## Independent review correction

Spec review of `93a26d7f` identified that discovery reused the complete profile
source preflight, so an unrelated sensor or verifier key expiry hid original
work. Two actual PostgreSQL regressions reproduced `AdmissionDenied` after
natural expiry of a key frozen at dedicated site setup. Discovery now checks
only the exact driver reporting binding through the shared source predicate.
Existing dispatch and verification callers retain the complete profile binding
list and still refuse those expired sources. Original admitted request/report
lineage checks and current driver-key expiry refusal are preserved.

The final full owner suite passes all 28 PostgreSQL/native tests in 8.30 seconds
(Cargo command 13.201 seconds); formatting and Hub all-target Clippy pass.
Red/green source snapshots and exact receipts are retained in
`tests/swarm/execution_owner/evidence/driver-source-review.json.gz` and its
manifest. No source policy, old Event, projection or trigger was rewritten for
the expiry regressions. Independent closure and coordinator integration remain
separate from these observed owner results.
