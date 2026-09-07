# Explicit native HTTP receiving composition

This additive, unreleased Engram-owned composition retains the exact
`engram.homewalk-import/v2` request/receipt contract and all existing
source registrations. No protobuf, OpenAPI shape, generated binding, database
migration or native producer contract is changed.

`engram_hub::http::homewalk::router_with_native_import(store, profile, owner)`
mounts the existing routes with one trusted `NativeImportOwner` and frozen
`WorldMemoryProfile`. Only `POST /v2/homewalk/imports` selects the native owner.
The original `router(store)` still selects the non-native verified-import path.
No installation, key issuance, policy change or rotation endpoint is exposed.
The local binary's startup does not yet construct this optional owner; explicit
library composition is implemented, not a deployed/native-enabled service.

The boundary authenticates the current controller and validates singleton
headers, version, idempotency key and media type before polling the body. The
existing byte limit and ten-second body deadline remain. The native owner then
rechecks actual current grants, source provenance, exact original evidence,
installation and consent at its existing transactional boundaries; successful
pre-body authorization is never a use permit. Owner operations are serialized
behind the same store mutex plus its private native-owner mutex. No lock is held
while reading the HTTP body. Existing owner I/O budgets/deadlines remain intact.

The result stops at `REVIEW_PENDING`. There are no entity mappings, canonical
Claims, semantic validator results or projection receipts. Exact retries reuse
the original import identity and receipt; native inputs are reopened each time.
Missing bytes pause at `EVIDENCE_PENDING`; corrupted bytes quarantine. Current
consent withdrawal denies another native operation. An authorized metadata GET
still returns the retained receipt without reopening protected evidence or
claiming that the old result authorizes present use. Responses remain `no-store`.

The six real PostgreSQL HTTP cases are registered in the ordinary full gate's
explicit database phase. They exercise the actual signed-source/native/consent
owners, not a mock permit. Their evidence and remaining startup/acceptance scope
are recorded in [the task report](../../../docs/task-reports/E-03-native-http.md).
Synthetic local requests do not prove Homewalk adoption, native execution,
device/Swift compatibility, real-site activation or full E-03 acceptance.
