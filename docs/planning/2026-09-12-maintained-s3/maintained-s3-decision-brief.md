# Maintained S3 replacement — decision brief

**Requested decision is not yet approved:** select `rfc_backed_maintained_s3_replacement` for a separately reviewed SeaweedFS qualification/adoption implementation. The RFC is DRAFT; current MinIO selection remains null. Route selection would not authorize release or waive the remaining acceptance work.

The concrete candidate is Seaweed 4.46 source `d997fba1575583a89cf0cc50dc0150642286c86d` with explicit grpc prerelease fix, image `sha256:ef6596f027c59488ad780d9b9ae63381e0800ba741526ed477cd8de50dca6462`. Observed evidence includes a Linux ARM64 cross-build from macOS ARM64 and separate Linux ARM64 container execution, zero HIGH/CRITICAL diagnostic scan, successful original/dev crash-replacement readiness pair, and a three-object 908-byte authenticated S3 copy with unchanged originals and actual Engram reader/refusals. The earlier GET 500 remains retained and unexplained. These are bounded fixtures, not full security or production durability proof.

Before selection, humans must designate the accountable maintenance/sponsor and required acceptance reviewers, decide prerelease/support scope, and accept the RFC with rationale. No person is assigned here. Before operational/release admission, close integrated startup/ownership, applicable migration semantics, complete image/ancillary licenses, native amd64 or explicit reviewed support disposition, required hosted evidence and frozen zero-actionable ten-image/security gates. No ARM64-only product scope is presumed.

Implementation would review the decision contract and currently-null-enforcing verifier together; pin build/image provenance; replace Compose health/initialization/volume assumptions; and map endpoints/presigning without changing canonical evidence or authority. Keep MinIO originals for an approved rollback window. Do not mount its disk as Seaweed storage.

Review `proposed-maintained-s3-replacement.md` and `replacement-rfc-artifact-index.json`. Older packets remain unchanged. No repository, route, policy, approval or task state was changed.
