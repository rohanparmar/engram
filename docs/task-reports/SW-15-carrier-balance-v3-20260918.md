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
