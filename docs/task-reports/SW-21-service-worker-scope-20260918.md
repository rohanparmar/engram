# Service worker attachment scope — WIP, not acceptance

The original-start native run at `ea470304` completed three base parents and
85 original construction stages before battery departure became UNKNOWN at
tick 477900 with `SERVICE_TOOL_NOT_CLEAR`. A1 was legitimately holding
`solar-02.base`; the public S1 reading reported no attached part. The exact
negative, retained World boundary and 106 source hashes are archived in
`tests/swarm/full_material/evidence/v11-precorrection-service-scope/`.

SW-21 requires reserving "S1, bay, recipient, compatible charged pack and empty
cradle". Both native service admission and departure instead tested whether
*any* robot had an attachment. The ranked hypotheses were an overbroad attachment
scope, stale S1 custody, or physical interference. Actual public S1 readings and
the retained attachment map ruled out stale S1 custody; the error branch itself
identified the global condition. The fix changes exactly two conditions to
check the already fixed service worker S1. All pack compatibility, recipient
cargo, stand support, contact, latch, isolation, postcheck and finite motion
guards remain unchanged. This changes no tuple bytes, geometry, force, speed,
deadline, policy, schema or canonical success rule.

The public World regression performs a real pickup before the mobile exchange.
The initial existing combined-v1 fixture used its commissioned A1/L1 starts and
original loose panel: it reproduced `SERVICE_TOOL_BUSY` in 85.954 seconds. With
the two-line fix it reached departure, then hit the separate physical guard
`SERVICE_STAND_LOST` in 140.266 seconds. That failure is retained, not labeled
green or removed by changing a threshold.

The second fixture uses full-v11 components, original 28-part stock and service
geometry, with only A1 commissioned at the already authored rack-base pickup
pose. It performs real single-arm pickup; there are no attachment or pose writes
after World creation. Its original global condition reproduced
`SERVICE_TOOL_BUSY` in 76.079 seconds. With the scope correction it reached
replacement placement but failed `SERVICE_STAND_LOST`, observed at tick 33200,
in 126.922 seconds. The
occupied-S1 negative uses the existing public BatteryService component seam,
actually picks up a spare with S1, and proves admission still refuses before old
pack latch or energy changes; it passed in 1.658 seconds.

This checkpoint is explicitly WIP: the full concurrent regression remains RED
on stand support. A read-only per-tick contact probe is investigating that
separate physical failure; no bounds or geometry changes are made here. A fresh
original-start run on this exact scope correction is separately authorized as
bounded diagnostic evidence. Earlier frozen `ea470304` and `187dac1a` Worlds
are not patched, reset or reclassified.

The evidence directory `tests/swarm/mobile_service/evidence/worker-scope/`
retains exact logs and both fixture source versions. Scoped Ruff and diff checks
are recorded with the checkpoint. Root fmt/lint/test, independent review and a
complete concurrent physical positive remain pending. This checkpoint is not a
merge-ready or full-demo acceptance claim, and performs no LIVE/provider call or
operative activation.

## Corrected-source original-start reproduction

The separately frozen `187dac1a` run, including the finite sensor corrections
and terminal transport identity fix, reproduced the same service departure
error at tick 477900 in 1747.879 seconds. It completed the same three base
parents and 85 native construction stages from original starts. Public S1
again had no attachment; A1 held `solar-02.base`, and the stand reported
603.527 N with its latch active. All 106 inventoried source files were
reverified unchanged. Exact raw bytes, the script, source inventory, public
observations and presentation snapshots are retained under
`tests/swarm/full_material/evidence/v11-corrected-service-scope/`.

The failed World remains paused at that boundary. A new original-start
diagnostic runs in a separate checkout frozen at `6e6835f2`, retaining the
commissioned stand failure as unresolved and without changing physical bounds.

## Stand-contact diagnosis

The all-exchange per-tick probe isolates the first failing state at tick 33103:
all eight C1/stand contacts disappear after carrying 503.664 N at tick 33102.
The latch remains active, recipient position error is 0.288 micrometres and
speed is 0.00000280 m/s. The unchanged guard then records UNKNOWN at tick 33104.
The initial probe's capture window began too late and is retained as an
incomplete diagnostic. Exact scripts, raw logs and contact windows are in
`tests/swarm/mobile_service/evidence/stand-contact-diagnosis/`.

This is real native contact loss, not an attachment-scope or force-summing
error. The next ranked hypotheses are early stand target freeze, a local pack
placement impulse, and a forward-stage cache difference. The stand controller
stopped its ramp at 0.003400 m after the ready dwell, before the declared
0.003600 m target; the post-failure stand joint rebounded at 0.04535 m/s.
These are measurements, not proof of a fix. A further read-only trace captures
stand motion and the internal bounded pack-placement phase. No geometry,
profile, support threshold, force limit or physical control is changed here.

The finer replay reproduced the same first contact loss at tick 33103 in
94.864 seconds after admission. The manipulation phase stayed `LOWER`, ruling
out a release transition at that instant. Stand position was 0.002000276 m,
velocity -0.00002626 m/s and effort 699.888 N while its commanded target was
still 0.003400 m. The trace is retained beside the earlier diagnostic. A
separate experimental checkout tests completing the already authored target
before the stand dwell/latch; it does not modify this frozen source or the
original-start run and is not yet a correction or qualification claim.
