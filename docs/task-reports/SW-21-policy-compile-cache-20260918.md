# Bounded reuse of successful Cedar compilation

The owner repeatedly validates the same full policy bundle while replaying
admitted execution history and constructing each new request. The actual
first-parent request path timed out before effect admission; native sampling
identified repeated `execution_policy::compile` beneath schema admission and
history replay. This bounded follow-up starts at `199aff9b`.

Only one successful compiled `(Schema, PolicySet)` is retained process-wide.
The key compares every field of the complete `SimulationCedarPolicy`, including
the original schema bytes, policy text, epoch, execution profile digest,
engine version, context mapping, policy name and version. It is not keyed by
a digest alone. Failed compilation is never cached. A miss uses the unchanged
strict compiler; cache-lock poisoning falls back to that compiler. Compilation
runs outside the lock, so simultaneous misses may duplicate work. The cache
retains one entry; in-flight evaluations retain their own immutable Arc.

Every evaluation still decodes its current request, creates an Authorizer,
and produces a new verdict and receipt. Current policy lookup, full admitted
history replay, request reconstruction, actor/resource/manifest/authority
checks and commit-time rechecks are unchanged. No verdict, receipt, admission,
permission or replay result is cached. No protocol, generated binding, policy
bundle, engine version, mapping or operative activation changes.

Observed debug-build public-validator benchmark, 32 calls each:

| Source | Distinct complete bundles | Repeated identical bundle |
|---|---:|---:|
| Before | 216.704 ms | 214.362 ms |
| After | 211.484 ms | 0.012 ms |

The ignored manual timing regression failed before implementation and passed
after; it compares identical-bundle reuse against distinct-epoch cold compile
work, without a machine-specific absolute threshold. This is compilation seam
evidence, not measured HTTP service throughput or resolution of the timeout.

Three public validation/benchmark tests passed in 0.27 s. They reject changes
to each of the nine bundle fields when invalid, preserve repeated invalid
rejection, and validate replacement then original bundles. Two actual Cedar
evaluation tests passed in 0.05 s: fresh request safety changes deny immediately,
changed policy/epoch changes the receipt and decision, and concurrent distinct
bundles cannot exchange verdicts. Strict hub library and public-test Clippy
passed in 16.88 s. Scoped rustfmt and git diff checks passed.
Existing lift and manipulation compatibility tests passed (3 in 0.04 s, 7 in
0.00 s); the two public validation regressions passed again in 0.05 s. The
manual timing test is normally ignored and was explicitly executed above.

Commands use the pinned repository `scripts/mise.sh exec` toolchain:
`cargo test -p engram-hub --test swarm_policy_compile -- --include-ignored --test-threads=1 --nocapture`,
`cargo test -p engram-hub --lib mission::execution_policy::tests -- --test-threads=1 --nocapture`,
and `cargo clippy -p engram-hub --lib --test swarm_policy_compile -- -D warnings`.
Compatibility command: `cargo test -p engram-hub --test swarm_lift --test swarm_manipulation --test swarm_policy_compile -- --test-threads=1`.
Exact original red, green, evaluation and Clippy outputs and SHA-256 receipts
are retained in `tests/swarm/full_material/evidence/policy-compile-cache/`.

Root `just fmt`, `just lint`, `just test`, independent Standards/Spec review and
actual HTTP owner requalification are integration work, not claimed here.
The original physical SERVICE_STAND_LOST failure is independent of this cache.
No new dependency, external artifact, LIVE/provider call or operative policy
activation occurred. Existing pinned Cedar 4.12.0 is the only compiler used.
