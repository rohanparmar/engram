# E-05 original history and current controller authority

Status: bounded implementation, root gates, package qualification and independent
review complete. Draft PR232 remains unmerged. Base PR231 source `995fc2fa48cf0e65a46e8a96f180b9b077683eba`, with its final
documentation `6cf1b070fdfe41c5778531b93cef8b6ecd98780f` fast-forwarded before
this candidate is committed.
The assigned integration objective overrides campaign scheduling; original
E-03/E-04/E-05/E-17 and C-03 acceptance states remain unchanged.

The public seams are CurrentConsentJournal enrollment, current-use checks and
effects transactions, the supported consent operator, configured source-import
and evidence HTTP interfaces, and a freshly installed public Python client.
Contracts live in the existing `specs/homewalk-demo/v1/current-consent-owner.md`
and additive `config/schema/homewalk-current-consent-v2.schema.json`.

## Change and compatibility

An explicit enrollment/v2 under the pinned 2271d48 authority/v4 keeps the original
historical corpus H separate from the cumulative current corpus C. C preserves
every original participant, grant and withdrawal value, and adds exactly one
independently authenticated current GRANTED record per covered participant.
Historical records never become canonical current-controller proofs.

The closed participant attestation binds the complete current grant intent,
controller key, exact profile, manifest, historical bytes, imported revision,
uses and deletion policy. It excludes exactly four derived proof/hash fields so
signing is acyclic: attestation, delegation, native grant, cumulative corpus,
verifier coverage, enrollment. All original native validators and hash domains
still run. Current use must select the authenticated current grants; historical
withdrawals still deny it. Enrollment retries cannot reset the later journal
head or remove a withdrawal. Original manifest bindings keep the exact H bytes.

Previous enrollment/coverage/attestation contracts remain closed and unchanged;
old profiles do not select v2. Public operator wrappers remain v3 with receipt/v1
and unchanged exact-file/hash arguments. No migration, dependency, original
fixture, native hash algorithm, startup-created grant or signing domain changes.

## Focused evidence

All logs below are under `/tmp/engram-current-authority-`. Seams and source maps
were traced in `/tmp/engram-2271d48-configured-positive-seam-20260913.md` and
`/tmp/engram-2271d48-consent-attestation-preimage-research-20260913.md`.

- `original-red-2.log`: behavioral RED, native-valid original/cumulative records
  and retained signed sources reach enrollment/v2 and fail InvalidCommand,
  0.24 seconds. `original-red.log` was a test module compilation mistake, not RED.
- `original-green.log`: enrollment, exact retry, current use and reopened owner
  pass, 0.66 seconds. `original-effects-green-2.log`: unchanged original bytes,
  native validation, final effects callback and closed-v1 refusals pass,
  0.42 seconds. The earlier effects run used an invalid test-only parse depth;
  the corrected depth is the canonical maximum 64.
- `original-substitutions.log`: nine resealed, native-valid signed counterexamples
  plus a valid control pass, 1.79 seconds. They cover changed grant expiry,
  purpose, modality, authority time, missing/changed historical grants, historical
  grant selection, unlisted current grants and mismatched coverage history.
- `historical-selection-2.log`: a separately authored synthetic active historical
  grant cannot authorize current I/O or effects when the current grant is not yet
  effective, 10.22 seconds. Producer-original timestamps are unchanged.
- `original-withdrawal-2.log`: signed withdrawal, exact append/enrollment retries,
  refusal to drop history and a reopened owner pass, 0.53 seconds. Earlier
  selection/withdrawal runs exposed a test-only temporary-borrow compile error.
- `closed-attestations.log`: eight signed native-valid negative attestation
  closures and a valid control pass, 1.26 seconds. Wrong profile, manifest,
  history, full controller key and grant intent are refused; unknown nested and
  duplicate JSON fields are rejected from the original bytes.
- `historical-withdrawal.log`: omitted/changed synthetic historical withdrawals
  are refused; preserving that withdrawal while adding a current grant still
  denies use, 0.48 seconds.
- `history-schema.log`: all three schema tests pass, 0.511 seconds. This checks
  closed required typed fields, old-version separation and the four excluded
  derived fields; these shape-only documents are not real grants.
- `original-public-operator.log`: actual operator source admission, lost enrollment
  output, authenticated exact retry, forged-signature refusal, signed participant
  source admission/append and preserved withdrawal pass, 2.00 seconds.
- `original-process-green.log`: untouched 2271d48 originals reach SOURCE_VERIFIED
  through the configured Hub and installed CLI, with lost POST reconciliation,
  cold receiver restart and capability revocation, 109.55 seconds. Earlier
  `original-process-red.log` was a test-only ArtifactVersion field typo;
  `original-process-red-2.log` lacked the offline wheelhouse environment;
  `original-process-red-3.log` reproduced AccessDenied because the new H source
  was not admitted. The shared fixture setup now admits it through the existing
  signed canonical source interface.
- `original-evidence-clean.log`: original selected MCAP after cold restart,
  seven original RGB messages, missing-file 503, exact restoration, corrupt-file
  403 and EvidenceRead revocation pass without timing probes, 20.20 seconds.
- `original-evidence-withdrawal.log`: the configured original-evidence path now
  uses actual public operator commands to append participant withdrawal. Fresh
  evidence reads and exact import retries then return 403 while their access
  capabilities remain live; exact journal retries preserve the withdrawal.
  This passes in 21.58 seconds. The legacy fixture retains independent
  EvidenceRead-capability revocation coverage.

- `legacy-configured-regression.log`: both existing configured source reconciliation
  and installed evidence/revocation tests pass, 4.90 and 7.42 seconds.
- `fmt.log`: root formatting passes. Offline pnpm installation initially reports
  ignored esbuild scripts; the repository CI installation command with
  `--ignore-scripts` succeeds in `pnpm-install-2.log`, with no policy change.
  The checkout-local pinned mise binary is independently SHA-verified for
  isolated offline package checks.

- `lint.log` initially rejects three internal struct names under Clippy. The
  wire fields are unchanged; internal types now use EnrollmentInput,
  CoverageInput and SensitiveZoneRule. Redundant test-fixture borrows were
  removed. Complete workspace/all-target Clippy then passes in 12.88 seconds
  (`clippy-2.log`), with no new lint exemptions.

## Timeout diagnosis

The first original evidence run timed out (`original-evidence.log`, 114.11 s).
`original-evidence-timing.log`, `original-evidence-isolated.log` and
`original-catalog-timing.log` then reached EVIDENCE_PENDING/RuntimeUnavailable
at source preparation; temporary probes measured 17.178 s resolving documents
inside the existing 20-second preparation deadline. No active containers
remained, but the Docker VM was consuming substantial CPU. Restarting the idle
Docker engine, without deleting resources, was followed by a full narrow pass
in `original-evidence-after-engine-restart.log` (20.03 s). All temporary probes
were removed; the clean run above passed again. This is an observed environment
recovery, not a proven general root cause or a performance guarantee. Production
20/30/35-second owner/client deadlines, limits and byte checks were not weakened.

## Evidence boundaries and pending delivery

Original files are the 2271d48 producer publication retained in
`specs/homewalk-demo/v1/fixtures/app-source-2271d48/`; its separate provenance
remains unchanged. The tests author separate synthetic installation, source
actors, current controller, keys and outer source assertion. They never rewrite
original history, fabricate proof preimages, or establish real participant
consent. They admit no MODEL candidate or HUMAN semantic payload.

Root formatting, lint, complete tests, fixed-point Standards/Spec review and
clean SDK provenance follow. Actual participant provisioning, image-based
identity/teaching semantics, qualified observation composition and the
Homewalk-owned joint runner remain unfinished. LOOP-A and LOOP-B are NOT_RUN.


## Runtime candidate and review correction

Clean runtime `8d9d6deed3ce427019ab13c311a478a58a0844e9` is published as draft
PR232, based on PR231 final docs. Root `fmt-3.log` and `lint-2.log` pass.
Full `just test` runs at this frozen source in
`/tmp/engram-current-authority-test-8d9d6de.log`; terminal results remain pending.
The original pnpm install's automatically added placeholder build setting was
removed before this published runtime commit; no dependency policy changed.

The independent Spec reviewer found obsolete current-controller blocker text in
local receiving, local operator and the app-source OpenAPI guide. This separate
documentation correction replaces it with exact v2 enrollment/source/signing
prerequisites and observed configured-original evidence. The runtime tree remains
frozen for full tests. Standards and Spec review receipts follow when terminal.

The clean SDK build at `/tmp/engram-current-authority-sdk-8d9d6de/dist/` has:

| Artifact | Bytes | SHA-256 |
| --- | --- | --- |
| Wheel | 155690 | `07790641fa3b43665f029feaeb43f4b7d4771dd13f86fbf0393c29f655ed73cd` |
| Source distribution | 117643 | `ae343446946e2872f7e15541348ea992bb6cd3e48ca2ce644fbeb16f6350aab2` |
| Source provenance | 12806 | `f3eb8d36153f030daa3103cb80633f77f9e20ff9161806e3a2c0cb8f2fdfd2a7` |

The provenance records source `8d9d6deed3ce427019ab13c311a478a58a0844e9` and
`source_dirty:false`. Build log is
`/tmp/engram-current-authority-package-build-8d9d6de.log`; all three offline
installed-package qualification tests pass in 3.208 seconds in
`/tmp/engram-current-authority-package-qualification-8d9d6de.log`. Distribution
version remains 0.1.0.dev0; consumers pin the exact source and distribution bytes.

The isolated guide-format attempt initially lacked local node dependencies; the
pinned offline CI install then succeeds. Root formatting passes in
`/tmp/engram-current-authority-review-docs-fmt-2.log` and strict docs checks pass
in `/tmp/engram-current-authority-review-docs-check.log` (2.20 seconds). The
installer-generated placeholder build setting was removed; package policy is
unchanged. This is setup evidence, not a receiver failure.


## Final fixed-runtime delivery receipt

Runtime `8d9d6deed3ce427019ab13c311a478a58a0844e9` remained clean throughout the
full root test. The process exited 0; `/tmp/engram-current-authority-test-8d9d6de.log`
ends with `Foundation test gate completed.` at line 75917. This supersedes the
historical pending statements above. Observed coverage includes six runtime-login
cases, 407 standard site-ledger PostgreSQL cases, the separate actual database
process restart (408 site-ledger case headers total), 35 projection-guard cases,
Python/Rust/TypeScript/C++ golden conformance and 256 property cases with PASS.
The restart receipt records the same database system identity and endpoint with
changed postmaster start time, observed stopped state and connection refusal.
Root fmt and lint had already passed at this runtime; they were not inferred
from the full-test result. Required runtime checks were not skipped.

The command was `./scripts/mise.sh exec -- uv run --frozen --group ci --group docs
--group conformance just test`, with the shared pinned ENGRAM_TOOL_CACHE_DIR and
ENGRAM_MISE_ROOT, PYTHONDONTWRITEBYTECODE=1, and both UV_FIND_LINKS and
ENGRAM_NATIVE_IMPORT_WHEELHOUSE selecting `/tmp/engram-memory-wheelhouse-20260912`.

Standards review `/tmp/engram-current-authority-standards-8d9d6de.md` records one
closed documentation finding, zero unresolved findings, zero demonstrated runtime
defects and zero actionable heuristic smells. Spec closure
`/tmp/engram-current-authority-spec-1addab1.md` records the stale-guide finding
resolved with zero unresolved findings. Both cover the immutable runtime against
base `6cf1b070fdfe41c5778531b93cef8b6ecd98780f` and separate guide correction
`1addab1d0e85ea1ad58dec3e507a05c7e0be338f`. The clean SDK identities and three
installed package passes remain as recorded above.

The final documentation checkout fast-forwarded to the reviewed guide correction
only after full runtime testing terminated. Actual participant provisioning and
upstream withdrawal synchronization, candidate-free HUMAN memory, qualified
physical observation and Homewalk-owned joint LOOP-A/LOOP-B remain unverified or
unfinished. Neither loop ran; SOURCE_VERIFIED and synthetic current authority do
not establish semantic or physical acceptance.

Final documentation formatting and strict docs checks pass in
`/tmp/engram-current-authority-final-docs-fmt.log` and
`/tmp/engram-current-authority-final-docs-check.log` (2.15 seconds).
