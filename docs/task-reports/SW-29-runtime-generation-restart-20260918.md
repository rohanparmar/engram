# SW-29 runtime generation restart — 2026-09-18

This bounded implementation follows SW-29 and INTERFACES section 8. It replaces
an owned API/coordinator process while retaining the same live native World,
mission, source identities, database and execution journals. It does not restore
a stopped native World or start a fresh provider conversation. Full campaign
acceptance remains open; no operative approval is created here.

The trusted private launcher retains one UUIDv7 transition bound to the original
candidate and native configuration. Recovery compares the exact existing source
policy, mission definition, signed profile/catalogue, active skill manifests and
candidate-bound creation receipt. If an approved policy hash is supplied, that
exact policy must already be admitted. Recovery creates no missing setup or policy
rows. A native BEGIN closes dispatch before canonical replacement. The canonical
replacement is fenced by the expected generation and the original transition key;
a lost receipt can be recovered without incrementing the generation twice.
Original native reports are admitted before ACTIVATE, then new tokens and tools
use the new generation. Immutable native configuration and original lease expiry
remain unchanged. A failure leaves the barrier pending for an exact retry.

Old tool-operation records retain their exact bytes and original generation.
Explicit trusted recovery mode permits read-only lookup of older original
receipts after full journal-binding validation. An absent receipt never reposts
an old intent. Old plan mutation/retry paths refuse because their complete nominal
input is not available in the operation journal. Current canonical plan/context
reads remain available. No model can select its authority generation.

## Observed development evidence

- Read-only retained reopening: actual owned database RED then GREEN, 15.164
  wrapper seconds. The first implementation's policy opener was found by Spec
  review to recreate a missing source-policy row. Its new negative reproduced
  that write (row count 1 instead of 0); the corrected existing-only opener and
  eight other provision/recovery cases passed, nine tests in 1.34 test seconds.
- Fenced replacement: actual owned database RED then GREEN, 16.512 wrapper
  seconds. Exact retry remains at generation 2; an unknown key, stale actor,
  changed expected generation/actor, invalid bound and later generation refuse.
- Actual process replacement: the original test failed with generation 1 after
  a killed API process. Implemented startup reached generation 2 and retained the
  single original native execution through COMPLETED, but canonical verification
  remained UNKNOWN in both debug and release attempts. The original observation
  gaps exceeded the unchanged 50-tick validity. The eight admitted UNKNOWN outcomes used samples with gaps up to 250 ticks;
  later native samples were more frequent. This suggests retry scheduling and
  admission latency contribute; it does not establish the root cause of the
  separate full-parent HTTP failures. Those failures are retained as failures.
- A scheduling correction waits for actual gap-free observed coverage before
  spending another legacy verification attempt after UNKNOWN. It uses only
  original sample timing/availability, not pose/effect judgments. The Hub remains
  the effect authority; the eight-attempt, 30,000-tick and native lease limits are
  unchanged. Its focused continuity test has an observed RED; qualification of
  the implementation and original process scenario is pending.
- Retained-generation tool recovery passed 32 existing/new mission/full-tool
  cases in 10.481 seconds. Missing, future-generation, mismatched, corrupt and
  noncomparable plan records refuse, with no old POST. These are synthetic HTTP
  tests, separate from actual database/native process qualification.

The current records are development attempts. Fixed source, independent final
reviews, root fmt/lint/test, full installed service restart and all skipped or
failed checks must be recorded before acceptance. Full LIVE remains 0/3 and
held-out acceptance 0/5. The existing exact G1c approval and cumulative budget
are unchanged and do not authorize a new candidate.
