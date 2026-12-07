# Proposed Claim-Edge insertion latch

- **Status:** Draft; bounded implementation prerequisite, not protocol acceptance
- **Authors:** Engram contributors
- **Created:** 2026-09-08
- **Discussion:** Persistent-memory E-05 RC exclusion prerequisite
- **Supersedes:** None
- **Superseded by:** None

## Summary

Add one mandatory scope-wide Claim-Edge insertion latch for a future dedicated
READ COMMITTED qualified projector. Preserve the existing SERIALIZABLE generic
projector, source-qualification refusal, cycle rules, current-consent protocol,
immutable history, and all accepted migrations. This RFC does not authorize a
positive Homewalk projection or grant access/Authority.

## Motivation

Actual public canonical CONTRADICTS and exact Event-target DERIVED_FROM writers
commit while an RC reader holds the existing subject Entity lock and all four
cycle-family latches. The SUPPORT control actually waits on the family latch.
The counterexample report (`docs/task-reports/E-05-rc-edge-exclusion-2fe7840.md`)
retains the signed/admitted fixture provenance, exact REDs and characterization
checks. This is a missing prerequisite for a NEW RC owner, not evidence that the
existing SERIALIZABLE projector is defective.

## Detailed design

An additive BEFORE INSERT, FOR EACH ROW trigger on `engram.claim_edges` calls
one trigger-only SECURITY INVOKER function with `search_path=pg_catalog` and
qualified references. Proposed name `guard_claim_edge_00_scope_latch` sorts
before the existing parent, cycle and record-time triggers. Record time is still
sampled after both possible waits.

Before waiting, require the existing scalar canonical-v1 scope conditions:
non-null current tenant/site/Actor/purpose and exactly matching NEW tenant,
site, proposer and singleton purpose. Preserve the value-free parent invariant
error. The unchanged parent trigger then performs its real checks after this
new wait. No hidden parent lookup selects the latch.

The transaction-exclusive advisory key is `hashtextextended` with seed0 over
the concatenation of `engram.claim-edge-insertion-scope/v1`, tenant UUID text,
site UUID text and exact purpose, separated by `chr(31)`. Purpose is last.
The domain differs from the existing Edge-ID and cycle-family keys; collisions
can add contention, not permit missed exclusion. The coarse scope ceiling is
deliberate; there is no throughput claim or configurable bypass.

Every kind and both target forms participate, including symmetric relations
and evidence-target relations. There is no reusable permit/public lock helper.
Future readers must use the exact expression inside their owned transaction.

## Compatibility

The latch itself reads no graph and need not impose a new isolation restriction.
Existing cycle-family Claim relations retain their RC-only rule. Previously
permitted non-cycle/evidence inserts under REPEATABLE READ or SERIALIZABLE must
remain compatible. Ordinary reads and the old generic projector are unchanged.
Accepted contract-v0 rows remain immutable; NEW v0 writes remain rejected.
No EMP, generated client, old validator, replay-byte or receipt reinterpretation.

## Security, privacy, and safety

No new role, table access, runtime SELECT or UPDATE grant. Revoke trigger-function
EXECUTE from PUBLIC/app/readonly, following the existing trigger convention.
INSERT/COPY by app cannot skip the trigger. The actual app role must fail attempts
to disable it or change replication role. Administrative schema replacement is
an administrative trust boundary, not something this latch secures against a
superuser. The latch is concurrency control, never source qualification.

The user explicitly approved bounded campaign changes; on 2026-09-08 the root
integration owner reviewed the source-traced design and authorized additive0038
and its required adversarial tests. That approval excludes changing0037,
positive RC projection, new consent fences, privileged qualification bypass,
protocol release, policy activation and deployment. Final independent review
and integrated fixed gates remain required.

## Validation and observability

Required runtime coverage: every Claim/evidence kind, public owners and direct
app INSERT/COPY, exact retry, savepoint rollback, attempted unlock/disable/
replication attacks, supported isolation compatibility and fresh apply plus
dump/restore trigger-catalog parity. Use channels and actual PostgreSQL lock
state; a timer alone is not proof of blocking. Preserve all exact outcomes,
including skipped gates, before claiming latch acceptance.

The future reader additionally needs established controller/consent locks,
the graph latch, bounded complete-key/transitive closure and all relevant Entity
endpoints locked in sorted NOWAIT order. Reread closure and restart the entire
attempt if it grows; bound work/retries. Existing correction writes Claim before
Edge and therefore may hold Entity FOR SHARE before waiting for this latch.
A reader must not wait on that Entity while holding the graph latch. Mixed
batched SQL may still deadlock; require rollback with no partial effects and
measure caller retry behavior rather than claiming automatic retries exist.

## Migration

Proposed additive0038, no backfill or destructive down migration. Preserve0001–
0037 bytes. Apply to an empty disposable database, regenerate the canonical
schema snapshot, and verify version/manifest and restore catalog evidence.
There is no production deployment in this assignment.

## Alternatives

- Existing Entity plus four family locks: disproved by real public writers.
- Repeated graph digest reads: detects observed drift, does not exclude later
  insertion or establish a single protected evaluation/effect point.
- New SERIALIZABLE consent reservation and mutable fence writers: wider than
  this candidate. Keep the existing RC consent bridge and investigate the
  smaller graph-lock prerequisite first.

## Unresolved questions

All-kind adversarial latch acceptance is not yet established at the
counterexample checkpoint. The subsequent
latch development report (`docs/task-reports/E-05-claim-edge-scope-latch.md`)
records actual all-kind, privilege, isolation, restore and correction-lock
checks; independent review and fixed integrated gates remain required.
A safe positive RC reader still requires the full
NOWAIT closure protocol and app-unforgeable HUMAN qualification/current-use
database enforcement. No boolean qualification permit or source filtering may
replace those owners. E-05/E-06 and cross-repository acceptance remain open.

## Decision

Maintainer acceptance pending. The bounded implementation authorization above
does not mark this RFC, any campaign task or protocol release accepted.
