# SW-06 / SW-10 own articulated proximity — 2026-09-18

The original-start full-v10 run placed three bases, then A1's fourth parent
stopped with OBSTACLE_DETECTED. The forward ray hit its own arm.pitch at
0.72544 m; the adjacent rays saw the north wall and no external contact was
present. Exact failed run and completed concurrent battery-service evidence
are retained in `41470495`; no fourth placement or full-goal result is claimed.

## Diagnosis and bounded correction

The public seam is World.observe, as required by SW-06 bounded proximity
controllers and SW-10 declared public sensors. Ranked hypotheses after the
one-second RED reproduction were exact-body exclusion omitting articulated
links, an incorrect ray frame/height, and stale transformed geometry. Fresh
native forward plus independently known foreign robot geometry isolated the
first cause: the native ray returned the self arm at 0.72542355 m instead of
the foreign L1 chassis at 1.59 m.

[MuJoCo 3.13.0 engine_ray.c](https://raw.githubusercontent.com/google-deepmind/mujoco/3.13.0/src/engine/engine_ray.c)
uses an exact geom-body comparison for bodyexclude. Its public per-geometry
mesh and primitive intersection functions support a nearest foreign-hit
fallback. The new helper uses the ordinary native ray first and falls back
only when that first hit belongs to the robot's own articulated root. It
retains native material visibility, exact shape intersections and nearest-hit
ordering. No geometry, collision group, pose or contact state is changed.
Free packs and carried CAD bodies remain foreign geometry. Nonfinite or
unsupported ray geometry fails closed. The caller includes static bodies and
all geom groups, matching the original sensor invocation. No source algorithm
was copied; MuJoCo is the existing Apache-2.0 dependency.

Only the immutable full-v11 tuple opts in to
`engram.swarm.ideal-own-subtree-rays-contact.v2`. Older tuples keep their
original exact-body sensor behavior. The public sample and private checkpoint
bind the new sensor identity, and the retained-cut implementation inventory
includes proximity.py. This does not claim old-checkpoint restore compatibility.
Routes, original stock, final CAD targets, actuator/force/speed/deadline limits,
contact stops, 34 original parents and 96 requirements are unchanged.

## Evidence

The first reproduction failed in 1.205 seconds. A separate compatibility RED
caught accidental global behavior change, then passed with the explicit tuple
option. Final sensor/scene/material/route checks passed 19 tests in 17.443
seconds. They cover a foreign robot and actual CAD mesh behind the own arm,
the recorded stop's real north wall, unchanged side rays, a nearer foreign
obstacle, nonfinite geometry stopping controls, public/checkpoint identity,
old-profile behavior, actual asset import/tamper rejection and original goal.
Direct fixture pose injection is disclosed sensor regression setup, not
positive controller or construction evidence. Fifteen unchanged native World
tests also passed in a prior combined invocation; that invocation separately
caught a stale new-scene digest, fixed before the final checks. Initial asset
export lacked the existing Three.js dependency link; the failed output was
retained outside the repo and the export rerun with the existing locked cache.

One thousand observed own-arm sensor reads took 0.392906 seconds, versus
0.066612 seconds for the old exact-body readings on this fixture. This is a
bounded sensing-cost diagnostic, not whole-run throughput evidence. Eleven
original log gzip/raw hash pairs are verified in
`tests/swarm/physics/evidence/own-rays-v11/receipt.json`.

Profile: `92dbfd2ded862af1927ee02fb09abea0fe3f7b50ded9b7c3081c106fbadc7e8f`.
Tuple: `4e14df22ef981ca13dd7e4e1608a751cc4beb4d01844eba4dc9296fefc824907`.
Imported scene: `eca0d9c8d169dd577ab1f83ac60037d94f65d883b6188f04d54158df2e9a5753`.

Ruff checks and git diff --check passed. Root fmt/lint/test and independent
review remain coordinator integration gates. Fresh original-start full-v11
route, canonical effects and full-goal acceptance are pending. No LIVE call,
operative policy activation, changed approval, model call or hidden evaluator
success is part of this slice.

## Review correction: finite foreign rotations

Independent Standards review of ea470304 found that the fallback validated
foreign positions, bounds and sizes but omitted geom_xmat, which native
per-geometry intersections consume. Injecting NaN into the foreign L1 chassis
rotation made the public sensor return clear space. The exact regression first
failed in 1.291 seconds. Adding that matrix to the existing finite-input guard
makes the sensor fail closed, clears controls and refuses further stepping;
all nine public sensor regressions passed in 13.478 seconds. Both original
logs and hashes are in `xmat-receipt.json` beside the original packet.

This one-line guard and regression were implemented in a separate worktree.
The ongoing native route retains exact ea470304 source and is explicitly a
qualification of that pre-correction version; it is not relabeled as a run
of this correction. No tuple bytes, geometry, route, physical limit or normal
finite sensor result changes. Ruff and git diff --check passed; corrected
integration and final native qualification remain pending.

## Complete input guard before either ray path

A follow-up checked the same foreign rotation fault without a self hit and
found that the initial native fast path could return before the fallback's
finite guard. Invalid own geometry rotation also remained unchecked. Both
public regressions failed (1.277 and 1.313 seconds). The finite visible-geometry
check now runs before the first native call, covering every consumed position,
rotation, bound and size. The ray origin/direction are checked as well. World
checks the actual pose sensor before deriving heading: a nonzero-yaw fixture
with infinite quaternion scalar reproduced that otherwise finite atan2 could
conceal the invalid pose (RED 2.614 seconds). An earlier zero-yaw probe passed
because inf*0 became NaN; its original log is retained and not claimed as RED.

All twelve sensor checks passed in 18.110 seconds after the complete precheck.
The packet `preflight-receipt.json` retains eight original log/archive hashes,
including intermediate results and the updated sensing-cost diagnostic. Normal
finite intersections, geometry, all older profiles and physical limits remain
unchanged. The active route still runs exact ea470304 in its untouched checkout;
this corrected candidate requires its own final qualification and review.
