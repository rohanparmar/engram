# PR221 followup evidence preparation

This additive packet retains selected original evidence with deterministic gzip
(mtime zero, no filename) and standard base64. It does not change the existing
519 evidence artifacts or the original 47- and 149-member packets. The fixed
Git references in INDEX.json identify existing bodies; they are not copied here.

For every member, INDEX.json records its original source path, exact original
bytes/SHA-256, gzip bytes/SHA-256, stored bytes/SHA-256, kind and selection reason.
The encoded files are immutable raw text. Decode base64 strictly, then decompress
gzip, and verify the original size and hash. Do not execute decoded scripts or
extract absolute source paths. Source paths are provenance labels only.

Run `python3 verify.py.txt /path/to/this/packet` for a stdlib-only readback. It
checks every member and authored control, rejects unsafe/duplicate/unindexed
members, and bounds decompression. The retained READBACK.json is this author's
verification, not an independent final delivery review. DECODED_SECRETS.json
records one execution of the unchanged canonical checker on all original decoded
source files. Its exact input paths, checker hash, output streams and scope are
retained separately; no rule or finding is suppressed. Final stored-tree checks
and independent review remain the delivery owner's work.

The collector's local checkout identity is distinct from a hosted job's tested
head/merge. Operations105–108 retain d80 root run34659079370/job103457689381 as
cancelled after its 30-minute limit, with partial successes and no full PASS.
Operations96–98 retain d80 conformance's actual sync assertion failure.
Operations100–102 support reported proto/database/quality terminal conclusions,
without adding unobserved per-job output claims.

Sync64 passed six lifecycle tests on dirty d80 with the exact client-after body;
its later diagnostic-only source and formatter65 body remain distinct. Lint66
covers its own after-format source. These are not a successor hosted full PASS.
Earlier package29–38 source-map limitations remain as recorded in the original
reviews and selection plan. The native upb proof is macOS-specific.

Current PostgreSQL resource diagnosis, subsequent corrections and hosted
acceptance, final packet checks/review, M1 completion and the historical squash
subject finding remain pending. This directory is prepared externally only;
no repository copy, API write or publication is performed by the packer.
