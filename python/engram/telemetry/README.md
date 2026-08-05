# Engram Python telemetry

The package mirrors the Rust foundation and the machine-readable contract in
`config/otel/conventions.json`. It exposes safe identities, default JSON logs,
W3C Trace Context carriers, hello trace/metric instrumentation, and a local
OTLP/HTTP runtime.

Applications must create `SafeIdentity` from a runtime 32-byte key. No fallback
hash exists. gRPC and NATS adapters use the returned trace-only carrier rather
than forwarding caller baggage or copying request metadata wholesale.
