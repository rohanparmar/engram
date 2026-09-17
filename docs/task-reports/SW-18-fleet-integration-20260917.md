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
