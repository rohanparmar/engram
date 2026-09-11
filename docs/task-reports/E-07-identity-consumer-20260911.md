# E-07 identity consumer — 2026-09-11

Status: scoped implementation, independent implementation reviews, full lint/test
and explicit persistence complete on clean `add36b58e8724b89529fecbf22886c8d40561b48`.
Documentation/evidence delivery review and merge remain pending. Historical
checkpoints below retain their original pending statements; the terminal section
supersedes them. Base: `3a9ab62c980054d65874d3bc42c70512cc35daea`.
Branch: `task/E-07-identity-alternatives-consumer-20260911`.

## Objective and requirements

The user assigned a bounded Engram implementation: consume existing current
native identity explanations through Inspector and its Entities UI, with explicit
local startup. This is not completion of the PROPOSED campaign E-07 or a change
to its dependency/scheduling rules. [E-07](../campaigns/persistent-memory/sources/DEMO_TASKS.jsonl)
requires server-scoped current/history/diff/explanation queries and denial of
cross-tenant, revoked and unsupported-purpose memory. Integrated
[IP-M02](../planning/2026-09-10-integrated-product/PRODUCT_SPEC.md) requires canonical
identity alternatives, reviewed mappings and compensating reversal; lookalikes
must remain ambiguous when warranted. IP-M06/IP-M07 and the integrated acceptance
matrix retain broader explanation and revocation obligations.

The API/startup contract at
`specs/homewalk-demo/v1/native-identity-explanation.md` documents the exact draft representation. Import scope is deliberate: the
existing owner does not establish an arbitrary requested Entity/import join.
Current mapping fields come only from retained current proof. Unresolved,
rejected, unavailable and no-longer-current results cannot become positive
canonical observations. Current checks use trusted database time, independent of
historical world selectors and optional measurement configuration.

## Implementation boundaries

The existing MemoryRead owner supplies the response and retains final source and
consent authorization. HTTP authentication precedes semantic parsing/body polling;
request and response budgets refuse whole responses. Startup composes an existing
pinned native owner with a separately installed MemoryRead subject/secret and does
not issue authority. The UI presents the selected import's candidate states
without inventing an Entity association. Import/Review semantics, canonical
writes, policy decisions and the closed receiving descriptor remain unchanged.
No Homewalk implementation, real producer capture, protocol release, positive
Belief or native-platform approval is claimed.

## Current evidence and limits

External receipts and per-run source identities are under
`/tmp/engram-consumer-identity-validation-20260911`. Full pre-reconciliation report
bytes are preserved there as `report-before-terminal-reconciliation.md`. This
report distinguishes actual semantic failures from missing-interface compile
failures and narrow tests from final clean-source gates.

Original history:01 actual consuming HTTP RED;05 current-mapping PG1PASS;
06 partial-startup RED followed by08 binary1PASS;09 HTTP transport4PASS.
UI01 missing-export RED→UI02 14PASS, UI03 bounds RED→UI04/UI05 16PASS, and
UI06 retained-review RED→UI07 16PASS are retained. Receipt filenames08/09
containing `red` are historical runner labels; their terminal exit codes were0.
The unresolved consuming RED11 is retained. These inputs are synthetic retained
canonical fixtures, not real Homewalk capture evidence.

Root OpenAPI observations preserve three cycles: absent route RED→5valid/7invalid;
U+0085 control acceptance RED→5valid/8invalid; unavailable retained review link
acceptance RED→5valid/9invalid. Existing sync/append schema checks also passed.
`root-openapi-contract.json` is an explicit summary of direct tool observations,
not a raw subprocess log. Exact schema reference:
`api/openapi.yaml#/components/schemas/NativeIdentityExplanation`. Generic examples
do not prove current authorization, cross-field equality or UTF-8/serialized-byte
budgets; those remain consumer runtime invariants.

## Terminal receipts14–24

All commands, environments and before/after source maps are in the named JSON
receipts. Below log hashes were independently compared with retained bytes.

| Receipt | Observed result and scope | Log SHA256 |
| --- | --- | --- |
| `14-native-consumer-postgres.json` | FAIL: six identity cases and existing Hub restart case passed; configured Inspector startup returned503. | `a6af5c4a643ab0c2481b8684c83c500b7d5b425bc6866361a19409be497bcb09` |
| `15-startup-diagnostic.json` | FAIL diagnostic: configured startup Database error; missing attached catalog identified. | `11508c6dfdaf2dfb2a6121994a13eb18dc67532dad54b4a6de9eb01efe28317d` |
| `16-readonly-interface-red.json` | Interface RED E0599: keyless read-only constructor absent; no semantic test execution. | `6c25b93da5687461e624de367fa9dfd22b364253792cb7839ad0f4a66b8135fa` |
| `17-catalog-interface-red.json` | Interface RED E0432: existing-only catalog helper absent; no semantic test execution. | `fc7ae17d6531ec8bce24d189de01f3ec31d4ab6d2bbce0495effa6a9112ab06e` |
| `18-catalog-index-red.json` | Semantic RED: index-before-DB refusal failed;3 other constructor checks passed. | `a4b979b0556bb9b381ac120c6cfdecf511ca4e75cac7c37f839c1cadddecde2c` |
| `19-fmt.json` | just fmt PASS; formatting changed source, not source-unchanged proof. | `83ee65ec6400270d4b16c10cbf11987c9ae7cf47801e016e0808ead81d4318be` |
| `20-catalog-green.json` | PASS4 catalog constructor/index refusal checks. | `8b561591df3341d58987b997dd555e5ac144f3ea77b592127041e5f8349f4229` |
| `21-catalog-policy-green.json` | PASS2 policy and pinned-digest source checks. | `e24f099c12cf5cd178fb2e7b9d8ee7c81941ae5ae90531a5ac60f16daf19dd16` |
| `22-readonly-startup-green.json` | PASS3 scoped PG cases: read-only mutation refusal, configured startup/current HTTP, existing Hub restart. | `f793a5ac1fe81eebb2edf9c2506d0ba99b2300478f02a332516b5b8275c5dbe3` |
| `23-startup-binary-green.json` | PASS1 binary partial-configuration refusal. | `3ae6a0e80ad2f913e349177fb15826f66287d54257bb2c9b532d344256a1a99a` |
| `24-ui-contract-green.json` | PASS16 Node UI contract tests; no browser claim. | `b50c30444cce26a050cf8c00b97a62f9cd84960f1c5202778756d7be0a6e1d9c` |

Receipt22 ran the real writer-control/keyless-owner mutation test, configured
loader consumer and existing Hub restart through `tests/site-ledger/postgres.sh`
(43.212053 seconds, unchanged recorded source). Its startup fixture confirms the
app login lacks Event-binding INSERT before constructing/reading, checks exact
no-write inventories, and exercises pinned-content mismatch/absent catalog data.
Receipt14's current, hidden-declaration, reversal, unresolved, rejected and
lookalike checks passed before its distinct startup failure. Receipt20/21 used
locked Hub tests;23 used the Inspector binary integration target;24 used pinned
Node through mise. These are scoped checkpoints, not the full suite.

## Current implementation and review corrections

The separate pinned `engram.local-native-identity-reader/v1` descriptor installs
existing signer validity/model/privacy dependencies without a private signing key.
Its existing-only catalog binds manifest digest to original content and refuses
indexing/reference repair. The original catalog review found a hidden binding
INSERT; corrected source selects a read-only store, refuses publication and
requires an exact pre-existing binding in a READ ONLY transaction. Signed writer
behavior and original receiving JSON remain unchanged. Native read-only mode is
monotonic and guards import/human-teaching entrypoints before mutations.

`review_hypothesis_id` is now populated only after owner validation of the exact
retained mapping with normalized evidence. It can retain non-current review
navigation, but unavailable fallbacks stay null. CURRENT matches the current
hypothesis; non-current Entity/current-hypothesis fields stay null. The UI uses
separately authorized navigation without a post-read alternatives query.

Targeted early reviews and corrections are in the shared coordination scratchpad.
They are not final two-axis acceptance. This report's author also wrote transport
negative tests; report authorship is disclosed rather than called independent.

## Pending delivery and acceptance

A newly identified non-UTF-8 partial opt-in issue is being hardened with an actual
binary regression; receipt23 predates that change. Final candidate formatting,
canonical manifest regeneration/verification, full lint/test and applicable
persistence gates, final independent reviews, durable evidence archive, ledger
and DCO delivery remain pending. No final commit or merge is asserted.

`browser-availability.txt` records playwright-cli unavailable (exit127), CUA no
browser, and temporary static-server shutdown. Node contract tests do not prove
browser rendering/navigation. Full E07 world/history/diff, age/evidence opening,
independent-root/uncertainty representation and real teach/import/restart device
acceptance remain open. No qualification, policy, model, protocol-release or
real-site approval is inferred from these focused results.

## Startup encoding review correction

Standards review found that a present non-UTF-8 native environment value could
be treated as absent by the production environment adapter. Receipt
`25-nonutf8-startup-red` reproduced an actual executable starting its listener
instead of refusing partial configuration (1 failed, exit 101, 6.504 seconds).
The owned subprocess was killed and reaped by the bounded regression test. Its
log SHA256 is `ab4a5527874c22295b50cd5877f63b72f626a0a7b9ceaf036f786fdcfd38a9f3`.
Only the task report and contract document changed during that run; Rust inputs
were unchanged. This is not an entirely frozen-worktree receipt.

The environment adapter now distinguishes absent from present invalid values.
Receipt `26-nonutf8-startup-green`, `./scripts/mise.sh exec -- cargo test --locked
-p engram-inspector-api --test native_identity_startup`, passed both executable
tests in 3.706 seconds with source unchanged. Log SHA256:
`e7e83f5ae7123e17cfd2882194aaa5b41435059d16b42c48fc5a6c42be19430e`.
The regression supplies complete scoped Inspector configuration so an earlier
missing-capability check cannot mask the failure. Final gates remain pending.

## Compatibility, rollback and provenance

This adds a draft import-scoped HTTP read and an opt-in local reader descriptor.
Existing EMP/protobuf formats, generated clients, database schemas/migrations,
receiving descriptor and default unconfigured Inspector behavior remain unchanged.
The new JSON representation is closed and bounded; there is no protocol release
or version negotiation change. The canonical Homewalk manifest is regenerated
with `python3 tests/homewalk_demo/generate_manifest.py --write`.

Rollback disables the four native reader opt-in variables together and restarts
Inspector, or deploys the preceding binary/configuration together. This removes
the new read endpoint capability without deleting retained imports, evidence or
review receipts. No physical dispatch, canonical mutation, new consent/retention
policy, signing key or model promotion is introduced. Current authorization and
source checks remain authoritative at read time.

Implementation and tests are original changes in this repository under its
existing Apache-2.0 license. No external source code, dependencies, model weights,
prompts, capture data or new third-party redistribution terms are introduced.
Tests reuse repository-owned synthetic fixtures and existing pinned toolchains;
fixture extraction preserves the original generators/source history. Generated
manifest digests identify the exact participating files. Existing dependency
licenses/notices are unchanged; this does not qualify real Homewalk media or
resolve the separate MinIO security findings.

## Final review and gate checkpoint

Independent fixed-commit reviews at `9629bb8` found zero bounded Spec defects.
Standards identified the missing impact/provenance/rollback account supplied
above and a nonblocking typed-versus-raw registrar parsing heuristic. The latter
is retained: the existing closed registrar decoder validates the same exact
pinned bytes before a scope-only comparison; no second authority is created.
Complete review texts remain in the working evidence directory pending archive.

Receipt28 strict documentation lint failed on a link outside MkDocs' document
root; signed documentation-only `37e5173` replaced it with the repository path.
Receipt29 progressed to Rust lint and reported five local diagnostics. The
correction simplifies transaction construction, names the digest map distinctly,
names the retained claims before recording them, removes a redundant closure,
and preserves canonical MCAP limit names with an explicitly reasoned local
style allowance. No test or security rule is disabled. Final gates remain pending.

Receipt31 retained one Rust function-length diagnostic (101/100). Final
correction preserves the original writer transaction constructor and uses a
local, reasoned length allowance to keep exact binding verification/publication
in one transaction. Reader transactions remain explicitly READ ONLY. This also
preserves the writer connection's transaction-mode defaults exactly.

Receipt33 reached all-target test lint and found two oversized fixture futures.
Those test calls are now boxed. Direct Rust lint receipts34/35 exposed remaining
Inspector import/unit-pattern/closure and test import-placement/length
diagnostics, corrected without changing assertions. The single ordered startup
scenario has a reasoned test-length allowance. Receipt36, `./scripts/mise.sh
exec -- cargo clippy --workspace --all-targets --locked -- -D warnings`, passed
in 30.269 seconds on unchanged source; log SHA256
`4541735ded26504371e00e40e586d8e68f88e83af2e6c994c43a033cf23fbcfc`.
Full repository lint/test and persistence still require terminal receipts.

## Terminal validation and retained evidence

Final lint38, full-test43 and persistence44 receipts identify clean implementation commit
`add36b58e8724b89529fecbf22886c8d40561b48`, with unchanged before/after source.
Precommit receipt37 `./scripts/mise.sh exec -- just fmt` passed in 3.188 seconds
on dirty `82173561a717fe19b15ff90d785aeca82fe41d6d`;
formatting and regenerated manifest were committed in that implementation head.
Receipt38 `./scripts/mise.sh exec -- just lint` passed in 52.308 seconds.
Receipt43 `env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec -- just test`
passed in 2242.721 seconds, ending with `Foundation test gate completed.`
Receipt44 `env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec -- just memory-demo-persistence-test`
passed all seven tests with zero skips in 88.564 runner seconds.

Log SHA256, respectively for lint, full tests and persistence:

- `4713ad9621bcc103725ccab4ad65ab5e99d0232e406c68512763eea6bfaefe11`
- `d5eb45a53ca767e03da74682a0923f94dd89ac3b8b8abf87a5f54089af50c801`
- `004a61ec6459969131f6a374948d49a922062dc806be3a19f9695dcee0702068`

Receipt39 failed because an inherited focused database image override was
correctly rejected by security self-tests. Receipt40 failed because isolated CI
fixtures needed the pinned mise executable in this checkout's ignored cache.
Receipt41 copied and verified that pinned executable; receipt42 passed all four
isolated CI fixtures. Receipt43 used the default database image and completed
naturally, including a slow C++ dependency download, without restart or waiver.

The full log contains 502 ignored Rust test lines and 378 explicit database case
markers. These are observations, not evidence that every ignored case ran.
`working/43-test-observations.json` retains exact lines/reasons. The default Python
persistence skip is covered separately by receipt44. External pinned native
source and official Rerun 0.36.0 binary qualification remain unavailable.
Platform metadata and CMake configuration skips are distinct from failed tests.
Four language conformance runners passed. Property smoke passed 256 histories,
1024 arrival replays and three regression fixtures. UI Node tests are not browser
interaction: browser execution was unavailable. Real Homewalk captures, devices,
model qualification, physical dispatch and MinIO security acceptance remain open.

The [archive](../campaigns/persistent-memory/evidence/engram-native-identity-consumer-validation-20260911.tar.gz)
and [member manifest](../campaigns/persistent-memory/evidence/engram-native-identity-consumer-validation-20260911.manifest.json)
retain original failures, terminal logs, source receipts, complete independent
Standards/Spec reviews through the implementation head, conformance/property
outputs, and the verified implementation Git bundle (requires the stated base).

Archive SHA256: `843b2ef589be8c1d41e491cf91b37e03b2815f05efb5905b91f27dd62ad1c0f8`. Every one of its 327 members
was read back against its byte count and SHA256 before repository inclusion.
44 historical path/digest pairs lack exact retained bodies;
`final/historical-reconstruction.json` identifies them. Final committed code is
reconstructible; historical hash-only gaps are not claimed otherwise. The bounded
credential-pattern scan found no matches and is not a universal secret detector.
This successor changes only documentation and evidence, so prior runtime results
apply by implementation-source equivalence; final documentation checks are separate.


Delivery documentation check: receipt45 `./scripts/mise.sh exec -- just docs-check`
passed in 3.016 seconds with source unchanged, including the strict documentation
build and broken-link rejection checks. Log SHA256:
`903989b889fd0b1440ef30509de92c15b61cc6ce9e5619bce8f561587782fa01`.
An initial invocation without the existing runner environment refused untrusted
mise configuration before checks ran; the recorded invocation used the established
pinned tool environment. This receipt postdates the archived runtime evidence.


## Delivery review closure

Standards: zero unresolved blockers; Spec: zero unresolved blockers. Both reviewers
identified the same receipt37 clean-head wording defect, now corrected. Original
findings and closure are preserved separately from the immutable runtime archive.

- [DELIVERY_SPEC_REVIEW.md](../campaigns/persistent-memory/evidence/identity-consumer-delivery_spec_review.md), SHA256 `dd8ff6dbf9a8d4f1424a2012d3daae4fb438906b56b2e6d2b9a56b68002244d6`.
- [DELIVERY_STANDARDS_REVIEW.md](../campaigns/persistent-memory/evidence/identity-consumer-delivery_standards_review.md), SHA256 `f6c9a6275fa7cf68e58071b4bb49ef9aaae17f9a3e7683464c4fbd546b7458bc`.
- [45-delivery-docs.json](../campaigns/persistent-memory/evidence/identity-consumer-45-delivery-docs.json), SHA256 `efb4326ec24e66850a8d36714c68a8c0eed76b490d1c1b3917edcb59d95c20a4`.
- [45-delivery-docs.log](../campaigns/persistent-memory/evidence/identity-consumer-45-delivery-docs.log), SHA256 `903989b889fd0b1440ef30509de92c15b61cc6ce9e5619bce8f561587782fa01`.
