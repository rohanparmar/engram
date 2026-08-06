# Engram deterministic decision starter

`engram-decision` is the pure Rust decision core for the functionality-first
product spine. It is deliberately not a policy engine, authority store, learned
MemTrust model, dispatcher, or outcome database. Callers provide exact current
facts; the module owns deterministic precedence, receipt construction, short
expiry, and commit-time invalidation.

The public interface is intentionally small:

```rust
let decision = engram_decision::evaluate(request)?;
let execution = engram_decision::commit(commit_request)?;
let outcome = execution.record_outcome(outcome_request)?;
```

`evaluate` always applies stages in this order:

```text
hardware/emergency safety
  -> deterministic policy
  -> current authority
  -> deterministic starter memory-risk choice
  -> planner preference
```

A denied upper stage leaves every lower stage `NOT_EVALUATED`. The planner can
accept a memory choice or abstain; it cannot promote `INSPECT`, `ASK`, or
`ABSTAIN` to `USE`. This starter uses no probability, threshold, utility, or
calibration claim: provisional ownership matching the intended recipient may
produce `USE` for the bounded fixture, while disputed, unknown, or mismatched
ownership routes to available inspection, authorized asking, or abstention.

Every trace contains all supplied object IDs, artifact versions and hashes,
stage results, typed reason codes, exact string-serialized millisecond times,
an effective TTL, a belief-snapshot hash, and a hash of the complete input
receipt. Trace fields are read-only outside the crate, so a caller cannot
rewrite a dominant `DENY` into an executable result. The current BLAKE3
receipt domains and JSON field profile are
prototype-local; they are not the formal EMP snapshot canonicalization owned by
M6-006.

`commit` accepts only `USE` and rechecks exclusive expiry, safety, policy
verdict/version, current authority identity/epoch/expiry when applicable, and
the exact belief snapshot. A successful commit creates an
`ExecutionReceipt`. Its fields are private and it is not cloneable; consuming
that receipt is the only interface that can create an `ActionOutcome`. A
Decision therefore remains distinct from execution, and an Outcome remains a
separate immutable observation tied to the proposal and Decision.

Run the stable fixture demo:

```bash
cargo run -p engram-decision --bin engram-decision-demo
```

It emits three deterministic JSON lines: known Bob (`USE`, commit, successful
outcome), disputed ownership (`INSPECT`), and deterministic policy denial
(`DENY`).

## Prototype boundary

Formal Cedar evaluation and context mapping, authority materialization,
snapshot canonicalization, calibrated MemTrust/repair models, expected utility,
risk control, persistence/idempotency, EMP adapters, HTTP/gRPC, dispatch,
telemetry, outcome event re-entry, and replay remain future modules. Adapters
must also enforce canonical EMP UUID/version contracts; this pure starter only
requires exact non-empty text and 64-hex artifact hashes.
