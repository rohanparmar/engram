# E-03 native Claim integration and independent reviews

Implementation checkpoint: `0226f9a4855c2b7b06267640556fc46969845dc8`.
Base: `8fa633aafe253aa673f9728973b8536e9346b8a6`.
Integration merge on corrected runtime `2fe7840`: `8055353721a051abccae9e477eec0e4e8fcd0741`.
Status: partial unqualified development checkpoint, not campaign acceptance.

The [author report](E-03-native-proposed-claims.md) records the exact requirement
delta and preserved foundations. Only the append-only ledger conflicted when
merging; both entries were preserved, with no runtime conflict resolution.
Root registers all 16 new cases alongside the original 192 shared PostgreSQL
cases and mechanically regenerates 273 consumer file identities. Registration
is not execution; the actual 16-case integration rerun is recorded below.
The existing Homewalk handoff is not advanced by this checkpoint.

## Retained evidence and integration results

- [Original development evidence](../campaigns/persistent-memory/evidence/native-proposed-0226f9a-development.tar.gz):
  1,119,230 bytes, SHA-256 `aa197d569de96e56f3b2200a5495ceca14279f83fbd9a59b3e5ad7fd863bff96`.
  Root independently verifies all 258 extracted members, 21 fixed source files,
  the exact diff and 77 original output hashes. Original failures remain intact.
- [Independent review evidence](../campaigns/persistent-memory/evidence/0226f9a-independent-reviews.tar.gz):
  13,814 bytes, SHA-256 `2b89afcedaa3af56021f759b8a3ef1f60a82b6f758a5ab0ba81c2f53d3ceebd5`.
  All 19 files compare byte-for-byte after extraction, including supporting
  audits and independently rerun Python outputs. Reports below are verbatim.
- Root's numbered integration receipts remain in
  `/tmp/engram-claim-integration.2B2svF`. Merge `just docs-check`, `just fmt`
  and `just lint` pass. The attempted merge `just test` fails on one stale
  manifest hash after 104 of 105 Homewalk Python tests pass; later full-gate
  stages were not reached. That failed attempt is retained, not replaced.
  The [sealed integration archive](../campaigns/persistent-memory/evidence/native-claim-integration-8055353-development.tar.gz)
  retains all 17 commands, exact outputs, scripts and source identities in 63
  extraction-verified files: 288,217 bytes, SHA-256
  `00fa5d954f7c048f7fe4f3f89f98885ff37908b3a1f50d08568fec22d01c6002`.
- After generation, all 105 Homewalk Python tests pass. The actual disposable
  PostgreSQL harness executes all 16 new exact named cases, each one passed
  and zero ignored: real canonical Claim/SAME, generic projection refusal,
  endpoint/privacy/profile/model/signer denial, withdrawal, atomic rollback,
  REJECT/UNRESOLVED and the first one-parent exact/one-byte-below budget.
- Archive verification attempts 03/04 were tooling-setup failures, not product
  REDs: the first raw tar reader did not handle PAX headers; the second allowlist
  omitted the known design member. Attempt 06 uses the platform tar reader and
  verifies every original byte, including the pinned design. No archive changed.

| Root command / receipt | Exit | Output bytes | SHA-256 |
| --- | ---: | ---: | --- |
| 02 `just docs-check` | 0 | 6676 | `86e797c96b0a373dbec3e4bd0d3e83f860df3cc7ddf9f5f4251427213682e94b` |
| 05 `just fmt` | 0 | 2001 | `d0eba2a2a3747a217dc3eddeaa76afceb3e0189fd4d4a72634ed2aeb206750fb` |
| 07 `just lint` | 0 | 34998 | `cc18ba4019d35adee41a1ec915c58f6e9a3838e273a449ab2bee28bcc0592e20` |
| 08 merge `just test` | 1 | 21711 | `5f9d6d73d2f3f3d7aa8bf0fadfa79b484df804b11f9100a2b98bc1f7e2b85ee4` |
| 11 all Homewalk Python tests | 0 | 17613 | `69d664dad0c798031b51aadad779b4ab9412288c529937036aee912c26d234ba` |
| 12 actual 16-case PostgreSQL integration | 0 | 26167 | `8eac7cb6b8d6dadda5817fa9e5f2ccca95c8fdf83e6be13ac669b855fa848f6f` |
| 13 final `just fmt` | 0 | 1451 | `2e7f154deb1592a33c1fb34d2473673a068b0502640246ebbfe7ba04713677a9` |
| 14 final `just docs-check` | 0 | 6517 | `f7ed22d075318fac33e9aa47f59532c18bd2939c86183bd7840ee969bd5d4b66` |
| 16 final `just lint` | 0 | 21093 | `8543aaafc08508663fa2f5661c70dd2eb68f402c6977059a899e9b168d2f34d0` |
| 17 source preservation and exact integration audit | 0 | 401 | `814476580669fd75f6053f98aaf8cb1d6988c5d99930518d3c4ece9a52c85baf` |

These are source-identified development checks, not a clean fixed combined
full-gate certificate. Formatting/lint/full-test/persistence must be rerun on
the eventual frozen combined implementation. The separate `2fe7840` gate
cannot certify these later Claim changes.

## Review disposition and open work

Standards: one required disjoint-selector evidence gap and one nonblocking
enum-naming observation. Spec: zero confirmed bounded implementation defects,
with four partial acceptance items. The disjoint-selector fixture and its
source-opening, exact budget, lineage and rollback tests are required followup;
one-parent tests do not close them. Claim-enabled cold restart and native
correction/reversal also remain open. Qualified teaching/validators/Beliefs,
COMPLETE import and freshness-aware compilation are not delivered here.

The unreleased local opt-in contract is `engram.native-proposed-normal-location/v1`
at exact author revision `0226f9a4855c2b7b06267640556fc46969845dc8`, profile
SHA-256 `d482a28ea6d0f722b989453c6fb32fda036148db28c43491729884eb3380fbdb`.
This identifies Engram-owned bytes for future consumption, not Homewalk/Swift,
device, live-model, scene, simulator, protocol-release or cross-repository
acceptance. No original source, baseline hash or canonical task status changes.

## Standards

Reviewed clean `0226f9a4855c2b7b06267640556fc46969845dc8` against
`8fa633aafe253aa673f9728973b8536e9346b8a6` using the exact three-dot diff;
SHA-256 `11f1baa980432aaf4febb335174a03fd76b4d887e390815dc0080b44d34580db`.

**Required evidence gap, not a demonstrated runtime defect:**
`services/hub/src/homewalk/admission/native/mapping.rs:346–349` adds
`!input.declaration.observed_sources.contains(source)` and `chain(extra)`,
but the supplied 42,896-byte boundary fixture has only the already-observed
parent. The new disjoint-selector branch therefore lacks its required
source-opening, aggregate-budget and rollback test. `CONTRIBUTING.md:69`
requires tests for every changed invariant. The author explicitly records this
at `docs/task-reports/E-03-native-proposed-claims.md:89–100`; that honest
disclosure does not complete the evidence. Before accepting that broader
behavior, add a genuinely signed multi-selector native fixture with exact and
one-byte-below budgets and denied-extra-source rollback, or explicitly constrain
the receiving profile to the tested shape.

**Possible Primitive Obsession, nonblocking judgement:**
`services/hub/tests/homewalk/native_mapping.rs:672–691` expands
`match resolution { 1 => …, 2 => …, 3 => …, 4 => … }`.
Match the existing `HomewalkReviewDecision` enum so the test oracle names the
wire meaning it verifies. This is a heuristic, not a documented violation.

No other documented-standard breach or baseline smell was substantiated.
The opt-in stays unqualified; canonical Claim/Edge/identity owners, MODEL prior
and provenance, original observed subjects, current-consent transaction and
projection refusal remain separate from accepted truth. Default behavior and
protected contracts/statuses are unchanged. DCO, synthetic provenance, internal
dev-only dependencies, compatibility, rollback and operational limits are
documented; no generated binding was hand-edited.

Independent audit verified all 21 changed-file hashes, 77 author log hashes,
10 original source hashes and all 258 archive members against their originals;
the five Python compatibility tests passed on the clean fixed source. PostgreSQL
and root gates were not rerun by this reviewer. Shared registration/manifest,
clean integrated full tests/persistence, Claim-enabled restart and Homewalk
acceptance remain separate pending gates, not implied by author receipts.

Summary: one required evidence gap; one nonblocking possible smell; no proven
implementation defect. No campaign or cross-repository acceptance.

## Spec

# Spec review — native MODEL proposed Claims

Fixed `0226f9a4855c2b7b06267640556fc46969845dc8` against
`8fa633aafe253aa673f9728973b8536e9346b8a6` using
`git diff 8fa633aafe253aa673f9728973b8536e9346b8a6...0226f9a4855c2b7b06267640556fc46969845dc8`.
Single commit: `0226f9a feat(E-03): append source-bound native MODEL proposed Claims`.
Diff SHA-256: `11f1baa980432aaf4febb335174a03fd76b4d887e390815dc0080b44d34580db`.
Source was clean before and after review.

## (a) Missing or partial requirements

These are disclosed acceptance gaps, not newly discovered implementation blockers
for the expressly approved opt-in, unqualified checkpoint:

- **E-03 restart acceptance remains NOT_RUN.** Original `DEMO_TASKS.jsonl`, E-03:
  “Identical imports before/after restart create one logical session and one set
  of effects.” Same-owner retry and rollback tests do not establish Claim-enabled
  owner/process restart or interrupted-stage recovery.
- **E-04 correction remains partial.** E-04: “A reversal restores the correct
  claim lineage without rewriting old evidence.” Real SAME and immutable original
  subjects are exercised; the native adapter still refuses superseding review
  Events. Compensation/reprojection acceptance is not delivered.
- **E-05 positive qualification remains absent.** E-05 requires “Add
  observation/teaching validators for scope, type, timestamp, geometry quality,
  independent evidence roots and identity ambiguity.” This slice intentionally
  appends MODEL `PROPOSED` Claims and exercises genuine projection refusal; it
  does not establish teaching support, independent roots or qualified Beliefs.
- **Broader selector evidence is incomplete.** The new receiving contract,
  `native-proposed-claims.md:44-45`, requires: “Repeated source reads use the
  existing aggregate input budget; all selectors are reopened, not only the
  identity observation.” The implementation loops over all candidate selectors,
  but the exact/one-byte-below tests cover one parent only. The disjoint-selector
  branch still needs its own budget/lineage/rollback proof.

## (b) Unrequested behavior

None identified within the approved objective. Default owners remain disabled;
canonical PLACE creation stays explicit external setup. No released protocol,
historical migration, Authority or canonical task status changes.

## (c) Implemented-looking errors

None confirmed. Exact candidate/review correlation, current MODEL provenance,
separate prior, source-derived edges, canonical append/retry and original-subject
SAME composition agree with the bounded contract.

Reviewer evidence: five Python tests, both fixture reproductions and diff checks
PASS; 21 changed-file hashes, 10 original sources and 77 author-log hashes verified.
PostgreSQL/full gates were not rerun by this reviewer; integration registration,
consumer handoff and fixed-revision gates remain required. No cross-repository
acceptance is implied.

Summary: zero confirmed bounded implementation blockers; four partial acceptance
items. This is not E-03/E-04/E-05 campaign acceptance.
