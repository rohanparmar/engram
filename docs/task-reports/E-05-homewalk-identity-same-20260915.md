# E-05: Native corrected-SAME identity and test-volume cleanup

Status: published implementation candidate in PR246 at ad0a7c50. Both review axes
are complete and clean root lint passed in 555.363 seconds. The full root run
was deliberately superseded after 286.003 seconds (exit143) for the subsequently
reported public SDK signing blocker; it did not pass. The successor
[signing task report](E-05-personal-bridge-signing-20260915.md) tracks combined
final validation. The complete integration remains unverified.
Branch `task/E-05-homewalk-identity-same-20260915`, base
`9ade08b8257e5e547d5f23b0d7c0c5c54e7dc706`.
The user-assigned integration objective and existing bounded
[campaign approvals](../campaigns/persistent-memory/APPROVALS.md) authorize this slice while canonical M2-010 and its dependencies remain TODO.
The user separately requested ongoing worktree and Docker-volume cleanup.

## Behavior

A separately admitted HUMAN review can correct one original native SAME to
another known OBJECT from the retained MODEL distribution. The existing empty
POST, current IMPORT and HUMAN REVIEW requirements, source/consent checks,
`HomewalkEntityMapping` and `engram.homewalk-identity/v1` version remain in use.
The Python client accepts this decision through its existing consuming function.

The canonical owner atomically reverses the original merge, records a new
source-bound hypothesis and HUMAN resolution, merges the same observed Entity
to the reviewed target, and appends the signed mapping. Earlier Events, source
probabilities, Claims, observation identity and import bytes remain intact.
Migration0035 and the bounded
[atomic-correction design](../rfcs/proposed-atomic-identity-correction.md) are reused
unchanged. The v2 API description and private native-import client guide record
the additive decision support; wire versions, schema and generated code remain
unchanged. There are no new dependencies, models or external fixtures.

Current reads reopen both signed mappings and the complete MODEL/HUMAN canonical
bindings. They validate the exact HUMAN Segment used by the compensating Split.
All original and authenticated replacement targets are collected before taking
projection locks in EntityId order. An exact retry validates retained history
and fresh authorization before returning the original correction effects.
A later legitimate canonical reversal withdraws current identity without
rewriting the correction receipt or reapplying its merge.

The catalog owner independently indexes the already-admitted HUMAN Event's exact
MCAP selector during source preflight. That valid source index can persist when
the identity correction fails. The rollback oracle verifies that single exact
selector against the signed Event and requires every other application row to
remain unchanged, including identity, Claim and normalized Segment state.

Neither successful identity resolution nor a retained HUMAN teaching qualifies
a physical observation. `NativeQualificationUnavailable` and
`ModelQualificationUnavailable` remain. Measured clock/frame/quality and model
qualification reports have not been supplied for the pinned configuration.

## Docker resources

Eleven database harnesses had twelve container-removal calls that omitted
anonymous-volume removal. Existing cleanup calls now use
`docker rm --force --volumes`. The named restart-volume ownership checks remain
in place. No broad prune or unrelated resource deletion is part of this change.

Observed storage-only proof: all eleven actual cleanup functions passed on exit
statuses 0 and 17 (22 cases), removing each probe's anonymous volume while
preserving its named control and bind sentinel. A running-container probe
reproduced the leak at base 9ade08b8; its exact leaked probe volume was then
removed. The changed running-container probe passed without fallback cleanup.
Four actual PostgreSQL harness runs also left their observed containers and
volumes absent: the initial corrected-SAME pass, initial failed regression,
complete thirteen-case regression, and installed SDK database-restart journey.
The last uses the existing owned named-volume cleanup; the other three use
anonymous volumes. Independent read-only checks confirmed every absence; no
fallback removal was needed.
These storage probes are separate from database and integration acceptance.

Only the active Engram checkout is registered; this slice creates no worktree.

## Observed narrow validation

The verified [narrow evidence archive](../campaigns/persistent-memory/evidence/native-identity-same-narrow-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/native-identity-same-narrow-20260915.manifest.json)
retain 154 files, including exact commands, terminal receipts, logs, source
snapshots and owned-resource checks. Archive SHA-256:
`8af53cf40c18af910a4de11dfab685be7bd2f728a124a35db281a8475f869a77`.
Each run records its base HEAD and working-source digest; these staged checks do
not substitute for final root gates or physical and joint acceptance.

The actual canonical RED reached `UnsupportedContract` after correcting an
unsorted known-ID fixture. The initial implementation passed the same canonical
journey in 91.735 seconds, including current target B, old/new selected
probabilities 0.5/0.3, retained hypothesis/evidence/Claim history, immutable import,
and exact retry. The log SHA256 is
`b180bf0a31ee29db0cd70d5bc72c0083f778ae97b7a26c058daa2a88b4310be5`.
The four SDK contract tests pass in 8.710 seconds. Ten owned-restart helper tests
pass in 0.140 seconds, including rejecting mixed selectors before invoking Docker.

The first extended regression failed its overly broad rollback inventory oracle:
only the independently verified catalog source index was added. The oracle now
checks that exact permitted source row and all unchanged canonical effects.
The complete thirteen-case correction regression passes in 854.386 seconds,
with one exact PASS per named case and no ignored cases in those invocations.
Its log SHA-256 is
`d053f86f43de96daf3f7ce0bd43f067491bb5bb2765f633578072cf652367e1d`.
Coverage includes retired-target rollback, hidden target, substituted MODEL
lineage, missing HUMAN evidence, legitimate later canonical reversal, ordered
read/write projection locks, the happy corrected-SAME path, and the existing
HUMAN evidence, HTTP and UNRESOLVED correction regressions.

The installed SDK and actual database-restart journey passes in 74.770 seconds.
Its log SHA-256 is
`5803fe1728e0c3805508c910ba7d7e659115f9fa3adbc790d27c2e5380e1c891`.
The configured public receiver admits the HUMAN review. A relay drops its
correction response only after commit; the SDK reports an uncertain outcome.
Fresh processes recover identical correction bytes after an exact retry,
a receiver PID change and PostgreSQL stop/restart. The endpoint refuses
connections during the outage. Postmaster time changes from
`2026-09-15 00:32:12.887327+00` to `2026-09-15 00:33:24.54723+00`, while cluster
`7685553346051547163` and database OID `23490` remain unchanged without reseeding.
Revoking HUMAN REVIEW returns 403, empty SDK success output and no new canonical
rows. The original import receipt remains immutable and REVIEW_PENDING.

Root formatting has passed during preparation. Final root lint/test, independent
Standards and Spec review, and publication remain pending for this candidate.

## Independent review and root-gate preparation

The first DCO-signed candidate is
`d7d836a78610507ea3aceba7219b0b9bc6ac432e`. Both independent reviews used the
fixed `9ade08b8...d7d836a7` diff. The [separate reports](../campaigns/persistent-memory/evidence/native-identity-same-review-d7d836a7.md)
record Standards: zero hard violations and one optional low-priority duplication
heuristic; Spec: zero actionable findings. The short target conversions remain
explicit to preserve their different malformed-input and retained-history error
classifications. Review does not replace terminal root validation.

Clean-source root lint at `d7d836a7` exits 101 in 183.098 seconds. The new shared
fixture referred to `crate::setup`, which exists in the Hub integration target
but not when Inspector includes the same module. A relative shared-module import
repairs all six uses; its dependent query type error disappears. The lock monitor
is renamed to distinguish it from the observed Entity. The first targeted
Inspector all-targets Clippy then exits 101 in 42.388 seconds on an enum wildcard,
two oversized preparation futures and the complete second-source fixture length.
The follow-up matches the exact enum variant, boxes the two preparation futures
and documents why the source-bound batch/MODEL/HUMAN builder stays together.
No production owner behavior or acceptance assertion changes in these repairs.

The same Inspector Clippy command then passes in 46.166 seconds with unchanged
source during the run:
`cargo clippy -p engram-inspector-api --all-targets --locked -- -D warnings`.
Root formatting passes in 4.476 seconds and the 679-file manifest in 0.101 seconds.
The verified [preparation archive](../campaigns/persistent-memory/evidence/native-identity-same-review-preparation-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/native-identity-same-review-preparation-20260915.manifest.json)
retain nine terminal runs, both original reviews and the exact fixture follow-up:
32 files, SHA-256
`12a59f5fd97b391d9eede9371a6e18d337ac200c64bb115e108df710fc3c9cbb`.
Complete final root lint/test, follow-up review and package publication remain
required for this checkpoint.

## Boundaries and follow-up

Further correction cycles, correction after CONFIRM_NEW, general multi-mapping
corrections, and teaching through corrected SAME remain separate work. This
candidate does not claim complete hostile-history acceptance, positive scoped
LOOP-B observation qualification, physical model accuracy or Homewalk-owned
producer-to-memory joint acceptance. The previously acknowledged Homewalk input
tuple is unchanged by this slice.
Homewalk separately reports owner-resumed attended phone diagnostics in
[its coordination comment](https://github.com/rohanparmar/Homewalk/issues/65#issuecomment-5672719618),
including finite clock brackets but a failed stop/seal. This is producer-reported
diagnostic evidence, not a supplied measurement or model qualification report.
This Engram slice performs no phone interaction and does not adopt the separate
`92632ec` producer revision.
