# E-05 public local runtime credentials

Status: implemented with six focused public-process PostgreSQL cases and canonical
migration snapshot/security passing; lint, full test and independent review remain
pending. Initial base: `9c6259ddfb60dec458c1d5cc6f390864193cbfd5` (PR227).
The user assigned this bounded integration objective independently of campaign
scheduling. Joint LOOP-A/LOOP-B remain NOT_RUN.

## Public behavior

`engram-homewalk-operator provision-runtime-logins --file ABSOLUTE_PRIVATE_JSON
--sha256 EXACT_LOWERCASE_SHA256` closes the runtime credential prerequisite.
The shared native-import handoff links the exact guide and closed schema. An
explicit direct local administrator supplies private pinned admin/app/receiver
DSNs for one database in a dedicated local cluster. One transaction creates two
new safe NOINHERIT service logins, grants only their separate existing capability,
and appends the immutable private audit. Normal private-pin, identifier, deadline
and secret-free error rules apply. No scope, actor, Event, consent, grant, Entity,
Claim or Belief is created by this operation.

Migration 0042 preserves historical migrations and safe NOLOGIN capabilities.
Health permits only recorded role/membership OIDs, exact options, grantor and
provisioner, cluster/database and verifier fingerprints. Extra memberships,
runtime ownership/direct grants/settings and foreign/shared capability references
refuse. No unregistered role or password is adopted, altered or rotated.
Exact retries compare retained input and live state without repair. Both actual
credentials reconnect; wrong passwords must fail authentication. Commit/reconnect/
output ambiguity is OUTCOME_UNKNOWN with the same exact retry. Trust-only HBA
never produces PROVISIONED. The audit is private and immutable.

The implementation reuses private pin readers, local DSN/current-role checks and
the existing operator error/output boundary. `postgres-protocol` 0.6.12 was already
locked; its direct dependency edge is the only Cargo.lock change. Its existing
SCRAM/escaping helpers avoid new cryptography. The dedicated admin session
suppresses ordinary SQL/parameter/duration/error/activity logging before BEGIN,
fixes its search path and uses READ COMMITTED. The operator installs no logger.
This assumes trusted administration without extra query-audit hooks; it is not
protection from superusers or crash dumps.

## Observed checks

| Check | Observed result / log |
| --- | --- |
| Missing public operation | RED, INVALID_CONFIGURATION, 0.61 s; `/tmp/engram-runtime-logins-public-red.log` |
| First compilation | PASS, 12.66 s; `/tmp/engram-runtime-logins-first-check.log` |
| Initial process run | Credential creation/reconnect/retry passed, then fixture queried nonexistent `engram.beliefs`; corrected to canonical `beliefs_current`/`belief_history`, complete PASS 1.10 s; `/tmp/engram-runtime-logins-public-green.log`, `/tmp/engram-runtime-logins-public-green-2.log` |
| Canonical db-up/health | PASS before and after public provisioning, 3.29 s; `/tmp/engram-runtime-logins-db-up-health-green.log` |
| Closed schemas | Two tests PASS, 0.018 s; `/tmp/engram-runtime-logins-schema-client-green.log` |
| Six public process cases | PASS, terminal `Runtime login acceptance cases passed: 6`; `/tmp/engram-runtime-logins-six-cases-green-2.log` |
| Initial formatting | PASS; `/tmp/engram-runtime-logins-first-fmt.log` |
| All Hub targets Clippy | PASS, 11.27 s after ordered-function length annotation; `/tmp/engram-runtime-logins-clippy-2.log` |
| Canonical snapshot and migration suite | PASS via `bash tests/database_migrations.sh --update-snapshot`; generated schema 42, complete RLS/ACL/immutability and migration/restore/catalog checks; `/tmp/engram-runtime-logins-schema-snapshot.log` |

The six cases run in separate owned disposable clusters using canonical migration
receipts: provision/reconnect/retry/health (3.35 s), late transaction rollback and
output-loss recovery with verbose server-log secrecy (1.41 s), invalid input/
non-superuser/collision (0.88 s), role/grant/ACL/settings/password/foreign-database
drift and private-audit immutability (4.37 s), replaced membership identity
(0.94 s), and actual trust HBA refusal (0.77 s). All six are registered in root
testing. The run precedes the final explicit READ COMMITTED/search-path addition;
the final source still requires full fixed-pin testing.

The initial output-loss harness omitted XFSZ handling and killed the process
before its typed error. Reusing the existing consent fixture's signal handling
produces the intended write error; rollback/output recovery passes in 1.29 s.
An initial aggregate invocation hit macOS Bash's empty-array nounset behavior;
explicit safe defaults correct it. These are retained harness failures, not
hidden successes: `/tmp/engram-runtime-logins-atomic-output-green.log`,
`/tmp/engram-runtime-logins-atomic-output-green-2.log`,
`/tmp/engram-runtime-logins-six-cases-green.log`.

The local mise binary was SHA-verified as
`d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`.
Frozen uv/pnpm setup passes with package build scripts disabled and versions
unchanged: `/tmp/engram-runtime-logins-environment.log`. Initial Clippy requested
an annotation for the 104-line ordered trust/commit/read function; the annotation
states that ordering. Full lint and remaining delivery gates are not yet complete.

## Source and acceptance boundaries

Source trace: E-05 campaign task/dependencies and approved bounded campaign;
M0-007 migration/health acceptance; FR-SEC-001 scope enforcement and NFR-SEC-001
ordinary-service isolation; canonical migration/credential contracts. Primary
reading covered PostgreSQL 18.4 and the already locked Rust SCRAM implementation:
[role/grant owner](https://github.com/postgres/postgres/blob/f5cc81719e6da4cbdb1f797c48b693e91018153a/src/backend/commands/user.c),
[shared dependencies](https://www.postgresql.org/docs/18/catalog-pg-shdepend.html),
[SCRAM helper](https://github.com/rust-postgres/rust-postgres/blob/76062c9b242da6aada065c021aa3083d0922f7d2/postgres-protocol/src/password/mod.rs).
PostgreSQL uses its permissive license; rust-postgres uses MIT/Apache-2.0. No
third-party implementation or producer fixture is copied into the repo.

Only owned test containers/files are cleaned. PostgreSQL cases serialize here;
the separate source-evidence worktree's full gate ran alongside them. Environment
installation briefly overlapped one local fixture startup; no globally serialized
qualification is claimed. These are synthetic credentials and actual processes,
not real participant consent, producer/device acceptance or physical accuracy.

The next published receiver must include the existing source-evidence addition.
Unsigned app-profile admission, candidate-free HUMAN image OBJECT/PLACE teaching,
qualified observation/history and the Homewalk-owned fresh consumer journey
remain required. Credential provisioning alone does not complete either loop.
