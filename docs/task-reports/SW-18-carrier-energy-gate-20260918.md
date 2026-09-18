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
at 18490, and the original turn accepted at 18500 remains STARTED when observed at 48500. Public A1 pose is (-9.6981632073869, 9.744661779110794), against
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
