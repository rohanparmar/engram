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
