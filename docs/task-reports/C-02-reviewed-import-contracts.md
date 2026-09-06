# C-02 — reviewed-import contract continuation

Status: partial Engram-owned contract implementation under the approved campaign;
no C-02/E-03/E-05 acceptance or Homewalk interoperability claim.
Base: `aeeb3f4137ace7e8166553e8c185a94cee36d434`, assigned isolated branch
`task/C-02-reviewed-import-contracts`. Original sources and canonical statuses
remain unchanged. Exact C-02/E-03/E-05 requirements are in the preserved campaign
`DEMO_TASKS.jsonl`; canonical M1-001/004, M2-002/003 and M5 dependencies retain
their own acceptance. The maintainer assigned this bounded prerequisite.

## Separate import-v2 receipts

Reuse unchanged `HomewalkImportReceipt` and existing effect validation through a
private version/domain-explicit decoder. Public v1 stays strictly v1; new
Rust/Python `decode_verified_import_receipt` binds the entire validated v2
wrapper, archive hash and trusted caller Scope. `VERIFIED_IMPORT_RECEIPT_DOMAIN`
is the exact V2 seal prefix for the Hub owner. The existing import/review RFC
and canonical contract README specify domains and remaining owner checks.

No protocol field, descriptor, generated binding, migration, Event hash/signing,
v1 request/receipt bytes, identity mapping version or Skill hash changes here.
No route or journal effect is implemented by these pure consumers. Root owns
v2 HTTP/journal integration; this lane owns later additive teaching/identity
contracts and consumer/generated artifacts.

## Test-first evidence

Both public decoder tests first failed because the v2 entry point did not exist.
The independent raw protobuf writer produced 51 v2 cases with no generated
serializer: all phases, incomplete COMPLETE effects, scope/request/package
mismatches, mapping/review membership, limits, wrong domain/inner V1 digest,
changed outer assessment request, unknown fields/versions and duplicate fields.
Rust and Python passed that corpus; every valid v2 reply is additionally denied
by the old v1 entry point. The default writer still verifies all original 47 v1
fixtures byte-identically. Rust v1 contract tests passed 9; v2 passed 1 (51 cases).
Python v2 passed 1 (51 cases). These are local synthetic consumer checks, not
proof of committed import effects, genuine observations or Homewalk execution.

Exact RED/GREEN output is retained at `/tmp/engram-v2-receipt-evidence.yTGKDq`.
`cargo fmt --all`, targeted `ruff format`, core receipt Clippy with `-D warnings`
and all 28 Homewalk Python tests pass. The consumer manifest was mechanically
refreshed. Full fmt/lint/test and independent review of the final integrated
revision remain coordinator-owned; this is an early requested contract handoff.
# Descriptor 13 creation checkpoint (partial)

The additive contracts and owner boundaries are recorded in
`specs/homewalk-demo/v1/review-inputs.md`. Four-language bindings are generated
from canonical source with the existing pinned generator; descriptors 1–12
are preserved. The first public Rust declaration decoder was test-first:
unresolved-import RED, then one independently encoded positive fixture GREEN.
Remaining negative cases, teaching/measurement/effect consumers and Python
conformance follow this checkpoint. It is not complete C-02 acceptance.
