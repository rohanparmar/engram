# E-05 personal-device receiving profile

Implementation in progress; no new personal profile is active or accepted.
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
