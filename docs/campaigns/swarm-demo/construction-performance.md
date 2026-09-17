# Construction World stepping qualification

This bounded SW-06 correction starts at `9cb914f62ec55905583eb59dea145758a2a390ed`
on `task/SW-06-construction-rtf`. It changes only redundant native calculations
in `World.step`; [construction qualification](construction-qualification.md)
continues to own the CAD/model/contact claims. No campaign task becomes DONE.

The exact objective is construction stepping at the gateway's ten-tick cadence
with RTF at least 0.9, preserving observations, native state and physical bounds.
[SIMULATION_AND_SERVICE](source-v1/SIMULATION_AND_SERVICE.md) §6 prohibits hiding
failures through disabled collisions, changed physics or loosened acceptance.
All geometry, masses, inertias, apertures, collision prisms, 500 Hz dt, controller
limits and command durations remain unchanged.

## Measured cause and correction

The original single-tick probe measured 0.4805 RTF. Its cProfile sample spent
0.182 seconds in `mj_step` and another 0.182 seconds in `mj_forward`, out of
0.406 seconds for 100 steps. The second call refreshes contacts and sensors at
the newly integrated state; the next `mj_step` was recomputing that same state.

The pinned [MuJoCo 3.13.0 forward implementation](https://github.com/google-deepmind/mujoco/blob/3.13.0/src/engine/engine_forward.c#L1700)
defines the position, velocity, acceleration and integration stages. The
correction keeps the post-integration full forward pass. For construction only,
when inputs are unchanged, the next tick uses the already-computed acceleration
with the same implicitfast integrator. Changed controls run `mj_step2`, which
refreshes actuation, acceleration and constraints before that integrator.
Position, velocity, acceleration and Engram's existing finite/bound checks stay.

The first step and every step with an installed native input/sensor/contact
callback retain the original full pipeline. Callback use also invalidates the
cache for the next step. The private cache records controls only after a complete
successful forward/check. World currently changes no other native inputs through
its public API; any future force/state mutation API must invalidate this cache.
`construction=None` keeps the original execution path. No native thread pool was
added: its isolated probe was insufficient, and pipeline reuse meets this
bounded objective without extra threads.

## Observed results

These are local Apple Silicon measurements on the installed pinned Python
3.12 / MuJoCo 3.13.0 / NumPy 2.5.3 environment. They are not a hardware benchmark
or a guaranteed throughput floor under other host loads.

| Actual command | Simulated / measured stepping time | RTF | Result |
|---|---|---|---|
| Original two-robot route, 0.6 m/s, ten ticks per snapshot (08) | 10 / 19.1737 s | 0.5215 | FAIL below 0.9 |
| Same route after correction (10) | 10 / 10.0399 s | 0.9960 | PASS |
| Canonical G1 speed 0.65 m/s, same 5,000-tick duration (12) | 10 / 10.1210 s | 0.9880 | PASS |

Measured time includes `World.step` and its complete returned snapshot, but
excludes the test's trace serialization, startup, gateway transport, DB and
model work. Two seconds of initial settling precede command acceptance at tick
1,000. At 0.6 m/s both commands complete at tick 5,220: 8.44 simulated seconds
after acceptance. At 0.65 m/s C1 completes at tick 5,010 and C2 at 5,020: 8.02
and 8.04 simulated seconds. No wall-clock gateway lease was exercised; these
numbers do not establish successful dispatch before its unchanged ten-second
expiry. A one-tick-per-snapshot exploratory reuse probe reached only 0.847 RTF;
the passing throughput claim applies to the actual ten-tick gateway cadence.

The before/after 0.6 m/s route has identical 500-frame public trace SHA-256
`741d31a7e7494d95519855211d2a572075d261aeb5448c19a97b2ed92dd5ca68`
and final complete integration-state SHA-256
`261e93c244d1e3a0050f2483fa90d59686843a7dee8dbff8bc440b8379664fa5`.
The separate detailed moving probe also matches its full native evaluator/contact
trace SHA-256 `b80e5565c97370d8499dad85046d19628ca67538fb081f2f357b373efb03e9e0`.

The independent MJB/state regression executes the original MuJoCo full pipeline
beside World through changing controls and cancellation. It checks exact qpos,
qvel, qacc, actuator force, public robot position, every contact distance/force,
and the final complete integration state. A construction callback exception
still latches UNKNOWN and refuses further observation. All 25 focused native
physics tests passed (27.897 seconds test time / 29.672 seconds command time),
including original geometry/mass/inertia/aperture and fault tests.

Construction model SHA-256 remains
`240de501f2562888f377d19ec14b7277040cb3e45ed6832ca091484929a02a5b`;
typed profile remains
`6c0ca0d01f77e5fd5e466080bc863685dd8df27db88cdfd58b6f75d900eae620`.
The unchanged null-construction G1 model hash is covered by the native suite.

## Reproduction and evidence

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.:python:gen/python .venv/bin/python \
  -m tests.swarm.physics.benchmark_construction --output /tmp/new-construction-rtf
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.:python:gen/python .venv/bin/python \
  -m unittest discover -s tests/swarm/physics -p 'test_*.py' -v
.venv/bin/ruff format --check python/engram_swarm/sim/world.py \
  tests/swarm/physics/test_construction.py tests/swarm/physics/benchmark_construction.py
.venv/bin/ruff check python/engram_swarm/sim/world.py \
  tests/swarm/physics/test_construction.py tests/swarm/physics/benchmark_construction.py
```

The benchmark output must be new and exits nonzero below the requested RTF.
The review packet retains the failing baseline, exploratory hypotheses,
source-bound red/green commands, output hashes and source preimages. Private
native state is qualification evidence, never worker/model input. No dependency,
contract, profile, source-policy or approval changes are made. Root fmt/lint/test,
independent review and integrated gateway lease qualification remain coordinator
work; no LIVE, G1, G2, manipulation or canonical Outcome acceptance is claimed.

The [review packet](evidence/construction-performance-review-20260917.tar.gz)
and [hash manifest](evidence/construction-performance-review-20260917.json)
retain this source-bound evidence. Scoped Ruff format, Ruff lint and diff checks
also passed (receipts 13–15). The exploratory probes are labeled separately from
the command receipts that snapshot source bytes before and after execution.
