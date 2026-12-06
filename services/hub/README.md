# Hub

## Exact-wire append transport candidate

`services/hub/src/append.rs` is the transport-neutral M1-006 candidate. The
gRPC adapter in `src/grpc/events.rs` implements the generated
`EngramMemoryService.AppendEvents` method, and `src/http/events.rs` exposes the
hand-edited OpenAPI projection at `POST /v1/events:append`. Both accept ordered
exact serialized `EventEnvelope` bytes and converge on the same Edge or Site
sink; they never reconstruct signed envelopes from typed JSON.

The candidate accepts at most 64 events, 1 MiB per envelope, and 4 MiB of exact
wire per batch. Only `COMPRESSION_NONE` is enabled. Batch identity is SHA-256
over the documented domain, event count, and ordered length-delimited wires.
HTTP requires `Idempotency-Key: sha256:<padded-base64-batchHash>`. This makes
retry content explicit, while immutable event identity prevents duplicate
effects. It is not yet a durable key-to-response journal, so a successful retry
may report `DUPLICATE` rather than replaying the first `ACCEPTED` response.

## Durable model proposal candidate

`src/proposals/postgres.rs` composes the existing Event, Claim, and Evidence
stores into one PostgreSQL transaction. It admits one signed
`engram.model.proposal.recorded` Event from a trusted model Actor, independently
checks the exact model, prompt, input, output, source Event, Evidence ordinal,
referenced Evidence-object privacy, scoped `MODEL` Actor, Scope, and calibration
disposition against the store's immutable domain-policy snapshot, then appends
only canonical `PROPOSED` Claims with exact `DERIVED_FROM` Evidence edges. Claim
metadata retains the snapshot epoch and exact-byte digest already bound by the
signed model-run Event. It never projects a Belief.

A valid run outside the server-owned calibration-domain or privacy allowlist
commits its immutable model-run Event with the exact policy receipt and an
explicit quarantine disposition, and creates no Claim or edge. Exact retries
are idempotent; conflicts or a
missing/mismatched Evidence parent roll back the whole operation. This is a
library-level local candidate, not yet an HTTP/gRPC ingestion endpoint or a
production calibration-policy registry.

Focused checks are:

```text
just proposal-ingestion-test
just proposal-ingestion-postgres-test
```

`RequestContext` remains an untrusted assertion. The adapters compare its
tenant, site, principal, robot, and purpose with a server-owned
`TrustedEventScope`; non-empty delegation assertions fail closed because the
candidate has no trusted delegation source. Production authentication, mTLS,
authorization, policy/schema activation, and update-hint production remain
outside this local-only seam. Both sinks return the greatest source sequence
durably accepted or identified as a duplicate in the batch; that value is not
a contiguous synchronization cursor.

Whole-request gRPC failures carry the stable `EventAppendReasonCode` enum name
in ASCII metadata key `engram-append-reason-code`. `AppendEvents` also requires
one valid W3C `traceparent` and rejects `tracestate` and binary trace metadata.
After validation, whole-request failures carry the lowercase trace ID in
`engram-trace-id`, while per-event failures include its 16 bytes in
`ErrorDetail.trace_id`. The raw uncompressed unary gRPC frame is bounded and
scanned before Prost decoding, so malformed fields, deprecated typed events,
oversized wires, aggregate overflow, and repeated-field amplification fail at
the transport boundary with stable metadata. The same boundary emits the
allowlisted `hub.persist` server span; the Draft does not invent an unowned
product metric.

`engram-hub-local` uses the `ENGRAM_HUB_LOCAL_*` settings for its local
HTTP listener, PostgreSQL endpoint and trusted tenant, site and robot scope.
The default gRPC listener uses a literal loopback address. To expose gRPC
on another interface, pass `--bind <address:port>` and configure the complete
workload mTLS certificate, key, client CA and registration settings. Every
gRPC method checks the authenticated workload against the installed scope.
Use `--dev-insecure-loopback` for a plaintext loopback development listener.

The binary can optionally expose the durable local MCAP catalog through the
same loopback HTTP listener. The following three settings are all-or-nothing:

```text
ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST=/absolute/path/catalog.json
ENGRAM_HUB_LOCAL_EVIDENCE_ROOT=/absolute/path/evidence
ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY=at-least-32-visible-ascii-bytes
```

The bounded, server-owned manifest uses profile
`engram.local-evidence-catalog/v0`. It fixes `rootId`, `tenantId`, `siteId`,
`principalId`, `purpose`, and a nonempty `entries` array whose members contain
`evidenceId`, `relativePath`, `contentSha256`, and `privacyClass`. Manifest Scope
must exactly match the configured Hub Scope. Every entry is indexed against
the authoritative PostgreSQL evidence parent before either listener is
announced; a restart replays the same sealed catalog rather than reconstructing
selectors from request data.

As a mutually exclusive Draft alternative, the local binary can read one
server-owned S3-compatible object through a transient presigned HTTPS GET:

```text
ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_MANIFEST=/absolute/path/presigned-catalog.json
ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_URL=https://object-origin/bucket/key?opaque-signature
ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_EXPIRES_AT_UNIX_SECONDS=1900000000
ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_CA_CERTIFICATE=/absolute/path/object-store-ca.pem
ENGRAM_HUB_LOCAL_PRESIGNED_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS=2000
ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY=at-least-32-visible-ascii-bytes
```

The `engram.presigned-evidence-catalog/v0` manifest contains exactly one entry
with `evidenceId`, stable `endpointOrigin`, `bucket`, `objectKey`,
`contentSha256`, and `privacyClass`, plus the exact Hub Scope. It cannot contain
the signed URL. Startup loads only the explicitly configured CA roots, indexes
the object before listener readiness, and retains the parsed bearer only in
process memory. Restart requires a fresh unexpired bearer. This profile is for
bounded localhost development; it does not define a production presign issuer,
refresh mechanism, trust-root rotation, maximum TTL, or direct S3 credentials.

`GET /v1/events/{event_id}/evidence/{reference_ordinal}` requires
`X-Engram-Evidence-Capability` and returns verified catalog/message coordinates
only. The response now includes the original signed Event reference's optional
start/end and frame bounds alongside the resolved messages; point selectors
preserve an absent signed end rather than returning a normalized synthetic
bound. The request cannot supply a locator, topic, or selector, and the
response does not contain raw payload or filesystem locator data. Responses
are marked `Cache-Control: no-store`; changed local or remote bytes fail
closed. Neither the stable locator nor the presigned bearer crosses this
interface. The static HTTP capability is only a localhost development gate,
not authenticated production Authority or privacy routing.

The independent M3-005B sync upload lane is enabled on Hub by a separate
complete pair; it does not require or reuse the catalog-read configuration.
Edge additionally requires the exact numeric-loopback Hub upload origin so a
durable attempt cannot replay to another listener after reconfiguration:

```text
ENGRAM_HUB_LOCAL_EVIDENCE_UPLOAD_ROOT=/absolute/existing/path/uploads
ENGRAM_HUB_LOCAL_EVIDENCE_UPLOAD_CAPABILITY=the-same-32-to-256-visible-ascii-secret-as-edge
```

The Hub advertises Evidence capacity only when this pair is present. An
accepted signed Event using the registered EvidenceObject triple atomically
creates its exact authoritative `evidence_objects` parent alongside Event
admission; an exact duplicate repairs a missing parent in the same transaction,
while any conflicting parent fails closed without overwrite. PostgreSQL stores
`created_at` at microsecond precision. The transfer lane then issues
numeric-loopback, PUT-only tickets for exact one-entry MCAP manifests whose
parent exists. The capability is
stored only as a domain-separated digest. Successful PUT verifies exact size,
SHA-256, and bounded MCAP structure, durably places the bytes, and records an
upload observation; only a later sync completion returns an unsigned
`LOCAL_DEVELOPMENT_ONLY` durability receipt. The path never creates Evidence
provenance and never authorizes Edge reclaim. Edge may repeat an ambiguous PUT
with the same unexpired ticket; exact replay reuses the one observation. A new
ticket after expiry may add another observation for the same immutable object,
so production recovery still needs a typed upload-status reconciliation path.

Local semantic backpressure is disabled by default and is accepted only with
the complete workload-mTLS configuration documented in
`docs/security/workload-identity.md`. Event-count reduction uses:

```text
ENGRAM_HUB_LOCAL_BACKPRESSURE_MODE=reduce-event-count
ENGRAM_HUB_LOCAL_BACKPRESSURE_MAXIMUM_EVENTS=1
ENGRAM_HUB_LOCAL_BACKPRESSURE_LIFETIME_MILLISECONDS=5000
ENGRAM_HUB_LOCAL_BACKPRESSURE_SAFE_REASON=bounded local ingress pressure
```

The count must be from 1 through 63, strictly below the negotiated maximum of
64. Evidence pause uses `ENGRAM_HUB_LOCAL_BACKPRESSURE_MODE=pause-evidence`,
omits `ENGRAM_HUB_LOCAL_BACKPRESSURE_MAXIMUM_EVENTS`, and requires the Evidence
upload pair above. Both modes require a positive lifetime no longer than ten
minutes and a 1–1024 byte reason without NUL or line breaks. Partial, unknown,
ambiguous, nonreducing, Evidence-unavailable, or plaintext configurations fail
startup; no profile is silently ignored.

The same binary now composes the bounded M3-004A `Synchronize` Event lane. In
addition to the existing Scope values it requires
`ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID`. A generated client can negotiate the exact
Draft version, receive a durable local session/cursor, append exact Event wires,
replay an uncertain operation, and close cleanly. Every resulting receipt and
cursor is explicitly `LOCAL_DEVELOPMENT_ONLY`; configured Scope is not peer
authentication. The optional local MCAP transfer and runtime parent projection
above are available, while package updates, production
backpressure, remote object storage, production mTLS composition, and
authenticated production Hub authority remain unavailable. The optional local
workload-mTLS sync adapter does not confer those production authorities.

Focused local checks are:

```text
cargo test -p engram-hub --test append_events_contract \
  --test append_events_edge --test append_events_grpc \
  --test append_events_http --test append_events_malformed_fuzz
uv run --frozen --group docs python3 \
  tests/openapi_append_events_contract.py --runtime
./tests/site-ledger/postgres.sh \
  generated_grpc_client_appends_exact_golden_wire_to_postgresql_hub
cargo test --locked -p engram-hub --test sync_state \
  --test sync_grpc_transport
./tests/site-ledger/postgres.sh \
  postgres_sync_replays_exact_operation_and_conflicts_on_digest \
  postgres_sync_supersedes_concurrent_streams_before_effects \
  postgres_sync_failure_rolls_back_event_receipt_and_cursor \
  generated_sync_client_replays_exact_batch_and_closes_cleanly \
  evidence_ticket_requires_exact_parent_and_replays_exact_issue \
  evidence_upload_observation_and_durability_are_distinct_and_idempotent \
  edge_client_transfers_exact_mcap_and_reconnects_without_duplicate_effect
```

The PostgreSQL command uses a disposable Docker database and performs cleanup;
run it only when destructive test cleanup is permitted.

## Typed site event ledger candidate

The local executable accepts an optional exact policy snapshot through
`ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE` and
`ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256`. Configure both or neither. The path
must be absolute and name a regular non-symlink file; the digest is 64 lowercase
hexadecimal digits over the exact file bytes (including whitespace). The file
is bounded to 1 MiB, loaded and verified once; HTTP append, gRPC append and Sync
use the same retained snapshot bytes. A missing, malformed, changed or oversized configured file
blocks startup; it never falls back to the bundled fixture policy. With neither
variable set, the existing bundled local candidate remains unchanged.

This is operator-supplied **local-development-only** configuration, not signed
production policy issuance or activation. The existing append-once database
policy receipt still rejects a different snapshot for an initialized site.
Do not use this setting to rotate or revoke a running site's policy; that
requires the separate authenticated lifecycle. Registered source keys, scope,
event-type restrictions and integrity checks remain mandatory.

`services/hub/src/events.rs` is the current PostgreSQL site-ledger interface.
It accepts exact `EventEnvelope` wire bytes, performs typed schema, integrity,
and source-policy admission, and returns ordered `ACCEPTED`, `DUPLICATE`,
`REJECTED`, or `QUARANTINED` results only after the database transaction
commits.

The two constructors deliberately have different safety meanings:

- `SiteEventLedger::open` is production-shaped and fail-closed;
  `append_batch` returns `PolicyAuthorityUnavailable` because no authenticated
  active-policy authority exists.
- `SiteEventLedger::open_local_candidate` records or verifies one append-once
  policy candidate and enables `append_local_candidate_batch`. Every result and
  durable candidate row is marked `local-development-only`.

For an accepted event, one transaction inserts the relational `events`
projection and its canonical `event_admission_records` sidecar. The sidecar
preserves the exact signed envelope, payload type URL, exact observed/recorded
seconds and nanoseconds, and the schema, integrity, and source-policy receipts.
A database trigger creates the one-to-one `event_projection_outbox` row; the
runtime role cannot insert into that outbox or use its sequence directly. A
failed transaction exposes no durable result.

An exact retry is `DUPLICATE` only when both durable identities and exact wire
match. Reused identities with different bytes, or a collision with a legacy
`events` row that lacks an admission sidecar, are `REJECTED` identity
conflicts. A same-scope envelope with an unregistered schema is retained in
`event_quarantine`; it creates no event, projection outbox row, or durable
source acknowledgement. Its `claimed_source_actor_id` is explicitly untrusted
metadata and has no foreign key to the authenticated actor registry. Claimed
privacy/retention labels are also stored separately; the local candidate
enforces `SAFETY_CRITICAL` plus `AUDIT_REQUIRED` for every quarantine row so an
unauthenticated envelope cannot weaken visibility or retention. Migration
`0008` repeats both invariants as database `CHECK` constraints, including for
direct runtime-role inserts.

Every ledger transaction switches to `engram_app` and installs tenant, site,
actor, and purpose with `SET LOCAL`. Migration `0008` forces RLS on local
policy, admission, quarantine, and outbox rows, makes them immutable, withholds
raw quarantine/local-policy reads from `engram_readonly`, and gives the
application no direct outbox write capability. These GUCs remain trusted
context, not authentication; production identity and role provisioning are
still absent.

The candidate uses `NoTls`, so both constructors reject database URLs whose
hosts are not loopback addresses, `localhost`, or Unix sockets. This prevents
the local-only seam from sending credentials or exact envelope bytes to a
remote PostgreSQL endpoint in plaintext. A production connector must replace
`NoTls` with authenticated TLS before the fail-closed production append method
can be enabled.

Run the disposable PostgreSQL acceptance path with:

```text
./tests/site-ledger/postgres.sh
```

### Superseded JSON prototype

`services/hub/src/events/append_batch.sql` remains in the tree for historical
comparison but is not the site-ledger interface. It accepts caller-built JSON,
does not perform typed schema/signature/source-policy admission, does not retain
exact wire or receipts, and previously classified every conflict as a
duplicate. After migration `0008`, its event-only insert also fails the deferred
admission-sidecar constraint. Do not invoke it; the typed Rust candidate
supersedes it even though deletion is deferred to a separate reviewed cleanup.

### Production blockers and rollback

Production append remains blocked on all of the following:

- authenticated source-policy issuance, signing, distribution, activation,
  retirement, rollback, revocation, and emergency disable;
- an authenticated executable schema-registry package with compatibility,
  activation/rollback, validator, descriptor, and projection-handler
  provenance;
- completion of M1-001 against accepted EMP-RFC 0003 and release of receipt
  serialization as a cross-node contract;
- quarantine retention/promotion governance and ordered relational
  causal/evidence references;
- production Hub authentication and database role provisioning; and
- accepted source-sequence gap, reorder-window, and robot-boot transition
  semantics, including their durable/client-visible result taxonomy.

Rollback is operational and forward-only: stop candidate writers, keep the
`0008` relations and immutable rows, then restore a compatible typed Hub or add
a reviewed corrective migration. Never edit the applied migration/checksum,
backfill legacy rows with invented receipts, delete outbox/quarantine rows, or
fall back to the JSON prototype. The append-once local policy cannot be rotated
in place; use a fresh disposable development database until a real activation
model exists.

## Human identity-resolution candidate

`services/hub/src/identity/` is the concrete local PostgreSQL workflow for an
immutable identity hypothesis. It supports three explicit human outcomes:

- retain the unresolved Entity and append `REMAIN_UNRESOLVED`;
- confirm the observed unresolved Entity as the new active Entity; or
- merge it into one exact known candidate already present in the hypothesis.

The caller supplies exact UUIDv7 identities for the resolution and an
already-admitted resolution Event, plus a bounded reason. The workflow derives
the current human actor, Site, purpose, hypothesis probability, Evidence,
affected Claims, and Entity projections from scoped durable state. A human
merge does not apply the automatic threshold/tie policy and does not treat the
stored candidate probability as human confidence. Exact retries return the
same record; reused identities or changed content conflict, and a different
scoped actor cannot replay the first actor's receipt. A human outcome and
automatic merge are mutually exclusive for one exact hypothesis through the
same transaction lock and independent database validation.

`reverse_merge` accepts an exact caller-supplied split UUIDv7 and an
already-admitted human compensation Event. It is limited to an unreversed
`HUMAN` merge, appends the exact compensating split, and restores the recorded
source projection and Claim set without updating or deleting the hypothesis,
resolution, or merge. `IdentityCase` exposes bounded audit snapshots for the
private Inspector adapter, including actors, record times, candidate
probability, Evidence, Claims, and merge/split lineage. Pre-existing automatic
merges and their compensating splits are returned through that same snapshot,
but are never eligible for this human reversal method.

This candidate uses `NoTls` and rejects non-loopback/non-Unix-socket database
endpoints. It verifies already-admitted Events but does not construct, sign,
admit, or define the public payload for a resolution or compensation Event.
Production authentication, Authority, accepted wire contracts, live migration
evidence, and release validation remain required.

## Ownership prototype commands

The Hub currently exposes a trusted, localhost-oriented PostgreSQL command for
the entity and ownership slice. It requires `psql` plus a database connection
allowed to `SET ROLE engram_app`; production authentication and role
provisioning are not implemented here.

Create the initial immutable ownership Claim with `ownership-append`, then
record a transfer with:

```text
entity-claims DATABASE_URL TENANT_ID SITE_ID ACTOR_ID PURPOSE \
  ownership-transfer \
  CLAIM_ID SUBJECT_ID NEW_OWNER_ID VALID_FROM VALID_TO SOURCE_EVENT_ID \
  SUPERSEDED_CLAIM_ID PROPOSER_TYPE PROPOSER_VERSION CONFIDENCE PRIVACY_CLASS
```

`VALID_TO` may be `-` for an open `[VALID_FROM,)` world-valid interval. The
command validates the old Claim before writing and atomically appends:

```text
new owned_by Claim
new Claim --SUPERSEDES--> old Claim
```

The old Claim is never updated or deleted. The new Claim ID, subject, owner,
source Event, proposer, confidence, scope, privacy, and fixed edge direction
are returned in one `OWNERSHIP_TRANSFER|...` receipt. Reusing the same new
Claim ID is a rejected replay and does not add another row.

Read the projector-ready world lineage for one subject with:

```text
entity-claims DATABASE_URL TENANT_ID SITE_ID ACTOR_ID PURPOSE \
  ownership-lineage SUBJECT_ID
```

Output is deterministic by world-valid start and Claim ID:

```text
OWNERSHIP_LINEAGE_CLAIM|CLAIM_ID|SUBJECT_ID|OWNER_ID|VALID_FROM|VALID_TO|SOURCE_EVENT_ID
OWNERSHIP_LINEAGE_EDGE|NEW_CLAIM_ID|SUPERSEDES|OLD_CLAIM_ID|SOURCE_EVENT_ID|PURPOSE
```

This pipe format is a prototype interface. It does not escape arbitrary
delimiters, materialize a Belief, or authorize an action.

## Additive Homewalk source ingress

The opt-in source profile mounts `POST /v1/homewalk/sources` and
`POST /v1/homewalk/reviews` on the real local listener. See
`api/homewalk-sources-v1.openapi.yaml` and `config/demo/README.md` for exact pins,
version, media and header rules. Existing robot/boot HTTP/gRPC/Sync routes retain
their prior registrations and semantics. Source acceptance is not a completed
reviewed import or permission to act.

The additive ingest registrations accept `HomewalkCandidateAssessment` only
from MODEL import grants and `HomewalkSourceVerification` only from BRIDGE
import grants. Both require their own exact active source-policy Event type
permission and registered actor key. Descriptor 0011 and
`config/schema-registry/homewalk-ingest-v1-validator.json` identify the new
bounded payload checks; existing descriptor-0010 registrations remain unchanged.
An admitted assertion retains producer attribution, not trusted model binding,
successful native execution, consent approval or reviewed Claim acceptance.
The import v2 declaration is still not a routed operation.

Trusted local composition can use `HomewalkAdmissionStore::issue` and `revoke`
for five independently scoped operational grant kinds. These Rust APIs require
already registered current actors and an explicit source policy; they are not
public HTTP grant endpoints. Never expose a database login or token in a URL,
prompt, receipt or log. New source routes check current durable revocation in
the same transaction as the Event append; downstream read/dispatch integration
and source-consent deletion remain separately tracked campaign work.

The same opt-in composition now mounts `POST /v1/homewalk/imports` and
`GET /v1/homewalk/imports/{import_id}` using `api/homewalk-demo-v1.openapi.yaml`.
Only a current BRIDGE/HUMAN import grant may orchestrate imports. The caller key
permanently binds exact command bytes, and session/revision aliases converge on
one import. GET is read-only and requires current authorization; it never resumes
work. Source arrival may advance a retained stage receipt without reallocating
the import. When the existing local or presigned evidence configuration is also
enabled, both routes share its exact operator-scoped catalog. Import reconcile
reopens actual MCAP bytes and resolves only signed Event evidence ordinals;
callers cannot substitute a path or selector. Verification has a 10-second
whole-import I/O budget, with catalog byte/decompression limits unchanged.
Missing evidence remains pending and can resume; changed bytes or invalid
selectors are quarantined. Current evidence-policy denial fails closed and
the import grant is rechecked before committing the receipt. Historic verified
IDs do not authorize subsequent media reads or establish independent frames.
Native-package acceptance, reviewed identity, Claim qualification and projection
remain incomplete, so successful byte verification alone stays EVIDENCE_PENDING.
See E-03's requirement delta for the remaining stages.

Migration 0031 binds newly admitted source Events to their exact producer/profile
atomically. Historical Events lacking that binding stay readable through their
original owners but cannot be assigned a producer by retrying a source request.
Another producer cannot relabel a canonical duplicate. New operational tokens
for the same profile may retry; original grant expiry preserves historical
admission provenance rather than revoking source consent implicitly.
