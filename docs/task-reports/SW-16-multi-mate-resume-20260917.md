# SW-16 explicit multi-mate native placement

Status: bounded native implementation, full construction acceptance remains open.
User's resumed full-demo objective and coordinator assignment cover this slice.
Sources: source-v1 SW-16 and SIMULATION_AND_SERVICE sections 2, 3 and 6. No LIVE,
operative policy activation, CAD changes or acceptance-limit changes.

Single and cooperative manipulation commands now accept an optional explicit
`additional_mate_names` tuple for place only: sorted, unique, at most three,
excluding the primary destination. Every named mate must install the same part
in the same assembly, have a coherently aligned target, supported prerequisite
and inactive latch before admission. No implicit extra latch is discovered or
authorized. Existing commands default to an empty tuple.

Each requested mate independently requires the existing measured alignment,
contact, relative velocity and continuous dwell. Both rack tray sides and both
top-rail sides can therefore be latched in one physical placement. Arm release
requires every requested latch and support observation; loss of any requested
latch yields UNKNOWN. Cancellation after any partial latch retains the effect
for reconciliation, while cancellation before all effects clears every pending
dwell and returns toward original support. Public `World.mate_observation(name)`
already exposes each exact mate reading; the canonical lane owns signed repeated
readings and authority qualification.

The first tray run reached HELD but direct simultaneous up/lateral placement
tripped the unchanged overload guard. The controller now uses its existing
bounded clearance/rotation/translation trajectory for mate placement even when
orientation already matches. This is trajectory revision v2; Cartesian transfer
stays at 0.05 m/s and 0.15 rad/s and all original joint/force/contact limits remain.
The arm first clears support height, then translates and lowers onto the mates.

## Observed evidence

Exact compressed outputs and adjacent command/source/hash receipts are under
`tests/swarm/final_goal/evidence/resume-20260917/multi-mate-*`.

- Missing command field RED: 2 errors, 1.655 s.
- Initial commissioning fixture RED: an unsupported tall side tipped before its
  latch dwell. The corrected fixture explicitly includes exterior static braces
  and a narrower tray support stage, all before native compilation. All original
  CAD bodies and collision geometry remain. It is a component fixture, not a
  campaign trajectory or proof of side installation.
- Direct simultaneous placement RED: HELD at tick6505, overload at tick6727;
  exact contact diagnostic retained, 37.524 s. Neither requested tray latch was
  enabled and custody remained held.
- Bounded placement positive PASS: actual pickup, both independent tray latches,
  supported release with no remaining grasp. Native test 86.688 s; precise wall
  duration and all implementation digests are in the bounded receipt.

Frozen `2d554ab9` second-latch loss plus all four legacy single placement/cancel/
fault cases and cooperative panel placement passed: 6 tests, 567.663 s wall,
source unchanged. Exact receipt `multi-mate-frozen-regression.json` retains all
command and source digests. Independent review and root fmt/lint/test remain
pending. No full rack or original-stock
construction acceptance, canonical effect or signed outcome is claimed here.
