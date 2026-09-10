# M0-011: crc32fast 1.5.1 pinned validation candidate

Status: LOCK/MANIFEST CLOSURE AND FOCUSED CONSUMER TESTS VERIFIED; FULL GATES/DELIVERY PENDING. Bounded maintainer-assigned dependency candidate based on cf01b9755bfec1d67e4def7482a2935a79e02b38; not completion of M0-011.

Two direct exact pins mirror bot PR172 head efad6a8e28af9cb2b8ece39afbed8aaa5170e10c. Published crc32fast 1.5.1 archive SHA256 is 8498c871161e1742aaa9d52551b2d6ebdd4c3d45a3be423e3728f33b955be550, VCS a150f65ce810793293d5c9dd815f4510eb6d8e4c, MIT OR Apache-2.0. No upstream code is vendored or patched.

Independent research is retained externally at /tmp/engram-crc32fast-1.5.1-review-20260910/RESEARCH.md with package and pinned Rust source evidence. The older /Users/rohanparmar/Desktop/engram-crc32fast-151 checkout and its original source-hold report remain untouched. Its broad concern is narrowed: Rust 1.97.1 explicitly zeros upper lanes in both widened CRC seed intrinsics, although their public contract permits indeterminate valid values. This is a portability/toolchain-upgrade risk, not demonstrated UB or a confirmed current-pin CRC defect. Future toolchain changes must reconsider the assumption.

Compatibility: intended CRC-32 API, polynomial and state convention unchanged. MCAP data/summary/attachment checks and writers, plus native ZIP member CRC validation, consume the shared dependency. No EMP/schema/policy/consent/Authority or physical behavior change is intended; existing corruption refusals must remain exact. No cryptographic integrity claim follows from CRC.

## Historical preparation checkpoint

At the initial preparation checkpoint, root and services/hub/fuzz lockfiles required canonical Cargo regeneration; neither has been hand-edited. C-02 manifest requires its existing generator. At that checkpoint these mutations and all runtime were deferred while the coordinator owned the runtime lease. The temporary mismatch between prepared direct pins and old locks/manifest was intentional preparation state, not a validated tree.

Deferred commands and frozen preparation hashes are in /tmp/engram-crc32fast-pinned-validation-20260910. Existing narrow tests cover valid MCAP roundtrip/raw ordering, data and summary CRC corruption refusal, exact native archive decode and corruption refusal. Actual x86 SIMD coverage is unavailable/unobserved; ARM checks cannot claim wide-x86 validation or performance. Full fmt/lint/test, resolver closure, DCO commit, ledger/durable evidence, review, push and merge are pending. At that historical checkpoint all Cargo, generator and runtime checks were NOT_RUN. The observed resolver/generator results below supersede that preparation status only; runtime remains pending.


## Historical post-lock checkpoint (before focused runtime)

The coordinator subsequently executed the canonical deferred steps at this
candidate worktree. Exact commands, outputs and hashes are retained under
`/tmp/engram-crc32fast-pinned-validation-20260910`:

| Receipt | Command | Result |
|---|---|---|
| step-0 | `cargo update --manifest-path Cargo.toml -p crc32fast --precise 1.5.1` | exit 0 |
| step-1 | `cargo update --manifest-path services/hub/fuzz/Cargo.toml -p crc32fast --precise 1.5.1` | exit 0 |
| step-2 | `python3 tests/homewalk_demo/generate_manifest.py --write` | exit 0 |
| step-3 | `python3 tests/homewalk_demo/generate_manifest.py` | exit 0 |

`lock-delta-review.json` and read-only `POST_LOCK_REVIEW.md` independently
confirm that both parsed lockfiles change only crc32fast version/checksum;
all other package records and the cfg-if dependency remain unchanged. Both
locks select exactly one1.5.1 with the published crate checksum stated above.
The retained crate bytes match that checksum. C02's changed root-lock and core
manifest member hashes match the candidate. Step0–3 log hashes were verified.
No upstream source was vendored or modified.

This is dependency-resolution and artifact-closure evidence, not executed CRC
correctness. The exact next tests remain `cargo test --locked -p
engram-mcap-adapter --test indexer` and `cargo test --locked -p engram-core
--test homewalk_native_archive`, followed by required frozen-source fmt/lint/test
and remaining delivery gates. No consumer test, full runtime gate, x86 SIMD
qualification or performance measurement has run for this candidate. Keep
unavailable architecture-specific coverage explicitly NOT_RUN. The corrected
Rust1.97.1 source assessment stands; the original unconditional hold is not
reintroduced. Ledger, durable evidence, final independent review, DCO commit,
push and merge remain pending.


## Observed focused consumer runtime

The subsequent isolated run completed both exact consumer targets at base
`cf01b9755bfec1d67e4def7482a2935a79e02b38`, with the six modified paths matching
`post-lock-freeze.json` before and after each command. Historical pending text
above records earlier checkpoints; these two observed results supersede only
the consumer-test pending status.

| Receipt | Actual command through pinned `./scripts/mise.sh exec --` | Result |
|---|---|---|
| step-4 | `cargo test --locked -p engram-mcap-adapter --test indexer` | 17 passed, 0 failed, 0 ignored; runner 29.703633375s |
| step-5 | `cargo test --locked -p engram-core --test homewalk_native_archive` | 7 passed, 0 failed, 0 ignored; runner 71.027262917s |

Step4 log SHA256:
`2ac4eb022f5cd87549c0ea784024dcef6a39a3e500434118425b2b218125ced7`.
Step5 log SHA256:
`9f1ccacdf787a661564e155f7058a8503358ea1db02d21cfb4c0e6515da7a77e`.
Both logs and full before/after receipts are retained externally alongside
`FOCUSED_RUNTIME_RESULTS.json` and `run-focused-isolated.py` in
`/tmp/engram-crc32fast-pinned-validation-20260910`.

This was the local macOS ARM host under pinned Rust1.97.1 tooling, with
`CARGO_BUILD_JOBS=1` and dedicated
`/Users/rohanparmar/Desktop/engram-crc32fast-update-20260910/.cache/crc32fast-target`.
It did not use the shared E05 build target or a database. Exact environment
receipts retain global pinned tool-cache paths, actual cf01 build SHA,
`ENGRAM_BUILD_GIT_DIRTY=1`, and the commit-derived SOURCE_DATE_EPOCH. These are
consumer integration results, not proof of every architecture-specific CRC
implementation or a benchmark. No x86/AVX2/AVX512 execution was observed.

Only this report and the ledger change after that tested six-path snapshot;
the new seven-path documentation successor is frozen separately. Full
fmt/lint/test and required integration/delivery evidence, final independent
review, DCO commit, push and merge remain pending. No M0-011 completion,
protocol/policy/consent change, hardware acceptance or permission is inferred.
