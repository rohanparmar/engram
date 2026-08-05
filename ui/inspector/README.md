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

All sequence and nanosecond values stay as decimal strings. An event evidence
reference can select its exact start time, but the current `EventEnvelope`
reference does not carry an MCAP relative path or authoritative MCAP log-time
mapping. Configure the relative file separately; the Inspector never invents
or rounds a locator.

This is a localhost alpha, not formal `M1-009` completion. Rerun integration,
type/time filters, trace links, million-event virtualization and performance
evidence remain deferred.
