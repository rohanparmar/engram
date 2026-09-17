# Trusted driver discovery

Status: **bounded Rust owner seam; synthetic qualification only**. The launcher
can recover committed work after a lost callback or process restart through
`MissionStore::read_driver_work(&mut self, actor, mission,
after_request_sequence, max_items) -> Result<DriverWorkPage, MissionError>`.
This method is intended for the trusted Rust driver. It adds no model/HTTP
operation, authority store, migration, dependency or protobuf contract.

`DriverWorkPage` contains the current `mission_sequence`, `items`,
`next_after_request_sequence` and `has_more`. Each item contains only the
original `execution_id`, `robot_id`, `requested_sequence`, current
`CommandDeliveryState` and `last_report_cursor`. No admitted report means cursor
zero. PENDING, DISPATCHED, ACKNOWLEDGED and UNKNOWN remain discoverable until the
task is VERIFIED. Denied requests without commands are excluded. The driver
must still use the existing current-authority dispatch, original-ID native
reconciliation, admitted report and canonical verification seams.

The authenticated session must match the immutable profile's driver actor and
the current mission generation, tenant, site and purpose. Current source
admission fails closed, including source-key expiry. A scoped repeatable-read
transaction holds the existing mission shared lock, validates original admitted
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
