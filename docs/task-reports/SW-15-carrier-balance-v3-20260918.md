# SW-15 finite carrier pickup balance — 2026-09-18

The installed-energy solar-04.base turn retained a55.37mm cross-track error
under its original30,000-tick lease. A measured pack offset and sparse zero-left
wheel contacts motivated one trajectory change: after the original supported
pickup/lift, move the held tool to robot-localY=+0.35m using the existing finite
0.05m/s reorientation controller, then require the original100tick lifted and
support-free dwell. The original15,000-tick pickup lease, workspace, contact,
force, speed and stopping bounds remain unchanged. No geometry, pack position,
CAD stock, energy loading or obstacle exemption changes.

The opt-in target is part-bound and finite; default empty targets preserve older
behavior. It is exported with controller checkpoint metadata. Cancellation uses
the existing retained-custody support-recovery path. Earlier checkpoint restore
compatibility is not claimed. Exact registered carrier-v3 selects this target;
carrier-v2 remains registered and its files are unchanged. Scene/model exports
are regenerated from v3 through the existing authoring tools.

The initial experimental full physical sequence PASSED1case in250.745s: real
pickup, retreat, the formerly failing turn, C2approach, A1release onto bothforks,
C2loaded transport, emptyA1follow, and retrieval of the same originalpart. Both
fork forces exceeded32N at release; the carrier had no lifting weld. The same
turn completed in12,370 of30,000ticks. The experiment used a constructor override
on v2 components, so it is not relabeled as registered-v3 qualification.

A registered-v3 run is pending at this checkpoint. It additionally reduces the
two navigation bounds to the unchanged canonical5,000ticks and asserts actual
A1/C2SOC consumption. The native-only fixture helper accepts an explicit profile
digest with v2 as its default. Real canonical manifests/Procedures, consent,
signed observations and verified supported custody remain a separate fixture.
No full mission, six-worker, LIVE/provider or policy-activation claim is made.

Evidence: `tests/swarm/carrier/evidence/balance-v3/receipt.json`. The first
constructor failure and experimental positive are retained; the initial physical
run captured production pins during execution, not a complete prelaunch snapshot.
Focused Ruff and diff checks pass; fixed reviews and root fmt/lint/test remain
pending. This branch does not incorporate the failed drift-recovery experiment.

The registered-v3 invocation finished with all3cases PASS in241.785s. The same
full original-part physical sequence completed with both navigation bounds at
5,000ticks. Actual SOC changed A1:0.6→0.598365015842226 and
C2:0.6→0.5984024886200217. It was launched before the pending source commit;
13 captured production/test pins match5b415637 exactly and stayed unchanged,
but this was not a complete prelaunch inventory. The original three-case test
source is retained separately rather than silently replacing its provenance.

A clean5b publicWorld cancellation probe interrupted PICKUP_BALANCE, restored
original support, reached STOPPED at8656 and returned the same status for the
original key. The permanent regression then passed in29.397s with production
unchanged. Five existing World mechanism cases passed in28.712s. Fixed source
review axes closed at5b; this test/evidence followup needs its own narrow review.

Root justfmt passed in6.968s after two retained pnpm dependency-bootstrap
failures (4.918s/2.077s). Both automatic workspace edits were retained then
restored to committed bytes; qualified existing dependencies were copied locally.
No dependency/lockfile changes remain. Root lint/test are not run for this slice
and await the combined source freeze; native/canonical/full-mission acceptance
must not be inferred from component tests. Nineteen exact compressed artifact
pairs include the original failures, source snapshots and public measurements.
