# Consent fixture order reconciliation

The exact merged `0d9013de` revision passed `just fmt` in 4.684 seconds and
`just lint` in 58.378 seconds. Its full `just test` failed after 763.228 seconds
when a consent fixture's self-hash differed from the canonical native decoder.
The new Cedar dependency enables insertion-ordered JSON maps; the independent
fixture oracle had relied on the earlier map implementation to sort keys.

Signed commit `f7eafe81` recursively sorts only that synthetic fixture preimage
before hashing it. Production canonical decoding, integrity checks and original
historical bytes are unchanged. The insertion-order regression failed in 4.294
seconds before the correction, then passed in 4.255 seconds. The original
PostgreSQL case passed in 9.755 seconds through its normal owned harness; scoped
Clippy passed in 13.502 seconds and final Rust formatting in 0.070 seconds.
The [94-file source and command packet](evidence/consent-fixture-order-f7eafe81.tar.gz)
has SHA256 `7dd27eb6ff88543ed3ad4fba7093b60991735ea7204b077c1a6009bb45a8eb32`.
It retains twenty terminal receipts, failures and the exact installed feature
evidence. No external checkout was accessed or changed.

The canonical catalog generator updated exactly one checksum among its existing
740 paths; all non-file metadata remains unchanged. The
[new transition receipt](evidence/shared-catalog-consent-fixture-order.json)
has SHA256 `e36f4ee55011d85f64d60326c5c6851214b91e79f5cb33aa5f762db637ed99ce`.
It retains the original and previous catalogs/receipts, and an exact copy of
the original fixture. The protected-path manifest is unchanged. The guard pins
the corrected fixture's exact hash and still rejects another edit to that file;
this is one explicit internal test correction, not a general protected-path
exemption. The catalog's new SHA256 is
`2de4a1ff2bbc1ef9cd76c8b8984a60d87e55e636c4bfd2906b49881d6476eba4`.

All nine foundation cases, including the additional fixture-tamper rejection,
passed in 2.070 seconds. The normal catalog verification, scope guard, Python
lint and formatting passed. The attempted unsupported generator `--check`
argument is retained; the documented default verification command then passed.
The [37-entry metadata packet](evidence/consent-catalog-20260917.tar.gz) has
SHA256 `54471f544dee21247e1a624133f4e6e60cc92d14e1a4a06efb52522cbdf89f89`.
Every entry in both packets was reopened and verified.

Independent review and exact root gates on the reconciled revision remain
pending. The root tail after the earlier failure, LIVE G1 and the full campaign
are not qualified by these narrow passes.
