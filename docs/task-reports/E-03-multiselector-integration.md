# E-03 reviewed multi-selector integration

Reviewed author: `faf0cc98751fa099d4064ded17723987a2339a3c`.
Integration base: `8ae759db7ddce4fd9677a4374ce95f836ca6996b`.
DCO source merge: `59ff8a9a41d2eb41924f1e429066b9276dfb542f`.
Status: tested development followup; not complete campaign-task acceptance.

The [author report](E-03-native-proposed-multiselector.md) extends the
[reviewed MODEL Claim integration](E-03-native-claim-integration.md). Root
preserves both ledger entries in the only merge conflict. The Hub implementation
matches reviewed faf exactly; the sole production change is a module heading.

## Requirement delta

| Requirement | Implemented / tested | Partial / blocked / not run |
| --- | --- | --- |
| E-03 distinct selectors and canonical provenance | Two genuinely disjoint signed selectors of the original synthetic MCAP produce exactly two canonical DERIVED_FROM Edges; exact retry retains their IDs. All seven new actual PG cases pass in the integration. | One MCAP remains one evidence root; no independent model or scene qualification. |
| E-03 protected-source budget and rollback | Independent 45,612-byte exact budget passes; 45,611 denies. Missing/tampered extra originals and denied extra protected reads refuse without Object/Segment orphans. Author mutation probes remain retained REDs. | Whole-owner cold replay and actual process restart are separate requirements, not proved here. |
| C-02 compatibility and foundations | Ten original source files and baseline manifest, 288 protected contract/source files and canonical statuses remain exact. Generator adds four followup files, for 286 consumer identities. | No protocol release, Homewalk/Swift adoption or consumer-lock advancement. |
| Shared checks | 109 Python tests, all seven newly registered actual PG cases, formatting, lint and docs pass. Shared matrix registers 215 cases; projection guard registration remains 34. | Registration is not execution of all 215/34. Clean combined full test and explicit persistence remain NOT_RUN for this newer implementation. |
| E-04/E-05/E-06/E-07/E-08 acceptance | This closes the previous independent review's extra-selector evidence gap. | Correction/reversal, qualified source-bound validators and positive RC projection, complete import and freshness-aware compilation are not supplied by this slice. No task status advances. |

## Exact evidence

All archives below were independently extracted and compared byte-for-byte.
Original archives and historical failures are unchanged.

| Archive under `docs/campaigns/persistent-memory/evidence/` | Bytes | SHA-256 | Inventory |
| --- | ---: | --- | --- |
| [native-multiselector-faf0cc9-development.tar.gz](../campaigns/persistent-memory/evidence/native-multiselector-faf0cc9-development.tar.gz) | 691281 | `a0ba9e7f0b59456771f2d999ceeb4a6abd5c33a55f24207a6d5d76c07d633104` | 177 members; 52 author receipts; 12 exact changed source identities |
| [faf0cc9-independent-reviews.tar.gz](../campaigns/persistent-memory/evidence/faf0cc9-independent-reviews.tar.gz) | 24226 | `790fce1a7ee19f68fcb7b416367fc2671855f7008ac9fe7fac2d09596756e2b8` | 25 files; both independent reports and original review checks |
| [multiselector-integration-59ff8a9-development.tar.gz](../campaigns/persistent-memory/evidence/multiselector-integration-59ff8a9-development.tar.gz) | 155168 | `892e98f2448dfa797af37d57ae5744488dd50577a68557cd398acd8a93933186` | 49 members; 13 receipts31–43; source diff and identities |

| Receipt | Exit | Output bytes | SHA-256 |
| --- | ---: | ---: | --- |
| 31-latch-publication-docs.json | 0 | 6713 | `01fcd68eefa943efd938fc554e7a6ea6d51849d7fa465bed2616cd3a3d31a217` |
| 32-latch-publication-format.json | 0 | 1406 | `15ce9f50cb2e43e0ed6c7def21f70c07f5a87cf14a07d93f61fade5796d55911` |
| 33-multiselector-archive.json | 1 | 18 | `3443826eec663e8cce2d1e5d815baa5e569a1bf91518401997381b69335e77a2` |
| 34-multiselector-archive.json | 0 | 565 | `37c10810c12a53375800e42346c9c7b5c2d1f18034c970e163888020c598ff46` |
| 35-fixed-identity-version.json | 0 | 1807 | `18af52752aad55145239dbb08dd2a8f9f449ffce2a894f0183a17900ea013f55` |
| 36-multiselector-manifest.json | 0 | 43 | `fa5bfb5352bbaba505b67cfc1a293be49382305d2c63d8085ca81809a7df55df` |
| 37-multiselector-python.json | 0 | 18425 | `2ca19c026cd93022c2c69de2c840819beca156f162ca34e809f6f6e980eaab7b` |
| 38-multiselector-format.json | 0 | 1533 | `d6e4ebc95393333e06fc170ac645ad1e606d4e3ab1a8f4df2a80bd6c83571042` |
| 39-multiselector-lint.json | 0 | 21347 | `eea1d9e994eab4337c676b99d11c77d453e7338568ccc5b493fa8b89f4bdc575` |
| 40-multiselector-docs.json | 0 | 6768 | `3bf4ae26cd22aebb6f50a311fe6d6d2c48a57920bb871ec44f05ed9830230060` |
| 41-multiselector-postgres.json | 0 | 8519 | `0c398c27368aa77a57773cf0193ffd1e7cb69d627c3f9e7a10f1028e9dd27e48` |
| 42-multiselector-reviews.json | 0 | 318 | `0e26c5c6b809e4dcd8ff7bd2d9497f9adda8964dc0d5cd76f9a44da8cd77b8ae` |
| 43-multiselector-preservation.json | 0 | 391 | `951a36b4d2b514167c106777f6e9df630450ebfffdadeee741ad2c90c6a159c6` |

Receipt33 is a verifier setup failure: its allowlist omitted two original
baseline-review files. The failed parser is retained;34 verifies every original
without changing the archive. Receipt35 independently passes all11 existing
version-contract tests with the actual clean8ae identity overrides, including
the dirty/spoof identity fixtures; this is not full-gate acceleration proof.
Receipts36–42 identify the staged merged source and preserve their exact dirty
diffs. Receipt43 verifies the clean committed59ff source, seven named one-pass
PG results, protected files and all286 generated identities. None is presented
as a clean combined full-test/persistence pass.

The separate fixed2fe full gate subsequently failed two existing
process-runtime cancellation tests waiting for lifecycle cursor1. That failure
is not erased by these narrow passes and does not test the newer Claim/latch
integration. Main and the Homewalk consumer lock remain at their prior verified
state pending correction, review and successful fixed integrated gates.

Homewalk/Swift/native client, device/model/scene qualification, physical
dispatch and cross-repository acceptance remain NOT_RUN. The public Engram
native/HUMAN admission executable tests do not constitute Homewalk execution.

## Independent review reports

The following two reports are preserved verbatim. Their review-time evidence
gaps remain historical statements; the seven root integration PG executions
above are additional evidence, not reviewer reruns.

## Standards

# Standards

No new documented-standard violations or substantiated baseline smells found in this bounded followup.

Reviewed `git diff 0226f9a4855c2b7b06267640556fc46969845dc8...faf0cc98751fa099d4064ded17723987a2339a3c` (12 files, sole commit `faf0cc9 test(E-03): prove disjoint native Claim selector budgets and rollback`). Diff SHA-256: `6f66fc0a38903eb50efc7894f606bc30bce4a917a48e74890b6c4854a4a6aa22`. Author checkout `/tmp/engram-native-proposed-claims.4fnjIk` was clean at full `faf0cc98751fa099d4064ded17723987a2339a3c` before and after; no source, target, or original-evidence mutation occurred.

AGENTS.md delivery rules, CONTRIBUTING.md, the PR template, M2-002/M2-010/dependencies, relevant requirements/product invariants, original E-03/E-04/C-02 rows and acceptance sources, both task reports, proposed RFC, receiver profile and affected contracts were inspected. The bounded assignment satisfies AGENTS.md's dependency exception; no canonical status changes. DCO sign-off is present. Machine contracts, generated bindings, dependency files and original fixtures are unchanged. The only production hunk is the corrected `mapping/effects.rs:1` heading.

`proposed_claims/multiselector.rs` exercises canonical Claim/DERIVED_FROM readback, exact retry, independent extra-source opening, 45,612/45,611-byte boundaries, missing/tampered originals, and atomic denial rollback including Object/Segment inventories. Fixture provenance preserves one synthetic original MCAP root; no private evidence, model weights, qualification, Authority, physical effects or changed privacy/retention rules are introduced. Receiver documentation and the append-only ledger retain operational limitations.

Independent checks (exit 0): `PYTHONDONTWRITEBYTECODE=1 python3 -B tests/homewalk_demo/generate_native_proposed_multiselector.py` reproduced the exact vector; `PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover -s tests/homewalk_demo -p 'test_native_proposed*.py' -v` reported `Ran 9 tests in 0.003s` / `OK`. Original outputs: `checks.log`, SHA-256 `208650de1d2e1c8a08f876c2473a575a342ce606a220c8df9afd5b3261f722fd`. Identity/DCO/production-diff output: `identity.log`, SHA-256 `b1ba30fd9276fe119558f3a59c4a6c98f371f73924745adef2f8c4d44f5b0c9b`.

Verified fixture SHA-256 `f538b2666baa8a5e3d4a544ec512b7c1129475dda80f1b49926ca9b59dad17aa` and archive SHA-256 `a0ba9e7f0b59456771f2d999ceeb4a6abd5c33a55f24207a6d5d76c07d633104`. Inspected author PostgreSQL receipts 15/17/25/28/31/51, including genuine failed sensitivity probes and clean exact-budget PASS; these are author execution, not my reruns.

Declared integration evidence gap, not a hidden green: AGENTS.md requires narrow checks plus `just fmt`, `just lint`, `just test`; report lines 95–98 leave shared PostgreSQL registration, clean integrated `just test` and persistence coordinator-owned. I did not rerun PostgreSQL or full gates. Preserve those requirements and separate restart/reversal/qualification acceptance. This review is not full-gate or Homewalk acceptance.

## Spec

# Independent Spec review: native MODEL multi-selector followup

Scope: `0226f9a4855c2b7b06267640556fc46969845dc8...faf0cc98751fa099d4064ded17723987a2339a3c`, one commit, twelve files. Read-only review; separate from Standards.

**No bounded Spec blockers found.**

(a) Missing/partial requirements: none newly misrepresented. The added public PostgreSQL tests exercise two genuinely distinct signed selectors, extra protected reads, the independently calculated 45,612-byte budget, both canonical DERIVED_FROM IDs, exact retry and atomic refusal/rollback. This addresses the original review's extra-selector evidence gap. Canonical M2-002 requires “Claim insertion validates source event and entity references” (`Engram_Agent_Task_Graph_v1.0.yaml:1083`); the tests read back actual admitted MODEL provenance and canonical lineage, not fixture-only receipts.

E-03 restart/interruption, E-04 reversal and positive E-05 qualification remain partial, accurately stated at `docs/task-reports/E-03-native-proposed-multiselector.md:31`. They are not defects in this assigned test-only slice. Original E-05 requires “keep model-only proposals out of accepted beliefs” and “Five outputs from one frame retain one evidence root” (`sources/DEMO_TASKS.jsonl:16`); this change neither adds qualification nor represents its same-MCAP selectors as independent roots.

(b) Unrequested behavior: none found. Production changes only correct a module heading. Original migrations, generated contracts, canonical task statuses and existing fixture bytes remain unchanged. Fixture extensions preserve old defaults.

(c) Implemented-looking errors: none found. The report distinguishes temporary mutation-probe REDs from baseline defects, development checks from clean fixed checks, and local compatibility from Homewalk acceptance. This matches C-02's “Source merged is not acceptance” (`sources/DEMO_TASKS.jsonl:3`).

Independent checks: four Python vector tests and read-only regeneration PASS; protected-source comparison PASS; all 177 archived originals, 52 exact log receipts and 12 changed source hashes verified. Inspected actual PostgreSQL outputs, including the clean fixed exact-budget PASS; did not rerun PostgreSQL, formatting, lint, the full gate or persistence. These remain separate coordinator evidence. Two corrected review-audit harness mistakes are retained, not product findings.

Exact diff, commands, clean before/after identities, outputs, hashes and NOT_RUN inventory accompany this report in this directory.

Summary: Standards zero new violations or substantiated smells; Spec zero bounded blockers. Full integrated gates and the remaining campaign acceptance requirements are still open.

