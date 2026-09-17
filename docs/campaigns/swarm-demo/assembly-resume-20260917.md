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
