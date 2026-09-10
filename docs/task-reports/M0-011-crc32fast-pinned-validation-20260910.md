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

## Final local validation and durable evidence — 2026-09-11

The historical preparation and failure records above remain unchanged. On exact clean integrated source `02e98453a6d470b8814e84eb2773abf8f001e31b`, corrected `just lint` passed in77.708 seconds; full `just test` passed in1930.697 seconds, including final property-report validation; explicit persistent-profile integration passed7 tests in91.978 seconds (92.224 seconds runner). All final gate before/after checks retained the same clean source. Formatting and canonical manifest checks passed before that source commit; the subsequent imported strict-documentation repair changed documentation only.

The full gate's ordinary persistence opt-in skip was covered by the separate explicit invocation. Broad Cargo phases retain ignored declarations, so this is not a claim that every declared test or architecture executed. Earlier focused17 MCAP and7 core native-archive tests remain tied to their earlier frozen candidate. Original missing-clang-format setup failure, failed strict MkDocs lint on a975, and later corrected results remain in full. The documented Rust1.97.1 source correction supersedes the old unconditional intrinsic hold; no current-pin undefined-behavior defect was demonstrated.

The [111-member evidence archive](../campaigns/persistent-memory/evidence/crc32fast-1-5-1-20260911.tar.gz) and [exact member manifest](../campaigns/persistent-memory/evidence/crc32fast-1-5-1-20260911.tar.manifest.json) retain original failures, source bodies, reviews, provenance and terminal command logs/receipts. Archive SHA256 `398afb5827b9be0940911e2b5cc87ac9dc0fd27a6ec8cc3198c83584c23f45cc`,1743276 bytes. Root verified every member byte and safe regular-file membership; bounded credential-pattern scans found no matches. This does not assert universal private-data or security certification.

Final log identities: lint `bd3a8563af05cb2c74de5a0a4bd3baeed8d760f4ca2bb31dece272a58809ce7b`; full test `98f2682e7a3de28c743f9bb9d6d92b7fb74e84a7fcf16ff6e14ab4ffb7c1db16`; persistence `091928dcf0634bc877fe3e303d286c70a57cbe3de731c100c6e81228ac503907`.

No x86 SIMD execution, performance, hosted CI, hardware, native architecture or full M0-011 acceptance is claimed. GitHub Actions remains disabled; current whole-inventory security acceptance and recorded MinIO decisions remain open. This bounded dependency update changes no canonical protocol, authority, consent or physical dispatch policy. Final delivery review and merge remain pending at this append.

## Final independent delivery reviews — 2026-09-11

Both axes reported zero actionable findings. Strict documentation/link/self-tests passed after packaging (2.449 seconds); production source remains unchanged from tested02. These reviews concern this bounded dependency delivery, not full task or platform acceptance.

### FINAL_STANDARDS_REVIEW.md

SHA256 `68b7c2935a3208d351f30041e184959e7175d62ddc67064102b4427ba88ad3c7`.

# Final CRC delivery — Standards review

**Zero actionable findings.** Reviewed final four-document/evidence delta against exact tested source `02e98453a6d470b8814e84eb2773abf8f001e31b`, prior integration Standards/Spec reviews, M0-011 scope and AGENTS delivery requirements. No tests, generation, runtime or repository edits performed by this reviewer.

The tracked diff contains only appended task-report and ledger text; two new evidence files complete the four-path scope. Both original document prefixes are byte-preserved. All executable/configuration/lock/manifest source remains at tested02e98453; its signed source history is retained. Final documentation commit/DCO remains a subsequent delivery action.

Independently verified all111 archive members against the member manifest: exact name set, regular files only, safe relative paths, declared lengths and SHA256 values. Archive bytes match `398afb5827b9be0940911e2b5cc87ac9dc0fd27a6ec8cc3198c83584c23f45cc`,1,743,276 bytes. Historical failure logs, original review/research correction trail, source evidence and terminal receipts remain present. Root's bounded scan is accurately attributed; this review does not claim independent secret certification.

Final07 lint,09 full test and10 explicit persistence receipts have exit0 and independently matching log hashes. Their clean-source identity is exact02e98453, with an empty dirty-file inventory, not a claim of per-file hashes in those particular receipts. The retained runner checks clean status before invocation and unchanged tracked/untracked snapshot afterward. Full-test log reaches property-report verify/require-pass and “Foundation test gate completed”; persistence records7 actual tests in91.978 seconds. Report timings77.708/1930.697/92.224 runner seconds match receipts.

The report correctly distinguishes earlier17+7 focused evidence from final integrated gates, ordinary opt-in persistence skip from its explicit actual run, and ignored declarations from executed coverage. It retains failed strict-doc lint and setup history, the narrowed Rust1.97.1 intrinsic assessment, and unobserved x86/performance/hosted/whole-inventory security acceptance. No canonical protocol, consent, Authority, physical dispatch or full M0-011 completion claim is added.

Full smell-baseline review yields no actionable heuristic issue for this additive evidence-only delta. Final strict documentation result is root-owned and pending at review time; this report does not claim that check passed or grant broader release approval.

### FINAL_SPEC_REVIEW.md

SHA256 `f0a084676cff81ed857d6472df753ab0b28de375fb1c5fb422dae9c6b90c57d5`.

# CRC final delivery Spec review

**Zero actionable Spec findings for this bounded dependency delivery.** Reviewed
runtime base `02e98453a6d470b8814e84eb2773abf8f001e31b` against current four-path
documentation/evidence delta, retained main-integration Spec review, exact M0-011
requirements and final gate receipts. No runtime or repository edits by reviewer.

M0-011 task523–532 requires supply-chain controls and CI/negative-fixture evidence;
Product Spec164 prioritizes public protocol compatibility and2078 requires tested
dependency updates. This delivery preserves the two exact CRC pins and bounded
lock closure previously reviewed against main188a939. No production source changed
since02e98453: current delta is only report, append-only ledger, archive/manifest.
It neither marks M0-011 complete nor revises protocol, consent, authority or
physical-dispatch policy.

Independently recomputed final07/09/10 log hashes and checked receipts: lint0 in
77.708s; full `just test`0 in1930.697s; explicit persistence0 in92.224s runner.
Each before/after identity is unchanged clean02e98453. This is genuine full-command
PASS, distinct from historical aggregate-only measured evidence. The report
retains ordinary persistence opt-in skip, separately exercised persistence, and
broad Cargo ignored declarations without claiming every declared test ran.
Original focused17+7 ARM results remain attached to their earlier frozen source.

The archive SHA256 matches `398afb5827b9be0940911e2b5cc87ac9dc0fd27a6ec8cc3198c83584c23f45cc`;
all111 safe regular members exactly match manifest names, lengths and hashes.
It retains earlier formatting/setup failure, failed a975 strict-documentation
lint, corrected integrated gates, source snapshots and provenance/reviews. No
historical failure is relabeled successful.

The report correctly preserves the exact Rust1.97.1 intrinsic-source correction
as removal of an unsupported blanket hold, not x86 execution or universal
cryptographic/security proof. No x86 SIMD, performance, hosted CI, hardware or
native architecture acceptance is claimed. Actions availability, current complete
security-inventory acceptance and MinIO/human decisions remain open. Those
limits prevent parent-task completion but are not concealed by this bounded
review. Final signed documentation/merge identities remain coordinator delivery
steps; this review does not confer broader acceptance or settings approval.
