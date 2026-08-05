# Local event, evidence, and ownership HTTP prototype

`engram-http` is the functionality-first localhost seam for a signed robot
event, the SQLite edge ledger, exact MCAP evidence lookup, and an optional
PostgreSQL ownership projection bridge. It is not formal M1/M2 completion and
does not change any task from `TODO`.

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

Ownership is enabled only when all five variables are present:

```text
ENGRAM_DATABASE_URL
ENGRAM_TENANT_ID
ENGRAM_SITE_ID
ENGRAM_ACTOR_ID
ENGRAM_PURPOSE
```

With all five absent, the existing event/evidence API works unchanged. A
partial set fails startup and names the missing variables. Tenant, site, actor,
and purpose are installed with `SET LOCAL` after `SET LOCAL ROLE engram_app` in
every PostgreSQL transaction. The current schema has no runtime login-role
provisioning, so the disposable tracer uses its bootstrap connection; a real
deployment must provide a trusted service credential that may assume
`engram_app` without giving SQL clients control of trusted context.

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

### `POST /v1/ownership:project`

The JSON body names a canonical UUIDv7 subject and an explicit RFC3339 world
query time:

```json
{
  "subject_entity_id": "01920000-0000-7000-8000-000000000601",
  "world_at": "2026-08-04T00:00:00Z"
}
```

The adapter locks the scoped subject Entity, loads its immutable entity-valued
`owned_by` Claims and `SUPERSEDES` edges, converts PostgreSQL microseconds to
their exact signed Unix-nanosecond values, and calls the one adjudication seam:
`engram_state::project_ownership(OwnershipProjectionRequest)`. It does not
reimplement winner selection in SQL or HTTP code. For this prototype,
`claim_edges.from_claim_id` is the superseding Claim and `to_claim_id` is the
superseded Claim; M2-003 must canonically freeze that generic edge direction.

The response is one stable trace shape:

```text
{
  outcome,
  subject: {entity_id, display_name, status},
  belief: {
    belief_id, predicate, status, selected_owner, alternative_owners,
    probability, valid_from, valid_to, computed_at,
    projection_version, adjudicator_version
  },
  claims: [{
    claim_id, owner, valid_from, valid_to, recorded_at, source_event_id,
    initial_confidence, relationship, verdict, reason_codes
  }],
  history: [{
    status, selected_owner, alternative_owners, valid_from, valid_to,
    supporting_claim_ids, contradicting_claim_ids
  }]
}
```

UUIDs and RFC3339 timestamps remain JSON strings. PostgreSQL values are
rendered with nine fractional digits; their final three digits are zero because
the relational schema stores microseconds. `PROVISIONAL`, `DISPUTED`, and
`UNKNOWN` come directly from the pure projector. The deterministic MVP
probability is the maximum `initial_confidence` among the current supporting
Claims for `PROVISIONAL`; it is `0.0` for `UNKNOWN` or `DISPUTED`. This does not
claim corroboration, calibration, or independent evidence.

The first projection and each material change return `PROJECTED`. The adapter
keeps one stable `belief_id`, replaces only the rebuildable current row and
current lineage, and appends a complete history generation plus history
lineage in the same transaction. Material comparison includes status, selected
and alternative IDs, probability, validity, projector/adjudicator versions,
current Claim lineage, historical snapshots, and validation receipts. An
identical replay performs no writes and returns `UNCHANGED` with the persisted
`computed_at`.

### `GET /v1/ownership/{subject_entity_id}`

Returns the latest persisted trace with `outcome: "CURRENT"`. It reads the
current Belief, latest history generation, and immutable Claim receipts under
the same RLS context. A missing scoped Entity or unprojected Belief returns HTTP
404 with `ENGRAM_NOT_FOUND`. When ownership is disabled, both ownership routes
return HTTP 503 with `ENGRAM_NOT_CONFIGURED`; event and evidence routes remain
available.

Run the real PostgreSQL tracer after building the binary:

```bash
tests/ownership_projection_api.sh
```

It uses the existing migrations and proves current Bob/history Alice-to-Bob,
a later-recorded Alice Claim cannot overwrite the world-time transfer,
`beliefs_current`, `belief_history`, and both lineage tables are populated,
identical replay is `UNCHANGED`, and a material Bob reprojection is
`PROJECTED` without changing `belief_id`.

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
authentication/authorization, key rotation and revocation, dynamic schema
registration, pagination snapshots, event-to-MCAP locator resolution,
connection pooling/timeouts, validator-result tables, evidence-dependency
roots, recorded-as-of projection, transactional outbox, calibrated
adjudication, normalized database errors, TLS, observability,
concurrency/fault/scale/security suites, root gates, hosted CI, and static UI
hosting remain follow-up work.
