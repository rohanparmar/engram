# Pinned upstream census: partial source-review prerequisite

Status: **IN_PROGRESS; NP-GOV-01 acceptance remains open**. This is a bounded
prerequisite of the [integrated product plan](../../planning/2026-09-10-integrated-product/PRODUCT_SPEC.md),
not a claim to have implemented the native platform.

## Frozen sources

The [supplied native specification archive](sources/native-dimos-spec-20260907.tar.gz)
contains the exact NP-GOV-01 task in `tasks/agent_tasks.jsonl`, CAP-GOV-01 in
`capabilities.jsonl`, the baseline and unchanged source-audit tooling.
The [input inventory](../../planning/2026-09-10-integrated-product/SOURCE_INVENTORY.md)
and [preservation provenance](sources/README.md) retain every supplied member hash.

Upstream commit: `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`.
Tree: `328630283c0fe7e6ada3a661219274a7a374f14b`.
Registry blob: `c92c90c349358997b8e26231a48b001b0bcefe90`.

The [research archive](evidence/pinned-source-census-20260910.tar.gz) and
[archive checksum](evidence/pinned-source-census-20260910.sha256) retain the actual
Git census, audit output, acquisition provenance, source-surface inventory and
31 per-file reviewed dispositions. Every archived member was compared byte for
byte against its research output before inclusion. `RESEARCH_RECEIPT.md` records
the command, exact source anchors, failure and limitations; subsequent
`unrouted-reviewed.json` and `.md` record the individual reviews.

## Observed coverage

| Surface | Actual result | Boundary |
| --- | --- | --- |
| Tracked source | 2,513 paths with blob and mode | Presence does not prove semantic review |
| Python extraction | 1,580 parsed files, 12,444 public names/methods | Includes tests; no runtime imports or behavior proof |
| Registry names | 157 blueprints +155 modules equal supplied seed | Name equality does not prove complete composition equivalence |
| Direct registry target files | All312 entries resolve to224 unique existing files | Target symbols and transitive graphs still need review |
| Individually reviewed gaps | 31 files /8,544 lines;18 IMPLEMENT,7 TEST,4 DOCUMENTATION,2 BUILD | Proposed owners, targets and tests; no implemented-test credit |
| Remaining individual review | 2,482 tracked paths | Prefix assignment cannot close them |
| Git LFS | 279 pointer paths | Payloads not acquired or qualified |

The original strict supplied audit returned **exit2, FAIL**, with zero reviewed
rows and31 unrouted paths:2,544 issues. The later31-file review is a separate
artifact and does not rewrite that historical result. It identifies scene
cooking, build configuration, package bootstrap and experimental navigation
documentation obligations. The source-derived cache, override-order, sidecar,
subprocess and geometry concerns in the review remain static findings requiring
appropriate implementation decisions and future tests.

## Closure still required

Every tracked file needs a real source review, accountable disposition, task,
native target and concrete acceptance plan. Registry graph/config/ports/services,
CLI command behavior, native API and model/backend/asset semantics need explicit
coverage beyond mechanical extraction. Required assets need their own license,
provenance and qualification receipts. No runtime source was ported in this
census; a root license declaration cannot approve every asset or dependency.

The supplemental review-plan checker is a bounded implementation under active
review. Its report cannot replace semantic review, actual tests, accepted
exclusions, device evidence or NP-GOV-01 full acceptance. The supplied originals,
canonical task statuses, policy rules and generated contracts remain unchanged.
