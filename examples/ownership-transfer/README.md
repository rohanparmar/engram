# Ownership-transfer demo fixtures

These synthetic fixtures support `just demo-ownership`. The script applies the
accepted migrations to a disposable PostgreSQL 18 container, uses
`bootstrap.sql` only for tenant/site/actor context, and invokes one bounded
canonical seed-and-correction adapter. That adapter admits the signed source
Event, appends canonical-v1 Entity/Claim state and the
`Bob-claim SUPERSEDES Alice-claim` edge through guarded stores, then appends a
new Bob Claim with the distinct `new-claim CORRECTS late-Alice-claim` edge. It
never edits or deletes the late Alice Claim and never translates `CORRECTS` to
`SUPERSEDES`.

The immutable Claims deliberately separate world time from record time:

- Alice owns the blue mug from `2026-08-01T00:00:00Z`.
- Bob owns it from `2026-08-03T00:00:00Z`.
- A second Alice Claim for Bob's interval arrives after Bob.
- A signed correction Event changes that open-ended assertion to Bob while
  retaining the exact original Claim and directed correction lineage.
- The exact projection query is `2026-08-04T00:00:00.000000789Z`.
- The historical query uses world time `2026-08-02T00:00:00.000000123Z` plus
  the exact database-owned timestamp of the pre-correction disputed Belief
  revision. It returns Alice and cannot see the later correction.

All UUIDs and fixture facts are synthetic. The script owns and removes its
exact container and temporary directory. The correction policy and Authority
adapter are demo-only local candidates and are not reachable from the
production `engram correct memory` command.
