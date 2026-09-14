# E-05: Personal HUMAN image-teaching correction

Status: implementation in progress. Branch
`task/E-05-homewalk-teaching-correction-20260914`, base
`b5ed08630d22d9a1a474b78dd124a94dca8e74de`. The clean existing fresh-agent
checkout was reused after its original branch was committed and pushed at
743c90a5; six worktrees remain. The separate personal checkout completed its clean b5ed0863 full-root gate
and published terminal documentation merge 2c51a8bf; its runtime is unchanged.

The user-assigned Engram integration objective and recorded campaign/personal
approvals govern this bounded slice. M2-008 and dependencies M2-002/M2-003/M2-006
remain TODO; this does not claim accepted-Belief projection or milestone
completion. FR-CLM-003's immutable correction history and the existing Claim,
lineage, image evidence, source-policy and capability owners remain required.
The exact local semantic candidate is
[the image-correction RFC](../rfcs/proposed-homewalk-image-correction.md).

## Scope and source findings

The original HUMAN author can correct a `normal_location` testimony to a
different existing ACTIVE PLACE, keeping the same OBJECT, exact Scope and
explicitly confirmed original world-valid interval. A new signed confidence,
including zero, replaces no historical value. The intended owner appends HUMAN
PROPOSED Claim/CORRECTS/DERIVED_FROM/audit atomically and retains original
history. Withdrawal, wrong-OBJECT association, identity merge/reversal,
accepted-Belief projection and qualified physical observations remain separate.

Source audits at frozen b5ed0863 are retained in
`/tmp/engram-personal-correction-next-slice-b5ed0863-20260914.md` and
`/tmp/engram-image-correction-compatibility-b5ed0863-20260914.md`.
The old correction owner is strictly owned_by and copies the old confidence;
its canonical Authority receipt cannot be fabricated from a Homewalk grant.
The local-image audit therefore needs an explicit branch preserving old guards.

Receiving configuration has a separate identity from the source scope
fingerprint. The new history route can retain old index identities, but old
binaries have no runtime schema-version fence. The proposed selective RLS
read fence must serialize with correction commits, including old in-flight
readers, and raise rather than silently omit protected history.

The source-policy snapshot is append-once. New correction Events must already
be permitted for the original HUMAN; this slice will refuse missing permission
without policy changes, reseeding or an alias to an old Event type. This
prerequisite can be explicitly provisioned before an original teaching. Policy
evolution for previously installed policies without it remains unavailable.

## Signed-input tracer

The agreed test seams are the new closed signed Event payload and the existing
configured public source/correction/history/evidence interfaces. The additive
`HomewalkHumanImageCorrection` reuses `CorrectionAssertion`, `Scope` and
`TimeInterval`, with explicit original import/request SHA, image assertion,
target Claim, confidence and reason. All bindings were regenerated from the
canonical Protobuf source. Descriptor 0022 retains the new additive draft
contract; no stable protocol release is implied.

The exact descriptor SHA256 is
`74bd026b2ce85120c5167633f2b7dd0dfdb384bee45280a262dec90aafa431ca`,
source-tree SHA256
`f31dc5919f9e3aa8e001ed57440a9186635957db3351577c922cbca7df1a422e`.
Existing descriptor rows/bytes and image-teaching validator identity stay
unchanged. The new validator remains independently selected and grants no
source-policy permission.

Python's public signer first fails with `UNREGISTERED_SCHEMA` (one test,
0.004 seconds; `/tmp/engram-image-correction-authoring-red-20260914.log`).
After the closed decoder/registration, the signer round-trip passes in
0.006 seconds, preserving exact intent, nanosecond validity and signed zero.
The four-case complete authoring suite passes in 0.009 seconds, including
missing intent, invalid priors, changed predicates, untyped PLACE, invalid time,
unbounded rationale and unknown/duplicate/oversized wire:
`/tmp/engram-image-correction-authoring-complete-20260914.log`.

The Rust public decoder test first fails to compile because the new module is
absent (`/tmp/engram-image-correction-core-red-20260914.log`), then passes.
The completed four new and four original image-teaching decoder tests pass
after a 2.53-second build, each test binary reporting 0.00 seconds:
`/tmp/engram-image-correction-core-complete-20260914.log`.
These are schema/signing checks, not configured receiver, source authorization,
canonical correction, restart, conversational or joint acceptance.

The public correction-admission tracer first fails compilation with the missing
`ImageCorrectionAdmissionStore`
(`/tmp/engram-image-correction-admission-red-20260914.log`). The new independently
selected wrapper reuses the existing current capability and exact signed-source
transaction, including nested Scope, role, source-policy, conflict and final
expiry checks. Its test binary now compiles
(`/tmp/engram-image-correction-admission-build-20260914.log`); the PostgreSQL
test itself has not yet run. This is not source-admission execution evidence.

Root fmt passes. Protobuf descriptor policy/binding and Buf FILE compatibility
against fixed b5ed0863 pass, with logs
`/tmp/engram-image-correction-proto-build-20260914.log` and
`/tmp/engram-image-correction-proto-breaking-20260914.log`. The canonical C-02
generator refreshes and verifies 653 file identities. Full protocol checks,
root lint/test and runtime acceptance remain pending.

The first durable root lint exits 101 in 83.823 seconds with stable before/after
working-source SHA256
`6c576d3e5ad8cb20e60a26f5e47b48baa512d63e2d5ceca614c025fa42b2b998`:
`/tmp/engram-durable-gates-20260913/image-correction-draft-lint-20260914.json`,
log SHA256 `6bfabc3c42bcf69f90187abc3e9c2f293813ac2e4ad87a2ffb69c8bf3fd926d6`.
Clippy requires nesting the new EntityValue alternative with the existing
equivalent patterns. The narrowed retry then identifies the test's empty
String construction. Both mechanical fixes preserve the wire checks. Clippy
for all core/Hub targets subsequently passes in 56.06 seconds:
`/tmp/engram-image-correction-clippy-retry-20260914.log`. The corrected root lint
is still required; the failed receipt remains retained.

## Remaining verification

Atomic correction and history/read fence implementation, adversarial admission,
runtime and SQL concurrency tests, complete generated compatibility checks,
root test, independent Standards/Spec review and the final executable handoff
remain required. No correction endpoint or successful canonical correction
journey is published by this checkpoint.

## Executed admission and corrected lint receipts

Corrected root fmt passes in 6.178 seconds. The full root lint then passes in
189.130 seconds with identical before/after working-source SHA256
`48f10c45a1e42e3c78bd2a838f76aaf665faba3a9808c15ea18ea4a6e35710d9`:
`/tmp/engram-durable-gates-20260913/image-correction-draft-lint-retry-20260914.json`,
log SHA256 `946161b474aec01e48beb45d0337ff6a749121a96a8c4e9bb7e17b6d0dc49b83`.
Package integration is explicitly disabled in this lint environment; this
result is not package qualification or full root test evidence.

After the separate frozen personal full run completes all its PostgreSQL and
projection phases, the new admission case and original image-admission control
run through `bash tests/site-ledger/postgres.sh` with exact selectors
`image_teaching_cases::image_correction_source_uses_explicit_policy_and_current_review`
and `image_teaching_cases::image_teaching_source_preserves_exact_human_intent_and_retry`.
Both pass in 31.646 seconds total, using the same unchanged working-source
identity as lint. Receipt:
`/tmp/engram-durable-gates-20260913/image-correction-source-admission-20260914.json`;
log SHA256 `722e2094e9c5a3487f784be83c90f7e74905f71a0615ddc7498a906ec34ba70b`.
The new case demonstrates explicit schema selection, an already permitted new
Event type, exact admission/reopen/retry, refusal after current REVIEW
revocation, and no Claim/alias/correction-audit effects. Original image
admission remains closed to the correction schema and passes its positive
control. This is synthetic authority/source admission, not a canonical
correction or physical/joint result.

The parent recorded the newly created container's exact ID, creation time and
sole anonymous PostgreSQL mount. After terminal success it verified container
absence and that the exact local anonymous volume had no container references,
removed it without force and verified absence. The bounded cleanup receipt is
`/tmp/engram-image-correction-source-cleanup-20260914.json`; unrelated resources
were untouched. No overlapping heavy database test ran.

## Source-admission checkpoint before canonical composition

The schema/signing and current source-admission implementation is checkpointed
before extending the configured correction journey. This checkpoint has no
correction consumption or history endpoint and is not a completed correction
slice. The exact source-admission and corrected root lint receipts above apply;
full-root, independent review and canonical/public/restart acceptance remain
required after the complete slice. The separate personal branch's full test
passes at clean b5ed0863; its documentation merge 2c51a8bf changes no runtime or
test bytes. The current branch does not reuse that result for its new behavior.
