# Consent withdrawal fixture reconciliation

Merged `1706b8220419b610d5f2bd0c130bd25ffe5b1823` passed exact root formatting
in 4.620 seconds and lint in 63.586 seconds. Root test failed after 715.186
seconds: `current_consent_historical_withdrawal_survives_new_current_grant`
expected `AccessDenied` but received `InvalidCommand`. The checkout stayed clean.

The public `decode_consent_corpus` regression reproduced `HashMismatch` without
the database or owner policy. The synthetic withdrawal helper serialized two
hash preimages without sorting their keys. Installed feature evidence confirms
that `cedar-policy-core 4.12.0` enables `serde_json/preserve_order`. Production
native JSON encoding already sorts keys. Its historical-corpus validation
therefore correctly rejected the malformed fixture before the preservation check.

The correction recursively sorts only the synthetic event and final withdrawal
preimages. The regression uses the public decoder, permutes nested object order,
and checks the unchanged original historical corpus digest. It reuses the existing
test permutation helper. Production consent/integrity behavior, expected denial,
original native files, dependencies, catalog and scope guard are unchanged.

The decoder red took 5.094 seconds; sorting only the event preimage still failed
in 4.293 seconds. Sorting both passed in 4.249 seconds. Final grant/withdrawal
regressions passed two cases in 4.567 seconds. The ordinary disposable PostgreSQL
harness passed all three affected callers in 21.422 seconds: historical withdrawal,
current withdrawal retry/reopen, and the actual public operator CLI. Scoped Hub
test-target Clippy passed in 4.610 seconds; Rust formatting passed in 0.078 seconds.
No database image override was used. No matching site-ledger container remained.

The [50-entry evidence packet](evidence/consent-withdrawal-fixture-20260917.tar.gz)
has SHA256 `0d2d2e4dc742e9548095b51825efeea2ca9ebe2bc18eafde47f756071d71c7cf`.
It preserves the exact earlier root-failure packet, both narrow reds, terminal
checks, before/intermediate/final source bytes and feature/cleanup observations.
The corrected fixture SHA256 is
`0fe702b3135fc670bfd7c369e892b73707635fe5f04b4c2ffd74fcaa328305d7`.

The coordinator must refresh the exact derived catalog/guard transition for
that fixture digest. Independent Standards/Spec review and combined root gates
remain pending. The operator deferred a new full root run to the integrated G1
checkpoint; the remaining root tail is unqualified. No external application,
private material, operative policy, LIVE model call or G1 completion is involved.
