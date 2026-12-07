# EMP-RFC pending: Local HUMAN image-teaching correction

- **Status:** Draft implementation candidate
- **Authors:** Engram integration agent
- **Created:** 2026-09-14
- **Discussion:** Pending working pull request
- **Supersedes:** None
- **Superseded by:** None

## Summary

Add one explicitly installed personal-memory operation: the original HUMAN
author corrects a `normal_location` testimony to a different existing ACTIVE
PLACE, keeping the same canonical OBJECT, exact Scope and original world-valid
interval. Append a new HUMAN PROPOSED Claim, `CORRECTS`, original `DERIVED_FROM`
evidence and a typed audit. Preserve every original Event, Claim, image choice,
Entity and alias. Return attributed history through a new current authorized
read. No accepted Belief or independently observed location is inferred.

This is the bounded Engram/Homewalk campaign assignment under
the recorded approval (`docs/campaigns/persistent-memory/APPROVALS.md`), not formal
completion of M2-008. Its task dependencies and accepted-Belief projection
criteria remain open. The existing
[owned_by correction draft](proposed-memory-correction-contract.md), including
its default-deny canonical Authority adapter, retains its exact meaning.

## Motivation

The image-teaching owner stores immutable HUMAN PROPOSED Claims and exact image
lineage, but has no correction operation. Its v1/v2 read reconstructs only the
original Claim. The generic correction decoder and projector support only
`owned_by`; its candidate also copies the target confidence. Reusing that
profile for image correction would misstate both permission and new HUMAN
intent. Appending an ordinary second teaching would not record a correction.

## Detailed design

`HomewalkHumanImageCorrection` is a separate closed payload and registry:
`engram.homewalk-human-image-correction/v1`, Event type
`engram.homewalk.human.image.teaching.corrected`, schema
`homewalk-human-image-correction-v1`. It reuses `CorrectionAssertion`, `Scope`
and `TimeInterval`. Required signed fields name the original source import and
request SHA256, original image assertion Event, current target Claim, same
OBJECT, `normal_location`, replacement PLACE, explicit original validity,
finite confidence in [0,1] including zero, and a bounded nonempty rationale.
No new coordinates or fabricated image selection are accepted. `CORRECTS`
means the old testimony was wrong over that interval; ordinary changed
circumstances, withdrawal and identity reassignment are separate operations.

Use the existing two-step public pattern: admit a complete newly signed HUMAN
Event under current REVIEW permission, then consume that exact correction
against the original import/assertion with current controller IMPORT access.
The consumer reopens the original source request, signed assertion, image index,
selected RGB bytes and normalized exact evidence. Both canonical endpoints
must remain visible ACTIVE Entities of their required kinds. The original
author must equal the correcting HUMAN. The explicit world interval and Scope
must equal the original, and the replacement PLACE must differ from the current
target's value. A stale target or competing correction conflicts; no
newest-record-wins rule is introduced.

Serialize one correction history under the existing READ COMMITTED transaction.
Allocate new canonical IDs once; append through the canonical Claim/lineage
owners and retain the exact signed operation identity atomically. Exact retries
return the same IDs, while changed content conflicts. Recheck current grants,
source permissions, installed personal policy, evidence and endpoints after
I/O and locks, immediately before commit. Failure creates no canonical effects.

Extend `memory_correction_audit` with an explicit local-image contract branch,
retaining the original branch's non-null Authority ID/epoch and owned_by
guards. The new branch records actual HUMAN admission, controller grant and
original image/source correlation; its canonical Authority fields are absent.
A capability grant ID or source-policy epoch must never be cast to an
`AuthorityReceipt`. The new audit must exactly bind the new Claim, CORRECTS,
DERIVED_FROM and original indexed Claim, including actor, scope and interval.
Rationale remains in the signed Event, not duplicated into telemetry.

## Compatibility

Use separately pinned `engram.local-homewalk-receiving/v7` with required
`image_history_contract: "engram.homewalk-image-teaching-history/v1"`, retaining
the personal/v6 fields and existing source profile and native installation.
The receiving file is separate from `LocalHomewalkContext`'s scope fingerprint;
changing its version must not change existing identity/index/grant bindings.

Expose `GET /v1/homewalk/image-teaching-history` and a separately named SDK
operation. Its closed result contains original and correcting canonical Claims,
exact CORRECTS lineage, current testimony selection, original image/source
references and current read time. All Claims remain HUMAN PROPOSED. Bound each
chain and total response; refuse competing or incomplete lineage. Source-import
and selected-evidence operations remain explicitly personal/v2. The old
`query_image_teachings` operation is never silently upgraded.

Old v1/v2 reads must refuse corrected history. A forward restrictive SELECT
policy on the image index checks complete canonical visibility and takes a
shared transaction scope latch through a VOLATILE invoker helper. Correction
takes the exclusive same latch before its first index read, enforced again by
audit insertion. This also serializes old requests already in flight. Subsequent
READ COMMITTED canonical reads see the committed correction after a wait.

The new owner checks correction audits only for the selected assertion IDs and
returns `UNSUPPORTED_CONTRACT`/HTTP400 for old-protocol requests. A frozen old
binary's existing canonical lineage reader rejects incident `CORRECTS` with a
value-free `DIGEST_CONFLICT`/HTTP409. Both preserve unrelated name and ID lookups.
Do not raise root-specific protocol failures inside RLS: PostgreSQL can evaluate
that policy before the name filter, rejecting unrelated objects. Unknown audit,
Claim or lineage visibility still raises instead of yielding empty success.
The explicit history marker selects a protocol, never permission, and remains
required for correction insertion.

## Security, privacy, and safety

The installed source-policy snapshot must already permit the new correction
Event type for the original HUMAN. Schema registration or receiving/v7 does
not confer that permission. The local site policy is append-once and retained
Events require its exact SHA256 and epoch. Refuse absent permission without
changing policy or history. A new explicitly provisioned receiver can include
this permission before its original teaching. Existing installations lacking
it need a separately supported policy-evolution owner, presently unavailable;
this change supplies no implicit rotation, reseed or Event-type alias.

Current REVIEW/IMPORT and independent MemoryRead/EvidenceRead capabilities,
tenant/site/purpose/privacy, evidence retention and revocation remain required.
Participant consent stays NOT_REQUIRED only within the already-approved
explicit personal profile. The local-image branch is attributed testimony
authorization, not production correction Authority, a consent grant, a
qualified observation, or a model/physical-action promotion.

## Validation and observability

Exercise the signed public decoder and configured receiver/SDK seams. Prove
original import/teaching, correction, exact retry, cold Hub and actual database
restart, correction-aware history and exact evidence. Preserve original
fingerprints and canonical IDs, new explicit zero confidence and HUMAN PROPOSED
status. Reject changed content, stale/concurrent target, wrong author/object/
place/scope/time, missing evidence, expired policy/grants and revoked REVIEW,
IMPORT or reads, including revocation after a blocking lock, without effects.

Prove identical source-profile/index IDs across receiving/v6→v7, old reads
before/after correction, a frozen old binary on the migrated database, both
read-first/correction-first schedules, missing/invalid marker, hidden audit,
rollback and cold reopen. Preserve old owned_by audit/schema/Authority tests and
participant behavior. Run generated compatibility and root fmt/lint/test plus
independent Standards and Spec review. These fixtures do not establish physical
capture, empirical qualification or Homewalk-owned joint acceptance.

## Migration

Apply only a forward migration after 0044. Preserve historical migrations,
descriptors, original data and the old audit branch. Install the new binary and
explicit receiving/v7 only with the existing required policy permission.
Retain the read fence on rollback; an older executable must refuse affected
history. No destructive down migration or automatic source-policy upgrade.

## Alternatives

- Another ordinary teaching loses CORRECTS identity and stale-target semantics.
- The owned_by adapter changes predicate/confidence/Authority meaning.
- Only rejecting receiving/v7 in old binaries leaves old binary plus v6 unsafe;
  globally banning older Hub runtimes is broader than this image-read fence.

## Unresolved questions

The local candidate implements the migration, atomic owner and public history;
configured restart and frozen-reader concurrency evidence is recorded in the
task report (`docs/task-reports/E-05-homewalk-teaching-correction-20260914.md`).
Independent runtime review, authorization/rollback, database restart and actual
fresh-consumer evidence are recorded in that report and the published handoff.
The full root test and final test-checkpoint review remain required. Source-policy
evolution, withdrawal, wrong-OBJECT selection compensation, ACTIVE-to-ACTIVE
identity reversal, accepted-Belief projection and physical LOOP-B qualification
remain separate requirements.

## Decision

Independent runtime review found no implementation defect; the required full
root gate and test-checkpoint review remain pending. The bounded campaign/personal
approval permits building this local candidate; this document does not record
a new maintainer acceptance, source-policy activation, stable EMP release,
production correction grant or completed M2-008/joint acceptance.
