# SW-16 original-stock construction candidate

Status: IN_PROGRESS; deterministic stage material, not LIVE authority or assembly acceptance.

`tests/swarm/assembly/plans/full-stock-candidate-v1.json` records all 34 CAD parent
tasks and all 96 original requirements without changing their prerequisites. It
retains all 28 loose-stock poses and separately declares six runtime worksite
anchors, actual grasp indices, every requested mate, candidate robot approaches,
finite bounds and stage templates. Exact corridor waypoint expansion, default
robot-start navigation and complete native sequential installation remain open.
The candidate may seed launcher preparation; it may not establish qualification.

The combined native stock-access probe physically picked the original rack base
from the north and the first horizontal solar mast from the east while the other
stock remained untouched. The first rail attempt failed on real mechanism
contact. A one-tick diagnostic identified the first contact at tick 4857:
`A1.arm.roll` against `part.solar-04.mast.collision.2`, with normal force 6.996 N.
The collision guard correctly requested a stop. This supports ordering all four
mast installations before any rail pickup; it does not justify disabling a
contact or moving loose stock by a state write. That complete sequence remains
to be tested.

Exact original probe receipts and compressed output are under
`tests/swarm/final_goal/evidence/resume-20260917/stock-access-first.*` (two
positives, one negative; 142.031 seconds) and `rail-contact-observed.*` (the
expected diagnostic failure; 25.980 seconds). `rail-contact-first.*` retains the
initial harness import error. This is native component evidence only. No new
policy activation, LIVE call or canonical successful parent outcome occurred.
