# Reviewed-source and validator owner integration

Historical integration record below. The subsequent
[clean 076c71e gate and independent review](E-03-reviewed-owner-gate-076c71e.md)
close the savepoint evidence gap and record a separate open boundary finding.

This checkpoint continues from main `aeeb3f4137ace7e8166553e8c185a94cee36d434`,
preserving reviewed `5a6ad1c` foundations. Implementation revision:
`6d914b2f881449202ae33711442c194b6b0399df`, on
`task/E-03-reviewed-imports`. It is pushed, not merged to main or accepted as
a complete campaign task. Original source files, baseline manifest hashes and
canonical task/spec/requirements remain unchanged.

## Requirement delta

This supplements the original C-01 reconciliation and
[094122a row inventory](../campaigns/persistent-memory/REQUIREMENT_DELTA_094122a.md).
Original row numbering and acceptance requirements remain authoritative.

| Original requirement | Implemented/tested delta | Partial, blocked or not run |
| --- | --- | --- |
| E-02 I1, A1, A2 | Explicit five/nine-entry source-profile dispatch, full original receipt checks, BRIDGE declaration/measurement and HUMAN teaching admission; MODEL/caller mapping-effect denial; mixed-profile model reads | Source admission is not qualification. Actual Homewalk/Swift/key provisioning NOT_RUN |
| E-02 I2 | Existing scoped capabilities retained; v2 import/review source routes now execute | Operator provisioning and downstream evidence/memory/simulator consumers remain partial |
| E-02 I3, A3 | Local-only role/scope/secret boundaries retained; new HTTP tests use exact contract versions | No physical deployment; actual remote logs/prompts NOT_RUN |
| E-03 I1, I2 | Explicit v2 durable journal and exact outer request domain; schema0034; original v1 unchanged | Native verification, identity/Claim effects and projection stage composition remain missing Engram work |
| E-03 I3, A1, A2, A3 | Pending journal, exact retry/version conflict and real source-byte checks remain; no premature COMPLETE | Complete import restart/failure recovery and positive qualified projection NOT_RUN |
| E-04 I1, I3, A1, A2 | Schema0033 and canonical source-linked Segment normalization, exact retained receipts/current scope, concurrent allocation and aggregate deadline | Actual external identity mapping awaits native-origin owner composition; no captured lookalike/second-view acceptance |
| E-04 I2, A3 | Forward0035 allows exact HUMAN reversal plus fresh corrected SAME on original observed Entity in one transaction; immutable Claim lineage and deferred guards tested | Homewalk mapping correction/Claim reprojection still partial; CONFIRM_NEW correction not enabled |
| E-05 I1, I2, A1, A2 | Exact signed teaching and measurements; explicit retained numeric profiles; real selected MCAP bytes and deduplicated content/message roots; conservative checks | Numeric consistency is not empirical/native/model/frame/identity qualification; savepoint commit-path regression finding remains open below |
| E-05 I3, A3 | Hub-owned qualification report, current authorization recheck, no direct Homewalk DB/Authority path | Reviewed Claim lifecycle/projection missing; reports are not reusable permits |

No row is wholly blocked by missing maintainer approval. Missing Engram code is
not an external blocker. Native/captured/Swift/qualified model or scene evidence,
simulator and cross-repository acceptance remain NOT_RUN here. E-06/E-07
foundations are unchanged; their connection and E-08 freshness-aware compilation
remain ahead of downstream campaign work. Canonical task statuses are unchanged.

## Standards

Independent fixed review of root `5b73b765...c6ed679` found zero actionable
Standards issues; later HTTP positives at `d72146e` were outside that review.
Independent review of `718a384...16e7569` found zero actionable Standards issues
or heuristic smells: forward-only migration0035 preserves invoker/RLS/ACLs,
deferred timing, exact HUMAN correction lineage and old Claim/member guards.

Independent E-05 review of `d11bcf0...9c853de` found one P2 **required-evidence**
gap, not an observed production defect. Qualification's savepoint rollback can
return an Ok UNKNOWN/CONTRADICT report and commit the outer transaction. Existing
tests cover previously committed single-selector normalization and outer Err
rollback, not a freshly written successful prefix followed by failure. Required
remediation: later missing/corrupt source and post-normalization native hash
mismatch, zero newly committed Segment/link/index rows, restored success and
rollback-mutation sensitivity. That test-only remediation is in progress and is
not included in this checkpoint. No actionable heuristic smell was reported.

## Spec

Independent reviews of root `5b73b765...c6ed679`, corrected-SAME
`718a384...16e7569`, and E-05 `d11bcf0...9c853de` each found zero actionable
Spec defects in their explicitly partial scopes. They preserve exact source
ownership, immutable history, identity-versus-teaching separation and unavailable
qualification reasons. Full source/Swift acceptance, native-origin mapping,
reviewed Claim/projection and empirical qualification are missing requirements,
not supplied by these slices. Reviewers inspected fixed code/evidence; they did
not rerun the tests. Review receipts are distinct from execution evidence.

Summary: Standards one open P2 evidence finding; Spec zero actionable findings.
These are component reviews, not a fresh complete integrated review.

## Exact observed checks

| Check | Clean implementation revision | Result |
| --- | --- | --- |
| E-02 explicit harness | `d72146e42496383817fdc47b794e6fadd2a56ab7` | PASS: 30 Rust plus 10 actual PostgreSQL checks |
| E-05 explicit harness | `2b4a19c105251e8fcd6e88e5f80e3c180c5c0f59` | PASS: six numerical, three profile, seven actual PostgreSQL cases |
| E-04 explicit harness | `6d914b2f881449202ae33711442c194b6b0399df` | PASS: 15 actual PostgreSQL cases, including corrected SAME and aggregate deadline |
| `just fmt` | `6d914b2f881449202ae33711442c194b6b0399df` | PASS, unchanged tree |
| `just lint` | `6d914b2f881449202ae33711442c194b6b0399df` | PASS, unchanged tree; real E-05 consumer closes earlier unused-normalizer diagnostics |
| Original source/manifest integrity | `6d914b2f881449202ae33711442c194b6b0399df` | PASS: all ten original byte counts/hashes, baseline manifest, canonical task/spec/requirements |
| Full `just test`, explicit persistence | New implementation | NOT_RUN; await remediation and clean final implementation freeze |

Each runner JSON retains the exact command, start/end time, HEAD and complete
status before/after, exit code, full-output byte count and SHA-256. The shared
runner's generic `development_not_fixed_revision` label is not upgraded; the
actual clean revision fields establish the narrower observations above.
No earlier full gate is attributed to these newer implementations.

Lint's AppendEvents static check used the disclosed PyYAML-unavailable bounded
fallback. Managed full runtime checks have not rerun at this revision. E-05's
JSON Schema meta-validation was unavailable in its lane. Native reader/index
work is separate and not integrated or included in these check results.

The [complete output archive](../campaigns/persistent-memory/evidence/6d914b2-owner-integration-logs.tar.gz)
has SHA-256 `fc3f2393a529865ccd406843109cd3f00d25fad5b3cbdf36721664de2d184767`.
It contains six coordinator log/JSON pairs (28–33), their runner and source
integrity checker, the signed E-04 development outputs, E-05's nested original
archive and two written independent review receipts. The nested E-05 archive
hash is `e8db9495942dcdcd9eb4004aedcf48ccf957a31d5fd988ae3a7bd5573160d25f`.
Earlier failed/green streams and intermediate Clippy diagnostics remain intact;
active later savepoint-remediation files are explicitly excluded. An initial
packaging attempt used an incorrect log28 filename and failed; its incomplete
archive was retained outside the repo, not published. The corrected archive's
full inventory and hashes were checked. Older archives are unchanged.

## Delivery and handoff boundary

Main remains `aeeb3f4137ace7e8166553e8c185a94cee36d434`. The published
Homewalk handoff still pins fully gated `094122a57bf0f542dd22ab4647af7afd664ccc27`;
it has not been silently advanced to this unaccepted branch. Source/profile
contracts in this branch are additive, unreleased work. Final consumer hashes,
fixed integrated reviews, formatting/lint/full gate and explicit persistence
must be recorded for the completed implementation before the handoff advances.
