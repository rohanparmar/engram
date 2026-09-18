# SW-29 admitted service across process restart — 2026-09-18

This bounded qualification exercises the SW-29 original-execution recovery
requirement through authenticated mission tools in the full-v10 worksite. It
does not complete SW-29: new coordinator generations, fresh model supervision,
new dispatch authority and whole-stack restore remain separate requirements.
The simulator, canonical database and original request identity are retained.

The existing canonical service fixture now has one shared scenario method.
Its ordinary test keeps the same assertions and execution path. The restart
variant waits for a canonical STARTED report, kills the actual API process with
SIGKILL, confirms exit -9, and attaches a fresh API process to the same native
host and PostgreSQL state. It then reads the original execution and retries the
original operation key; no replacement effect or new assignment is requested.

## Observed API-only result

The API-only fixture passed: 171.858 seconds for the scenario and 175.729 seconds
for the owned test command. Reattachment took 1.836 seconds. The existing service
reached canonical VERIFIED/SUCCEEDED with 127 observation references; the exact
original operation retry returned the same execution and Outcome. All 73 public
tool calls completed without an HTTP error. The owned wrapper and cleanup passed.
No provider call, policy activation, physics reset or database restart occurred.

Runtime source is identical to merged `a9270156`. The test additions were
committed as `d1cbb8d9`; the gate started from its parent with those exact test
bytes uncommitted, and a clean source inventory verifies their hashes. The
release artifact is SHA-256
`7608166e530774a4a63f561217608a886fdca3abf0a00925cfbf04487963f480`,
with Rust/Cargo/contracts equal to the reviewed owner fix `defee86d`.

The packet at `tests/swarm/full_material/evidence/service-api-restart/` contains
3,034 individually verified public payloads, including canonical Events,
observations, reports, original test sources and the pinned prebuilt runner.
Its 1,177,689-byte archive has SHA-256
`161172d14c65dbf77414893e737ce1b6eddf36a2178686eb0e9f04cfeb6b164d`.
Private credentials, configuration, database snapshots and checkpoint arrays
are excluded. The receipt retains both the declared source and dirty-start
qualification boundary; it does not relabel the original run as clean.

## Database restart variant and remaining checks

A second fixture also restarts its own PostgreSQL container before API
reattachment. It checks the harness ownership label, pins the inspected
immutable container ID, and confirms a changed server start timestamp on that
same ID. It reuses the existing volume and does not rerun migration, login or
mission initialization scripts. Restart commands share a 30-second deadline.
This variant and the unchanged baseline are pending at this snapshot.

Root formatting passed in 8.167 seconds and formatted the new test helpers;
the final clean run, lint, full repository test and independent Standards/Spec
reviews remain integration work. The API crash result alone does not establish
fresh coordinator fencing or readiness for new dispatch. No public protocol,
database schema, generated binding, immutable scene, policy or limit changed.

## Completed database and baseline qualification

At clean `1095740f`, the database/API restart variant passed in 191.700 scenario
seconds / 196.058 owned-command seconds. The combined restart and reattachment
took 2.645 seconds. The same inspected container ID has distinct before/after
start timestamps. The original service reached VERIFIED/SUCCEEDED with 125
observation references; its original retry returned the same Outcome. All 73
public tool calls completed without HTTP_UNAVAILABLE. Owned cleanup passed.

The unchanged service baseline through the shared scenario also passed at that
source: 191.985 scenario seconds / 196.324 owned-command seconds, 128 observation
references and 73 public calls without HTTP_UNAVAILABLE. The two cases used
separate owned containers, native worlds and evidence directories. They ran
concurrently; timings are qualification measurements, not comparative benchmarks.

The database packet contains 2,993 checked public payloads, 1,165,925 archive
bytes, SHA-256 `bf0732f5419dc5695e34349f3de19e27f9734feb92753e18384d00f018a14359`.
The baseline packet contains 3,073 checked public payloads, 1,190,833 archive
bytes, SHA-256 `dc2e7121e52443182f4b004b0bfcae424b466ab7b06bc9c50a105fd453835b72`.
Both are under `tests/swarm/full_material/evidence/`, with source inventory,
pinned runner, original command output and per-payload manifests. Root lint
at clean `1095740f` passed in 170.774 seconds, including secret and docs checks.

### Standards review

Independent review of `a9270156...1095740f` found no hard blocker or actionable
baseline smell. It checked AGENTS, CONTRIBUTING, the PR template, source-v1 and
three DCO commits. Original result and retry assertions remain. The database
helper checks scope/ownership before mutation and pins the immutable ID within
one 30-second budget. All 3,034 initial API packet payloads were independently
verified, including sizes/hashes and absence of private/config/SQLite names.
Production, protocols and generated files are unchanged. Required root gates
and broader acceptance were not inferred from this review.

### Spec review

Independent review of the same fixed diff found no bounded-slice blocker. SW-29
requires the original execution/result after restart and protection of unrelated
containers; the fixture exercises those public interfaces. INTERFACES section 8
also requires a new generation before new dispatch. The fixture requests no new
effect and leaves that generation transition, a fresh supervisor and whole-stack
restore explicitly unqualified. The reviews predate the completed database and
baseline receipts above; they did not claim those pending tests had passed.

## Explicit generation replacement on the installed full scene

Clean `627c9905` now passes the combined actual API/database restart during
S1/C1 battery service in the installed full-v12 scene: 162.930 test seconds,
194.205 wrapper seconds. The API is killed after the original STARTED report;
the fixture restarts its inspected immutable owned PostgreSQL container ID and
waits for readiness. Explicit UUIDv7/expected-generation-1 recovery reaches
generation 2 in 1.859 seconds while the same native World and candidate remain.
The original service execution reaches canonical VERIFIED, and retrying its
original operation key returns the identical execution and Outcome.

This closes the prior same-generation fixture gap. The unchanged `31ad92cb`
reattachment baseline passed in 217.146 wrapper seconds but stayed at generation
1. Adding the required generation-2 assertion failed as expected (`1 != 2`) in
34.855 test / 66.606 wrapper seconds. The final three-file change only adapts
the test fixture to the already-reviewed explicit recovery API; an
`AsyncExitStack` owns both API instances. Production, the 660-second service
deadline, eight-read tolerance, native leases, original-key checks and Outcome
assertions are unchanged. No new dispatch authority or World restore is claimed.

`tests/swarm/full_material/evidence/installed-service-generation/receipt.json`
retains all three runs: 1,987 public payloads, 1,229 original canonical Events,
command/cleanup output and 123 before/after source paths per run. Clean baseline
and final pins were checked against Git. The RED preserves its dirty `31ad`
metadata and exact one-file assertion delta. Every payload and compressed/raw
archive is hashed and length-bound; original public text was secret-scanned.
Private fixture roots, credentials, database files and checkpoint arrays are
excluded. Source Standards and Spec reviews closed without a blocker.

Ruff format/check and diff checks passed. Final combined repository gates remain
tracked separately on `5e5e7de2`; this test-only follow-up is not retroactively
attributed to that revision. API-only standalone rerun was not repeated because
the executed case covers both API replacement and the additional database
restart through the same callback. Full mission/LIVE/held-out acceptance, fresh
provider conversation and complete native World restoration remain open.

### Generation-recovery review and repository gates

Both independent evidence review axes closed on `627c9905...c3a604a5`; all
1,987 payload hashes and clean source inventories were checked. Root formatting
passed in 8.250 seconds. The first root lint at clean `c3a604a5` failed after
63.958 seconds because its unpinned migration baseline resolved to non-ancestor
`e2202062`. This original failure is retained. After merging reviewed main and
pinning all four baseline variables, root lint at clean `b7a401a1` passed in
108.527 seconds. `evidence/installed-service-generation/gates/` retains original
metadata plus raw-log hashes and compressed logs for all three commands.
The merge resolved only appended ledgers; the three qualified fixture files
remain identical to `627c9905`. The full repository test is still running on
frozen `5e5e7de2`; it does not cover this subsequent fixture follow-up.
