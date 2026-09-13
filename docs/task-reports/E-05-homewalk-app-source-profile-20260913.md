# E-05 explicit app source profile

Status: app source composition and review corrections implemented; focused tests,
formatting, lint and the corrected full test pass. Standards and Spec reviews
are closed at corrected source da006a3. Configured current-producer acceptance
remains pending in the separately versioned profile/current-authority work.
Tested runtime source: `da006a3be19dbc1526025a815d3a6d9d4aacd8ea` (PR230).
Prior runtime base: `8e58ce425cf9b00d52f54d58284165383b7b067a` (PR229).
Review base includes its published terminal evidence:
`2ffcb947a4123b97858a97f04694caaaf0b7e02c` (fast-forwarded without changing I source).
The user assigned this bounded integration objective independently of campaign
scheduling. Both joint LOOP-A/LOOP-B remain NOT_RUN.

## Interface and scope

The additive source assertion uses the existing generated
`HomewalkSourceVerification` message with `engram.homewalk-source-verification/v3`,
`homewalk-8f16d1b-app-verification/v1`, and the distinct registered outer schema
`homewalk-source-verification-8f16d1b-v1`. The explicit route is
`POST /v1/homewalk/source-verifications/8f16d1b`, transport
`engram.homewalk-app-source-admission/v1`. It retains an authenticated BRIDGE
assertion under current policy; admission alone does not verify native material.

Native authentication is canonical NOT_CONFIGURED (1). Installed SignedExport,
the source Event signature and current consent are separate checks. The app
installation rejects HMAC material and requires its exact v3 descriptor and
source revision `8f16d1ba6fe126491ec7607e3101cafb6a4f423d`. Current consent requires
the separately installed authority/v3 and distinct exact enrollment identity.
The old fceb/aa9 decoders, registrations and HMAC behavior retain their contracts.

Receiving/v3 explicitly requires the human, aa9 and app booleans; native inputs
retain the full existing nested configuration. Older receiving versions cannot
install the app native profile or acquire its route. Inspector loading remains
read-only. App consent operator inputs use source/command wrappers v2 with
authority/v3; original signed journal commands and receipt contracts remain v1.
Existing v1 wrappers do not accept the new authority.

The source-only request and receipt remain `engram.homewalk-source-import/v1`.
Explicit Rust/Python app correlation decoders preserve exact document/member
closure and request hashes. The core app material check composes the original ten
documents, archive, manifest, tree and historical access checks. Complete app
inventory/MCAP correlation is composed by the Hub's public pure-material seam;
the lower-level core result alone must not be advertised as SOURCE_VERIFIED.

## Observed checks

The public-process and contract fixtures below are explicitly Engram-authored
synthetic inputs. Separate original Homewalk publication probes follow. Logs
retain failures as well as successful runs; no result is physical acceptance.

| Seam                               | Result and retained log                                                                                                                                                                                                                                                                                                                                                                     |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Python/Rust explicit assertion     | Missing decoder/registration RED; corrected unsigned mode PASS, one Python and four Rust tests; `/tmp/engram-app-source-profile-native-auth-red.log`, `/tmp/engram-app-source-profile-native-auth-green.log`                                                                                                                                                                                |
| Public HTTP source admission       | Missing route/store RED; actual PostgreSQL/HTTP PASS 0.32 s, exact bytes/retry/current policy; `/tmp/engram-app-source-profile-http-red.log`, `/tmp/engram-app-source-profile-http-green.log`                                                                                                                                                                                               |
| Installed native/current authority | Missing constructors RED; three tests PASS 0.01 s, exact profiles and HMAC refusal; `/tmp/engram-app-source-profile-installation-red.log`, `/tmp/engram-app-source-profile-installation-green.log`                                                                                                                                                                                          |
| Configured source process          | Receiving/v3 refused before implementation, RED 2.17 s; cold process/retry PASS 18.57 s; `/tmp/engram-app-source-profile-startup-red.log`, `/tmp/engram-app-source-profile-startup-green.log`                                                                                                                                                                                               |
| Closed startup schemas             | Missing v3 schema RED; two tests PASS 0.017 s; `/tmp/engram-app-source-profile-schemas-red.log`, `/tmp/engram-app-source-profile-schemas-green.log`                                                                                                                                                                                                                                         |
| Public consent command             | App wrapper INVALID_CONFIGURATION RED 4.11 s; app, aa9 and original cases PASS 11.18/9.30/28.13 s; `/tmp/engram-app-source-profile-consent-operator-red.log`, `/tmp/engram-app-source-profile-consent-operator-green.log`                                                                                                                                                                   |
| Closed operator schemas            | Missing v2 schema RED; three tests PASS 0.052 s; `/tmp/engram-app-source-profile-consent-schema-red.log`, `/tmp/engram-app-source-profile-consent-schema-green.log`                                                                                                                                                                                                                         |
| Source request correlation         | Missing public Rust/Python functions RED; four tests in each language PASS; `/tmp/engram-app-source-profile-correlation-python-red.log`, `/tmp/engram-app-source-profile-correlation-rust-red.log`, `/tmp/engram-app-source-profile-correlation-python-green.log`, `/tmp/engram-app-source-profile-correlation-rust-green.log`                                                              |
| Core native document material      | Missing app composer RED; twelve tests PASS 5.72 s; `/tmp/engram-app-source-profile-material-red.log`, `/tmp/engram-app-source-profile-material-green.log`                                                                                                                                                                                                                                  |
| Configured source import recheck   | Initial 403-versus-200 RED 28.64 s; missing-original EVIDENCE_PENDING across cold processes and revoked-before-I/O refusal PASS 55.77 s; `/tmp/engram-app-source-profile-source-recheck-red.log`, `/tmp/engram-app-source-profile-source-recheck-green.log`                                                                                                                                 |
| Original MCAP message visitor      | Missing public seam RED; nineteen adapter indexer tests PASS 0.02 s, compressed/original bytes, complete empty-channel definitions, corruption and limits; `/tmp/engram-app-source-profile-message-visitor-red.log`, `/tmp/engram-app-source-profile-message-visitor-green.log`                                                                                                             |
| Declared complete inventory        | Missing decoder RED, then scope/privacy/path/metadata and per-clock ceiling RED/GREEN cycles; seven tests PASS 0.06 s; `/tmp/engram-app-source-profile-inventory-red.log`, `inventory-consistency-red.log`, `inventory-native-shape-red-2.log`, `inventory-limits-red.log`, and `/tmp/engram-app-source-profile-inventory-seven-green.log` (all prefixed `/tmp/engram-app-source-profile-`) |

The core inventory decoder checks the closed native JSON contract and declared
correlations. It retains exact raw-byte SHA-256, required null diagnostics,
unsigned integer uncertainties, aliases, empty originals, all 15 topics, native
metadata, canonical identifier scope, and numeric clock segment order. Receiving
budgets cap inventory JSON at 1 MiB, original bytes at 64 MiB including aliases,
distinct original hashes at 128, and clock segments at 1024 per clock. These
declared facts are not proof of archive membership, header/body consistency or
current authority; the Hub must compose them with the original-byte owners.

Root `just fmt` passed in `/tmp/engram-app-source-profile-fmt-1.log` before later
test additions. Initial root `just lint` stopped on those later unformatted test
additions (`/tmp/engram-app-source-profile-lint-1.log`, exit 1). Full `just test`
and both review axes have not run for this slice.

A second fmt pass completed, then the root lint's Rust step rejected a checked
conversion style (`/tmp/engram-app-source-profile-lint-2.log`, exit 101). The
conversion now uses `i64::try_from`; later header additions still require the
complete gates. The mechanically refreshed contract inventory had 513 files at
that checkpoint, before the subsequent header additions.

The first assertion test oracle mistakenly used authentication 2. Reading the
canonical enum and installed SignedExport binding exposed the mistake. The
corrected test first failed, then passed with NOT_CONFIGURED (1); earlier
`python-green`/`rust-green` logs do not establish unsigned app semantics.

## Source evidence and remaining delivery

Independent read-only research audited the exact 8f source and report
`7c126f826e36498607db55e1b00cc17fc6546321`, including all ten native originals,
archive/member hashes and the complete inventory/MCAP correlations. Archive SHA
is `dd072e70d9d0ab90618af406f9d69f21d51c837fed819c391df43acbcc0ea77d`.
The five manifest input hashes and five consent source hashes independently match
the older pinned files; new provenance inventories retain the explicit 8f pin.
Those audits are distinct from execution of Engram's new complete app verifier.

The current dirty source also executed a separate pure-material Rust probe over
the exact original ten documents and selected MCAP: PASS, authentication
NotConfigured, archive 1,717,447 bytes and selected original MCAP 1,463,185 bytes.
The exact archived inventory also passes the new declared-inventory decoder:
15 channels, 33 original paths, two clock segments, both RGB uncertainty values 18446744073709551615. Probe logs are
`/tmp/engram-app-source-profile-producer-material-probe.log` and
`/tmp/engram-app-source-profile-producer-inventory-probe.log`. Probe project/input
location is retained in `/tmp/engram-app-material-probe-path-20260913`; it uses
the current core path dependency and its own offline Cargo lock. The original
capture-consent records were composed into the existing corpus wrapper without
changing their values or historical times. Assertion reference identifiers are
explicitly synthetic for this pure interface call. Neither this probe nor the
declared decoder admits a source, establishes current consent, recomputes the
complete inventory against MCAP messages, or produces SOURCE_VERIFIED.

The original-header decoder also had a missing-public-function RED, then passed
the first four core tests together with all seven inventory tests
(`/tmp/engram-app-source-profile-header-red.log`,
`/tmp/engram-app-source-profile-header-green.log`,
`/tmp/engram-app-source-profile-header-corpus-green.log`). It checks original
TopicHeader and nested timestamp layouts, preserves signed ticks and optional
uncertainty presence, rejects duplicate singulars/unknown fields, and requires
byte-identical nested original timestamps. It accepts the native reader's field
ordering/nonminimal-varint behavior without rewriting signed source bytes.

The separate original-byte probe then indexed the complete original MCAP and
decoded both actual headers: RGB channel 13/sequence 1 with original media ticks
0/session ns 0, and health channel 8/sequence 1 with original device ticks
1/session ns 1. Both source and session uncertainties remain uint64 MAX. The
complete MCAP index retains all 15 channel definitions. Probe exit 0 is recorded
in `/tmp/engram-app-source-profile-producer-header-probe.log`. Header sequence and
session time match the original MCAP records. Remaining inventory/attachment
correlations, body validation, current authority and public SOURCE_VERIFIED are
not established by this probe.

Primary contracts: [inventory schema](https://github.com/rohanparmar/Homewalk/blob/8f16d1ba6fe126491ec7607e3101cafb6a4f423d/schemas/capture-source-inventory-v1.schema.json),
[package projection](https://github.com/rohanparmar/Homewalk/blob/8f16d1ba6fe126491ec7607e3101cafb6a4f423d/apps/ios-capture/HomeWalkCapture/Export/SessionPackageManifest.swift),
[original source closure](https://github.com/rohanparmar/Homewalk/blob/8f16d1ba6fe126491ec7607e3101cafb6a4f423d/apps/ios-capture/HomeWalkCapture/Export/SessionPackageSources.swift).
Research artifacts are `/tmp/engram-8f16d1b-source-profile-research-20260913.md`
and `/tmp/engram-app-source-inventory-seam-research-20260913.md`, supplemented by
`/tmp/engram-app-header-validation-research-20260913.md`. No redistribution
license for producer fixture/source bytes has been established. The supplied ten
original documents are retained under the existing explicit approval in
`docs/campaigns/persistent-memory/APPROVALS.md`; `fixtures/app-source-8f16d1b/provenance.json`
records each original and the two separately labeled auxiliary inputs. No native
implementation source is vendored. Unstated authorship/generation history and
license remain UNKNOWN; Engram checks and synthetic counterexamples are separate.

The later header audit corrects an earlier catalog description: the exact Swift
runtime and inventory schema declare catalog identifier
`0da8d72a5c5f51df9e2c502b0c57bb4fa0b1ff19db11bdfd1be5b16fb53d0202`, whereas the
generated catalog independently recomputes intrinsic digest
`d0157a049adf53dd46e0d422531637eb1cc2b3893124fc15d090b45800f3300c` (raw file SHA
`e4578cf8f5181c4c5dce9c761b79094323c152560bd144326437bb740ef768ca`). All 15 topic
mappings and descriptor bytes agree. The original historical catalog registration
recomputes to `631ee61911e0fb3cfeffecc87c75fe695e33f3cb6a54721d96ce31e69969d3ee`,
matching all channels. The decoder preserves the producer-declared identifier;
it does not assert regenerated-catalog equivalence or repair retained receipts.
This source-contract discrepancy and the probe limits were surfaced to Homewalk
in [coordination comment 5650086232](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5650086232).
A stronger catalog-equivalence claim requires the producer's authoritative
resolution/new pin, independently of ongoing inventory implementation.

The newer 510b23a teaching export has separately audited unchanged format inputs
and distinct implementation/build provenance. It is not relabeled as 8f or
claimed accepted. Its three selections reference later original RGB messages;
the first-frame extraction is not a substitute for their evidence.

The complete inventory must preserve one acquisition container, original clock
IDs and uint64 uncertainty, including unbounded values; no calibration, current
authority or independent evidence roots are invented. The explicit ceilings are
128 distinct original hashes and 64 MiB. Sustained capture support is unproven.
Current consent rechecks and source revocation remain mandatory around I/O.

Remaining delivery includes actual configured current-producer acceptance,
format/lint/full test, independent Standards/Spec reviews and immutable publication.
Candidate-free HUMAN OBJECT/PLACE identity and teaching, qualified observation/
history, and the Homewalk-owned fresh consumer journey remain separate unfinished
requirements of the active integration objective.

The composing original-material seam is `engram_hub::homewalk::app_source_material::verify_app_source_material`, shared by the native import owner and pure interoperability tests. It accepts the existing canonical native material inputs and explicit MCAP budgets; it performs no I/O and grants no current authority. Public configured-receiver tests remain required separately. The supplied original 8f documents are now retained under `fixtures/app-source-8f16d1b` with exact file identities and original/synthetic wrapper distinctions, under the existing supplied-original retention approval. No new authorship or license claim is made.

## Complete original-material composition

The Hub checks all original source attachments and sidecars, exact index closure,
embedded historical privacy/consent, acquisition and stop times, all 15 declared
MCAP channels including empty ones, every original common header and per-topic
payload cap, stream/clock diagnostics, raw RGB extraction, terminal receipt
preimages and all four checkpoint records/ranges against the original MCAP.
Non-RGB bodies remain opaque except the required depth/confidence dimensions;
this is not a port of every native topic-body validator. Capability and journal
scope preimages depend on unavailable original paths; only retained equality and
chain/range consistency are claimed. The source owner selects the parser from
the authenticated original registration, with no fallback, and retains its
current-source/installation/consent/evidence rechecks. Its three-work permit
survives cancellation of blocking app material or selected-evidence work.

Observed logs (all under `/tmp/engram-app-source-profile-`):

| Check                                 | Observed result                                                                                                                                                                                                     |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Generic original message header       | Missing seam RED; eight tests PASS, `message-header-green.log`                                                                                                                                                      |
| Raw dimensions/RGB                    | Missing dimension seam RED; nine tests PASS, `dimensions-green.log`; exact producer RGB probe PASS, `producer-rgb-probe.log`                                                                                        |
| Original Hub composition              | Alias-role and RGB-lineage guards initially rejected legitimate original bytes; corrected from pinned native source; `composition-lineage-fix.log`, one PASS                                                        |
| Acquisition/privacy/stop correlation  | Validly resealed contradictory device, privacy and close time each accepted before its guard (RED); original plus three counterexamples PASS, `lifecycle-green.log`                                                 |
| Native chunk accounting               | Missing public fact RED; all nineteen adapter cases PASS, `chunk-count-green.log`                                                                                                                                   |
| Original checkpoint chain             | Missing public seam RED; one compile failure corrected; original ranges, CRCs/head, corruption/budgets and rehashed sequence/range/scope/seal/transaction counterexamples PASS, `checkpoints-adversarial-green.log` |
| Journal composition                   | Original package plus three resealed counterexamples PASS, `journal-composition-green.log`                                                                                                                          |
| Primary/sidecar index metadata        | Resealed incorrect media type accepted (RED); original plus five counterexamples PASS, `index-metadata-green.log`                                                                                                   |
| Existing synthetic material generator | Default reproduction check PASS, `native-material-fixtures.log`                                                                                                                                                     |

`fmt-3.log` passed but formatting changed original JSON fixture bytes. The next
composition run correctly refused DocumentMismatch (`index-metadata-red.log`).
All twelve retained input files were restored from their exact checked bytes;
the corrected run passed the original and exposed the intended media-type RED
(`index-metadata-red-2.log`). A narrow `.prettierignore` and an exact provenance
test now preserve those bytes. The earlier two schema/annotation and one
boolean-conversion Clippy failures remain recorded in `clippy-composition-*.log`;
the latest complete gate results will be recorded below when terminal.

Canonical proto comments now identify the exact v3 app pairing. All generated
bindings were regenerated; append-only draft baseline 17 retains descriptor SHA
`88ee16ab623387e47bda1ad4b60a5f5919189a635d6dcae593412eac4b9874e5`, identical
to baseline 16, with new source hash
`d28cd25bc6d44785178aa7b7eb88292be2048120c98717233acf8b66834626e5`.
Shared startup/operator/client documents and the new app OpenAPI describe the
same explicit configuration, public calls and remaining semantic limitations.

Primary source closure findings are retained in
`/tmp/engram-app-control-source-closure-research-20260913.md` and
`/tmp/engram-app-final-closure-research-20260913.md`, with pinned source links.
Native consent records may require a separately ordered auxiliary corpus;
exact record values and multiplicity must match the originals. Missing old
consents referenced by retained revocations are refused, never filled in or
dropped. The original August grants remain expired; no original evidence is
retimed to satisfy current permission.

Homewalk reported an owned database cold restart on runtime `8e58ce4`/schema 42
and SDK `2e95f4a`, then began producing a new synthetic session with explicit
current time and session inputs. Engram acknowledged the reported result and
version boundary in [comment 5650654783](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5650654783).
Newer `2ad3698` and later source exports are not relabeled or accepted as 8f.
No current SOURCE_VERIFIED app run or joint loop success is claimed here.

Final pre-review `just fmt` PASS (`/tmp/engram-app-source-profile-fmt-4.log`)
and root `just lint` PASS (`/tmp/engram-app-source-profile-lint-3.log`, exit 0).
All three explicit-profile/provenance/schema tests pass after formatting
(`/tmp/engram-app-source-profile-provenance-green.log`, 0.015 s), proving that
the exact twelve retained input identities survived the final formatter.
Contract manifest regenerated and verified at 543 files. No new dependency
versions, migration or stable EMP release are introduced.

Final focused Rust tests pass: 17 core inventory/header/RGB/checkpoint cases
(`/tmp/engram-app-source-profile-core-final.log`) and two Hub cases covering the
original publication plus five resealed counterexamples
(`/tmp/engram-app-source-profile-hub-final.log`, 6.89 s). These exercise the final
composition including index closure, topic caps and historical record-set/hash
correlations. They do not substitute for current configured-receiver acceptance.

## Fixed-pin review corrections

Draft PR230 publishes `dbeb1dadcc590dc5c87eacdf8a40fb12a6230d96` against
`2ffcb947a4123b97858a97f04694caaaf0b7e02c`. Independent Standards review found
one P2 coverage gap for inventory-to-MCAP joins; Spec review found one P2
native-type defect in the backpressure receipt counts. Original reports are
`/tmp/engram-app-source-profile-standards-dbeb1da.md` and
`/tmp/engram-app-source-profile-spec-dbeb1da.md`. The root full test at that pin
continues in its unchanged checkout; corrections were made in the separate
`task/E-05-homewalk-app-source-review-20260913` worktree.

The public pure-material seam reproduced each count defect independently:
replacing native unsigned integer 4 with JSON string `"4"` preserved the receipt
preimage and was incorrectly accepted after fully rebuilding the terminal
attachment, inventory, sidecars, manifest, index, tree and outer receipts.
`backpressure-red.log` and `backpressure-durable-red.log` retain those exact REDs;
`backpressure-operation-green.log` and `backpressure-two-green.log` retain the
successive typed-check fixes (all use `/tmp/engram-app-source-profile-`).
The isolated type change and valid rebuilt control establish the root cause;
additional speculative hypotheses or diagnostic instrumentation were unnecessary.

Both fields now require native unsigned JSON integers before receipt hashing.
Eight further resealed cases contradict individually valid counts, applicability,
source/session uncertainty, first/last times, clock segment and clock rate against
the unchanged original MCAP. Each case passes the public inventory decoder,
original MCAP indexer and generic native material owner, then receives
`NativeMaterialError::InvalidDocument` at the composing seam. The untouched
publication and a valid rebuilt control remain accepted. All four Rust tests
pass in `review-composition-final.log` (17.54 s), covering fifteen contradictory
inputs. The existing synthetic generator still reproduces its original fixture
(`review-native-material-fixtures.log`). No supplied original file was changed;
all three profile/provenance tests pass after formatting
(`review-provenance-green.log`, 0.018 s).

Root formatting passes in `review-fmt.log`. A fresh dependency setup initially
refused unapproved esbuild build scripts (`review-pnpm.log`); rerunning the
repository's existing frozen `--ignore-scripts` installation passes
(`review-pnpm-ignore-scripts.log`). The package-manager-added placeholder was
removed; no dependency, lockfile or build-policy change is retained. Corrected
root lint/full test and fixed-pin independent review closure remain pending.

Homewalk's fresh SYNTHETIC source `2271d4846bd3dd2ddcad544d68ef7118fefadfe2`
and report `4a8a6596fa4e9e11d238d3d0c3646a6e484a05e7` were acknowledged in
[comment 5651023628](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5651023628).
Its exact new closure is under a separate profile-delta audit, without relabeling
it as 8f or inferring current receiver consent. Candidate-free HUMAN semantics,
qualified observations and both joint loops remain unfinished.

The first corrected root lint rejected a test-only `use` declaration placed after
statements (`review-lint.log`, exit 101, three diagnostics for the same import).
The import now sits at module scope; no behavior or lint policy changed.

Corrected root formatting and lint pass with exit 0 in
`/tmp/engram-app-source-profile-review-fmt-2.log` and
`/tmp/engram-app-source-profile-review-lint-2.log`. The contract inventory remains
543 files; the full corrected fixed-pin test and two review closures follow.

## Corrected review, package and full-gate receipts

Runtime source is `da006a3be19dbc1526025a815d3a6d9d4aacd8ea`; both independent
review axes now report zero unresolved findings. Standards and Spec artifacts are
`/tmp/engram-app-source-profile-standards-da006a3.md` and
`/tmp/engram-app-source-profile-spec-da006a3.md`. The old P2 findings are closed;
the corrected full test and actual current-producer acceptance remain separate.

The full test at original `dbeb1dadcc590dc5c87eacdf8a40fb12a6230d96` finished
with exit 0 and `Foundation test gate completed.` at line 75773 of
`/tmp/engram-app-source-profile-test-dbeb1da.log`. It passed six runtime-login
process cases, 394 standard site-ledger cases plus the separate database restart
(395 case headers), 35 fresh-database projection cases, four-language conformance
and the 256-case property run. This receipt is not attributed to corrected source.

The first corrected full attempt failed during all four offline CI fixture
selftests because that test intentionally overrides the shared tool-cache setting
with the checkout-local cache and disables downloads. Exact diagnostic:
`Pinned mise is not cached; run ./scripts/bootstrap.sh.` The root cached pinned
mise 2026.8.1 macOS binary was copied into the ignored checkout-local cache only
after verifying source and destination SHA
`d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`.
No source, dependency or CI policy changed. The actual fixture selftest then
passes four tests in 23.271 s
(`/tmp/engram-app-source-profile-review-ci-fixture-green.log`). Failed full log:
`/tmp/engram-app-source-profile-test-da006a3.log`; corrected full retry log:
`/tmp/engram-app-source-profile-test-da006a3-retry.log`. The retry finished with
exit 0 and `Foundation test gate completed.` at line 75786, from a clean checkout
of exact da006a3. Six runtime-login process cases, 394 standard site-ledger cases
plus the separate database restart (395 case headers), all 35 fresh-database
projection cases, Python/Rust/TypeScript/C++ conformance and the 256-case property
run pass. No required root check remains skipped for this source pin; the first
setup failure remains recorded above.

The SDK was built from clean exact source da006a3 with
`scripts/build_native_import_client.py --output /tmp/engram-app-source-profile-sdk-da006a3`.
The embedded provenance has `source_dirty:false`, `source_commit:da006a3...` and
SHA `d6cef2c6d2a8f21d669af874573f811aa987ab61b0c6e20169bcee40cf53519a`.
Wheel `engram_native_import_client-0.1.0.dev0-py3-none-any.whl` is 155566 bytes,
SHA `5e324023b7b515eaa4dd7d90696d991060d83391e6a26a65fbb305efebf73845`;
sdist `engram_native_import_client-0.1.0.dev0.tar.gz` is 117512 bytes,
SHA `d32d166c07799433347077b43eb9f2743943ef8b671306587cbf77af3eeac863`.
Build log `/tmp/engram-app-source-profile-package-build-da006a3.log` passes.
The frozen offline package qualification passes three tests in 2.177 s, including
wheel/sdist reconstruction, isolated install and CLI HTTP behavior
(`/tmp/engram-app-source-profile-package-qualification-da006a3.log`).
The package version alone does not identify these source bytes.

The actual 2271d48 publication and later 0141327 catalog correction are separate
source combinations; neither is accepted by this 8f profile. Independent receiver
tracing now identifies an additional original historical/current consent binding
requirement, being implemented separately while preserving original proof bytes.
Homewalk was updated in [comment 5651258920](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5651258920).
Candidate-free HUMAN and qualified-observation semantics and both joint loops
remain unfinished; none of the package, material or test receipts replaces them.
