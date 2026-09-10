# NP-GOV-01: hardware adapter source review increment

Status: **IN_PROGRESS; source planning only**. Delivery baseline:
`cf01b9755bfec1d67e4def7482a2935a79e02b38`.

This additive review by `/root/native_census` fully reads 13 pinned DimOS files,
1,533 lines, covering hardware adapter contracts, registry discovery, transport
bridges, mock behavior and lifecycle/registry test sources. Pin:
`3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`.
The [prior 183-file delivery](NP-GOV-01-storage-review-20260910.md), its archives,
and every earlier review row remain unchanged.

The union now contains **196 of 2,513 source-file plans**, with **2,317 missing**.
This measures source-review coverage, not implementation percentage, completed
NP-GOV-01, runtime parity or qualification.

## Durable evidence

The [increment archive](../campaigns/native-runtime/evidence/native-source-reviews-196-increment-20260910.tar.gz)
and [member manifest](../campaigns/native-runtime/evidence/native-source-reviews-196-increment-20260910.manifest.json)
retain 14 safe regular-file members: individual source reviews, exact task/
capability/target/proposed-test mappings, source hashes and license limitations,
196-row union, exact prior183 reference closure, checker source/report/receipt
and output. No upstream source bodies or private captures are newly copied.
Archive SHA256: `60c5ed750406033b50873196aff43d1a12ac8d6da76c2e4ab56509618de430f1`.

## Consequential findings

- Twist transport reads cached commanded velocities; odometry has no retained
  freshness. Publishing successfully is not acknowledgement of physical motion.
- Whole-body transport supplies default zero/identity feedback before samples,
  has no command count/finiteness check in its write body, accepts but ignores
  network-interface configuration, and disconnects without publishing stop.
- Joint limits and command types require explicit adapter-local units, joint
  order and unknown-value handling. Dataclasses and protocol conformance do not
  enforce a qualified physical envelope.
- Lazy registries delay implementation imports but execute manifests. Direct
  registration overrides existing factories; discoverability is not permission.
- Mock writes ignore connected/enabled state. Vendor lifecycle tests mock SDK
  calls and assert reset/zero-position behavior; those tests do not establish
  real vendor behavior or non-actuating preflight. Vendor bodies not included
  in this batch remain a separate source-review obligation.

Per-file plans retain uncertainty and proposed acceptance tests as NOT_RUN.
Apache-2.0 headers and the pinned root license are identified, not approved for
all dependencies or redistribution. No architecture approval, native activation,
policy/consent change, model promotion or hardware acceptance is inferred.

## Focused validation

The retained closed-schema validator accepted all **196 supplied rows**, with
zero invalid rows and 2,317 missing dispositions. Exit **1** means
SOURCE_REVIEW_PLAN_BLOCKED, accurately preserving the incomplete full census.
Packaging verifies each new source byte/hash against its pinned Git blob,
disjoint183-plus13 union, unchanged prior rows, exact archive/member bytes and
safe regular-file names. Exact checker command/output and source are archived.

Repository-aware Markdown links and `git diff --check` results are retained in
external `delivery/static-checks.json` beneath
`/tmp/engram-native-census-next40-20260910`; the source freeze includes their
hashes and final changed-file identities. This report remains a review candidate
until those receipts are checked by the coordinator.

Full `just fmt`, `just lint`, `just test`, strict site build, Cargo, database,
upstream tests/imports/builds, services, downloads and hardware are **NOT_RUN**
under this documentation-only assignment. No product executable or machine
contract changes. Both independent review axes are complete below; commit, push and merge remain pending at this report update.

## Independent review receipts

The following reviews assessed the four-path frozen documentation candidate. Neither reviewer ran product runtime tests. Original review artifacts and source receipts are retained externally; their full findings follow.

### Standards

# Standards review — adapter census 196

No material Standards finding. Reviewed the four frozen documentation/evidence paths against `cf01b9755bfec1d67e4def7482a2935a79e02b38`; all source-freeze hashes and referenced narrow-receipt hashes match. This is an independent packaging/claims review, not an independent reread of all thirteen upstream source files.

The archive contains exactly fourteen safe regular-file members, each matching declared byte count and SHA256. The 183 prior rows remain unchanged and form a disjoint exact union with thirteen new rows, yielding 196. Archived checker receipt/log preserve exit 1 and SOURCE_REVIEW_PLAN_BLOCKED: zero invalid supplied rows does not mean the missing 2,317 dispositions are complete. Source-only coverage is expressly separated from implementation percentage and qualification.

The ledger preserves the exact base prefix and adds only this scoped entry. Task report retains pin, prior archive closure, authorship, proposed tests, Apache-2.0/root-license limitations, no private captures or new upstream source bodies, and no architecture/policy/consent/native/hardware approval inference. No production or machine-contract edits are included. The smell baseline raises no actionable concern for this additive evidence package; code abstraction smells are inapplicable to this docs-only change.

AGENTS.md/CONTRIBUTING delivery limitations are explicit: full gates and runtime are NOT_RUN, and signed commit/push/merge remain pending. Those are delivery obligations, not falsely reported successes or demonstrated implementation defects. Focused link/whitespace checks have retained exit-zero receipts; reviewer did not rerun them or execute any upstream/checker code. Root's separate source spot review and Spec-axis review remain independently attributed.

Standards findings: 0. No repository edits or runtime by reviewer.

### Spec

# Spec review — adapter census increment

**No actionable Spec finding in this bounded documentation increment.** Reviewed exact four-path freeze above `cf01b9755bfec1d67e4def7482a2935a79e02b38`; identities retained in `SPEC_REVIEW_SOURCE.json`. Read all 13 authored review entries and mapped task requirements; spot-read consequential sections of the pinned twist transport, whole-body transport and lazy registry. This is not an independent full reread of all 13 upstream files or execution of upstream tests.

The 196-row union equals disjoint prior183 plus13 exactly; prior rows are unchanged. All 14 regular archive members match manifest size/hash, with safe relative paths. New proposed task/capability routing, targets and test selectors remain consistent with retained task excerpts. Coverage is accurately 196/2513 with2317 missing. The checker’s exit1 is explicitly incomplete census, not a product RED or PASS of full NP-GOV-01.

Consequential source claims inspected are supported: twist feedback retains commanded velocity and unaged odometry; whole-body writes lack local count/finiteness enforcement, absent feedback supplies defaults, and teardown does not publish a stop; registry manifests execute and direct registration can replace factories. Proposed measured-state, command-generation/watchdog and optional-installation tests respond to those behaviors without claiming downstream enforcement absent from unread dependencies. Vendor lifecycle test-source observations remain separated from vendor implementation and hardware evidence.

Disposition IMPLEMENT expresses a future adaptation plan; rows explicitly retain NOT_IMPLEMENTED_BY_THIS_REVIEW, NOT_RUN qualification and no human approval. Existing Engram Authority/Execution owners remain the proposed control seam. Neither archive presence nor registry discoverability grants native architecture acceptance, hardware permission, model promotion, consent exception or physical activation. Apache/source provenance is not blanket vendor-dependency license approval.

Task report and append-only ledger preserve source-only scope, prior183 evidence, pending independent delivery, and exact skipped full/runtime/hardware checks. Existing measured E07 runtime claims are not inherited by this docs-only branch. The review does not certify all source findings, schema-checker implementation, licenses or proposed hardware tests beyond the stated inspection.

### Coordinator source spot review

The coordinator independently read all 353 lines of the pinned whole-body and drive-train transport adapter bodies and checked their exact bytes against the pinned Git blobs. This corroborates the cached commanded-state, missing freshness, absent whole-body feedback defaults, ignored network interface, missing command count/finiteness checks, and disconnect-without-motor-stop findings. This is a two-file spot review, not a second full 13-file source review. No upstream code was imported or run.

Review summary: Standards 0 material findings; Spec 0 actionable findings. Full native census and product acceptance remain incomplete.
