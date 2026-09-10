# NP-GOV-01: supplemental source-review plan checker

Status: **IN_PROGRESS; full task acceptance remains open**.
Assigned bounded objective: preserve the new integrated plan, reconcile the
pinned native source census and implement a fail-closed review-plan checker.
Original canonical and supplied task statuses are unchanged.

## Scope and implementation

NP-GOV-01 requires a frozen source ledger and forbids silently omitted paths.
The supplied tool extracts useful registry/AST evidence, but cannot alone verify
review-plan closure. [Census evidence](../campaigns/native-runtime/pinned_upstream_census.md)
records the actual2,513-path inventory and remaining2,482 individual reviews.

The new [CLI](https://github.com/rohanparmar/engram/blob/9e93795/scripts/native_source_review.py) reads pinned Git objects
without importing upstream modules. It checks commit/tree/registry identity,
exact path/blob, named reviewer/owner, disposition, linked known capabilities
and tasks, declared native targets and concrete proposed acceptance selectors.
Missing, stale, extra, malformed and duplicate inputs fail. Source review cannot
claim executed tests, implementation, qualification or approved exclusions.
Output must be new and separate from its inputs; existing evidence is not
silently overwritten. No additional package dependency is required.

Run `python3 scripts/native_source_review.py --checkout PINNED_GIT_CHECKOUT
--bundle EXTRACTED_SUPPLIED_BUNDLE --reviewed REVIEW_JSON --out NEW_DIRECTORY`
on one shell line. Exit0 means SOURCE_REVIEW_PLAN_COMPLETE only; exit1 retains
a structurally processed but incomplete report; exit2 means invalid inputs or
execution failure. Even exit0 does not certify semantic review quality or runtime
behavior. Never count source presence as a passed implementation test.

The [tests](https://github.com/rohanparmar/engram/blob/9e93795/tests/native_source_review_test.py) invoke the public CLI on
real synthetic Git repositories. The root test script includes them. Its existing
C-02 source manifest is regenerated through the canonical generator after that
registration; no hand-edited generated bindings or old source archives.

## Evidence and remaining work

Development RED/GREEN logs and real-census report are retained outside source at
`/Users/rohanparmar/Desktop/engram-integrated-evidence/2026-09-10-native-source-review`.
The ten public CLI tests passed in3.314seconds after negative annotation coverage.
The real pinned run accepts31review plans and returns exit1 with2,482 missing
paths. These are expected honest incompleteness results, not task acceptance.
Final independent review and the required combined root gates remain pending at
this checkpoint; their later receipts must identify the exact tested revision.

Compatibility: no new EMP release, runtime/physical dispatch, canonical Belief
writer, policy, retention/consent rule or model promotion. [Optional native
profile RFC](../rfcs/proposed-native-runtime-profile.md) remains Draft. Original
specs and previous planning bytes are retained in verified archives; the new
integrated spec/timeline remain unchanged by link portability repair.

Still open:2,482 file reviews, complete registry composition/CLI/native/backend
semantic coverage, asset qualification and actual feature acceptance. Mock and
source-plan checks cannot close those obligations. Hardware, models, physics,
Homewalk consumer execution and deployment checks were not run for this slice.

## Independent review and durable receipts

Both independent Standards and Spec axes report no blocking defects in the
bounded checker at their recorded source hashes. [Development/review archive](../campaigns/native-runtime/evidence/native-source-review-development-20260910.tar.gz)
retains17 byte-verified members, including exact source snapshots, test logs,
real incomplete-census reports and the separate review narratives. [Checksum](../campaigns/native-runtime/evidence/native-source-review-development-20260910.tar.sha256)
identifies the archive. Formatting may alter layout after these source snapshots;
any behavior change requires renewed focused validation and review.

New planning/census/report/RFC repository-aware link checks pass. The first local
formatting attempt lacked `.venv/bin` on PATH and stopped before clang-format;
the installed pinned executable was present. Subsequent commands explicitly use
that PATH prefix. This is recorded as an environment failure, not a passed gate.
