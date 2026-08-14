# EMP-RFC 0001: Pre-release PostgreSQL 18 migration parser repair

- **Status:** Accepted
- **Authors:** Rohan Parmar, Engram contributors
- **Created:** 2026-08-13
- **Accepted:** 2026-08-14
- **Discussion:** [rohanparmar/engram#58](https://github.com/rohanparmar/engram/pull/58)
- **Supersedes:** None
- **Superseded by:** None
- **Normative force:** Accepted one-time pre-release migration-policy exception

## Summary

This RFC accepts one bounded pre-release exception to Engram's immutable
migration-source rule. It permits parser-only repairs to migrations `0015` and
`0017`, records their exact old and new SHA-256 digests plus immutable base
commit, and keeps runtime migration receipts strict to the repaired bytes.

The repaired bytes do not change a table, column, constraint predicate, policy,
grant, trigger, function behavior, data transformation, or accepted domain
meaning. One ordinary additive migration re-declares three existing check
predicates in PostgreSQL's stable stored-expression form and advances schema
metadata to version 18. The repair does not create a general migration-edit
switch and cannot be enabled through the environment.

## Motivation

The repository pins PostgreSQL 18.4. A clean migration run stops before
Engram can reach its current schema:

- `0015_belief_projection.sql` places an unparenthesized `CASE` expression
  after `OR` in a PL/pgSQL `IF` condition. PostgreSQL 18 reports a syntax error
  at the end of the function body.
- `0017_identity_resolution_workflow.sql` uses reserved keyword `constraint`
  as an unquoted table alias. PostgreSQL 18 rejects the query at that alias.

Migration `0018` cannot repair either failure because a clean database must
successfully execute `0015` and `0017` before it can reach `0018`. The project
is still `DRAFT_NOT_RELEASED`, and both defective migrations entered `main`
as unreleased feature candidates. Silently editing them would violate the
accepted migration policy, so an RFC and explicit repair receipt are required.

## Detailed design

The two SQL changes are syntax-only:

1. Parenthesize the existing `CASE ... END` Boolean operand in `0015`.
2. Rename the local `constraint` alias to `candidate_constraint` in `0017`.

`db/migrations/repairs.sha256` is an append-only repair ledger. Every line has
exactly:

```text
<40-hex base commit>  <64-hex old SHA-256>  <64-hex new SHA-256>  <migration filename>  postgresql18_parser_repair
```

The migration-history checker validates both Git and filesystem evidence. A
new receipt is valid only when:

- the complete repair ledger has the fixed reviewed SHA-256
  `66721f1182041a598d3c627cbc5978f0a27598f7e09eef340a78846ebc09a4bf`;
- its repair base is an ancestor of the immutable comparison base and contains
  the named migration;
- the base migration bytes hash to the recorded old digest;
- the current migration bytes and manifest hash to the new digest;
- the compared immutable base manifest names the same file at the same
  position;
- the receipt is newly appended relative to the comparison base, unique by
  migration name, non-no-op, fully consumed by one actual historical change,
  and uses the single supported reason;
- every other historical manifest line and migration remains byte-identical.

Accepted repair receipts themselves become immutable history. Operational
`db.sh` continues to choose the repository's physical manifest and checker;
no environment variable or command option enables repairs. The supported
reason is not a reusable authorization class: any third or modified tuple
changes the fixed ledger digest and fails until a separate reviewed policy
change explicitly authorizes a new set.

`0018_schema_snapshot_normalization.sql` is normal append-only evolution, not a
third repair receipt. PostgreSQL expands `BETWEEN` when it stores check
expressions, then removes redundant grouping after dump restore. Migration
`0018` drops and re-adds only the three affected constraints using the already
expanded comparisons, preserving every bound while making the generated
snapshot byte-stable across restore.

## Compatibility

Fresh PostgreSQL 18 databases and databases whose exact applied prefix ends at
`0014` can apply repaired `0015` and `0017` plus additive `0018` normally.

The runtime manifest recognizes only the new checksums. A database containing
an old `0015` or `0017` receipt fails migration-history verification before any
new migration is applied. Operators must inventory and investigate that state;
they must never rewrite `engram_meta.schema_migrations`. On the pinned engine,
the old SQL cannot successfully execute and record its receipt atomically, but
an old receipt could indicate an older engine, manual intervention, or an
unsupported database. If authoritative data exists in such a database, this
RFC is insufficient and a separate data-preserving upgrade RFC is required.

The regenerated `db/schema.sql` now reflects the already-merged `0010` through
`0017` schema and additive normalization migration `0018`; the prior snapshot
was stale at `0009`. `database_schema_version` advances from the complete base
manifest's version 17 to 18 so metadata matches the new complete manifest. Migration `0018`
changes only stored expression shape, and the migration-versus-snapshot catalog
fingerprint proves equal extension, ownership, ACL, RLS, and policy state.

## Security, privacy, and safety

The repair does not change RLS, grants, authentication, Authority, retention,
privacy, physical dispatch, or production data. The checker remains fail
closed against arbitrary rewrites, forged receipts, receipt mutation, unused
receipts, hostile path overrides, and unexpected applied checksums.

This RFC required explicit approval from a non-conflicted maintainer because
it changes a locked migration policy. Rohan Parmar, Engram's sole current
maintainer, accepted the exception and supplied the required authoritative-
database inventory attestation on 2026-08-14. No implementation or passing
test substituted for that human decision.

## Validation and observability

Required evidence:

- exact-receipt positive test;
- structurally valid but unreviewed receipt-set rejection and later unrelated
  comparison-base acceptance;
- missing, malformed, duplicate, unused, wrong-base, wrong-name, wrong-old,
  wrong-new, no-op, unsupported-reason, unrelated rewrite, rename, deletion,
  reorder, and prior-receipt mutation negative tests;
- PostgreSQL 18 clean apply, no-op rerun, health, schema-snapshot equality,
  and exact receipt checks;
- exact `0014`-prefix upgrade through repaired `0017`;
- old `0015`/`0017` receipt rejection before mutation;
- focused `0015` replay-manifest and `0017` constraint-discovery behavior;
- repository formatting, lint, test, DCO, and review gates.

Failures remain stable `Migration history error` or `Database migration error`
diagnostics without database secrets or row data.

## Migration

1. Confirm Engram is unreleased and inventory every database that may have run
   migrations `0015` or `0017`.
2. Accept this RFC through the governance process.
3. Merge the isolated infrastructure repair before feature work depending on a
   clean PostgreSQL 18 database.
4. Rebuild disposable development databases from zero. Do not edit runtime
   receipt rows.
5. Stop and open a data-preserving upgrade RFC if an authoritative database has
   an old repaired-migration receipt.

Before merge, rollback is a normal Git revert of the repair candidate. After
merge, the repair ledger and new migration bytes are immutable; later changes
append migrations and, only if separately accepted, append repair receipts.

## Alternatives

- **Use only an additive migration:** rejected because the parser never reaches
  any additive migration until the invalid `0015` and `0017` bytes are repaired.
- **Accept both old and new runtime hashes:** rejected because it makes applied
  state ambiguous and weakens tamper detection.
- **Rewrite runtime receipt rows:** rejected because it fabricates execution
  history.
- **Bypass history checks for local demos:** rejected because release and clean
  install remain broken.
- **Squash all migrations before v1:** deferred; it destroys useful reviewed
  history and is materially broader than two parser repairs.

## Unresolved questions

None for this bounded exception. The maintainer confirmed that no authoritative
Engram database carries an old `0015` or `0017` receipt, accepted the continuing
receipt contract, and assigned permanent number EMP-RFC 0001. Discovery of a
contradicting receipt reopens the compatibility boundary; it does not broaden
this RFC.

## Decision

Accepted on 2026-08-14 by Rohan Parmar, Engram's sole current project and
repository maintainer. No material conflict was disclosed. The maintainer
accepted this exact one-time exception and attested that no authoritative
Engram database contains an old migration `0015` or `0017` receipt.

Required review domains were database migration policy, compatibility,
security, privacy, and safety. Rohan Parmar reviewed and accepted those domains
as the sole current maintainer; no additional physical-safety, deployment, or
production-data reviewer was required because this exception changes no
runtime semantics, physical effect, deployment, or authoritative data.
Independent implementation evidence was supplied by Ohm the 3rd (Standards),
Bacon the 3rd (Spec), and Aristotle the 3rd (test mechanics) at fixed point
`85f2b03d5c38b30487c127a6cd754e50d82b6af9`. Their reviews do not replace the
maintainer decision.

The rationale is that the two unreleased migrations are parser-invalid on the
pinned PostgreSQL 18 engine, the reviewed changes are syntax-only, and the
fixed repair ledger preserves strict runtime history rather than aliasing or
rewriting receipts. Independent Standards, Spec, and test-mechanics reviews at
the recorded implementation fixed point passed and form review evidence; they
do not replace maintainer authority.

Follow-up is limited to merging the reviewed repair before dependent feature
work, rebuilding disposable databases from zero, preserving the repair ledger
immutably, and using only additive migrations afterward. If an old receipt is
ever found in an authoritative database, stop and open a separate
data-preserving upgrade RFC.
