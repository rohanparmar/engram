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

`homewalk-sources-v1.openapi.yaml` is the opt-in local exact-wire source/review
projection, with independently scoped durable capability admission. Its source
receipt does not complete an import. Other Homewalk contract-only documents
retain their own implementation status until their owner routes are delivered.
