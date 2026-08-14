# Claims and beliefs: Alice to Bob without erasing Alice

This localhost tutorial runs one real path from immutable PostgreSQL Claims to
a persisted, inspectable ownership Belief. It uses synthetic data and binds
every service to literal loopback.

## Start the interactive demo

Docker and the repository-managed toolchain must be available. From the
repository root, run:

```bash
just demo-ownership
```

The command performs these steps from fresh state:

1. Build `engram-http` and start the pinned PostgreSQL 18 image on a random
   loopback host port.
2. Apply the existing migrations, then seed only tenant/site/actor context.
3. Run the localhost-only canonical adapter, which admits a signed synthetic
   source Event and appends the blue mug, Alice, Bob, and their canonical-v1
   Claims through the guarded Hub stores.
4. Append Alice's baseline ownership Claim followed by Bob's Claim and exact
   `Bob-claim SUPERSEDES Alice-claim` lineage.
5. Append a late Alice Claim after Bob in record time. Its world interval starts
   at Bob's transfer time, intentionally creating the wrong assertion that the
   correction resolves without deleting it.
6. Verify the transfer lineage, start the ownership-enabled API with a fresh
   SQLite ledger and MCAP root, and serve the Inspector pages.
7. Continue the same `engram-correction-demo` operation. It admits one
   signed correction Event, appends a new Bob Claim and exact
   `new-claim CORRECTS late-Alice-claim` lineage, and observes the correction
   in the canonical projection. The production correction command remains
   fail-closed.
8. Query the canonical Claim Inspector with `curl`: the current cut proves the
   new Claim and `CORRECTS` edge, while an explicit `world_at` plus the exact
   pre-correction Belief revision's database-owned `recorded_as_of` proves
   Alice was known before the correction. The original Claim remains queryable
   in immutable history and the audit record.

The fixed demo identities are:

| Fact | UUID |
|---|---|
| Tenant | `01920000-0000-7000-8000-000000000001` |
| Site | `01920000-0000-7000-8000-000000000101` |
| Actor | `01920000-0000-7000-8000-000000000201` |
| Source Event | `01920000-0000-7000-8000-000000000401` |
| Blue mug | `01920000-0000-7000-8000-000000000601` |
| Alice | `01920000-0000-7000-8000-000000000602` |
| Bob | `01920000-0000-7000-8000-000000000603` |
| Alice baseline Claim | `01920000-0000-7000-8000-000000000701` |
| Bob transfer Claim | `01920000-0000-7000-8000-000000000702` |
| Late open-ended Alice Claim | `01920000-0000-7000-8000-000000000703` |
| Correction Event | `01920000-0000-7000-8000-000000000402` |
| Correcting Bob Claim | `01920000-0000-7000-8000-000000000704` |
| `CORRECTS` Edge | `01920000-0000-7000-8000-000000000801` |

The script prints the actual local Claim URLs and remains up until Ctrl-C. The
base demo has already projected canonical state; the legacy **Project at time**
control belongs to the separate `just demo-action-loop` path. The Event
timeline remains available at `http://127.0.0.1:4173/app/events/`.

The action, product-spine, and pilot recipes reuse the typed Event and
canonical-v1 Claim seed but retain the older v0 Belief compatibility writer.
Their late Alice Claim ends at Bob's transfer time; the correction recipe's
late wrong Alice Claim is intentionally open-ended. Keeping those fixture
semantics separate prevents a real ownership dispute from being mislabeled as
an infrastructure failure.

## Read the receipts

For an unattended run, use:

```bash
just demo-ownership-smoke
```

A passing run emits only stable product receipts after the recipe line:

```text
ownership_project=PROJECTED
current_query_cli=curl
historical_query_cli=curl
current_owner=Bob
history=Alice->Bob
late_alice=PRESERVED_NOT_SELECTED
correction_status=PROJECTED
correction_lineage=NEW_CORRECTS_ORIGINAL
original_claim=PRESERVED
historical_query=ALICE_BEFORE_CORRECTION
historical_query_axes=WORLD_AT_AND_RECORDED_AS_OF
overview_ui_http_status=200
ownership_ui_http_status=200
event_ui_http_status=200
smoke=PASS
```

The correction receipt is separate from the transfer receipt. `SUPERSEDES`
records Alice-to-Bob transfer history; `CORRECTS` records that one late
open-ended Alice assertion was wrong. The historical request includes both
temporal axes. Its cut is the immutable disputed Belief revision, and the demo
requires every correction record to be strictly later, so current state cannot
leak into that response.

## Prove deterministic clean state

The required clean-state acceptance wrapper runs the complete smoke twice. It
uses a different empty Cargo target directory and a fresh PostgreSQL container,
SQLite ledger, MCAP root, and loopback ports for each run, then compares the
entire stable receipt stream byte for byte:

```bash
just demo-ownership-clean-machine-test
```

A pass adds these final receipts:

```text
clean_state_runs=2
deterministic_replay=BYTE_IDENTICAL
```

Both the demo and clean-state verifier reject optimized Python before starting
runtime state, because Python `assert` statements would otherwise disappear
under `PYTHONOPTIMIZE` or `python -O`.

## Port and executable overrides

The demo validates overrides before creating state:

```bash
ENGRAM_DEMO_API_PORT=18081 \
ENGRAM_DEMO_UI_PORT=14173 \
ENGRAM_DEMO_CARGO=/absolute/path/to/cargo \
ENGRAM_DEMO_PYTHON=/absolute/path/to/python3 \
ENGRAM_DEMO_DOCKER=/absolute/path/to/docker \
just demo-ownership-smoke
```

The API and UI ports must differ and be free on `127.0.0.1`. PostgreSQL always
uses a Docker-assigned random loopback host port. Normal runs use the
repository-managed cargo and Python; overrides are useful in an untrusted
linked worktree that reuses already installed pinned tools.

## Scope and safety boundary

This is a synthetic localhost prototype. The PostgreSQL superuser credential is
disposable and never printed. Every API PostgreSQL transaction still assumes
`engram_app` and installs the fixed tenant, site, actor, and purpose context.
Claims plus the `SUPERSEDES` and `CORRECTS` edges remain append-only;
current/history Beliefs are rebuildable projections. The correction uses an
exact, synthetic, local source-policy candidate and a context-bound demo
Authority adapter; neither activates production policy or changes the public
protocol. Ctrl-C and smoke completion remove only the exact owned container,
captured API/UI processes, and validated temporary directory.

The local base smoke, two-run clean-state proof, compatibility demos, and root
format/lint/test gates have been observed. M2-012 nevertheless remains `TODO`
until its formally `TODO` M2-009 and M2-011 dependencies are reconciled. The
private Inspector and correction adapters remain Draft localhost interfaces
rather than accepted public Authority or protocol contracts. Authenticated
production runtime roles, hosted execution while Actions are disabled,
deployment, hardware, and release evidence remain outside this demo proof.
