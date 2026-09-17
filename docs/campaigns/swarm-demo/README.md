# Engram-only swarm campaign

This is the execution record for the bounded simulation objective in the
[unchanged user handoff](source-v1/USER_HANDOFF.txt) and
[source plan](source-v1/START_HERE.md). The campaign is **in progress**. Its
source documents describe required behavior, not completed software.

The source import contains all 37 supplied bundle files plus the separately
attached handoff. [The import receipt](source-v1-import.json) freezes all 38
files, including the source manifest and authoring validation result omitted
from the source manifest's own hash list. The original manifest, task graph,
acceptance statuses, examples and schema candidates remain unchanged.

Implementation changes belong in this directory outside `source-v1/`.
[Status](status.json) and the append-only [campaign ledger](ledger.jsonl) are
separate from Engram's canonical milestone graph and the preserved source plan.
No canonical task or full product acceptance is marked complete by this slice.

## Available checks

```sh
just swarm-test SW-00
just swarm-test SW-01
python3 tests/swarm/scope_guard.py
python3 docs/campaigns/swarm-demo/source-v1/tools/validate_plan.py
```

These use an installed Python and `just`; the unchanged plan validator also
requires installed `jsonschema`. They do not install dependencies or call a
model. Tests create uniquely named temporary workspaces under
`.cache/swarm-foundation/`, and remove only those workspaces afterward.

The dispatcher `tools/swarm/task_test.py` registers SW-00 foundation, SW-01
contracts, SW-06 native components, SW-11 agent tools and SW-18 fleet scheduling.
Other known task targets return `NOT_IMPLEMENTED` with exit3; their component
tests and reports may exist without a complete registered task suite. Unknown
targets return `UNKNOWN_TARGET` with exit2. The dispatcher preserves each suite's
terminal exit status. A component test does not mark a task or campaign acceptance
complete. See the [current integration report](../../task-reports/SW-18-installed-launcher-20260918.md)
and [fixed-point review](../../task-reports/SW-18-checkpoint-review-20260918.md)
for actual startup, canonical component and browser evidence and the remaining
full-demo obligations.

## Protection and evidence

The [protected-path receipt](protected-paths.json) freezes 645 existing files:
original graphs/specifications, fixture and process dispatch surfaces,
Homewalk-named runtime/contracts, and repository-hosted CI configuration.
The scope check compares their bytes and rejects direct Homewalk references
in the new swarm runtime paths or swarm launcher recipes. It reads only this
Engram worktree. This source guard is partial A01 evidence; full A01 still
requires the completed product to build and run without Homewalk.

The formatter verifies the exact source-import receipt and every listed
file before excluding those files. An unlisted file in `source-v1/` remains
subject to formatting. Missing files, changed bytes, or symlinks fail closed.

[Development evidence](evidence/SW-00-development-20260917.manifest.json)
retains red/green commands, stdout/stderr and terminal exits. It includes
intentional failures and is explicitly not evidence for a single frozen
implementation revision. The coordinator owns baseline reconciliation, full
root gates, fixed-head review and the eventual acceptance manifest.

See the [SW-00 interim task report](../../task-reports/SW-00.md).
The [SW-01 interim report](../../task-reports/SW-01.md) records initial wire,
generated HTTP-model, four-language and installed native-tool checks. That suite
requires explicit pinned setup and local offline caches; it never downloads.
