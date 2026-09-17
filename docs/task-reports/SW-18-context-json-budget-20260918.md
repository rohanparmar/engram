# SW-18 bounded context JSON pages

Source-v1 INTERFACES section 3 defines context reads with after-cursors and item
budgets. MissionContextRequest.max_tasks is a maximum. The owner measures
protobuf bytes, while the HTTP response is canonical JSON; a valid owner page can
therefore exceed the same HTTP byte budget.

The HTTP route now removes only trailing whole task contexts when JSON encoding
returns RESPONSE_BUDGET_TOO_SMALL. It retains the original authenticated snapshot,
mission sequence, visibility and task order. A trimmed page sets has_more and the
last retained task name as its cursor. The next read therefore recovers the
removed suffix. It does not rerun the owner query, discard fields within a task,
raise any cap, or suppress non-budget serialization failures. One indivisible
oversized task still refuses. Legacy pages that already fit are byte-identical.

Actual owned PostgreSQL and TCP reproduced a 400 budget refusal for a 21-parent
fixture under 7168 bytes. After the change, all parents traverse without duplicate
or skipped identities, every page retains one mission sequence and fits the JSON
budget, the unassigned worker sees no tasks, and a single oversized task still
returns 400. The two focused tests pass in 1.14 seconds. All 26 HTTP regressions pass in 5.35 seconds. The final
result and exact commands are retained in tests/swarm/mission_api/evidence/json-budget.
Setup/compile failures preceding the behavioral RED are retained separately.

This route fix complements the separately owned full-profile per-parent stage
projection; it does not make an oversized individual parent usable by itself.
No protocol or generated code changed. No dependencies, private inputs, provider
calls, policy activation or physical effects were introduced. Tests use synthetic
fixtures and an isolated disposable database with ownership-checked cleanup.
Focused inspector-api mission test Clippy with warnings denied passes in11.70s;
Rustfmt and git diff --check pass. Root fmt/lint/test and independent review
remain coordinator integration gates.
