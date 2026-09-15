# M0-002: native package offline prerequisite

This maintenance repairs preparation for the existing E-15 installed import
client qualification. It does not change the client, protocol, dependencies,
version pins, selectors, Homewalk bridge or task statuses. Hosted root acceptance
at the successor remains pending.

Locked-toolchain run 34656110350/job 103448769635 at f230 failed in
`tests/native_import_package.py:69`: protobuf was unavailable to the offline
resolver. The original log is retained as operation 57, SHA256
`f98d66c519b818b09bc1ca85023d2b360388cad2bd98be92b587a4c001b2880b`.
Frozen workspace installation does not guarantee offline registry metadata for
an independent environment. This limitation and the preverified-wheelhouse
workaround already appear in the original E-15 report.

A small stdlib setup command selects the current uv.lock native protobuf wheel
for supported CPython 3.12 hosts, verifies its exact size/SHA256 and writes it
without replacing a cached file. Cached corruption, missing offline inputs and
unsupported native platforms are refused. No pure-Python fallback, dependency
change or copied installed package/cache metadata is introduced. The root CI
job prepares this wheel before heavy validation and exports the existing
`ENGRAM_NATIVE_IMPORT_WHEELHOUSE` interface to unchanged Python and installed-PG
consumers. Explicit wheelhouse paths remain supported. Downloading occurs only
in setup; qualification build/install commands remain offline.

Evidence: `/tmp/engram-hosted-disk-20260912/implementation/`.
The first helper refusal test failed without the setup command (29), then
passed (30). Existing package qualification reproduced the real missing protobuf
failure with a separate empty UV_CACHE_DIR (31: three tests, one failure).
Official locked native wheel preparation (32), offline byte verification (33),
and the SAME existing three package tests with another empty UV_CACHE_DIR (34)
passed; the latter includes installed synthetic status GET and exact artifacts.
It is not actual PostgreSQL owner acceptance. Separate offline no-cache install
and isolated runtime proof (36–38) confirmed CPython 3.12.13, protobuf 7.36.1 and
compiled `upb` on this macOS arm64 host. Linux hosted proof remains pending.
Negative tests cover corrupt cache refusal/no replacement and missing cache or
unsupported platform with no fallback. No YAML-mirroring test substitutes for
actual hosted acceptance.

The downloaded universal2 wheel is 456,046 bytes, SHA256
`3cf2ee25d006cee57294a1196ea43b37feb78e0dcd1e8af5c1aeddb777655aca`,
selected from lock SHA256
`fcbb55ad7f1384155f17c2006ca00e057b7a121b6bba2547d1b6e6c621b04bd3`.
The setup receipt retains its official URL and cache state. Prior disk and
formatter setup failures remain separate. Canonical manifest generation adds
the helper/test source identities and refreshes changed registered inputs.
Final narrow checks, formatting and lint are recorded separately; the root will
run the full unchanged suite through the repaired hosted workflow, not a
redundant local full run. No hosted PASS or completion is inferred here.

Preparation retained formatter 42 (only the two new Python files formatted),
manifest regeneration 43 and unchanged-source lint 44 PASS (49.661 seconds).
The cache-refusal fixture was then strengthened to corrupt bytes at the exact
locked size, so a size-only check cannot satisfy checksum coverage. Narrow
check 45 passed and manifest 46 was regenerated; final formatting/lint receipts
follow this stronger fixture. All earlier gate scopes remain distinct.

Final preparation: formatter 47 passed unchanged (4.407 seconds), lint 48
passed unchanged (47.162 seconds), and readback 49 verified all 519 retained
evidence artifacts plus exact decoding of the four encoded originals. These
ran on the recorded maintenance delta over `89974bf04d51e9fb7baafdf0ce8219c90138130f`;
only this disposition was appended afterward. No clean-head/full-suite result
is reassigned from those preparation receipts.

## Observed Linux partial acceptance

Run 34658264632/job 103455222512 at head
`704aaec8691eff09034a9dccc6edf3e595835f62`, actual merge
`944987bf5c62991ac7d3854bd983cb2ca83752fd`, passed the unchanged three package
tests and two selected installed-client PostgreSQL cases: current-authority
reconciliation after a lost response, and reconciliation after receiver
process restart. A successor push cancelled the job during a later selection;
the full root suite did not finish. Operation 86 retains the 452,370-byte
partial log, SHA256
`f2c35475672b0c3a7154c06bfcbed849a4be2bad14b3b5e5b8eff836aca99cfe`.
These are actual Linux software results on supported synthetic inputs, not
real capture qualification, a full-root pass, or proof at the successor head.

The [portable hosted packet](evidence/m0-002-hosted-validation-20260912/DELIVERY.md)
retains these raw records. Earlier dirty helper/test hash maps do not reconstruct
missing original bodies; the actual 704 Linux proof remains tied to source
available in Git. Historical preparation and later hosted outcomes stay separate.
