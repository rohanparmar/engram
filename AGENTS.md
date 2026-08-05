# Engram agent instructions

Engram is a safety-sensitive, cross-language Physical AI system. Prefer the
smallest complete change, but never shrink required evidence, validation, or
review.

## Source of truth

For implementation work, read the exact task in
`Engram_Agent_Task_Graph_v1.0.yaml`, its dependencies, relevant sections of
`Engram_Product_Spec_v1.0.md` and `Engram_Requirements_v1.0.yaml`, then the
affected machine contracts under `proto/`, `db/`, `api/`, and `config/`.
Machine contracts and accepted RFCs outrank implementation convenience. Stop
and surface a conflict rather than silently weakening an invariant.

Use `docs/agents/domain.md` for glossary, ADR, and RFC routing. Use
`docs/agents/issue-tracker.md` to distinguish task-graph work from GitHub
issues and reviews.

## Delivery contract

- Work only on a task whose dependencies are `DONE`, unless the user assigns a
  different bounded objective.
- Preserve the task branch convention and implement one reviewable vertical
  slice. Never hand-edit generated files under `gen/`; regenerate them from
  canonical sources.
- Run the narrow checks for the changed surface, then `just fmt`, `just lint`,
  and `just test`. Report exact results and every skipped or unavailable check.
- Update the task report, documentation, compatibility/safety/provenance
  evidence, and engineering ledger when the task requires them. A passing test
  does not replace acceptance evidence.
- Use DCO sign-off (`git commit -s`) for commits. Do not claim benchmark,
  hardware, regulatory, safety, or test results that were not observed.
- Obtain the human approvals required by the specification before changing a
  locked decision, policy bundle, physical dispatch, retention/consent rule,
  model promotion, protocol release, or real-site deployment.

## Automatic agent skills

The repo-local skills under `.agents/skills/` are model-invoked. Apply them
automatically when their branch matches; Engram's source-of-truth and delivery
contract above always win.

- Any coding, design, refactor, dependency, or bug-fix task: use `ponytail` to
  minimize implementation complexity. It minimizes code, never tests,
  security, telemetry, documentation, generated bindings, or evidence required
  by Engram.
- Broken, failing, throwing, flaky, or slow behavior: use `diagnosing-bugs`.
- New or changed behavior with a testable seam: use `tdd`.
- Module/interface/seam design or restructuring: use `codebase-design`.
- Completed non-trivial changes, PRs, branches, or explicit review requests:
  use `code-review` against a fixed point and the exact Engram task/spec.
- An in-progress merge or rebase conflict: use `resolving-merge-conflicts`.
- External technical facts, standards, APIs, or source-reading legwork: use
  `research` and cite primary sources.
- Domain terminology or durable architectural decisions: use
  `domain-modeling` with `docs/glossary.md`, ADRs, and RFCs.
- Changes to agent instructions or skills: use `writing-for-agents`.

Installed sources, pinned revisions, licenses, and local adaptations are
recorded in `docs/agents/skills-provenance.md`.
