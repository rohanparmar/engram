# SW-16 existing profile fixture expectations

At unchanged combined source acdfd2b0, three focused tests actually failed in
5.776s: two solar-01.mast speed expectations and stale native/compiled binding
counts. The reviewed v13/v15 south pickup approach already splits the longer
[-7.3,5.4] to [-7.3,2.9] empty move at [-7.3,4.15], adding one finite navigation
stage relative to the v12-derived v14 route. Solar-01.mast has 25 stages instead
of 24. Current v15 has 744 bindings, 89 tasks, the original 34 parents and 96
requirements; v14 remains 743. Previous 743 prose/count assertions were stale
for this installed v15 source. Earlier logs retain their original provenance.

Only test expectations change: two exact mast targets retain their already
authored 0.05 m/s cap, and default v15 native/compiled preparation expects 744.
Explicit older-profile tests are untouched. No route, controller, tuple, limit,
goal, schema or acceptance assertion is relaxed. Actual focused GREEN passed
all three cases in 22.893s, including wrong-floor/weak-inspection refusal followed
by native Ready and compiled preparation. Raw/scanned lossless logs and source
hashes are retained in evidence/profile-fixture-counts/receipt.json. Repository
root gates, canonical and full-goal qualification remain separate.
