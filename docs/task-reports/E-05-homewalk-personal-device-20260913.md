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
The publication lacks `manifest-validation.json`, and its validator still selects
old schemas/input identities. The exact producer gap was sent at
https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5653718242.
Corrected pins remain required; no validation receipt or consent-role substitute
will be fabricated.

Pure personal policy, privacy, export and session-manifest consistency checks
are implemented; no personal receiving profile is active. Root fmt/lint pass;
full test, both reviews and configured adoption remain pending. Private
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
Those commit identities are resolved; independent receipt/input verification
is in progress. This checkpoint does not yet adopt the new receipt or profile.
