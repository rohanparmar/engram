# Full-profile native gateway integration checkpoint

This bounded SW-18/SW-21 integration connects explicit full-profile v6 commands
to the existing authenticated native gateway. The installed full configuration
contains 560 bindings across 69 tasks: the original 34 construction/inspection
parents plus 34 separately assigned L1 approach moves and one battery-service
task. The original 28 CAD parts and 96 goal requirements remain unchanged.

All v6 commands bind current participant manifests and monotonic robot/resource
fences. Service additionally requires the exact C1 recipient and its admitted
consent identity. Service's 600-second wall limit is independent of its maximum
100000 native ticks; v6 manipulation uses its frozen qualification wall limit
(at most 180 seconds) and unchanged 30000-tick ceiling. Full-profile navigation/park use a separate 30-second wall ceiling with the
unchanged 5000-tick bound; lift retains its 10-second wall ceiling. Older profile versions retain their prior limits.

Floor placement requires an exact installed support target, target pose, and
at least half the original part's weight in measured floor support. It does not
invent a CAD mate. Inspection is read-only native sensing: finishing its dwell
does not itself verify a goal. The canonical owner must independently admit
signed observations, check the stable interval and frozen predicates, and
produce the Outcome. Unavailable service/inspection readings carry no fabricated
physical baseline or success.

Observed working-tree checks during implementation:

- Command contracts: two new v6 cases first failed, then all 11 selected v5/v6
  and legacy intent cases passed.
- Actual authenticated battery service: passed in 175.504 seconds, terminal
  native tick 37640; wrong recipient manifest refused, early accounting marked
  unavailable, physical replacement and measured accounting observed, repeated
  execute reconciled the original execution.
- Complete native configuration: passed in 15.225 seconds; a changed floor
  target refused and the exact 560-binding configuration initialized. This is
  initialization evidence, not route or mission acceptance.

These runs are component results, not a fixed-head root-gate claim. Fixed-head
regression, canonical service/inspection integration, full mission execution,
two-axis review and root fmt/lint/test remain required. Full LIVE acceptance is
still 0/3 canonical runs and 0/5 held-out cases. No new policy activation or LIVE
provider call was performed by this checkpoint.

Follow-up gateway qualification: the original navigation controller completed
with heading 1.731 radians instead of the frozen zero-radian target. Full-v6
Navigate now uses the existing heading-aware Park controller while retaining
the same authorized command and bounds. The corrected actual native navigation
and exact floor/inspection refusal tests both passed (2 tests, 57.683 seconds).
The frozen navigation position and heading tolerances remain 0.06 m/radians;
an initial test assertion incorrectly used stricter tolerances and was corrected
to the declared profile. Negative floor and inspection tests recompute their
binding hashes and assert the specific physical-qualification refusal reason.
The existing commissioned manipulation tuple also explicitly accepts v6; older
profile behavior is unchanged. Actual canonical v6 qualification remains separate.
