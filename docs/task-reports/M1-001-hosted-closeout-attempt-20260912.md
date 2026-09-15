# M1-001 hosted closeout attempt — 12 September 2026

**Five required workflows are now active. The first protobuf/conformance runs
failed during bootstrap on four unpublished historical receipt objects. Those
exact objects are now published under evidence tags, with remote readback; new
hosted recovery results remain pending. M1-001 is not DONE.**

The initial-attempt sections below retain their historical scope; the additive
follow-up at the end records the actual failures and subsequent recovery. This additive attempt preserves the original M1-001 report,
accepted specification and six-context CI contract. Root owns operational
state changes and the genuine documentation PR used to trigger existing CI.

## Exact source preflight

Delivered main is `4c434a67f26f92a29d45c78b87ab7e7f858ea780`; local HEAD and
empty porcelain status were read directly. At this source M1-001 is TODO and
both dependencies, M0-004 and M0-005, are DONE. Its objective is “Lock the
immutable event semantics and canonical hashing rules.” Required acceptance is
protocol/generated agreement and golden compatibility, with schema-validation
and maximum-size rejection tests. This attempt changes no EventEnvelope field,
validator, wire contract, dependency, policy or acceptance threshold.

The existing [M1-001 report](https://github.com/rohanparmar/engram/blob/4c434a67f26f92a29d45c78b87ab7e7f858ea780/docs/task-reports/M1-001.md)
records merged implementation/closeout PR #102 and accepted
[EMP-RFC 0003](https://github.com/rohanparmar/engram/blob/4c434a67f26f92a29d45c78b87ab7e7f858ea780/docs/rfcs/0003-event-envelope-admission.md).
That approval covers the unreleased generated-interface change exposing
source_sequence presence. Local evidence covers required envelope fields,
UUIDv7, exact 1 MiB boundary/refusal, unregistered-schema rejection, receipt-bound
schema provenance and unchanged golden wire/content vectors. These historical
receipts establish their recorded scope; they are not new hosted results.
Integrity-stage ownership, durable admission and later registry authorization
remain with their separate tasks. No EventEnvelope reimplementation is needed.

## Selected partial hosted evidence

Root completed bounded operational enablement and verified readback through nine
recorded requests. This genuine documentation closeout slice is intended to
trigger the existing `pull_request` event after root creates/pushes its PR.

| Desired context | Existing workflow/job | Evidence sought |
|---|---|---|
| protobuf-contracts | proto.yml / protobuf-contracts | Bootstrap/pins, EMP schema/compatibility/proto-check, no generated/baseline drift. |
| four-language-golden-event | conformance.yml / golden-event | Bootstrap/pins, conformance-lint, actual four-language golden event, no fixture/lock drift. |

Both run on pull requests and main pushes, have read-only contents permission,
full-history checkout without persisted credentials and branch/PR concurrency
cancellation. Neither has workflow_dispatch or pull_request_target. The protobuf
workflow resolves an immutable compatibility base. This attempt adds no trigger,
path filter, bypass, secret scope or synthetic success marker. These two workflows
do not themselves run the known unresolved complete-image security gate.

The other four required contexts remain independently required and are not
satisfied by this partial attempt: **ci-quality-gate, security-supply-chain,
locked-toolchain, database-migrations**. Native unit-matrix/schema/size coverage
inside quality must retain its own receipt. The checked-in desired context set
is not proof of actual GitHub branch protection. Sources:
[CI contract](https://github.com/rohanparmar/engram/blob/4c434a67f26f92a29d45c78b87ab7e7f858ea780/docs/ci.md),
[required contexts](https://github.com/rohanparmar/engram/blob/4c434a67f26f92a29d45c78b87ab7e7f858ea780/config/required-checks.json),
[protobuf workflow](https://github.com/rohanparmar/engram/blob/4c434a67f26f92a29d45c78b87ab7e7f858ea780/.github/workflows/proto.yml),
[conformance workflow](https://github.com/rohanparmar/engram/blob/4c434a67f26f92a29d45c78b87ab7e7f858ea780/.github/workflows/conformance.yml).

## Observed operations and pending hosted identities

The [portable evidence index](evidence/m1-001-hosted-closeout-20260912/INDEX.json)
retains operations 01–09, exact separate stdout/stderr, the request body, recorder,
original preparation draft and readback verification. All nine commands exited with code 0;
recorded Git head/status stayed clean at 4c434. This is configuration evidence only.

- Repository readback is enabled=true; before was enabled=false.
- Only `{"enabled": true}` was sent. Before-disabled omitted allowed_actions;
  after-enabled reports allowed_actions=all. No earlier value is asserted.
- Protobuf workflow ID 327226483 and conformance ID 327312969 now report active.
- All other observed workflow states are unchanged. Default token permissions
  remain read; can_approve_pull_request_reviews remains false. Repository
  sha_pinning_required remained false; workflow action pins were not changed.
- Documentation PR number and immutable head/base: **PENDING**.
- Trigger event, run head/actual checkout SHA and compatibility base: **PENDING**.
- Protobuf/conformance run/job/attempt IDs, URLs, terminal statuses and raw logs:
  **PENDING**. Configuration success cannot populate these result fields.
- Failed/cancelled/setup/skipped runs and retry provenance: retain if observed.
- Final fixed-source Standards/Spec review and task disposition: **PENDING**.

The earlier read-only audit did not invent a new permission requirement or billing
cause. Its old disabled snapshot is superseded only by these exact operational
readbacks; no hosted result or branch-protection observation is substituted.
For PR events retain both the PR head and actual tested checkout/merge identity;
a successful old commit or empty rollup cannot be reassigned to the new head.

## Closeout boundary

Even two successful runs yield useful partial hosted evidence, not M1-001 DONE.
The report requires every applicable local/hosted receipt and final two-axis
review on one immutable closeout source before report/ledger/task promotion.
Known storage/security admission remains unresolved; do not repeatedly trigger
its failing path merely to populate a rollup. No new storage route or license
approval is implied. This attempt does not close real Homewalk producer/capture,
physical stop/sealing, positive qualification or R1/native parity obligations.
This slice changes documentation/evidence only; root performed the recorded
operational mutations. No Homewalk, product runtime, task-state, workflow-source
or required-context configuration changes are part of this commit. Scoped
documentation/secret checks are recorded below; broad suites are not rerun for
this documentation-only attempt.


## Review provenance and scoped documentation validation

The retained independent Standards preflight is an earlier GET/intended-change
snapshot, not the operational readback. Its exact explicitly indexed API/action
and workflow-source proofs are retained beside operations 01–09; their times and
roles remain distinct. Official operation references are the
[repository permissions API](https://docs.github.com/en/rest/actions/permissions#set-github-actions-permissions-for-a-repository)
and [workflow enablement API](https://docs.github.com/en/rest/actions/workflows#enable-a-workflow).
The original M1-001 report and all six desired contexts remain unchanged.

This documentation-only checkpoint uses repository-aware link validation on the
new report/packet README and appended ledger, plus the canonical high-confidence
secret check over staged changed files. Exact commands/output/status/source
snapshots are retained externally under
`/tmp/engram-m1-hosted-enable-20260912/docs-checks/`; no broad fmt/lint/test,
PostgreSQL or hosted test is run by this authoring step. Root owns the genuine
PR event and eventual exact-head receipts; successful configuration is not CI.


## Immutable operational packet storage correction

Checkpoint `bdd575d35d36980ad92e329cfe65260173dcb770` remains attributable.
Retained JSON/YAML snapshots now use `.json.txt`/`.yml.txt` storage names because
the existing formatter includes changed JSON/YAML files. All 47 original member
bytes, lengths and hashes remain exact; original paths and discovery sources are
retained in the portable index. Only authored INDEX.json is formatted. No
formatter rule, workflow or policy exclusion changed. The correction receives
narrow index-format, document-link and secret checks; exact receipts remain under
`/tmp/engram-m1-hosted-enable-20260912/format-storage-correction/`. No broad suite,
hosted run or task promotion is inferred from those documentation checks.


## First hosted failures and additive source-publication recovery

[PR #221](https://github.com/rohanparmar/engram/pull/221) first ran head
`9d3b26bd67b1a5309c7f53a61168f43e9d35ca5b` against base
`4c434a67f26f92a29d45c78b87ab7e7f858ea780`; both jobs actually checked out
merge `c1fed19c0f5eca0dfe997897dd8d8cec10b56139`. Attempt 1 of
[protobuf run 34654469904](https://github.com/rohanparmar/engram/actions/runs/34654469904)
and [conformance run 34654469770](https://github.com/rohanparmar/engram/actions/runs/34654469770)
failed in bootstrap. Contract/conformance steps were not reached. Complete
obtained job logs and terminal responses remain retained; these are executed
failures, not billing speculation or passing contract evidence.

The unchanged static container-digest checker could not access exact receipt
source commits `241906bf970f144ce331ec6c90afb6473d8d87f6`,
`0f7db102ff509a89478af6d43a5577ac8606c639`,
`44835b3be305664525a8da4e8380d34dd00967bf` and
`5257b1a20bf2936cec07a28a135046fc19b44bc5`. A genuinely independent normal
GitHub clone at clean 9d, without alternates/shared objects, reproduced all four
missing-object errors and static failure in 0.465425791 seconds. After authorized
local fetch of only those four SHA closures, the SAME check passed in
0.926942583 seconds with unchanged checkout/checker bytes. That proves local
candidate isolation; it does not by itself prove remote or hosted recovery.
Initial credential-helper clone failure and report-parser correction are retained.

After independent provenance review, root atomically pushed four new
`evidence/M0-011-container-source-<prefix>` tags and read back each exact commit
(operations 24–26). These retention tags identify historical receipt source
objects and must continue resolving to those exact commits. They are not release
tags or adoption of old image/policy state. Source, receipt hashes, validators,
workflow files and the six required contexts remain unchanged.

Operations 27–33 activate existing ci-quality (327384095), database (327300619)
and locked-toolchain (327150052) workflows, alongside the already active
protobuf/conformance pair. Other workflow objects and repository/default token
settings remained unchanged in readback. All five contexts still need their
actual new-head hosted results; availability is not PASS. Security remains
intentionally disabled pending unresolved admission work, not waived or cleared.
No local full suite, bootstrap or further clone was run for this documentation.

The [companion portable index](evidence/m1-001-hosted-recovery-20260912/INDEX.json)
retains the finite completed operations, original frozen-9d source reviews,
correction checks, independent RED/GREEN evidence and source identities,
prepublication review and subsequent remote readbacks. Original 47-member packet
bytes remain unchanged. Earlier preflight/intended-change snapshots and draft
pending statements are historical, not overwritten by later outcomes. Fresh
hosted run IDs/actual checkout SHA/terminal results and final closeout reviews
remain pending after the next genuine PR event. No task status, security
clearance, real Homewalk capture or R1 qualification is inferred.

## Complete-contribution whitespace correction

Hosted quality format job 103448770214 and local operation 44 exposed 118 CRLF
whitespace errors in one original upstream checkout-action metadata snapshot.
Earlier passing whitespace checks covered only the follow-up delta, not the
complete contribution from `4c434a67f26f92a29d45c78b87ab7e7f858ea780`.
The original packet now stores that one body as lossless base64 text, with
explicit stored and decoded identities in its index. All 47 original source
bodies remain exact after decoding; historical commits and raw failure logs
remain preserved. No upstream content, workflow or whitespace policy changed.
Correction checks cover the complete contribution against that immutable base;
this storage correction does not establish a passing hosted quality result.
