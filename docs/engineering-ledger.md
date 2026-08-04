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
