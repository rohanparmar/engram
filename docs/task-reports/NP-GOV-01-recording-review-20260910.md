# NP-GOV-01: recording and lifecycle review increment

Status: **IN_PROGRESS; source planning only**. Delivery baseline:
`f27579d1d3f0ac7b22aa161f4fbe00f8f95e27a6`.

Fourteen individually read files, totaling 2,470 lines, add recording and runtime
lifecycle coverage at pinned DimOS commit
`3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`. The
[prior 139-file delivery](NP-GOV-01-robot-runtime-review-20260910.md) remains
unchanged. The exact disjoint union contains **153 of 2,513 source-file plans**;
**2,360 files remain unreviewed**. This is not implementation percentage, parity,
NP-GOV-01 completion or qualification.

## Evidence

The [increment archive](../campaigns/native-runtime/evidence/native-source-reviews-153-increment-20260910.tar.gz)
and [manifest](../campaigns/native-runtime/evidence/native-source-reviews-153-increment-20260910.manifest.json)
retain 14 archive members: new per-file plans/narrative, original research JSON,
separate content hashes/license notes, combined plans, exact prior139 member,
prior archive reference closure, exact checker source and full checker report.
No upstream source payload is newly copied into the repository. Archive SHA256:
`298d043558ba66c07b76aeaf7874d72f4d5cb5bc15a8a76bcecba2190bbbaf56`.

Extra research hash/line/license annotations were moved into a sidecar before
the first validator invocation to respect its closed schema. Original research
files remain retained and are not the validator inputs. No review disposition
or actual finding changed during this serialization step.

## Concrete implementation implications

- Python and Rust-wrapper APPEND modes replace selected streams. They cannot
  silently become Engram append-only admitted evidence storage.
- The Python tap has bounded enqueueing but unbounded drain/join; drops and
  append errors need durable gap and recoverable-prefix semantics.
- Replay uses floating-point wall time, with no local positive-speed validation
  or physical-output isolation in the reviewed file.
- Native CLI recording unlinks the target before startup; build work is
  unbounded and post-readiness process death only logs. Separate source capture,
  usable recording and completed artifact outcomes are necessary.
- Latest-arrival odometry is not proven sample-time alignment. Image codec
  defaults differ across generic/native/platform recorders; depth preservation
  and missing calibration remain explicit obligations.

Each row maps actual capability/task IDs, proposed native paths and concrete
acceptance scenarios. These are PROPOSED_NOT_IMPLEMENTED / NOT_RUN. Apache-2.0
headers were observed, not blanket dependency or distribution clearance. Store,
codec and Rust executable internals remain outside this batch. Optional native
runtime activation and locked architecture decisions remain unchanged.

## Validation and delivery limits

The focused existing `scripts/native_source_review.py` command and full output
are archived. It exited **1**, reporting SOURCE_REVIEW_PLAN_BLOCKED: all **153
supplied rows accepted**, with the expected incomplete whole-source census.
Safe regular-file archive members, every member byte/hash, exact139-plus14
union and original pinned Git blob/worktree byte equality were verified.
External packaging receipts are in
`/tmp/engram-native-census-next-20260910/delivery`.

Only focused source-plan validation, static archive/union integrity, repository
Markdown-link checks and whitespace checks are in scope. Full `just fmt`,
`just lint`, `just test`, strict site build, upstream tests, imports, downloads,
services and hardware are **NOT_RUN** for this assigned additive evidence-only
change. No executable implementation, policy, generated contract or dependency
changes. Independent review results follow. This report does not claim a merge.

## Standards

Reviewed fixed diff `f27579d...790a940c1f2f0e0e5df31d00349ffe186092f2dc`: exactly four additive documentation/evidence files. **Confirmed standards defects: 0. Optional smells: 0.**

`native-source-reviews-153-increment-20260910.tar.gz` and its manifest: independently verified the archive SHA256, all14 regular-file members, exact member sizes/hashes, safe paths, archived checker byte identity and prior-archive reference closure. No symlinks or traversal members. The combined153 rows are exactly the disjoint139-plus14 union; all prior139 rows and archived prior member remain byte-identical. Closed top-level/row schemas match the retained checker. Its retained report has153 accepted rows and exactly2360 missing-disposition issues, with no invalid supplied row. Exit1/SOURCE_REVIEW_PLAN_BLOCKED is accurately reported, not presented as acceptance.

All14 new source SHA256/blob IDs/line counts independently match pinned commit `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6` and its local source bytes; the2470-line total and Apache notices match. The sidecar preserves license limits and research annotations; normalized rows preserve original review fields. No upstream source payload, private capture, credential or model weight is newly bundled. This satisfies CONTRIBUTING.md's provenance and focused-change requirements without claiming distribution clearance.

`NP-GOV-01-recording-review-20260910.md` distinguishes source plans, implementation, qualification and architecture approval, preserves checker outcomes, and explicitly enumerates NOT_RUN checks. `engineering-ledger.md` is an exact prior-byte prefix plus the new entry, satisfying append-only evidence discipline. Commit790a940 carries the required DCO sign-off.

**Delivery boundary:** AGENTS.md/CONTRIBUTING.md and the PR template require exact validation results and visible skips. Full fmt/lint/test/site-build and upstream/runtime checks remain explicitly skipped for the assigned docs-only scope; this review does not waive or claim them. Only archive/source integrity inspection was performed here; no checker execution, runtime, builds, tests or source edits. Prior NP-GOV-01 remains incomplete.

## Spec

Fixed diff: `f27579d1d3f0ac7b22aa161f4fbe00f8f95e27a6...790a940c1f2f0e0e5df31d00349ffe186092f2dc`; four additive documentation/evidence paths. **No actionable Spec finding in this bounded increment.** No runtime, upstream import, tests, build or repository edits by reviewer.

**Requirements missing/partial:** Full NP-GOV-01 remains incomplete, correctly reported rather than hidden. Its supplied task requires “no unassigned source path is silently omitted” and “No DONE from source presence”. The archived report records exactly2360 missing-disposition issues, all of that class,153 accepted reviewed rows and SOURCE_REVIEW_PLAN_BLOCKED/exit1. Independently inspected the disjoint139+14 union: every original row is retained exactly. Missing whole-census rows are not invalid supplied rows, and153/2513 is not implementation progress. Registry composition, remaining source semantics and runtime acceptance remain open.

**Scope creep:** None. PRODUCT_SPEC states “The Native/DimOS package is a proposed capability inventory at a frozen source revision” (line74); DELIVERY_PLAN requires “exact inherited source IDs and acceptance clauses” (line57). New rows retain exact3d65f28 blob/line anchors, named task/capability mappings, proposed targets and acceptance scenarios. No executable source, dependency, generated contract or accepted policy is modified. Earlier specifications and139 evidence remain.

**Wrong implementation claims:** None found. All new rows say SOURCE_CONTENT_REVIEWED, NOT_IMPLEMENTED_BY_THIS_REVIEW and NOT_RUN; report preserves architecture/profile/device boundaries. PRODUCT_SPEC calls decision resolutions “not accepted ADRs/RFCs” (line80), respected here. File-specific observations about destructive APPEND, unbounded Python drain, Rust CLI unlink/build and float replay timing were checked against pinned source anchors; they are adaptation requirements, not invented Engram implementations or observed failures. Store/codecs/Rust executable internals are expressly excluded from this14-file batch.

Apache headers are reported as observations, with dependency/distribution clearance unclaimed. Full gates and strict site build are expressly NOT_RUN for the assigned evidence-only delivery; this review does not upgrade that status or grant NP-GOV-01/parity acceptance.

Spec findings:0. Full-task incompleteness remains2360 source dispositions plus stated semantic/qualification obligations.

Review summary: Standards 0 defects; Spec 0 actionable findings. Full census and product acceptance remain incomplete.
