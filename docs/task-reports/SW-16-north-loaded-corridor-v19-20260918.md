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
