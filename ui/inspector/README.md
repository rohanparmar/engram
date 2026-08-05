# Engram Inspector localhost prototype

The event timeline is a dependency-free browser UI for the functionality-first
M1 product spine. Serve it locally from the repository root:

```bash
python3 -m http.server 4173 --bind 127.0.0.1 --directory ui/inspector
```

Then open
`http://127.0.0.1:4173/app/events/`, enter the Hub API base URL, and query a
robot and boot UUID. The current Hub prototype exposes:

- `GET /v1/events?robot_id=...&boot_id=...&after_sequence=...`
- `GET /v1/evidence/lookup?file=...&log_time_ns=...`

The ownership explanation view is available at
`http://127.0.0.1:4173/app/ownership/`. It consumes the optional PostgreSQL
ownership adapter through:

- `POST /v1/ownership:project` with exact `subject_entity_id` and `world_at`
  strings;
- `GET /v1/ownership/{subject_entity_id}` for the persisted projection.

The view answers “Why does Engram believe this?” with the current owner or an
explicit `UNKNOWN`/`DISPUTED` result, world-time history, immutable claims,
validator reasons, versions, and source-event links. It keeps Event, Claim,
and Belief visually distinct and does not imply authorization or fabricate
missing evidence.

All sequence and nanosecond values stay as decimal strings. An event evidence
reference can select its exact start time, but the current `EventEnvelope`
reference does not carry an MCAP relative path or authoritative MCAP log-time
mapping. Configure the relative file separately; the Inspector never invents
or rounds a locator.

This is a localhost alpha, not formal `M1-009` or `M2-009` completion. Rerun
integration, full entity/claim routes, record-time scrubbing, corrections,
evidence traversal, type/time filters, million-event virtualization, and
performance evidence remain deferred.
