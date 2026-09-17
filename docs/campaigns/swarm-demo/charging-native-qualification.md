Contact-gated native charging qualification — 2026-09-17

Bounded SW-20 native slice on base 5064b74f, task/SW-20-contact-charging.
Source: source-v1/TASKS.jsonl SW-20, dependencies SW-15/SW-19, and
source-v1/SIMULATION_AND_SERVICE.md sections 2–4. Coordinator owns integrated
review, root gates, canonical admission and ledger; this is not task DONE.

World accepts a trusted EnergyProfile and ChargingLayout. Public native calls are
submit_dock(DockCommand(execution_id, robot_name, charger_id,
max_duration_ticks, max_speed_m_s, target_soc)), dock_status(id), cancel_dock(id).
Motion and manipulation share robot exclusion and execution-ID uniqueness with
docking. Exact retries return current original status; old cancellation cannot
cancel a replacement. Unknown docking retains local station/robot exclusion until
explicit cancellation. Cancellation releases local exclusion and removes the latch;
UNKNOWN deliberately does not prove physical stopped-state or canonical release.

The pinned energy-charging-v1.json supplies existing ten finite packs, seven
connector ports, two stations with 2400 W input, 90% efficiency, taper starting at
80% SoC, charge permitted at 0–45 C and linear thermal derating above 40 C.
charging-v1.json fixes two native station poses and tolerances. Synthetic energy
runs at the disclosed existing 10x multiplier. Pack thermal model uses 10000 J/K,
1 W/K cooling toward 25 C, and charge inefficiency as pack heat. This simplified
model omits discharge heating, ambient dynamics and hardware calibration.

A bounded final-approach wheel controller aligns actual robot/station connectors.
Only observed physical contact, yaw <= 0.06 rad, lateral error <= 0.025 m,
speed <= 0.02 m/s, yaw rate <= 0.05 rad/s, and <= 0.005 m site residual permit
activation of a predeclared site-to-site connector weld. The weld's target is the
fixed approved mate, not an arbitrary relative pose. This is an explicitly modeled
connector latch; no runtime qpos or energy setter exists. Connector constraint is
not a hardware connector certification. A bare-contact prototype bounced apart;
that failing native run is preserved in world-first.txt.

Each native tick captures matched actuator work and start contacts before the
existing final mj_forward. After that single forward, fresh end contact, alignment,
speed and active latch also gate power. Energy additionally requires both contact
samples; stale start-only contact cannot charge after a within-step disconnect.
No second forward is added. Cumulative charge input/loss and draw histories remain
monotonic. Thermal headroom bounds charge heating across the whole accelerated
interval, including passive warming. Capacity spill and exact energy balance retain
the original accounting semantics. Completion uses the public estimated SoC minus
its declared error bound; deadline, lost latch/contact and physics faults are
UNKNOWN and refuse further charge. Checkpoints include profile/layout contents and
source hashes, commands/statuses and all pack accounting; energy-enabled restore
remains unsupported as before.

Evidence: evidence/charging-native-20260917/. Initial boundary and thermal red
outputs record the absent sample seam/thermal fields; world-first records actual
contact instability. Final qualification: 34 tests PASS in 16.802 seconds. These
include existing 15 energy and 8 World-energy tests plus 11 new boundary/World
charging tests: real approach/contact/net gain, remote and misaligned zero charge,
station exclusion, exact retry, cancellation and replacement isolation, lost latch,
observed target completion, motion/ID exclusion, within-step disconnect, taper/hot
pack and passive heating ceiling. Ruff lint and format checks pass; git diff --check
passes. native.json pins source preimages and a measured 2000-tick docking run:
3.6133333333333217 Wh input, 2.9717048487412256 Wh net energy gain; after cancellation
100 more ticks add no input. Native MuJoCo 3.13.0. No LIVE/model calls.

Exact narrow test command (managed environment, from worktree):

```
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
PYTHONPATH=.:python:gen/python ./scripts/mise.sh exec -- \
/Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -B -m unittest \
tests.swarm.energy.test_energy tests.swarm.physics.test_energy_world \
tests.swarm.charging.test_boundaries tests.swarm.charging.test_world -v
```

Remaining acceptance: canonical charger reservations, charging Skill/Execution and
observation transport, route-to-station collision-aware planning, public charging
status/temperature transport, replan after UNKNOWN, low-energy feasibility gate,
full-scene accessibility of every robot/station, concurrent two-station campaign,
service pack charger and physical swap. The final approach is not a global route
planner. Local exclusion is not canonical reservation authority. The profile is
opt-in and not enabled in the gateway by this commit. No full SW-20, service,
hardware, full campaign or LIVE acceptance claim. Root fmt/lint/test were not run
in this isolated lane per coordinator instruction; integrated gates remain with
coordinator. Initial `mise exec -- ruff` lookup failed because Ruff is supplied by
the qualified shared physics venv; explicit managed venv invocation passed.
