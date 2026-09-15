# E-05 explicit 2271d48 app source

Status: bounded profile/material implementation complete at tested source
`995fc2fa48cf0e65a46e8a96f180b9b077683eba`; focused checks, root fmt/lint/full test,
clean SDK qualification and both fixed-pin reviews pass. Positive configured original
producer import remains blocked by the current-controller/history binding
described below. Candidate-free HUMAN semantics and joint LOOP-A/B remain NOT_RUN.

Runtime base: `da006a3be19dbc1526025a815d3a6d9d4aacd8ea` (corrected PR230).
Review base includes its final evidence-only commit
`84759990abd475f22032e71181b9e6907c1fe12d`.
The user assigned this integration objective independently of campaign task
scheduling; E-05/E-04/C-03 acceptance boundaries remain unchanged.

## Resulting interface

The original producer is `2271d4846bd3dd2ddcad544d68ef7118fefadfe2`, publication
`4a8a6596fa4e9e11d238d3d0c3646a6e484a05e7`. Its independent native preparer is
`de3b9a40866f98687466497bde33c6a9cd3e7bf3`; those are different provenance roles.
The new one-entry source registry uses the existing generated
`HomewalkSourceVerification` message with outer schema
`homewalk-source-verification-2271d48-v1`, payload version
`engram.homewalk-source-verification/v4`, native profile
`homewalk-2271d48-app-verification/v1` and native NOT_CONFIGURED (1).
`POST /v1/homewalk/source-verifications/2271d48` reuses transport
`engram.homewalk-app-source-admission/v1`, exact BRIDGE signing, private capability,
body limits, typed failures and canonical retention. Each app store has one
registry; mounting the wrong app store refuses before reading the body.

Receiving/v4 requires four explicit flags. The new
`app_2271d48_source_verification` selects the new route; prior flags retain their
meanings. Installation/v4 and current authority/v4 pin the full producer revision.
Older receiving profiles cannot install v4. Consent source/command wrappers v3
select only authority/v4, while journal signatures, operations and receipts stay
v1. Existing fceb, aa9 and 8f contracts, native authentication and enrollment
identities remain unchanged; Inspector startup remains read-only.

Rust and Python have explicit new assertion and source-import correlation
decoders. Source command/receipt v1 and all eight fields/hash domains are unchanged.
Authenticated retained outer registration selects the 2271 material composer,
without fallback. The three-work permit covers complete app material work and
survives cancellation. Existing final source, installation, consent and catalog
checks remain required. The previous corpus enrollment behavior is not broadened.

The core material helper shares unsigned document/archive/tree/manifest/access
checks while selecting independently pinned manifest inputs. The Hub shares full
inventory, attachment/index, acquisition, original MCAP/header/RGB, historical
context, terminal and checkpoint composition with a fixed expected projector
revision. Callers cannot supply an arbitrary expected revision through its public
interface. The new original publication passes; its assertion relabeled as 8f
passes the lower manifest/material layer but fails full composition with exact
InvalidDocument. All previous resealed contradictions remain rejected.

## Original bytes and provenance

`fixtures/app-source-2271d48/provenance.json` records ten unchanged original
documents, an Engram wrapper preserving original consent record values and a
separately synthetic pure-interface assertion. The ten originals plus those two
auxiliary inputs total 2,640,971 bytes. Archive SHA is
`c2d677609551a4a11c170dfa3a7c266b4968acb29434f156541735633d682c7f`, manifest
`be55403de78783d2f6636db7802eec97819093645d25026b85357800347320a0`, and original
MCAP `9b1679089fe7cb4545c8f4fed5b9482151d6ecbe9cd3de4ebaef671c552a6363`.
The pure assertion has no admitted source authority or corresponding retained
artifact blobs for its synthetic ArtifactVersion hashes. A configured test must
author a separate signed assertion referencing actual installed artifact bytes.

All five manifest input files and five consent source files are byte-identical
at the audited producer pins. New provenance documents explicitly record 2271.
Complete byte/source research is retained at
`/tmp/engram-2271d48-app-profile-delta-research-20260913.md`; original cache is
`/tmp/engram-2271d48-audit-0x2k7o9s`. The record is explicitly SYNTHETIC: new
scenario/time/session were declared by the producer, not edited by Engram.
Both original uncertainties remain uint64 MAX; identity/world validity remain
unresolved/unspecified. The old declared catalog 0da8 versus generated d015
discrepancy is preserved, not called equivalent. Later 0141327 is not accepted by
this profile. No image points become geometry or synthetic records physical proof.

Original retention is authorized by
`docs/campaigns/persistent-memory/APPROVALS.md`; no new authorship or redistribution
license is inferred. Narrow formatter exclusions protect the original JSON and
corpus wrapper. The provenance test checks all twelve exact inputs for both app
publications. No native implementation source or new dependency is vendored.

## Observed focused checks

Logs use prefix `/tmp/engram-current-app-source-profile-`.

| Public seam | Observed result |
| --- | --- |
| Python assertion | Missing decoder RED; four tests PASS, `python-red.log`, `python-green.log` |
| Rust assertion/registry | Missing decoder/registry RED; six tests PASS, `rust-red.log`, `rust-green.log`, `registration-red.log`, `registration-green.log` |
| Complete original material | Missing composer RED; five tests PASS 17.82 s, `composition-red.log`, `composition-green.log`; includes previous original and fifteen resealed contradictions |
| Native installation/current authority | Missing constructors RED; three tests PASS 0.01 s, `installation-red.log`, `installation-green.log`; exact mixed-profile and HMAC refusals |
| Source command correlation | Missing decoders RED; four Python and four Rust tests PASS, `correlation-python-red-2.log`, `correlation-python-green.log`, `correlation-rust-red.log`, `correlation-rust-green-2.log` |
| Exact signed source admission | Missing route/store RED; new and prior app real PostgreSQL cases PASS 0.37/0.38 s, `admission-red.log`, `admission-green-2.log` |
| Configured source import | Actual v4 process startup refusal RED 2.01 s; new and prior app missing-original/restart/revocation cases PASS, `startup-red.log`, `startup-green.log` |
| Configured source route | New and prior explicit route/cold duplicate/closed startup cases PASS, `startup-route-green.log` |
| Configuration schemas/provenance | Missing v4 schema RED; five tests PASS 0.032 s, `config-red.log`, `config-green.log` |
| Consent operator | Actual INVALID_CONFIGURATION RED 0.87 s; new and prior app public processes PASS 8.79/8.76 s, `consent-operator-red.log`, `consent-operator-green.log` |
| Operator schema | Missing wrapper schema RED; four tests PASS 0.070 s, `consent-schema-red.log`, `consent-schema-green.log` |

Earlier failures are retained: Python launched outside frozen uv lacked protobuf
(`correlation-python-red.log`); rerunning in the frozen environment exposed the
actual missing decoder RED. A Rust test function-pointer inference error was
corrected (`correlation-rust-green.log`); the explicit decoder type passes.
The first admission GREEN attempt missed its public re-export and failed to
compile (`admission-green.log`); the corrected public route cases pass.

Frozen pnpm installation uses the existing `--ignore-scripts` policy (`pnpm.log`).
Fresh-checkout offline CI needs the checkout-local pinned mise binary as well as
the shared installed tool root. Its copied bytes were verified as
`d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`; no dependency
or build-policy change was made. Canonical comment generation passes (`proto.log`).
Draft baseline 18 retains descriptor
`88ee16ab623387e47bda1ad4b60a5f5919189a635d6dcae593412eac4b9874e5` and source
hash `d109f3432bd7a4582aad4f68bcbab41df90ebbc0577019b3d673dc78c2276a24`.
Generated bindings were regenerated, not edited by hand; no EMP release occurs.

## Remaining original-source acceptance

The untouched corpus retains native authority verification SHA
`4750635ab181f1b15fea4f168472f039f637d7fa727614d2b1d76a2a859730fa`
(producer's explicit SYNTHETIC verification preimage). Existing enrollment requires
each such hash to equal the authenticated canonical current delegation JSON hash;
manifest binding also requires a historical corpus that was a prior journal head.
A different current corpus alone cannot satisfy either original binding. The
receiver must add explicit authenticated historical/current separation, preserve
all original records/revocations, and require a separately delegated current grant.
This limitation is enforced; no original proof, time or withdrawal is rewritten.

The proposed bounded owner seam and source/spec evidence are in
`/tmp/engram-2271d48-configured-positive-seam-20260913.md`. Existing storage has
separate historical/current slots; the complete-history/no-reset consent rule
must remain. A positive configured original-source test, actual public current
provisioning handoff, original MCAP evidence access and cold restart follow that
implementation. Neither focused synthetic startup nor material verification
substitutes for that acceptance. Joint teaching/observation loops are not complete.

## Gate preparation

Root formatting passed (`fmt.log`) and the contract inventory regenerated to
564 files. The first root lint stopped at Clippy's generic more-than-three-bools
rule (`lint.log`); receiving/v4 canonically has four independent source opt-ins,
so the wire struct now carries the same narrow explained exception as the
existing internal receiving struct. The next Clippy run flagged a 129-line test
combining installation and authority checks (`clippy-2.log`); these independent
seams are now separate tests. Workspace all-target/all-feature Clippy passes
(`clippy-3.log`, 7.96 s). Four installation/authority tests pass 0.01 s in
`installation-final.log`. The new admission case also passes 0.59 s after adding
an incorrectly mounted old-store/new-route refusal before body polling
(`admission-final.log`). Root lint is rerun after final formatting; no global lint
policy was weakened.

The second root lint reached all-target Clippy and flagged the admission test at
103 lines (`lint-2.log`). Its two identical unsupported-profile assertions now
share a loop over the same old-ingest and other-app inputs; coverage is unchanged.
Formatting expanded that call, leaving 104 lines in `lint-3.log`; the independent
wrong-store assertion is now a named helper within the same PostgreSQL case.
Its focused Clippy rerun passes (`clippy-4.log`). Merging PR230's final evidence
produced one append-at-end conflict in the engineering ledger; both complete
entries are retained in base-then-new-profile order, with no implementation or
contract conflict. Root gates run on the resulting pinned integration tree.

Final root formatting (`merge-fmt.log`) and root lint (`lint-4.log`) pass with
exit 0. All five profile/schema/original-provenance tests pass after formatting
(`provenance-final.log`, 0.032 s). Full root testing and independent Standards/Spec
reviews follow the clean integration checkpoint; no source-profile acceptance is
inferred from these preliminary gates.

## Final source, review and package receipts

The clean integration checkpoint is
`995fc2fa48cf0e65a46e8a96f180b9b077683eba`, reviewed against final PR230 base
`84759990abd475f22032e71181b9e6907c1fe12d`. It preserves both complete append-only
ledger entries from the one documentation merge conflict. No implementation or
contract conflict occurred. All commits carry DCO sign-off.

Full `just test` exits 0 at line 75818 of
`/tmp/engram-current-app-source-profile-test-995fc2f.log`: six runtime-login cases,
398 standard site-ledger cases plus database restart (399 headers), 35 projection
cases, Python/Rust/TypeScript/C++ golden conformance and 256 property cases pass.
The final line is `Foundation test gate completed.` Root fmt and lint receipts
above apply to this exact source. No required root check was skipped; the explicitly
unfinished original-current-authority and joint semantic acceptance remain separate.

Standards: zero unresolved documented-standard findings, zero demonstrated defects
and zero reported heuristic smells in
`/tmp/engram-current-app-source-profile-standards-995fc2f.md`. Spec: zero unresolved
findings in `/tmp/engram-current-app-source-profile-spec-995fc2f.md`. The reviewers
read the committed source/contracts and observed logs independently; they did not
claim runtime execution. Their then-pending full gate is closed by the receipt above.

The clean source SDK is `/tmp/engram-current-app-source-sdk-995fc2f/dist/`:

| Artifact | Bytes | SHA-256 |
| --- | --- | --- |
| Wheel | 155689 | `5e5b81c0cfbf8dd7910c559736a008030968f10b042eaec29c1eefc8eaa06a93` |
| Source distribution | 117642 | `9502831f078ae9e4dc8a26dc01a204229de011958ce71c7504eb90cd73fea4db` |
| Source provenance | 12806 | `a560069d04c47a9f40486321221f7a4576dbd8733a1eff6bdae5be9316d2a561` |

`source_dirty:false` binds the runtime checkpoint above. Build passes in
`/tmp/engram-current-app-source-package-build-995fc2f.log`; all three offline
installed-package qualification tests pass in 2.124 seconds in
`/tmp/engram-current-app-source-package-qualification-995fc2f.log`. Distribution
version remains `0.1.0.dev0`, so consumers pin exact source and bytes. Publication
is draft PR231, stacked on PR230; neither is merged to main. Later authority and
0141327 profiles require their own tested handoffs. LOOP-A and LOOP-B remain NOT_RUN.
