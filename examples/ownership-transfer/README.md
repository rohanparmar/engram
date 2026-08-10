# Ownership-transfer demo fixtures

These synthetic fixtures support `just demo-ownership`. The script applies the
accepted migrations to a disposable PostgreSQL 18 container, uses
`bootstrap.sql` only for tenant/site/actor context, and then invokes Engram's
existing Event and Entity/Claim CLIs. The `ownership-transfer` command appends
Bob's Claim and its `Bob-claim SUPERSEDES Alice-claim` edge atomically; the
`ownership-lineage` command verifies that direction.

The immutable Claims deliberately separate world time from record time:

- Alice owns the blue mug from `2026-08-01T00:00:00Z`.
- Bob owns it from `2026-08-03T00:00:00Z`.
- A second, finite Alice Claim for the older interval arrives after Bob.
- The exact projection query is `2026-08-04T00:00:00.000000789Z`.

All UUIDs and fixture facts are synthetic. The script owns and removes its
exact container and temporary directory.
