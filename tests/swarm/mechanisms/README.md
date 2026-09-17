# Actuated mechanisms: interrupted implementation checkpoint

This is a **partial deterministic native slice**, checkpointed at the operator's
usage-limit request. It is not SW-06/SW-15/SW-16 completion, canonical custody,
independent verified Outcome, full G2, or LIVE acceptance. No World, gateway,
launcher, shared profile, contract, lockfile or energy hook is changed.

The production seam is `Mechanisms.load(bytes, expected_sha256=...).compose(root,
construction)`, called once before MuJoCo compilation. It returns immutable
bindings for three carrier lifts and three six-axis Cartesian gantry arms.
`ManipulationController(model, data, bindings, destinations=...)` exposes
`submit`, `update`, `cancel`, `status`, and `observe`. World must call `update`
once per native tick; its boolean return reports changed controls/constraints
and requires invalidating any cached dynamics. Canonical authorization remains
outside this module. Native connector activation is private and measured;
commands cannot request arbitrary weld changes.

New actuator names are `C1/C2/C3.lift.z` and
`A1/L1/S1.arm.{x,y,z,roll,pitch,yaw}`: 21 scalar motors, gear 1, actuator-level
force clamps. Slides use N and m/s; hinges use Nm and rad/s. Combined with the
existing wheels this requires an explicit 35-actuator energy profile. There are
21 additional moving bodies, making 70 with the existing construction tuple.
The gantry is a disclosed synthetic mechanism; geometry is authored here and
mass/inertia comes from the actual MuJoCo primitive geometry. C3 remains parked.

Observed checks through the installed MuJoCo 3.13.0 interpreter:

- Actual C1 lift traveled 0.25 m within a 600 N actuator bound; an explicit,
  separate 30 kg calibration block was physically lifted and load sensed.
- In the full original 28-part CAD stock world, a wheeled A1 commissioned beside
  stock lifted the original 6.5727 kg `solar-01.base` about 0.199 m, moved it 0.10 m,
  transferred load to floor contacts, released and observed two seconds of
  supported stability. Local `PLACED` is not a canonical success.
- Cancel under the original execution ID returned that part to its original
  observed floor support, released, and produced local `STOPPED`.
- Solo 16 kg panel and S1 overload requests refused before controls; exact retry
  preserved the original acceptance and changed-argument retry conflicted.
- An actual static approach blocker caused refusal without connector activation
  or lifting. Unknown profile fields and unsafe requested velocity were refused.
- Latest narrow run: four tests PASS, 10.859 s unittest / 11.049 s command.
  Earlier cancel/negative run: two tests PASS, 72.194 s / 72.380 s. Earlier
  pickup/place plus lift: two tests PASS, 35.530 s / 35.723 s. Source later changed
  for contact guards and profile validation; the full set has NOT been rerun.

Failed attempts are retained: missing implementation, initial fork/mast contact,
trajectory overshoot, support release while gravity compensation retained load,
30 kg tracking without measured-load compensation, permissive profile fields,
and an unhandled approach obstruction. They were not relabeled as passing.

Remaining before a qualified freeze: actual 10 kg A1/L1 and 5 kg S1 load proofs;
exercise side-facing CAD frames (current tool/vertical geometry has not been
qualified for those); native binding/mass checks; runtime load/velocity/tilt
faults; dropped-cargo/missing-support and finite-state regressions; timeout and
recovery/cut export review; tighter strict-profile range validation; retained
full joint/contact trajectories; formatting/lint and final focused regression;
independent review. Current tests are not registered in the root swarm runner.
No broad root checks ran, per the assigned bounded scope. No tests were started
after the checkpoint request.

Evidence is `evidence/checkpoint.tar.gz` with its adjacent SHA-256 manifest. Raw
receipts include argv, status, streams and source preimages. Later receipts also
record post-run source hashes. The two contact-probe script copies were retained
after their execution; their receipts include exact executed path and streams,
but no pre-execution copy of that temporary script. This limitation is explicit.
