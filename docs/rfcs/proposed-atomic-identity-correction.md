# Atomic corrected-SAME identity history

- **Status:** Implementation draft under the approved bounded E-04 campaign;
  independent review and acceptance evidence pending, not an EMP release.
- **Authors:** Engram campaign implementation agents.
- **Created:** 2026-09-06.
- **Discussion:** `task/E-04-external-mappings` and the E-04 task report.
- **Supersedes:** No protocol or historical migration.
- **Superseded by:** None.

## Summary

Allow one explicit HUMAN correction to reverse a previously committed merge and
apply a fresh SAME hypothesis/resolution to the original observed Entity within
one caller-owned transaction. Preserve all immutable history, deferred final-state
validation, current projection guards, existing role/scope checks and Claim
lineage. This is not an ACTIVE-to-UNRESOLVED transition or native-source proof.

## Motivation

Canonical M2-010 requires "Create compensating events for later split/merge
correction"; M2-001 preserves observation-to-candidate lineage. FR-ID-003 requires
reversal through compensating history without deleting Events. The product's
Entity model section records affected Claims in merges and requires splits to reproject them.
The supplied E-04 task combines corrected matches with once-allocated identity.

A real PostgreSQL test first exposed SQLSTATE `23514` at COMMIT after all whole
canonical owner calls succeeded. `require_entity_split_members` from migration
0010 requires the observed Entity's final projection to be restored UNRESOLVED.
A fresh corrected SAME leaves that same Entity MERGED to its corrected target,
so the original final-state predicate rejects this atomic history sequence.

## Detailed design

Migration0035 replaces only the split-members trigger function. The trigger
remains DEFERRABLE INITIALLY DEFERRED. All original member counts, exact Claim
sets, source/target checks and old Event distinctions remain. The ordinary
restored projection is unchanged, additionally requiring no current merge ID as
already required by migration0017's Entity CHECK constraint.

A different final projection is accepted only when it is a fresh, uncompensated
HUMAN merge of that exact original observed Entity. Its current merge ID and
target must match the final projection. The split, new merge and new resolution
must name the same correction Event, HUMAN actor and exact purpose scope. The
new hypothesis must differ from the compensated hypothesis and retain the
original observed Entity; its source prior status remains UNRESOLVED. The
resolution must be the actual new merge's MERGE_EXISTING_ENTITY outcome. The
existing new-merge/outcome constraints independently validate that complete
canonical history, selected probability and affected Claim sets.

No parallel correction table, synthetic observation, rewritten probability,
caller verdict or label-derived UUID is introduced. Writers still use the
complete EntityRegistry and IdentityWorkflow transaction helpers. The final
canonical projection is not reset by exact retries of older history.

## Compatibility

Historical migrations and stored Events remain byte-identical. Existing APIs,
generated clients and protocol descriptors do not change. Ordinary reversal
remains valid; unsupported CONFIRM_NEW correction remains an explicit conflict.
An unrelated subsequent merge Event is not treated as the same atomic correction.
Multiple newly appended correction cycles in one transaction are not enabled.

## Security, privacy, and safety

There are no ACL, RLS, source-policy, consent, retention or physical-dispatch
changes. Current canonical owner checks remain required before effects. Hidden
or mismatched replacement history cannot satisfy the new predicate. Never alter
constraint timing, disable triggers or use a caller-supplied pass boolean to
obtain successful composition. Entity allocation separately requires the native
owner's actual private verified-origin proof, not a declaration assertion alone.

## Validation and observability

Require real PostgreSQL correction commit/rollback/reconnect/exact-retry tests
with original Entity UUID and immutable Claim bytes preserved. Test unrelated
replacement Events, unresolved/invalid final projection, actor and scope
mismatches. Retain exact RED/GREEN outputs, canonical migration/security/snapshot
checks and independent reviews in the E-04 report. Raw SQL errors remain confined
to test/operator evidence; service errors remain value-free.

## Migration

Apply the contiguous forward migration through the existing admin migration
owner before running corrected-SAME composition. Regenerate the canonical schema
snapshot from a clean migrated database and advance schema metadata to35. There
is no data backfill or destructive down migration. Existing partial imports
remain pending until their real owner effects and current authorization succeed.

## Alternatives

- Two independent commits break the encompassing import's atomicity.
- Forcing the split constraint early changes its final-state meaning and is not
  this design.
- Reallocating the observed Entity breaks persistent external identity.
- A duplicate current-target/correction table creates competing authority.
- Loosening any merge into success would admit unlinked or unauthenticated
  replacement history; the chosen predicate requires the exact HUMAN correction.

## Unresolved questions

Correction after CONFIRM_NEW needs a separately specified canonical forward
history contract. Native provenance and complete E-04 import acceptance remain
separate dependencies. Neither is implied by this guard extension.

## Decision

The maintainer's existing bounded campaign authorization is recorded in
[APPROVALS.md](../campaigns/persistent-memory/APPROVALS.md). The coordinator
reserved0035 for this source-traced correction after observing the regression.
This document does not self-approve formal RFC acceptance, assign an EMP RFC
number, promote canonical task status or claim a reviewed release. Independent
review and final fixed-revision evidence must precede the completed checkpoint.
