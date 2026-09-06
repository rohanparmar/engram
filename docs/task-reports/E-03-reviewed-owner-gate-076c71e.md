# Reviewed-owner fixed gate at 076c71e

Implementation: `076c71eae581ac0ee2ffa9d10a589847244a2ca2`, based on main
`aeeb3f4137ace7e8166553e8c185a94cee36d434`. All seven recorded commands passed
with this exact HEAD and an empty worktree status before and after each command.
This is a passing fixed-check checkpoint, **not** complete campaign acceptance
or a claim that no defects remain. The task branch is pushed; main and the
Homewalk consumer handoff have not advanced.

## Requirement delta

The [preceding requirement delta](E-03-reviewed-owner-integration.md#requirement-delta)
still applies. E-05 I2 now has three actual public qualification commit-path
regressions: missing later source, corrupt later source and independently
re-signed native-member hash mismatch after normalization. Genuine pending
Segment/link/index prefixes are observed; public UNKNOWN/CONTRADICT results
commit none of them. Restored sources succeed. Removing the savepoint rollback
makes all three tests fail; restoring unchanged runtime behavior passes.
Independent Standards and Spec reviews closed that evidence gap.

No other campaign acceptance row is promoted. Native verification, actual
external mappings, reviewed Claim lifecycle and projection composition are
still missing Engram work, not blocked on maintainer approval. E-06/E-07
connection and E-08 onward remain outstanding. Original source bytes, baseline
manifest hashes, protocol precedence and canonical task statuses are unchanged.

## Observed execution

Exact commands, timestamps, exit codes, complete outputs and SHA-256 values are
in the [machine receipt](../campaigns/persistent-memory/evidence/076c71e.json)
and [portable output archive](../campaigns/persistent-memory/evidence/076c71e-logs.tar.gz).
The archive is 66,188 bytes, SHA-256
`b19a1afba72f58a92a715be9a2e4930eece8c8da289f4313019fce2a0e115b1b`.
Its complete inventory includes both independent fixed integrated reviews and
the runner/source-integrity/packaging programs. Older archives are unchanged.

| Check | Observed result |
| --- | --- |
| Original source integrity | PASS: ten original files, manifest and canonical definitions |
| E-05 explicit script | PASS: six numerical, three profile, ten actual PostgreSQL cases |
| Python Homewalk contracts | PASS: 30 tests |
| `just fmt` | PASS; unchanged clean tree |
| `just lint` | PASS; unchanged clean tree |
| Full `just test` | PASS: 99 distinct actual PostgreSQL cases, four-language conformance, 256-case property smoke |
| `just memory-demo-persistence-test` | PASS: seven tests in 32.874 seconds |

The full gate completed on 2026-09-06. It does not cover the separate native
reader/index/AR work or the subsequent catalog-ordering fix described below.

## Standards

Fresh independent review of `aeeb3f4...076c71e` found one P2 required-evidence
gap: the aggregate selected-message ceiling needs authentic 65,536/65,537
boundary, pending-prefix rollback and mutation-sensitive controls. It found no
confirmed production defect or actionable heuristic smell in that review.
The prior savepoint finding is closed. The retained Standards receipt is inside
the archive; review is read-only and distinct from executed tests.

While adding the missing boundary test outside this fixed revision, the agent
reproduced a real catalog defect: `message_ordinal::text` makes unqualified
`ORDER BY message_ordinal` resolve to lexical order (`0,1,10,...`). A real
11-message public catalog read fails with Corrupt; qualifying the original
numeric column passes. That production fix and the restored-limit regression
are not included in 076c71e and need their own signed checkpoint, independent
review and clean gate. Passing this older gate cannot invalidate that later
reproduction. Main promotion is held for the remediation.

## Spec

Fresh independent review of the same fixed diff found zero actionable Spec
defects or scope creep in the explicitly partial integration. Missing native
verification, identity/Claim effects, projection and Swift/cross-repository
requirements remain incomplete. No reviewer reran tests or assigned this
checkpoint full campaign acceptance.

Summary: Standards one open P2 evidence finding with a subsequently reproduced
catalog defect under remediation; Spec zero actionable findings.

## Skipped and unavailable checks

- Ordinary Cargo suites ignored 100 cases. The disposable PostgreSQL harness
  separately passed 99 of them; official Rerun 0.36.0 CLI acceptance remains
  NOT_RUN because `ENGRAM_TEST_RERUN_BIN` was not supplied.
- The routine Python persistence suite skipped explicit integration; the
  separate invocation above ran all seven tests.
- Toolchain lock validation reported 28 updated platform entries and four
  skipped platform entries.
- Lint used the disclosed PyYAML-unavailable bounded AppendEvents OpenAPI
  check. Full managed runtime contract checks passed inside `just test`.
- Actual Homewalk Swift/bridge, capture/device, native verifier, calibrated
  model, qualified scene/clock/frame and simulator execution remain NOT_RUN.
  Local fixtures do not establish cross-repository acceptance.

The Homewalk handoff remains pinned to previously delivered implementation
`094122a57bf0f542dd22ab4647af7afd664ccc27`. Its next revision must explicitly
include the additive v2 routes, original receipt compatibility and descriptor
13 consumer files, after the newer implementation's own review and checks.
