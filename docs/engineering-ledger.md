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
- **Decision D-0001:** Engram will be developed and run on localhost. Sites and
  hosted-site scaffolding are explicitly out of scope. Work proceeds on
  `task/<task-id>-<slug>` branches and verified milestones merge into `main`.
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
- **Decision D-0005:** Engram-owned code uses Apache-2.0 and contributions use
  DCO 1.1 without a heavy CLA. Third-party model weights are external,
  content-addressed artifacts unless a later reviewed distribution process
  proves license, provenance, integrity, and redistribution rights.
- **Decision D-0006:** Public semantic, protocol, locked-decision, and material
  governance changes use Engram RFCs. Maintainer authority never bypasses tests,
  review, DCO, safety rules, or required human approvals.
- **Decision D-0007:** Governance contracts are executable repository metadata:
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
