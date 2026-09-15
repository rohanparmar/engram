# E-05: Hosted validation prerequisites

Status: parent `394c274b7cc5fbf709077ab34f3ab191566d52a3` has zero findings on
both review axes and a passing hosted golden job. Its hosted root test failed
with PostgreSQL ENOSPC. The completed-case database cleanup below passes its
actual lifecycle and database-restart checks; committed review and complete
successor root lint/test remain pending. Earlier sections preserve historical
results and their then-pending work. This repair preserves the
required build checks while the user-assigned Homewalk integration proceeds.
It does not change canonical task-graph status or the supported producer pair.

Two PR247 jobs failed for different reasons. The golden conformance log records
linker signal 7 and only 19 MB of free runner space; severe disk pressure is
confirmed, while the precise linker fault remains unproven. Locked-toolchain
passed all 224 Homewalk Python cases, then failed the fresh offline SDK install
because its resolver cache lacked `protobuf==7.36.1`. Wheel construction and
sdist rebuild had already succeeded. Both original logs are retained in the
[personal signing evidence archive](../campaigns/persistent-memory/evidence/personal-bridge-signing-final-20260915.tar.gz).

The two affected workflow jobs disable disposable Cargo incremental data and
development/test debug symbols. Test selection, debug assertions, overflow
checks, tool versions, lockfiles, runner permissions and pinned actions stay
unchanged. Native backtraces will contain less debugging detail. An always-run
storage observation records the resulting runner disk and build-directory use.
Hosted storage savings have not yet been measured.

Before the existing offline package test, locked-toolchain exports the existing
`engram-physical-ai` workspace package's frozen runtime closure, preserving
lockfile hashes. It verifies that the SDK has the same direct requirements,
then uses hash-required binary installation into one disposable target to
prepare uv's package and index caches. The closure is protobuf 7.36.1, blake3
1.0.9, cryptography 50.0.1, cffi 2.1.1 and pycparser 3.0. The existing scoped
cleanup helper removes the target on success or failure. The package acceptance
test still performs its independent offline installation into a fresh venv.

An actual macOS arm64 probe at clean ff46 reproduced successful frozen sync
followed by the missing-cache failure. Hash-required prefetch made the identical
offline command install the same verified SDK wheel successfully; isolated
imports also passed. The complete probe took 50.223 seconds. Its gate log SHA256
is `16f67b64d83da5afbbf7d6550ac7fd25ac9713c53e170feeb491414130f10b72`.
Both temporary Python environments, their cache and target were independently
confirmed absent. No Docker resources or Git worktrees were created.

The applied workflow files pass `python scripts/check_ci_workflows.py` in
0.146 seconds and all 149 positive/negative CI selftests from
`bash scripts/ci_selftest.sh` in 36.055 seconds. The [17-member CI archive](../campaigns/persistent-memory/evidence/ci-prerequisites-delivery-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/ci-prerequisites-delivery-20260915.manifest.json)
retain exact commands, logs and source identities. Every member was reopened and
byte-compared. Its SHA256 is `e6cceb610d7ca2cf9b4b8157afd2cefa08af9b653b36137ec9576c72d6d7b3f1`.
The first staging whitespace check rejected the deliberately malformed fixture
line printed by a negative selftest; the archive retains that exact output
without trimming it or weakening the repository check. The external
overlay also passed Prettier and Bash syntax checks, with every original workflow
step preserved. Root `just fmt` passes in 4.633 seconds, log SHA256
`d822a6622ec7b089ab50dba25c4ac43a62993f867066d4308575d292c30f3112`.
Both committed review axes and terminal hosted root lint/test/conformance jobs
remain required. The ff46 runtime baseline
passed local root lint and full test before this workflow-only repair; this
macOS cache probe does not establish Linux capacity or complete CI success.

The applied documentation link/build check (`bash scripts/docs.sh links`) passes
in 2.765 seconds; the existing tree secret policy scan
(`python scripts/check_secrets.py`) passes in 3.198 seconds with zero findings.
Archive members were also scanned before compression. These local checks do not
replace the pending hosted workflow results.

There are no runtime API, schema, policy, dependency or license changes. The
repair uses existing pinned uv/Cargo tools and the repository cleanup helper;
no upstream code, model weights or private captures are added. Rollback restores
the two workflow files, without changing stored data or receiver configuration.


## Hosted retry and bounded follow-up

At d416, the first locked-toolchain attempt stopped on a bootstrap connection
reset (curl exit 35). Its same-pin retry reached the generated-output gate, which
rejected `authorization_pb2.cpython-312.pyc`. Both golden-conformance attempts
compiled, then failed the same edge upload recovery test's exact heartbeat count.
The retry jobs ended with 8.7G and 7.8G free space respectively; these terminal
observations do not establish capacity for a complete passing job.

A copy of the actual generated sources passes the public `proto_contracts.py
verify-generated --root ...` check, fails after an ordinary Python import with
the exact unexpected-extension error, and passes after the same import with
`PYTHONDONTWRITEBYTECODE=1`. The scratch tree was removed. The follow-up sets this
existing Python option on the locked-toolchain job, preserving the generated-code
check and every existing workflow step.

The edge client enqueues its initial heartbeat, then rejects a changed peer,
capability or upload origin locally. Cancellation can drop that queued heartbeat
before the server observes it. Both hosted traces retain the required durable
sequence. The test continues to check the initial and final successful session
orders, the exact remaining Hello/manifest/completion/Goodbye sequence, one
durable ticket, both upload counts, fail-closed binding mismatches and unchanged
completion ticket/message/trace IDs. It no longer requires delivery of an aborted
session's queued heartbeat. Product runtime logic is unchanged.

The previous exact local executable passed 20 repetitions of that case and five
full-library runs; this did not reproduce or erase the Linux failures. Replay of
both retained failure traces passes the required ordering checks, while missing
or duplicate manifests, missing completion and missing Goodbye are refused.
These trace probes are separate from actual runtime validation.

Applied workflow checks, all 149 positive/negative CI selftests and all 57 edge
library tests pass in one 177.274-second gate, including the real public crash
recovery path. Log SHA256:
`3e9a33eff5cade8ce74d79719e0efd6f9346b551488bb63bb4794eabf8c15cf2`.
Root formatting passes in 4.569 seconds. These working-tree checks also contain
the pending b830 integration slice; they are not a clean-parent full-root rerun.
The subsequent exact hosted revision still requires complete root and
conformance results. The b830 slice is excluded from this CI commit.

The [44-member follow-up archive](../campaigns/persistent-memory/evidence/ci-validation-followup-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/ci-validation-followup-20260915.manifest.json)
retain both hosted attempts, local red/green and trace probes, source patches,
exact applied gate receipts/logs/configurations and the d416 review reports.
Archive SHA256:
`75cda23aa01e8c62acf0fcf22baf8a15ad328ab2ea4ec3807d8f76a319b05c8a`.
Every member was reopened and byte-compared, and the repository's limited secret
detector reported zero findings on all UTF-8 member contents before compression.
No new worktree, database container, volume or virtual environment was created
for this follow-up. No source authority, SDK/API contract, policy, retention,
qualification or protocol decision changes. Rollback restores the job environment
and the test assertion, without changing durable application data.


## Hosted full-root job budget

Hosted `00101670643ce65216d0a561be0f045786944b61` golden conformance passes
(job 104268347155). All quality/language-unit, protobuf, property and migration
checks pass; TypeScript x86_64 passes its same-pin retry after a pnpm download
socket closed. The locked-toolchain job 104268347037 passes root lint and begins
77 site-ledger acceptance cases before GitHub cancels it at its configured
30-minute maximum. The check-run annotation explicitly confirms the timeout.
No complete hosted root-test result follows from that partial run. Final storage
at cancellation is 4.8G available, target 1.5G and .cache 2.9G; this is a point-in-time
observation, not a completed capacity qualification.

Only the locked-toolchain job's wall-clock budget changes from 30 to 180 minutes.
The previous unchanged clean local ff46 full root gate took 9,533.650 seconds
(about 159 minutes). This observed baseline justifies a bounded budget for the
complete required suite; it does not predict Linux duration. Every command,
security/compatibility check, concurrency rule, permission, source pin and
resource-cleanup owner is retained. Other jobs retain their existing budgets.
No runtime, SDK, dependency, schema, policy or generated source changes.

The exact timeout annotation, hosted logs, local baseline receipt, proposed
one-line patch and its before/after hashes are retained under the durable
`personal-bridge-signing-final-ff46e3f0/hosted-ci-00101670` evidence directory.
The timeout assessment remains separate from terminal hosted acceptance.


Applied workflow checks, 149 CI selftests, root formatting, strict docs and the
secret scan pass in 46.286 seconds, log SHA256
`83f8d0c97cadb73e2885d7b584b5683767d53b4803925fc9aaa5abff32f308ae`. Source is unchanged during that working gate.
The verified [21-member time-budget archive](../campaigns/persistent-memory/evidence/ci-root-time-budget-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/ci-root-time-budget-20260915.manifest.json)
retain hosted timeout and conformance evidence, the local baseline receipt,
prior source reviews and these applied checks. Every member was reopened and
byte-compared; the existing limited secret detector reports zero findings.
Archive SHA256: `72660af25349d3d4dc872ab9fcde7290321ed019ee2959454166069209c784c6`. The completed hosted root suite remains
pending on the expanded budget.


## Release each completed acceptance database

The user requested ongoing worktree and Docker cleanup. The expanded-budget
parent job 104280935100 reached 268 site-ledger cases before PostgreSQL reported
`No space left on device`; the current-consent case returned HTTP 503 instead
of 200. Separately, child `0fe920bc` job 104283734327 reached 109 cases before
timing out while observing the actual Entity lock. That log has no PostgreSQL
ENOSPC error; storage is not established as the cause of its lock timeout.
Both pins' golden jobs passed, with the checked-out PR merge trees verified
equal to their respective source trees. The child aggregate job did not start:
GitHub reports failed account payments or a spending-limit restriction. No
account setting was changed and no denied job was retried.

The harness already creates a separate database clone for every case. It now
runs `dropdb --force` against that exact owned clone only after Cargo exits and
both the named-case and one-PASS assertions succeed. The shared template remains
available to later cases. A failed case still reaches the existing diagnostic
and container/volume cleanup path. Restart cases finish their outage, retained
state and fresh-read assertions before the clone is dropped. No application
database, runtime authorization, consent/retention policy, test selector or
timing assertion changes. Rollback restores the harness line and regenerates
the shared manifest; the canonical generator produced this manifest change.

The same read-only observer drives the actual two-case harness, verifies the
same container ID and mounts at both case boundaries, and queries PostgreSQL's
database catalog. At clean `0fe920bc`, both actual cases pass but the lifecycle
check fails: completed database 1 still occupies 25,417,407 bytes when database 2
starts. At parent `394c274b` plus the archived two-file patch, both cases pass
and only the template and current clone remain. These are different whole-tree
pins, not identical-tree A/B runs; the shared selected cases are unchanged.
An earlier live probe crossed two harness invocations, so its retention verdict
is invalid. Its raw result and explicit invalidation are retained with the
controlled replacement evidence.

| Check | Observed result |
| --- | --- |
| Controlled lifecycle RED at clean 0fe920bc | Expected exit 1, 118.657 s; both real cases PASS, completed clone retained |
| Controlled lifecycle GREEN at working parent 394c274b | PASS, 248.629 s; both real cases PASS, completed clone absent, template retained |
| Original personal teaching with installed public signer and actual PostgreSQL restart | PASS, 97.977 s; same cluster and database OID, observed outage and changed postmaster start time |
| 10 restart-resource guards, 7 build-identity guards, root formatting, manifest verification, strict docs and secret scan | PASS, 12.030 s |

All three observed containers and their volumes are independently absent after
normal cleanup. Only one Engram worktree remains. The GREEN, restart and guard
receipts preserve identical before/after working source with diff SHA256
`cbd0a5dafb218d9fd4ccee7988c62a55f5b609e47a38a9f6c6c21da30697e418`.
The [53-member archive](../campaigns/persistent-memory/evidence/ci-case-database-cleanup-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/ci-case-database-cleanup-20260915.manifest.json)
retain exact commands, source identities, terminal logs, hosted failures,
observer and cleanup receipts. Every member was reopened and byte-compared;
the existing secret rules found no high-confidence matches in member text.
Archive SHA256: `88b38857cd5a8cebcb8c3ce8d0e86ca0b967fc325cb290f6b0646785c1f73ad8`.

No dependencies, licensed source, protocol or generated binding changes are
introduced. Archived logs identify execution evidence without capture bytes.
The original material restart uses synthetic Engram HUMAN assertions and does
not establish Homewalk-owned teaching, joint acceptance or empirical model/
physical qualification. This narrow cleanup proof does not replace required
clean successor root lint/test or prove the hosted storage and lock failures
are resolved. Those full checks and committed review remain open.
