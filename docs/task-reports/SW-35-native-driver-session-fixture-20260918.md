# SW-35 native fixture driver session lifetime

The final `31ad92cb` seven-case source identity/native cut qualification failed
twice before the capacity-test Execute request with `BrokenPipeError` (six cases
passed, one errored; 6.116 and 6.863 wrapper seconds). Both exact runs are retained.
The fixture opened its idle driver connection before native initialization.
Production permits 30 seconds for initialization but only three seconds between
session frames, so that driver could expire before it was used.

Subsequent timing-only runs passed, measuring initialization at 1.47–1.56 seconds.
Those measurements do **not** establish the duration of either original failing
initialization. A separate controlled actual native probe left its driver idle
for 3.505944 seconds while retaining the identical owner grant. The idle driver's
Execute failed with the same `BrokenPipeError`. A freshly authenticated driver
admitted that exact original command and returned UNKNOWN / CHECKPOINT_UNAVAILABLE
under the original 512 MiB sparse storage-pressure fixture. No native pose,
checkpoint, command, report, deadline or guard was replaced.

Both native checkpoint tests now create the driver connection only after the
actual initialization returns Ready. Every assertion, original command, capacity
limit, checkpoint-loss negative and generation transition remains unchanged.
There is no production code change and no timeout increase. This is a bounded
SW-35 test lifecycle correction, not proof of whole-World restoration or a change
to SW-30 acceptance.

The formatted final source passed all seven native checks in 4.401 test seconds
(4.515755 wrapper seconds), including both source identity mutations, storage
codec/CAS negatives, capacity UNKNOWN, compressed terminal cut, generation
activation and subsequent lost-cut refusal. Ruff format/check and diff checks
passed. No test was skipped. The corrected source is explicitly a dirty `31ad`
fixture delta, pinned in the receipt; it is not relabeled a clean original run.

The original clean `31ad` four core fixture suites also passed in 52.811 seconds;
root fmt passed in 6.156 seconds and lint in 95.645 seconds. Full `just test` was
held pending this narrow failure's diagnosis. The newly frozen combined source
still requires its final root gates. Earlier failures remain failures.

Exact command metadata, all original logs and the timing/controlled-idle probe
sources are preserved in `tests/swarm/gateway/evidence/driver-after-ready/receipt.json`.
All 21 raw/compressed pairs were secret-scanned before compression and verified
by hash and length. No database, credentials, native checkpoint arrays, new
asset, dependency, protocol or policy bundle is included. No LIVE/provider call
or operative activation occurred. Both independent review axes are required
before integrating the final fixture correction.
