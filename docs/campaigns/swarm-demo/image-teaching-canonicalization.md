# Canonical image-source verification correction

The root test at `2e7d33b2829ef2be18523e7119d8dd281404f69b` quarantined the
original image source (phase 6) instead of verifying it (phase 3). The narrow
HTTP reproduction exposed `InvalidArgument`, nonretryable; a temporary,
value-free probe identified `NativeMaterialError::InvalidDocument`.

The original archive, manifest, hash tree and core material verification all
passed. The existing public app-material test reproduced the failure without
PostgreSQL. The frozen Cargo feature tree shows `cedar-policy-core 4.12.0`
enabling `serde_json/preserve_order`: the app-material `canonical()` helper then
serialized constructed checkpoint objects in insertion order. Their hashes no
longer matched the original, sorted JSON bytes.

The correction sorts object keys recursively in that existing helper before
serialization. It restores the prior canonical ordering invariant. Source
documents, fixture digests, phase assertions, validation rules, dependencies,
contracts and generated bindings remain unchanged. The original publication
and wrong-projector rejection are defined in the
[existing public test](https://github.com/rohanparmar/engram/blob/2e7d33b2829ef2be18523e7119d8dd281404f69b/services/hub/tests/homewalk_app_source_material.rs).
The [original image-teaching report](../../task-reports/E-05-homewalk-image-teaching-20260913.md)
remains the acceptance source for exact evidence and canonical effects.

| Retained check                                   | Result                               | Total elapsed      |
| ------------------------------------------------ | ------------------------------------ | ------------------ |
| Original HTTP case, diagnostic assertion         | FAIL: phase 6, `InvalidArgument`     | 15.311 s           |
| Existing original-publication test               | FAIL: `InvalidDocument`              | 4.505 s            |
| Same public test with sorting                    | PASS, including wrong-pair negatives | 7.001 s            |
| Original HTTP case, original test bytes restored | PASS                                 | 20.523 s           |
| Complete focused app-material target             | 5 PASS, 0 ignored                    | 11.265 s           |
| Rust format check / Hub library Clippy           | PASS / PASS                          | 1.444 s / 15.893 s |

The [evidence packet](evidence/image-teaching-canonicalization-20260917.tar.gz)
retains original failures, diagnostic probes, exact commands/streams, source
preimages and the prior root-failure packet. Its manifest authenticates every
entry. The HTTP green precedes only the final explanatory comment; the five
material tests and Rust checks use the final source. Intermediate decoder
probes 03/04 retain receipts but lack separate source preimages; this limitation
is explicit in the packet.

Only Engram's existing foundational regression ran, using its owned loopback
PostgreSQL container and an already cached image. No matching test container
remained afterward. No external Homewalk application, LIVE calls or dependency
downloads were involved. Root gates were not repeated under the bounded
coordinator instruction; the prior root test remains recorded as FAIL. Shared
catalog reconciliation and independent review remain integration work.
