# E-03 consent database integration corrections

This is pre-acceptance integration of the unreleased current-consent receiver,
not deployment or complete E-03 acceptance. The recovered source bundle, baseline
hashes, accepted migrations 0001–0035, repair ledger and canonical task statuses
are unchanged. The final full gate must run on a clean fixed implementation.

## Observed failures and correction

Root receipt 62 records full lint at clean `e09648e`: four consent-test style
findings, fixed by author commit `aa695e8` (integrated as `cb96715`). Receipt 63
records a real cluster-global role-creation race during concurrent first bootstrap.
The provisional 0036 receiver-role creation now uses the same duplicate-object /
unique-violation handling as accepted 0001 and still validates the winning role's
least-privilege attributes and prohibited membership. No role is normalized or
granted broader authority.

Receipt 64 proves concurrent bootstrap proceeds, then fails on the stale schema
snapshot. Receipt 65 regenerates the snapshot through the existing migration
harness, exposing PostgreSQL dump/restore parentheses drift for a mixed BETWEEN
and AND check. Replacing that expression with explicit equivalent lower/upper
bounds follows the existing 0018 normalization precedent. Receipt 66 passes the
snapshot round trip and fails the expected scoped-table inventory. Its filename
contains `green`, but the recorded exit is failure; it is not a passing check.

The security inventory now explicitly includes all six consent tables, enforced
RLS and owner constraints. A receiver-only classification does not grant them
ordinary app/readonly access: those exact ACL matrices remain unchanged. Added
checks enforce the receiver's exact SELECT/INSERT matrix, lack of app/readonly
column access, exactly two receiver-only policies, no schema creation, and the
app-only fixed-path read bridge owned by the limited non-table-owner receiver.
Existing immutable guards and all ordinary scoped-table policy checks remain.

Receipt 67 passes the complete database migration integration gate, including
bootstrap races, snapshot and catalog equality, role/RLS/ACL adversarial checks,
history tamper rejection and atomicity. This was a recorded dirty development
check, not final fixed-revision evidence. Its exact log is 28,367 bytes, SHA-256
`1d05bef981488ac92f39ca200f566f92bf1aa15b0f58f51d5f2ba93ba1698ab9`.
All 62–67 commands, original outputs, timestamps, statuses and log hashes remain
in `/tmp/engram-native-hub-evidence.hKPqng` pending the durable delivery archive.

## Migration provenance and pending gate

0036 is new on this task branch, absent from main and not deployed. Its original
provisional SHA-256 remains in Git and earlier exact evidence:
`34c960527e02fe8c08bcc4d4abfe3c6ec1cc0b0852a52ce2a4e0602ca3a248b2`.
The role-race-only intermediate was
`2067c6cca44f4627060499e8dcf5925a6eb3ff17efc8bb4ae5de6d758815fab1`.
The two pre-acceptance fixes produce
`3bf427ad135382bd92c2b37f6042efbcf76390728c71b08307164136d4828cd0`.
No accepted migration history or repair exception was changed.

The shared default PostgreSQL gate now names 142 cases: the prior 104, eighteen
current-consent and twenty native-import cases. Registration is not execution;
the full fixed gate and independent final review are still required. Native
verification still stops at REVIEW_PENDING. Complete mapping/Claim/validator/
projection composition, E-06/E-07 connections, E-08–E-17, Homewalk adoption and
native/device acceptance remain distinct outstanding work.

## Fixed-checkpoint lint follow-up

Clean `1a2cc09` formatting and all seven explicit persistence tests pass (69/72).
Full lint 70 finds four unseparated timestamp literals and a per-byte formatting
loop in the native-installation tests. The correction changes no test value or
production behavior: use separated numeric literals and the digest's existing
lower-hex formatter. In the isolated worktree based on `1a2cc09`, strict targeted
Clippy 74, workspace/all-target Clippy 76 and all five installation tests 77 pass.
Receipt 75 retains the exact patch. These commands explicitly select that separate
worktree's Cargo manifest; the runner's root HEAD/status still identify the clean
integration checkout, not an allegedly clean remediation revision.

Full-test attempt 71 fails six security self-test assertions because root supplied
an ambient `ENGRAM_DATABASE_TEST_IMAGE` override forbidden by the existing gate.
The corrected invocation 73 removes that override; no security test is weakened.
That attempt's final result and the new combined fixed gates are recorded in the
delivery receipt, not inferred here. All original failures and outputs are kept.
