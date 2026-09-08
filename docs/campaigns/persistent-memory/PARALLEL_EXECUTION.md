# Parallel Engram implementation

On 2026-09-06 the maintainer explicitly requested parallel implementation by
subagents, with coordinator review and integration. Three implementation lanes
start from `6aa34c06640e638674c1fdc20dcae83a8dd12d3e` in separate worktrees.
This is a scheduling record, not acceptance evidence or a change to task status.

| Lane | Task branch | Owned implementation | Dependency boundary |
| --- | --- | --- | --- |
| Model bindings | `task/E-02-model-bindings` | New local model-binding contract, exact signed registration owner, immutable index and resolver | No model activation or Claim effects; preserve canonical ModelManifest and source-policy precedence |
| External identity | `task/E-04-external-mappings` | Canonical caller-owned identity transaction helpers, then scoped external mapping owner | First checkpoint needs no migration; reviewed mapping integration waits for actual source/model/review resolution |
| Source validation | `task/E-05-source-validation` | Separate pure source/review consistency and qualification evaluator with seam tests | No source authentication, consent, durable validation or projection acceptance inferred from pure inputs |

The coordinator owns integration, current E-02 fixed-revision evidence,
Homewalk consumer locks and promotion to `main`. Implementation agents commit
with DCO sign-off on their task branches; they do not merge or push `main`.
Root task reports and the engineering ledger retain acceptance limitations.

## Shared-path reservations

- Model bindings exclusively reserves new protobuf/descriptor work (next draft
  descriptor 0012) and migration 0032, subject to checking the actual next number.
- Identity mapping may use migration 0033 only after 0032 is available and its
  schema dependencies are reconciled. No migration-gap checkpoint is accepted.
- Source validation does not modify protobuf/generated bindings, migrations,
  the frozen validator-v0 catalog, existing profile identities or the starter
  projector. New runtime qualification semantics require coordinated contracts.
- Module exports, additive PostgreSQL harness entries, schema snapshots and
  documentation append hunks are reconciled by the coordinator; independent
  branches must not overwrite another lane's changes.

Separate worktrees isolate files; each has its own Cargo target directory.
Pinned tool downloads may be reused. Heavy builds and disposable PostgreSQL
gates are scheduled to avoid competing with the clean fixed-revision gate.
No implementation or formatter edits the worktree under final verification.

## Review and delivery

The coordinator reviews interfaces and diffs while implementation continues.
As lanes finish, available agents rotate into independent Standards and Spec
reviews; an author does not independently certify their own implementation.
Both required review axes remain separate. Narrow test-first evidence is
retained per lane. Integrated checkpoints still require formatting, lint, the
full test gate and explicit persistence integration at a clean fixed revision.

Reviewed checkpoints are promoted to `main`; in-progress commits are backed up
on task branches. No threefold speedup or completion date is asserted. E-03
stage completion, E-04/E-05 integration and later dependency acceptance still
have to occur in order. Original source bytes, baseline hashes and canonical
task statuses remain unchanged. Homewalk/native/device/model/simulator and
joint acceptance remain separate from Engram-local fixtures.

## Fixed receiving delivery — 8 September 2026 local

The coordinator's clean fixed `3efe969` gate now passes all four required
commands, 162 actual PostgreSQL cases and seven explicit persistence tests.
Both independent review axes and readiness followups have zero actionable
findings. The [delivery report](../../task-reports/E-03-native-gate-3efe969.md)
retains failures and skips and pins the exact Homewalk tuple. Separate HUMAN
admission, actual native startup, mapping and projection-guard lanes continue;
their later behavior is not tested or accepted by this earlier fixed gate.

## Continuation lanes — 8 September 2026 local

The four prerequisite lanes are joined on `task/E-03-native-joined` at
`3efe9691bd0848f99db1f8853d0d029eab524277`, based on main `4ecbcf0`.
This adds optional native HTTP receiving, actual selected native MCAP verification,
the separate HUMAN prior contract and pure AR identity consistency. Both independent
review axes have no actionable findings, including the subsequent test-harness
readiness correction. The original failed fixed gate is retained; corrected clean
formatting, lint and seven persistence tests passed, while the full gate is running
at this scheduling checkpoint. Main is not advanced on the strength of these
partial results.

The next three implementation lanes start from fixed `a82b3f6` (before the
test-only readiness correction), with separate worktrees and Cargo caches:

| Lane | Task branch | Owned change | Boundary |
| --- | --- | --- | --- |
| HUMAN receiving | `task/E-02-human-assertion-admission` | Explicit one-entry HUMAN receiver and separately mounted assertion route | No old registry widening, installed-policy mutation, Claim or qualification effects |
| Reviewed native mappings | `task/E-04-native-reviewed-mapping` | Actual canonical identity effects from authenticated AR/MCAP/declaration/candidate/HUMAN review | Explicit opt-in signer/privacy configuration; no fabricated mapping Event, native role or canonical identity |
| Projection safeguard | `task/E-05-homewalk-projection-guard` | Deny generic-validator downgrade of Homewalk Claim and correction lineage | Additive migration 0037 reserved; accepted 0001–0036 and frozen validator-v0 semantics unchanged |

The root owns shared PG registration, consumer manifest/handoff, integration,
fixed full gates and main pushes. Implementation agents commit/push their task
branches and retain genuine RED/GREEN plus original preparation failures.
Completed agents briefly rotate into independent review of changes they did not
author, then return to their assigned lane. In-progress branch results are not
attributed to the fixed joined revision or canonical task acceptance.
