# engram-telemetry

Internal Rust telemetry foundation for Engram. It provides:

- the specification-owned span and metric names;
- keyed, domain-separated pseudonyms for site, robot, and object identifiers;
- a bounded structured-log record that cannot accept arbitrary message bodies;
- W3C Trace Context injection/extraction for gRPC metadata and NATS headers;
- small hello instrumentation used by the cross-transport integration tests.

Only `traceparent` propagates. Incoming `tracestate` is rejected before trace
context extraction, and baggage is intentionally not supported. This crate
does not define EMP messages or application APIs.
