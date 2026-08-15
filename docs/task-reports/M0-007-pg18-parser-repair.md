# M0-007 PostgreSQL 18 parser repair

## 2026-08-15 schema 21 snapshot normalization

Migration `0020_robot_manifests.sql` introduced one bounded-text `BETWEEN`
predicate after the original migration-18 normalization. PostgreSQL expanded
the comparison on the first schema dump and removed redundant grouping after
that dump was restored, so the round-trip byte comparison correctly failed.
Additive migration `0021_robot_manifest_snapshot_normalization.sql` drops and
re-adds only `robot_manifest_versions_manifest_version_check` with explicit
lower and upper comparisons. The accepted 1–256-byte printable-ASCII bound is
unchanged, migration 20 remains immutable, and the checked-in schema snapshot
uses the stable restored form.

The exact database security matrix now also inventories the three already
granted RobotManifest tables and the two narrowly updatable active-pointer
columns. This closes a test-inventory omission without adding a privilege,
policy, or role membership.

### Schema-21 repair evidence and rollback

At exact code head `c0f5eaa3551a71d76cc718c793744f723476ece7`, the current
normalization suite passed 6/6, migration source and safety checks passed, and
the full PostgreSQL 18 harness passed migration-21 apply/no-op, snapshot restore
byte equality, catalog equality, the exact security matrix, hostile histories,
serialization, and atomic failure. Root `just lint` and `just test` both exited
0. Root `just fmt` was unavailable only because this machine lacks
`clang-format`; Rust format, documentation, and diff checks passed.

Before application, the branch may be reverted. After migration 21 is recorded,
preserve migrations 20 and 21 and correct any defect with a new forward
migration; never remove the receipt, rewrite accepted SQL, or lower canonical
version metadata.

## Status

**Implementation, local validation, fixed-point review, RFC acceptance, and
authoritative-database inventory attestation complete.** Merge remains
required. The accepted design is
[EMP-RFC 0001](../rfcs/0001-pre-release-migration-parser-repair.md). This
isolated infrastructure slice makes the existing migration set runnable on the
pinned PostgreSQL 18 parser without changing logical schema behavior.

## Exact repair

- Frozen migration-repair evidence base:
  `5b67f3052ca23e472d5c6904b0be727ee933781e`; integration base:
  `fd697d8102941c2789493c0351b0781c9f634b79`.
- `0015_belief_projection.sql`: `fd02bf423014d8f0b73205edad00f71f9aa5e22fe753c3bd974d2b766d0b5a2b`
  to `c7754df4dc4f30b890e588aa4b296d5210b00f01e29628d72b980b6029d62e7b`.
- `0017_identity_resolution_workflow.sql`: `b648ba6d69ac2177e291039041c034ea92b4a781bbacda596164a0c51d721a00`
  to `56291d823db0d9999d54d83a02315f12f23dd1474efe1b509a22b16810e51fe5`.
- `0018_schema_snapshot_normalization.sql`: re-declare only three equivalent
  check predicates with PostgreSQL's stable expanded comparison form.
- `config/version-metadata.toml`: advance the base schema version 17 to the
  new complete manifest version 18.
- `db/schema.sql`: regenerate the stale `0009` snapshot from a clean PostgreSQL
  18 database at migration 18.

The repair ledger is exact, append-only, immutable after merge, and cannot be
activated by environment configuration. Runtime migration history accepts only
the new checksums. The checker also pins the complete two-line ledger to SHA-256
`66721f1182041a598d3c627cbc5978f0a27598f7e09eef340a78846ebc09a4bf`;
a third or modified tuple fails even when its Git and checksum evidence is
otherwise internally consistent. A future exception therefore requires an
explicitly reviewed checker change rather than reuse of this reason token.

## Historical schema-18 repair evidence

The following exact receipt predates the schema-21 follow-up above. Its three
normalization tests describe the then-current schema-18 suite; the current
schema-21 suite has six tests as recorded above.

```text
./tests/migration_safety_selftest.sh
  Migration source and append-only history self-tests passed.
./scripts/db.sh verify-source
  Migration manifest, source policy, and append-only history checks passed.
python3 tests/schema_snapshot_normalization_contract.py
  Ran 3 tests ... OK
./scripts/mise.sh exec -- python3 tests/version_contracts.py
  Ran 11 tests ... OK
./scripts/mise.sh exec -- ./tests/database_migrations.sh
  Database migration integration tests passed.
./scripts/mise.sh exec -- just fmt
  Formatting checks completed.
./scripts/mise.sh exec -- just lint
  Static checks completed.
./scripts/mise.sh exec -- just test
  Foundation test gate completed.
```

The PostgreSQL 18 harness observed fresh apply, no-op rerun, exact `0014` prefix
upgrade, repaired checksum receipts, direct catalog proof that the repaired
`0017` discovery loop removed every superseded automatic-merge check,
and direct deferred-trigger proof for the repaired `0015` replay Claim
manifest. A non-array and a length-mismatched array both fail with the manifest
diagnostic, while a count-matching array advances to the following replay
membership diagnostic. The harness also observed version-18 health, old `0015`
and `0017` receipt rejection without applying
their repaired schema, snapshot byte equality after restore,
migration/snapshot catalog equality, RLS and privilege
adversaries, concurrent bootstrap, corrupt-history rejection, and failed
migration atomicity on native `linux/arm64`.

The post-rebase hostile-history self-test additionally proves that a
structurally valid, fully evidenced but unreviewed repair tuple fails. Its
fixture then pins that one synthetic tuple and proves the receipt still works
when the immutable comparison base advances through an unrelated append-only
migration commit. This covers the production sequence where the exact repair
base remains `5b67f30` while later housekeeping commits precede review.

The integration base already contains the validation-baseline repairs that
normalized eight inherited Python files, refreshed the root and Hub fuzz locks,
corrected four strict-doc links, and replaced seven exercised temporary-fixture
recursive shell deletions with validated scoped Python cleanup. Those changes
are prerequisites inherited from `fd697d8`, not part of this repair delta.

After rebasing onto `fd697d8102941c2789493c0351b0781c9f634b79`, `just fmt`,
`just lint`, and `just test` all passed. The full test gate included repository
contracts, all language suites, database fixtures, cross-language golden
conformance, and the seeded property smoke run. A read-only local inventory
found no Docker
container or volume named or Compose-labelled for Engram and no checkout-local
database credential file (only `deploy/compose/.env.example`). That closes the
local disposable-resource check but cannot attest to databases outside this
machine. Independent Standards, Spec, and focused test-mechanics reviews passed
at implementation fixed point
`85f2b03d5c38b30487c127a6cd754e50d82b6af9` with no findings. On 2026-08-14,
Rohan Parmar, Engram's sole current maintainer, accepted EMP-RFC 0001 and
attested that no authoritative Engram database contains an old migration
`0015` or `0017` receipt. Hosted evidence is unavailable while GitHub Actions
are disabled.

## Compatibility and rollback

Fresh or exact-`0014` disposable databases may apply the repaired bytes. Any
old `0015`/`0017` runtime receipt fails closed and requires investigation; never
rewrite receipt history. Before merge, revert this candidate. After merge,
repair forward with additive migrations and preserve the repair ledger.
