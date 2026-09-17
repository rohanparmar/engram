# Bounded physical replaceable-module component

This slice implements the mechanical portion of source-v1 SW-23 and
SIMULATION_AND_SERVICE sections 5 and 7 in a separate authored workcell. It does
not complete SW-23 or install a new full-demo tuple. S1 starts in the declared
service bay; arm approach, pickup, carry, staging, insertion and withdrawal are
actual bounded native trajectories. Mobile travel into that bay is not claimed.

Two predeclared modules each have a 0.9 kg casing and a 0.1 kg moving finger,
explicit native inertias and a finite 20 N jaw actuator. The worn original is
coupled to A1 over a real support. The spare and discard cradle are finite bodies
and fixtures. No bodies are spawned, reparented or teleported. The simplified
installation interface is an explicit named compliant MuJoCo weld, enabled only
after actual alignment, tool contact and external support. Existing mechanism-v3
bytes, force/speed/collision limits and the default World remain unchanged.
The owned-subtree mass check includes the module's articulated finger.

World exposes a component-only named RepairCommand, cancellation and fresh
readings. Service isolates both workers from ordinary dispatch, releases the
supported old interface, moves A1 through fixed finite detents, and uses existing
S1 manipulation commands for both modules. S1 physically withdraws before A1
returns above and descends onto the replacement. Observed coupler settling
precedes jaw power. A successful diagnostic requires real jaw movement, at least
12 N contact against the declared diagnostic load, stopped jaw/body motion and
250 continuous ticks. Coupler alignment/latch and support remain required during
the test. Moving diagnostic transients cannot themselves count as stopped dwell.
The service has a 70000-tick outer bound, 15000 ticks per manipulation,
5000 per clearance/return detent, 2500 for coupler settling and 3000 for postcheck.
No existing command deadline is enlarged.

The final native positive reached COMPLETED at tick 23367 (admission tick 500,
45.734 simulated seconds). Both real support readings and replacement latch were
present, the S1 grasp was released, and the measured final load exceeded 19 N.
The old module's wear stayed 0.85; replacement wear accumulated from its own
actuator use. Unrelated A1 drivetrain wear increased slightly rather than being
reset. A separate worn-spare configuration failed the actual 12 N test; a lost
coupler and interruptions remained UNKNOWN. Exact retries return the same
current physical execution, changed/reused identities refuse, and no second
spare or body appears.

Seven native tests cover positive exchange, worn-spare load failure, lost latch,
early cancellation, held interruption, invalid stock and prior-command identity
reuse. Six tests passed in 42.737 s; the additional actual held-interruption test
passed in 3.776 s. A final fresh-inventory timestamp check passed in 0.196 s.
Scoped Ruff format/lint and git diff checks passed. All 27 existing manipulation, World and wear compatibility checks passed in
255.942 seconds; their exact output is retained in the receipts. Exact raw
failed/successful logs, including failed geometry and transient-dwell attempts,
are gzip archived without modification under tests/swarm/repair/evidence.
Exploratory probe revisions are explicitly not a frozen qualification tuple;
only final source hashes and named test results establish this bounded result.

Remaining work: canonical maintenance Decisions/Outcomes, signed service
observations, durable custody and crash recovery, capability-manifest rebinding
and lease invalidation, electrical energy accounting for the module/workcell,
full-scene service integration, retirement and operational requalification.
COMPLETED here is a mechanical component status; ordinary A1/S1 dispatch remains
blocked even afterward. No READY, health reset, LIVE call, approval transfer or
policy activation is produced. Checkpoint metadata retains the service reading,
original command and source pins but explicitly supplies no restore support.
Root fmt/lint/test and both independent review axes remain coordinator-owned
integration checks. No generated files, dependencies or locked protocol changed.

## Measured service-motion guard correction

Independent Standards review of `4728df24` reproduced a safety regression:
isolated service detents had no manipulation execution, so their actual joint
overspeed and base tilt bypassed the existing skill runtime guard. A one-tick
fault probe continued RETREAT_RECIPIENT with a 0.3033155 rad/s measured joint
velocity against the 0.15 rad/s declared axis limit. Target slew and bounded
effort did not substitute for the missing measured-motion guard.

The existing overspeed and tilt predicates now have one shared implementation.
Active module service checks both reserved workers before its next control step;
a violation retains UNKNOWN, freezes arm targets at their measured positions,
and clears target velocities. Native body positions, native velocities, supports
and grasp/coupler constraints are not reset. Skill guard ordering and thresholds
are unchanged. This correction confers no canonical capability or READY state.

The actual World regression was RED for both overspeed and tilt, then GREEN.
It checks UNKNOWN, exact retry identity, continued dispatch isolation, two-body
inventory and more than 4.905 N actual original-module support. A second actual
test injects a recipient disturbance while S1 holds the removed module; the
real grasp remains active after 500 further ticks and service remains UNKNOWN.
All nine module tests PASS in 50.577 s; positive exchange still reaches COMPLETED
at its original tick 23367. Seventeen shared mechanism/World compatibility tests
PASS in 6.525 s. The two new regressions rerun after formatting PASS in 3.950 s.
Scoped Ruff format/check and `git diff --check` PASS. Exact commands, source
hashes and unmodified compressed logs are in
`tests/swarm/repair/evidence/motion-guard/receipts.json`.

Root `just fmt`, `just lint`, `just test`, integration with release-stow/cache
changes, and independent review of this correction remain coordinator-owned.
They were not rerun in this bounded lane. No new dependency, generated binding,
scene/profile bytes, policy activation or LIVE execution is included.
