# SW-16 — empty north corridor clearance

This bounded route correction follows source-v1 SW-16/SW-18 and
SIMULATION_AND_SERVICE §2: navigation still uses finite approved waypoints,
real proximity/contact stops and the installed robot footprint. It does not
change CAD, collision geometry, sensors, controllers or physical limits.

The original-start source `6e6835f2` completed five original parents, then
stopped during the sixth parent's fourth-index empty approach at tick 683660
(observed paused tick 683700). That 114-stage prefix/contact negative remains
in `v11-five-parent-contact-negative`; the retained World has not been reset.
A read-only query found the installed A1 battery bracket 1.472 mm from the
static `north-post--3`. A separate local public-command reproduction, starting
at the failed leg's preceding pose, measured actual bracket/post contact of
150.823 N and 134.515 N before the same CONTACT_DETECTED stop (17.976 s).
The mounted pack remained qualified. This establishes an external collision,
not a reason to ignore the installed pack or alter the proximity filter.

New immutable full-v12 changes the authored empty north corridor from Y=9.8 to
Y=9.5 when departing a northern worksite east of X=-4.5. The analogous mast/rail
approach uses the same corridor. Original stock, all 34 parents/96 requirements,
final targets and non-navigation trajectories/bounds are unchanged. The first
five parents' 110 stages are exactly unchanged. Later zone names are regenerated
because the corrected corridor introduces a distinct waypoint; target poses and
limits of the loaded stages do not change. Full-v11 remains registered and its
bytes are untouched. The scene package is regenerated from actual native body
geometry; GLB binary geometry and static RAD remain unchanged.

The regression uses public World submission/status with A1 commissioned at the
preceding solar-03 base final robot pose; this is a local route test, not a fresh
original-start acceptance. The original route failed in 51.362 test seconds.
The correction completed all ten approach stages in 107.409 seconds. The frozen
v12 native rerun also passed the ten stages; its 12-case batch took 117.920
seconds but failed the scene-import case because the material initially used
unformatted rather than imported canonical manifest bytes. That failure remains
retained. Correcting only the declared imported scene digest yielded all 11
route/material/geometry/import checks passing in 7.764 seconds. No native check
was bypassed. The asset generator's first missing Node module failure is also
retained; using the existing locked dependencies completed export.

Exact commands/logs, source pins and compressed/raw hashes are in
`tests/swarm/full_material/evidence/v12-north-corridor/receipt.json`. Original
logs were secret-scanned before lossless compression. No private checkpoint
arrays are committed. Both review axes and root fmt/lint/test remain pending at
this source checkpoint. Fresh full-v12 original-start, canonical full-parent,
whole-goal, service integration and LIVE acceptance are not claimed. No policy
or operative dispatch was activated.

## Fixed source gates and retained diagnostic

Both independent axes closed `1998829e...2d50a49c` without a blocker. Fixed
`2d50a49c` passed `just fmt` in 8.55 seconds and `just lint` in 176.85 seconds.
The first formatter attempt refused to purge a linked dependency directory;
the symlinks were moved out intact, then the existing lockfile was installed
offline into this checkout. Source and dependency declarations were unchanged.
The full root test and fresh original-start v12 native route remain running.

Before any further movement, the original paused tick-683700 World's complete
native model/state/metadata cut was exported read-only and retained privately.
A separately authored diagnostic used the same 6e source/profile and an existing
installed eastward waypoint, with a new command ID and unchanged 5000-tick /
0.45 m/s bounds. The initial turn itself contacted the post: FAILED at 684390,
observed at 684400, after 2.592 seconds. No later command ran; the World is paused.
This negative is not v12 qualification or a canonical retry. It does not replace
the original failure. No geometry, pose, controller or profile was reset.
`v12-north-followup/receipt.json` retains the script, public frames/events, cut
hashes (not private arrays), setup failure and fixed static gate logs.

## Fresh continuous original-start prefix

The unchanged `2d50a49c` source was started from all original stock and robot
poses with the exact installed v12 material. The retained snapshot now contains
five completed original base parents and 121 completed native stages. The fifth
base finished at tick 671,600, 2,721.015 wall seconds. The sixth parent then
passed the original north-post failure region along its authored 9.5 m northern
corridor under the unchanged proximity/contact guards. This is a fresh continuous
run, independent of the earlier paused v11 diagnostic. The World remains active;
later assemblies and final goal evaluation are still pending.

S1 also completed the original C1 battery exchange in that same World while A1
continued the fourth parent. At observed tick 491,600 the old pack was physically
supported in `depleted-1` with 19.620 N; the installed spare had 71.088 N actual
bay contact, valid active latch, and 0.000000215 m residual. C1 completed the real
lift postcheck and departed 0.7986 m. Old pack energy remained 5.62648 Wh and the
replacement retained 449.71839 Wh after actual draw. Native accounting is labelled
private evaluator diagnostic and was never provided to an agent.

The append-only snapshot packet is
`tests/swarm/full_material/evidence/v12-continuous-prefix/receipt.json`. It
preserves the exact current event/log prefixes, qualification script and source
inventory; all 106 source hashes still match the frozen checkout. This confirms
native prefix and concurrent service feasibility only. Canonical execution,
provider/LIVE participation, later route stages, final evaluator and full root
gates remain unqualified here.

## Completed six-base prefix and first mast stop

The same original-start v12 run then completed all six original base parents;
`solar-04.base` finished at tick 802,200. The run completed 143 stages before
`solar-01.mast-s14-A1-navigate` failed with `CONTACT_DETECTED` at tick 839,610.
The World was observed and left paused at 839,700 after 3,305.162 wall seconds.
The concurrent battery exchange remained complete. No later motion or physics
advance is claimed.

`tests/swarm/full_material/evidence/v12-six-base-mast-stop/receipt.json` preserves
the full event/log prefix, presentation frames, unchanged 106-source inventory,
qualification script and read-only contact inspection. A complete private native
cut was saved locally; only its hashes/sizes are archived, not private state
arrays. Post-stop inspection found the low empty tool within 2 mm of the original
mast but no remaining foreign contact at that later tick. The exact earlier
contact pair remains a focused-reproduction question; proximity alone does not
establish it. Original stock, controller guards and limits remain unchanged.

This is a six-base native prefix with successful concurrent service and a real
seventh-parent failure, not full construction or canonical acceptance. The
previous five-parent snapshot and earlier v11 negatives remain unchanged.

## Full root gate result

The unchanged v12 source `2d50a49c` completed `just test` with exit 101 after
3,279.14 seconds. The terminal Homewalk native-consent suite passed ten cases
and failed two independent document-hash cases. The exact original log is
retained in `v12-root-consent-failure/receipt.json`; this is a root-gate failure,
not a new physics conclusion. The separately reviewed fixture correction in
the combined release is not retroactively attributed to this run. Earlier
format/lint passes and the six-base native prefix keep their original scope.
