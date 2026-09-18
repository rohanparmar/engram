# SW-18: stable final heading after browser startup

A fresh headed run of the existing original24stage canonical first-parent fixture
at frozen `31ad92cb` connected to the full-v12 scene, verified s00, then failed s01
at its unchanged5000tick deadline. The canonical Outcome stayed UNKNOWN and the
viewer showed Blocked. The previous24stage pass remains a separate observation.

Public AdapterReports record acceptance4350/completion7780 for s00, followed by
acceptance9820/deadline14820/terminal15070 for s01. Signed odometry shows repeated
turn/position correction around the original60mm boundary, without contact.
The browser recording and originalEvents remain retained locally under
`eg-parent-final/.cache/canonical-first-parent-browser`.

A public `World.submit`/`advance`/`command_status` native reproduction uses the
observed idle/accepted timing with the unchanged full-v12 tuple and original
5000tick/.45m/s commands. It fails the same second command with DEADLINE_EXCEEDED.
The first harness attempt used a nonexistent status method; that error is retained.

The minimal controller change requires acquisition inside half the existing
position tolerance before final heading correction. It then keeps alignment
active while within the original tolerance and reacquires position if that bound
is crossed. Final position/heading/stopped/dwell checks, speed, contact, obstacle
and deadline limits are unchanged. This changes controller source identity and
exports the new acquisition flag with existing controller checkpoint state;
whole-World restore remains unavailable.

The exact native reproduction passes both commands (3720/1720 ticks) in35.012s;
original RED and source-tagged wrapper logs are in
`tests/swarm/full_material/evidence/navigation-settle/receipt.json`.
Existing native motion/cache checks, fixed review and the actual headed canonical
parent rerun are pending at this source checkpoint. Full LIVE0/3, held-out0/5;
no acceptance or production safety certification is claimed.

## Versioned release scope

Spec review correctly required an explicit new profile for this tuning. The
initial82c532ee implementation is retained as an experimental intermediate,
not a release tuple. The final controller applies inner acquisition only to the
exact registered `construction-full-v14` digest; all older digests retain their
original park control. The new immutable tuple changes only profile identity and
its dependent stock/route provenance;28 parts,89 tasks,743 bindings,34 parents,
96 requirements, original stock poses, limits and routes remain unchanged.

Full native initialization of all743 bindings and the actual two-stage motion
both PASS (65.129 test seconds). New scene metadata/GLBs are cooked from the
actual registered v14 model, with original rights and static geometry retained.
`prepare_construction --navigation-v14` and `author_construction --full
--navigation-v14` select this tuple explicitly. Canonical first-parent
qualification selects it with `ENGRAM_SWARM_NAVIGATION_V14=1`; old defaults stay
v12. V14 root gates, legacy rerun, review delta and headed canonical result remain
pending. The original controller reproduction evidence above is unchanged.

Final v14 delta reviews closed;21 legacy native cases pass on clean813598f3
(33.564s outer wrapper). After merging main, clean e189033a rootfmt passes
6.777s and rootlint passes152.393s; first pnpm bootstrap failure and dependency
repair are retained. Root test awaits the combined revision. The experimental
82c headed rerun verified17 stages before s17 loaded transport reached its
original deadline; both headed negatives now have public packets in the
headed-parent-negatives report. No headed v14 pass is claimed. Combined-profile
integration also found the requested-profile preparation helper still using
the default scene digest; this remains an explicit integration correction.
