# Mission transaction slice qualification

Status: **PARTIAL SW-07/SW-08; no product acceptance gate is complete.**
This is the operator-assigned bounded slice of [SW-07 and SW-08](source-v1/TASKS.jsonl),
using the frozen [interface contract](source-v1/INTERFACES.md) and accepted
[Event admission RFC](../../rfcs/0003-event-envelope-admission.md).

## Boundary and owner

`engram-mission` owns deterministic reduction of an immutable SIMULATED mission
definition, task/robot revisions, assignment responsibility and resource fences.
`engram_hub::mission::MissionStore` is the sole PostgreSQL mutation owner. Its
public operations are `create`, `assign`, `replace_supervisor`, `read` and
`rebuild`. `OwnerConfiguration` binds the tenant, site, purpose, signing source
and operator. `AuthenticatedActor::from_authenticated_session` binds a trusted
session's actor, role and coordinator generation; it does not authenticate
credentials. Transport/session authentication remains an integration obligation.

The operator freezes the goal, design, scene and profile hashes, task/resource
definitions and robot roster. One mission is allowed per scoped simulated run.
Only the current supervisor assigns; only the current operator creates,
replaces the supervisor or rebuilds. Workers cannot assign. The model-facing
`WorkerIntent` supplies the assignment request and expected task/robot revisions,
never actor identity, grants, state or verdicts.

The owner serializes mission-control mutations under the mission row lock and
locks the complete sorted resource set. This bounded control lock never covers
telemetry. An accepted assignment updates only its task/robot revisions and
complete resource fences. Assignment is responsibility and reservation; it is
not actuator permission, custody or a successful physical Outcome. No ownership
Belief is invented to obtain Decision USE.

## Admission, history and retry behavior

The dedicated site's complete local-candidate source policy is recorded once.
Reopening requires identical policy bytes; runtime does not change source policy
to accommodate a request. The existing Event append transaction seam admits
the signed `engram.swarm.mission.changed` payload before any mission projection
or receipt is committed. Rejected/quarantined admission aborts the transaction.
The existing canonical admission trigger owns the projection outbox.

The registered payload uses draft descriptor sequence 25, SHA-256
`d19b81cae012dce6d7dae1147c29e943e446d9f1bd803fc6cdcba41f295222ff`,
and the versioned validator manifest in `services/hub/src/mission`. Admission
rejects unknown/duplicate/noncanonical wire fields and bounded-resource
violations. Mission sequence starts at one and advances exactly once in the
same locked transaction. Rollback consumes no mission sequence.

Operation keys bind scope, mission and original authenticated requester.
Generation is retained for audit, not used to create a fresh key namespace.
Exact authorized retries return the retained result; changed request bytes
conflict. Every retry first rechecks current scope, actor, role, generation and
source policy. Authorized stale-revision/resource-busy denials retain an
immutable receipt against the current admitted Event cut, without a new Event
or projection mutation. Authentication and admission failures remain write-free.

Replay reads exact canonical admitted Event bytes in 64-entry keyset pages,
revalidates their signatures/admission and checks contiguous unique mission
sequence. It rebuilds task/robot/resource projections and preserves operation
receipts. It never infers commit order from a global sequence. Migration 0047
forces tenant/site/purpose RLS on all six tables; private tables retain no
readonly-role grants.

The migration is additive and changes no existing protocol field or table.
An application rollback stops this owner and preserves admitted history and
operation receipts; it must not drop the new durable tables to reset a run.
The new crate uses the already locked UUID dependency. Source and tests are
original repository work; no third-party data or model weights are added.

## Observed narrow evidence

The runnable public seams are the pure reducer, concrete PostgreSQL owner and
canonical database security contract. Tests use a newly created, labeled,
loopback-only PostgreSQL container from an already cached image, with a
NOSUPERUSER/NOBYPASSRLS application login and an isolated Cargo target. No
external Homewalk checkout, data, service or profile is imported or executed.
Existing canonical migrations are applied to the empty test database.

Observed coverage includes:

- Three reducer tests for sorted all-or-none reservation, unchanged unrelated
  revisions, busy rejection and generation replacement preserving assignments.
- Registered-payload acceptance of retained sequence-25 goldens, including
  integers beyond JavaScript's exact range, and rejection of malformed payloads.
- Two actual child processes racing the same task: exactly one assignment wins.
  Two processes with the same request/key return identical receipts with one
  committed assignment.
- Role, tenant/site/purpose and stale-generation denial, current-authority retry
  checks, changed-payload conflicts, frozen-goal/source-policy refusal and
  rejection of a second mission for the same simulated run.
- Retained business denial after robot/resource state changes; the same request
  under a new key sees the new business condition instead.
- Source-key admission failure and injected PostgreSQL failure after admission:
  no Event, admission row, outbox row, projection, operation or sequence survives.
- Projection deletion followed by replay equality, retained operation receipts,
  cold-process reads before/after a real database restart without reseeding,
  70-Event replay across a page boundary and refusal of a missing history entry.

The development evidence is retained under
`.cache/swarm-evidence/mission/`. Each qualification directory contains exact
argv, terminal exits, timings, stdout/stderr hashes, explicit offline environment
and database ownership/image receipts. The cached image observed was
`sha256:3e67c30dbc59e99bb211f20a78d17a49611d55d0d3c83b459058b83960d98d2c`.
Successful narrow runs include `qualification-1789590464148516000`. The final
fixed-commit run is retained separately with its revision and clean-status receipt.

The first missing reducer API, missing mission table and missing owner API were
retained red tests before implementation. Later tests exposed and retained two
behavioral failures before fixes: duplicate mission namespaces in one run
(`qualification-1789589198930417000`) and reuse of a denied request key with
changed bytes (`qualification-1789589574430473000`). Setup/compiler/lint failures
are retained too; they are not counted as behavioral red evidence.

Run the complete narrow suite with managed caches provisioned:

```sh
ENGRAM_TOOL_CACHE_DIR=/path/to/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/path/to/engram/.cache/mise/macos-arm64 \
PYTHONDONTWRITEBYTECODE=1 python3 tests/swarm/mission/run.py
```

The harness sets `ENGRAM_MISE_NO_DOWNLOAD=1`, `CARGO_NET_OFFLINE=true`,
`UV_OFFLINE=1`, `COREPACK_ENABLE_NETWORK=0`, `ENGRAM_CONFORMANCE_OFFLINE=1`
and its own `.cache/swarm-cargo-target`, and runs Cargo through `scripts/mise.sh`.
Rustfmt, Ruff and narrow reducer/hub test-target Clippy with `-D warnings` passed.
No dependency downloads, model calls, live API spend or physics runs are needed here.

The coordinator's canonical `tests/database_migrations.sh --update-snapshot`
passed in 75.788 seconds (exit 0), including catalog, security, RLS and migration
failure paths. The tool regenerated `db/schema.sql`; the exact table/privilege
matrix includes only the three rebuildable projection tables as delete
exceptions. An earlier red exposed the mission header's missing hard-delete
and truncate guard; that guard was added before the green run. Both runs remain
in `.cache/swarm-evidence/mission-canonical-db/`. Final migration 0047 SHA-256:
`2dfd272dfd9c78b6fe9b7b343df8c148b6527c699791225bff3d16bd0a784ac1`.

## Remaining acceptance

Full SW-07/SW-08 still require runtime transport authentication, task lifecycle
and closure, dependency readiness, capability/energy/health qualification,
leases/expiry, fairness, service/handoff/custody behavior and the complete
Decision/dispatch/Execution/Outcome path. This owner does not provide those
missing checks or authorize a simulator/hardware command. Source admission is
the existing explicit local draft candidate, not a released production policy.

The coordinator owns integrated `just fmt`, `just lint`, `just test` and
independent fixed-commit Standards/Spec reviews. Their pending results are not
implied by these narrow and canonical database tests. All campaign acceptance
gates and full task DONE claims remain pending.

## Frozen checkpoint evidence

The fixed mission commit `ee1765d7b4a7449d01750e812175967ecc406670` passed the
fresh narrow suite in 22.452 seconds with a clean tree before and after.
The [retained evidence manifest](evidence/mission-ee1765d7.manifest.json) covers
that receipt and the development failures and successes. The canonical database
migration/security run passed in 75.788 seconds after its missing mission-header
delete/truncate guard was corrected. Its initial failure is retained. Schema
snapshot bytes were regenerated by `tests/database_migrations.sh --update-snapshot`.

The harness accepts `ENGRAM_DATABASE_TEST_IMAGE` (default
`engram-db:m0-007-test`), matching the canonical database suite. Coordinated
offline runs select a separately built local test image so another suite's
cleanup of the default tag cannot interrupt setup. The harness records and runs
the inspected immutable image ID with `--pull=never`. A missing image is a failed
dependency, not a skipped database result.
