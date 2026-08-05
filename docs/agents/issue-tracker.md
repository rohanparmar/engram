# Agent work routing

## Planned implementation

`Engram_Agent_Task_Graph_v1.0.yaml` is authoritative for milestone work,
dependencies, task status, branch naming, acceptance criteria, required tests,
and completion artifacts. The corresponding durable evidence lives in
`docs/task-reports/<TASK-ID>.md` and `docs/engineering-ledger.md`.

## GitHub

GitHub Issues in `rohanparmar/engram` are the community request and bug-intake
surface. GitHub pull requests are the review and integration surface. A GitHub
issue does not supersede the task graph unless the user or an accepted project
decision explicitly maps it to a task.

Read issue and PR state when it is relevant to the named work. Treat writes,
label changes, comments, closes, merges, and new issues as external mutations;
perform them only when the user asks for that action.

## Review source order

For a task branch, resolve review intent in this order:

1. task ID encoded in the branch or commit;
2. exact task block in `Engram_Agent_Task_Graph_v1.0.yaml`;
3. `docs/task-reports/<TASK-ID>.md` and linked RFCs/ADRs;
4. a spec path supplied by the user;
5. linked GitHub issue or pull request context.
