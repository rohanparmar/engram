# SW-16 original rack pickup balance

The original headed v14 first-parent run stopped on loaded turn s17 at its
30,000-tick deadline: position error 0.395 m and yaw error 0.292 rad. A read-only
numeric inspection of the retained MJB/integration vector measured -2.6024 kg m
lateral moment for A1, its installed battery and held rack. The battery alone
contributed -2.0 kg m. Recomputed floor contacts at that exact copied state loaded
only the right wheel. This inspection performed zero mj_step calls, preserved
the original cut hash and time, and is not a runtime World restore. The first
site-name setup error is retained alongside the corrected output.

A fresh original-start experiment on clean acdfd2b0 used the existing finite
pickup trajectory with an exact rack-01.base local-Y target of +0.25 m, v14
navigation acquisition and v15 loaded settling options. No start pose, stock,
geometry, speed, force, contact, support, stopped, dwell or deadline limit changed.
It completed all 24 original rack stages in 442.436 wall seconds at tick140100.
The formerly failed turn completed at65270, within11970 of30000 ticks. Final
public sensing measured released custody, 59.33088 N floor support, 41.258 um
support position residual and 9.42e-10 m/s part speed. All69 source hashes matched
before/after. The post-run typo in a read-only observation method is retained;
the subsequent actual public reading succeeded without advancing World.

New immutable full-v16 composes exactly this existing control behavior with the
v15 route and mast scope. Its sole route-data addition is the exact rack pickup
lateral target; navigation acquisition is enabled only for its explicit digest
and the existing v14 digest. V15 keeps its prior navigation behavior. V15 is now
separately named/registered; its bytes and all305 checked older full/carrier
assets remain unchanged. Battery, charging, energy and static geometry are byte
identical; GLB BIN geometry is identical with source metadata repinned. Existing
controller/tuple identity records the new source; no old-cut compatibility is
claimed. Original34 parents/96 requirements/89 tasks remain. There are744 bindings,
as in v15; its reviewed longer mast south approach explains the extra stage over
v14's743. The separate fixture correction retains that count/cap RED/GREEN.

Actual material validation: new target assertion RED1.063s; final15 checks PASS
19.474s, including actual imported v12/v14/v15/v16 scene validation. Native full
Initialize with wrong-floor/weak-inspection refusals then Ready PASS25.127s;
compiled preparation PASS1.412s. Initial stale fixture failures remain archived.
Changed-source Ruff and diff checks passed. These checks ran on WIP source and
have after-only implementation pins; the fresh fixed-source registered-v16
physical proof is pending. The experimental composition is not relabeled as
registered-v16 acceptance. Root fmt/lint/test, canonical, provider/LIVE, complete
construction and final-goal acceptance remain pending. Public/scanned lossless
artifacts and exact provenance are under evidence/rack-balance-v16/receipt.json;
private native arrays are excluded.

## Frozen registered first-parent result

Fresh original-start World at clean fixed 5922fe49 completed all24 rack-01.base
native stages in580.525 wall seconds under concurrent local load. All610 source
pins match before/after and were also checked against that exact commit.
The original turn again completed65270 and final Place accepted133400 reached
PLACED140089, observed140100. Public sensing reports no grasp attachment,
59.33088 N floor support,41.258 um support-position residual and9.42e-10 m/s part
speed; physical_effect_verified remains false. No constructor overrides or state
setters were used. This registered result is separate from the earlier experiment.

The original raw boundary log, script, public presentation/diagnostic streams and
before/after receipt were copied and hashed before any continuation. Seven scanned
lossless artifacts and all610 source pins are retained under
`evidence/rack-balance-v16/registered-first-parent/receipt.json`. Both independent
Spec and Standards source reviews of acdfd2b0...5922fe49 found no blocker. The same
untouched World now continues through remaining original authored parents under
unchanged limits, stopping at the first actual failure; that separate run is not
claimed complete here. Canonical, provider/LIVE, combined root gates and full-goal
acceptance remain separate and pending.

## Same-World second-parent negative

The untouched registered5922 World continued from140100 and stopped at211600
after297.364 wall seconds. Rack-02 pickup reached HELD176420; loaded turn s15
accepted181100 reached the unchanged30000-tick deadline at211100, then the
harness exhausted its existing500-tick stopping window. The original command
remains STOP_REQUESTED/DEADLINE_EXCEEDED with held custody; it is not retried or
relabeled as success. Only rack-01 is complete. All610 before/after source pins
remain identical and match exact5922 Git blobs.

Read-only inspection at the paused failure performed no forward or step. A1 was
at(-11.063583,9.399252), away from original(-11.3,9.8,0) target; measured speed
0.0002645m/s does not satisfy the missing pose. A1 plus held rack-02 and installed
pack had lateral moment-2.6865kg m. Only the right wheel had floor contacts,
47.8008N and35.5638N; the tool localY was-0.057384m. This supports testing the
existing finite balance trajectory for rack-02 in a separate experiment, not
changing controller tolerances or claiming a completed correction.

Eight lossless/scanned public artifacts preserve the full continuation script,
original logs, presentation/odometry, source inventories and read-only diagnostic
at evidence/rack-balance-v16/second-parent-negative/receipt.json. The first-parent
boundary packet is unchanged. The failed World remains paused; no state restore,
reset, new command or later advancement is performed. Original-start remaining
construction, canonical, provider/LIVE, root and final-goal acceptance stay open.

## Separate two-rack balance experiment negative

A new original-start experiment on frozen5922 added only the explicit rack-02
+0.25m pickup lateral target alongside the existing rack-01 target. Rack-01
completed again; rack-02's former s15 failure completed in11970/30000ticks, and
subsequent original carries through s21 completed. Final turn s22 then FAILED
LOADED_OBSTACLE_DETECTED at282080, observed paused282100. The966.210-second
experiment is negative; no second-parent placement or registered-v17 acceptance
is claimed. All610 source pins remained equal.

Read-only inspection at the paused snapshot,20ticks after the fault, measured
45.782mm between rack-02 collision.2/.5 and parked C3's right wheel, with positive
closing velocity for the remaining original turn. This suggests a lower final
corridor for the next authored experiment; it does not move C3 or relax any
contact, proximity, stopping or deadline bound. The failed World is preserved.

An additional read-only CAD table estimates all28 stock shapes from immutable
mass/grasp/stock data and nominal pickup base poses. It creates no World and
authors no targets. Predictions flag later reach/balance risks but do not prove
contacts, support, feasibility or failure. Eleven scanned lossless artifacts at
evidence/rack-balance-v16/two-rack-experiment-negative/receipt.json preserve both
this diagnosis and the full failed experiment. Earlier registered results and
negatives remain separate. No controller/profile source changes in this packet.
