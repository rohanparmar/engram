# SW-15 original-start carrier route candidate

This bounded SW-15/SW-18 slice adds an explicit full-carrier-v1 tuple derived
from frozen full-v16. All original robot starts, 28 stock parts, 34 goal parents,
96 requirements and the original 89 task identities remain. The default tuple
and every earlier immutable asset remain unchanged. No Rust, protocol, owner
authority, collision, custody, observation, deadline or acceptance limit changes.

Solar-04.base retains its original 19 stages and final CAD floor target. Four
nonterminal carrier operations are inserted after its original handoff approach:
fork place, C2 supported transport, A1 follow and retrieval. Nine additional A1
loaded stages retreat south and pass east of parked C2 before returning to the
original tail. The parent has exactly 32 stages, within the unchanged ceiling.
Every original stage remains, including the final floor placement; that placement
is not credited by material generation or carrier handoff.

C2 approaches from its original (-3,0,0) start along X=-3.8, avoiding the known
installed rack-02 footprint at (-2,3). Nine separate ancillary tasks use the
existing one-binding, unstaged navigation contract and an explicit predecessor
chain. This produces 98 tasks, exactly 64 ancillary tasks, and 766 bindings.
The nine empty moves keep the existing full-route 0.45 m/s ceiling and 5000-tick
deadline; the last approach uses 0.15 m/s. C2's current manifest declares its
actual navigation/loaded-transport capability and fork sensor, with no arm
capability. New material selects execution-profile.v7 explicitly; v6 refuses it.

The task graph does not enforce the cross-parent stage timing. The physical
fixture schedules C2 after A1's handoff approach, because early C2 parking would
obstruct A1's north pickup route. No false task-level prerequisite is added to
the original solar04 parent. Autonomous six-worker scheduling is not qualified
by this deterministic component fixture.

## Measured development evidence

The first original-start C2 route had 12 legs and completed physically, but
review found that a staged ancillary task violated the existing catalogue
contract. Converting it to 12 unstaged tasks passed native binding, then actual
owner startup refused the resulting 67 ancillary tasks. Both owned-database
failures remain, including their original Events and owned cleanup. The route
was reduced to nine tasks without widening the 64-task ancillary bound.

The final four material/native tests passed in 140.931 seconds. They include
all nine actual C2 moves from original starts, the complete original goal and
stage structure, and compiled native initialization accepting v7 while refusing
v6. The actual owned-database plan fixture then passed in 25.730 seconds,
freezing all 98 tasks through authenticated propose/accept tools. It dispatches
no physical command and supplies no canonical carrier or goal credit.

A separate registered carrier-v3 World on clean 93c498a3 completed the previously
qualified handoff/retrieval, then its direct original loaded join stopped at
LOADED_OBSTACLE_DETECTED with the carried part near C2's mast. A bounded A1-only
retreat and three further legs completed. A later combined travel/turn exhausted
its original 30000 ticks; after the helper stopped at that exact tick, the
remaining bounded stop was advanced and recorded as DEADLINE_EXCEEDED. A later
diagnostic northbound join stopped near C2's chassis. Those failures motivate
separate turns and the farther-east new route; they do not establish its success.
The World remains paused. C2 is neither moved nor released from its parent reservation.
The initial JSON serialization failure and idle interpreter interruption are
retained as diagnostic setup events, not physical outcomes.

The packet is at
`tests/swarm/carrier/evidence/original-start-development/receipt.json`.
Development logs have after-only source pins; the earlier 12-leg source snapshot
is retained separately. They are not relabeled clean-source physical proof.
Root formatting passed twice, and the qualified CI formatting selftest passed
13 cases; the missing-tool/dependency/export setup failures are retained too.

## Remaining qualification

The frozen component runner creates the exact new World at original starts,
uses one public bounded A1 entry command, then executes the solar04 chain and
C2 approach. It does not fabricate or skip-credit the preceding five placements;
their occupied-scene interaction remains a separate full-route gate. The v16
rack-02 route is already known to need the separately developed v17 correction.
This candidate keeps its v16 base explicit instead of silently absorbing that
unqualified composition.

Fresh registered carrier/return physics, original-start canonical operations,
full occupied-scene construction, independent reviews and final root lint/test
remain pending at this source freeze. Full goal, provider/LIVE, held-out trials,
six-worker contribution and whole-World restoration are not claimed.

## Frozen original-start component negative

Clean `9bc2919ad53551343f7452012726d21705ba1501` ran the declared component
for 777.911 seconds with all 2801 source pins equal before/after and matching
Git. The public A1 entry, all nine C2 approach moves, the original solar04
pickup/approach, actual fork place, supported C2 carry and A1 retrieval passed.
Six loaded bypass moves also passed. In total, 23 of the 32 solar04 stages
completed; the separate entry and nine C2 moves are not counted as parent stages.

The next `exit-north-leg` accepted at tick205000 and failed with
`LOADED_OBSTACLE_DETECTED` at212550. The World remains paused at212600.
Read-only native geometry inspection at that paused cut, 50 ticks after the
fault, measured the carried solar04 part 39.813 mm from `north-wall`. No forward
calculation, physics advancement, restore, new command or controller change was
used for this inspection. The original failure and all successful prefixes are
retained; no return-route, final floor, canonical or preceding-placement success
is inferred.

The fixed-source packet is
`tests/swarm/carrier/evidence/original-start-qualification/receipt.json`.
It preserves nine complete scanned payloads: original log, before/after/result
inventories, public presentation, read-only diagnostic script/result and both
lint attempts. Root `just lint` passed with exit0 in an isolated clone at9bc,
using its own Cargo target and all four baseline variables pinned to full3bd.
The initial untrusted-mise setup refusal is retained. Both independent source
reviews closed without a blocker; combined root `just test` remains pending.
The source candidate stays immutable, and this negative motivates a separately
versioned route correction rather than modifying the running World.
