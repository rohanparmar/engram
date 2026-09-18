# SW-15 explicit full-carrier v3 north join

The retained full-carrier-v2 original-start component stopped its original
solar04 tail beside the north post. The v19 construction tuple separately lowers
the solar03/04 eastern loaded corridor. This additive carrier-v3 tuple composes
that exact v19 base with the existing v2 handoff and nine-stage A1 bypass. Its
only additional route change is `carrier-exit-original-join`: Y=9.5 becomes
Y=9.2 m at X=-6.5, heading zero, still reverse at 0.05 m/s and 30000 ticks.
The following unchanged v19 solar04 tail begins at the same target.

All original starts, parts, goals, energy, geometry, control bounds and C2
approach stages remain. There are still 34 construction parents, 96 requirements,
98 total tasks, 64 ancillary tasks, 766 bindings and 32 solar04 parent stages.
A1 retains parent ownership; C2 has its separate nine-task approach and the same
three qualified joint stages. Only the original final floor stage completes
the parent. No authority, protocol, database, Rust or controller algorithm
change is included. Earlier tuples and defaults are unchanged; v3 is an
explicit unreleased profile with the existing v7 qualification semantics.

The existing offline author accepts `--v3` and preserves v1/v2 generation.
Actual RED was the absent v3 registration. Seven development checks pass in
41.132 s: exact v19/v2 composition, generator byte reproduction and unsupported
version refusal, goal/ownership/count preservation, real scene import, and
compiled material preparation followed by actual native v6 refusal/v7 Ready.
The compiled preparation artifact is the same retained d6ae0aa2 binary used by
the previous v2 qualification; its exact hash is recorded, without claiming a
fresh current-Rust build. Thirteen CI selftests pass in 0.886 s, with focused
Ruff and diff checks passing. All 534 older immutable assets/tuples/plans compare
byte for byte with base8450c7bb.

Repository path `tests/swarm/carrier/evidence/north-join-v3/receipt.json` retains
seven scanned lossless artifact pairs and after-only development source pins.
The new profile is
`04390f3e3744a3cd1cb0bb3268cfc190f5afb3790aa6ac2ab6905506931b89ac`.
Its physical original-start component is pending at this freeze; the existing
qualification helper now selects `--v3` explicitly and must retain a failed
World through a PTY. It executes the original public A1 entry, all 32 parent
stages and all nine C2 approach commands, without preceding placement credit.
The separate v19 whole-prefix/service run is not modified or assigned to this
carrier tuple. Canonical complete-parent, full-goal, LIVE and coordinator-owned
combined root fmt/lint/test gates remain pending.

## Clean original-start component proof

Frozen `ec78e8190fec7ace29ecb90015215aeadcb625b0` now completes all 32
solar04 parent stages, plus the original nine C2 approach commands and explicit
public A1 entry, in 1073.683 s. The final original floor placement reaches
PLACED at tick295031 and is observed at tick295100. All 3,412 captured source
files remain identical before/after and match exact Git ec78. Six scanned
lossless artifact pairs, including the full original log and public presentation,
are retained at `tests/swarm/carrier/evidence/north-join-v3-native/receipt.json`.
No production or fixture source changed during this qualification.

The actual sequence includes A1 pickup, physical C2 fork support after A1
release, C2 loaded carry, A1 retrieval, the existing bypass, the revised north
join and original final floor placement. The former post-obstacle leg s14
completes at tick252490 within its original bound. A read-only final public
observation, with no physics advance, measures 64.478 N floor support and
36.86 micrometres position residual, with released grasp. A1 and C2 retain
installed energy telemetry at SOC 0.591395 and 0.591602. These are final measured
values, not a separate initial/final energy accounting proof. Native observations
still carry `physical_effect_verified=false`.

This component starts with the original robot poses and stock, executes its
explicit public entry and leaves the preceding five construction placements
**NOT_EXECUTED**. It therefore does not prove clearance with those installed
bases or canonical parent completion. The completed World remains paused.
The separate original-start occupied full mission, canonical/full-goal/LIVE
acceptance and combined root gates remain pending. The source-freeze pending
statement above retains its original point-in-time meaning.

## Original occupied six-base prefix with service

The separate unchanged `ec78e8190fec7ace29ecb90015215aeadcb625b0` World
now completes all six original base parents at tick 960300: 142 parent stages,
plus nine actual C2 approach commands. It begins with every original robot and
stock pose, physically executes the preceding five base placements, and uses
neither the component's public entry nor constructor placement overrides.
The same predeclared finite S1/C1 service after three parents completes while
construction continues. This is the occupied-route proof missing above.

Solar04's 32-stage parent takes 1013.036 wall seconds and 287400 physics ticks.
Actual A1 fork placement is observed PLACED at 768300, C2 loaded carry COMPLETED
at 773300, A1 retrieval HELD at 781400, and the original final floor placement at 960300. Public evidence measures 64.478 N floor contact and 31.548 micrometres
support-position residual, with the arm released. The larger 216 mm tool/part
residual measures the stowed tool, not floor pose. The actual part observation
still reports `physical_effect_verified=false`.

`tests/swarm/carrier/evidence/full-carrier-v3-original-prefix06/receipt.json`
retains 13 scanned lossless pairs: all six immutable parent boundaries, the
exact external runner, source inventories, public events/presentation and the
original log prefix. All 3,278 before/capture source hashes match exact ec78 Git.
The 835 retained event rows are unmodified complete original lines; three whole
records containing private accounting are explicitly omitted. No private World
state is published. This is a read-only boundary capture while the same World
continues into the mast and remaining assembly parents; no source is changed.

The six-base native prefix does not grant canonical Outcomes or requirement
credit. Canonical full-carrier completion, the remaining original parents,
final evaluator, complete goal, LIVE/provider acceptance and combined root
checks remain pending. The earlier commissioned packet retains its distinct
scope and the earlier pending statements retain their point-in-time meaning.

## First mast completion and retained empty-return refusal

The same original-start ec78 World completes solar01's 25-stage mast parent
at tick 1124200, reaching seven original parents and 167 parent stages plus
the nine C2 approach commands. Its public released-mate reading measures
0.305987 N support and 0.570260 micrometres position residual. The original
finite service remains completed. This extends the earlier six-base prefix
without reassigning component evidence or changing the running source.

The next parent stops immediately on `solar-02.mast-s00-A1-navigate`: accepted
at 1124200 with its original 5000-tick/.45 m/s bound, it reaches
FAILED/DEADLINE_EXCEEDED at 1129550 and is retained paused at 1129600. The run
ends after 3968.437 wall seconds. No original command is retried with new bytes,
and the failed World has not been advanced or reset.

The command targets (-8, 6.05, -pi/2), from the actual previous endpoint
approximately (-7.999883, 6.037209, yaw 1.583920). At tick 1127000, a retained
public sample is (-8.06210, 6.03919, yaw -1.48457): approximately 63 mm from the
target, beyond the unchanged 60 mm position tolerance. Subsequent samples turn
back toward the position target. The existing acquisition controller's reset
on crossing that tolerance explains this observed sequence; this is a
source-traced interpretation of sparse samples, not complete fault-tick telemetry.
Sustained measured yaw distinguishes it from the earlier nearly stalled loaded
turn, but does not prove the physical source of lateral drift.

A separate read-only diagnostic at the paused tick, 50 ticks after FAILED,
measures 29.911 mm position error and -1.95658 radians heading error. All three
proximity readings are 3 m and the arm has no attached part. The physics tick
and qpos/qvel/control digest remain unchanged by the query; no forward/advance
or control write occurs. A route correction requires a new immutable profile
and an actual bounded public-motion proof. V4's three later mast speed caps do
not address this distinct empty-turn failure.

Eighteen scanned lossless pairs at
`tests/swarm/carrier/evidence/full-carrier-v3-mast02-empty-negative/receipt.json`
retain all seven boundaries, 3,278 exact before/after/Git source pins, public
presentation/log/events, selected final receipt and selected public navigation
samples, plus the read-only script/result. Earlier six-base event, presentation
and log prefixes are exact. Four whole event records containing private
accounting are omitted. The final receipt and diagnostic samples are explicitly
selected public fields; their original private sources are hashed, not published.
No private state arrays are included. The original goal remains incomplete;
canonical Outcomes, final evaluator, remaining parents and LIVE remain open.
