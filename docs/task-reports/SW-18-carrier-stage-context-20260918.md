# SW-18 carrier stage participant context

The v7 carrier skill context exposed C2, but the corresponding stage context
looked only at the cooperative qualifier and left its partner empty. The fleet
scheduler reads the stage participant to request consent, so that projection
could not wake the required C2 worker.

Stage context now uses the same existing participant lookup as skill context.
Current worker visibility, robot revision, canonical participant validation and
consent checks are unchanged. The regression demonstrates C2 can see the relevant
stage and skill with the same participant identity while consent remains false.
It does not grant consent or dispatch physical work. This implements SW-18's
scoped task context under source-v1 INTERFACES section 3; mutation authority
remains with the existing owner APIs.

The first build stopped before tests because an owned APFS-cloned Cargo target
had inconsistent serde metadata. Only serde, serde_core and serde_json artifacts
in that target were cleaned. The subsequent RED reaches the exact empty-stage-
partner assertion. With the one-expression production fix, all four context
tests pass, including UNKNOWN retention, verified predecessors, peer visibility
and bounded execution summaries. Strict Hub library/test Clippy passes in
43.96 seconds; workspace Rust formatting check passes.

Exact logs, source hashes and command classifications are retained in
`tests/swarm/carrier/evidence/stage-context-v7/receipt.json`. These are projection
unit checks; the synthetic qualification in the test is not a validated native
configuration. The earlier owned-DB carrier negatives remain unchanged. Actual
actionable consent, installed-energy handoff/carry/retrieval and canonical
carrier Outcomes remain pending. Combined root fmt/lint/test and fixed-point
reviews remain pending at this checkpoint; no timeout, contract, policy,
observation or physical limit changes, LIVE calls or full mission claims occur.
