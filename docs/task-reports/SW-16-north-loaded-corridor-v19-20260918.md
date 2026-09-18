# SW-16 additive loaded north corridor v19

The registered original-start v18 route stops solar03 beside the north post;
the retained read-only diagnostic measures 89.569 mm between the actual base
mesh and `north-post--3`. The separate full-carrier-v2 repeat stops solar04
at the same post with 84.742 mm clearance. These paused measurements are not
the exact fault-tick samples. Both original Worlds remain untouched.

The explicit new v19 tuple lowers only solar03 and solar04's eastern loaded
corridor from Y=9.5 to Y=9.2 m. Solar03's interpolated ingress target moves
from Y=9.65 to Y=9.5 m. Nine new named zones leave shared older zones intact.
The high Y=9.8 pickup retreat and rotation, empty routes, final goals, all 28
parts, original starts, 34 construction parents, 96 requirements and 89 tasks
remain unchanged. Every loaded interpolation remains at most 4 m. Existing
speeds, deadlines, contact/braking, support, energy and stopped-pose thresholds
are unchanged. Default material remains v18; every earlier tuple retains its
exact registration and bytes. V19 explicitly inherits the existing navigation,
floor and inspection qualification rules.

The offline canonical author is `tools/swarm/prepare_north_corridor.py`.
It regenerates the seven immutable tuple files from the retained v18 inputs.
The existing scene author exports the matching original native geometry and
asset provenance. No Rust, protobuf, database, policy, dependency or execution
authority change is included. Its new profile digest is
`de37fb31e99e2f9be6e3a56b6616a33344aa31c4a35727e880fe490b3924f9c3`.

The material expectation first failed because v19 did not exist. The corrected
development suite passes 13 tests in 37.375 s: exact plan/stock/bounds invariance,
byte-reproducible tuple, actual native initialization with all 744 bindings,
v5 refusal, wrong-floor and weak-inspection refusal, actual scene import and
legacy route/material checks. Thirteen CI selftests pass in 1.890 s. Focused
Ruff and diff checks pass. Initial missing Node leaf dependencies caused an
export failure and two dependent test errors; existing locked artifacts fixed
the setup. Initial CI checks lacked rustfmt/buf on PATH. All those failures are
retained, not counted as successful checks.

The independent v18 native component reproduces the relevant failure: after
actual solar03 pickup, balancing and earlier carries, stage s14 stops with
`LOADED_OBSTACLE_DETECTED` at tick86680 (accepted76850). Its empty A1 start and
the four preceding bases' exact CAD floor poses are explicitly commissioned
before World construction; those placements are **NOT_EXECUTED**. The original
solar03 stock and all part geometry, packs, energy and mechanism defaults stay.
Initial attempts without those prerequisites correctly refused initial part
contact or approach contact and remain archived. No checkpoint, hidden posture
restore or post-construction state write is used.

Development logs and after-only source pins are retained at repository path
`tests/swarm/full_material/evidence/north-loaded-v19/receipt.json`. This initial
source freeze does not claim a v19 physical corridor pass. Clean v19 component
and separate original-start service-inclusive qualification are pending. The
latter retains the existing finite service after three parents; it must prove
the occupied route rather than infer it from a commissioned component. Root
fmt/lint/test are coordinator-owned combined gates and remain pending. Canonical
Outcomes, the complete goal, provider/LIVE and six-worker acceptance remain open.

## Clean commissioned component qualification

The frozen `8450c7bb08751109f84b404528f780f37f3a526e` source now passes
both solar03 and solar04 native components: **2 PASS in 884.505 s**, with
888.155 s wrapper time. All 724 captured source files are identical before
and after and match that exact Git commit. The five lossless, scanned artifact
pairs, original runner and clean-source inventories are retained at
`tests/swarm/full_material/evidence/north-loaded-v19-fixed/receipt.json`.
No production source changed for this evidence append.

Each component executes the original public approach, pickup, loaded route and
floor release. Solar03 finishes at tick124950, solar04 at tick137200; both
measure 64.478 N floor contact, released grasp and approximately 35.7 micrometres
of support-position error. Actual A1 SOC decreases from approximately 0.599986
to 0.596209 and 0.595858 respectively, with the original installed pack and
energy profile. Native observations still report `physical_effect_verified=false`;
these observations do not grant canonical goal credit.

The empty robot starting poses and preceding bases' exact floor poses remain
explicit constructor prerequisites, **NOT_EXECUTED** placements. This qualified
component does not establish clearance in the occupied original-start mission.
That separate unchanged-source run is ongoing with the existing finite battery
service schedule. Canonical Outcomes, full-goal/provider/LIVE acceptance and
coordinator-owned combined root gates remain pending. The initial source-freeze
pending statement above records its earlier state; this append supplies only
the now-observed component result.

## Original-start occupied prefix through solar03

The separate unchanged `8450c7bb` World has now completed the first five original
construction parents and all 110 prefix stages at tick672900: both racks and
solar01 through solar03. Unlike the commissioned components above, all earlier
bases were actually picked, transported and placed in this same World. Solar03's
formerly blocked s14 now completes at tick636670; its original floor release
finishes with 64.478 N measured contact and 27.67 micrometres position residual.
This parent costs 442.061 wall seconds and 247.4 simulation seconds. Original
starts, stock, routes outside the explicit v19 targets, speed/deadline/energy
bounds and all 34 parents remain unchanged.

The predeclared battery exchange begins after the third original parent at
tick440200 and reaches COMPLETED at478000, overlapping solar02's actual
pickup/carry. It retains the original 100000-tick, 600-wall-second and 0.15 m/s
limits, real S1/C1 mechanisms and finite existing spare. This is native physical
concurrency evidence, not a canonical service Outcome or model-driven schedule.

Thirteen lossless scanned pairs retain five exact boundary records, 481
unmodified public event lines, the log/presentation prefix, source inventories
and pinned external runner at
`tests/swarm/full_material/evidence/north-loaded-v19-prefix05/receipt.json`.
All 724 before/capture source hashes match exact845 Git. Three whole event
records containing private native accounting are omitted from the public
selection; private diagnostic files are not published. The initial wrong-head
launcher assertion is retained separately and happened before World creation.
The running World continues into solar04 unchanged. Native final observations
retain `physical_effect_verified=false`; remaining parents, independent final
evaluator, canonical/full-goal/LIVE acceptance and combined root gates remain
open. This five-parent boundary is neither a complete mission nor a restore cut.

## Same original World completes all six bases

The unchanged original-start v19/service run then completes solar04 at tick806500:
all six base parents and 129 original construction stages are now physically
executed in this same World. Solar04's north-post leg s14 completes at763880;
its final floor observation measures 64.478 N contact, 7.56 micrometres position
residual and released grasp. This parent costs 440.849 wall seconds and
267.2 simulation seconds. The original battery service remains COMPLETED.

Fourteen scanned lossless pairs at
`tests/swarm/full_material/evidence/north-loaded-v19-prefix06/receipt.json`
retain all six boundary records, the extended unmodified public log/event/
presentation prefixes and 724 equal before/capture/Git845 source hashes. The
previous five-parent packet is untouched. The same three whole private-accounting
event records remain excluded and disclosed; no private World arrays or restore
cut is published. The World continues into the original first mast, with no
source or state reset. All remaining assembly/inspection parents, canonical
verification, the independent final evaluator, full-goal/LIVE and combined root
gates remain open; native observations still report
`physical_effect_verified=false`.

## First original mast joins the occupied assembly

The same unchanged v19/service World completes `solar-01.mast` at tick970500:
seven original parents and 154 construction stages have now run continuously.
This mast executes all 25 original stages, costing 591.093 wall seconds and
328.0 simulation seconds. Its final public observation measures the original
base-to-mast support connector active and binding-valid, 0.305984 N support
contact, 0.570 micrometres support-position residual, no latch fault and the
arm grasp released. The stowed tool's separate position residual is not used as
the mate residual. Native `physical_effect_verified` remains false.

Fifteen scanned lossless artifact pairs at
`tests/swarm/full_material/evidence/north-loaded-v19-prefix07/receipt.json`
retain seven exact boundary records, 871 unchanged public event lines, extended
log/presentation prefixes and 724 equal before/capture/Git845 source hashes.
Earlier packets are unchanged, and the same three whole private-accounting
records remain excluded and disclosed. The World has continued into the second
mast without a source or state reset; battery service remains COMPLETED.
Remaining assembly/inspection parents, canonical verification, the final goal
evaluator, full-goal/LIVE acceptance and combined root gates remain open.

## Second mast final approach refuses an occupied obstacle

The same original World stops during `solar-02.mast-s16-A1-carry` with
`LOADED_OBSTACLE_DETECTED` at tick1088300, paused at1088400. The prior s15 turn
completed at1088100. Seven parents and 170 stages completed before this refusal;
service remains COMPLETED. The unchanged run costs 3804.834 wall seconds. Its
original final approach targets (-5, 6.05, pi/2) with the authored 0.12 m/s cap
and 30000-tick bound. The paused World remains retained; no restart, advance,
source patch or recovered completion is asserted.

A separate read-only diagnostic at the paused tick finds the closest loaded
geometry pair `part.solar-02.mast.collision.1` against the actually installed
`part.solar-02.base.collision.179`, separated by 0.158255494 m. The diagnostic
checks unchanged tick and qpos/qvel/control digest and calls neither advance nor
forward. It is 100 ticks after the fault, so it is not exact fault-tick telemetry.
At the requested cap, nominal linear braking distance is 0.144 m under the
unchanged 0.05 m/s² deceleration, leaving less than the existing 0.04 m clearance
margin before any rotational term. This supports a trajectory-speed hypothesis;
it does not establish a corrected route. The successful first mast's corresponding
final approach already has a distinct authored 0.05 m/s cap.

Nine scanned lossless pairs at
`tests/swarm/full_material/evidence/north-loaded-v19-mast02-negative/receipt.json`
retain the original public log/presentation, selected complete public event
lines, exact 724 before/after/Git845 source pins, and diagnostic script/result.
Four whole event records containing private accounting are excluded, including
the stop record. A clearly labelled public receipt selection retains the exact
failure and hashes the private original receipt without publishing it. The
packaging script's first metadata-only assertion rejected its own literal filter
text; narrowing that data assertion to non-script payloads preserves all secret
scans and excludes the same private records. Earlier success packets remain
unchanged. This ends the original v19 full-prefix attempt as failed/partial;
remaining assembly/inspection, canonical/evaluator/full-goal and combined root
acceptance remain open. A separate original-start carrier-v3 World continues.
