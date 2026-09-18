# SW-18 carrier bootstrap integration

Bounded implementation of source-v1 SW-15/SW-18 and draft descriptor 0046,
review base `00945b44` (proto `3995ab4f` plus legacy compile compatibility).
The public seam is `prepare_installed_native_initialize`: v7 opts into a
separately declared C2 participant; v4-v6 never gain carrier authority.

The constructor derives C2 manifest identity from supplied validated material,
requires its available `C2.carrier` sensor and existing public motion sensors,
reserves its robot/lift/support resources, and preserves A1 as the parent owner.
Carrier transport requires C2's same-Procedure loaded-transport capability.
Place/Pickup require no fictitious C2 arm capability. Carrier stages cannot
complete the construction parent. Supplied participant provenance is refused.

Installed v7 preparation retains existing task, skill, input, lease and speed
bounds. Candidate policy uses the same service schema with an explicit v7
context discriminator. Runtime selection includes the participant, construction
collectors and the greater arm/carrier observation dwell. Existing cumulative
terminal-capture deadlines remain unchanged. No operative policy is activated.

Two public-seam tests first failed because v7 preparation was unsupported, then
passed after implementation. Expanded bootstrap/legacy-launch checks passed
18 tests; 13 existing owned-PostgreSQL cases were ignored by this focused run.
Scoped formatting, strict Clippy and diff checks passed. Earlier additive-proto
compile refusal, a test's missing Place field, and the Clippy function-length
failure are retained with their corrected runs in the subsequent evidence packet.

This is a bootstrap component checkpoint, not a working canonical carrier
mission: Hub v7 admission/signing/custody, runtime registry registration, native
physical qualification and full installed material are separate active lanes.
The one registry call will be added after that Hub export is integrated. Actual
carrier custody/Outcomes, full goal, LIVE and held-out acceptance remain open.
Root fmt/lint/test and both independent review axes apply to the combined frozen
delivery; the ongoing full test on `5e5e7de2` does not cover this follow-up.
No generated file was edited here, dependency added, or physical limit changed.
Rollback is this isolated source slice before any candidate activation.

Clean source `da5eada8` repeats all 18 applicable bootstrap/legacy launcher
checks successfully; 13 owned-DB cases remain ignored in this focused command.
`tests/swarm/bootstrap/evidence/carrier-startup/receipt.json` retains nine
original command receipts and compressed logs with decoded-byte hashes.
Independent Spec review closed without a bounded-slice blocker.

Standards review found carrier Place incorrectly required a CAD mate resource;
the first Place fixture omitted its real destination. An exact-destination
regression failed, then passed after `c1fad25e` routes it to the declared carrier
support. Mismatching destinations and static-floor support fields now refuse;
legacy support/mate handling is unchanged. The packet retains this separate
RED/GREEN and formatting receipt. Twelve original command pairs are retained.

Final clean `14d1d1df`: all 18 applicable tests PASS in 10.048 wrapper seconds,
13 existing owned-DB ignores; strict focused Clippy PASS in 6.670 wrapper
seconds. Both independent review axes closed the corrected source without a
remaining blocker. Fourteen original command pairs are now retained and
independently decoded/hash-checked locally. Combined root gates and actual
canonical carrier qualification remain outstanding.
