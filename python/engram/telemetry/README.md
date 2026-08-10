# Engram Python telemetry

The package mirrors the Rust foundation and the machine-readable contract in
`config/otel/conventions.json`. It exposes safe identities, default JSON logs,
W3C Trace Context carriers, hello trace/metric instrumentation, and a local
OTLP/HTTP runtime.

Applications must create `SafeIdentity` from a runtime 32-byte key. No fallback
hash exists. The factory adds a private process-local construction seal; exact
pseudonym syntax without that seal is rejected on every property, span, and log
read. The fixed logger also rejects duck-typed identity objects before reading
their fields. gRPC and NATS adapters use the returned trace-only carrier rather
than forwarding caller baggage or copying request metadata wholesale.

The private Python hello is a one-shot development proof, not a public EMP
service. It binds a generic gRPC handler to ephemeral IPv4 loopback, crosses a
real HTTP/2 client/server socket, publishes and consumes an empty message on the
real local NATS broker, then emits a value-free receipt for the exact five-span
parent chain. Its NATS endpoint parser accepts only an explicit unauthenticated
numeric `nats://127.0.0.1:<port>` URL; DNS names, payloads, credentials,
baggage, and unrelated metadata are rejected.
