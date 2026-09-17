# Avoid repeated evidence work for a verified construction stage

The preceding actual first-parent run reached 15 of 24 canonical VERIFIED
stages, then exhausted the unchanged bounded HTTP retry allowance before pickup
admission. The launcher repeatedly read complete results for all completed
stages while the parent remained RUNNING. The original negative packet remains
in the [owner operation report](SW-18-owner-operation-yield-20260918.md).

This bounded SW-18 follow-up adds a Rust-only `DriverWork.stage_verified`
projection. It is true only for execution profile v6 when canonical replay's
exact stage and original execution identity are VERIFIED. The launcher skips
only repeated result reads and effect-evidence processing for those stages.
The work row, cursor, report validation, current source authorization and complete
history remain unchanged. Legacy profiles, standalone commands and unresolved
stages preserve their existing processing. No policy, schema, migration, lease,
deadline, retry allowance or physical constraint changes.

INTERFACES section 8 says finalized work stays finalized; section 7 requires an
unknown boundary to reconcile through the original execution. These are separate
facts: an accepted historical stage can remain VERIFIED while a lost native
checkpoint produces a later UNKNOWN report. Native driver reconciliation is
unchanged, so the projection cannot conceal the retained-cut guard or authorize
new native work after checkpoint loss.

The projection test first failed with the new field's false stub, both in the
pure reducer test and after actual native pickup, signed evidence and canonical
verification in owned PostgreSQL. The corrected pure test passes. The actual
five-case suite passed all four pickup/place cases for profiles v3, v4, v5 and
v6 in 374.76 seconds overall. Its new lost-cut case reached historical VERIFIED
plus later UNKNOWN, then correctly refused an incorrectly scoped Operator audit
read. Only that test reader was corrected to Supervisor; the focused rerun is
retained separately. This is a fixture correction, not a production scope change.

That focused rerun failed before fault injection: the old fixture collected
exactly 35 samples before each verification. Its 491 retained signed samples
had a longest continuous span of only 930 ticks, below the unchanged 1000-tick
predicate. The diagnostic records all actual gap counts; this is not attributed
to machine contention without evidence. The fixture now captures the measured
native dwell within its existing 128-observation window and 60-second settle
deadline before asking the verifier. Every original reading remains subject to
the unchanged 50-tick validity and physical predicate. The complete five-case
suite is rerun after this test-only sampling correction.

Strict release Hub/Inspector library Clippy passed in 14.60 seconds and native
fixture Clippy passed in 9.27 seconds. The exact logs, public canonical Events,
verification records and source pins are packaged under
`tests/swarm/full_material/evidence/stage-verified/receipt.json`. Private native
checkpoint arrays, database state, credentials and configuration are excluded.
Owned database cleanup is recorded for each completed attempt.

The full-v10 original 24-stage parent remains unqualified by this narrow mast
fixture. Independent fixed-range reviews and integration root gates remain
separate requirements. No LIVE/provider call, operative policy activation or
full-goal acceptance is claimed.

The final measured-time suite passed all five actual native/owned-PostgreSQL
cases in 316.28 seconds. The fault case observed a canonical VERIFIED pickup,
renamed only its own retained checkpoint address, reconciled a later UNKNOWN
report through the unchanged native driver, preserved the historical VERIFIED
Outcome, and refused both a fresh native grant and execute with
`CHECKPOINT_UNAVAILABLE`. The parent remained RUNNING. All four positive legacy
and staged pickup/place cases passed in that same frozen run. Final pure
projection test, scoped Rust formatting, `git diff --check`, and strict native
fixture Clippy (9.99 seconds) also passed. Both independent review axes read the
frozen production diff without a blocker; final commit/packet confirmation and
the original full-v10 parent run follow this checkpoint.

## Fixed review and integration

Both independent axes confirmed `c7d58689...824a760f`: Standards and Spec
reported no blocking findings. The reviewers checked the exact projection,
unchanged driver reconciliation, historical VERIFIED versus later UNKNOWN,
original native grant/execute refusal, and public archive identities. They did
not relabel the narrow mast fixture as full construction acceptance. Integration
cherry-pick `dfb8b696` preserves those production bytes on merged PR #267.

Root `just fmt` passed in 6.949 seconds and `just lint` in 102.221 seconds at
that integration pin. Formatting changed only two earlier v10 evidence JSON
files; parsed-value equality was checked for both. Gate receipts and compressed
logs are under `tests/swarm/full_material/evidence/verified-stage-gates/`.
The original full-v10 24-stage parent is running independently at `b04ef33b`;
its eventual result must retain that exact source and release artifact. No
completed parent is claimed by this checkpoint.

PR #267 merged at `4265a2eef0d89626848c05ba04238eddd70879a0` on
2026-09-17 at 22:45:45 UTC. Its frozen full-root run at `eb42a9c8` stopped
after 384.991 seconds because the moving `origin/main` baseline became the
new merge commit, which is not an ancestor of the tested PR head. The rerun
uses the existing `ENGRAM_PROTO_BASE_REF` option pinned to the actual PR base
`a9270156`; no compatibility check is skipped. That rerun and the earlier
merged-main root run remain pending. Previous Homewalk ReceiptMismatch results
remain open; no full-root PASS, full-goal completion or LIVE acceptance follows.

## Subsequent full-v10 canonical negative

The subsequent original full-v10 run at `b04ef33b` used the normal release
artifact `e413b4b6e0ebe380114415bbb9f956a71d8bdcc97eb6f5a3fd2b1e31bedfeeca`.
It verified all 15 approach stages and the actual rack-base pickup: 16 of 24
stages, pickup at 367.086 seconds. The next loaded transport physically reported
COMPLETED at tick 110990, but terminal odometry reverted to the older navigation
execution after native transport removed its active-map entry. The verifier
correctly retained UNKNOWN. Its last correctly correlated odometry was tick
110790, before completion; continued manipulation readings cannot replace that
missing modality. A separate native-source correction is required.

The run was stopped after diagnosis and the unchanged recovery horizon expired.
Its original 1800-second allowance was not extended. Parent verdict remains
NOT_VERIFIED, with no credit for either of its final goal requirements. All
2,127 admitted Events and 17,847 public evidence/log payloads, including the
explicit identity diagnosis, are archived in
`tests/swarm/full_material/evidence/v10-stage-verified/receipt.json`.
Archive SHA256 is
`e780df78bd090595815a854d6e28ddcd86e17d26d0bd33fcc26a2cbbea526da5`.
Every payload hash was checked. The controlled stop, Event export and owned
PostgreSQL cleanup are retained. This is a v10 negative result, not qualification
of the later v11 sensor tuple. The scheduling fix advanced beyond the previous
15-stage admission barrier; it does not establish a complete construction parent.

The sensor/identity integration initially failed the unchanged repository secret
scanner because the compressed archive is 5,591,217 bytes, above its 5 MiB
tracked-file limit. The receipt now describes two ordered byte chunks, each at
most 4 MiB; concatenating them reproduces the exact archive hash above. All
17,847 payload hashes were rechecked. Before chunking, the unchanged
`scripts.check_secrets.scan_text` rules scanned all 124 complete UTF-8 non-NUL
members, including the 5,564,239-byte event export and the manifest, with zero
findings. The remaining 17,724 binary members were hash-verified, matching the
existing scanner's binary exclusion. No archive member, scanner rule or limit
changed. The archive path in the receipt is its logical reconstructed name;
`archive.chunks` gives the physical files, lengths and hashes.
