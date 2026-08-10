# Engram telemetry contract

[`conventions.json`](conventions.json) is the machine-readable internal
foundation for Engram telemetry. JSON is intentionally used because it is also
valid YAML and can be parsed by every supported language without adding another
configuration parser.

The contract uses OpenTelemetry resources, traces, metrics, and logs plus W3C
Trace Context. Only `traceparent` crosses gRPC and NATS transport boundaries.
Incoming `tracestate` is rejected before an OpenTelemetry parser can inspect or
report its value. W3C baggage is deliberately disabled: a caller-controlled
baggage value can become a cross-tenant data leak and an unbounded-cardinality
metric label.

Raw tenant, site, robot, object, evidence, prompt, payload, credential, and
personal-content values are not telemetry attributes. The application library
turns allowed identity fields into domain-separated, keyed BLAKE3 pseudonyms.
If a 32-byte telemetry pseudonymization key is unavailable, identity attributes
must be omitted rather than replaced with an unkeyed hash. Keys are runtime
secrets and never belong in this repository, log output, trace baggage, or
metric labels.

The `hello.*` names are private test/demo instrumentation, not public EMP
messages or service contracts. Product components use the product span names
listed in the specification. Adding or changing a public protocol field still
requires its owning task and, where applicable, an accepted RFC.

The policy is intentionally narrow:

- resource auto-detection is off, so host names and cloud metadata are not
  silently exported;
- span and log attributes are allowlisted and bounded;
- metrics accept only low-cardinality result and transport dimensions;
- default structured logs expose pseudonyms, trace correlation, a stable event
  name, and a reason code, never arbitrary messages;
- the collector canonicalizes every transform-accessible string surface,
  rejects linked spans and unreviewed signal names, keeps debug output
  value-blind, and suppresses instrumentation-scope metadata at its Prometheus
  exporter as defense in depth.

OTLP wrapper schema URLs and resource entity references are not accessible to
the pinned transform. The configured `basic` debug exporter hides them, and the
Prometheus exporter disables scope information and does not map entity
references. Detailed or external export is prohibited until an upstream
clearing/rejection mechanism and a new hostile post-transform proof exist.

Operational deployments may make this policy stricter. Weakening it, enabling
baggage, adding raw identity, or exporting sensitive bodies requires explicit
security/privacy review and must not be smuggled in as instrumentation work.
