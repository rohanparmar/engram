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
