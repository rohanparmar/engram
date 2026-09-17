# SW-25 bounded stage-progress reducer — 2026-09-17

This coordinator-assigned slice supports construction composition and retained
progress. It does not complete SW-25's physical handoff, custody transfer,
reservation/fence transaction or restart acceptance. Source contracts:
`docs/campaigns/swarm-demo/source-v1/TASKS.jsonl` SW-09/SW-25 and
`INTERFACES.md` sections 2, 3 and 7. Parent task success never follows a pickup
or controller assertion alone.

`engram_mission::stages::StageState` freezes a bounded DAG for an exact named
parent subset. Definitions and projections are privately owned and read-only
through accessors. Each parent has at most 32 stages, a unique supported final
predicate and no disconnected or cyclic nodes. Every stage has a frozen
expected predicate. Begin requires all predecessors Verified; execution UUIDs
are unique across stages and parents. Original retries retain progress without
revision inflation. UNKNOWN retains identity and blocks successors; only
admitted reconciliation of that same execution may subsequently verify it.
Parent completion requires every stage, including the frozen final predicate.
Pickup, navigation and lift cannot be terminal predicates. No final inspection
predicate exists yet, so none is admitted.

This pure reducer does not authenticate callers, inspect signed observations,
change MissionSnapshot/TaskStatus, grant dispatch, or persist a parallel store.
The canonical owner must bind frozen definitions to trusted skill profiles,
check current authorization/fences and reduce existing admitted Event history.
Protocol and owner integration are a separate coordinated lane. A false result
means unresolved/nonverified and never releases physical custody. Old profiles,
registrations, machine contracts and generated files are untouched.

## Observed checks

Base `e38c958f`; isolated target `/tmp/engram-sw25-stages-target`. Commands:
`./scripts/mise.sh exec -- cargo test -p engram-mission --test stages` initially
failed (exit 101) because the public stage module did not exist. After the
implementation, `cargo test -p engram-mission` passed all 20 tests: 10 planning,
4 mission state and 6 new stage tests. The new tests cover malformed graphs,
predecessor join gating, UNKNOWN retention/reconciliation, exact retries and
replay, execution uniqueness, exact final predicate, nonterminal pickup and
invalid input with no mutation. `cargo fmt -p engram-mission` and
`cargo clippy -p engram-mission --all-targets -- -D warnings` passed (exit 0).
Logs are retained under `tests/swarm/stages/evidence/`.

Managed environment uses the existing root Engram tool cache and mise root;
no dependency or toolchain changes. No LIVE calls, policy changes or native
physical acceptance are claimed. Root fmt/lint/test and independent review are
coordinator-owned and pending integration; these narrow checks do not replace
the full campaign acceptance.
