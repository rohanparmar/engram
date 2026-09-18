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

The [evidence receipt](../../tests/swarm/execution_owner/evidence/replay-profile-digests/receipt.json)
pins source, binaries, raw logs and lossless compressed copies. Both review axes
are requested against the frozen slice. Root fmt/lint/test and a new actual
parent qualification belong to the integrated source; they remain required.
No lease, timeout, retry, evidence, policy or physical bound changed.
