# E-05 public local runtime credentials

Status: this bounded credential slice passes focused checks, formatting, lint,
independent review and the terminal full test gate at
`8e58ce425cf9b00d52f54d58284165383b7b067a`. The broader integration remains incomplete.
Initial base: `9c6259ddfb60dec458c1d5cc6f390864193cbfd5` (PR227). The combined
branch now includes source evidence at `2e95f4aee15b7fdf56b974c7d7df8c28f5b84c22`
as its review base.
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
credentials reconnect; each must reject the other role's password. Effective
SCRAM-equivalent passwords fail before either login is created. Commit/reconnect/
output ambiguity is OUTCOME_UNKNOWN with the same exact retry. Trust-only HBA
never produces PROVISIONED. The audit is private and immutable.

The implementation reuses private pin readers, local DSN/current-role checks and
the existing operator error/output boundary. `postgres-protocol` 0.6.12 and
`stringprep` 0.1.5 were already locked; only direct dependency edges change in the
root and Hub fuzz lockfiles. The existing SCRAM/escaping helpers avoid new
cryptography, and their same normalization library preserves exact SASLprep and
original-byte fallback semantics. The dedicated admin session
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
the terminal fixed-pin gate below supplies the final validation.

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
states that ordering.

## Review correction and combined branch

At combined commit `30004a079bb9d51394009dc456f5c70e43bfe451`, Standards found zero
defects/smells and Spec identified one P2: raw password inequality admitted
SCRAM-equivalent credentials. Reviews:
`/tmp/engram-runtime-logins-standards-30004a0.md` and
`/tmp/engram-runtime-logins-spec-30004a0.md`. An actual public-command test
reproduced success for `pass` versus `pa\u00adss`, where INVALID_CONFIGURATION
was required (RED, 2.64 s; `/tmp/engram-runtime-logins-saslprep-red.log`).

The command now compares the locked verifier's effective SASLprep passwords
before opening the administrator connection. Invalid UTF-8 or prohibited output
retains the original-byte fallback. After commit, actual cross-password refusal
replaces random wrong-password probes; both intended credentials still reconnect.
The six public process cases pass with soft-hyphen and full-width equivalence
refusals, no created roles/audit on refusal, and independent cross-password
authentication checks: `/tmp/engram-runtime-logins-saslprep-six-green.log`.
The terminal reports `Runtime login acceptance cases passed: 6`.

After composing source evidence, its seven SDK tests pass in 13.943 s:
`/tmp/engram-runtime-logins-merge-evidence-client.log`. Formatting passes and
regenerates the combined 496-file inventory in
`/tmp/engram-runtime-logins-merged-fmt.log`. The first combined lint run correctly
refused the Hub fuzz workspace's missing direct dependency entry; canonical Cargo
metadata regenerated that lockfile without version changes. Combined lint and
all six process cases then pass in `/tmp/engram-runtime-logins-merged-lint-2.log`
and `/tmp/engram-runtime-logins-merged-six-cases.log`. These precede the SASLprep
correction; its later fixed-pin full test and independent closure are recorded below.
Formatting after the correction passes in
`/tmp/engram-runtime-logins-saslprep-fmt.log`. Its first full lint run requests an
ordered-function length annotation for the expanded invalid-input process case
(119 lines): `/tmp/engram-runtime-logins-saslprep-lint.log`. The annotation keeps
all no-effects assertions before the intentional role collision in that cluster.
The corrected full formatting and lint then pass, including all-target Clippy,
496-file manifest verification and terminal `Static checks completed.`:
`/tmp/engram-runtime-logins-saslprep-fmt-2.log` and
`/tmp/engram-runtime-logins-saslprep-lint-2.log`.

## Fixed-pin completion

Tested implementation: `8e58ce425cf9b00d52f54d58284165383b7b067a`, clean at gate
start and completion. `just fmt` and `just lint` pass as recorded above. Both
independent reviews close with zero unresolved findings; Standards also reports
zero heuristic smells: `/tmp/engram-runtime-logins-standards-8e58ce4.md` and
`/tmp/engram-runtime-logins-spec-8e58ce4.md`. The earlier Spec P2 is closed.

The full command was `./scripts/mise.sh exec -- uv run --frozen --group ci
--group docs --group conformance just test`, with
`UV_FIND_LINKS=/tmp/engram-memory-wheelhouse-20260912`, the shared pinned tool
cache/mise root and `PYTHONDONTWRITEBYTECODE=1`. Log:
`/tmp/engram-runtime-logins-test-8e58ce4.log`, exit 0, terminal
`Foundation test gate completed.` Observed results:

- Six public runtime-credential cases pass in their separate owned clusters.
- All 390 standard site-ledger selectors each execute exactly one passing case.
  The separate owned database-process restart also passes: 391 total.
- All 35 fresh-database projection cases pass, including restoration and the
  existing exact-one-case harness checks; terminal `Projection guard matrix
  passed: 35 fresh-database cases.`
- Workspace tests and Python/Rust/TypeScript/C++ golden-event conformance pass.
- The 256-case property smoke reports PASS and its receipt verification passes.

No required check for this bounded slice is skipped. Documentation/inventory
updates after this pin do not change tested implementation. The runtime source
includes the adopted 2e95f4a evidence interfaces; its Python/SDK/protobuf/build
sources are unchanged, so the clean 2e95f4a SDK wheel remains the supported
155385-byte artifact, SHA-256
`fef45d8defb970c281e07e97a6ba396fd6332f722f46de36747a835623820e52`.
Homewalk explicitly adopted the combined 8e58ce4 runtime, schema 42 and that SDK
in [its handoff](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5649780855).
These results do not establish producer import or either joint memory loop.

Terminal documentation formatting, the unchanged 496-file contract inventory
and strict documentation build pass: `/tmp/engram-runtime-logins-terminal-docs-fmt.log`,
`/tmp/engram-runtime-logins-terminal-docs-manifest.log`, and
`/tmp/engram-runtime-logins-terminal-docs-build.log`.

## Source and acceptance boundaries

Source trace: E-05 campaign task/dependencies and approved bounded campaign;
M0-007 migration/health acceptance; FR-SEC-001 scope enforcement and NFR-SEC-001
ordinary-service isolation; canonical migration/credential contracts. Primary
reading covered PostgreSQL 18.4 and the already locked Rust SCRAM implementation:
[role/grant owner](https://github.com/postgres/postgres/blob/f5cc81719e6da4cbdb1f797c48b693e91018153a/src/backend/commands/user.c),
[shared dependencies](https://www.postgresql.org/docs/18/catalog-pg-shdepend.html),
[SCRAM helper](https://github.com/rust-postgres/rust-postgres/blob/76062c9b242da6aada065c021aa3083d0922f7d2/postgres-protocol/src/password/mod.rs),
[SASLprep owner](https://github.com/sfackler/rust-stringprep/blob/97e2588933017b48122e8bb574efebb7410fa71c/src/lib.rs),
[PostgreSQL authentication semantics](https://www.postgresql.org/docs/18/sasl-authentication.html).
PostgreSQL uses its permissive license; rust-postgres and stringprep use MIT/Apache-2.0. No
third-party implementation or producer fixture is copied into the repo.

Only owned test containers/files are cleaned. PostgreSQL cases serialize here;
the separate source-evidence worktree's full gate ran alongside them. Environment
installation briefly overlapped one local fixture startup; no globally serialized
qualification is claimed. These are synthetic credentials and actual processes,
not real participant consent, producer/device acceptance or physical accuracy.

The combined receiver includes the existing source-evidence addition.
Unsigned app-profile admission, candidate-free HUMAN image OBJECT/PLACE teaching,
qualified observation/history and the Homewalk-owned fresh consumer journey
remain required. Credential provisioning alone does not complete either loop.
