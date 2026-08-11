# Event-ledger localhost demo

This tutorial runs the bounded M1 event spine on literal loopback with synthetic
Engram-authored fixtures. It is **LOCAL DEVELOPMENT ONLY**. The printed demo
capabilities are public fixture values, not production credentials or physical
action Authority.

## Run the demo

From the repository root:

```bash
just demo-event-ledger
```

The command:

1. builds the `engram` CLI and `engram-http` with the locked toolchain;
2. creates a fresh temporary SQLite ledger;
3. ingests the causally closed signed session through the M1-007 CLI;
4. starts the capability-protected M1-009 timeline and exact evidence API;
5. serves the Inspector on literal loopback;
6. verifies the timeline and event-linked synthetic MCAP selection;
7. stops the API, replays the same session as a duplicate, and restarts over the
   same ledger; and
8. verifies the same immutable event and evidence after restart.

The expected deterministic receipt includes:

```text
verification_phase=before_restart
verification_phase=after_restart
ingest_first=ACCEPTED
ingest_replay=DUPLICATE
timeline_events=1
timeline_sequences=9007199254740993
evidence_messages=2
evidence_sha256=24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187
ui_http_status=200
restart=ok
authority=LOCAL DEVELOPMENT ONLY
smoke=PASS
```

Interactive mode omits `smoke=PASS` and remains running until Ctrl-C. It prints
the robot ID, boot ID, API/Inspector URLs, and separate timeline/evidence demo
capabilities. Enter those values in the Inspector form. Capabilities are sent
only in their dedicated headers; do not put them in URLs or browser storage.

## Expected screenshot

After connecting, the expected screenshot is the Inspector event timeline with:

- the red **LOCAL DEVELOPMENT ONLY** / authority-not-evaluated boundary;
- one `engram.evidence.image.observed` event with source sequence
  `9007199254740993`;
- no ambiguity or causal/time-conflict receipt;
- one evidence reference; and
- the exact evidence view showing `/camera/front/raw`, two selected messages,
  857 file bytes, and the SHA-256 printed above.

This repository does not claim a captured screenshot until the attended browser
gate runs. The checklist above is the acceptance target for that capture, not a
substitute for it.

## Unattended smoke

When cleanup-owning execution is attended, run:

```bash
just demo-event-ledger-smoke
```

The smoke uses the same ingest, start, verify, restart, and evidence path, then
stops only the captured child processes and removes only the validated temporary
directory created by that invocation. Do not run it when broad cleanup cannot be
supervised.

Ports may be changed with `ENGRAM_DEMO_API_PORT` and
`ENGRAM_DEMO_UI_PORT`. They must be distinct canonical integers from 1 through 65535. A linked worktree may provide explicit already-installed executables via
`ENGRAM_DEMO_CARGO` and `ENGRAM_DEMO_PYTHON` when Mise trust has not been
established for that path.

## Fixture provenance

`examples/event-ledger/demo-session.jsonl` contains one deterministic signed
EventEnvelope generated with Engram's public test key through the same canonical
constructor used by the Inspector HTTP integration test. It has no causal
parents and links evidence ID `01989abc-0000-7000-8000-000000000009` to the
Engram-authored Apache-2.0 synthetic MCAP fixture.

`examples/event-ledger/evidence-catalog.json` binds that evidence ID to
`adapters/mcap/fixtures/synthetic-two-channel.mcap` with exact SHA-256, privacy
class, path, and local access context. The signed EvidenceObject binds the
857-byte size, and runtime indexing verifies the selected file. No private
evidence, production trace, or third-party model/data artifact is bundled.

## Current boundary

M1-011 remains formally `TODO` until its M1-007, M1-009, and M1-010 dependencies
are accepted and the clean-stack smoke plus expected screenshot are observed.
The demo uses a Draft source policy, public test key, local SQLite, static public
demo capabilities, and synthetic evidence. It does not prove production policy
activation, authentication, authorization, privacy/retention enforcement, TLS,
Hub storage, million-event scale, host crash recovery, or deployment behavior.
