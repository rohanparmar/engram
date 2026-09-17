# Assembly and evaluator resumed qualification

This bounded native slice starts at `54dc057c`. It is not a canonical mission,
LIVE run, full SW-16/SW-17 acceptance or hardware result. The applicable seams
are native finite manipulation/assembly and read-only independent CAD evaluation
from SW-16/SW-17 in `source-v1/TASKS.jsonl` and sections 2, 3 and 6 of
`source-v1/SIMULATION_AND_SERVICE.md`. Root FR-OUT-001 and authorization invariants
remain: native observations do not directly create a verified canonical Outcome.

## Diagnosis and changes

The old evaluator suite reproduced 1 PASS / 1 FAIL in 25.574 s. A stricter
all-assembly positive diagnostic failed in 59.755 s. Native rack trays drifted
approximately 17 cm under the old compliant weld. Changing only rotational
scale from 0.05 m to 0.5 m reduced sag to about 4 mm, but did not remove the
motion that reset stability. Stiffer native equality impedance then produced
observed complete released structures; thresholds were never relaxed.

`cad-latch.v2` retains `solref=(0.02, 1)` and uses
`solimp=(0.9999, 0.9999, 0.001, 0.5, 2)`, with rotational scale 0.5 m. The profile
is included in construction identity and controller checkpoints and checked by
the controller and evaluator. This is a synthetic bolted-joint abstraction.
MuJoCo defines rotational scale as the length scale weighting angular weld
residuals, conceptually the width of an attachment patch; it is not a motor
force setting. See the [official weld reference](https://mujoco.readthedocs.io/en/stable/XMLreference.html#equality-weld).

Other one-variable probes (damping, elliptic cone, iteration count and faster
constraint response) did not establish the required stability. A discarded
no-slip solver probe exhausted its native constraint arena and exited 139; no
no-slip solver change is present. The 8-second precompiled positive fixture
checks every 2 ms and requires each assembly's uninterrupted final 2-second
window. It also proves that a later severed latch immediately withdraws PASS,
and that restoring a latch or skipping samples cannot inherit prior stability.
No runtime pose edits or completed-part replacements produce the positive run.

A same-name, same-mass panel with collision geometry displaced by 10 cm
incorrectly retained part-present PASS in a 1.427 s red test. The evaluator now
checks compiled local meshes against the frozen CAD-derived prisms, mass/COM/
inertia, native free joints, connector poses and body ownership, collision masks,
exact inventory and latch parameters. It rechecks after relevant native model
changes. Additional negatives cover disabled collision, falsified connector
position, changed inertia and an extra construction body.

The unreachable-reorientation negative initially failed during pickup (6.242 s)
because its raised receiving base obstructed the pickup path. Moving only that
negative fixture's raised receiving stage out of the pickup sweep reaches the
intended admission boundary: held custody is preserved, controls are unchanged,
and place rejects with UNREACHABLE_WORKSPACE. Rack pickup still honestly fails
on neighboring original solar-panel stock; no collision was removed.

## Executed evidence

The [receipt directory](../../../tests/swarm/final_goal/evidence/resume-20260917/)
contains full stdout/stderr and per-file source SHA-256 identities; the tested
files were unchanged during each command. Receipt `source_head` is the base
commit; its `source_sha256` map binds the uncommitted implementation under test.

| Command suffix (`python -m unittest`) | Result | Subprocess wall time |
| --- | --- | --- |
| `tests.swarm.final_goal.test_native -v` | 5 PASS | 115.975 s |
| `tests.swarm.assembly.test_latches -v` | 9 PASS | 34.445 s |
| `tests.swarm.reorientation.test_flat_stock.FlatStockTests.test_unreachable_rotation_clearance_refuses_before_effect -v` | 1 PASS | 41.551 s |

The original loose-stock evaluator refuses completion. The full positive remains
a declared precompiled fixture, not construction-trajectory evidence. Its six
inspection requirements remain UNKNOWN/NOT_EVALUATED even when all native
physical requirements pass.

Python formatting and `git diff --check` passed. Root `just fmt` was attempted:
after trusting the exact pinned repository toolchain, Python formatting passed,
then pnpm refused its fresh-checkout unapproved esbuild build step. No dependency
approval policy was weakened or committed. Full root lint/test and independent
two-axis review are pending coordinator integration, not represented as PASS.
No policy activation, additional LIVE use or cumulative-budget reset occurred.

## Held-payload connector follow-up

Canonical manipulation independently exposed persistent held-mast oscillation.
The new public-observation regression reproduced only 103 consecutive valid
2 ms samples (1000 required), with peak part angular speed 0.04168 rad/s and
peak tool-relative angular speed 0.03942 rad/s. Its command failed in 42.824 s.
Increasing impedance alone provided only 501 consecutive samples; increased
linear damping provided 808, and increased angular damping caused an overspeed
fault. Those damping changes are absent.

The explicit `mechanisms-v2.json` retains the entire v1 robot geometry, payload,
force, speed and acceleration profile. Its `grasp-connector.v2` uses
`solref=(0.01, 1)`, `solimp=(0.9999, 0.9999, 0.001, 0.5, 2)` and
`torquescale_m=0.5`. The same actual held-mast test then observed 2824 consecutive
valid samples; its two-test command passed in 57.945 s. The transient maximum
part angular speed was 0.03041 rad/s, while maximum relative angular speed was
0.00512 rad/s; no transient was counted as stable. The legacy v1 profile bytes
and digest remain installed separately, and selection stays digest-bound.

That green command used raw profile SHA-256
`0bcfe53cfae3610f74656732cbdcb6943996725d13eeca7e08fa4d5a71ba9a81`.
Canonical formatting preserved its JSON value and produced the retained profile
SHA-256 `6f758edd54b6ee45dbdb45033a34c3bea4acdb0d3866a7133ce1ec408358137f`.
Native registration selects the latter exact bytes. Manipulation and cooperative
regressions on the retained formatted tuple are running; no new canonical/LIVE
acceptance is inferred from the native held fixture.

The completed evaluator rerun after the native geometry-body ownership guard
passed all five tests at `a1b8b686` in 117.472 s. Its receipt is `evaluator-final`.

## Contact preload follow-up

The canonical owner run exposed a missing predicate in the first held test: the
v2 tool contact converged to 0.0499517 N, below the unchanged 0.05 N requirement,
even with stable angular motion and a loaded grasp constraint. The expanded
public observation test now checks tool contact, connector load, support load,
pose and both velocities together. RED: only 47 consecutive passing ticks in
48.798 s. This failure was not a successful canonical pickup.

`mechanisms-v3.json` explicitly moves the existing 0.5 kg tool cylinder 0.2 mm
along local negative Z relative to its unchanged connector site. Its native
contact compliance carries finite preload; all original CAD, connector frames,
actuator and payload limits and verifier thresholds remain unchanged. v1/v2
bytes and digest routing are retained. New digest:
`3481a3b6b409ebe1f739d32895b922ad628765098737a1ef4872c834609c2b1f`.
The expanded held test PASS in 45.764 s, with 2092 consecutive acceptable ticks
and minimum actual tool contact 25.900 N over the retained sample window. Native
angular excursions still prevent early acceptance. This is a native fixture
qualification; canonical signed observation/owner acceptance is a separate run.
Root gates, independent review and wider v3 regressions remain pending.

The v3 native gateway pickup/place regression passes (2 tests, 62.030 s),
retaining original command identity and actual released CAD support evidence.
`World.cooperative_manipulation_observation` now returns two measured readings
for the exact A1/L1 pair and distinct named panel grasps. Each reading permits
only its declared peer constraint; a lost peer or an extra active grasp makes
joint binding invalid. The original single-arm accessor still rejects panels.
The public-seam test performs original stock pickup using both actual arms,
checks two measured loads/contacts, then severs one native connector and
requires both bindings invalid plus UNKNOWN. RED missing interface (3.008 s),
GREEN (41.595 s). These observations remain unverified inputs for the separate
canonical owner; they neither reserve workers nor create custody themselves.
