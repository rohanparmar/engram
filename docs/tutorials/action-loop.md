# From current ownership to one tied Outcome

This localhost demo connects persisted ownership, the deterministic action
Decision, commit-time rechecking, one observed Outcome, and the Inspector. All
data is synthetic and all listeners bind to literal loopback.

## Run the interactive loop

Docker and the repository-managed toolchain must be available. From the
repository root, run:

```bash
just demo-action-loop
```

From fresh disposable PostgreSQL 18 state, the command:

1. Seeds the existing Alice→Bob transfer fixture and projects the blue mug's
   current owner as Bob while retaining Alice→Bob history.
2. Evaluates `handoff_item` to Bob. The current Belief matches the recipient,
   so the fixed decision order returns `USE`.
3. Commits that still-current Decision and records one `SUCCEEDED` Outcome
   tied to its proposal and Decision.
4. Evaluates the same handoff to Alice. The recipient conflicts with current
   Bob, so the result is `INSPECT`.
5. Attempts the non-`USE` commit, receives HTTP 409, and proves that proposal
   has no Outcome.
6. Serves the ownership, Event, and action-decision Inspector pages, then
   monitors PostgreSQL, API, and UI until Ctrl-C.

Interactive output includes the fixture IDs, Bob and Alice proposal/Decision
IDs, Bob Execution and Outcome IDs, action endpoint URLs, Inspector URLs, and
the Docker-selected PostgreSQL loopback port. Open the printed
`decision_inspector_url`; use the printed API base, subject ID, and Bob or Alice
ID to evaluate another synthetic action. Each new evaluation deliberately
persists a new receipt.

## Read the unattended receipt

```bash
just demo-action-loop-smoke
```

A passing run includes:

```text
api_health_http_status=200
ownership_project_http_status=200
ownership_project=PROJECTED
current_owner=Bob
history=Alice->Bob
bob_evaluate_http_status=200
bob_decision=USE
bob_commit_http_status=200
bob_outcome=SUCCEEDED
alice_evaluate_http_status=200
alice_decision=INSPECT
alice_commit_http_status=409
alice_outcome=NOT_RECORDED
decision_ui_http_status=200
persistence=CURRENT:1,HISTORY:2,CURRENT_LINEAGE:1,HISTORY_LINEAGE:3
action_persistence=PROPOSAL:2,BELIEF_LINK:2,CLAIM_LINK:2,DECISION:2,OUTCOME:1,TIED_SUCCEEDED:1,CONSERVATIVE_OUTCOME:0
smoke=PASS
```

The exact action counts are intentional. Both evaluations retain the current
Belief and Bob Claim lineage, only Bob's `USE` Decision produces an Outcome,
and that row carries Bob's exact proposal/Decision foreign keys.

## Overrides and cleanup

The command accepts `ENGRAM_DEMO_API_PORT`, `ENGRAM_DEMO_UI_PORT`,
`ENGRAM_DEMO_CARGO`, `ENGRAM_DEMO_PYTHON`, `ENGRAM_DEMO_DOCKER`, and
`ENGRAM_DATABASE_TEST_IMAGE`, using the same validation as `demo-ownership`.
Linked worktrees whose Mise trust has not been established can supply absolute
executable paths. PostgreSQL always uses a Docker-selected random loopback host
port.

Smoke completion and Ctrl-C stop only captured API/UI PIDs, remove only the
exact per-run container, and delete only the validated per-run temporary
directory. Existing containers, listeners, and files are outside its cleanup
scope.

## Boundary

This is an operational prototype, not physical dispatch. `handoff_item` is the
only internally allowed low-risk starter action; Alice mismatch chooses a
repair but does not inspect anything. Cedar bundles, materialized Authority,
calibrated MemTrust, durable execution receipts, idempotent commit, Outcome
event/outbox re-entry, and formal M8 completion remain future work. The demo
does not alter policy, Authority, migration, protocol, task status, or a locked
decision.
