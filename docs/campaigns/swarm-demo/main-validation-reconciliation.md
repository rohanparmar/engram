# Main validation reconciliation

PR #252 merged the reviewed foundation checkpoint at
`e4c53310a19cef9275d8dad0fb0807226c265f44`. The operator explicitly instructed:
“Just merge anyway, and we can reconcile if the cases failed.” Formatting and
lint had passed; the full test was still running. This timing exception applies
to that merge and does not mark any campaign gate complete.

## Observed failures and correction

The clean `62e38abb` root run passed `just fmt` in 5.098 seconds and `just lint`
in 51.712 seconds. `just test` exited 1 after 2,575.971 seconds at an offline C++
dependency cache miss. Before that failure, the main site-ledger suite passed
431 cases, four separate restart cases passed, and 35 fresh-database projection
cases passed. Subsequent lifecycle and telemetry checks also passed. Explicit
private-artifact acceptance remained NOT_RUN; no private artifact was supplied.

The missing files already existed in the isolated SW-01 cache. Four archives
were copied into the canonical worktree conformance cache only after their
exact locked sizes and SHA-256 hashes matched. The dependency lock was
unchanged; offline preparation then passed in 1.134 seconds. This recovery
performed no download.

A clean `e4c53310` conformance run then exited 101 after 347.311 seconds at the
Rust embedded-version consistency test: metadata correctly reported schema 47,
but the independent test still expected 46. The focused reproduction failed in
1.450 seconds. Commit `612cff6a` changes only that assertion to 47; all 13 Rust
version unit tests then passed in 0.972 seconds. The original assertion remains
an independent literal, as required by M0-012's existing repair guidance.
Production version logic, migration 0047, EMP versions and policy inventories
are unchanged. The direct failure made broader hypothesis instrumentation
unnecessary; the existing public BuildInfo test is the reproduction seam.

## Catalog and evidence preservation

The unchanged canonical catalog generator refreshed one digest relative to
merged main: `crates/engram-version/src/lib.rs`. All 740 paths and other
metadata remain identical. The original catalog and the previous thirteen-file
transition receipt remain byte-exact. The new pinned transition retains those
thirteen changes and adds this one test-file digest. The scope guard still
rejects altered protected files, catalogs, receipts and shared sources; its
existing tamper test also covers the newly bound Rust file.

The nine foundation tests passed in 2.025 seconds and the nine existing C-02
contract tests passed in 0.210 seconds. Eleven static version contracts passed
in 15.685 seconds. These are development checks; their receipts identify exact
source states, including uncommitted catalog changes. They are not a clean
full-root acceptance claim.

The 35-entry archive and adjacent manifest under
`evidence/main-validation-development-20260917.*` retain both failed runs,
cache verification, the focused red/green checks, exact commands, durations,
exit codes, source states and output hashes. Archive SHA-256 is
`0451173ba6d3649577c835bd3cefa2c91e5fa7fe61bd827bcb016ef0020af702`.
Historical PASS, failure and NOT_RUN states are preserved.

## Remaining validation

The full conformance rerun, subsequent TypeScript and property stages, exact
root checks on the final correction, and independent review remain pending
at this documentation checkpoint. Their terminal receipts will be appended.
The separate test-harness cleanup P3 is being corrected on its own branch.
There has been no external checkout access, LIVE/model call, policy activation
or G1/campaign acceptance in this reconciliation.

## Subsequent conformance reconciliation

The clean `b6ee3bde` conformance rerun passed the Rust workspace tests, including
the corrected version assertion, then exited 101 after 280.310 seconds. Adding
the separate `swarm_wire` binary had made the existing package-level
`cargo run -p engram-golden-conformance` ambiguous. The focused unchanged
command reproduced the failure in 0.078 seconds. Commit `945a815d` restores
the package's original default executable with one `default-run` entry;
the same native golden command then passed in 3.053 seconds. The explicit
`--bin swarm_wire` selection is unchanged. No dependency identity or catalog
entry changes are needed for this package metadata correction.

The unchanged remaining conformance statements were extracted from the
canonical script and passed in 43.214 seconds: TypeScript checking/runtime,
the actual C++ build/unit/runtime, and byte comparison across all four
languages. The unchanged final root-script TypeScript and 256-case property
smoke stages then passed in 12.010 seconds. Both extracted scripts and their
receipts are retained; these staged development runs do not stand for the
required complete root invocation on one clean revision.

The 20-entry archive `evidence/main-conformance-reconciliation-20260917.tar.gz`
and adjacent manifest preserve this failed attempt, native red/green loop,
tail scripts and terminal outputs. The exact final root run and final review
remain pending. PR #253 tracks the correction.

## Combined correction freeze

Cleanup commit `58bfcdee` was integrated as `5cf8112c`, preserving its exact code and 313-entry evidence packet. Its three actual Docker failure-path checks and normal six-test mission route passed in the author lane; combined root validation follows.

One ad hoc documentation formatter invocation omitted the established managed-tool environment and was refused as an untrusted mise configuration. The outer shell continued to a commit; the nested formatter exit code was not captured. The managed repeat passed in 0.311 seconds and reported both files unchanged. This command error and managed recovery are retained separately in `evidence/main-format-invocation-20260917.json`; neither is presented as a product failure or an earlier formatting PASS.

## Final root result and review closure

The exact root commands all passed on clean, unchanged
`c1216dfae6e0c668324187f52cfa46f19d92307f`: `just fmt` in 4.494 seconds,
`just lint` in 52.922 seconds, and `just test` in 2,837.218 seconds. The test
finished at 2026-09-17 00:59:19 UTC. Source status and the empty diff hash match
before and after every command. The complete invocation includes the database,
restart, projection, Rust workspace, four-language conformance and property
stages; the previous cache, version expectation and executable-launch failures
are reconciled.

The 32-entry archive `evidence/main-final-validation-20260917.tar.gz` has SHA-256
`e78942575ca0889511210d803c28e09ce6b7b8421d9fd7244667c923ce1ccdf5`.
It preserves all nine final receipt/output files, fifteen preceding combined
correction files, six independent review records, the exact skip inventory and
one access-scope exception. The adjacent manifest authenticates every entry.
Standards and Spec reviews found no residual material defect in the bounded
corrections; the cleanup fixture's later P3 has a separate closure and four
actual Docker lifecycle cases pass in 3.614 seconds.

Root success does not convert opt-in tests into executed acceptance. All
reported ignored tests and Python skips remain in the archived inventory;
the three configured private-artifact acceptance modes remain NOT_RUN because
no explicit private artifact paths were supplied. No LIVE model call, operative
policy activation or G1/campaign acceptance occurred. The final evidence and
report commit changes only documentation; it does not replace the tested
implementation revision or require a second unchanged full-root run.

During evidence packaging, an overly broad temporary-file search also read an
unrelated previously cached source tree. Nothing there was modified, executed,
imported or integrated, and that content was not used in implementation or
validation. This is a recorded access-scope exception, so this session cannot
claim zero external-source access. Subsequent searches use exact observed paths.
