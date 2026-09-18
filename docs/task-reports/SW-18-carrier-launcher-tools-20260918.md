# SW-18 explicit carrier tool projection

The Python launcher still treated execution-profile.v7 as an unstaged profile
and omitted carrier recipients when constructing worker tools. The real
MissionTools constructor therefore exposed neither the required stage field nor
C2's consent tool, even though canonical Rust already required that consent.

The launcher now recognizes only explicit v7 as another full staged profile and
includes its exact carrier recipient in the existing cooperative consent roster.
It uses the existing bounded tools, original-operation journal and current owner
authorization. V6 does not acquire carrier peer tools; the regression checks both
versions, the exact primary enum, staged request schema and supervisor planning.
No new model authority or mutation endpoint is introduced. INTERFACES section 3
requires relevant scoped context and existing revisioned owner decisions remain
authoritative.

The new test initially had three fixture-construction errors (identity lifetime,
protobuf field spelling and synthetic token grammar), retained separately. The
valid RED then reaches the missing consent tool. The final regression and all
existing MissionTools cases pass: 25 tests in 3.683 seconds. Ruff format/check
passes. Exact original logs and two source hashes are in
`tests/swarm/carrier/evidence/launcher-v7/receipt.json`.

This qualifies trusted tool projection, not native carrier completion. The
canonical fixture and combined root fmt/lint/test remain pending. No deadline,
retry count, evidence limit, consent rule or physical bound is widened. The
explicit commissioned profile and unchanged final floor requirement remain.
