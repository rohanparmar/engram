# E-05: Hosted validation prerequisites

Status: the original repair was delivered at `d4168c4438f933c4d8f1bb4cd6f4f8f832b8427c`
after clean ff46 local full validation. Its two final review axes each found zero
issues. Hosted retries exposed two further test-environment assumptions; the
bounded follow-up and its local evidence are recorded below. Complete repaired
hosted jobs and the follow-up's committed reviews remain pending. This repair preserves the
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
