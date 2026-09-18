# SW-18 first canonical construction parent — 2026-09-18

The original `rack-01.base` parent completed all 24 authored stages and reached
canonical `TASK_STATE_VERIFIED` on clean frozen source
`31ad92cb4ef7aff0004999a092490da04d8fa42e`. Its actual requirement contribution is
`part-pose:rack-01.base` and `part-present:rack-01.base`. This qualifies one parent
in the original 34-parent, 96-requirement goal; full mission acceptance is not run.

## Actual path and result

The existing `run_first_parent.py` release runner used the installed full-v12
scene, all original stock and robot starts, the complete 89-task accepted plan,
a fresh owned PostgreSQL database and authenticated supervisor/worker tools.
It performed 15 empty navigation stages, actual pickup, seven loaded transport
stages and final placement onto the exact installed floor SupportTarget. Every
stage's original execution and Outcome survived the existing idempotent tool
retry check. Final support/release evidence was accepted by the canonical owner;
controller completion alone did not complete the parent.

The final parent result was written at 838.109 seconds, after the last stage
was verified at 837.147 seconds. The actual test command passed in 843.982
wrapper seconds; the outer wrapper including the 90.383-second release build,
owned database setup, Event export and cleanup took 939.786 seconds. All command
exit codes were zero. There were 373 authenticated tool calls and two recovered
`get_execution` HTTP_UNAVAILABLE responses. Both stayed within the original
per-stage eight-read limit; no timeout, retry, native speed, force, lease or
1800-second session limit changed. The first unavailable read triggered a
read-only OS stack sample, retained without inferring its precise cause.

The release artifact SHA256 is
`c7c9f476b0bca77c1b3b1935ded007ecfaa9bbd2ee4f413c7be02c05cc9baad9`.
HEAD, clean status and all 741 tracked source/asset inventory hashes matched
before and after the run. The isolated checkout and its APFS-cloned Cargo target
were independent of active root gates; no source or qualified World was edited.
This fixture used no provider calls, operative policy activation or LIVE approval.

## Retained evidence and capacity boundary

`tests/swarm/full_material/evidence/first-parent-31ad/receipt.json` retains the
original 1,052 admitted Events, signed report/observation journals, native public
observation CAS, full tool transcript, stage/result records, exact commands,
source inventories, binary identity, first-unavailable stack and owned cleanup.
Its ordered lossless archive chunks each stay below the existing tracked-file
limit. Every payload is hashed and complete UTF-8 text is secret-scanned. Private
credentials, database configuration and native checkpoint arrays are excluded.
Historical evidence archives and opaque assets already retained in the immutable
source commit are referenced by that commit and their inventory hashes.

The actual 24 compressed terminal cuts total 8,576,066 stored bytes; the largest
is 361,673 bytes. Native public evidence contains 14,610 objects totaling
5,649,306 bytes. A simple 743/24 linear extrapolation is approximately 265.5 MB
of cuts and 174.9 MB of observation CAS. This is an estimate, not full-route
capacity qualification: the latter exceeds the current 128 MiB observation
storage cap and needs a separate measured design decision before any full-scale
claim. No storage cap or retention rule changed in this qualification.

## Remaining scope

The two independent reviews of the driver change and final source composition
were already closed; this packet adds evidence only. Final combined repository
gates are owned by the release coordinator and are not inferred from this pass.
The other 33 goal parents, final assembly inspection/evaluator, full-plan
capacity, whole-World restoration, installed carrier work, provider participation,
recording and required LIVE/held-out campaigns remain separate acceptance work.
All earlier partial and failed first-parent attempts remain unchanged.
