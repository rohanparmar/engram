# SW-18 carrier energy qualification selection

The bounded task repairs an incorrect native-root test expectation. It does not
repair or change immutable carrier-v2. SW-15 requires measured cargo custody and
SW-19 requires installed-pack consumption; SIMULATION sections 2 and 6 retain
finite motion, exact profile identity and failure outcomes.

The full root gate on `f857f296` failed after 9289.958032 wrapper seconds with
one carrier-energy failure and two owned-canonical discovery errors. The latter
already have the independent byte-preserving discovery correction. A fresh clean
`f2ad8942` invocation reproduces the original energy test failure in 189.391 test
seconds / 365.921628 wrapper seconds. Pickup reaches HELD at 5981, retreat completes
at 18490, and the original turn accepted at 18500 remains STARTED when observed
at 48500. Public A1 pose is (-9.6981632073869, 9.744661779110794), against
(-9.7, 9.8, 0): 55.369 mm total error, with speed 5.80e-6 m/s and yaw rate
-1.60e-5 rad/s. The selected digest is the unchanged registered carrier-v2.

The test asked this documented failing tuple to complete a handoff. Registered
carrier-v3 already has a separate installed-energy full-handoff test in
`test_balance.py`, using its explicit finite +0.35 m pickup trajectory and
5000-tick navigation bounds. That test remains byte-identical; its previous proof
is not reassigned to this source.

The single test-file correction makes v2 an explicit physical negative. It runs
the original pickup, retreat and 30000-tick/.12 m/s turn, checks the observed
cross-track miss despite stopped heading, then observes the existing bounded
stop path produce FAILED/DEADLINE_EXCEEDED. It requires retained original cargo,
empty C2 custody, exact-key failure retry and installed A1/C2 pack consumption.
Advancing the existing stop budget never extends the expired motion lease.
There is no expectedFailure, skip, timeout increase, controller/asset/profile
change or fabricated observation.

Fresh paired qualification of this negative and the unchanged v3 complete
handoff is pending at this source checkpoint. Evidence packaging and independent
review follow that run. Root combined fmt/lint/test are coordinator-owned and
remain pending; native fixture results do not establish canonical, LIVE or
full-demo acceptance.

## Clean paired physical qualification

Exact clean `830c71d3d1a43798e3a4f3b7927604cf7b89bbbb` passes both actual
cases in 444.917 test seconds / 449.675614 wrapper seconds. All 1,265 selected
before/after source pins equal the exact commit's Git blobs. The qualification
runner is also byte-pinned. Ruff check, Ruff format check and diff check pass.
The retained original RED has clean HEAD/status metadata but no strict per-file
prelaunch inventory; that limitation is not retroactively filled.

The v2 turn again remains STARTED at tick 48500, then becomes
FAILED/DEADLINE_EXCEEDED at 48610 within the original stop budget. The test observes
at 51000, verifies original A1 cargo retention, empty C2, exact failed-key retry
and original installed packs with decreased state of charge. No failure is
reclassified as successful motion.

The byte-identical registered-v3 positive completes pickup at 9782, retreat at
22180, turn at 34570, C2 approach at 37770, and full carrier placement/carry/
retrieval through the final held observation at 57300. A1 state of charge falls
from 0.6 to 0.598365015842226; C2 falls from 0.6 to 0.5984024886200217. The original
5000-tick navigation caps and all custody/support assertions remain unchanged.
This is commissioned native component qualification, not a full original-start
construction sequence or canonical Outcome.

Fourteen complete UTF-8-scanned stored/raw pairs are retained in
`tests/swarm/carrier/evidence/energy-gate/receipt.json`: original failure,
clean paired logs/runner/inventories, narrow checks, source equality, and original
root-gate metadata plus its exact terminal failure excerpt. The full old root log
remains local with its hash and byte length recorded; the excerpt is explicitly
not the whole log. No private native arrays, runtime databases, keys or private
cuts are published. Both independent source review axes closed before this
proof append; independent evidence review and coordinator-owned combined root
fmt/lint/test remain separate. This slice grants no LIVE or full-demo acceptance.
