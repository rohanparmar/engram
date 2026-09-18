# SW-16 additive final mast approach v20

The original-start v19/service run completes seven parents, then the second
mast's final loaded approach stops with LOADED_OBSTACLE_DETECTED. Its retained
paused geometry is 100 ticks after the fault and supports a speed hypothesis,
not exact fault-time attribution. A separate clean unchanged845 commissioned
solar02 component reproduces the s16 refusal at119450 in410.005s. Its1517 source
pins remain equal. The six base poses and first mast pose are explicit
constructor prerequisites, NOT_EXECUTED; neither component gives full-prefix credit.

The explicit immutable v20 tuple changes only solar02/03/04 mast final loaded
approach speed caps from .12 to .05m/s. Solar01 already uses .05. All targets,
stage order, original starts, 28 parts, 34 parents, 96 requirements, 89 tasks,
744 bindings, durations, geometry, packs, accounting, braking, contact, stopped
and final-pose guards remain unchanged. Default stays v18, with every older
registration and all552 prior asset/physics/mission files byte-identical.
The new digest opts into the same existing full-profile rules and controller
behavior; no algorithm, policy, authority or protocol change is made.

`tools/swarm/prepare_mast_approach.py` authors the seven tuple files from exact
v19. Existing scene author exports original geometry against the new digest
`db475b660c474c42c8c3b81aeb050b44b9f0d194bee26090f4ab8a6d5df508bc`.
The independent missing-tuple RED precedes the change. Four development tests
pass in38.334s: exact three-cap comparison, byte-reproducible author, actual
744-binding Initialize with older-version/wrong-floor/weak-inspection refusals,
and actual old/new scene imports. Thirteen CI selftests pass in.758s. Two prior
CI attempts lacked the qualified rustfmt/buf PATH and remain archived. Focused
Ruff passes. Existing locked Node dependencies were reused without lock changes.

Development evidence and after-only changed-source pins are retained at
`tests/swarm/full_material/evidence/mast-approach-v20/receipt.json`. The new v20
physical component is pending at this freeze. Its solar02 public pickup, carry,
mate/release fixture uses the same declared constructor prerequisites as the
v19 comparator. A later original-start occupied-world run must independently
qualify the route. Coordinator-owned combined root fmt/lint/test, canonical
Outcomes, complete goal, six-worker and provider/LIVE acceptance remain pending.
