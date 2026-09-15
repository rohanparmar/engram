# E-05 explicit local provisioning

Status: implemented; affected checks, formatting, full lint and the complete test
gate passed. Independent implementation reviews have zero unresolved findings. Fixed base: `69600ee2ce98f4ce60a3bc35131c7fc45ebe5ee9`.
The user assigned this bounded integration objective independently of the
canonical task graph's dependency order. This does not mark campaign E-05 or
LOOP-A/LOOP-B complete.

The real receiver required canonical scope, installed source policy and durable
grants, but the producer had no supported operator command for those steps.
`engram-homewalk-operator` now exposes four explicit private-file operations:
initialize-scope, install-source-policy, issue-capability and revoke-capability.
The [local operator contract](https://github.com/rohanparmar/engram/blob/51ff32646ee7b945fb83cbf26a83b075634d8991/specs/homewalk-demo/v1/local-operator.md) and
its closed canonical JSON Schema give the exact command fields, limits, receipts,
failure codes, file/credential boundary and recovery limits. The existing shared
[consumer handoff](https://github.com/rohanparmar/engram/blob/51ff32646ee7b945fb83cbf26a83b075634d8991/specs/homewalk-demo/v1/native-import-client.md#homewalk-memory-loop)
links this usable subset and keeps the other integration gaps explicit.

Scope creation uses the canonical tenant/site/actor tables in one administrative
transaction, with exact-content retry comparisons and rollback on any late
conflict. CAPTURE identities are ADAPTER actors. Runtime credentials cannot
bootstrap scope. Source-policy installation reuses `SourceAdmissionPolicySnapshot`
and the append-once `SiteEventLedger` owner; different existing policy is refused.
Capability issue/revoke reuse `HomewalkAdmissionStore`, including current grant
checks and the existing transactional revocation lock. Read-only current policy
verification precedes grant-store construction, so these commands cannot install
missing policy. Existing receiving startup retains its original flat public
error while the shared internal database check preserves typed operator failures.

Issuance writes only to a new private token file, never stdout or a durable
receipt. Duplicate paths fail before another grant is minted. No file/database
crash-atomicity is claimed: interruptions can leave an empty file or an unrecovered
grant bounded by its explicit TTL. Write failures attempt revocation through the
canonical owner. The contract documents this boundary. No new HTTP listener,
robot/simulator-control capability, consent decision, policy activation, model
promotion, Entity, Claim, Belief, schema migration or generated binding is added.
Tokio's existing pinned version gains only the I/O/process features needed by the
real CLI and its process test; no dependency version changes.

## Observed tests and failures

Agreed seam: actual public operator executable against disposable migrated
PostgreSQL. Canonical row inspection verifies rollback and absence of unwanted
effects; it is test evidence, not a producer integration API. Scope/actor IDs are
fresh UUIDv7 values, not hardcoded canonical object/place identities.

The narrow command is:

```sh
PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
./scripts/mise.sh exec -- uv run --frozen --group ci \
tests/site-ledger/postgres.sh native_startup::operator::operator_registers_explicit_local_scope_without_policy_or_consent
```

| Stage | Observed result |
| --- | --- |
| Initial scope implementation | Missing executable RED, followed by real CLI scope registration/retry GREEN |
| Runtime-credential refusal | RED exposed schema lookup before authority refusal; splitting authority preflight before table lookup restored exact ACCESS_DENIED, 1 passed in 0.81 s |
| Source-policy operation | Missing command RED; canonical install/exact retry/replacement refusal GREEN, 1 passed in 1.14 s |
| Capability operations | Missing command RED; issue/private file/retry refusal/current revoke GREEN, 1 passed in 1.89 s |
| CAPTURE provisioning | Explicit ADAPTER input RED, 0 passed/1 failed in 0.64 s; corrected allowed actor type GREEN, 1 passed in 2.22 s |
| Full operator boundary scenario | 1 passed/0 failed/199 filtered, 3.14 s; no implicit policy, conflicting scope rollback, role/TTL/path/unknown-field refusals, exact revocation and no canonical memory/consent effects |
| Public JSON Schema | 1 passed, 0.025 s; all four explicit command shapes, closed/required fields and bounded refusal controls |
| Final affected runtime checks | 5 passed: the operator scenario (2.04 s), broad/shared credential refusal (2.63 s), missing-policy refusal (0.08 s), ambiguous endpoint refusal (1.69 s), and private-file refusal (18.40 s) |
| Formatting | Final `just fmt` passed after extracting the test into named phases |
| Clippy | Initial runs identified typed-error ownership, a struct name and the oversized sequential test/import placement; corrections split the test into named phases without suppressing lints. Final focused Clippy passed |

Logs use `/tmp/engram-provisioning-` prefixes: `scope-red-2.log`,
`scope-boundaries.log`, `scope-boundaries-green.log`, `policy-red.log`,
`policy-green.log`, `capability-red.log`, `capability-green-2.log`,
`capture-red.log`, `capture-green.log`, `grant-boundaries.log`, `schema.log`,
`fmt-final.log`, `clippy-3.log` and `affected-final.log`. The first test-phase
extraction accidentally counted actors outside the owned tenant/site and failed
with five rather than three actors; restoring the scoped count fixed that test
regression before the final five-case run. An intermediate capability build required explicit
UTC timestamp formatting because chrono's unused serde feature was not enabled;
no dependency feature was added for receipt serialization.

Before final gates, the fresh worktree received the exact pinned mise executable
(SHA-256 `d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`)
and `pnpm install --frozen-lockfile --ignore-scripts`. No build script permission
or workspace policy edit was introduced. The contract inventory must be
regenerated after final formatting and before the full gate.

## Standards review

At fixed `e2f228f`, one P2 recovery-evidence finding: the documented canonical
revocation attempt after token write failure lacked a direct process test.
The new resource-limited public-process scenario exposed an actual missing flush:
Tokio `write_all` can queue a failing write, while `sync_all` retains that error
for a later flush. Explicit `flush` now reports it before file synchronization,
so the canonical revocation branch runs. The observed corrected case proves a
zero-byte private file, value-free STORAGE_UNAVAILABLE output, durable grant and
revocation rows, and zero unrevoked grants. No crash-atomicity claim is added.
Independent follow-up at `51ff32646ee7b945fb83cbf26a83b075634d8991`
closed this P2 with no further runtime finding. Its remaining P3 identified the
superseded opening contract links; both now use that corrected published pin.
Review record: `/tmp/engram-provisioning-standards-51ff326.md`.

## Spec review

At fixed `e2f228f`, two P2 findings: unchecked receipt output and inaccurate
database failure classification. Invalid-password input reproduced retryable
STORAGE_UNAVAILABLE instead of ACCESS_DENIED (1 failed, 1.18 s). The canonical
database classifier now preserves that distinction. A trigger in the owned test
database fails only the canonical policy INSERT after successful read-only
preflight; this reproduced INVALID_CONFIGURATION instead of STORAGE_UNAVAILABLE
(1 failed, 1.40 s). A private typed constructor now preserves canonical errors for
the operator while the original public constructor retains its old mapping.

Receipt writes are checked and report OUTPUT_UNAVAILABLE without a panic. The
draft now accurately distinguishes the fifteen-second mutation-future deadline
from caller-controlled output delivery, including partial output and committed
state. The first process-test draft used Tokio `Command::output`, which replaces
configured stdout with a pipe; switching to explicit spawn/wait preserves the
limited regular-file sink. The corrected sink made the original unchecked output
fail its typed JSON contract; the checked writer passes. Independent Spec follow-up
at `51ff32646ee7b945fb83cbf26a83b075634d8991` closed both P2s with zero unresolved
findings; record: `/tmp/engram-provisioning-spec-51ff326.md`.

Final affected runtime checks after these corrections passed all four scenarios:
the complete operator flow, the delayed real receiver/teaching restart, unchanged
signed source admission, and durable capability lifecycle. The operator scenario
passed in 2.27 s. Logs: `/tmp/engram-provisioning-review-red.log`,
`/tmp/engram-provisioning-output-real-red.log`,
`/tmp/engram-provisioning-review-real-green.log` (retained missing-flush failure),
`/tmp/engram-provisioning-review-flush-green.log`,
`/tmp/engram-provisioning-post-preflight-red.log`,
`/tmp/engram-provisioning-review-affected.log`. Final formatting passed in
`/tmp/engram-provisioning-fmt-review.log`. The first merged full lint reached strict
documentation and failed two relative links outside the published docs tree;
these now point to the corrected published checkpoint. Full `just lint` passed at
clean `51ff32646ee7b945fb83cbf26a83b075634d8991`, including strict documentation,
workspace Clippy and Node typechecking, with exit 0 and `Static checks completed.`
in `/tmp/engram-provisioning-lint-reviewed.log`. Full test completion is recorded below.

Separate operator work still must expose participant-consent enrollment/history
and any missing model-registration composition. New native source adoption,
HUMAN image-bound OBJECT/PLACE registration, teaching/observation/history/raw
evidence, and the real producer-owned acceptance runner remain incomplete.
Existing source policy, consent/retention, protocol release and physical deployment
approval boundaries are preserved. This report is local synthetic process/SQL
evidence, not native/device/model accuracy or joint acceptance.

## Full gate terminal receipt, 2026-09-13

The complete `just test` gate passed at clean
`6e3786d34090ab1e8a9329b2a10290b550e1a0f7`, exit 0, with
`Foundation test gate completed.` in
`/tmp/engram-provisioning-test-6e3786d-2.log`. It ran 372 selected PostgreSQL
cases, the owned database restart, 35 fresh-database projection-guard cases,
workspace and generated-language conformance, and property smoke (256 cases,
seed `a782d05facbf842afbbfb160af1c6a8cd19b4d4d64143714a45ff5213dfd3bc3`)
with report verify and require-pass both PASS.

Exact command:

```sh
PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-memory-wheelhouse-20260912 \
./scripts/mise.sh exec -- uv run --frozen --group ci just test
```

The earlier unchanged full run exited 1 in
`native_import_python_cli_reconciles_lost_response_and_current_authority`:
its first committed receipt was EVIDENCE_PENDING (2), expected REVIEW_PENDING
(3), after 61.67 s. The log did not establish the cause. The unchanged isolated
case passed in 6.94 s (`/tmp/engram-provisioning-cli-isolated-6e3786d.log`), then
the complete unchanged rerun above passed. The first failure remains in
`/tmp/engram-provisioning-test-6e3786d.log`; no production deadline or test
assertion was weakened. This terminal documentation update changes no tested
implementation. The receiver and local operator proof does not complete either
joint producer-memory-query loop.
