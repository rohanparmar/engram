# NP-GOV-01: voxel mapping source review increment

Status: **IN_PROGRESS; source planning only**. Baseline `4c434a67f26f92a29d45c78b87ab7e7f858ea780`.
Pinned DimOS `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`.

Five complete voxel grid/key/module/backend files, 522 lines, now have source
plans: **216 of 2,513 reviewed; 2,297 missing**. The
[prior 211-file review](NP-GOV-01-vendor-review-20260910.md), its archives and
all prior rows remain unchanged. This is source-review coverage, not engineering
completion, implemented parity or completed NP-GOV-01.

The [archive](../campaigns/native-runtime/evidence/native-source-reviews-216-increment-20260912.tar.gz) and
[manifest](../campaigns/native-runtime/evidence/native-source-reviews-216-increment-20260912.manifest.json)
retain 29 regular-file members, including exact five rows/216 union,
prior211 member closure, checker source/receipts/output, primary source anchors,
proposed task/test mappings and preserved initial timestamp-review correction.
Archive SHA256: `e3a67d0e82b9063135083c70378046549e5249cf4a1394bb3d57792913f66136`.
No upstream source bodies, private captures or runtime credentials are copied.

## Findings and boundaries

- Configured world-frame labels do not transform or validate incoming frames.
  Missing timestamp leaves the previous timestamp unchanged; only an initially
  unset or otherwise zero/falsy stored value falls back to wall-clock time when
  constructing an uncached output. That clock fallback is not source freshness.
- Aggregate output derives from the last observation and clears pose; it does
  not establish independent multi-input canonical lineage.
- Packed CPU range excludes the negative endpoint described by key-layout prose;
  finite/size validation and memory budgets are not explicit in these bodies.
- Column carving replaces all heights in touched XY columns. GPU erase followed
  by activation has no transactional rollback, and cache release is not in a
  finally block. External Open3D/NumPy behavior is not thereby qualified.
- Negative emission counts are not explicitly rejected. Iterator cleanup is
  present, but complete transport stop/persistence remains with external owners.

Initial prose incorrectly grouped missing timestamps with zero fallback. The
complete initial review/checker records are preserved; corrected rows distinguish
missing-after-prior from initially unset/zero. Only that grid reason changed.

## Evidence disposition

Existing closed-schema checker accepted 216 rows with no invalid rows and 2,297
missing dispositions. Its **exit 1 / SOURCE_REVIEW_PLAN_BLOCKED** accurately
preserves incomplete global census. Bounded source/blob, disjoint union and full
archive readback passed. Repository-aware link and whitespace receipts, exact
commands and four-path hashes are retained externally under
`/tmp/engram-native-voxel-census-20260912/delivery` for coordinator review.

All proposed NP-MAP-01/03 runtime tests remain **NOT_RUN**. Full `just fmt`,
`just lint`, `just test`, upstream imports/tests/builds, scans, services, physics
and hardware are **NOT_RUN** for this documentation-only slice. Source headers
identify Apache-2.0; they do not approve all external dependencies or distribution.
D-01/D-02, native APIs, qualification policy and physical permission are unchanged.
Independent source review correction is retained; final delivery review remains
pending. No task promotion, native activation, commit or publication is claimed.


## 2026-09-12 retention supplement

The signed 29-member increment and its manifest remain byte-identical. Its
initial-history selection omitted the alias `prior-builder-reference.py.txt`;
the exact 12,493-byte body was already retained as `vendor-15/build_review.py`
in the referenced 211 archive, so the source was not lost. A new
[supplement](../campaigns/native-runtime/evidence/native-source-reviews-216-supplement-20260912.tar.gz) and
[manifest](../campaigns/native-runtime/evidence/native-source-reviews-216-supplement-20260912.manifest.json)
retain that exact alias plus the four finalized original/corrected Spec review
records. The manifest binds both predecessor archives and the alias equality.

The source review's timestamp finding is closed in the corrected review; this
addendum retains its history and does not imply new source or runtime evidence.
All five supplementary bodies and safe archive entries verified exactly.
The earlier report remains the historical delivery preparation account; full
census is still incomplete and proposed runtime tests remain NOT_RUN.
