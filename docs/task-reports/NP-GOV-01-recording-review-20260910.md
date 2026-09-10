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
changes. Independent root review is pending; no push/PR/merge is performed here.
