# SW-18: immutable Cedar receipt schema reuse

The exact `68653bc2` first-parent run stopped at 17/24 VERIFIED stages after
nine unavailable reads exceeded its unchanged eight-read limit. Its original
532 admitted Events and negative outcome are retained in PR #274. It never
reached final floor placement and supplies no final parent credit. The earlier
`c02e006e` 23-stage packet retains 1,084 Events and actual owner stack samples.

Those stacks show repeated `validate_requested` → `validate_receipt` → Cedar
schema construction. Each receipt rebuilt one of five compile-time schemas.
The receipt validator now initializes one immutable parsed schema per existing
version/action branch. The five cells contain no receipt, request, context,
policy verdict or authority result. Every receipt still checks its exact hash,
canonical request bytes and typed request/entities. Historical reconstruction,
policy evaluation and current-source/authority checks remain unchanged. A
parse failure of embedded source remains a refusal. No lease, timeout, retry,
policy, physical or evidence bound changes.

This is the assigned bounded SW-18/SW-29 performance slice under source-v1
INTERFACES sections 3 and 7–8. Exact-key retry, UNKNOWN reconciliation and
finalized history remain owner decisions. The existing exact-bundle compilation
cache is unchanged; this slice only reuses parsed built-in receipt schemas.

## Observed checks

The new benchmark validates every original Event through `SchemaAdmission`,
then reconstructs semantic history. It includes original payload/schema
validation and fresh Cedar evaluation. It excludes SQL, signatures and current
source-policy admission, so it is not a fresh canonical acceptance run.

- Original 1,084-Event packet / 123 history Events: nine-run median
  49.924 ms before and 40.423 ms after reuse.
- Latest 532-Event packet / 94 history Events: nine-run median
  39.194 ms before and 29.823 ms after reuse.
- Changed receipt hash, request context, result and policy epoch all refuse;
  the unchanged history reconstructs the same state afterward.
- Three policy tests pass, including every schema selection, repeated reuse,
  wrong-type/hash/version refusal, fresh evaluation and concurrent distinct
  policy bundles. Strict hub library/test release Clippy passes.

An initial development negative changed a semantic-history version without
passing the changed envelope through schema validation; that assertion was
invalid for the selected test seam. It is retained and replaced by a changed
policy-epoch negative. No production validation was weakened to satisfy it.
The measured saving is roughly ten milliseconds per replay; it does not prove
that the separate two-second HTTP timeout problem is resolved.

Reproduce the two larger schema/replay measurements from verified committed
archive chunks and Event hashes with:

```sh
python -B tests/swarm/full_material/replay_benchmark.py --packet v11-integrated-first-parent
python -B tests/swarm/full_material/replay_benchmark.py --packet v11-floor-first-parent
```

The original 1,042-Event semantic-only benchmark remains the default. Exact
source, binary and raw/compressed receipt pins are recorded under
`tests/swarm/execution_owner/evidence/receipt-schema-reuse/receipt.json`.
Three actual signed owned-PostgreSQL regressions pass: admitted history
corruptions refuse rebuild without projection writes, the profile remains
append-once through rebuild, and changed current manifest authority refuses.
The owned database cleanup passed. These tests and strict Clippy use the final
formatted source; the measured binary preceded formatting only. Both fixed
review axes and combined root gates remain pending at this checkpoint.
Full-parent and full-goal acceptance remain pending. No new native run is
inferred from these replay measurements.
