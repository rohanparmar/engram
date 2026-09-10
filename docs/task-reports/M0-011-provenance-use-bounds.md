# M0-011 provenance input-use and process-bound followup

Base: `cf7d34ecc3a425cd1269e6f9f5ab3e9b5d151633`.
Branch: `task/M0-011-provenance-review-20260910`.
Status: bounded fixes implemented; independent review and integrated gates pending.

## Requirement and scope

The coordinator assigned the confirmed cf7 merge-readiness gaps under M0-011's
source/authentication, security and provenance obligations. Existing M0-003 and
M0-008 foundations remain unchanged. This does not complete M0-011, authenticate
an entire new build, approve licenses, activate native robotics, or deploy a site.

The new generated OTel replay hashed repository paths and later reopened the
builder configuration and executable module-license collector. It now checks
exact input bytes before parsing and snapshots those two execution inputs into
private replay files after verifying their expected hashes again. The NATS
archive helper had a preexisting hash-path/reopen-path race; that helper now
hashes a private snapshot and extracts the same bytes, also resisting in-place
source changes after authentication. This preexisting gap is not attributed to
cf7. Compressed snapshots additionally have the existing512MiB regular-content
ceiling, preventing the private snapshot from introducing unbounded disk use.

A shared bounded process runner covers the previously unbounded generated Docker
tools, Go commands and binary probes. Build/tool commands use30minutes and256MiB
combined stdout/stderr; binary probes use60seconds/4MiB. The local process group
is terminated on timeout, excess output or interruption. Each owned Docker run
has a fresh random name; failure requests removal of that exact name within
10seconds/4096bytes. A failed cleanup is an error, never proof that a daemon
worker stopped. Existing metadata/acquisition commands retain their established
separate deadlines. No daemon-wide stop or container inventory deletion occurs.

## Tests and retained development evidence

External evidence directory:
`/Users/rohanparmar/Desktop/engram-integrated-evidence/2026-09-10-a7d5353/otel-cf7-fix/`.
Numbered JSON/log/patch receipts record exact commands, exit, duration, output
hash and before-command source diff. These are development receipts, not a
fixed-commit full-gate certificate.

-01: archive regression RED against cf7,38tests/one error; extracted replacement
  bytes make original.txt absent. Retained log is the tool-output tail. The
  immediately following narrow archive GREEN passed1test before the runner was
  installed. The preceding review also retains a standalone deterministic
  `archive-race-repro.py` with explicit substituted.txt output.
-02: generated replay RED for both changed builder configuration and changed
  executable collector reaching the mocked tool boundary. An initial fixture
  setup omitted proxy/sumdb and produced KeyError before this corrected RED;
  that setup error is not the authentication defect.
-03: both archive and replay-input tests GREEN.
-04/05: missing bounded-process seam RED, then real positive command, excess
  output and stalled-process GREEN. Later coverage also proves that individually
  small stdout and stderr exceed a combined limit together.
-06/07: isolated fake-Docker RED demonstrates daemon-owned fixture state surviving
  CLI termination; GREEN proves exact unique-name cleanup for timeout and output
  failures. This is real local subprocess execution with a synthetic Docker CLI,
  not actual Docker-daemon cleanup qualification.
-08: in-place archive change and combined-output controls PASS.
-09: targeted Ruff checks PASS.
-10: managed Python3.12 security selftest suite PASS42tests in9.734seconds.
-11: subsequently added compressed-snapshot ceiling test PASS1test; production
  bytes are the same as receipt10. Do not relabel this as one43-test suite run.
-12: exact real400-module OTel static manifest PASS on the changed verifier.

No model data, private traces or upstream runtime are executed by these synthetic
regressions. The generated replay test intentionally stubs artifact acquisition
and tool execution to exercise the post-validation input boundary; it does not
certify OCB generation, compiler output, images, graph or legal-file closure.

## Provenance and compatibility

Preexisting uncommitted followup bytes were read from the separate original
`engram-m0-011-otel-module-provenance` worktree and preserved externally before
reuse. Their author/generation history is not independently established here.
Original verifier SHA-256:
`184995823d79781c92282414105b35809487559c52818c02de4dd24d2d2481f7`.
Original test SHA-256:
`f53bee3996de42a0cc41ff3eee7858fbe779df2c64cc7c8ed1af137b0d987602`.
The original diff and complete two input files remain in the evidence directory.
Only reviewed authentication/process portions were reused; unrelated URL/Unicode
changes were excluded. This successor adds private archive snapshots, bounded
snapshot disk use, owned-container cleanup and additional regressions. The
original dirty worktree was not edited or reset.

No dependency, license decision, public EMP/API/schema, generated binding,
accepted migration, model artifact, policy/consent or runtime profile changes.
All authentic frozen source/build inputs and output identities remain unchanged.
Operational ceilings reject previously unbounded commands and pathological large
compressed sources; they are not benchmark claims. docs/ci.md documents limits
and failure behavior. Rollback means reverting this bounded verifier followup,
which would reopen the recorded gaps; historical evidence is not rewritten.

## Remaining checks

Authoritative generated replay, actual Docker-daemon cleanup, source-image rebuild,
full fmt/lint/test, combined current-main compatibility, independent Standards/Spec
review, hosted exact-head evidence, final source archive and commit/push remain
NOT_RUN or pending with the coordinator. Root requested narrow checks only while
its separate combined gate runs. No shared Cargo target or running database was
touched. Existing parent M0-011 release-red/license/aggregate-image obligations
remain outside this bounded correction.

## Independent Spec review correction

The first frozen revision let nonzero Docker client exits and UTF-8 decoding
failures escape the cleanup scope. Native_census identified this P2 gap. Two new
fake-Docker modes reproduced surviving daemon markers (two failing subtests,
`14-review-cleanup-red`). Decoding and unsuccessful owned-Docker exits now occur
inside the cleanup guard. All four modes (deadline, output, nonzero exit,
invalid UTF-8) pass (`15-review-cleanup-green`). Failed removal remains an error;
an absent container is not silently described as successful cleanup. The first
attempt to select a test via the script CLI was rejected as unsupported syntax
(`13-review-cleanup-red`); it was corrected to unittest selection before RED.

After this code change, the complete security suite passed **43 tests in
10.663 seconds** (`16-security-all`), and targeted Ruff check passed
(`17-style`). These supersede the earlier 42-plus-one execution boundary.
Independent review of this corrected revision and all remaining full gates
listed above remain pending. No actual Docker daemon was invoked by these tests.

## Final bounded review and delivery

Independent Standards review found no blockers. Its documentation precision
finding is corrected: the shared deadline/output ceilings apply to Go and
generated-replay execution; acquisition and metadata commands retain their
separate existing deadlines. Independent final Spec review verified the exact
behavior hashes below and confirmed the cleanup P2 resolved, with no remaining
actionable finding in this bounded scope. The reviewer ran no tests or replay.
The retained review is `/tmp/engram-cf7-spec-review-20260910/FINAL_SPEC_REVIEW.md`
with `final-reviewed-hashes.json` and `final-reviewed.patch` alongside it.

- Verifier SHA-256: `4f7af20c53d6ee18195098ccc9b0c70684f0f79284f21e537a3a90fd277e4e18`.
- Tests SHA-256: `024c8093d4012f6dedca7f0e655e5310013f8378ffbf39a9df78ff7089b4ac6e`.

Only documentation changed after those reviews; no tests were repeated for the
wording correction. This signed bounded delivery closes authoring/review, not
full M0-011 acceptance. Authoritative generated replay, actual Docker cleanup,
source-image rebuild, combined current-main gates, hosted exact-head evidence,
final source archive, merge and push remain pending with the coordinator.

## Observed authoritative generated replay — 2026-09-10

The earlier pending statements above describe their actual checkpoints. One
subsequent authoritative generated replay **passed** on the signed, clean tested
source `8fbea00ed13970eae315c532b7616918f9589503`, with no source changes during
execution. Exact command, run in this task worktree:

```sh
python3 scripts/verify_go_module_provenance.py --manifest config/go-module-provenance/otel-minimal.json --replay-generated
```

Exit status was **0** after **852.105870709 seconds**, from
2026-09-10T10:46:57.160940+00:00 to 2026-09-10T11:01:09.273359+00:00.
There was one attempt; no observational restart or replay retry. The verifier
reported: “Go module provenance manifest passed for 400 modules with
authoritative generated source/build replay.” Both configured targets,
**linux/amd64 and linux/arm64**, completed; final success includes the verifier's
binary and post-build source checks. This did not rebuild the deployable image.

The external receipt, exact stdout/stderr and authenticated input copies are
retained under
`/Users/rohanparmar/Desktop/engram-integrated-evidence/2026-09-10-a7d5353/otel-authoritative-8fbea00/run-20260910T104657Z/`.
`receipt.json` records command, interpreter, source hashes, PID, timing and clean
before/after HEAD/status. All recorded input hashes remained unchanged.
Stdout SHA-256:
`05ddfb108752484206d6bfb645f89826ffa057e54793bfeb6af92d1a629b9a83`.
Stderr was empty (SHA-256
`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`).
The verifier source SHA-256 remained
`4f7af20c53d6ee18195098ccc9b0c70684f0f79284f21e537a3a90fd277e4e18`.

The replay acquired the two exact pinned images, fetched the pinned upstream
assets and used a new private module cache. Its normal temporary-directory
cleanup removed generated intermediates, cache and binaries; those internals
were not independently archived. This limitation was recorded before execution.
Final read-only inspection found no remaining owned replay containers. No global
daemon mutation, unrelated service stop or shared Rust target was used.

This documentation successor records the tested source above; it does not claim
a second replay on changed prose. The authoritative generated replay is now
observed PASS. Source-image rebuild, combined current-main gates, hosted exact-head
evidence, aggregate security/legal clearance, and full M0-011 acceptance remain
separate obligations. Actual cleanup-on-failure qualification is not inferred
from this successful run. No Homewalk consumer/device acceptance is claimed.
