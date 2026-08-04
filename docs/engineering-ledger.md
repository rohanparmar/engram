# Engram engineering ledger

This append-only ledger is the durable handoff record for Engram. Every task
branch must add an entry before merge. If an earlier entry is wrong, append a
correction; do not silently rewrite historical decisions or acceptance claims.

Each entry records:

- task and branch status;
- implementation and completion notes;
- exact acceptance evidence;
- decisions, alternatives, and why the chosen path won;
- security, performance, and operational implications;
- edge cases and known limitations;
- guidance and dependencies for future tasks;
- merge and rollback notes.

Detailed task evidence lives in `docs/task-reports/` and is linked from the
corresponding entry.

## 2026-08-04 — Specification baseline

- **Status:** Complete
- **Branch:** `docs/spec-baseline`
- **Main merge:** `e4e4bd9`
- **Completion:** Added all six supplied Engram v1.0 specification artifacts;
  both YAML documents parsed successfully before commit; pushed the source
  branch and merged it into `main`.
- **Decision D-0001:** Engram will be developed and run on localhost. The
  OpenAI Sites product, hosting workflow, and Sites-specific scaffold are out
  of scope. Engram's own site-level Hub, Inspector, data-sovereignty boundary,
  and later site-product milestones remain fully in scope and run locally
  during development. Work proceeds on `task/<task-id>-<slug>` branches and
  verified milestones merge into `main`.
- **Why:** This follows the user's operating constraint and the product's
  local-first, no-mandatory-cloud invariant.
- **Edge cases:** The supplied bundle is flattened rather than split into the
  eventual `docs/`, `proto/`, `db/`, `api/`, and `config/` contract layout.
  Extraction must preserve the source-of-truth order and cannot invent missing
  machine contracts.
- **Future guidance:** Begin with `M0-001`; do not skip dependencies. Treat the
  structural validation report as input evidence only, not as proof that SQL or
  Protobuf compiles.

## 2026-08-04 — M0-001 create the monorepo skeleton

- **Status:** Complete; acceptance evidence is recorded in
  [`task-reports/M0-001.md`](task-reports/M0-001.md).
- **Branch:** `task/M0-001-monorepo-skeleton`
- **Completion:** Established the Rust, Python/uv, TypeScript/pnpm, and
  C++/colcon workspace roots; created every public repository boundary; added
  the stable `just` command surface, local doctor/bootstrap scripts, generated
  code separation, repository tests, and contributor-facing layout guidance.
- **Decision D-0002:** Keep `just doctor` non-mutating and informative even when
  tools are missing; keep `just bootstrap` strict. This makes the first command
  useful on a clean machine without falsely claiming the machine is ready.
- **Decision D-0003:** Generated bindings live only in `gen/<language>/`.
  Hand-edited contracts remain in `proto/`, `db/`, `api/`, and `config/`.
- **Decision D-0004:** Milestone gates are enforced in addition to YAML edges.
  The graph currently omits some dependencies between CI, schema, docs, and
  security tasks, and several demo/gate tasks are terminal sinks. Later work
  must not use those omissions to skip a milestone gate.
- **Decision D-0005:** Tasks that necessarily precede M0-006 may reach
  task-local `DONE` on complete local acceptance evidence so they can unlock
  the CI task. M0-006 must then run those checks in CI and backfill the evidence;
  any failure reopens the originating task. Milestone M0 cannot complete until
  that CI evidence is green. This resolves the graph's bootstrap cycle without
  weakening the global definition of done.
- **Edge cases:** The current host still lacks Rust, pnpm, CMake, and colcon.
  `just doctor` reports each with a recovery hint; `just bootstrap` therefore
  fails closed until `M0-002` pins and installs the toolchain.
- **Operational note:** Installing `just` and `shellcheck` triggered Homebrew's
  automatic cleanup, which removed the Homebrew `mongosh` installation and its
  dependencies. `mongosh` was immediately restored from Homebrew core and
  verified at version 2.9.2; the separately installed Node 24 executable
  remains the active `node` on PATH.
- **Known task-graph gaps:** All 172 original task `risk_notes` arrays are
  empty, required tests are prose rather than uniform verifier commands, and
  M0-006 does not declare M0-007/M0-010/M0-011 as dependencies. Record risks
  per task now and normalize the executable gate model during the repository
  documentation/CI foundation work.
- **Future guidance:** `M0-002` and `M0-003` are the next two unblocked tasks
  and may proceed in parallel on isolated worktrees. Do not begin protocol or
  product logic until their required foundations are merged.
- **Rollback:** Revert the task merge. This slice contains repository structure
  and developer tooling only; it does not migrate or mutate product data.

## 2026-08-04 — M0-001 review correction

- **Status:** Complete
- **Corrections:** Clarified D-0001 so “no Sites” cannot be misread as removing
  Engram's own site runtime; aligned Cargo metadata with the locked target
  namespace; narrowed the README's doctor claim; and made the pre-CI evidence
  rule explicit in D-0005.
- **Edge case:** A read-only uv probe created a 76 KB ignored `.venv` in the
  main worktree. It was removed after inspection; it contained only activation
  scripts and metadata and is fully recreatable.
- **Future guidance:** M0-002 must replace presence-only workspace checks with
  exact version and semantic manifest validation. M0-006 must provide the
  deferred CI evidence for M0-001.

## 2026-08-04 — M0-003 licensing, governance, and contribution contracts

- **Status:** Complete; acceptance evidence is recorded in
  [`task-reports/M0-003.md`](task-reports/M0-003.md).
- **Branch:** `task/M0-003-governance`
- **Completion:** Added canonical Apache-2.0 licensing, NOTICE, verbatim DCO 1.1,
  contribution/governance/conduct/security policies, public maintainership, an
  RFC template, complete GitHub issue and PR templates, and executable DCO,
  license, bundled-weight, and repository-metadata gates.
- **Evidence:** `just fmt`, `just lint`, `just test`, the three task-specific
  policy tests, ShellCheck, all eight GitHub YAML parses, and a byte comparison
  against Apache's canonical license text passed. Signed implementation commit
  `ddc807d` passes the DCO range check against `origin/main`.
- **Decision D-0006:** Engram-owned code uses Apache-2.0 and contributions use
  DCO 1.1 without a heavy CLA. Third-party model weights are external,
  content-addressed artifacts unless a later reviewed distribution process
  proves license, provenance, integrity, and redistribution rights.
- **Decision D-0007:** Public semantic, protocol, locked-decision, and material
  governance changes use Engram RFCs. Maintainer authority never bypasses tests,
  review, DCO, safety rules, or required human approvals.
- **Decision D-0008:** Governance contracts are executable repository metadata:
  local root lint and test gates verify policy presence, links, required review
  prompts, DCO sign-offs, and the no-bundled-weight boundary.
- **Security:** Vulnerability reporting is private by default; issue forms warn
  against public disclosure. No secrets, evidence, runtime, dependencies,
  datasets, physical dispatch, or model weights were introduced.
- **Known limitations:** GitHub settings and CI do not enforce these local gates
  until M0-006. The license scan is a smoke test rather than a complete legal,
  SBOM, malware, secret, or dependency-vulnerability review. The project starts
  with one public maintainer and no production security-response SLA.
- **Future guidance:** M0-006 must make the DCO/license/metadata checks required
  PR gates; M0-011 must add full supply-chain and threat-model coverage; M0-012
  must exercise the documented release process.
- **Rollback:** Revert the M0-003 commits. They affect repository contracts and
  local validation only and create no external or runtime state.

## 2026-08-04 — M0-003 main synchronization correction

- **Status:** Complete
- **Correction:** Merged M0-001 review correction `a8903b3`, preserving its
  D-0005 pre-CI evidence rule and the complete M0-003 ledger entry. The
  branch-local M0-003 decision labels D-0005 through D-0007 are D-0006 through
  D-0008 in the merged ledger so decision identifiers remain unique.
- **Namespace alignment:** Updated vulnerability and governance links from the
  development remote to the locked `generalrobotics/engram` target namespace.
- **Evidence:** Re-ran all root, DCO, license, metadata, shell, YAML, canonical
  license, and whitespace gates after conflict resolution and after the merge
  commit.

## 2026-08-04 — M0-002 pin the development toolchain

- **Status:** Task-local complete under D-0005; acceptance evidence is recorded
  in [`task-reports/M0-002.md`](task-reports/M0-002.md). M0 remains open until
  the broad M0-006 matrix backfills milestone evidence.
- **Branch:** `task/M0-002-pin-toolchain`
- **Completion:** Pinned the cross-language toolchain, committed Cargo/uv/pnpm
  and four-platform mise locks, added a checksum-verified bootstrap, created an
  immutable multiarch core devcontainer, documented platform/ROS boundaries,
  and made exact version, lock drift, and container digest checks executable
  locally and in GitHub Actions.
- **Evidence:** `just bootstrap`, `just doctor`, `just fmt`, `just lint`,
  `just test`, the remote digest gate, negative drift fixtures, and an amd64 +
  arm64 devcontainer build passed. GitHub clean-checkout run
  [30928689723](https://github.com/rohanparmar/engram/actions/runs/30928689723)
  passed the exact bootstrap, all root gates, remote index/child digest checks,
  and the final generated-lock diff at commit `0ca89b1`.
- **Decision D-0009:** `versions.lock` is the reviewed cross-language authority;
  native manifests own their ecosystem pins, and `mise.lock` owns resolved
  artifact URLs/checksums for Linux/macOS on x86_64/arm64. Equality and negative
  fixture tests fail closed when the duplicated pins or dependency locks drift.
- **Decision D-0010:** Managed state is repository-local and platform-scoped at
  `.cache/mise/<platform>/`. Bootstrap writes a local environment receipt only
  after validation. Doctor reads that receipt with Corepack networking disabled
  and verifies every executable resolves inside the platform root, so it cannot
  auto-install tools or cross-load Mach-O binaries inside Linux.
- **Decision D-0011:** The core devcontainer uses the immutable, non-root,
  multiarch mise image; it does not pretend to be the ROS environment. ROS 2
  Lyrical remains bounded to the separately locked Ubuntu 26.04 image and system
  Python 3.14, while Engram Python remains isolated at 3.12.13.
- **Decision D-0012:** The task-local `toolchain-locks` workflow runs on every
  push and pull request rather than relying on a fragile manifest path list.
  M0-006 will consolidate it into the complete named quality-gate matrix without
  weakening these checks.
- **Compatibility choice:** CMake 4.2.3 was selected instead of the newer 4.4
  line because it matches Ubuntu 26.04's baseline and is the safer pre-ROS
  compatibility point. Any upgrade requires an actual Lyrical/ament smoke test.
- **Edge cases:** Corepack requires the npm SRI converted from base64 to semver
  build-metadata hex; the original base64 form is invalid. Empty workspaces also
  require Cargo `generate-lockfile --locked` and Buf config validation until
  M0-004 adds real packages and Protobuf files.
- **Operational note:** An early isolation probe installed exact Rust 1.97.1
  into the user's pre-existing rustup home before the wrapper set local
  `RUSTUP_HOME`/`CARGO_HOME`. It was left intact to avoid deleting potentially
  shared user state. The final bootstrap never uses it. The superseded 2.2 GB
  shared cache was deleted; only the corrected platform cache remains.
- **Known limitations:** Rust's mise backend records the exact compiler version
  but does not emit artifact URLs in `mise.lock`; rustup uses HTTPS and verifies
  manifest/component checksums, but does not validate download signatures.
  Native root-gate evidence exists for
  macOS arm64 and Linux x86_64; Linux arm64 has locked artifacts and a successful
  image build but awaits the M0-006 runner. `buf.gen.yaml` intentionally has no
  plugins until M0-004 owns their exact versions and revisions.
- **Future guidance:** M0-004 must replace the empty Buf plugin list with locked
  generators and run real schema lint/generation. M0-006 must retain this
  workflow's frozen-lock and digest semantics, add selected native arm64 jobs,
  and set an explicit DCO base. ROS tasks must never mix Python 3.14 system
  packages with the uv 3.12 workspace. M0-011 must revisit the remaining rustup
  installer/provenance boundary as part of the full supply-chain threat model.
- **Rollback:** Revert the M0-002 commits and remove only the ignored
  `.cache/engram-tools/` and `.cache/mise/` task caches if disk recovery is
  desired. Historical GitHub Actions runs remain as external audit records; no
  product data, service, credential, database, or runtime resource was created.

## 2026-08-04 — M0-010 docs, ADR, and RFC infrastructure

- **Status:** Task-local complete under D-0005; acceptance evidence is recorded
  in [`task-reports/M0-010.md`](task-reports/M0-010.md). M0 remains open until
  the broad M0-006 quality matrix backfills milestone evidence.
- **Branch:** `task/M0-010-docs-infrastructure`
- **Completion:** Added a strict local documentation site, product principles,
  glossary, architecture overview, ADR process/template, explicit ADR/RFC/ledger
  routing, virtual protocol/API inventories, localhost preview, repository-aware
  link enforcement, and root-gate integration.
- **Evidence:** `just docs`, `just docs-check`, `just fmt`, `just lint`, and
  `just test` pass. Negative fixtures prove missing Markdown files, anchors,
  canonical root documents, and raw-HTML targets fail closed. A live preview
  served on `127.0.0.1:8010` and returned the Engram page without binding a
  public interface. GitHub clean-checkout run
  [30931835811](https://github.com/rohanparmar/engram/actions/runs/30931835811)
  passed bootstrap, both root gates including docs, remote container resolution,
  and lock drift at commit `6a2f3a8`.
- **Decision D-0013:** Use exact MkDocs 1.6.1 as a docs-only uv dependency with
  its built-in theme and a repository-owned `File.generated` hook. A trial of
  the latest Material/gen-files combination emitted ecosystem migration warnings
  and added an unnecessary fork dependency, so it was removed before commit.
  MkDocs is sourced from PyPI, licensed BSD-2-Clause, and locked with artifact
  hashes and all transitive dependencies in `uv.lock`.
- **Decision D-0014:** Link validity has two layers. MkDocs strict validation
  owns published document/anchor semantics; the repository-aware checker also
  validates Markdown and raw-HTML targets, maps canonical GitHub source links
  back to local root files, rejects repository escapes, and recognizes only the
  two virtual reference pages created by the hook.
- **Decision D-0015:** ADRs record internal implementation choices, RFCs own
  public protocol, compatibility, safety, security, privacy, locked, and
  governance semantics, and the engineering ledger owns append-only execution
  evidence. No record type may bypass another record's gate.
- **Edge cases:** `api/README.md` is scaffolding and is not advertised as a
  machine contract. Recursive `proto/**/*.proto` discovery and a nested fixture
  prove compatibility with M0-004. The preview watches `docs/`, `proto/`,
  `api/`, and its generator hook. Port 8000 was already held by a pre-existing
  Python process, so validation used the supported `ENGRAM_DOCS_PORT=8010`
  override and did not disturb that process.
- **Operational note:** Before the implementation lock was committed, the root
  test correctly rejected the intentional `uv.lock` diff. It passed unchanged
  after the implementation commit. Generated reference pages are in-memory
  build inputs and never mutate `docs/`, `proto/`, `api/`, or `gen/`.
- **Known limitations:** The generated reference is an honest declaration and
  source inventory, not rich schema documentation. External Internet links are
  not fetched; canonical repository links are checked against their local target
  but may still be unavailable until `generalrobotics/engram` is published.
  Full dependency-license, vulnerability, and SBOM enforcement remains M0-011.
- **Future guidance:** M0-004 must keep canonical Protobuf below `proto/` and
  generated language code below `gen/`; this hook will discover it recursively.
  M0-006 must retain the docs build/link negatives as a named required check and
  may upload the static site as a CI artifact without hosting it. Later API tasks
  may enrich the generator from accepted descriptors/OpenAPI without committing
  duplicate source docs.
- **Rollback:** Revert the M0-010 commits and remove only the ignored `.venv/`
  and `.cache/docs/` task outputs if desired. Historical GitHub Actions runs
  remain as external audit records; no hosted site, product runtime, credential,
  database, user data, or physical state was created.

## 2026-08-04 — M0-004 EMP Protobuf contracts and compatibility gates

- **Status:** Task-local complete under D-0005; acceptance evidence is recorded
  in [`task-reports/M0-004.md`](task-reports/M0-004.md). M0 remains open until
  the broad M0-006 quality matrix backfills milestone evidence.
- **Branch and PR:** `task/M0-004-protobuf`; draft PR
  [#1](https://github.com/rohanparmar/engram/pull/1).
- **Completion:** Added the eleven prose-derived `engram.v1` sources, exact
  five-service RPC descriptors, 90 committed outputs across four languages,
  eight version/revision-pinned generators, a byte-bound sequence-1 draft
  descriptor, field-allocation policy, real positive/negative controls, root
  recipes/gates, and an all-push/pull-request workflow.
- **Evidence:** Clean `just proto-check`, `just fmt`, `just lint`, and `just
  test` passed. Generated output has 90 SHA-256 receipts and is byte-idempotent.
  GitHub runs
  [30936569293](https://github.com/rohanparmar/engram/actions/runs/30936569293)
  and
  [30936569256](https://github.com/rohanparmar/engram/actions/runs/30936569256)
  passed task-local and complete root gates at signed commit `513542a`.
- **Decision D-0016:** The supplied prose is the only available contract source.
  Preserve its package and public RPC shapes, but label every source and
  descriptor `DRAFT_NOT_RELEASED`; never call this reconstruction recovered or
  published stable v1. M12-001 alone may establish the first released baseline.
- **Decision D-0017:** Draft descriptor history is append-only and every latest
  entry is byte-bound to its exact recursive source receipt. Compatibility uses
  the immutable target-base commit's latest accepted descriptor, never a
  candidate-appended self-baseline. Removed fields and enum values reserve both
  name and number; deleted files/messages/enums and renamed or renumbered pairs
  fail closed. Sequence 1 has a one-time, explicit source-gap self-baseline.
- **Decision D-0018:** Generation uses exactly eight hard-allowed BSR remotes
  pinned by version and rebuild revision; `versions.lock` records BSR digest,
  upstream commit, source, and license. Preflight confines `clean: true` to
  `gen/{rust,python,cpp,typescript}` before Buf runs. Committed bytes plus a
  90-file hash manifest are the consumer path; remote generation is not claimed
  to be offline hermetic.
- **Decision D-0019:** Preserve section-04's direct domain responses and shared
  bidirectional `SyncMessage` envelope with per-RPC inline lint exceptions and
  exact descriptor assertions. `Any` is limited to `EventEnvelope.payload`.
  `Struct` at provisional core/context surfaces, string verification steps, and
  deterministic serialization remain explicit draft debt rather than silently
  acquiring stable-v1 semantics.
- **Rejected alternatives:** Do not fabricate a released baseline, add
  lint-only wrapper messages, compare a candidate to its own appended
  descriptor, run local/floating/output-escaping generators, or pull four
  runtime dependency stacks into M0-004. Each option either falsifies
  provenance, weakens compatibility, changes the specified wire shape, expands
  destructive generation scope, or crosses M0-005 ownership.
- **Edge cases:** Enum reserved ranges are inclusive in descriptor JSON while
  message ranges are half-open. Frame zero requires optional scalar presence.
  Protobuf-ES represents 64-bit integers as `bigint`, with decimal strings in
  ProtoJSON. Typed Prost does not retain arbitrary unknown fields on naïve
  decode/re-encode. Upstream generated files include whitespace that must remain
  byte-exact, so `.gitattributes` delegates `gen/**` drift to hash/idempotence
  gates rather than generic whitespace normalization.
- **Security and failure-closed notes:** Exact Buf `STANDARD`/`FILE` policy is
  executable; local/builtin/extra generators, comment-spoofed clean settings,
  output escapes, symlinks, generated files outside `gen/`, stale descriptor
  binding, rewritten history, and candidate-vs-itself compatibility all have
  negative controls. No released artifact, runtime dependency, secret, service,
  database, user data, deployment, or physical effect was created.
- **Known limitations:** Generated Rust/Python/TypeScript syntax and C++ include
  structure are checked, but language runtime imports, builds/linkage, and
  semantic round trips are not M0-004 acceptance evidence. Several `Struct`
  fields remain typing debt. BSR generation requires network access.
- **Future guidance:** M0-005 must own exact runtime dependencies, golden bytes,
  cross-language conformance, canonical hashing, `bigint`, and unknown-field
  behavior. M5 owns the typed verification DAG. M0-006 must retain the named
  gate. M12-001 owns release/version negotiation and the first stable baseline.
  Any future schema change appends evidence, preserves allocations, compares to
  the immutable target base, and uses an RFC for public semantic breaks.
- **Rollback:** Revert the M0-004 commits and remove only ignored local caches.
  Historical CI and PR records remain external evidence; no runtime or external
  product state needs repair.
- **Merge guidance:** Leave draft PR #1 unmerged until its evidence commit is
  green and a human accepts the source gap. Once merged, never rewrite sequence
  1; future candidates append evidence and compare to the immutable target
  base.
