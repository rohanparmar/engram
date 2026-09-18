# SW-15 carrier authority against an owned database

This test-only follow-up to reviewed `fb977583` qualifies canonical v7 setup and
refusal paths using exact synthetic manifests in a fresh owned PostgreSQL
database. It does not use native motion or fabricate a physical Outcome.
The explicit v7 Cedar mapping, per-operation Procedures, A1 manipulation sensor
and C2 fork/transport capabilities are validated by the production constructor.

At clean `7fb8bc14`, both tests pass in 0.56 test seconds (5.739 seconds Cargo
wrapper). Current A1 assignment succeeds. A1 cannot consent as C2; the actual C2
worker cannot consent to the handoff while the initial pickup is unverified.
Place without verified held custody refuses. Activating a new C2 manifest without
the fork sensor causes the same consent key to fail current-manifest authority
checks. The canonical mission snapshot remains unchanged by those refusals, and
the actual database has zero command outbox rows and zero execution requests.
All four original admitted Events are retained.

The first clean attempt began at Place and correctly failed assignment with
ResourceBusy; the fixture now begins with an ordinary UNRUN pickup and retains
the original refusal. The second attempt passed the owned-DB negative but failed
a stale stage index in the separate candidate assertion. Both originals remain.
Before/after snapshots contain 413 identical source hashes and clean source HEAD.
Every owned database was identity-checked and cleaned. Strict focused Clippy
passes in 5.72 seconds, and the Python runner lint passes.

`tests/swarm/carrier/evidence/owner-v7/receipt.json` identifies the lossless
archive, every payload hash, exact source and all failed attempts. The original
component's two fixed review axes closed without blocking findings. Its root fmt
passed; default and explicit-base lint attempts remain recorded refusals because
the positional migration history check resolves the newer nonancestor main.
Combined root lint/test remains pending; no gate is waived.

Positive carrier consent on an actionable stage, signed physical carrier
observations, native handoff/carry/retrieval, canonical carrier Outcomes and full
mission acceptance remain pending. The stage predicates, parent completion
requirements, lease/deadline/observation limits and production files are unchanged
by this follow-up. No policy is activated outside this explicitly synthetic
owned test site. No LIVE or provider calls are made.
