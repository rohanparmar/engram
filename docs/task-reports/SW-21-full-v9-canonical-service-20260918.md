# SW-21 full-v9 canonical service qualification — 2026-09-18

The actual full-v9 battery service passed through native execution, durable
signed observations and reports, canonical admission, effect verification and
the original operation retry. The fixture took 177.104 seconds; the unittest
passed in 178.739 seconds. This is bounded service evidence, not full-goal or
construction-parent acceptance.

## Source and scope

The user-assigned demo checkpoint retains SW-21's canonical execution and
evidence contracts and SW-16's original full material. Runtime checkout
`6c10dd43ee976f6fbb9a001dc86fd4d6d2442fb6` contains full-v9, scoped construction
stow, native cache, measured service guards, terminal capture and exact policy
compilation reuse. `git diff 2fc24991 6c10dd43 -- services crates Cargo.toml
Cargo.lock proto gen config db/migrations python tools/swarm` is empty. This
evidence-only slice changes no source, contracts, thresholds or deadlines.

The immutable physical package is `construction-full-worksite-v9`, execution
profile v6, with 739 bindings, 89 tasks, 34 original goal parents and 96 original
requirements. Exact profile, scene, model, tuple and candidate digests are in
the [receipt](../../tests/swarm/full_material/evidence/canonical-service/full-v9-service-release-receipt.json).

The release binary was built from
`9f7503a7f0df6c4958ea7b2b68d92f71f08967f7` with:

```sh
cargo build --release --offline --locked -p engram-inspector-api --bin engram-swarm
```

Its SHA-256 is
`45653ab227d2f9108a96717362fb2b78740e980ccf6c4ca15815ccc2e33674e5`
(23,328,112 bytes). Rust, Cargo inputs and machine contracts are identical to
the qualified checkout and integrated `2fc24991`; the separate six-line release
runner option does not change the runtime. The copied artifact was checked
before execution. Native Python uses the current v9 checkout, not the binary
build checkout's older Python material.

## Actual results and retained negatives

| Attempt | Observed result | Evidence retained |
| --- | --- | --- |
| 1, debug | Existing read bound failed: 9 HTTP_UNAVAILABLE reads exceeded 8; unittest 104.888 s | 143 canonical Events, original command logs, public calls and native reports |
| 2, debug | Coordinator stopped redundant rerun before observed public admission | 7 canonical Events, stop receipt and cleanup logs |
| 3, release | PASS; native COMPLETED and canonical VERIFIED | 516 canonical Events, signed journals, native public CAS, result and public calls |

Attempt 1's native reports were ACCEPTED at tick 4080, STARTED at 4090 and
HOST_SHUTDOWN at 20650 after the fixture assertion triggered cleanup. This is
not a physical stand-loss result. Attempt 2 is not counted as a product failure.
Owned database cleanup passed for all three attempts; no failed attempt was
overwritten.

Attempt 3 was ACCEPTED at tick 2650, STARTED at 2660 and COMPLETED at 40520.
Execution `01a0b156-b973-7a81-b88b-c6e6f0de131f` received canonical
`EFFECT_VERDICT_VERIFIED` / `ACTION_OUTCOME_STATUS_SUCCEEDED` at mission
sequence 12, with 125 observation IDs and predicate
`simulation.battery-exchanged-postchecked`. The original operation retry
returned the same execution and Outcome
`01a0b159-173a-7251-95dd-569219c3fd49`; final service task state was VERIFIED.
All 70 public tool calls completed without HTTP_UNAVAILABLE. Verification was
direct at sequence 12; this run does not claim an UNKNOWN-to-VERIFIED transition.
There were zero model calls and `live: false`.

## Reproduction and evidence

The positive archive contains `run_prebuilt_service.py`, the frozen unittest,
`source.json`, the exact binary receipt and original command output. The runner
checks the binary digest, then uses the existing owned setup/run/cleanup harness
and unchanged `tests.swarm.full_material.test_canonical_service`. It skips only
the already completed build. From the pinned checkout, after extracting the
runner into a local directory, the observed invocation is equivalent to:

```sh
PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_SWARM_EVIDENCE_DIR=/absolute/owned/evidence \
/Users/rohanparmar/Desktop/engram/.venv/bin/python -B \
/absolute/extracted/run_prebuilt_service.py \
/absolute/qualified-release/engram-swarm \
45653ab227d2f9108a96717362fb2b78740e980ccf6c4ca15815ccc2e33674e5 \
9f7503a7f0df6c4958ea7b2b68d92f71f08967f7
```

When the separately reviewed release flag is integrated, the normal reproducible
entry point is `from tests.swarm.full_material.run_service import main;
main(release=True)` with the qualified Python, checkout PYTHONPATH and owned
evidence directory. That flag is not part of this evidence-only commit; the
actual run used the archived prebuilt runner above. No fixture timeout, retry
cap, session duration, authority replay or native guard was enlarged or removed.

Both archives are under one megabyte: positive 777,515 bytes / 2,869 members;
negatives 377,071 bytes / 821 members. All 2,868 positive and 820 negative payload
lengths and SHA-256 digests were checked against their internal manifests.
The outer receipt pins both archive and manifest digests. Public signed
protobuf journals, admitted Events, native observation CAS and logs are retained;
private configuration, databases, credentials and checkpoint arrays are excluded.

## Validation and limits

The actual service unittest and archive integrity checks pass. `git diff --check`
passes for this documentation/evidence slice. Broad gates were not repeated in
this isolated evidence-only branch: root owns final `just fmt`, `just lint` and
`just test` integration results, which must be reported independently. This
report does not upgrade pending integration gates to PASS.

No provider call, operative policy activation or LIVE operation occurred. Full
goal acceptance is NOT_RUN; this result does not qualify the construction
parents, the subsequent v10 route or real hardware. Rollback of this slice is
evidence/report removal only and has no runtime effect.
