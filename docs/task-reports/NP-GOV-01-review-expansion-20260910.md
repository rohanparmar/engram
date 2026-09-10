# NP-GOV-01: retained source-review expansion

Status: **IN_PROGRESS; source review and implementation remain incomplete**.
Baseline: `6c407c70be1c3549083e841e559d5c75e5ab3ced`.

This documentation-only delivery retains six disjoint source-review batches for
the pinned upstream commit `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`, tree
`328630283c0fe7e6ada3a661219274a7a374f14b`. Earlier specifications, planning
documents, source archives and review receipts are preserved.

| Reviewed source surface | Files |
| --- | ---: |
| Previously unrouted paths | 31 |
| Native SDK | 35 |
| Runtime configuration, lifecycle and resources | 25 |
| Contribution, license and package-build policy | 7 |
| Primary module and composition ownership | 8 |
| Transport, clocks and transforms | 22 |
| Total disjoint reviewed paths | 128 |

The existing checker processed the exact combined review plans once: **128 of
2,513 files reviewed, 2,385 missing, zero invalid supplied plans**, exit 1 with
`SOURCE_REVIEW_PLAN_BLOCKED`. Every remaining reported issue is a missing
per-file disposition. This is source-plan coverage, not an implementation
percentage or semantic proof of dependencies. Proposed implementation paths and
test selectors are future work, not executed capabilities.

## Retained evidence

The [archive](../campaigns/native-runtime/evidence/native-source-reviews-128-20260910.tar.gz)
contains each batch's individual JSON and narrative review, the combined plans,
combination provenance, final checker report and the exact checker source.
The [member manifest](../campaigns/native-runtime/evidence/native-source-reviews-128-20260910.manifest.json)
records all byte counts and SHA-256 hashes. Archive SHA-256:
`ba3a7ab56b292c8b224bfebcff39012abff84439f10e6883fdd97295bc66b4af`.

Packaging verified that the six batches have no overlapping paths, their exact
union equals the combined 128 entries, and all 17 archived members equal their
input bytes. Archive verification reruns no upstream code or capability tests.

## Implications for implementation

The per-file narratives trace native work that must be implemented and tested:
bounded lifecycle and restart ownership; transport retry and delivery semantics;
safe payload decoding; clock failure and transform freshness; explicit package
build profiles; and artifact-specific provenance. These are findings about the
pinned source. No upstream module was imported or executed for these reviews,
and no exploit, benchmark, hardware support or empirical qualification is
claimed. Root licensing and contribution-policy review do not establish rights
for every dependency, model, scene or other artifact.

The optional native-runtime RFC remains Draft/Pending. This archive accepts no
locked decision, activates no runtime, changes no consent or policy, and grants
no effect authority. NP-GOV-01 still needs the remaining 2,385 file reviews and
complete registry/composition coverage; implementation and qualification remain
separate obligations.

## Verification

Archive member and exact-union checks passed during packaging. Documentation
link and strict build results are recorded in the delivery receipt. Full
`just fmt`, `just lint` and `just test` are not repeated for this documentation
and evidence-only change; no executable source, dependencies, canonical
contracts or generated bindings change. The separate baseline integration run
has its own fixed-source evidence and is not certified by this report.

Observed delivery checks: the repository-aware link check on this report and
the ledger passed; `python -m mkdocs build --strict --site-dir <isolated-output>`
passed in 2.57 seconds; `git diff --check` passed. Exact commands, output hashes
and logs are retained in the external
`engram-integrated-evidence/2026-09-10-source-reviews-128-delivery` directory.
Only this result paragraph was added after those documentation checks.
