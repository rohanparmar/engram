# Simulation execution database integration

Migrations 0048 and 0049 are now checksum-pinned in the canonical manifest.
Version metadata and the independent Python/Rust expectations advance together
to 49. The seven new tables have an explicit reviewed privilege inventory:
application SELECT/INSERT, with UPDATE only for the command outbox; no readonly
or PUBLIC access. Existing migration bytes and privileges are unchanged.

The actual canonical `tests/database_migrations.sh --update-snapshot` first
failed at the exact application privilege matrix (exit 3, 46.532 seconds).
After adding the inventory, it passed in 76.490 seconds, regenerating
`db/schema.sql` through the canonical dumper. That run includes separate
database snapshot comparison, RLS/ACL/immutability adversaries, migration
serialization, rejected corrupt history and rollback checks. All 11 static
version checks and 13 Rust version tests passed (0.141 and 1.537 seconds).

The earlier migration-source and static-version checks passed before manifest
integration; they do not establish full migration integration. The first
receipt's historical `red` label is a mistaken label, not a failing result.
All six terminal commands, source states and exact outputs are retained in
[the archive](evidence/schema49-reconciliation-20260917.tar.gz) and
[manifest](evidence/schema49-reconciliation-20260917.manifest.json).

The two new Cedar evidence links now target immutable source commit e956d334,
addressing the independent Standards review's MkDocs link finding. Combined
root gates, the refreshed shared-source catalog and the runtime launch remain
pending. This is database candidate qualification, not an operative Cedar
approval, G1 result or campaign acceptance.
