# E-05 personal-device receiving profile

Configured personal receiving, installed-client acceptance and actual fresh
conversational proof pass. Both frozen review axes and the full root test pass
at b5ed0863. Homewalk-owned joint adoption and broader LOOP-A/B acceptance remain
in progress.
Branch `task/E-05-homewalk-personal-device-20260913`, fixed base
`c766111b597865f8137c34c5ea255220d8ef4dfb`. This is the user's bounded integration
assignment and directly approved personal-device extension. E-05 is absent from
the root task graph; campaign C-03/E-03/E-04/E-05/E-17 and their dependencies were
read and retain their PROPOSED status. The exact approval is recorded in the
campaign's `APPROVALS.md`.

The agreed test seams are native material validation, installed source/current
access, configured public source import, HUMAN image teaching and authorized
query/evidence reads. Preserve all old consent-aware contracts and original
bytes. A personal policy is not a participant grant or Engram authority. Current
source/controller/read authorization, cross-scope refusal, privacy/retention,
revocation, immutable evidence and explicit HUMAN confirmation remain required.

The independent source/byte audit pins producer
`3def75fba38da3eb7006c2d34ff1dc32da73018e` and publication
`a547add0b8eb4c93a4d4cf60107af694c06f961e`. All 35 report hashes and three original
teaching bindings match; full receipt is
`/tmp/engram-personal-device-producer-audit-20260913.md`. Actual outer
session/privacy schemas are 1.1.0; RGB/time protobuf bytes remain 1.0.0. The
personal policy specifies NOT_REQUIRED, manual deletion and manual-only export.
That initial publication lacked `manifest-validation.json`, and its validator
selected old schemas/input identities. The exact producer gap was sent at
https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5653718242.
The corrected validator/publication below now closes that input gap without
substituting a participant-consent role.

Pure personal policy, privacy, export, manifest-validation receipt and complete
package consistency are implemented, with a separate draft assertion registry;
no personal receiving profile is active. The first checkpoint's root fmt/lint
and both reviews pass. The extended checkpoint's root fmt passes; its remaining
validation/review and configured adoption are in progress. Private
upstream originals are retained without inventing a redistribution license.
Byte/source audit and producer-retained test reports are not receiver or physical
acceptance. Unknown clock uncertainty, absent empirical qualification, identity
correction/reversal composition and Homewalk-owned joint LOOP-A/B remain open.

## First material-validation checkpoint

The public pure seam uses `decode_personal_policy`,
`verify_personal_privacy`, `verify_personal_export` and
`decode_personal_session_manifest`. The caller must explicitly choose the
personal decoder with a checked policy; old consent-aware entrypoints retain
their required participants and 1.0 manifest semantics. No missing journal,
empty corpus or NOT_REQUIRED string selects a runtime mode. The checked policy
has no public constructor or Deserialize implementation and redacts Debug.
These checks perform no I/O, enroll no Actor and grant no current permission.

The personal manifest reuses the complete native hash, reference, clock,
artifact, time and resource validation. It accepts exactly zero participant
identifiers, policy-matching scope and the exact policy-derived RESTRICTED
privacy label. Privacy remains manual deletion with no invented expiry, and
purposes remain CAPTURE/DELETION/EXPORT/REVIEW. The independent source/privacy
export decisions bind the policy, complete archive and exact privacy hash.
Closed documents, duplicates, cross-scope changes, changed operating modes,
independent digest mismatches and exhausted budgets refuse.

The fixtures are Engram-authored synthetic examples with independent literal
Python hash preimages; original Homewalk private files are not vendored.
Policy, export, privacy and manifest each had an observed failing test before
implementation. Logs are retained under `/tmp/engram-personal-*-20260913.log`.
An initial export fixture had a mistyped session token and is recorded as an
authoring failure, not behavior RED. The first personal manifest fixture used
INTERNAL for an artifact under a RESTRICTED session; the unchanged intrinsic
validator correctly refused it. Correcting the synthetic metadata passed, and
that weakening is now an explicit negative case.

Focused command:
`cargo test --locked --offline -p engram-core --test homewalk_personal_manifest --test homewalk_personal_access --test homewalk_native_access_receipts --test homewalk_native_manifest`.
The first complete boundary run passed 25 tests: 9 personal access, 4 personal
manifest, 5 old access and 7 old manifest. Two optional original-file tests were
ignored in that default run. The personal original-file test was also invoked
explicitly with `ENGRAM_PERSONAL_DEVICE_EXPORT` and `--ignored --exact`: **1
passed in 0.01 s**. It reads the exact 3def policy, privacy, two export decisions
and 50,739-byte session manifest, checks their previously audited file hashes,
and verifies the policy/manifest/export correlations. Log:
`/tmp/engram-personal-original-manifest-20260913.log`. This is actual receiver
decoder execution on producer-authored synthetic input, not configured source
admission, a participant grant, physical capture or model qualification.

`cargo fmt --all` passes. Initial Clippy runs identified two test-formatting
issues, one overlong test and an overlong manifest function; the formatting
and local function extraction preserve the passing seam. Corrected Clippy
(`cargo clippy --locked --offline -p engram-core --all-targets -- -D warnings`)
passes in 14.46 s; the focused regression again passes all 25 default tests
(5 in 0.08 s, 7 in 1.35 s, 9 in 0.01 s, 4 in 0.01 s; the same two optional
original-file tests ignored). Exact logs are
`/tmp/engram-personal-core-clippy-2-20260913.log` and
`/tmp/engram-personal-core-boundaries-final-20260913.log`. C-02 inventory verifies
610 files. No old CONSENT_RECEIPT role or manifest-validation receipt has been
substituted.

Root `just fmt` passes in `/tmp/engram-personal-fmt-2-20260913.log`; root
`just lint` passes in `/tmp/engram-personal-lint-20260913.log`, including workspace
Clippy in 2m16s. Both use the frozen ci/docs/conformance uv environment and the
shared pinned toolchain. The first fmt attempt stopped when pnpm's automatic
install generated an esbuild approval placeholder. Removing only that generated
placeholder and running the existing CI command
`pnpm install --frozen-lockfile --ignore-scripts` repaired this checkout without
changing dependency permissions. Lint retains the bare-Python AppendEvents YAML
and opt-in package limitations; full validation and package qualification remain
separate required receipts. No full root test has yet run on the personal branch.

After the user-requested worktree-cleanup break, this active checkout and its
uncommitted implementation were retained with verified backups. Homewalk now
publishes a corrected manifest-validation boundary at
`58e01bcce8708864d186b99d700b31f62d079011`, validator
`29ffae6dfa284302d71dab7f95ab2da521aa3bd0`, separately from producer3def75f.
The first checkpoint was committed and pushed at
`149bbf9634f420a8be80324f907796e93fab5f8d`. Frozen Standards and Spec reviews
against `c766111b597865f8137c34c5ea255220d8ef4dfb` each returned zero findings;
reports are `/tmp/engram-personal-core-standards-149bbf96.md` and
`/tmp/engram-personal-core-spec-149bbf96.md`. Those reviews cover that checkpoint,
not the subsequent package/registry changes below.

## Complete supplied-material checkpoint

Producer3def, validator29ff and publication58e remain distinct identities.
Independent audit `/tmp/engram-personal-manifest-validation-pin-20260913.md`
verifies the original 1,890-byte receipt SHA256
`dcac7411d4315e4d8ca785364c5962937ec6c3e67c903bc5143bb079652a6cdb`, intrinsic
SHA256 `af3af8445dcd35a8e5057218b27230d6e3d307d4a453febe0f02a295bd53ac74`,
operation `session-manifest-ad704cd9e312186c22a4f279`, seven validator source
inputs and the exact original manifest input. The unchanged Python validator
executed successfully in a private independent cache; only provenance root and
dependent self hash differ. A separate newly created temporary replica at the
recorded root reproduced every published receipt byte. This was not an existing
Homewalk worktree or the original execution directory. Both executions and
unchanged original hashes are retained. Acknowledgement:
https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5654354648.

`decode_personal_manifest_validation_receipt` requires explicit
PERSONAL_DEVICE_1_1/schema+contract1.1.0 and the immutable seven-input map in
`native-manifest-inputs-personal-29ffae6.json`, plus exact manifest bytes. Shared
receipt logic preserves closed shape, duplicate rejection, all seven counts,
scope/privacy/applicability, path restrictions, input collisions and both digest
domains. Old receipt entrypoints remain 1.0 with their original pins.
Repository paths remain provenance strings and grant no filesystem access.

The canonical draft appends roles 11 PERSONAL_DEVICE_POLICY, 12
PERSONAL_DEVICE_EXPORT and 13 PERSONAL_DEVICE_PRIVACY_EXPORT. Explicit assertion
`engram.homewalk-source-verification/v5` pairs only with
`homewalk-3def75f-personal-verification/v1`; documents are exactly
1..8,11,12,13, and native authentication is NOT_CONFIGURED. The separate
`homewalk-source-verification-personal-3def75f-v1` registration binds descriptor
0020 SHA256 `774288045cefb27eb3858502348c8c40f9fc2f1ef949119af1b9e31d4fb0a2cd`.
All four bindings were regenerated through the pinned generators. Previous
roles, descriptor bytes, registry identities and participant profiles remain
unchanged. Draft registration performs shape validation only; no current owner
or installation is selected by payload fields.

`verify_personal_material` consumes the eleven exact original documents and
selected original members, with no participant corpus. Both access profiles
share one archive/index/manifest/full-tree/seal/member consistency engine.
`NativeSourceMaterial` exposes checked source facts; the participant facade
retains its historical request and corpus hash. The separate opaque personal
result retains the checked policy and independent export decisions. Legacy
observation binding still requires the participant facade. No empty grant or
fabricated ConsentRequest is constructed, and no path here grants current
permission or physical qualification.

Receipt, assertion, registration and complete-package seams each had an
observed failing test before implementation. Retained authoring failures are
separate: the first receipt implementation had incompatible Rust match arms;
the first package test supplied an integer where a present ordinal was required.
The first implemented original-package trial correctly returned ResourceLimit:
the original tree has 193 leaves, maximum 1,475,138 bytes and total 2,029,059 bytes,
exceeding the test's 1 MiB leaf budget. An explicit 8 MiB test budget passes;
production limits are unchanged and the lower-budget refusal is retained.

Observed focused evidence so far:

- Receipt boundaries: 7 legacy tests pass in 1.39 s and 5 personal tests pass in 0.04 s;
  two optional original-file tests ignored. The explicitly selected original
  personal receipt passes separately in 0.01 s.
- Assertion boundaries: 6 prior-profile registration tests, 3 prior ingest tests
  and 3 new personal shape tests pass. The separately added personal registration
  test passes in 0.03 s after its RED.
- Complete original package and mutations: 3 explicitly selected tests pass
  in 5.07 s. They check all 11 original document hashes, original MCAP bytes,
  original archive membership, independently rebound corrupt receipts/tree,
  selected-member corruption, aggregate/leaf limits and HMAC/old-profile refusal.
  Only the wrapper assertion and Engram selectors are test-authored; the documents
  and MCAP remain exact producer bytes. These tests are opt-in because originals
  remain private and no redistribution license is assumed.
- Extended root fmt passes in
  `/tmp/engram-personal-material-fmt-20260913.log`. Broader regression, lint,
  compatibility and full-root receipts remain pending at this writing.

Logs are `/tmp/engram-personal-receipt-{red,green,green-2,boundaries,original}-20260913.log`,
`/tmp/engram-personal-assertion-{red,green,boundaries}-20260913.log`,
`/tmp/engram-personal-registration-{red,green}-20260913.log` and
`/tmp/engram-personal-material-{red,red-2,green,green-2,original-boundaries}-20260913.log`.
Original package tests use explicit `ENGRAM_PERSONAL_DEVICE_EXPORT`,
`ENGRAM_PERSONAL_MANIFEST_VALIDATION` and `ENGRAM_PERSONAL_ORIGINAL_MCAP` paths;
the invocation is `cargo test -p engram-core --test homewalk_personal_material -- --ignored`.

Remaining work: complete personal stopped-app/context/inventory/MCAP composition,
installed current-controller selection, public source-import version and durable
lifecycle, configured HUMAN/query/history/evidence/revocation proof and full
root/review gates. No personal SDK/receiver combination, actual phone capture,
empirical qualification or Homewalk-owned joint LOOP-A/B is accepted here.

The broader core regression passed **59 tests with 3 explicit original-file ignores**
across old/new assertion, manifest, native package and legacy observed-binding
surfaces; log `/tmp/engram-personal-material-core-boundaries-20260913.log`.
The three private full-package tests above were executed separately, not
counted as default-suite passes.

The final original-package retry passes all 3 tests in 5.01 s after extracting
the synthetic assertion builder from the test loader (compile 6.54 s); log
`/tmp/engram-personal-material-original-boundaries-2-20260913.log`. Workspace
fmt again passes in `/tmp/engram-personal-material-fmt-2-20260913.log` and the
C-02 inventory verifies 618 files. The first two extended lint attempts exposed
an unhandled new material error in Hub and a needless by-value borrow view;
the error maps to the existing InvalidReference failure and the private
immutable view now implements Copy. Focused Clippy then identified the overlong
test loader; after extraction it passes in 7.19 s in
`/tmp/engram-personal-material-clippy-2-20260913.log`.

The initial protocol gate verified source, generators, descriptor policy and
binding, baseline history, generated manifests and syntax, then generated the
same output twice. It stopped at the required clean-tree check because the new
bindings were not committed. This is a failed gate, not a compatibility pass;
breaking-change and negative checks had not run. Exact log:
`/tmp/engram-personal-proto-check-20260913.log`. The complete gate must rerun
after the implementation checkpoint. Extended root lint now passes in
`/tmp/engram-personal-material-lint-3-20260913.log`, including workspace Clippy
(14.94 s and 1m13s), TypeScript and static conformance. Full root validation
and the new two-axis review remain pending.

## Stopped-capture composition checkpoint

The complete-package changes were checkpointed at `e011e2ac` and the reviewed
fresh-consumer bytecode correction was merged at
`e845949d4ea424dd4bbe36c7cb612f024fd25a05`. The sole merge conflict was the
append-only ledger; both parents' additions were retained exactly, and the
combined C-02 inventory verified 618 files. The completed clean-checkpoint
protocol gate passes in `/tmp/engram-personal-proto-check-e845949d.log`, including
byte-idempotence, breaking/reservation checks, hostile controls and 9 selftests.
Standards and Spec reviews against verified base
`97c3b776c8c788ea48999f7077edb2db330d851c` each report **zero findings**:
`/tmp/engram-personal-package-standards-e845949d.md` and
`/tmp/engram-personal-package-spec-e845949d.md`. These receipts cover that frozen
checkpoint; full root tests and later implementation still require validation.

`verify_personal_app_source_material` now composes the checked personal package
with the complete stopped-source inventory, attachment/index closure, acquisition,
context, terminal lifecycle and original MCAP traversal. It shares the existing
app checks and selects only projector3def and the separately pinned catalog
`d0157a049adf53dd46e0d422531637eb1cc2b3893124fc15d090b45800f3300c`.
The old explicit app entrypoints retain their original catalog and context.

Personal context requires the closed native shape, no expiry/degraded field,
empty participant/consent record arrays, exact checked policy, canonical padded
embedded privacy/policy bytes, their original attachment derivations and both
native digest domains. It binds context, acquisition, inventory channels and
original MCAP metadata without making a participant grant or current controller
decision. Unbounded clock uncertainty and shared acquisition roots retain their
original meanings. The private original-file loader is shared by core and Hub
tests; original documents and MCAP hashes are unchanged, and only the wrapper
assertion/selectors are Engram-authored.

Observed new evidence:

- Inventory RED: the explicit personal catalog initially fails UnsupportedProfile;
  GREEN passes all 8 old/new inventory tests in 0.07 s. The expanded catalog,
  per-channel, bounds and unknown-clock negatives pass with all 8 in 0.06 s.
- Original app RED: InvalidDocument in 0.37 s. GREEN: the complete original
  personal export passes in 1.87 s (compile 16.60 s).
- Rebuilt unchanged control passes in 2.70 s with the original MCAP preserved.
  Ten deliberately contradictory rebuilt packages pass native package checks
  and then fail stopped-app composition in one passing 24.29 s test. Cases
  cover null expiry, legacy source, phantom participant, changed policy operator,
  wrapper schema, acquisition binding, noncanonical policy base64, session
  mismatch, policy attachment derivation and declared MCAP count. The independent
  test rebuilder reconstructs attachment lineage, inventory, archive/index/tree,
  manifest validation and personal export receipts; no original file is changed.
  These new test receipts are synthetic, not producer publications or authority.
- Exact original MCAP message-count and whole-file budget negatives pass in
  3.02 s. Both old stopped-app profiles and all prior contradictory-package tests
  pass: **5 tests in 17.78 s**.
- Root fmt passes; the current C-02 inventory has 622 files. Final fmt/lint,
  shared-fixture regression, full root validation and new frozen reviews remain
  in progress. All four personal Hub tests are opt-in because the original
  export remains private; each has been explicitly executed separately.

Exact logs are `/tmp/engram-personal-app-{inventory-red,inventory-green,material-red,material-green,control,counterexamples,budgets,core-boundaries,legacy-regression,fmt}-20260913.log`.
No installed personal owner, public SDK/runtime profile or joint physical
LOOP-A/B is accepted by this pure stopped-source check. Installed current
controller selection, public lifecycle and configured HUMAN/query/evidence
revocation remain the next implementation boundary.

The shared original-fixture regression passes all 3 core tests in 5.05 s, and
the final explicit personal Hub run passes all **4 tests in 24.63 s** (compile
7.54 s), including all ten rebuilt contradictions. Logs:
`/tmp/engram-personal-app-shared-fixture-regression-20260913.log` and
`/tmp/engram-personal-app-final-original-matrix-20260913.log`. Root fmt passes
again in `/tmp/engram-personal-app-fmt-2-20260913.log`. The first app root lint
attempt fails Clippy's two semicolon-formatting checks in the common dispatch;
those statements are corrected and the complete lint gate is being rerun.
The checkout-local pinned mise binary is copied from the independently
hash-verified shared cache for isolated CI fixture tests, SHA256
`d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`.
This is the same cache prerequisite established by the earlier fresh-agent
gate failure, not a source or dependency change.

Final root fmt passes in `/tmp/engram-personal-app-fmt-3-20260913.log`; the
622-file C-02 inventory verifies. Corrected root lint passes in
`/tmp/engram-personal-app-lint-2-20260913.log`, including workspace Clippy
(4.34 s and 1m06s), TypeScript and static conformance. Full root tests remain
pending behind the serialized fresh-agent database gate. This stopped-source
checkpoint still needs its own frozen reviews; no installed receiver is claimed.

## Stopped-source review corrections

Frozen `32213532cb11bb42d36f93a8a829a544cd5cc2c3` review reports are retained at
`/tmp/engram-personal-app-standards-32213532.md` and
`/tmp/engram-personal-app-spec-32213532.md`. Standards found one P2: an equality
assertion could dump private original MCAP vectors on failure. The test now
uses a boolean equality assertion with only the fixed case diagnostic; exact
byte comparison is preserved and no disclosure was observed in passing runs.
Its first isolated fmt/lint receipts pass at
`/tmp/engram-personal-app-redaction-{fmt,lint}-20260913.log`.

Spec found one P2: the native personal authorization requires all seven live
producer modalities, but the receiver accepted a sorted nonempty subset. The
new public stopped-app regression rebuilds an RGB-only authorization together
with the acquisition source and lineage, stopped-boundary receipt, all affected
attachment acquisition hashes, inventory and complete package/receipt closure.
The original MCAP remains byte-identical. This reaches the full composing seam:
RED accepts the unsupported package (`Ok(())` instead of InvalidDocument), one
failure in 2.90 s after 7.96 s compilation. Requiring the exact ordered seven
modalities fixes the cause; the complete five-test personal Hub matrix passes
in 26.78 s after 10.69 s compilation, including the unchanged original/control,
the fully rebound subset, ten prior contradictions and both MCAP budgets.
Exact logs: `/tmp/engram-personal-app-modality-{red,green}-20260913.log`.

The new fixture bytes remain synthetic and private original files are unchanged.
Root fmt passes in `/tmp/engram-personal-app-review-fmt-20260913.log`; C-02
verifies 622 files. Root lint and immutable correction reviews are in progress.
The earlier frozen findings remain in history rather than being relabeled as
zero findings. Installed personal access, public lifecycle, full root validation
and physical/joint acceptance remain outstanding.

Corrected root lint passes in
`/tmp/engram-personal-app-review-lint-20260913.log`, including workspace Clippy
(5.34 s and 37.46 s), TypeScript and static conformance. The immutable review
follow-up is next; full root validation remains pending.

Both immutable correction reviews at
`e9cef0e2e3b97cbeecb286a586022a3d2ee10e08` close with zero unresolved findings:
`/tmp/engram-personal-app-standards-e9cef0e2.md` and
`/tmp/engram-personal-app-spec-e9cef0e2.md`. Draft PR236 publishes that checkpoint:
https://github.com/rohanparmar/engram/pull/236. The original two P2 reports and
their observed corrections remain retained.

## Explicit personal installation

`NativeVerifierInstallation::from_personal_retained` now accepts only descriptor
v5 paired with producer3def, the personal assertion profile, EXPORT and unsigned
native authentication. A separate fourth retained personal policy binds its
own reference/name/version/hash, the settled proposal digest, exact canonical
tenant/site/purpose/operator/producer scope and native tenant/site/operator.
Fixed personal applicability, restricted privacy, manual export/deletion and
HUMAN confirmation are explicit. This is trusted configuration, not a grant or
proof of approval. It does not repurpose either opaque producer artifact.

All inputs are charged before hashing/parsing/copying; personal policy is bounded
by the configured artifact ceiling and 16 KiB. Closed shape, raw hash/reference,
scope and applicability checks are independent. Present null cannot become an
absent optional personal reference. All four earlier installations reject the
new field. Internal personal source binding also checks the configured controller;
personal current authorization and source-policy composition remain runtime work.
The old journal, source-import and startup paths explicitly refuse personal
selection, so the new parser activates no receiver.

The agreed seam is the explicit trusted installation constructor and canonical
configuration schemas. Initial test compilation fails because the constructor
does not exist (`/tmp/engram-personal-installation-red-20260913.log`); this is
an API-absence RED, not runtime acceptance. The first implementation build fails
on three exhaustive profile matches, corrected by explicit refusal in the old
paths (`/tmp/engram-personal-installation-green-20260913.log`). The next run
passes the new test in 0.02 s, all five old installation tests in 6.54 s and all
four old profile tests in 0.01 s after a 22.49 s build
(`/tmp/engram-personal-installation-green-2-20260913.log`).

Expanded personal constructor coverage passes four tests in 0.08 s, including
rehash-resistant scope/applicability checks, malformed/duplicate/missing/null
fields, mixed profiles, HMAC refusal, exact retained copies and independent
hash/reference/resource failures. Both new JSON Schemas and all four old-schema
personal-field refusals pass two tests in 0.038 s. Logs:
`/tmp/engram-personal-installation-boundaries-20260913.log` and
`/tmp/engram-personal-installation-schemas-20260913.log`. Final formatted
constructor/profile/installation regression passes all 13 tests in
`/tmp/engram-personal-installation-final-boundaries-20260913.log`; C-02 verifies
627 files. Root fmt passes in `/tmp/engram-personal-installation-fmt-20260913.log`.

The first root lint run is interrupted by SIGTERM before completion, with no
source lint failure established (`/tmp/engram-personal-installation-lint-20260913.log`).
The owned durable retry passes with exit0 in 88.216 s, unchanged before/after
source identity and terminal static-check receipt:
`/tmp/engram-durable-gates-20260913/personal-installation.json` and `.log`.
Workspace Clippy takes 10.43 s and 36.64 s; TypeScript/static conformance pass.
The bounded AppendEvents check reports PyYAML unavailable, and the ordinary lint
package test retains its explicit integration opt-in skip. Full root validation
and frozen installation review remain pending. The separate base97 full gate
was interrupted after all PostgreSQL/projection and cross-language checks;
its durable retry runs alone for heavy PostgreSQL work. No full-root PASS is
claimed from that partial receipt.

## Personal runtime and installed-client checkpoint, 2026-09-14

The trusted personal owner now composes the retained installation without a
participant journal, receiver login or corpus. Closed receiving/v6 selects it
explicitly; source-import/v2 uses separate V2 request/receipt hash domains and
migration 0044 extends only the closed import-contract/correlation allowlists.
All earlier contracts retain their existing participant and MODEL/review rules.
The source body cannot select an exemption on a participant owner. HUMAN signed
payload/admission remain v1; personal consume/query/evidence transport uses v2.
Canonical OBJECT_INSTANCE/PLACE allocation, aliases, HUMAN PROPOSED Claims,
immutable effect correlation, current access and no Belief promotion remain in
the existing owners. Public OpenAPI, closed JSON schemas and the existing local
receiving/client guides now describe the exact operations and first-start order.

The Python SDK adds explicit personal source import/reconciliation and a closed
SourceImportContract choice for shared teaching/evidence reads. Fresh commands
are personal-source-submit/receipt/status, personal-query/evidence and
personal-metadata/mcap. Current scope, framing, no-store, 35-second deadlines,
correlation and atomic new-file publication are preserved. All 39 old/new
client tests pass in 59.404 seconds in
`/tmp/engram-personal-all-clients-20260914.log`. Those bounded peers are transport
regressions; the configured tests below provide actual receiver evidence.

Actual configured execution retains the original agreed 3def75f/29ffae6/58e01bc
synthetic export tuple, including its exact 1,890-byte manifest-validation
receipt. Only separately installed synthetic Engram actors, policy and current
HUMAN decisions are supplied by this fixture. Public operator commands provision
scope/source policy/capabilities; signed sources, imports and HUMAN assertions
use public HTTP. Fresh packages are built and installed outside the checkout,
and memory/evidence reads launch the installed public commands. No canonical
state is seeded by SQL. Read-only database inventories check persistence and
absence of participant enrollment or hidden read-time writes.

Terminal receipts under `/tmp/engram-durable-gates-20260913/`:

- `personal-configured-third-20260914.json`: source import and HUMAN teaching
  PASS, 22.004 seconds total, 8.74-second test. Log SHA256
  `78e311422fead98f370eb226d1905f75b6d0df0e0195ac668c561aca81e6bf20`.
  Earlier attempts retain a too-large synthetic parent-digest limit and catalog
  startup before source admission. The fixture now uses the unchanged ceiling
  and publicly admits original EvidenceObjects before catalog startup.
- `personal-configured-cold-client-2-20260914.json`: installed same-command/key
  reconciliation, cold Hub query/receipt/original-image evidence, separate
  EvidenceRead and MemoryRead revocation, and revoked cold restart PASS in
  47.671 seconds total. Log SHA256
  `5570a502c58af21305e1fa0fa491404bfc1343cc5ceb0cd2ec450db703611375`.
  The first expanded build used a nonexistent request Scope field; the fixture
  now constructs expected Scope from its trusted source profile.
- `personal-configured-database-restart-3-20260914.json`: the same journey after
  actual PostgreSQL stop/unavailability/restart PASS, 41.781 seconds total and
  28.71-second test. Changed postmaster time and unchanged cluster/database IDs
  are recorded; exact owned container/volume cleanup succeeds. Log SHA256
  `c75d7c6b2ef563da7afa7f028f46aed49809200e2d9a6bd6088ad72c40475c35`.
  Earlier attempts fail public scope provisioning because the shared fixture
  has different display names and adds participant-purpose scopes. The personal
  case now uses matching fixture names and keeps its explicit fixture purpose;
  production provisioning rules are unchanged.
- `personal-boundaries-green-20260914.json`: three configured cases PASS in
  39.910 seconds total: participant-owner personal-command refusal with exact
  old-command positive control (0.88 s); closed personal startup refusal with
  unchanged database inventory (4.08 s); and all three personal policy-document
  preflight limits under an enlarged general budget (4.64 s). Log SHA256
  `ef6739b40083a47c6b5b1d7d11c9e85f252c973aa8e7b93c6bc8365a1fb0206b`.

The policy-budget test initially has mismatched assertion/command revisions,
then a too-small general budget that masks the missing per-role bound. The
corrected enlarged-budget reproduction fails at role 11 with QUARANTINED instead
of the required preflight EVIDENCE_PENDING result:
`personal-preflight-policy-red-3-20260914.json`, log SHA256
`12897a58d17f5d18880e59f9de4d50d9373c46a742eaf0a5e1627a10646d6064`.
Extending the existing preflight to roles 11–13 produces the passing boundary
receipt above. Separately, a public-constructor test catches a nonzero participant
corpus budget; the constructor now requires exactly zero, matching startup/v6.
Its RED is `/tmp/engram-personal-owner-corpus-red-20260914.log`; the final owner
regression and final root gates remain pending at this documentation checkpoint.

The full root script now runs private-original acceptance when all three explicit
artifact environment paths are supplied, rejects partial configuration, and
prints NOT_RUN when none are supplied. Originals remain private and are not
vendored. Physical capture, empirical observation qualification, correction and
reversal, a personal conversational-agent run and Homewalk-owned joint LOOP-A/B
remain unverified. The producer's refreshed PR65 handoff keeps the same agreed
tuple and explicitly pauses phone interaction; no alternate preparation receipt
or new recording has been adopted here.

The corrected owner constructor passes all five installation tests in 0.08 s
(`/tmp/engram-personal-owner-corpus-green-20260914.log`); all three personal and
four participant source-contract tests also pass
(`/tmp/engram-personal-source-core-final-20260914.log`). Receiving schemas pass
seven tests in 0.152 s; restart ownership helpers pass ten in 0.020 s. A local
reference traversal resolves all 302 OpenAPI/schema references across eleven
documents. Root fmt3 passes and C-02 now verifies 645 file identities.

The full migration gate and generated snapshot pass with exit 0 in 75.365 seconds:
`/tmp/engram-durable-gates-20260913/personal-migrations-snapshot-20260914.json`,
log SHA256 `ec37f2de44e9cf18591875bd6953dc14b18d8c8a590797177dba5e9c08c6c013`.
It covers fresh/no-op apply, prior populated upgrades, role/RLS/ACL and immutable
history failures, atomicity, serialization and snapshot/catalog equality.
The first new runtime lint then fails the version contract because metadata
still declares schema 43. Metadata and the two current-version expectations are
updated to schema 44; no EMP or release version changes. This failed lint is
retained at `/tmp/engram-durable-gates-20260913/personal-runtime-lint-20260914.json`.
Corrected runtime lint, full root validation and frozen review remain pending.

The second runtime lint fails in the opt-in package test with missing jsonschema
because the outer frozen environment does not replace the bare Python chosen
by the nested mise lint recipe. This is preserved in
`personal-runtime-lint-2-20260914.json` (exit 1, 6.418 s; log SHA256
`8ea8c113293a8ab4daaae93428f99fc19a741b9158f6313340e9b52397c54aaa`).
The unchanged package passes all three tests, including offline wheel/sdist and
isolated install, under the script's explicit frozen Python invocation in
4.153 s (`/tmp/engram-personal-package-frozen-20260914.log`). Normal lint keeps
its integration opt-in disabled; root test explicitly enables and runs it
under uv with the required dependency groups. No package verification is waived.

The third runtime lint reaches workspace Clippy and fails its missing-fields
rule: ValidatedSourceImportRequest's manual redacted Debug implementation omits
the new contract enum. The Debug output now includes that non-secret enum while
retaining wire/request/digest redaction. Receipt
`personal-runtime-lint-3-20260914.json`: exit 101, 92.342 s, unchanged source
before/after, log SHA256
`f09f691e24f18098e0d1154351b0e0880fb4b8c5c603ab5218aaa604979be5fa`.
Corrected Clippy, final fmt/lint and full root gate remain pending.

Workspace Clippy then catches the large consent-journal enum variant, growth in
two ordered functions, and three missing test-arm semicolons. The participant
journal is boxed once at construction; repeated input length and read context
are reused without changing authorization/I/O order. The six closed receiving
versions keep explicit field assignments, with a documented local line-count
allowance rather than shared permissive defaults. Semicolons are corrected.
The final `cargo clippy --workspace --all-targets --locked -- -D warnings` passes
in 1m 06s (`/tmp/engram-personal-runtime-clippy-3-20260914.log`); both earlier
Clippy failure logs remain retained. Final root fmt/lint, protocol compatibility
and full root acceptance are still pending at this point.

The complete protocol gate passes after the runtime changes: canonical source,
descriptor policy/binding, append-only baseline history, generated syntax, two
byte-identical generation runs, breaking/reservation checks, hostile controls
and nine selftests. Log: `/tmp/engram-personal-runtime-proto-check-20260914.log`.
Final root fmt passes in `/tmp/engram-personal-runtime-fmt-final-20260914.log`;
C-02 regeneration and verification report 645 exact file identities.

Final root lint passes with exit 0 in 89.044 seconds and identical before/after
source identity. Receipt:
`/tmp/engram-durable-gates-20260913/personal-runtime-lint-4-20260914.json`;
log SHA256 `c93e2b153a833be39db108512c85d4baf3dadbec4db84ec6d4e8d0bad8cf4245`.
It includes workspace check/Clippy, Python/TypeScript, static contracts, source
policy, migrations, telemetry and documentation gates. The normal opt-in package
skip and bounded AppendEvents check are retained; the explicit frozen package
run above and full protocol gate separately pass. Full root test is pending
behind the clean 748152bf base-branch run; no partial base run counts as PASS.
The runtime checkpoint is now ready for frozen Standards and Spec review.

## Frozen runtime review and published candidate

Runtime `26b788bca22b6236578b0d9fdbe1e102e6b09c38` is DCO committed and
pushed to PR236. Both reviewers use the verified PR-base merge-base
`97c3b776c8c788ea48999f7077edb2db330d851c`, with the new runtime delta
from `786e35e9cdca1ed3729de571bfebc11c076b118b`. They run read-only audits.

### Standards

Standards review: `97c3b776c8c788ea48999f7077edb2db330d851c...26b788bca22b6236578b0d9fdbe1e102e6b09c38`, concentrating on `786e35e9...26b788bc` and retaining prior package, stopped-source, correction and installation coverage from `/tmp/engram-personal-installation-standards-786e35e9.md`.

Zero documented violations / zero new implementation defects / zero actionable heuristic smells. The previous privacy finding remains closed.

The runtime selects personal applicability through a checked installation and separate policy artifact. Missing participant plumbing and request contents cannot select it. Native operator/controller/scope binding, original material consistency, installation time, current source policy and capabilities remain enforced. Personal document roles receive their independent preflight limits; participant corpus requirements remain explicit. Buffered evidence release repeats source and same-actor MemoryRead/EvidenceRead checks, and read paths retain their prohibition on state repair. HUMAN signed admission remains separate, with explicit entity decisions and PROPOSED Claims; no Belief promotion or qualified observation is manufactured.

The additive API/configuration contracts, Rust/Python decoders and clients use distinct personal versions and request/receipt hash domains. Earlier operations reject mixed profiles. Migration 0044 extends the import-contract and teaching-correlation allowlists while preserving existing HUMAN, evidence, Entity, Claim, scope and alias prerequisites. The generated snapshot reflects those changes; schema metadata advances to 44 without an EMP release. The retained complete protocol gate proves pinned regeneration, byte idempotence, compatibility/reservation checks and hostile controls; no generated-code-policy breach was found.

Inspected receipts distinguish 39 synthetic-peer client tests from actual configured execution over unchanged producer-synthetic originals, public provisioning, installed commands, cold Hub/PostgreSQL restart, independent read revocation and refusal without output/artifact creation. Constructor, contract, schema and configured boundary checks pass. Migration/snapshot exits 0 in 75.365 seconds; fmt and final durable lint pass, the latter exit 0 in 89.044 seconds with stable source identity. Receipt log hashes match. Earlier failures and optional/unavailable checks remain disclosed; explicit package verification is retained. This reviewer ran no builds, tests or database work.

All 66 changed inventory hashes match frozen bytes across 645 entries. Ledger, migration-manifest and draft-baseline history preserve their prior prefixes. DCO, approval, provenance and operational documentation remain present; original/private and synthetic authority evidence are distinguished.

Full root validation, personal fresh-conversation proof and Homewalk joint/physical qualification remain pending acceptance evidence, not implementation findings or completed gates. All twelve supplied smell heuristics were considered; explicit closed-version security checks do not warrant added abstraction.

### Spec

# Spec review — personal runtime

Reviewed immutable `97c3b776c8c788ea48999f7077edb2db330d851c...26b788bca22b6236578b0d9fdbe1e102e6b09c38`, concentrating on `786e35e9..26b788bc` and full-diff interactions. Merge-base `97c3b776` verified; prior reviewed corrections remain closed. Exact user objective, scoped personal approval, campaign requirements and fixed 3def/29ff/58e govern; campaign remains PROPOSED under the bounded assignment. Source/retained-receipt review only; no tests, builds, database jobs or repository edits.

**Unresolved Spec findings: 1 P3 (documentation).**

**(a) Missing/partial requirement — P3: update the installation handoff's obsolete status.** The exact objective requires “Which operations work now and which require implementation” (`/Users/rohanparmar/.codex/attachments/c20599e9-a30b-4c53-ae69-69676d51418b/pasted-text-1.txt:60`) and says “Publish implemented interfaces early” (line 66). `specs/homewalk-demo/v1/native-installation.md:168–172` still says the personal receiving version/public lifecycle “still require implementation and runtime verification.” That current guide contradicts the implemented receiving/v6 owner (`services/hub/src/homewalk/startup.rs:440–492`) and the configured proofs accurately described in `local-receiving.md:391–418`. Replace the obsolete status with the implemented owner/transport versions and links to current setup/client instructions. Preserve the true distinction that the constructor alone grants no permission, plus outstanding root/physical/joint limits.

**(b) Scope creep:** none identified. Approval requires “Source/controller/read capabilities” and “explicit HUMAN confirmation” (`docs/campaigns/persistent-memory/APPROVALS.md:51–53`). Explicit v6/v5 installation and personal v2 request/receipt domains preserve participant defaults; the payload cannot select exemption. Opaque producer inputs and original native policy remain distinct, with exact native operator/scope correlation.

**(c) Incorrect runtime implementation:** none found. Protected import/teaching/read paths retain current authorization, immutable source resolution, complete material checks and final transaction rechecks. Separate MemoryRead/EvidenceRead grants remain required for media; denied reads have no cached fallback. Existing owners allocate both endpoints and retain HUMAN PROPOSED Claims without Belief promotion. Original world/record times, acquisition lineage and unbounded uncertainty survive.

Retained configured scenarios substantiate import, installed CLI reconciliation/reads, cold Hub and actual PostgreSQL restart, and independent read revocation. Migration 0044, full protocol, fmt and final lint receipts pass. Full root validation remains pending. Physical qualification, personal correction/reversal/conversational proof and Homewalk-owned joint LOOP-A/B remain separate unverified objective requirements, not acceptance inferred from synthetic authority/original fixtures.

Review totals: Standards 0; Spec 1 P3, the obsolete installation-guide status.
This documentation checkpoint replaces that paragraph with the implemented
receiving/v6 and public v2 paths, links the current guides and preserves all
remaining acceptance limits. Independent correction verification is pending.
The exact two original review reports are retained in
`docs/campaigns/persistent-memory/evidence/personal-runtime-reviews-26b788bc.tar.gz`,
SHA256 `410ad1207ca2031df46351574a78a166c0a54474e4fe42cfa1bc2eb13ac2cb58`; archive readback matches both original reports.

The clean-26b788bc offline package/isolated-install test passes all three cases
in 3.722 seconds (`/tmp/engram-personal-package-26b788bc-20260914.log`).
The clean-source wheel is 182260 bytes, SHA256
`ed190165a57b1461f12766a12c4d7e973e1d931a441a5f6aa9b73bb6c933656c`;
sdist 140145 bytes, SHA256
`a2c0d095c4f73b2c6d05a05ad8e8d3620bd4fdcb5f9c7e7c78b81e8072e80b75`.
Embedded provenance is 14735 bytes, SHA256
`b441580baba9c25ed6d05ac57ed4b86629e7bebf23fda67b2ca08af9b11ae412`,
and records the exact clean runtime commit. Artifacts are retained privately
under `/tmp/engram-personal-runtime-sdk-26b788bc-20260914/`.
The executable candidate and version combination were published on PR236 and
Homewalk PR65 comment 5655979728; final frozen-source full gate and adoption
remain pending. The newer producer qualification report was acknowledged without
changing the agreed original 3def/29ff/58e receiving tuple.

## Clean runtime acceptance and personal consumer hook, 2026-09-14

Independent Spec verification at clean documentation checkpoint
`328aead4ac94bc501291d6f7dce4b1e5d5d107fd` closes the obsolete installation
paragraph finding with no new findings, retained in
`/tmp/engram-personal-runtime-spec-correction-328aead4.md`. Runtime and SDK
sources are unchanged from 26b788bc.

Five actual configured cases now pass at clean 328aead4. Every supervised
receipt records identical clean source before and after:

- Three participant-isolation, startup and pre-material policy-budget cases:
  49.384 seconds, exit 0; receipt
  `/tmp/engram-durable-gates-20260913/personal328-boundaries-20260914.json`,
  log SHA256 `62c7db242813923edafbdf06b51820537b89430221511e6beac89b8fc64e6947`.
- Installed-client original-source/HUMAN journey, exact replay, cold Hub,
  image evidence and separate read revocation: 39.952 seconds, exit 0;
  `/tmp/engram-durable-gates-20260913/personal328-configured-cold-client-20260914.json`,
  log SHA256 `864b19a77f42356afad706611cf613d873b7a3b044ae5e3516f9a9a27af7ad92`.
- Actual database-process restart journey: 44.769 seconds, exit 0;
  `/tmp/engram-durable-gates-20260913/personal328-configured-database-restart-20260914.json`,
  log SHA256 `b6f3e9e994dafc7060123b36d43d6a0be17295e57f45771fea1e45943f1d7f35`.

The base branch's repeated full-test failures are kernel-confirmed Docker VM
global OOM. With no running containers, Docker Desktop was restarted with its
memory setting increased from 8092 to 16384 MiB; the engine reports
16,746,119,168 bytes of guest memory. These five personal checks run afterward.
The base full retry is serialized ahead of further personal database work.
More VM headroom does not establish a root-cause repair or full-root PASS.
PR65 comment 5655979728 now retains the clean-source configured evidence and
unchanged producer/validator/publication and runtime/SDK combinations.

The next test-only slice extends the existing private conversational host with
an explicit launcher-owned `source_contract`, closed to PARTICIPANT/PERSONAL.
The model still supplies only query/evidence selectors. The original history
launcher fixes PARTICIPANT; the personal configured case fixes PERSONAL and
uses the existing installed v2 operations. Missing/unknown profiles and wrong
response versions fail without trying another endpoint family. Original
private context, credential redaction, current reads and output publication
remain in the same host. No production endpoint, policy, SDK, protocol or
storage contract changes.

The seam is the launched tool process over the public memory/evidence APIs,
plus the existing configured receiver case. A new personal-host regression
first fails with OUTPUT_UNAVAILABLE before a public read (0.509 seconds,
`/tmp/engram-personal-consumer-host-red-20260914.log`). The minimal explicit
selection makes all four host cases pass in 3.956 seconds; the completed five
cases, including absent/unknown profiles and wrong-version refusal, pass in
4.766 seconds (`/tmp/engram-personal-consumer-host-complete-20260914.log`).
The two compiled completion-file cases pass in 0.02 seconds after a 17.18-second
build via `cargo test --locked -p engram-hub --test homewalk_native_import consumer:: -- --nocapture`.

The opt-in personal hook opens only after deterministic cold-Hub query and
exact evidence proof. Its second empty conversation follows independent public
EvidenceRead/MemoryRead revocation, with unexpired grants checked from the
public issuance receipts. Both three-minute windows, unchanged inventories,
subsequent cold restart and no new denied artifact are retained. The ordinary
case opens no host; the separate database-restart case rejects conversational
opt-in. Corrected root gates, fixed-point review and actual personal consumer
proof remain pending. Nonces are not model evidence; physical qualification,
correction/reversal and Homewalk-owned joint LOOP-A/B remain unverified.

The completed consumer-hook slice passes root fmt in 5.342 seconds and root
lint in 93.213 seconds. The latter has identical before/after working-source
SHA256 `de07f095b0f12806875bdaf80bfb99d3814cb6dfc5c458c92e86902767909e42`;
receipt `/tmp/engram-durable-gates-20260913/personal-consumer-lint-20260914.json`,
log SHA256 `2aba01b1c17087c90a3deecc6bd4c15054391064a5ed92c423fbbdf47dd15d34`.
C-02 regenerates canonically and verifies 645 identities. The normal lint
package opt-in remains disabled; clean-runtime package proof is separately
retained above. No full-root or actual personal conversation pass is claimed
by these static and process checks.

## Frozen personal consumer review, 2026-09-14

The two independent axes reviewed fixed
`97c3b776c8c788ea48999f7077edb2db330d851c...b5ed08630d22d9a1a474b78dd124a94dca8e74de`,
including the test-only increment from 328aead4. Their complete reports follow
verbatim. Their pending-execution statements describe review time; the later
conversational and terminal root receipts below retain the subsequently
observed results.

### Standards

Standards review: `97c3b776c8c788ea48999f7077edb2db330d851c...b5ed08630d22d9a1a474b78dd124a94dca8e74de`. Reviewed every incremental `328aead4...b5ed0863` hunk and interactions with the previously reviewed runtime/installation boundaries. The independently closed installation-documentation correction remains closed.

Zero documented violations / zero implementation defects / zero actionable heuristic smells.

`consumer.rs` now requires an explicit `SourceImportContract`; both callers supply their intended profile. The private context remains bounded, owner-checked and restricted by filesystem permissions. `fresh_memory_tool.py` accepts only the closed PARTICIPANT/PERSONAL selection and keeps API, Scope, credentials and output paths under launcher control. Public arguments remain query/evidence selectors; missing or invalid selection and wrong-version responses cannot trigger another profile. Existing participant behavior, credential filtering, current reads, typed output failures and private atomic evidence publication remain intact.

The personal hook follows deterministic cold-Hub reads and exact image-evidence checks. It retains complete public grant receipts, verifies sufficient expiry time before entry, separately revokes EvidenceRead and MemoryRead through the public operator, then checks that grants remain unexpired after the revoked phase. Canonical inventories are compared around both barriers; subsequent cold restart and absent denied output remain covered. Ordinary execution opens no host, and database-restart execution rejects this opt-in. Completion nonces are correctly described as coordination, not proof of a model run.

The retained host RED fails before public dispatch; the completed five-test host suite passes in 4.766 seconds. The task report records two compiled completion tests passing. Verified durable receipts establish five configured cases at clean, unchanged 328aead4 and final lint exit 0 in 93.213 seconds with stable source identity and matching log hashes. Formatting completes; skipped package opt-in is disclosed with separate package evidence retained. This reviewer ran no builds, tests or database work.

All six changed inventory hashes match frozen bytes across 645 entries; the ledger preserves its previous prefix. DCO, settled approval and provenance remain recorded. This increment changes no production/API/SDK, protocol, generated or database bytes, so their preceding compatibility and generated-code review coverage remains applicable.

Actual personal conversational proof and the full R root test remain pending, alongside broader physical/joint acceptance. These are disclosed evidence gaps, not additional implementation findings. All twelve supplied smell heuristics were considered; no new hunk warrants an actionable judgment-call finding.

### Spec

# Spec review — personal conversational hook

Reviewed immutable `97c3b776c8c788ea48999f7077edb2db330d851c...b5ed08630d22d9a1a474b78dd124a94dca8e74de`, focusing on `328aead4..b5ed0863` and interactions with the previously reviewed runtime. Verified base remains `97c3b776`. The exact user objective, approved personal scope and fixed 3def/29ff/58e inputs govern this bounded assignment; campaign status remains PROPOSED. Prior findings remain closed. Read-only source and retained-receipt review; no tests, builds, database operations or repository edits.

**Spec findings: 0.**

**(a) Missing/partial requirements:** none identified within the declared hook. The objective requires “First prove the required questions using deterministic public queries” (`pasted-text-1.txt:149`) and a “minimal tool-facing wrapper” using authorized Engram reads (line 151). The personal barrier follows installed cold-Hub query and exact evidence checks. Actual personal conversational execution and the full R root gate remain explicitly pending; physical qualification, personal correction/reversal and Homewalk-owned joint acceptance are separate unverified objective requirements, not proof supplied by this checkpoint.

**(b) Scope creep:** none. The change is confined to tests, their manifest and handoff/evidence documentation. The trusted launcher selects the closed PARTICIPANT/PERSONAL contract; both callers are explicit. Model arguments cannot choose a profile or invoke a fallback. Production API/SDK, participant behavior and approved policy boundaries are unchanged. This preserves “Source/controller/read capabilities” and “explicit HUMAN confirmation” (`docs/campaigns/persistent-memory/APPROVALS.md:51–53`).

**(c) Incorrect implementation:** none found. The objective requires exact evidence access (line 153) and says “Do not leak denied memory through cached summaries” (line 155). The host forwards current public reads, refuses missing/unknown contracts and wrong response versions, preserves typed denial and publishes no denied teaching output. The personal flow independently revokes EvidenceRead then MemoryRead, checks unexpired issuance receipts and unchanged canonical inventories, and requests a second empty conversation. The handoff correctly requires its retained denied query/answer and states that completion nonces alone do not establish model or joint proof (`specs/homewalk-demo/v1/native-import-client.md:686–699`). Retained five-case host results pass; they are not actual personal-agent acceptance.

Review totals: Standards 0; Spec 0. No unresolved finding on either axis.
The exact reports are also retained in
`docs/campaigns/persistent-memory/evidence/personal-consumer-reviews-b5ed0863.tar.gz`,
2627 bytes, SHA256
`4eda1eef2b5ee5f6b3d59811fb2737cd6f9cf83caef2187b6364d900e7e9ead5`;
archive readback matches both original reports exactly.

## Actual personal conversational proof at b5ed0863, 2026-09-14

Two genuinely fresh conversational consumers now pass the configured personal
receiver journey at clean `b5ed08630d22d9a1a474b78dd124a94dca8e74de`.
The original producer/validator/publication remains 3def75f/29ffae6/58e01bc.
The explicitly configured test command was
`bash tests/homewalk_demo/native_import_postgres.sh native_startup::source_import::image_teaching::personal::personal_original_source_and_human_teaching_need_no_participant_journal`,
with all three private original-input paths, package integration and
`ENGRAM_MEMORY_CONSUMER_CONTROL` enabled. The durable receipt records identical
clean source before and after, exit 0 in 282.142 seconds, from
2026-09-14T10:04:57.952296Z to 2026-09-14T10:09:40.094561Z:
`/tmp/engram-durable-gates-20260913/personal-b5ed-conversational-20260914.json`;
log SHA256 `9585a62d200d84d459f288a4fddfd9d824f2d9c6692a3c904c73ec0723c71394`.
Two pre-launch Docker-list timeouts (8 and 25 seconds) recovered without a
restart or other mutation; the fixture started only after a successful empty
running-container inventory. They are not failed fixture executions.

The existing deterministic case first admits the unchanged original source and
a separately signed synthetic HUMAN decision through public owners. It creates
legitimate OBJECT/PLACE identities, stores a HUMAN PROPOSED Claim, reconciles
the installed client's same key, cold-restarts the Hub and reads the original
teaching and selected evidence without reseeding. The first external consumer
then makes three successful installed public commands: name query, exact-ID
query and exact evidence read. Its 97-word answer preserves HUMAN testimony,
PROPOSED status, zero initial confidence, canonical Claim/assertion references,
the evidence link and absence of an independently qualified observation.

After independent public EvidenceRead and MemoryRead revocation, a second new
consumer makes one current name query. It receives exit 1, empty stdout and
typed HTTP403/REMOTE_FAILURE. Its 29-word answer reports denial without the
earlier teaching, place or canonical IDs. The fixture separately checks
EvidenceRead denial while memory remains readable, subsequent memory denial,
unexpired grants, unchanged canonical inventories and denial after another
cold Hub restart. Both phase completions follow actual recorded model calls;
the parent validates the audits and supplies the exact completion nonce at
137.628 and 93.877 seconds, within the unchanged three-minute windows.

The consumer tasks are `/root/personal_fresh_authorized_b5ed_20260914` and
`/root/personal_fresh_second_b5ed_20260914`, both `fork_turns=none`. Neither prompt
contains an answer, place, canonical ID or capability; the second gets no
earlier answer or revocation status. Each trusted launcher fixes the PERSONAL
contract, API, Scope and credentials. This is an instruction-bound public-tool
consumer proof, not an adversarial filesystem sandbox.

The selected MCAP is 63687 bytes, SHA256
`2f369282fbbca53ee69e397408d3fa38cd9eb4e5883e72d3e4a92b77b5f77b26`.
Independent parsing compares all seven selected messages, including channel
ID, sequence, log/publish clocks and payload, with the unchanged original
1475138-byte MCAP, SHA256
`89b212e2770ce52ca9f8745aa364bd1d725ac65f75ee5ae7dad39cbe96d7c266`.
The whole files differ: the served artifact is a bounded selected-message
container, not a byte-identical copy of the full original.

The exact installed private package was copied before cleanup. Its provenance
records `source_commit=b5ed08630d22d9a1a474b78dd124a94dca8e74de` and
`source_dirty=false`: wheel 182260 bytes, SHA256
`fbaa1a6c51b755b4d23d4748b4f19ec4c5e7ff4c5aa49184a5996ea49646b521`;
sdist 140145 bytes, SHA256
`ec26164d7c87812b3c96630d56ac7929e343c2071b20e9fe5fe3e8bc373d0966`;
embedded provenance 14735 bytes, SHA256
`f692e0a4f823338986521dc7f83a1b8f5fdaca32caed29be55bf7d2a6161384a`.
The production SDK source is unchanged from 26b788bc, but the package bytes
and provenance identify this tested commit; they do not reuse the 26b788bc
artifact hashes or imply that Homewalk has adopted a new package.

Private root:
`/var/folders/1f/gg52xqbs755b3k4spgjxvmgh0000gn/T/engram-personal-consumer-b5ed0863-20260914-yk7p8ku9`.
It retains exact prepared prompts and transmitted-prompt hashes, spawn metadata,
raw calls/answers, parent scripts and their identities, validation receipts,
selected evidence and installed package. Raw authorized audit SHA256:
`f8084b5956d2abe1b86165599fa369a3175a2039fc51c812e37888258fde7994`;
denied audit: `fdd4517fcc5aa347970639e2b01f5a3ec4a780a4109316939d8eeddbda5ac90a`.
The post-run audit retains the independent message comparison and answer review.

The fixture removed its private context, Scope and launcher and its exact
container. The parent had recorded that running container's ID, creation time
and sole anonymous PostgreSQL mount before either conversation. After terminal
success it verified container absence, exact volume identity/creation and no
remaining container references, removed only that volume without force, and
verified its absence. Cleanup receipt SHA256:
`516f8819f4917108c41710d6a1310e539e4692ccda8a2d01d314ddf22682eb89`.
No old anonymous volume or unrelated container was targeted. Historical
authorized evidence/audits remain retained under the explicit local policy.

This proves actual configured receiver, installed client and conversational
execution over unchanged synthetic producer material with synthetic receiver
authority and HUMAN decisions. Physical capture, empirical observation
qualification, personal correction/reversal, a second personal object and
Homewalk-owned joint LOOP-A/B remain separate unverified acceptance cases.
The personal full-root gate starts afterward at the same clean b5ed0863 pin;
its terminal result is recorded separately when available.

A durable private copy retains 36 exact files, including both raw conversations,
prompts, parent scripts, package, evidence and terminal fixture log/configuration:
`/Users/rohanparmar/Documents/Codex/engram-personal-consumer-b5ed0863-20260914.tar.gz`.
It is 359601 bytes, SHA256
`7f8f1bef0da363b6db0d65c6921382b2a65af7e8dec71b7d894f41dcffe024fc`.
Every archive entry was read back and matched against its original bytes/hash;
the neighboring `engram-personal-consumer-b5ed0863-20260914-archive.json` retains
the complete file inventory. Archive and inventory are mode 0600. No private
capture/audit/package archive is added to Git.

## Terminal personal full-root gate, 2026-09-14

The complete root test passes at clean
`b5ed08630d22d9a1a474b78dd124a94dca8e74de`, with identical HEAD and empty status
before and after. Command:
`./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test`.
All three exact original personal-input paths are configured, with
`ENGRAM_NATIVE_IMPORT_PACKAGE_INTEGRATION=1`. The run starts at
2026-09-14T10:11:26.127589Z and finishes at 2026-09-14T11:26:48.069728Z:
exit 0 after **4521.923 seconds**, ending with Foundation test gate completion.
Receipt `/tmp/engram-durable-gates-20260913/personal-b5ed-full-20260914.json`;
log SHA256
`8dc1395d2d81746a8c9cbc4f2871c4e59e1d440ed27dfe9391db3bccaac22393`.

All 419 ordinary site-ledger cases and three actual database-process restart
cases pass: 422 distinct case headers in total. The restart cases cover the
installed native client, original image teaching and personal original teaching.
All 35 projection-guard cases, telemetry, Python/Rust/TypeScript/C++ golden
conformance and the 256-case property smoke pass. The property seed is
`a782d05facbf842afbbfb160af1c6a8cd19b4d4d64143714a45ff5213dfd3bc3`.
Dedicated PostgreSQL tests ignored by the ordinary Rust invocation run in the
separate database matrix; those ignores are not missing matrix evidence.

One optional persistent-demo real-services integration case is skipped because
`ENGRAM_PERSISTENT_DEMO_INTEGRATION` is unset; its six ordinary controls pass.
Mise updates 28 platform lock entries and skips four unavailable platform
entries; lockfile drift verification passes with the tracked file unchanged.
Cached CMake working-compiler checks report skipped; these are configuration
checks, not unexecuted C++ tests. The larger 16384 MiB Docker setting is the
same recorded workaround used for the successful base gate; this result does
not establish an OOM root-cause repair.

The base branch's three documentation commits, ending at
`743c90a51d4c5d823117a9f2151e90eb019ca624`, are merged afterward. The sole conflict
is the append-only engineering ledger: both exact histories are preserved,
followed by this checkpoint's new evidence. No production, SDK, test, protocol,
configuration or database bytes change relative to tested b5ed0863. The
following documentation checkpoint records its own format/lint validation;
the full-root receipt above identifies the actual clean tested pin.

This closes the personal frozen-review, configured-receiver, installed-client,
actual conversational and full-root gates. Physical capture, empirical spatial
qualification, personal correction/reversal, a second arbitrary personal object
and the Homewalk-owned joint LOOP-A/B runner remain unverified. Phone interaction
remains paused by the owner.

## Documentation merge validation, 2026-09-14

Root `just fmt` passes in 4.683 seconds; root `just lint` passes in 84.978 seconds.
Both durable receipts preserve the same before/after working-source SHA256
`486119792e570f21c26e24d7b2deb6c5ce45cf5e92aa5abee424cc6a90216c66` at HEAD b5ed0863:
`/tmp/engram-durable-gates-20260913/personal-terminal-docs-fmt-20260914.json`
and `personal-terminal-docs-lint-20260914.json`. Their log SHA256 values are
`4a45a9a12225d5ab248ea5dcf966d7e78268960263ecc571bcbdb58124a60953`
and `40e96625407940c1dae506e0a3bd00761e2bf3ebd212915044bf486a7d80e377`.
The normal lint package opt-in is disabled; the preceding clean full test runs
it explicitly. No further full-root run is performed for these four
documentation/evidence files; the preceding complete 4521.923-second gate
covers the identical executable, test and machine-contract bytes. This final
receipt paragraph is appended after those checks and passes the narrow diff
and document-boundary audit before commit.

The merge preserves the complete previous personal ledger prefix and every
incoming historical ledger section byte-for-byte. The incoming fresh-agent task
report exactly matches 743c90a5. Both archived review files exactly match their
original reports. No merge markers remain, and the staged diff contains only
two task reports, the append-only ledger and the two-report evidence archive.
