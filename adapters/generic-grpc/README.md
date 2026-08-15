# Generic gRPC robot adapter

This Draft local candidate exposes one `Record` RPC for either a canonical
`RobotObservation` or the existing canonical `ActionOutcome`. The caller
supplies robot source facts; the adapter owns `EventEnvelope` construction,
schema admission, content hashing, Ed25519 signing, exact-wire retry, and the
loopback `engramd.AppendEvents` call.

Run the focused conformance suite with:

```bash
just generic-grpc-adapter-test
```

The process configuration binds one tenant, site, source actor, robot, HLC
node, signing key validity window, and numeric loopback engramd endpoint. A
retry of the same robot boot/source sequence reuses the same signed wire;
changed content for that identity fails closed. The gRPC response is an Edge
append disposition, not a Hub durability receipt.

The service emits the reviewed `adapter.receive` span plus
`engram.adapter.records` and `engram.adapter.duration` instruments. Their only
attributes are the low-cardinality operation, result, and gRPC system; record,
tenant, site, actor, robot, Event, payload, and evidence values are excluded.
The caller must provide one valid `traceparent` matching the protobuf trace and
span IDs. Missing, forbidden, malformed, or mismatched carriers fail closed;
the adapter span becomes the parent of the fresh trace-only carrier sent to
engramd. The local collector allowlists and redacts both adapter metrics.

This is a library/service candidate, not a production daemon package. The
identity cache is bounded and process-local, the engramd hop is plaintext
loopback, and the checked-in source profile uses only the public RFC 8032 test
key. Durable restart spooling, production workload identity/key loading,
authenticated transport, and deployment packaging remain later work.
