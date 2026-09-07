# E-03 native negative-receipt review correction

The independent Spec review at fixed `7bcc01a` found that negative reconciliation
did not uphold its declared current-consent boundary. This report records the
correction, not E-03 completion. Original sources, immutable migration bytes,
terminal quarantine semantics and the separate metadata GET contract are retained.

The actual public PostgreSQL regression first quarantines a changed original,
restores its bytes, verifies unchanged terminal retry, admits and commits a real
signed withdrawal, then retries the same native command. Receipt 53 observes the
bug: reconciliation returns the old receipt instead of AccessDenied. The existing
failed-attempt current-scope check closes terminal replay; 54 passes this regression
and the original archive-quarantine case. Metadata GET remains available only to
the independently authorized controller and never resumes protected use.

A second real test blocks the actual negative receipt INSERT with a synthetic
PostgreSQL advisory-lock trigger. Receipt 55 observes withdrawal commit while that
write is still blocked. The fix reuses the same transaction-bound consent reader
for a private negative-metadata check, holding the consent lock in the receipt
transaction. Native success still requires its verified manifest; the negative
check produces no native qualification or detachable use permit. All reconciliation
paths share final consent/source rechecking, controller authorization and commit.
After lock waits, retained sources are resolved again and database time refreshed.

Receipt 56 passes both regressions and both preflight resource cases: withdrawal
visibly waits for the negative receipt transaction, then commits, and later native
retry is denied. Preflight rejection still performs zero original-file policy
lookups. No source permission, consent policy or acceptance criterion was weakened.

Exact development commands, states, outputs and hashes are in
`/tmp/engram-native-hub-evidence.hKPqng`. The genuine RED logs are 53 (6,651 bytes,
SHA-256 `83688b3b8b8d8b95bb747a0eb67b56a63b60378fe73031ec578e8e669230f73f`)
and 55 (4,988 bytes,
`fa7f9b193585d989131260d7112c16706e6a2b15f35a774f6d0a755a61ee3843`).
The four-case GREEN log 56 is 3,202 bytes,
`3e27d824c5cc82ae44577a2725cfae1e7d64e0bb6c628efde1d5ad5eb29baae8`.
Clippy 57/58 exposed function/future size limits; consolidating the final exit,
extracting the test withdrawal step and boxing large test futures removed them
without suppressions. Strict native-test Clippy 60 passes. These checks precede
the final clean combined full gate and independent follow-up review.

The existing shared gate now includes both new named regressions (138 total
default PostgreSQL cases at this checkpoint). Native import still stops at
REVIEW_PENDING. Complete reviewed effects, E-04/E-05 composition, E-06/E-07
connections, E-08–E-17 acceptance and Homewalk adoption remain separate work.
