# SW-16: first rail component refusal

The next unqualified assembly component, solar01 rail, refuses a loaded
trajectory on unchanged `bc3ad394e50ec25d7b273901cb698f34dd4ea736`.
The actual run completes the eleven original empty approach stages, pickup,
and loaded stages s12 through s15. Original s16 starts at 81500 and fails
`LOADED_OBSTACLE_DETECTED` at 98320; the World is paused at 98400 after
339.873 seconds. Its target remains (-8, 5.4, 0), speed cap .12 m/s and lease
30000 ticks. No bound, controller, stock geometry or authority was changed.

The external runner uses `NativeRouteQualification.stage` for every command.
Earlier six bases and four masts are explicit constructor poses, NOT_EXECUTED;
A1 is commissioned at the preceding authored endpoint. That start changes the
World profile digest, so this fixture does not qualify the registered
empty-navigation acquisition option. The public loaded-control path and its
existing composition flags are retained. No preceding parent receives credit.

A read-only diagnostic 80 ticks after the refusal measures 58.216 mm between
held `part.solar-01.rail.collision.0` and prerequisite
`part.solar-01.mast.collision.7`. The script does not advance or forward the
World, and verifies unchanged tick and private-state digest without publishing
private arrays. This is paused geometry, not reconstruction of the exact
fault-time gap. The authored s15 endpoint faces east at (-7.3, 5.4); s16 moves
west while retaining east final heading and `reverse=false`. A separately
versioned reverse trajectory is a proposed causal test, not an observed fix.

All 1,613 before/after source pins match exact bc3 Git. Eight scanned lossless
pairs preserve the external runner, original source/result records, public
log and presentation frames, read-only diagnostic and packaging script at
`tests/swarm/full_material/evidence/rail-component-v20-negative/receipt.json`.
The failed World remains paused. Original-start v20 construction continues
separately, and no rail placement, canonical Outcome, complete-goal evaluator,
LIVE result or final combined root-gate pass is claimed.
