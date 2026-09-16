# Native base-physics qualification

This is an explicitly bounded early SW-05/SW-06 slice. It implements actual
wheel-driven motion in one MuJoCo world; it does not mark either task or G1 DONE.
The parent assignment permits this slice before full campaign dependencies are
complete. SW-03 is the viewer task and SW-08 is reservation work; neither is
claimed complete by the physics module.

The source contracts are [SW-05/SW-06](source-v1/TASKS.jsonl),
[simulation and service](source-v1/SIMULATION_AND_SERVICE.md), and the time,
transport and observation boundaries in [INTERFACES](source-v1/INTERFACES.md).
The relevant acceptance cases remain governed by
[ACCEPTANCE.jsonl](source-v1/ACCEPTANCE.jsonl), not by the unit-test count.

## Implemented seam

`engram_swarm.sim.World` owns one `MjModel`, one `MjData` and one 500 Hz clock.
All seven free bases and 14 driven wheel joints coexist. Controllers run at
50 Hz. Each step applies wheel servo controls then calls the native integrator;
there is no assignment to base qpos, pose teleport or replacement world per
robot. Native forward evaluation refreshes current sensor outputs without
advancing the clock. The native APIs are described in the
[MuJoCo simulation reference](https://mujoco.readthedocs.io/en/3.3.7/APIreference/APIfunctions.html#main-simulation);
their installed MuJoCo 3.13.0 bindings were inspected and exercised directly.

```python
world = World(run_id, epoch=1, profile=load_profile(),
              static_scene_mjcf=verified_recipe_text,
              static_scene_sha256=recipe_sha256)
world.submit(MotionCommand(execution_id, robot_name, "navigate", "work-c1",
                           max_duration_ticks=15000, max_speed_m_s=0.6))
frame = world.step(10)
own_sample = world.observe(robot_name)
status = world.cancel(execution_id)
```

`robot_name` is a trusted UUID-to-profile mapping supplied by the coordinator.
An agent submits a canonical registered robot UUID to the gateway. These Python
methods are not model tools. The gateway owns current authority, admission,
durable command identity, fences, source signing and event/outcome integration.
The world is single-thread-owned; callers must serialize its operations.

The same execution ID and command returns its retained status, including after
a native fault. Changed arguments conflict before controls change. A robot with
an active execution rejects another command. C3 rejects ordinary commands.
Navigate, park and internal hold use named profile targets or a zero-motion
hold. Park additionally checks heading. Local `COMPLETED` means measured local
conditions, never a canonical verified effect.

Cancellation preserves the original execution ID and first reports
`STOP_REQUESTED`. `STOPPED` requires zero commanded motion plus measured low
linear/yaw speed for a full 100-tick window. Obstacle/contact/deadline stops
similarly brake, then report `FAILED` with their cause. No elapsed-time-only
success path exists. A stop that remains unachieved for 2,500 ticks faults the
world and makes active execution status `UNKNOWN`.

The base setpoint caps are 0.65 m/s and 0.8 rad/s; slew limits are 0.6 m/s² and
1.6 rad/s². Wheel controls are limited to 8 rad/s and native servo force to
18 N·m. Separate measured transient limits are 1.3 m/s and 2.4 rad/s, with a
base-center pad and height envelope. This distinction does not claim physical
velocity follows a setpoint without transient error. Completion tolerances are
0.06 m, 0.06 rad when parking, 0.025 m/s and 0.06 rad/s.

Nonfinite state, native warnings/exceptions, exceeded actuator/motion bounds,
clock divergence and stop timeout latch a fault. Active statuses become
`UNKNOWN`; new commands, observations and further stepping are rejected. The
module does not reset native state or claim the stopped simulation is a verified
physical stop. A new epoch/recovery policy belongs to the coordinator.

## Scene, visual and observation separation

For the composed run the module consumes the entire hash-verified static
worldbody from `authored-worksite-v1/scene.xml`. It permits only a bounded,
opaque, axis-aligned static-box recipe with matching timestep, gravity, floor
dimensions and declared barrier. Includes, files, meshes, plugins, dynamic
bodies, actuators, contact/equality overrides and collision-disabling attributes
are rejected. Native physics therefore uses the same 22 static boxes as the
authored Gaussian/GLB worksite. Scene package admission remains the gateway's
responsibility; the static recipe hash belongs in its frozen configuration.

The standalone test default is a distinct authored-pad scene: a 30×22 m floor
and the declared barrier, without the full worksite walls. It is not substituted
for the composed scene in the recorded qualification. Low-obstacle and native
fault tests use explicitly labeled test profiles/callback fault injection.

`WorldFrame.presentation` contains the 21 named body poses for the trusted
renderer. `World.visual_geometry()` supplies compiled local primitive transforms.
[The robot export](../../../demo/swarm/robots/g1-visuals.json) binds those names,
dimensions and colors to the native model. WorldFrame also collects per-robot
samples for trusted transport; a worker must receive only its own admitted
sample. `World.evaluator_snapshot()` is separately labeled `PRIVATE_EVALUATOR`
and returns immutable copies of native state, controls, contacts and inertias.
It must never be placed in worker context or treated as worker observations.

Own-base ideal pose/rate, wheel encoders, three bounded rays, and local contact
counts/force are actual native measurements with a declared zero-noise sensor
profile. The contact field is aggregate normal force including support contacts;
it is not an impact-only measurement. Counterpart geometry identities are
private evaluator data. No arbitrary object lookup or global robot query is
provided to the worker interface. See [model provenance](../../../demo/swarm/robots/README.md)
for every mechanical and sensing abstraction.

## Reproduction and retained evidence

Use the repository's locked Python 3.12.13 and MuJoCo 3.13.0, installed into this
worktree's own `.venv`. The coordinator owns root lockfile/toolchain changes.
The cached setup command used was `uv sync --frozen --offline --group swarm
--group conformance --group ci --group docs` through `scripts/mise.sh`, with
`ENGRAM_TOOL_CACHE_DIR` and `ENGRAM_MISE_ROOT` pointing at the existing pinned
Engram cache and explicit trust for this worktree's `mise.toml`.

```bash
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python .venv/bin/python -m unittest discover \
  -s tests/swarm/physics -p 'test_*.py' -v
.venv/bin/ruff format --check python/engram_swarm/sim tests/swarm/physics \
  demo/swarm/physics/qualify.py
.venv/bin/ruff check python/engram_swarm/sim tests/swarm/physics \
  demo/swarm/physics/qualify.py
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python .venv/bin/python \
  demo/swarm/physics/qualify.py \
  --scene-mjcf demo/swarm/assets/authored-worksite-v1/scene.xml \
  --scene-sha256 5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b \
  --output /tmp/engram-swarm-physics-qualification-new
```

The output directory must be new. The qualifier retains the composed MJCF,
reproducible robot visual export, every control-tick private native/sensor/
presentation snapshot and a summary with source/artifact SHA-256s. It uses one
world throughout concurrent drive, park, obstruction braking and cancellation.
It invokes no model or database. The source worksite assets are owned by the
viewer slice and must be integrated before running the repository-relative
composed command. Initial qualification read the same recipe from its isolated
viewer worktree, with the exact path and exit/stdout/stderr in the receipt.

The checked-in [qualification evidence](../../../demo/swarm/physics/qualification-evidence.json)
records the executed final checks and composed-run summary. The separate
[development receipts](../../../demo/swarm/physics/development-receipts.json)
retain the observed red/green progression; they are not one frozen-head acceptance
claim. Large private trace artifacts remain at the recorded local paths and
hashes. They contain synthetic simulation data only.

Observed final results: 15 native tests passed; narrow Ruff format/check passed.
The composed run completed 11,920 ticks (23.84 simulated seconds) with 1,192
control-tick samples. C1 and C2 both moved above 0.2 m/s in 346 of those samples,
then reached their targets and measured stop conditions. C2 subsequently parked
at the requested heading and stopped a cancelled execution under its original
ID; C1's blocked route reported `FAILED/OBSTACLE_DETECTED`. Peak sampled motor
torque was 8.169734 N·m and base speed 0.609861 m/s. C3's settling displacement
was 0.00000737 m. The private trace is 36,001,184 bytes, SHA-256
`fa517e16b66905d8a94e72877fda5a2fc7922fbcb3ed8a584e4652c7929b1f5c`.
These figures are observations from this synthetic native run, not performance
benchmarks, hardware qualification or a canonical mission success claim.

`just fmt`, `just lint` and `just test` are deliberately not run by this bounded
subtask: the coordinator explicitly owns them on the combined integration head.
No Cargo build, shared target, shared virtualenv mutation, model inference,
database access or external application runtime was used by this slice.

## Review and remaining acceptance

Standards review against fixed base `638c43803b7f46fc9e042530c212c2572db555bb`:
only assigned physics/model/test/report paths change; dependencies and generated
wire files remain untouched. Public/internal/private interfaces are documented,
native failures and stale command reuse have retained tests, source hashes and
original-asset licensing are recorded, and the delivery commit carries DCO
sign-off. Root gates and combined runtime checks remain coordinator work.

Spec review against the exact source task blocks: the bounded base objective
has native evidence. A03 has partial coordinate/collider evidence, A04 has
local sensor evidence, and A08 has real simulated concurrency evidence. These
are not full A03/A04/A08 acceptance: rendered overlay, complete visibility tests
and LIVE model/coordinator attribution belong to integration. A05 LIVE is not
run by this slice. Arms/lifts, stock/packs/modules, connectors, payload/reach,
energy/wear/service, dynamic navigation revisions, durable reservations,
restart/restore and the independent canonical effect verifier remain absent
from this module and unqualified. No task or campaign status is promoted.

Both review axes were performed locally because the parent explicitly prohibited
further subagents. The integrating coordinator must retain its independent
review and exact combined-head checks. There are no fixture-only ownership or
authority routes in this physics API; omission of canonical integration is an
explicit remaining gate, not an alternate acceptance path.
