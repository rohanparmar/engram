# EMP-RFC: Homewalk capability revocation insertion exclusion

- **Status:** Draft — implementation prerequisite only
- **Authors:** Engram campaign implementation team
- **Created:** 2026-09-08
- **Discussion:** Coordinator-reviewed bounded E-05 prerequisite; no protocol release
- **Supersedes:** None
- **Superseded by:** None

## Summary

Add migration0039's trigger-only SECURITY INVOKER revocation insertion latch.
Keep existing grants, roles, policies, public methods, generic0037 refusal,
0038 Edge latch and current-consent protocol unchanged. This neither qualifies
a Claim nor adds positive projection or action Authority.

## Motivation

Fixed16a26fc proves a real scoped app INSERT can commit while public native
import holds its controller fingerprint lock, unlike public revoke. The actual
native owner correctly denies/rolls back at its final authorization recheck;
no unsafe effect commit was observed. See E-05-controller-revocation-proof.md
and its unchanged sealed14-receipt archive.

## Detailed design

One BEFORE INSERT trigger on the existing immutable revocation table. Validate
exact current tenant/site/single purpose and current Actor attribution before
waiting. Resolve the real RLS-visible grant by its exact scope and issuer Actor.
This explicit issuer check means a different scoped Actor cannot impersonate
the original trusted operator. Public revoke already requires the profile
fingerprint, which binds that operator. Obtain token_sha256 only from this grant.
Take the existing signed big-endian first-eight-byte bigint transaction lock,
without another hash/domain. Recheck scope and grant visibility after waiting;
assign NEW recorded_at from clock_timestamp after the wait. No existing row is
rewritten, including ON CONFLICT exact retries. Functions have pg_catalog-only
search paths, qualified objects and no public EXECUTE helper.

## Compatibility

Public revoke's existing lock is reentrant in the same transaction. Historical
CAPTURE grants can still be revoked without deleting historical source admission.
No validity/expiry check prevents revocation of an expired grant. Direct SQL
missing/hidden/scope/attribution denial is uniformly42501 with a value-free
message; wrong-purpose42501 is preserved, missing-parent23503 becomes42501
before any wait. New caller timestamps no longer determine recorded_at. These
are bounded direct-writer enforcement tightenings, not public contract changes.
Existing isolation modes remain allowed; the latch alone does not make a stale
snapshot into fresh authorization. Multiple grants retain caller lock order;
opposite orders can deadlock and must retry the whole failed transaction.

## Security, privacy, and safety

No new roles, policies, ownership privileges, SELECT visibility or executable
permission surface. App SQL cannot disable the trigger or mutate old rows under
existing grants. COPY FROM on this forced-RLS PostgreSQL18.4 table is refused
with SQLSTATE0A000; no alternate bulk-ingress or policy bypass is introduced.
This validates current scoped Actor attribution, not independent proof that an
arbitrary SQL caller's configurable session context was authenticated. Canonical
trusted composition remains responsible for that context and source policy.
User campaign approvals and coordinator migration0039 allocation permit this
bounded change; they do not activate a site, release protocol or accept E-05.

## Validation and observability

Retain original exclusion RED; rerun an actual direct writer desired-wait RED,
then GREEN via native import and observed pg_locks/pg_blocking_pids. Public revoke
reentrancy/retry, historical CAPTURE, wrong scope/Actor/missing/hidden grant before
wait, savepoint rollback, attempted session unlock, COPY/RLS and privilege attacks,
signed-big-endian/high-bit vectors and DB post-wait time must be observed. Fresh
migration/snapshot/restore catalog parity, fmt/lint and focused actual PG follow.
Root owns the final clean combined full test/persistence gates and paired reviews.

## Migration

Add0039 only, regenerate manifest/version/snapshot via existing tooling. Preserve
0001–0038 byte-for-byte and historical records; no backfill. Reverting production
exclusion would reopen the demonstrated prerequisite and needs a separately
reviewed forward migration, not modifying an applied migration.

## Alternatives

Canonical-method-only locks demonstrably omit authorized direct SQL. New roles,
privileged callbacks or a new lock domain add complexity without covering the
existing fingerprint lock. No positive qualified projector is included.

## Unresolved questions

The coordinator reviewed the exact draft SQL before application and approved
issuer attribution, uniform42501 missing-parent denial and post-wait record time
on2026-09-08. The source-traced tests and migration/restore checks are recorded
in the implementation task report. Final independent reviews and the clean
combined gates remain required. Positive qualified projection remains separate.

## Decision

Draft. Coordinator approved bounded implementation scope, allocation and exact
SQL; independent final implementation review and maintainer acceptance remain
pending. This is not a released protocol, completed E-05 or site activation.
