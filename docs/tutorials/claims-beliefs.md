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
2. Apply the existing migrations, then seed tenant/site/actor context and one
   synthetic source Event.
3. Use `entity-claims` to create the blue mug, Alice, and Bob.
4. Append Alice's baseline ownership Claim, then use `ownership-transfer` to
   atomically append Bob's Claim and `Bob-claim SUPERSEDES Alice-claim`.
5. Append a second Alice Claim after Bob in record time. Its world-valid range
   is exactly `[2026-08-01, 2026-08-03)`, so it remains historical evidence and
   cannot conflict with Bob at the query instant.
6. Verify the CLI lineage, start the ownership-enabled API with a fresh SQLite
   ledger and MCAP root, serve both Inspector pages, project, GET, replay, and
   verify persisted Belief lineage.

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
| Late finite Alice Claim | `01920000-0000-7000-8000-000000000703` |

The script prints the actual local URLs and remains up until Ctrl-C. With the
default ports, open `http://127.0.0.1:4173/app/ownership/`, then enter:

- API base URL: `http://127.0.0.1:8081`
- Subject entity ID: `01920000-0000-7000-8000-000000000601`
- Exact world time: `2026-08-04T00:00:00.000000789Z`

Select **Project at time**. The Inspector shows current Bob, chronological
Alice-to-Bob history, all three immutable Claim receipts, the explicit
supersession reason, projection/adjudicator versions, and source Event links.
The Event timeline remains available at
`http://127.0.0.1:4173/app/events/`.

## Read the receipts

For an unattended run, use:

```bash
just demo-ownership-smoke
```

A passing run emits only stable product receipts after the recipe line:

```text
ownership_project=PROJECTED
current_owner=Bob
history=Alice->Bob
late_alice=PRESERVED_NOT_SELECTED
ownership_get=CURRENT
ownership_replay=UNCHANGED
ownership_ui_http_status=200
event_ui_http_status=200
persistence=CURRENT:1,HISTORY:2,CURRENT_LINEAGE:1,HISTORY_LINEAGE:3
smoke=PASS
```

`HISTORY_LINEAGE:3` is deliberate: the Alice history snapshot retains both
Alice Claims, while Bob's history snapshot retains the transfer Claim. Current
lineage contains only Bob. The identical POST returns `UNCHANGED`, so replay
does not append a second history generation.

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
Claims and the `SUPERSEDES` edge remain append-only; current/history Beliefs are
rebuildable projections. Ctrl-C and smoke completion remove only the exact
owned container, captured API/UI processes, and validated temporary directory.

M2-012 remains `TODO`. This demo does not bundle the required correction flow,
recorded-as-of query engine, full validator DAG, projection outbox/rebuild,
authenticated runtime role, clean-machine acceptance run, broad root gates, or
release evidence. It demonstrates the current product spine without changing
those contracts or statuses.
