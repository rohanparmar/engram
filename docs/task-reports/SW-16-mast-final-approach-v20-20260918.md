# SW-16 additive final mast approach v20

The original-start v19/service run completes seven parents, then the second
mast's final loaded approach stops with LOADED_OBSTACLE_DETECTED. Its retained
paused geometry is 100 ticks after the fault and supports a speed hypothesis,
not exact fault-time attribution. A separate clean unchanged 845 commissioned
solar02 component reproduces the s16 refusal at 119450 in 410.005 s. Its 1,517 source
pins remain equal. The six base poses and first mast pose are explicit
constructor prerequisites, NOT_EXECUTED; neither component gives full-prefix credit.

The explicit immutable v20 tuple changes only solar02/03/04 mast final loaded
approach speed caps from .12 to .05 m/s. Solar01 already uses .05. All targets,
stage order, original starts, 28 parts, 34 parents, 96 requirements, 89 tasks,
744 bindings, durations, geometry, packs, accounting, braking, contact, stopped
and final-pose guards remain unchanged. Default stays v18, with every older
registration and all 552 prior asset/physics/mission files byte-identical.
The new digest opts into the same existing full-profile rules and controller
behavior; no algorithm, policy, authority or protocol change is made.

`tools/swarm/prepare_mast_approach.py` authors the seven tuple files from exact
v19. Existing scene author exports original geometry against the new digest
`db475b660c474c42c8c3b81aeb050b44b9f0d194bee26090f4ab8a6d5df508bc`.
The independent missing-tuple RED precedes the change. Four development tests
pass in 38.334 s: exact three-cap comparison, byte-reproducible author, actual
744-binding Initialize with older-version/wrong-floor/weak-inspection refusals,
and actual old/new scene imports. Thirteen CI selftests pass in .758 s. Two prior
CI attempts lacked the qualified rustfmt/buf PATH and remain archived. Focused
Ruff passes. Existing locked Node dependencies were reused without lock changes.

Development evidence and after-only changed-source pins are retained at
`tests/swarm/full_material/evidence/mast-approach-v20/receipt.json`. The new v20
physical component is pending at this freeze. Its solar02 public pickup, carry,
mate/release fixture uses the same declared constructor prerequisites as the
v19 comparator. A later original-start occupied-world run must independently
qualify the route. Coordinator-owned combined root fmt/lint/test, canonical
Outcomes, complete goal, six-worker and provider/LIVE acceptance remain pending.

## Clean solar02 component qualification

Frozen `bc3ad394e50ec25d7b273901cb698f34dd4ea736` now passes the complete
solar02 mast pickup/carry/mate/release component in 529.623 seconds. All 1,613
source hashes are equal before and after and match exact bc3 Git. Four scanned
lossless pairs, including the exact external runner and full public output,
are retained at `tests/swarm/full_material/evidence/mast-approach-v20-fixed/receipt.json`.
No production or fixture bytes changed during qualification.

Every earlier stage reaches the same boundary ticks as the retained v19
comparison. The changed final approach starts at 119350 and completes at 126700;
v19 refused it at 119450. Final placement reaches PLACED at 146673 and is observed
at 146700, within its original 30000-tick limit. Actual support contact measures
0.305987 N with 0.570260 micrometres position residual, active original mate and
released grasp. Installed A1 pack SOC decreases from 0.599986 to 0.595580.
The native observation continues to report `physical_effect_verified=false`.

This remains a commissioned component: all preceding part poses are explicit
constructor prerequisites, NOT_EXECUTED. The separate clean bc3 original-start
World is now running all original parents with the same finite battery service;
it must establish occupied-route feasibility independently. Components for the
other two changed mast approaches are also running from the same frozen source.
Canonical Outcomes, complete-goal/evaluator/LIVE acceptance and combined root
gates remain pending. Earlier pending statements retain their original meaning.

## Clean solar03 and solar04 component qualification

The same frozen `bc3ad394e50ec25d7b273901cb698f34dd4ea736` passes both
remaining changed mast components in 1217.676 seconds. All 1,613 before/after
source pins match exact bc3 Git. Four scanned lossless pairs retain the runner,
full public output, result and packaging script at
`tests/swarm/full_material/evidence/mast-approach-v20-other-masts/receipt.json`.
No production or fixture changes occurred during these two sequential runs.

Solar03 completes its 18 original stages, reaching PLACED at 157702 and observed
at 157750. Solar04 completes its 21 original stages, reaching PLACED at 175115
and observed at 175150. Their original mate contact forces are 0.305986 N and
0.305987 N, respectively; both support position residuals are 0.570260
micrometres and both original grasps are released. Installed A1 pack SOC falls
from 0.599986 to 0.595335 and 0.594824, respectively. Native observations retain
`physical_effect_verified=false`.

The existing commissioned helper sets earlier part poses and A1's start only
at construction. These prerequisites remain NOT_EXECUTED. In all three mast
component runs, changing the start derives a different World profile digest;
the exact registered digest's empty-navigation acquisition option therefore
does not apply. The loaded-controller options supplied by the composition
remain present. The matched commissioned solar02 RED/GREEN proves the bounded
loaded-cap change in that setup; these runs do not qualify registered empty
navigation or transfer proof to the separately running original-start World.
That unchanged v20 World has passed the first four original parents and is
continuing solar03 at this evidence capture. Canonical Outcomes, the complete
goal/evaluator/LIVE run and combined root gates remain pending.
