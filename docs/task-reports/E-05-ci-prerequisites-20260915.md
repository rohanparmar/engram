# E-05: Hosted validation prerequisites

Status: applied after the frozen `ff46e3f015d29c3f0b982863bb9328a39cad0168`
local full gate passed. Applied workflow checks pass; final committed review and repaired hosted jobs
remain pending. This bounded repair preserves the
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
