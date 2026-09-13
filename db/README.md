# Engram database

This directory contains the executable PostgreSQL foundation reconstructed from
the normative Engram v1.0 prose and reviewed against the current
`DRAFT_NOT_RELEASED` EMP bootstrap contracts. This is an explicit prose-derived
reconstruction, not a claim that every later product table is complete.
[The schema map](../docs/database.md) distinguishes implemented fields from
named future migrations.

## Safe command surface

Every command that contacts PostgreSQL requires an explicit connection;
`ENGRAM_DATABASE_URL` takes precedence over `DATABASE_URL`. `db-verify` is
connection-free, and a bare `db-up`, `db-status`, `db-health`, or snapshot
command fails before invoking a database client.

`db-up` is a bootstrap-admin operation: the connection must be a PostgreSQL
superuser because it creates non-trusted extensions and cluster-global roles,
changes object ownership, and protects a private migration history. It performs
an explicit superuser preflight before its first mutation. Never use an ordinary
runtime/app credential for migration, status, health, or snapshot commands; the
current private-history/operator contract assumes the same bounded admin path.
A portable managed non-superuser migration operator is deferred to a reviewed
future operational migration rather than implied here.

```bash
just db-verify
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/engram just db-up
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/engram just db-status
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/engram just db-health
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/engram just db-schema-check
just db-test
```

`db-up` is forward-only. It never drops a database and there are no destructive
down migrations. `db-test` is destructive only inside its uniquely named,
throwaway PostgreSQL container; its cleanup targets that container and its own
temporary fixture directory. It also builds or retags the persistent local
Docker image `${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}` and may add
build-cache layers. Overriding that variable can replace an existing local tag;
use a task-specific disposable tag when preservation matters. The harness does
not remove the image or Docker build cache automatically.

M0-008 owns Docker Compose, local database creation, volumes, reset behavior,
and a one-command stack. M0-007 deliberately does not add a Compose file or a
reset command.

## Migration contract

The migration runner enforces these boundaries before and during database
access:

1. `manifest.sha256` must be well formed, start at `0001`, remain contiguous,
   name every SQL file exactly once, and match every byte.
2. A stateful SQL lexer rejects psql metacommands and top-level transaction
   control, including `SET TRANSACTION` and `SET SESSION CHARACTERISTICS AS
   TRANSACTION`. It carries string, quoted-identifier, nested-comment, and
   dollar-quote state across lines, so transaction phrases split by whitespace
   or comments cannot evade the gate and PL/pgSQL bodies do not create false
   positives.
3. The committed migration set must be an append-only extension of an immutable
   target-base commit. Historical manifest bytes and migration bytes cannot be
   changed. Sequence `0001` has the explicit one-time bootstrap exception when
   the target base contains no migration history. A checked-in
   `repairs.sha256` receipt may authorize only an RFC-approved pre-release
   parser repair by binding the immutable base commit, exact old/new hashes,
   unchanged filename, and supported reason. Repair receipts are themselves
   append-only, fully consumed, and unavailable through environment bypasses.
4. Operational `db.sh` always resolves the repository's physical
   `db/migrations/manifest.sha256`; ambient migration-directory or manifest
   variables cannot replace it. Adversarial custom migrations run only through
   throwaway test repositories where the fixture is that repository's canonical
   migration set.
5. One psql session takes advisory lock `(1162757709, 7)`, then creates and
   rereads `engram_meta.schema_migrations` after the lock. Unexpected versions,
   names, checksums, or a non-contiguous applied prefix fail closed.
6. Each pending migration and its history receipt commit atomically in the same
   session. A failed migration leaves neither its objects nor its receipt.

The Git-history check defaults to `origin/main`. CI supplies an immutable event
base SHA explicitly: the pull request base SHA for pull requests and the
pre-push SHA for ordinary pushes. There is no environment bypass; applying the
default committed migration directory always re-runs source and Git-history
verification before database access.

To add a migration:

1. append `NNNN_descriptive_name.sql`; never edit an accepted migration;
2. do not add `BEGIN`, `COMMIT`, other transaction control, or psql commands;
3. append its SHA-256 receipt to `manifest.sha256`;
4. apply the entire set to an empty database;
5. run `scripts/db.sh snapshot --write` against that clean migrated database;
6. run `just db-verify` and `just db-test`.

Do not use a repair receipt for normal schema evolution. It cannot authorize a
rename, reorder, semantic or data change, a second edit of the same migration,
or acceptance of both old and new runtime checksums. Any database carrying an
old repaired-migration receipt fails closed before mutation; inventory and
investigate it instead of editing `engram_meta.schema_migrations`.

The database harness derives its expected receipt count, current last migration,
and first unused four-digit hostile-fixture prefix from the validated canonical
manifest. Do not reserve a migration number for tests or renumber hostile
fixtures when appending a forward migration; the harness must continue to track
the manifest automatically and fail closed on a gap.

A SHA-256 receipt detects byte drift. It is not an author signature, artifact
provenance attestation, or substitute for signed commits and the M12-006 signed
release gate.

## Roles and row security

Migration `0001` creates three cluster-global, `NOLOGIN` roles owned by the
migration path:

- `engram_owner` owns Engram schemas and objects;
- `engram_app` is the future transactional capability role;
- `engram_readonly` is the future scoped read capability role.

All three are non-superuser, `NOINHERIT`, `NOCREATEDB`, `NOCREATEROLE`,
`NOREPLICATION`, and `NOBYPASSRLS`. M0-007 creates no login role and fails if
any of the three roles participates on either side of a pre-existing membership.
This blocks both an outbound privilege-escalation path and an inbound login that
could `SET ROLE` then choose trusted GUC context. Future identity provisioning
must deliberately revise this invariant in an append migration before granting
an explicit, audited service membership.

Migration `0042` adds that narrow local exception: the public
[`provision-runtime-logins` operator](../specs/homewalk-demo/v1/local-operator.md#runtime-credentials)
creates one exact, private-audited app/consent runtime pair in a dedicated local
cluster. All capabilities remain NOLOGIN with safe attributes; new service
memberships have ADMIN FALSE, INHERIT FALSE and SET TRUE. Health accepts only the
immutable recorded role/membership identities, verifier fingerprints and exact
live catalog conditions. Without that receipt all service membership remains
forbidden. This does not allow arbitrary shared-cluster adoption, password
rotation, silent startup provisioning, consent grants or product authorization.
Historical migrations are unchanged.

Because PostgreSQL roles are cluster-global, an existing same-name role is
reused only when it already has the exact safe boolean attributes and no
membership edges. Unsafe collisions fail before any role alteration or product
grant; bootstrap never sanitizes another database's role in place. Concurrent
first bootstraps in separate databases handle duplicate safe role creation and
revalidate the resulting role attributes; the integration harness exercises
that cluster-global race as well as same-database migration serialization.

Every tenant/site product table uses `ENABLE ROW LEVEL SECURITY` plus `FORCE
ROW LEVEL SECURITY`, a restrictive context guard, and explicit permissive
operation policies. The guard reads transaction-local `engram.tenant_id`,
`engram.site_id`, `engram.actor_id`, and `engram.purpose` settings and fails
closed for absent, partial, empty, or malformed context.

Those GUC values are trusted request context, not authentication. A trusted
service must authenticate the caller, authorize the scope, and use `SET LOCAL`
inside each transaction. Directly exposing `engram_app` to an untrusted SQL
client would let that client choose its own context. RLS also does not erase all
covert channels: foreign-key or uniqueness errors may reveal that a hidden key
exists. Service write paths must normalize errors and avoid exposing raw
constraint detail.

Purpose scope is evaluated per row. Composite foreign keys enforce tenant/site
coherence but do not prove that a link or child has no broader purpose than its
parents. Trusted writers must preserve that transitive restriction until M6/M7
adds normalized scope inheritance and database enforcement.

Because owner bypass is disabled, `engram_owner` also sees no scoped rows under
the current policies. Future data migrations must not assume object ownership
bypasses RLS; they need an explicit, reviewed migration path or a bounded
superuser session with separate audit evidence.

## Reference snapshot

After adding a migration, `tests/database_migrations.sh --update-snapshot`
regenerates `db/schema.sql` through the canonical `scripts/db.sh snapshot --write`
operation against its clean disposable database, then runs the normal snapshot
restore, catalog-equivalence and security checks. The default test invocation
only checks the snapshot and never updates it. The flag is an explicit source
artifact update, not a migration against an operator's existing database.

`schema.sql` is a deterministic `pg_dump --schema-only` review snapshot emitted
from the committed migrations. It is not the operational migration source.
Tests restore it into a separate empty database in the same PostgreSQL cluster
and compare:

- deterministic schema bytes; and
- extension versions, schema/relation owners, effective ACLs, RLS flags, and
  policy definitions.

PostgreSQL roles are cluster-global and `pg_dump --schema-only` does not create
them. The snapshot restore test therefore uses the roles already created by the
migrations in that cluster. Restoring `schema.sql` alone to a brand-new cluster
is unsupported; run `db-up` from zero instead.

## Runtime image

The test and future site-runtime base is documented in
[`container/README.md`](container/README.md). It pins the Docker Official
PostgreSQL 18.4 index, both upstream child digests, and exact PostGIS/pgvector
package versions. Current runtime proof is native Linux arm64 only. No image is
published by this task and no multiarchitecture release digest is claimed.
