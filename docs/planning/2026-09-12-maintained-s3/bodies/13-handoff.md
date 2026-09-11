# Disposable S3 copy and rollback-original evidence

**PASS**,6.892412083s: authenticated S3 copy from exact baseline MinIO `sha256:cf23643a6cf9ce159c57643ceb88279e431262282428c9e0bf3a7ef1a97e84b4` to fixed-development SeaweedFS `sha256:ef6596f027c59488ad780d9b9ae63381e0800ba741526ed477cd8de50dca6462`. Receipt02 raw log SHA `e30fe159e37a7806a14e4858839f80f42076b005b66820fe5c3fa7b4357222f7`.

The declared corpus was three distinct payloads: valid857-byte/two-channel/four-message MCAP,32-byte UTF-8 text,19-byte opaque binary including zero/non-UTF8 bytes (908bytes total). Source was seeded once. Actual authenticated source GET responses supplied destination PUT bodies; no target seed from local fixture and no MinIO disk mounted in SeaweedFS. Both endpoints/volumes were distinct, new and owned.

All target GET bytes/SHA256, lengths, content types and user metadata matched the originals. All three ETags happened to match in this sample; equality was recorded, not imposed as a cross-backend guarantee. Target last-modified times reflected the later PUT (19:53:33Z versus source19:53:29–30Z), so original modification-time preservation is not claimed.

After copy, the original endpoint served all original objects unchanged via authenticated GET/HEAD and previously retained presigned targets. Exact original ETag, last-modified and metadata remained unchanged. This demonstrates rollback by retaining the source, not reverse-copying or a production cutover. Source objects were not deleted or rewritten during acceptance; both disposable volumes were removed only during authorized cleanup.

One unchanged actual Engram PresignedGetSource case read the migrated MCAP and passed digest/signature/unrelated-CA/expiry refusals (one passed,zero ignored;0.01s test time). Binary SHA `68ad5244102fbe1c66f2d7d6071b31da4baac91f4186cd2ffe66755eb2860b39`, Engram source63ad97e. Its legacy MinIO label is retained harness nomenclature; actual target was the inspected Seaweed image.

Owner-verified cleanup removed both containers, both volumes and the network; final owned inventories empty. No retries, image/dependency/source/configuration/route/approval changes, scans/builds, PG or active volumes. No failure occurred in this experiment; earlier independent Seaweed failures remain in their original artifacts.

Limits: small single-part unversioned fixture only; no retention/legal-hold/IAM/encryption/multipart/concurrent-write semantics, large inventories, general durability, hosted architecture, live device or production migration. Existing fixed-dev prerelease/security/license and startup-readiness limitations remain. This is bounded migration evidence, not approval/adoption.

RESULT.json records exact objects, identities and cleanup. prepared-source.json binds helper bodies; receipt-verification.json verifies terminal raw logs; member-sha256.json references retained evidence without duplicating caches/images. Synthetic credentials/private certificates remain local and are not included in the index.
