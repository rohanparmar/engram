# SW-18 fleet integration — resumed 2026-09-17

Status: IN_PROGRESS. The user resumed the complete construction swarm objective and set a six-hour delivery deadline at approximately 16:30 UTC (22:30 UTC / 04:00 IST on 18 September). This does not waive the original acceptance or broaden the exact G1c policy approval.

The source is the bounded SW-18 campaign assignment in `docs/campaigns/swarm-demo/source-v1/TASKS.jsonl`, A08–A10 and `ASTRA_AND_CAD.md`. Its construction, effect and handoff dependencies remain incomplete. This increment starts integration under the explicitly assigned full-demo objective; it does not mark those dependencies DONE.

## Implemented seam

Trusted launch material now binds each selected worker to its own token, actor, robot and private operation journal. A supervisor can choose among the frozen skill roster. Named lift/pickup/place proposals are exposed only when selected by trusted installed material; canonical policy and effect verification still decide every request. Default G1 tools retain their previous shapes. New roster and skill configuration is bound to retry journals, so changing it cannot reinterpret an old request.

The fleet scheduler reads consistent paginated canonical contexts and wakes scoped model contexts for changed ready/reserved/uncertain work. It permits at most four simultaneous model calls. It does not invent assignments, run deterministic work as a LIVE fallback, accept model completion text, or treat operational task verification as independent CAD acceptance. Provider calls are cancelled and awaited on deadline. A changed page cut restarts the read without starting replacement model calls.

The root native runner now includes manipulation, reorientation, mobile service and final evaluator suites. Both native and fleet targets explicitly load their protobuf/conformance prerequisites. SW-18 has a local scheduler qualification command; its label explicitly excludes native/LIVE acceptance.

## Observed validation so far

- Fleet client tests were first red for missing roster/skill/launcher interfaces, then passed through actual loopback HTTP with synthetic replies. Default G1, journal, provider-boundary, plan-tool, browser-process and approval regression: 28 PASS in 3.653 seconds (wrapper 3.835 seconds).
- Scheduler was first red because its module did not exist; six-worker deterministic dispatch passed with four overlapping provider-fixture calls and 12 distinct assignment/skill proposals. Negative tests cover model finishing text, late context pages, provider cancellation and changed pagination cuts. These tests use synthetic provider/owner replies and prove scheduling only.
- Root formatting passed after adding the already-installed pinned clang-format environment to PATH. Initial formatter exit127 is retained separately.
- Full unchanged merged-source `just test` first stopped at offline package prerequisites after 250 Homewalk interface checks passed. Five dependency wheels were subsequently fetched from the existing uv.lock URLs and byte/SHA verified; unchanged offline package qualification then passed all three tests. The full gate is running again in the frozen `54dc057c` effects checkout with the verified wheelhouse and absolute Cargo target.
- Review and final integrated fmt/lint/test results remain pending. Canonical manipulation, cooperative custody, operational inspection, service/lifecycle, handoff/restore, full native concurrency and three LIVE/five held-out runs remain required.

Private development logs and receipts are retained at `~/.local/share/engram/swarm/resume-20260917/validation/`; a sanitized fixed-source packet will accompany integration. No LIVE provider allowance was consumed by this increment.

## Fixed-point review and recovery regression

Independent Standards and Spec reviews used `54dc057c...01c74e6d`. Standards found no blocking implementation violation and required final gate receipts and public provenance. Spec found that NEEDS_REPLAN tasks could silently poll until the deadline. The same issue affected failed/blocked work. A regression first failed with RUN_DEADLINE for all three states; the scheduler now delivers each changed recovery context to the supervisor once, and reports MODEL_NO_PROGRESS when reasoning produces no admitted change. It neither retries unchanged reasoning indefinitely nor asserts recovery from model text. The six scheduler tests passed in 0.466 seconds after this fix.

The unchanged-source full gate subsequently reached proto verification but refused Python import bytecode left in generated directories. Those files were preserved outside the generated tree, and the same gate was restarted with `PYTHONDONTWRITEBYTECODE=1`; no generated source was edited. Integrated lint is still running. Neither run is yet recorded as passing.

## Installed candidate and bounded fleet launch

An explicit v4 installed input now derives a multi-worker candidate from retained manifests, task resources and separately qualified native bindings. The common source bootstrap is shared with G1; G1 retains its exact C1-only preparation. Installed preparation rejects unavailable capabilities, duplicate tasks, caller-supplied derived hashes and excessive per-operation bounds. Policy construction binds the exact profile and allowed binding hashes per worker/action. Construction, persistence and replay do not activate that policy or assign work.

The LIVE fleet entry point checks explicit activation before opening its existing cumulative allowance, runs at most four provider calls, and records operational progress separately from independent final acceptance. Native-host failure and run expiry cancel and await the pending provider calls before closing the allowance. The six active identities come from installed bindings; C3 remains parked. Presentation considers every task, preserves uncertainty, and leaves an all-verified installed mission in VERIFYING pending independent final acceptance.

Observed checks on 17 September, before the separate v5 stage integration:

- Pure installed-candidate negative and positive checks plus owned-Postgres provision/reopen/replay: 3 PASS in 0.81 seconds. The database contained zero policy activations, execution requests or outbox rows after provisioning.
- Legacy G1 candidate regressions: 3 PASS. Fleet tools, synthetic provider scheduling and failure cleanup: 14 PASS in 1.702 seconds. These provider fixtures consume no LIVE allowance.
- Presentation regression first failed when the first verified task incorrectly completed the display; the corrected aggregate rule passed its focused Rust test.
- Targeted Inspector library/bootstrap Clippy passed in 44.120 seconds. The first invocation used a nonexistent wrapper and exited 127; the corrected invocation used `scripts/mise.sh exec`.
- `just fmt` passed in 6.960 seconds, after exact raw physics logs were archived losslessly so whitespace checks did not rewrite evidence bytes. `git diff --check` passed.
- The earlier integrated lint run reached strict documentation after passing its Rust checks, then rejected a directory link. That link is fixed; a fresh integrated lint remains required. The frozen baseline full test retry is still running. Its previous infrastructure self-test timeout passed unchanged when rerun directly.

This remains partial implementation evidence. The installed construction launcher, v5 staged cooperative custody, full-scene service and independent final acceptance still need integration and execution. No new policy was activated and no LIVE provider call was made.
