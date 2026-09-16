# Source reconciliation

The coordinator started from a clean Engram checkout at
`5d808cbf78b883e404950777531360502812a8f4` on `main`. The handoff audit pin
`09b8c0c53069e9cc9315429ff124c9ba33a797ad` is an ancestor. The intervening six
commits are the already-merged native acquisition-clock work in PR #251.
That existing work is preserved; its implementation or acceptance is not a
swarm prerequisite. Initially there was one local worktree and only the local
`main` branch, with no uncommitted changes. Existing remote branches were
inventoried, not reset, merged or deleted.

This is the user-assigned bounded campaign under the root AGENTS exception;
there are no SW task IDs in `Engram_Agent_Task_Graph_v1.0.yaml`. The supplied
campaign graph controls swarm work. Canonical milestone status, specification,
requirements, legacy fixture dispatch and hosted-CI configuration stay intact.

Reusable current contracts include `EventEnvelope` admission, the Hub's
`append_local_candidate_event_in_transaction` and robot-scoped variant, RLS
context, immutable RobotManifest and Procedure binding, and Decision/Execution/
Outcome receipts. The starter decision evaluator and HTTP action route are
ownership-specific. A separately selected simulation decision path must not
invent ownership facts to make a navigation decision executable.

Authoritative transaction tables belong to the Hub's PostgreSQL owner.
Simulator checkpoints and journals preserve physical state/effect identity;
they do not become a second task-authority database. The browser is a read
projection. The operational verifier and private full-state evaluator remain
separate.

The baseline inventory was actually observed on macOS 26.5 (25F71), ARM64,
Apple M5 Max, 64 GiB RAM and a 40-core GPU. `just doctor` reported the exact
managed toolchain ready. These facts are not throughput or visual acceptance.
Baseline command logs are retained in the coordinator's
`.cache/swarm-evidence/baseline/`; terminal gate receipts are recorded
separately as they finish.
