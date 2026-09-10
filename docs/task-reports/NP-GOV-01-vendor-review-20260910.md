# NP-GOV-01: vendor lifecycle source review increment

Status: **IN_PROGRESS; source planning only**. Delivery baseline:
`48b7c0f6f6cd71ae4e04b263c41ed683f1c073b5`.

This additive review by `/root/native_census` fully reads 15 pinned DimOS files,
1,981 lines, covering Piper, A750 and Damiao lifecycle implementations, concrete robot
topologies, factory manifests and a mock degraded-startup test. Pin:
`3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`.
The [prior 196-file delivery](NP-GOV-01-adapter-review-20260910.md), its archives,
and every earlier review row remain unchanged.

The union now contains **211 of 2,513 source-file plans**, with **2,302 missing**.
This measures source-review coverage, not implementation percentage, completed
NP-GOV-01, runtime parity or qualification.

## Durable evidence

The [increment archive](../campaigns/native-runtime/evidence/native-source-reviews-211-increment-20260910.tar.gz)
and [member manifest](../campaigns/native-runtime/evidence/native-source-reviews-211-increment-20260910.manifest.json)
retain 14 safe regular-file members: individual source reviews, exact task/
capability/target/proposed-test mappings, source hashes and license limitations,
211-row union, exact prior196 reference closure, checker source/report/receipt
and output. No upstream source bodies or private captures are newly copied.
Archive SHA256: `01190b206e850e3f734bd6a97a6240cf1920605da850c8222d399102e6632ab7`.

## Consequential findings

- Piper connect sends reset and zero-position commands; disconnect commands
  homing before disabling. These methods cannot be reused as non-actuating
  preflight. Some failed-connect paths return without cleanup.
- Piper exposes placeholder zero feedback, benign status/error fallbacks, and
  source-declared conversion/approximate limits. SDK freshness and actual
  physical effects remain unverified.
- A750 mixes real SDK connect/read/write calls with logging-only standalone
  stop and Cartesian methods that report connection state. Those booleans are
  not evidence of a physical stop or executed Cartesian motion.
- Damiao validates topology/model/state and rolls back activation by disabling,
  but delegates bus tick and transport ownership to an unread external SDK.
  Sequential group commands may precede a later failure; a tick budget alone
  establishes no stale-command watchdog or atomic physical execution.
- Concrete OpenArm/OpenYAM mappings declare bus order, motor IDs and normalized
  gripper coordinates. Source declarations are not calibration or permission
  to address a user's device. Manifests add no authority or deadline checks.

Per-file plans retain uncertainty and proposed acceptance tests as NOT_RUN.
Apache-2.0 headers and the pinned root license are identified, not approved for
all dependencies or redistribution. No architecture approval, native activation,
policy/consent change, model promotion or hardware acceptance is inferred.

## Focused validation

The retained closed-schema validator accepted all **211 supplied rows**, with
zero invalid rows and 2,302 missing dispositions. Exit **1** means
SOURCE_REVIEW_PLAN_BLOCKED, accurately preserving the incomplete full census.
Packaging verifies each new source byte/hash against its pinned Git blob,
disjoint196-plus15 union, unchanged prior rows, exact archive/member bytes and
safe regular-file names. Exact checker command/output and source are archived.

Repository-aware Markdown links and `git diff --check` results are retained in
external `delivery/static-checks.json` beneath
`/tmp/engram-native-vendor-lifecycle-census-20260910`; the source freeze includes their
hashes and final changed-file identities. This report remains a review candidate
until those receipts are checked by the coordinator.

Full `just fmt`, `just lint`, `just test`, strict site build, Cargo, database,
upstream tests/imports/builds, services, downloads and hardware are **NOT_RUN**
under this documentation-only assignment. No product executable or machine
contract changes. Both independent review axes are complete below; commit, push and merge remain pending at this report update.

## Independent review receipts

The reviews below assessed the frozen four-path documentation candidate. Neither reviewer executed product or vendor runtime. Full review findings follow.

### Standards

# Standards review — vendor lifecycle census 211

No material Standards finding in four frozen documentation/evidence paths against `48b7c0f6f6cd71ae4e04b263c41ed683f1c073b5`. This independently reviews packaging, provenance and stated limits; it does not claim a complete independent reread of fifteen vendor source bodies.

All frozen artifact and narrow-receipt hashes match. Archive SHA256 matches its manifest; exactly fourteen safe regular-file members match declared lengths/hashes. Prior 196 rows remain identical and form the exact disjoint union with fifteen new rows: 211. Checker report contains exactly 2,302 missing-disposition issues, consistent with zero invalid supplied rows and retained exit 1/SOURCE_REVIEW_PLAN_BLOCKED. Narrow link/whitespace receipts retain actual exit-zero results. Ledger preserves the exact base prefix.

Task report and per-file evidence distinguish source-declared commands, booleans, topology/units and mock behavior from observed physical outcomes. They identify reset/homing and logging-only stop limitations without authorizing device addressing, changing policy/consent, or claiming native/model/architecture qualification. Apache-2.0 source identification expressly does not clear unread vendor SDK dependencies or grant blanket redistribution rights. No new upstream bodies/private captures, product executable or machine-contract changes are packaged.

AGENTS.md/CONTRIBUTING delivery requirements remain visible: full gates and all runtime/hardware checks NOT_RUN; independent review and DCO commit/push/merge pending. Missing delivery observations are not disguised as successful tests or implementation acceptance. The 211/2,513 count is correctly source-review coverage, not implementation percentage. No actionable smell-baseline issue applies to this scoped additive documentation package.

Standards findings: 0. Reviewer performed no source edits, tests, builds, upstream execution or runtime. Root source spot review and separate Spec review remain independently attributed.

### Spec

# Spec review — vendor lifecycle census

**No actionable Spec finding in this documentation-only increment.** Reviewed exact four-path source freeze above `48b7c0f6f6cd71ae4e04b263c41ed683f1c073b5`, all15 authored review entries and mapped requirements. Independently spot-read consequential Piper startup/disconnect, A750 stop/Cartesian/enable and Damiao activation/write bodies at pinned DimOS `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`. This is not a full independent reread of15 upstream files or SDK execution.

The exact disjoint196+15 union equals211 with every prior row unchanged. All14 regular archive members match manifest size/hash and safe relative names; frozen file hashes match. Proposed target paths and test selectors agree with retained task excerpts and remain NOT_RUN. The report correctly presents1981 new reviewed lines,2302 remaining source-file plans and checker exit1 as incomplete SOURCE_REVIEW_PLAN_BLOCKED, not product failure or completed NP-GOV-01.

Consequential claims inspected are supported. Piper startup issues reset/zero commands and disconnect attempts homing before disable; these are not reusable non-actuating preflight. A750 standalone stop and Cartesian methods only trace and return connection state, distinct from real control-loop enable/disable calls. Damiao checks active state, count and finite arm commands, performs activation-disable rollback, then sends groups sequentially before external tick; neither atomic physical effects nor an actuator watchdog follows from that source. The authored review retains transitive SDK/model and real-device uncertainty.

Future adaptation requirements remain routed to existing Engram control/Authority/Execution ownership. Mock tests, concrete motor IDs, normalized gripper declarations and factory manifests are not calibration, safe deployment or permission to address a device. Source Apache notices do not approve external SDK redistribution. No architecture, protocol, model, policy, consent or hardware approval is inferred.

Task report and append-only ledger honestly preserve source-only scope, prior196 evidence, skipped full/runtime/hardware checks and pending delivery. No executable or machine contract changes occur in this candidate. Existing measured E07 runtime evidence is not inherited as vendor acceptance. This review certifies the stated bounded inspection, not every vendor behavior or all future proposed tests.

### Coordinator source spot review

The coordinator independently read the complete 306-line A750 adapter and Piper lines 96–277 and 417–539 (611 lines total), checking both full file identities against the pinned Git blobs. This corroborates real A750 SDK connect/read/joint/control-loop calls alongside logging-only stop/Cartesian methods; Piper startup reset/zero commands, failure paths without mandatory cleanup, disconnect homing before disable, and the shown position-write guards. This is a bounded source spot review, not a second complete 15-file review or hardware execution.

Review summary: Standards 0 material findings; Spec 0 actionable findings. Source-review coverage remains 211 of 2,513, with 2,302 missing; product and hardware acceptance remain incomplete.
