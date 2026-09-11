# SeaweedFS bounded readiness pair — 12 September 2026

Both immutable images passed one owned crash/replacement and one unchanged actual Engram PresignedGetSource case. **The earlier fixed-dev GET500 remains retained and was not reproduced; this pair does not prove its cause or general durability.**

| Image | Total runner seconds | First post-replacement read | Registered exact-chunk readiness |
|---|---:|---:|---:|
| Official4.46 `cc476c229cb2b7c86401070ed791ec6c5c1f3193b37db5a13f510e770a15dc6c` |19.861057708|PASS at13.485762833s|13.743037833s|
| Fixed grpc-dev `ef6596f027c59488ad780d9b9ae63381e0800ba741526ed477cd8de50dca6462` |18.895329791|PASS at12.463716083s|12.719114167s|

Readiness times are measured from replacement launch, not benchmarks. Exact whole-object bytes, metadata, ETag and retained presigned read passed on the first attempt. Independent internal probes then verified current leader, master lookup of the previously retained exact chunk ID, and HTTP HEAD of that chunk with857-byte length. Both were ready on the first diagnostic observation; no later-recovery sequence was observed. One90-second deadline governed readiness; individual curl probes were bounded2seconds. This is specific registered-chunk readiness, not a generic service-health guarantee.

Each unchanged reader executable (SHA68ad5244102fbe1c66f2d7d6071b31da4baac91f4186cd2ffe66755eb2860b39) ran exactly once with its existing selector, verifying MCAP2channels/4messages and digest/signature/CA/expiry refusals. No Engram retry, new dependency, server patch or relaxed assertion. Legacy MinIO test/result labels identify the reused harness, not the inspected backend. Source-owned readiness handlers and executed helper hashes are retained.

Each image used its own new labelled volume/network and two distinct containers, loopback-only published S3, bounded CPU/memory, independent synthetic CA/credentials. Ownership-verified cleanup removed all resources; final filtered inventories empty. No scan rerun, PG, active-volume access or repository/configuration/route change occurred.

The fixed-dev image now has a passing bounded compatibility observation alongside its earlier failure and existing zero-HIGH/CRITICAL diagnostic scan. It remains an unapproved prerelease-dependency candidate: complete security/ancillary-license review, controlled startup acceptance, amd64, S3-level migration and route/human approvals remain separate. Migration NOT_RUN. The packet stops after this pair.

Exact result/latency/receipt hashes: pair-results.json. Full member SHA256 index excludes synthetic private keys/credentials and caches, but hashes raw non-secret evidence. Originals remain at /tmp/engram-seaweedfs-devfix-20260912 and /tmp/engram-seaweedfs-evaluation-20260912.
