# HTTP API contracts

Hand-edited Inspector HTTP and OpenAPI contracts live here. Generated clients
belong under `gen/`.

`openapi.yaml` is the local-development HTTP projection of
`EngramMemoryService.AppendEvents`. It accepts ordered padded-base64 exact
`EventEnvelope` wires, requires a content-addressed `Idempotency-Key`, and
returns the same stable candidate dispositions and reasons as the gRPC seam.
It is not a released EMP v1 contract and does not authenticate the JSON
`RequestContext`; the serving application must construct trusted Scope from its
transport/runtime identity.
