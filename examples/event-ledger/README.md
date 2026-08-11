# Local event CLI example

This directory contains a non-secret Draft scope document for the frozen signed
event fixture. It is for local development only and is not an authentication or
authorization configuration.

Build or run `engram` with the repository-pinned Rust toolchain, then use the
bundled exact event wire:

```text
engram event verify --event tests/fixtures/golden_event.pb --json

engram ingest \
  --db /tmp/engram-event-ledger.sqlite \
  --scope examples/event-ledger/local-scope.json \
  --jsonl examples/event-ledger/session.jsonl \
  --json

engram event get \
  --db /tmp/engram-event-ledger.sqlite \
  --event-id 01989abc-0000-7000-8000-000000000001 \
  --json

engram replay \
  --db /tmp/engram-event-ledger.sqlite \
  --robot-id 01989abc-0000-7000-8000-000000000005 \
  --boot-id 01989abc-0000-7000-8000-000000000006 \
  --json
```

Successful commands use human-readable output unless `--json` is present.
Errors always use stable JSON on stderr.

## Session input profiles

`engram ingest` accepts exactly one input selector:

- `--event`: one exact signed `engram.v1.EventEnvelope` Protobuf wire.
- `--protobuf-batch`: one exact M1-006 `AppendEventsRequest` Protobuf wire.
- `--jsonl`: strict lines shaped as
  `{"eventWire":"<canonical-padded-base64>"}`.
- `--mcap`: already-signed EventEnvelope wires on `/engram/events`, with
  message encoding `protobuf` and schema `engram.v1.EventEnvelope` encoded as
  `protobuf`. Chunked/compressed MCAP is rejected by this bounded Draft profile.

The MCAP input is an exact signed-event container. It does not convert raw
sensor messages into Events and therefore does not accept the repository's raw
sensor MCAP fixture.

The bundled JSONL session deliberately contains one valid signed event followed
by the same event with a tampered signature. A fresh ingest therefore reports
one accepted and one rejected disposition; an exact repeat reports one
duplicate and one rejected disposition.

## M1 localhost demo fixtures

`demo-session.jsonl` is separate from the CLI error-teaching session above. It
contains one causally closed signed EventEnvelope whose exact EvidenceObject and
reference bind the Engram-authored synthetic MCAP. `evidence-catalog.json`
supplies the server-owned local catalog identity, exact SHA-256, privacy class,
and fixture-relative path used by the current Inspector evidence route.

Run the integrated CLI ingest, API restart, deterministic timeline, and exact
evidence path with `just demo-event-ledger`. See the
[event-ledger tutorial](../../docs/tutorials/event-ledger.md) for expected
output, Inspector fields, capabilities, cleanup, and limitations.
