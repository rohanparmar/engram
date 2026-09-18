# SW-30 private frozen gateway continuation

This bounded slice connects the reviewed complete native v1/v2 codecs to an
explicit private gateway export and restore path. It does not resume dispatch,
replace a canonical execution profile or implement whole-stack recovery.

`--continuation-cuts` opts a newly launched native owner into the new private
`EGSWFR01` / `engram.swarm-demo/gateway-frozen-continuation.v1` format. Legacy
export format and behavior remain the default and cannot be restored by the new path. The
original owner-thread ordering remains: insert the pending report cursor in the
SQLite transaction, capture native state, atomically publish and fsync its CAS
object, then write the final report containing that hash and commit the journal.
Unsupported native state or failed persistence still produces UNKNOWN and blocks
dispatch. Existing decoded/stored and cumulative size limits remain unchanged.

The envelope binds the complete native capsule, current implementation and wire
descriptor, trusted initialization bytes, original boot, every retained grant
and report, the report AUTOINCREMENT counter, generation authority/transitions
and runtime submission/accepted-clock/uncertainty/stop fields. Only the pending
terminal report's self-referential checkpoint hash is normalized. Reopening
requires that exact committed report and exact retained gateway rows; an orphan
CAS object or a database advanced beyond the cut refuses. Bounded preflight and
streamed snapshot accounting precede large retained-state construction.

The operator supplies an exact trusted configuration and cut digest through the
private launcher. Configuration/material validation is shared with ordinary
initialization; the checkpoint cannot choose its constructor. A new transport
boot opens the existing SQLite database read-only and retains one transaction
throughout the frozen lifetime. Native physics, expiry, refresh and shutdown
control mutations do not run. Execute, Grant, Cancel, Observe, Revoke and
generation transitions refuse. Presentation and reconciliation return the frozen
state and original report bytes, including their original boot IDs. The new
transport boot is not substituted into those reports. The public status remains
dispatch-blocked; no activation operation is supplied.

Actual development evidence includes SIGKILL and authenticated process reopening
of a resting completed command and held original cargo. A separate concurrent
C2 park terminal captured an ongoing battery exchange in PLACE_OLD at tick 20140;
the restored service remains its original STARTED execution without resubmission.
Resting plus this active-service case passed in 78.112 seconds. The held/corruption
pair passed in 35.257 seconds before subsequent integrity hardening. Actual
changed-source, changed-wire-descriptor, corrupt-CAS, orphan, changed-grant,
report-ahead, sequence-ahead and oversized-journal cases refuse without database
mutation. The final refusal case passed in 17.378 seconds.

The archive retains development failures: missing CLI support, an unsuitable
motion fixture deadline, the existing no-symlink guard rejecting a `/var` test
path, and a completed-service restore refusal whose first temporary cut was not
retained and whose exact cause remains unclassified. A diagnostic rerun restored
the exchange successfully, then exposed missing rollback in the test's expected
concurrent-writer rejection. A lifetime read transaction closed the actual
concurrent-write RED; the corrected test now passes. Descriptor and report
sequence omissions have separate actual RED/GREEN receipts. The first descriptor
RED also exposed cleanup of an unexpectedly admitted test host; the helper now
closes it, and that original process was verified absent. A private diagnostic
wrapper source is retained, but its results are not clean-source qualification.

Development runs have no complete prelaunch source inventories. Their logs and
after-only source pins are retained without upgrading them to fixed-source
acceptance. The initial root formatter failed on an incorrectly transcribed
baseline; the exact-baseline run passed in 5.527 seconds before the last additive
integrity guards. The final source formatter passed in 5.769 seconds. Final
fixed-source native qualification, independent reviews
and combined root lint/test are pending. The coordinator owns aggregate gates.

Reproduce the focused gateway surface with the qualified environment:

```sh
PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 \
  python -B -m unittest -v \
  tests.swarm.restart_full.test_gateway_continuation \
  tests.swarm.gateway.test_checkpoint_storage \
  tests.swarm.gateway.test_generation_transition
```

The private bootstrap adds `--restore-cut-sha256` alongside its existing exact
initialization and scene arguments. The lower-level transport fixture entrypoint
uses `--restore-initialize` and `--configuration-sha256`. No new public protobuf,
API, generated binding, dependency or operative policy is introduced. Private
native arrays, MJB files, SQLite databases and credentials are excluded from
published evidence.

SW-30 and source-v1 INTERFACES section 8 still require a coordinated canonical
database watermark, an admitted new-boot/fence transition, preserved deadline
semantics and rollback-behind-Outcome protection. The operator must not infer
canonical coherence from this local native/database cut. Docking/module service,
fresh authority, active resumed dispatch and full mission restoration remain
open. No LIVE or provider call occurred.

## Fixed-source qualification and bounded journal preflight

Clean `fefd5720` passed all 15 actual gateway continuation, retained-cut storage
and generation cases in 261.524 seconds (265.780 wrapper seconds). All 986
before/after source pins matched that Git revision; HEAD and working tree stayed
unchanged. This includes completed and active service, held cargo and resting
state, exact original reports, old-command refusal, corrupt/ahead inputs and
legacy behavior. The original runner and complete inventories are retained.

A subsequent defensive review found that the initial size preflight omitted
identifier/text columns and followed the configuration fetch. An actual SQLite
row observer reproduced materialization of oversized configuration and actor
values before refusal (two RED subcases). The guard now sums every retained
column as bytes, including row overhead, before any retained configuration or
grant objects are loaded. The shared fixed table definitions also drive the
unchanged exact snapshot queries. Single-cell and aggregate-over-limit cases
pass without materializing those bytes; the final focused case passed in
1.969 seconds and root formatting passed in 4.956 seconds. This does not add a
restore state or change a limit. Final clean-source qualification and independent
review of this hardening remain pending; combined lint/test stay coordinator-owned.

## Clean final preflight qualification

Clean `420f1ba0` passed all six new actual continuation cases in239.119 seconds
(240.676 wrapper seconds), including completed exchange, original held cargo,
resting state, corrupt/ahead refusals and all oversized-column cases. The active
exchange re-cut observed PLACE_OLD at tick20130 and reopened frozen with original
reports. All986 before/after source pins match the exact Git revision; HEAD and
working tree stayed unchanged. Thirty-nine lossless scanned raw/stored pairs now
retain both clean runs, every development failure and the final runner/inventories.
The ten legacy storage/generation cases passed on the preceding clean fefd source;
they were not repeated solely for this frozen-path preflight hardening.

Independent Standards source review has closed; remaining review closure is
tracked by the coordinator. Combined root lint/test, coordinated canonical
sealing/recheck and fresh boot/fence authority are still pending. This is a
qualified frozen native/gateway component, not whole-stack or full-demo acceptance.
