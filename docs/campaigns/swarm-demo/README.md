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

SW-00 and the initial SW-01 contract slice are registered in `tools/swarm/task_test.py`. Every other
known task returns `NOT_IMPLEMENTED` with exit 3. An unknown target returns
`UNKNOWN_TARGET` with exit 2. The dispatcher executes the registered suite and
preserves its terminal exit status. Passing a task's development suite does
not mark the task or an acceptance case complete. The remaining RUNBOOK
commands are not yet implemented by this foundation slice.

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
