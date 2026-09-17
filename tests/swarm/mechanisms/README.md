# Actuated mechanisms: native qualification history

The sections below are chronological evidence. The initial checkpoint records
its then-current limits; subsequent runtime, oriented-payload, World and
cooperative sections supersede those specific outstanding implementation items.
Campaign acceptance and canonical authorization remain coordinator-owned.

## Initial interrupted implementation checkpoint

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

## Resumed runtime guard slice (2026-09-17)

The native controller now checks compiled joint types/ranges and actuator
transmission/gear/control/force limits against its immutable bindings, and checks
compiled CAD payload mass. Runtime guards retain `UNKNOWN` with the original
execution ID on overspeed, excess base tilt, overload or lost grasp constraints.
`HELD` remains monitored between commands, and unknown custody is retained rather
than fabricated as a release. Nonfinite state zeros mechanism controls and marks
active/held executions unknown before raising the native fault.

The overspeed threshold is 1.5 times configured commanded speed plus 0.02 SI
units, base tilt is 0.15 rad, and measured overload is 1.3 times rated static
weight plus 10 N. These conservative synthetic emergency thresholds are separate
from the profile's stricter commanded trajectory bounds; they are not hardware
qualification. Faulted mechanisms hold their current bounded targets and deny
new work; no claim of automatic recovery is made.

New seam regressions cover native range mismatch, runtime overspeed, nonfinite
state, and loss of an actual loaded CAD grasp after `HELD`. The existing native
30 kg lift, original 28-part pickup/place/cancel and obstruction regressions were
rerun. Raw red/green logs and final frozen source hashes are retained under
`evidence/runtime-guards/`. Root gates remain deferred to the combined coordinator
revision. Payload/orientation qualification, cooperative lifting, assembly,
canonical custody and World integration remain outstanding. This section does
not supersede or upgrade the interrupted checkpoint's acceptance classification.

## Oriented grasp and rated arm calibration slice (2026-09-17)

The controller approaches, contacts and retreats along each CAD grasp's local
normal. Vertical lifting and lowering still follow gravity, with native pose,
contact and support checks. The authored tool radius is now 0.025 m and the z
slide lower travel is -0.8 m; the other axis, force, speed and acceptance limits
are unchanged. Profile travel must remain within the authored geometry envelope
and include the zero configuration. These model changes produce a new model and
mechanism-profile identity; prior artifact tuples do not qualify this revision.

Observed native evidence:

- Three separate explicit calibration bodies are lifted simultaneously: A1 and
  L1 each 10 kg, S1 5 kg. Their bases are constrained by disclosed calibration
  stand welds; the measured tool loads exceed 90 N, 90 N and 45 N respectively,
  and every body rises more than 0.18 m. These are calibration payloads, not
  additions to campaign inventory or mobile stability qualification.
- In the unchanged 28-part CAD inventory, wheeled A1 physically lifts original
  `solar-01.mast` using its rotated side-facing grasp, returns it to observed
  floor support on cancellation under the same execution ID, releases and
  observes the required stable interval before local `STOPPED`.
- An attempted approach to original `solar-01.rail` correctly stopped on actual
  contact with neighboring `solar-04.mast`. That rail requires prior stock
  clearance or a different collision-free path; the failed attempt was retained.
  The test does not imply all stock is directly accessible in arbitrary order.

Raw development failures, successes and the final frozen full mechanism
regression are in `evidence/oriented-payloads/`. Development logs were copied
after execution; the final receipt separately contains argv, exit status and
matching before/after source hashes. Standards/Spec independent review and
combined root gates are still delegated to the coordinator. World wiring,
canonical execution/custody, cooperative lifting and assembly are not yet present.

## Optional World integration slice (2026-09-17)

`World(..., mechanisms=trusted_mechanisms, support_targets=...)` now composes the
mechanisms before its single native compilation and runs their controller every
native tick. `submit_mechanism`, `mechanism_status`, `cancel_mechanism`, and
`mechanism_observation` expose bounded trusted-native dispatch and measured local
state. These methods confer no canonical authority. Drive and manipulation share
execution-ID collision checks and mutually exclusive worker ownership; a held or
unknown grasp prevents new drive work. Admission also requires a stationary base.

Controller control/equality changes invalidate World's cached forward state.
World validates wheel command/torque limits only for wheel motors and validates
mechanism efforts against each physical axis bound. Evaluator wheel arrays retain
their original units and 14 entries; mechanism joint/tool/effort observations use
the separate accessor. A World fault marks active mechanism custody unknown and
zeros controls. Private native cuts include bindings, source/profile digests,
execution phases, attachments, destinations and bounded-controller target state.
This is an export, not a claim of enabled-state restoration.

The integration preserves matched native work samples before `mj_forward`.
An enabled mechanism world refuses the original wheel-only energy profile as
`UNACCOUNTED_ACTUATOR`; the focused test explicitly binds all 35 motors in its
own derived profile and compares actual lift energy with a separate native
full-pipeline integration. Coordinator retains ownership of campaign energy and
manifest activation. No shared campaign profile, gateway or wire codec was changed.

World-seam checks cover real lift motion, shared busy/idempotency boundaries,
nonfinite fault retention, observation tick alignment, complete 35-actuator energy
accounting, and an actual original CAD pickup/cancel/release with all 70 bodies
through the cached construction path. The CAD commissioning fixture declares a
new initial robot pose and matching stock/profile digest; the 28 parts and CAD
shapes remain unchanged. Raw logs and frozen receipts are under `evidence/world/`.
Root gates, independent review and canonical/LIVE construction remain outstanding.

## Cooperative original-panel slice (2026-09-17)

`CooperativeManipulationCommand` admits an ordered A1/L1 pair, distinct frozen
CAD grasp indexes and one original execution ID. Both worker/part reservations
are installed only after both admissions pass. Hashed `__coop.*` participant IDs
are private controller state; public status retains the original ID and ordered
worker pair. A direct solo command cannot take over a paired grasp.

Both actual grasp pose/contact/relative-speed predicates must hold at the same
native boundary before two predeclared lifting connectors activate. Both arms
then track one common part-space target, limited to 0.1 m/s translation and
0.3 rad/s rotation, advanced only while both tools remain within tracking bounds.
The disclosed feedforward allocation is 50/50; measured loads are not assumed to
match it. Each tool must observe more than 40 N before HELD; each actual tool
force magnitude is continuously checked against 108.1 N (10 kg static payload
plus 10 N tool/deadweight margin). Loss of either connector or measured overload
halts common motion and retains both custody claims as UNKNOWN.

Placement and cancellation share supported lowering. Both workers must reach the
placement barrier before lowering, and both observed-support/low-speed predicates
must hold before simultaneous connector release. Release remains unverified
until the original part satisfies the stable support interval. No part is
parented to a leader, teleported, replaced or removed.

The first paired fixture exposed real A1/L1 crossbar contact. The authored
crossbar geometry was reduced from 0.90 m to 0.80 m, matching its +/-0.4 m travel,
so the original 0.90 m-spaced panel grasps can be handled without the bars touching.
Collisions, effort caps, payload limits and acceptance tolerances were retained.
This is a new synthetic model/profile tuple requiring its own qualification.
The commissioning fixture places both wheeled workers south of original
`solar-01.panel`; it does not prove autonomous navigation or arbitrary stock access.

Development evidence observed the original 16 kg panel lifted about 0.20 m by
both arms, with measured tool loads around 85–87 N each, moved to a named floor
support, and separately returned to original support on cancellation. Explicit
connector loss and a downward native-force disturbance retained UNKNOWN rather
than fabricating a release. Invalid pair/grasp requests refused before controls.
Raw failures and final frozen receipts are in `evidence/cooperative/`; compressed
private evaluator trajectories sample all joint states, wheel controls, contacts,
pair actuator efforts, tool wrenches and constraint activity every 100 native ticks,
with additional fault samples where noted. They are sampled histories, not a
claim to retain every 2 ms solver step.

Independent review, root gates, gateway/canonical custody qualification, assembly
latches, inspection and full-demo LIVE acceptance remain outstanding. Assembly
support is not implied by floor placement; current SupportTarget accepts static
supports only.

Frozen cooperative qualification: the pre-format tuple passed all 5 cooperative
cases (175.241 s) and all 18 mechanism/World regression cases (147.400 s), with
matching before/after source hashes; those receipts and traces are retained in
`evidence/cooperative/prior-raw-profile/`. After canonical JSON formatting, the
current profile passed all 5 cooperative cases (165.212 s) and 6 focused
profile/World checks (29.378 s), again with matching source hashes. The final
mechanism-profile raw SHA-256 is
`3828591840edae07b9aa1b40b3964ba4bc5522a1ee3525499d60d2673e3abfb8`.
Scoped Ruff check/format and `git diff --check` passed. Root fmt/lint/test and
independent two-axis review are deferred to the coordinator's combined revision.

Integrated evidence storage: the eight cooperative trajectory gzip streams are
stored as ordered, lossless 4 MiB chunks to satisfy the repository's 5 MiB
per-file scan bound. `evidence/cooperative/trace-chunks.json` records each original
size/SHA256 and each ordered chunk's size/SHA256. Concatenate the listed chunks
in order to reconstruct the original `.jsonl.gz`, verify its original SHA256,
then decompress normally. All eight were reassembled byte-for-byte before the
large working-tree copies were removed; original Git blobs remain in commit
`1f6dbf69`. No samples, precision, or failure traces were discarded.

## Delayed cancellation ownership repair (2026-09-17)

Independent review found that old pickup executions retained HELD status after
later placement. Once a newer pickup reached HELD and left the active-motion map,
a delayed cancellation of the old pickup could incorrectly reactivate it against
new custody. Actual native pickup/place/pickup sequences reproduced this for both
single-worker and paired manipulation (`evidence/stale-cancel/red.log`, two
expected failures, 108.279 s).

The controller now retains the latest admitted execution per worker separately
from currently moving executions and exports it in the private checkpoint.
Cancellation checks that ownership before mutation; paired cancellation checks
both workers before changing either. Exact retries do not reacquire ownership.
The regression also checks that refusal leaves checkpoint state unchanged and
that cancellation of the current grasp remains admitted. This is a cancellation
repair, not enabled-state restoration or canonical ownership acceptance.

Frozen repair checks: both native stale-cancel regressions passed (109.484 s);
the existing single and paired supported-cancel paths plus all five World seam
tests passed (7 tests, 103.327 s). Before/after source hashes matched in both
receipts. Scoped Ruff check/format and diff checks passed. Profile bytes did not
change. Root gates and independent finding closure belong to the combined
coordinator revision; no root test result is claimed here.
