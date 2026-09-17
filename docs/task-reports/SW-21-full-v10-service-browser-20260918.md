# Full-v10 canonical service and browser startup — 2026-09-18

Clean source `fde9185881106a773862838d334d29d1e62ba758` passed the actual
canonical battery service and a separate headed production-browser startup.
Both use fresh owned PostgreSQL/native processes and the current v10 Python
source. This evidence-only slice changes no implementation or test limits.

## Exact runtime

The copied release binary is SHA-256
`7608166e530774a4a63f561217608a886fdca3abf0a00925cfbf04487963f480`.
It was built by the canonical lane from `9f7503a7` plus the frozen runtime-only
owner correction subsequently committed as `defee86d`. This was not a clean
`9f7503a7` build: the runtime file was
`c01413026d519cd71cfaa4887d1a3bcdc099130701948443d3c969987807a959`.
The original command receipt records 57.228 seconds for:

```sh
cargo build --release --offline --locked -p engram-inspector-api --bin engram-swarm
```

An independent diff found identical services, crates, Cargo inputs, protobuf,
generated contracts, config and database migrations between `defee86d` and
`fde91858`. No diagnostic instrumentation is present. The artifact hash was
checked before each use; no cold rebuild or shared target mutation occurred.
The qualified Python interpreter is the root `.venv/bin/python`, with absolute
current-checkout source/generated paths inherited by children.

## Actual canonical service

The original prebuilt runner from the v9 qualification was reused unchanged.
It checks the artifact, runs the unchanged owned harness and
`tests.swarm.full_material.test_canonical_service`, exports admitted Events,
and checks ownership before cleanup. Its only difference from the standard
runner is skipping the already completed build. Exact runner, test source,
native Python hashes and command receipts are archived.

The first v10 attempt passed: fixture **176.883 seconds**, unittest **178.638
seconds**, harness command **180.870 seconds**. Native reports were ACCEPTED
at tick 3320, STARTED at 3330 and COMPLETED at 40940. Canonical sequence 12
records VERIFIED/SUCCEEDED with 125 observation IDs. Original-key retry returns
the same execution `01a0b168-013d-7d50-a55b-aaa0e2206e16` and Outcome
`01a0b16a-549a-7800-b2db-e4b893ae3cc0`; the final service task is VERIFIED.
All 71 public calls completed without HTTP_UNAVAILABLE. There are 516 admitted
Events, zero model calls and no LIVE use. Verification was direct at sequence
12; no UNKNOWN-to-VERIFIED transition is claimed for this run.

The tuple retains the original 28 construction parts, 34 goal parents and 96
requirements, with 89 installed tasks and 743 bindings. Exact candidate,
profile, scene and tuple-manifest hashes are in
`tests/swarm/full_material/evidence/canonical-service/full-v10-service-browser-receipt.json`.

## Actual headed browser startup

The previously retained v9 browser qualifier was reused with only the checkout,
v10 asset path and pinned prebuilt binary changed. The build step became a hash
assertion. UI source is identical from `cdc6d475` through `fde91858`; that
already-built production UI was copied with a complete file-hash receipt.

The first attempt passed: authenticated stream connected, 81 native poses,
98,684 Gaussian primitives, exact model geometry, READY/DETERMINISTIC and five
active/two parked robots. Console output reports zero errors and one warning.
The screenshot was visually inspected: prepared scene, stock, robot/service
geometry and native-pose sidebar are present. Screenshot, short continuous WebM,
DOM/snapshot/request output, qualifier source and owned cleanup receipts are
retained. Total browser wall time was not separately measured.

This browser fixture performs no plan acceptance, dispatch, operative activation
or provider call. It is startup/render evidence, not a construction recording
or complete occlusion/performance qualification. Both service and browser
fixtures closed their owned services and passed database ownership/cleanup.

## Evidence and limits

The service archive is 780,272 bytes with 2,876 members; the browser archive is
919,066 bytes with 19 members. Every payload was read back and compared exactly;
the outer receipt pins each archive and internal member manifest by SHA-256.
Public signed journals, native observation CAS and admitted Events are retained.
Private configurations, databases and checkpoint arrays are excluded; original
checkpoint hashes/sizes are retained separately. Earlier v9 failures remain in
their original archive and are not relabeled by this v10 result.

No physical guard, evidence interval, current-authority replay, retry cap,
deadline, policy approval or cumulative budget changed. Full construction,
first-parent completion, six-worker contribution, full-goal and LIVE acceptance
remain open. Root fmt/lint/test and independent integration review are
coordinator-owned and were not repeated for this evidence-only commit.
`git diff --check` passes. Rollback removes only reports/evidence, with no
runtime effect.
