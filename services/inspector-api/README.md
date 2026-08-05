# Local event and evidence HTTP prototype

`engram-http` is the functionality-first localhost seam for a signed robot
event, the SQLite edge ledger, and exact MCAP evidence lookup. It is not the
formal M1-006/M1-009 service and does not change either task from `TODO`.

Run it from the repository root:

```bash
./scripts/mise.sh exec -- cargo run -p engram-inspector-api -- \
  --database /tmp/engram-edge.sqlite \
  --evidence-root "$PWD/adapters/mcap/fixtures"
```

The default bind is `127.0.0.1:8081`. `--listen` accepts only a literal
loopback address. The evidence root must be absolute; lookup paths are relative
and the MCAP adapter rejects traversal and symlink resolution. The server adds
browser CORS headers but does not serve static UI files.

## Prototype routes

### `GET /healthz`

Returns `{"status":"ok"}`.

### `POST /v1/events:append`

The body is one raw `EventEnvelope` Protobuf with content type
`application/x-protobuf`. This prototype accepts only the bundled
`engram.evidence.image.observed` / `EvidenceObject` / `draft-0001` registry
entry and verifies the frozen public test key in
`tests/fixtures/golden_event.public-test-key.json` before append.

```bash
curl --fail-with-body \
  -H 'Content-Type: application/x-protobuf' \
  --data-binary @tests/fixtures/golden_event.pb \
  http://127.0.0.1:8081/v1/events:append
```

The JSON status is `ACCEPTED` on the first append and `DUPLICATE` when event ID
or robot/boot/source-sequence identity already exists.

### `GET /v1/events`

Required query parameters are canonical UUIDv7 `robot_id` and `boot_id`.
Optional `after_sequence` is an exclusive unsigned 64-bit decimal cursor.
Events are ordered by source sequence. All integer values that can lose
JavaScript precision, plus nanosecond timestamps, are JSON decimal strings.

```text
GET /v1/events?robot_id=<uuid>&boot_id=<uuid>&after_sequence=<optional-u64>
```

The response contains `events` and `next_after_sequence`. Each event exposes
its IDs, sequence, type/schema, observed/recorded nanoseconds, uncertainty,
content hash, signature metadata and bytes, privacy/retention classes, trace ID,
and evidence selectors.

### `GET /v1/evidence/lookup`

`file` is relative to the configured allowlist root and `log_time_ns` is an
exact unsigned 64-bit decimal value.

```bash
curl --fail-with-body \
  'http://127.0.0.1:8081/v1/evidence/lookup?file=synthetic-two-channel.mcap&log_time_ns=1700000000000000101'
```

The response contains the relative path, file byte count and SHA-256 receipt,
then every exact-time MCAP match in file order with both MCAP clocks and the
message byte receipt. A missing file or exact-time miss returns HTTP 404 with
`ENGRAM_EVIDENCE_MISSING`.

Errors use the prototype shape:

```json
{
  "error": {
    "code": "ENGRAM_INVALID_ARGUMENT",
    "message": "human-safe message",
    "retryable": false,
    "trace_id": null,
    "related_object_ids": [],
    "suggested_recovery": "Correct the request and retry."
  }
}
```

## Deferred production boundary

The public-test key and one static registry entry are fixtures, not device
identity or a production schema service. Batch/gRPC append, tenant/site caller
authorization, key rotation and revocation, dynamic schema registration,
pagination snapshots, event-to-MCAP locator resolution, asynchronous blocking
I/O, request/error conformance, TLS, observability, scale tests, and static UI
hosting remain follow-up work.
