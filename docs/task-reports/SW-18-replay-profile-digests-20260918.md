# SW-18: immutable profile digest within one replay

The original full-v11 run retained 22 of 24 VERIFIED stages for
`rack-01.base`, including pickup and six loaded carries. The next request and
eight exact-key retries timed out; the parent remains NOT_VERIFIED with no final
requirement credit. Its unchanged 1,042 public Events and failure packet are in
[the terminal identity report](SW-10-terminal-transport-identity-20260918.md).

## Diagnosis and change

A local sample of the actual owner during the later stages showed repeated
`SimulationExecutionProfile` hashing in history replay. The exact capture has
116 mission-history Events, including 22 requests, and a 743-binding profile.
Ranked candidates were repeated full-profile hashing, other semantic/Cedar
replay work, and database/admission or native scheduling latency. This slice
measures only the first candidate; it does not attribute every timeout to it.

`ExecutionReplay` now computes the unchanged protobuf/SHA256 digest when its
append-once Configured Event is replayed. The digest remains local to that one
fresh history reconstruction. Policy-profile and decision-snapshot comparisons,
and Cedar request reconstruction, reuse it. Live request construction still
hashes its supplied profile. Every original row, schema/source/signature check,
current context reconstruction and Cedar evaluation remains in place. No
cross-request authority, result or verification cache is added.

This follows source-v1 [INTERFACES](../campaigns/swarm-demo/source-v1/INTERFACES.md)
sections 7–8: original immutable effects, UNKNOWN reconciliation and current
authority are unchanged. The bounded SW-18/SW-29 performance objective was
explicitly assigned; this does not close either full campaign task.

## Observed validation

The optimized release semantic-replay benchmark ran nine measured repetitions
of the exact captured history. Median time changed from 58.655 ms to 18.676 ms
(3.14 times faster), with ranges 57.903–61.445 ms and 18.425–19.500 ms. The
reconstructed state stayed identical; changed profile, revision, snapshot digest
and Cedar result were rejected. This benchmark excludes SQL, envelope/source
admission and physical execution. It is not fresh canonical acceptance.

Reproduce from the byte-exact committed packet with:

```sh
python -B tests/swarm/full_material/replay_benchmark.py
```

The runner verifies both archive chunks, reassembled digest and every selected
public Event digest before using a temporary directory. The benchmark is
explicitly ignored by ordinary Rust test runs.

Final archive-driven replay, including five corruption cases, passed with a
median of 18.860 ms (18.606–18.927 ms). Three actual signed/owned PostgreSQL
checks passed: history control plus three admitted corruption cases (0.79 s),
append-once profile/rebuild (0.12 s), and current manifest authority (0.28 s).
Failed rebuilds preserved immutable Events and projection row versions. Owned
database cleanup succeeded. Related library checks passed 17 tests; strict hub
library/test Clippy and Python lint/format passed. Development compile,
extractor and test-style failures are retained, separately from final passes.

The repository receipt at
`tests/swarm/execution_owner/evidence/replay-profile-digests/receipt.json`
pins source, binaries, raw logs and lossless compressed copies. Both review axes
are requested against the frozen slice. Root fmt/lint/test and a new actual
parent qualification belong to the integrated source; they remain required.
No lease, timeout, retry, evidence, policy or physical bound changed.

## Integrated original-parent attempt

Clean `c02e006e5cb416734e30c754d366e8dc7fdd0d20` combines the reviewed
replay change with the generation/storage/proximity source at `38ef76c7`.
Both composition review axes found no blocker. Combined native storage and
generation checks passed all ten cases in 24.376 seconds after an unchanged
rerun: the first run had one transport BrokenPipe, which also passed alone.
Its exact timing cause was not established. Seventeen related Rust tests and
the exact-capture semantic benchmark (22.385 ms median) passed.

The actual full-v11 first-parent fixture verified 23 of 24 original stages:
15 navigation stages, pickup and seven loaded moves. Each retained the original
execution and Outcome through the exact-retry tool. Final placement was
admitted, then the backend exited with `InvalidStoredState`; the parent remains
NOT_VERIFIED with no final requirement credit. Test time was 885.179 seconds
(889.472 seconds including its process wrapper), inside the original 1,800
second session. Nineteen transient HTTP failures had recovered under the
unchanged retry limit. No provider calls or operative policy activation ran.

All 1,084 admitted Events were exported and the owned database cleanup passed.
The 23 actual compressed cuts occupy 8,206,871 stored bytes and decode to
85,861,605 bytes; each passes the production `read_cut` integrity checks. This
is observed prefix capacity, not proof of full-mission capacity or restore.
Two live owner stack samples and the exact original negative remain in
`tests/swarm/full_material/evidence/v11-integrated-first-parent/receipt.json`.
The 5,894,032-byte archive is retained as two ordered byte-exact chunks, with
23,293 payload hashes verified and 132 complete text members secret-scanned.
Private credentials/configuration, binary, database state and cut arrays are
excluded. This run does not establish parent or full-goal acceptance.
