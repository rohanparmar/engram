# Observability and redaction

Engram uses OpenTelemetry for traces, metrics, and logs. Telemetry helps an
operator follow work; it is not canonical evidence, a source of truth, an
authorization input, or a substitute for immutable event history.

The machine-readable internal contract is `config/otel/conventions.json`.
Rust and Python foundations mirror that file, and hostile contract tests fail
if their span names, metric names, attribute allowlists, or propagation fields
drift.

## Cross-service context

Only W3C `traceparent` crosses gRPC and NATS boundaries. Engram rejects
`tracestate` and does not propagate W3C baggage. Both are caller-controlled,
cross trust boundaries, and can silently become personal-data leaks or
unbounded-cardinality metric dimensions.

The transport helpers:

- create a fresh trace-only carrier instead of copying request metadata;
- ignore unrelated incoming metadata, including authorization and baggage;
- reject `tracestate`, duplicate mixed-case `traceparent`, binary values,
  malformed W3C values, controls, and carriers over the exact byte budget;
- extract into a fresh context so malformed input cannot inherit a process's
  ambient span.

The private `hello.*` integration starts an ephemeral server on
`127.0.0.1:0`, crosses a genuine gRPC C-core HTTP/2 client/server socket,
publishes an empty message to the digest-pinned local Compose NATS broker, and
consumes that message through a real subscription. The server validates its
actual loopback peer and invocation metadata; the client validates the actual
connected NATS URL. A value-free receipt proves one trace ID and exact parentage
across all five spans while exposing only carrier field names and socket
classes. The generic private handler adds no Protobuf definition or public EMP
method, and the one-shot emitter is not an application listener.

## Identity and attributes

Raw tenant, site, robot, and object identifiers are never default telemetry
attributes. `SafeIdentity` consumes a runtime-only 32-byte key and immediately
replaces allowed identifiers with domain-separated, keyed BLAKE3 pseudonyms:

```text
b3k:v1:<32 lowercase hex characters>
```

Site, robot, and object domains differ, so the same raw identifier does not
produce a linkable cross-domain value. A missing or invalid key fails closed;
there is no unkeyed-hash fallback. One record may contain no more than 16 object
pseudonyms, and string attributes are bounded to 256 UTF-8 bytes.

Pseudonym syntax alone does not make an object safe. `from_raw` also installs a
private process-local construction seal that is checked before every property,
span, or log read. Direct allocation, reconstruction, a shape-valid forged
pseudonym, and a missing/wrong/tampered seal fail closed. The fixed JSON logger
additionally requires `type(identity) is SafeIdentity`; a duck-typed object
with raw identity-shaped attributes is rejected before serialization. The seal
is not a durable credential or a substitute for the pseudonymization key, and
it is never persisted or emitted.

Span/log keys are allowlisted. Metrics use an even smaller low-cardinality set:
operation, result, RPC system, and messaging system. Payloads, evidence,
prompts, content, credentials, tokens, cookies, and media do not belong in
default telemetry.

## Structured logs

Default logs are JSON lines with a fixed schema:

```text
timestamp, level, service, version, trace_id, span_id,
site_id, optional robot_id, object_ids, reason_code, event
```

Identity fields contain pseudonyms. The API accepts a fixed event enum and a
bounded uppercase reason code; it intentionally has no arbitrary `message`,
payload, exception-body, or context-dump argument. User-facing errors may
reference the trace ID and a safe recovery action, while raw exceptions remain
outside default logs.

A recursive diagnostic redactor exists as defense in depth, but using it does
not authorize logging raw personal content. The collector does not attempt to
recognize secrets with a regular expression. It canonicalizes resource
attributes and instrumentation-scope fields, normalizes reviewed span and
metric values, clears span `tracestate` and status messages, canonicalizes
events, rejects linked spans, removes metric metadata and exemplar attributes,
and replaces every log body with a fixed value before export.

## Local collector and Grafana

The local collector receives OTLP/gRPC on `127.0.0.1:4317` and OTLP/HTTP on
`127.0.0.1:4318`. It applies memory limiting, the Engram transform policy, and
batching. Traces and logs use the value-blind `basic` debug exporter. Redacted
metrics also reach an internal-only scrape endpoint at `otel-collector:8889`;
that exporter disables instrumentation-scope labels. An ephemeral,
distroless Prometheus process scrapes that endpoint and provides the query API
at `prometheus:9090`; neither endpoint is published to the host.

Grafana is available on `http://127.0.0.1:3001`. It runs read-only as a fixed
unprivileged user with all capabilities dropped, no default admin, analytics
disabled, and anonymous Viewer access. Its data source and dashboard are
read-only repository provisioning. Its database is tmpfs: restarts recreate the
reviewed configuration and retain no users or dashboards.

The collector and Grafana join both the internal service network and a dedicated
observability publication bridge. NATS joins the internal network and a
separate `engram-nats-loopback` publication bridge whose only service member is
NATS. These non-internal bridges exist because Docker Desktop does not realize
host port bindings for containers attached only to an internal network. Both
default host publication to literal `127.0.0.1`, and every port also has an
explicit loopback `host_ip`. Prometheus remains internal-only.

The separate NATS bridge prevents NATS from joining the observability
publication bridge; it does not prevent reachability over the intentionally
shared internal `engram-local` service network. The non-internal NATS bridge
also gives the local broker an outbound route. Those are explicit Docker
Desktop development tradeoffs, not production boundaries: the broker is
unauthenticated, publication-bridge membership must remain NATS-only, and this
stack must never process production data or run on an untrusted host/network.

Grafana, Prometheus, and the collector are development tools, not durable or
production backends. Prometheus uses a bounded tmpfs TSDB with one-hour
retention; Grafana also uses tmpfs. The stack has no TLS, multi-tenant dashboard
authorization, alert routing, HA, backup, or production sizing.

## Developer commands

Run the full language and policy acceptance suite:

```bash
just telemetry-test
```

With the local stack running, the private emitter can cross real loopback gRPC
and NATS sockets and send its OTLP signals to the collector:

```bash
export ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX=<64-hex-characters>
just telemetry-hello
```

Never commit that key. The emitter accepts an explicit loopback OTLP/HTTP port
and an unauthenticated numeric `nats://127.0.0.1:<port>` endpoint for isolated
local stacks. It rejects DNS names, remote hosts, credentials, TLS scheme
drift, paths, queries, fragments, implicit/zero ports, and transport timeouts
longer than 30 seconds.

## Future integration guidance

Application owners must install client/server interceptors at the transport
edge, name spans from the reviewed conventions, and call the safe logger rather
than a raw structured-log API. Production exporters, sampling, retention,
tenant-authorized dashboards, and audit-log policy belong to their owning
deployment/security tasks. Any proposal to add raw identity, enable baggage,
export evidence content, or make telemetry action-authoritative needs explicit
privacy/security review and may require an RFC; M0-009 does not authorize it.
OTLP wrapper schema URLs and resource entity references are not
transform-accessible in the pinned collector. The current privacy boundary
therefore also requires `basic` debug output, Prometheus scope information
disabled, and the pinned Prometheus exporter's verified omission of entity
references. Detailed or external export requires a fresh hostile
post-transform proof plus an upstream mechanism that clears or rejects those
opaque fields.

The raw hostile metric proof exercises Sum and Gauge number data points. The
private hello also exercises ordinary histogram routing, but not with hostile
attribute values. Exponential-histogram and summary data points remain outside
this bounded proof; accepting them from an untrusted emitter requires equivalent
hostile runtime coverage rather than assuming every pdata variant traverses the
same implementation path.
