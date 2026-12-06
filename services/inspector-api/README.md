# Local event, evidence, ownership, memory, action, and procedure HTTP prototype

`engram-http` is the functionality-first localhost seam for a signed robot
event, the SQLite edge ledger, exact event-linked MCAP evidence, and an optional
PostgreSQL ownership/memory/action/procedure bridge. It is not formal
M1/M2/M6/M8/M10 completion and does not change any task from `TODO`.

Run it from the repository root:

```bash
ENGRAM_LOCAL_EVIDENCE_CAPABILITY='local-inspector-capability-replace-me-0123456789' \
  ./scripts/mise.sh exec -- cargo run -p engram-inspector-api -- \
  --database /tmp/engram-edge.sqlite \
  --evidence-root "$PWD/adapters/mcap/fixtures" \
  --evidence-catalog /absolute/path/to/local-evidence-catalog.json
```

The default bind is `127.0.0.1:8081`. `--listen` accepts only a literal
loopback address. To listen on another interface, pass `--bind <address:port>`
together with `--tls-cert <pem>`, `--tls-key <pem>` and `--tls-client-ca <pem>`.
The listener verifies client certificates against the configured operator CA.
Use `--dev-insecure-loopback` for plaintext development. Route-specific
capabilities still apply over mTLS. The evidence root must be absolute. `--evidence-catalog` is
optional, but when present its manifest path must also be absolute and
`ENGRAM_LOCAL_EVIDENCE_CAPABILITY` must contain 32 to 256 printable ASCII bytes
without spaces. The capability without the catalog is also rejected as
incomplete configuration.
Catalog entry paths are relative to the evidence root; the MCAP adapter rejects
traversal and symlink resolution. The server adds browser CORS headers but does
not serve static UI files.

The bounded event timeline is disabled unless all six server-owned settings
below are present. A partial set, invalid UUIDv7, invalid purpose, short or
non-printable secret, or a cursor secret equal to the read capability fails
startup:

```text
ENGRAM_LOCAL_TIMELINE_CAPABILITY
ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET
ENGRAM_LOCAL_TIMELINE_TENANT_ID
ENGRAM_LOCAL_TIMELINE_SITE_ID
ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID
ENGRAM_LOCAL_TIMELINE_PURPOSE
```

Tenant and site constrain the SQLite read on the server. Principal and purpose
participate in the returned opaque configuration fingerprint, but this local
mechanism deliberately reports `authority_evaluated: false`: it is not
production authentication, authorization, privacy, or retention authority.
The read capability and cursor secret must be independently generated 32 to
256 byte printable-ASCII values and must never be placed in a URL.

The optional manifest is server-owned startup configuration, not request data:

```json
{
  "profile": "engram.local-evidence-catalog/v0",
  "root_id": "local-fixtures",
  "tenant_id": "01930000-0000-7000-8000-000000000101",
  "site_id": "01930000-0000-7000-8000-000000000102",
  "actor_id": "01930000-0000-7000-8000-000000000103",
  "purpose": "localhost evidence inspection",
  "entries": [
    {
      "evidence_id": "01930000-0000-7000-8000-000000000201",
      "relative_path": "synthetic-two-channel.mcap",
      "content_sha256": "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
      "privacy_class": "SITE_INTERNAL"
    }
  ]
}
```

The local profile rejects unknown JSON fields, an empty catalog, duplicate
evidence IDs, more than 4,096 entries, and manifest files larger than 1 MiB.
UUIDs, relative paths, 64-hex-character SHA-256 values, purpose, and privacy
classes are validated. Privacy must be one of `PUBLIC`, `SITE_INTERNAL`,
`PERSONAL`, `SENSITIVE_PERSONAL`, `RESTRICTED_OPERATIONAL`, or
`SAFETY_CRITICAL`. Startup indexes every entry and fails if the configured MCAP
is unavailable, invalid, outside bounded parser limits, or does not match its
declared content hash.

The manifest fixes one local root and one tenant/site/actor/purpose access
context. Every read independently requires the exact capability in
`X-Engram-Evidence-Capability` before event lookup, and all evidence responses
are `Cache-Control: no-store`. The token is hashed in server memory and is
neither serialized nor returned. The route also checks that the signed
`EvidenceObject` parent agrees with the cataloged MCAP identity, kind, digest,
size, privacy, and site before returning evidence. This is a bounded localhost
policy candidate with an in-memory catalog; it is not production authentication
or authorization, durable catalog service composition, credential custody,
S3-compatible/presigned transport, or a remote evidence guarantee.
One asynchronous mutex serializes local catalog opens, and this prototype does
not install a per-read deadline or cancellation contract.

PostgreSQL ownership, Inspector, action, and procedure routes are enabled only
when all five variables are present:

```text
ENGRAM_DATABASE_URL
ENGRAM_TENANT_ID
ENGRAM_SITE_ID
ENGRAM_ACTOR_ID
ENGRAM_PURPOSE
```

With all five absent, the existing event/evidence API works unchanged. A
partial set fails startup and names the missing variables. Tenant, site, actor,
and purpose are installed with `SET LOCAL` after `SET LOCAL ROLE engram_app` in
every PostgreSQL transaction. The current schema has no runtime login-role
provisioning, so the disposable tracer uses its bootstrap connection; a real
deployment must provide a trusted service credential that may assume
`engram_app` without giving SQL clients control of trusted context.

The Entity/Claim/Belief Inspector is separately disabled unless the server also
has this local capability:

```text
ENGRAM_LOCAL_MEMORY_CAPABILITY
```

It must contain 32 to 256 printable ASCII bytes without spaces and requires the
complete PostgreSQL configuration above. Present its exact value only in
`X-Engram-Memory-Capability`. The value is hashed in server memory, is never
serialized, and must not be placed in a URL. This private
`engram.local-memory-inspector-capability/v1` profile reports
`authority_evaluated: false`: it is localhost Interface admission, not accepted
Authority, production authentication, or authorization.

The identity-review workflow is independently disabled unless the server also
has:

```text
ENGRAM_LOCAL_IDENTITY_CAPABILITY
```

It has the same 32 to 256 printable-ASCII bound, requires the complete
PostgreSQL scope configuration, and is accepted only in
`X-Engram-Identity-Capability`. The server hashes the value in memory and
exposes three private Draft routes:

```text
GET  /v1/identity-hypotheses/{id}
POST /v1/identity-hypotheses/{id}:review
POST /v1/entity-merges/{id}:reverse
```

The GET response preserves every known candidate and the `NEW_ENTITY`
probability plus any existing automatic merge and compensation history. Review
accepts an exact caller-supplied resolution UUIDv7,
already-admitted human Event UUIDv7, explicit outcome, and bounded reason;
only `MERGE_EXISTING_ENTITY` accepts an explicit candidate UUIDv7. Reversal
accepts an exact split UUIDv7 and already-admitted compensation Event UUIDv7,
and applies only to an unreversed `HUMAN` merge. Actor, scope, stored
probabilities, affected Claims, and current projections remain server-derived.
Exact retries return the original record only to the same actor; mismatched
actor, identity, or content conflicts. Responses are `no-store` and state
`authority_evaluated: false`.
This is local Interface admission, not authentication, production Authority,
or an Event-construction/signing endpoint.

The first synchronization-control admission path is independently disabled
unless the server also has:

```text
ENGRAM_LOCAL_SYNC_CONTROL_CAPABILITY
```

It has the same 32 to 256 printable-ASCII bound and requires the complete
PostgreSQL scope configuration. Present exactly one value only in
`X-Engram-Sync-Control-Capability`; the memory capability never authorizes a
control. Startup rejects configuration that reuses the same value for the
memory and sync-control capabilities. The value is hashed in server memory.
The server exposes one private Draft route:

```text
POST /v1/sync/{robot_id}/boots/{robot_boot_id}:pause-evidence
```

Supply exactly one canonical UUIDv7 `Idempotency-Key` and an
`application/json` body containing only a printable, trimmed `reason` and an
integer `lifetime_milliseconds` from 1 through 600000. The server derives
Scope, actor, purpose, trace, and timestamps, then atomically commits the
dedicated `AUTHORIZED` audit fact and immutable request. HTTP 202 and
`PENDING_EDGE_CONTACT` mean durable admission only—not dispatch, delivery,
Edge receipt, or application. Exact retries return the original identities;
changed reuse conflicts; hidden targets remain non-disclosing. Responses are
`no-store`. This route is local-development-only, the controlling RFC remains
Draft, and Retry remains unavailable.

The post-run assessment journal uses PostgreSQL by default. Its Adapter can be
selected at startup with:

```text
ENGRAM_ASSESSMENT_STORE=postgres|sqlite
ENGRAM_ASSESSMENT_SQLITE_PATH=/absolute/private/assessment-journal.sqlite
```

`postgres` stores assessment revisions in the scoped append-only PostgreSQL
journal. `sqlite` requires `ENGRAM_ASSESSMENT_SQLITE_PATH` to name a file that
is absolute and resolves to a different filesystem object from `--database`;
relative paths plus symlink and hardlink aliases are rejected. This keeps the
assessment Module from changing the Event ledger's exact owned schema. It does
not create a PostgreSQL replica.
Using the assessment routes in either mode still requires all five PostgreSQL
variables above because the immutable terminal receipt and revision-0
projection remain in PostgreSQL. There is no replication,
reconciliation, import, or merge between the Adapters, so changing the setting
selects a different journal rather than combining their histories. Any other
value, a missing SQLite path, or any Event-ledger path alias fails startup.

Assessment projection, workspace, and append routes are default-deny. Enable
their bounded local Draft capability only with the complete four-variable set:

```text
ENGRAM_ASSESSMENT_CAPABILITY_TOKEN
ENGRAM_ASSESSMENT_CAPABILITY_POLICY_VERSION
ENGRAM_ASSESSMENT_CAPABILITY_EXPIRES_AT
ENGRAM_ASSESSMENT_HISTORY_CURSOR_KEY
```

With all four absent, the server starts with assessment access denied. A
partial set fails startup and names the missing variables. The capability and
cursor-key inputs must each contain at least 32 UTF-8 bytes, expiry must be an
RFC 3339 timestamp, and complete PostgreSQL ownership scope must also be
configured. Present the exact capability value as
`X-Engram-Assessment-Capability`; it is server-hashed and is neither serialized
into access receipts nor returned by the API. This mechanism is explicitly
`DRAFT_LOCAL_CAPABILITY_V1` with `authority_evaluated: false`. It is private
Interface admission for the localhost prototype, not accepted Authority,
authentication for a deployment, or permission to cause a physical effect.

PostgreSQL database schema version 7 retains the schema-v6 assessment journal
and adds the immutable, RLS-scoped
`procedure_assessment_access_receipts` table. New assessment and access-receipt
rows commit atomically. Existing assessment rows need no backfill and remain
readable with a null access receipt.

Procedure execution defaults to the existing in-process simulator. The bundled
out-of-process software fixture can instead be selected only when this complete
server-side set is present:

```text
ENGRAM_PROCEDURE_ADAPTER_PROGRAM=/absolute/path/to/engram-process-adapter-fixture
ENGRAM_PROCEDURE_ADAPTER_ID=engram-sim/process-fixture
ENGRAM_PROCEDURE_ADAPTER_VERSION=v4
ENGRAM_PROCEDURE_ADAPTER_TIMEOUT_MS=10000
ENGRAM_PROCEDURE_ADAPTER_JOURNAL_PATH=/absolute/path/to/process-adapter-journal.sqlite
```

A partial set, missing/non-file or relative executable path, non-fixture
identity, wrong filename, a canonical program directory different from the
current `engram-http` executable directory, a relative journal path or missing
journal parent, or deadline outside 1–300000 ms fails startup. The request
client cannot choose the executable, journal, or adapter
identity, and arbitrary external programs are not accepted. The fixture
receives one private v4 JSON command on stdin and returns one bounded JSON
start-or-get reply on stdout; no shell is involved. The journal is runtime-local
SQLite state used to bind the exact Execution and command digest to durable
progress and one terminal fixture report across process restarts. Active
progress remains robot-local and provisional: it creates neither a central
procedure receipt nor an Action Outcome before a terminal report. This is an
internal software-fixture seam, not the public EMP/gRPC runtime protocol or a
physical robot adapter.

## Prototype routes

### `GET /healthz`

Returns `{"status":"ok"}`.

### `GET /v1/robots`

Present the exact local memory capability in
`X-Engram-Memory-Capability`. Authorization precedes query decoding; query
parameters are rejected, and responses are `Cache-Control: no-store` with
`Vary: X-Engram-Memory-Capability`. The bounded response lists active
RobotManifest versions in robot-ID order with their activation generation,
local storage SHA-256, unverified declared hash/signature state, and validated
sensor, effector, skill, frame, privacy, model, network, and safety facts.
Activation generation and network byte rates are exact unsigned decimal
strings so the browser never truncates valid Protobuf `uint64` values.

The route labels `integrity_profile: UNVERIFIED_DRAFT` and
`offline_capabilities_defined: false`. It does not treat known-field Prost
bytes as a portable canonical signature preimage, invent offline operating
bounds, grant Authority, or expose an onboarding write surface.

### `GET /v1/robots/{robot_id}/manifest-history`

Present the same memory capability only in `X-Engram-Memory-Capability`.
Authorization precedes UUID/query interpretation; the robot ID must be one
canonical lowercase UUIDv7, every query string is rejected, and a missing or
RLS-hidden robot returns the same `404`. Nested robot responses are
`Cache-Control: no-store` with `Vary: X-Engram-Memory-Capability`.

The route reads one repeatable-read, Scope-filtered snapshot of at most 256
retained immutable versions and 16 MiB of retained wire, failing closed rather
than truncating. Activated versions are ordered only by exact activation
generation; never-activated retained versions follow deterministically and
carry null activation facts. The active token is labelled `*_at_read`.
Adjacent activated versions are compared by the Core classifier in the
previous-to-current direction.

`diff_basis: RECOMPUTED_WITH_CURRENT_DRAFT_CLASSIFIER` and
`diff_recorded_at_activation: false` make the evidence boundary explicit. The
classification is not a persisted historical decision, activation approval,
Authority, runtime availability, connectivity, verified integrity, or proof a
physical capability works. The response is a bounded safe summary: software
versions, per-sensor and per-effector operating limits, detailed payload/reach
limits, procedure IDs, transform values and evidence, and
signature/certificate/evidence bytes are deliberately omitted. Raw retained
wire, purpose Scope, actor IDs, and capability material are never returned.

### `GET /v1/sync`

Present the same exact local memory capability in
`X-Engram-Memory-Capability`. Authorization occurs before request-shape or
database evaluation, query parameters are rejected, and every response is
private with `Cache-Control: no-store` and
`Vary: X-Engram-Memory-Capability`.

The Draft response is one bounded, repeatable-read projection of persisted Hub
facts. It unions active-manifest robots with sync-head robots, retains up to 256
robots and 256 boot heads, and fails closed rather than truncating larger
scopes. Within the same repeatable-read snapshot, each retained session,
Event-batch operation, Event result, Evidence ticket, upload observation, and
durability receipt domain is capped at 16,384 visible rows. A 16,385th row in
any one domain returns `413 ENGRAM_RESOURCE_LIMIT` for the complete request;
the route never publishes a partial aggregate. Each boot reports the exact
active session, session count, protocol,
`head_updated_at`, cursor receipt, contiguous source sequence, durable
watermark, Event-batch operation and result counts, and Hub-side Evidence ticket/observation/
durability counts. Every database `numeric(20,0)` is returned as a canonical
decimal string so valid `uint64` values survive JavaScript unchanged.

`head_updated_at` is a lease/cursor mutation time, not a heartbeat or last-seen
signal. The route therefore fixes connectivity to `UNKNOWN` and Edge backlog,
disk, degraded mode, policy/model versions, and artifact hints to
`NOT_REPORTED`. Retry and the Pause UI remain unavailable. A separate
local-development Pause admission route now records an authorized immutable
request, but no Hub dispatcher or Edge outcome writer exists yet. The route
never returns
cursor tokens, upload ticket tokens, paths, message/batch digests, Evidence
digests, key references, capability material, or purpose-scope arrays. Its
`LOCAL_DEVELOPMENT_ONLY` receipts are observations, not production Hub
authority, Evidence reclamation permission, or physical-action permission.
The bounded index reports Event result counts but explicitly marks detailed
error reason codes as `NOT_INCLUDED`; reason drill-down remains part of formal
M3-011 rather than being silently implied by the aggregate.

### `GET /v2/sync`

The v2 route uses the same capability, query-free/body-free request boundary,
repeatable-read Scope, `no-store` cache policy, and fail-closed resource limits
as v1. It preserves the v1 persisted-Hub-facts projection while additionally
loading the bounded persisted runtime-observation domain. Runtime lifecycle
facts are the only source for `ONLINE` or `OFFLINE`; missing or ambiguous
observations remain `UNKNOWN`. The v1 route remains available unchanged for
clients that require the draft-v1 response shape. Event-error drill-down stays
on `/v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors`.

### `POST /v1/events:append`

The body is one raw `EventEnvelope` Protobuf with content type
`application/x-protobuf`. This prototype accepts only the bundled
`engram.evidence.image.observed` / `EvidenceObject` / `draft-0001` registry
entry and verifies the frozen public test key in
`tests/fixtures/golden_event.public-test-key.json` through the exact checked-in
Draft source-policy candidate before append. The server explicitly opens the
ledger in local-candidate mode; this is not authenticated policy activation.

```bash
curl --fail-with-body \
  -H 'Content-Type: application/x-protobuf' \
  --data-binary @tests/fixtures/golden_event.pb \
  http://127.0.0.1:8081/v1/events:append
```

The JSON status is `ACCEPTED` after the first local-candidate transaction
commits and `DUPLICATE` only for the same full identity and exact signed wire.
Reusing either unique identity for different immutable bytes fails instead of
replacing or acknowledging the conflicting event. These are localhost demo
statuses, not production admission claims. Append and event-read responses
also return `"admission_scope":"LOCAL_DEVELOPMENT_ONLY"` so callers cannot
erase that distinction.

### `GET /v1/events`

Present the exact local read capability in
`X-Engram-Timeline-Capability`. Authorization precedes query decoding and all
responses use `Cache-Control: no-store`. Required query parameters are
canonical UUIDv7 `robot_id` and `boot_id`. Optional parameters are:

- `mode=observed|record` (default `observed`);
- exact `event_type` of at most 1,024 UTF-8 bytes;
- inclusive canonical signed-decimal `from_ns` and `through_ns` in the
  Protobuf timestamp domain; and
- the server-issued opaque `page_cursor`, at most 8,192 bytes.

```text
GET /v1/events?robot_id=<uuid>&boot_id=<uuid>&mode=observed&event_type=<optional>&from_ns=<optional>&through_ns=<optional>&page_cursor=<optional>
```

The server reads one exact tenant/site/robot/boot snapshot from SQLite, rejects
more than 64 events or more than 4 MiB of aggregate exact Protobuf, validates
stored projections against the immutable wires, plans the complete causally
closed set, and only then applies filters and fixed 16-event presentation
pages. It never plans pages independently. The response returns the Draft
replay profile, selected mode, `authority_evaluated: false`, a 64-lowercase-hex
`scope_configuration_id`, whole-snapshot ambiguity and causal/time-conflict
receipts, `events`, and `next_page_cursor`. Each event exposes its IDs,
sequence, type/schema, observed/recorded nanoseconds, uncertainty, causal
parents, content hash, signature metadata and bytes, privacy/retention classes,
trace ID, and evidence selectors. Precision-sensitive integers remain JSON
decimal strings. Evidence selectors now also expose their numeric signed-array
`reference_ordinal` and `exact_mcap_available: false`; this SQLite timeline does
not claim that the central PostgreSQL MCAP projection was checked.

Cursors are keyed, canonical, query/configuration-bound, and valid for one
fixed 15-minute lifetime. They carry keyed full-provenance membership tokens,
not plaintext event IDs, and exclude later arrivals while the current scoped
boot still fits the same 64-event/4-MiB local envelope. If current state crosses
either bound, continuation fails with the same resource-limit response rather
than scanning an unbounded boot or weakening snapshot membership. The formal
million-event timeline requires a different durable pagination/index design.
World-time mode and Rerun navigation are not implemented by this bounded
candidate.

### `GET /v1/events/{event_id}/evidence/{reference_ordinal}`

The route selects exactly one of two startup backends. Existing local mode uses
the absolute `--evidence-catalog`, `--evidence-root`, and
`ENGRAM_LOCAL_EVIDENCE_CAPABILITY`. Hub-backed mode omits both local Evidence
arguments and requires this complete server-only profile:

```text
ENGRAM_LOCAL_EVIDENCE_CAPABILITY=browser-to-inspector-capability-at-least-32-bytes
ENGRAM_LOCAL_HUB_EVIDENCE_ORIGIN=http://127.0.0.1:8082
ENGRAM_LOCAL_HUB_EVIDENCE_CAPABILITY=distinct-inspector-to-hub-capability-at-least-32-bytes
ENGRAM_LOCAL_HUB_EVIDENCE_REQUEST_TIMEOUT_MILLISECONDS=2000
```

The Hub origin must be literal loopback HTTP with an explicit nonzero port and
no userinfo, path, query, or DNS hostname. Timeout is a canonical integer from
1 through 300000. Local and Hub modes are mutually exclusive, partial profiles
stop startup, and the two capabilities must differ. There is no failure
fallback from Hub to the local catalog.

`event_id` identifies one exact admitted event in the selected backend.
`reference_ordinal` is a canonical unsigned 8-bit decimal string (`0` through
`255`, with no leading zero). Local mode loads the Event's persisted SQLite
Protobuf bytes. Hub mode forwards only the canonical Event ID and ordinal to
the loopback Hub, which loads the exact PostgreSQL admission wire and resolves
the signed reference through its durable catalog:

```bash
curl --fail-with-body \
  -H 'X-Engram-Evidence-Capability: local-inspector-capability-replace-me-0123456789' \
  'http://127.0.0.1:8081/v1/events/01930000-0000-7000-8000-000000000301/evidence/0'
```

The browser request accepts no filename, topic, timestamp, frame range,
object-store URI, Hub origin/capability, or presigned URL. The Inspector
authenticates that request before parsing or contacting Hub, constructs the
canonical upstream path, injects only the distinct server-owned Hub
capability, and bounds the whole request plus response body. It follows no
redirect and relays no upstream headers or error body. Topic/time/frame
selection comes from the immutable Event reference. Hub returns the original
signed selection, not a normalized reconstruction, and Inspector validates and
reconstructs the strict locator-free response before returning it.

The response returns the event and evidence identities, reference ordinal,
selector profile, verified `content_sha256`, decimal-string `file_bytes`,
privacy class, topic, the signed start/end/frame selector with explicit
exclusive bounds, and exact message coordinates. Each message contains
decimal-string physical and channel ordinals, channel ID, log time, and publish
time. It returns neither raw MCAP payloads nor reconstructed payload sequence or
message-data hashes.

Missing, duplicate, or incorrect browser capabilities return uniform HTTP 403
`ENGRAM_EVIDENCE_ACCESS_DENIED` before event lookup. A missing event, missing
reference, hidden/cross-scope entry, or policy denial collapses to the same HTTP
404 `ENGRAM_EVIDENCE_MISSING`; an unconfigured manifest returns HTTP 503
`ENGRAM_NOT_CONFIGURED`; and changed or conflicting catalog content returns
HTTP 409 `ENGRAM_EVIDENCE_CHANGED`. Storage availability and local resource
limits remain separately reported. Hub 401/403 or malformed success data is a
server-configuration failure; the browser is never instructed to supply the
Hub credential. This route proves bounded Hub-verified evidence metadata only;
decoded media remains separate work.

### `POST /v1/events/{event_id}/evidence/{reference_ordinal}:open-rerun`

This private Draft action opens only a normalized central MCAP projection that
matches the admitted Event's exact signed Evidence ordinal. It accepts no body
or query string. The independent `X-Engram-Evidence-Capability` is validated in
constant time before Event, path, query, or projection lookup; the memory
capability cannot authorize raw Evidence.

After scoped read-only Event/projection validation, the injected opener receives
only the exact server-side admitted Event wire and the ordinal. It receives no
browser selector, source path, object URI, or capability. The success receipt is
also locator-free and only reports the private contract, `LAUNCHED`, an ephemeral
native-loopback viewer profile, and `EXACT_SIGNED_MCAP_RAW_ONLY`. The generic
profile does not claim decoded video, depth, point-cloud, or 3D semantics.
Viewer persistence is disabled by omitting Rerun's `--persist-state` option.
`LAUNCHED` acknowledges a successful operating-system spawn only; it does not
claim Viewer readiness, continued liveness, ingestion, rendering, or human
visibility.

Without an injected opener the action fails closed with HTTP 503
`ENGRAM_RERUN_NOT_CONFIGURED`. A missing, hidden, unsigned, or unprojected
ordinal collapses to HTTP 404; viewer failure is HTTP 503. Every response is
`Cache-Control: no-store` and varies on `X-Engram-Evidence-Capability`.

The production-local opener is enabled only when all of the existing scoped
PostgreSQL memory Inspector configuration, local Evidence catalog configuration,
and these two variables are present:

```text
ENGRAM_RERUN_BIN=/absolute/path/to/rerun-0.36.0
ENGRAM_RERUN_ARTIFACT_ROOT=/absolute/path/to/existing-private-directory
```

`ENGRAM_RERUN_BIN` must be an absolute, regular, executable Rerun `0.36.0`
binary. `ENGRAM_RERUN_ARTIFACT_ROOT` must already be an absolute, non-symlink
Unix directory with exact mode `0700`; the adapter creates and later removes an
owned opaque `0700` launch directory beneath it. Partial configuration stops
startup. The separately entered Evidence capability remains the only HTTP
authorization for this action.

Hub-backed evidence metadata does not configure this opener because the native
adapter requires local raw bytes. Exact Event responses include
`rerun_available`; the browser shows “Open exact selection in Rerun” only when
the local opener actually exists. The current browser treats a missing field
from an earlier Draft server as `false`; because an older browser cannot
understand the new Hub-only state, deploy this private UI/API pair together.

The server securely reopens the cataloged source below its allowlisted root,
rechecks the source SHA-256, maps the catalog's signed physical message
ordinals to full raw coordinates, and derives at most 256 messages and 64 MiB.
The native adapter independently reenforces the 64 MiB artifact ceiling before
creating the mode-`0600` file. The official binary is installed separately and
is not committed or redistributed by Engram.

### `POST /v1/ownership:project`

The JSON body names a canonical UUIDv7 subject and an explicit RFC3339 world
query time:

```json
{
  "subject_entity_id": "01920000-0000-7000-8000-000000000601",
  "world_at": "2026-08-04T00:00:00Z"
}
```

The adapter locks the scoped subject Entity, loads its immutable entity-valued
`owned_by` Claims and `SUPERSEDES` edges, converts PostgreSQL microseconds to
their exact signed Unix-nanosecond values, and calls the one adjudication seam:
`engram_state::project_ownership(OwnershipProjectionRequest)`. It does not
reimplement winner selection in SQL or HTTP code. For this prototype,
`claim_edges.from_claim_id` is the superseding Claim and `to_claim_id` is the
superseded Claim; M2-003 must canonically freeze that generic edge direction.

The response is one stable trace shape:

```text
{
  outcome,
  subject: {entity_id, display_name, status},
  belief: {
    belief_id, predicate, status, selected_owner, alternative_owners,
    probability, valid_from, valid_to, computed_at,
    projection_version, adjudicator_version
  },
  claims: [{
    claim_id, owner, valid_from, valid_to, recorded_at, source_event_id,
    initial_confidence, relationship, verdict, reason_codes
  }],
  history: [{
    status, selected_owner, alternative_owners, valid_from, valid_to,
    supporting_claim_ids, contradicting_claim_ids
  }]
}
```

UUIDs and RFC3339 timestamps remain JSON strings. PostgreSQL values are
rendered with nine fractional digits; their final three digits are zero because
the relational schema stores microseconds. `PROVISIONAL`, `DISPUTED`, and
`UNKNOWN` come directly from the pure projector. The deterministic MVP
probability is the maximum `initial_confidence` among the current supporting
Claims for `PROVISIONAL`; it is `0.0` for `UNKNOWN` or `DISPUTED`. This does not
claim corroboration, calibration, or independent evidence.

The first projection and each material change return `PROJECTED`. The adapter
keeps one stable `belief_id`, replaces only the rebuildable current row and
current lineage, and appends a complete history generation plus history
lineage in the same transaction. Material comparison includes status, selected
and alternative IDs, probability, validity, projector/adjudicator versions,
current Claim lineage, historical snapshots, and validation receipts. An
identical replay performs no writes and returns `UNCHANGED` with the persisted
`computed_at`.

### `GET /v1/ownership/{subject_entity_id}`

Returns the latest persisted trace with `outcome: "CURRENT"`. It reads the
current Belief, latest history generation, and immutable Claim receipts under
the same RLS context. A missing scoped Entity or unprojected Belief returns HTTP
404 with `ENGRAM_NOT_FOUND`. When ownership is disabled, both ownership routes
return HTTP 503 with `ENGRAM_NOT_CONFIGURED`. The independently configured
SQLite timeline and event-plus-ordinal Evidence routes remain available; the
central PostgreSQL exact Event detail described below is part of the memory
adapter and also returns HTTP 503 when that adapter is not configured.

### `GET /v1/entities`

This private Draft route requires `X-Engram-Memory-Capability` before request
validation and accepts no query string. It reuses the Hub
`EntityRegistry` PostgreSQL list path in a scoped, read-only, repeatable-read
transaction. The response is deterministic UUID order and contains at most 256
current Entity projections with type, status, optional merge target, and exact
privacy Scope. A larger authorized scope fails closed with HTTP 413 rather than
returning a partial list.

The `engram.inspector-entity-index/draft-v1` envelope reports
`authority_evaluated: false`; it is a private localhost discovery surface, not
an accepted OpenAPI/EMP contract, generated binding, mutation route, or
production authorization decision.

### `GET /v1/entities/{id}`, `GET /v1/claims/{id}`, and `GET /v1/beliefs/{id}`

These three private Draft routes return one complete bounded explanation
envelope for the exact focal UUIDv7. They require
`X-Engram-Memory-Capability` before path or query decoding. Optional exact RFC
3339 cuts are independent:

```text
GET /v1/entities/{id}?world_at=<exact-time>&recorded_as_of=<exact-time>
GET /v1/claims/{id}?world_at=<exact-time>&recorded_as_of=<exact-time>
GET /v1/beliefs/{id}?world_at=<exact-time>&recorded_as_of=<exact-time>
```

`world_at` selects half-open world-valid intervals. `recorded_as_of` is an
inclusive knowledge cut. The focal immutable Claim itself ignores `world_at`
but honors `recorded_as_of`; related Belief history still honors both axes.
Every returned exact time contains decimal `seconds`, integer `nanos`, and
canonical nine-digit RFC 3339 text. The declared record basis is
`DATABASE_PRE_COMMIT_RECORDER_STAMP`, which is distinct from Belief
`computed_at`. PostgreSQL timestamp fields may carry only microsecond precision;
the adapter does not invent the final three digits.

The shared `engram.inspector-lineage/draft-v1` envelope contains:

- the focus and normalized query cuts;
- Entity identity and creation time; current status, names, scope/privacy, and
  aliases only without a record cut; plus cut-filtered unresolved identity
  hypotheses and merge/split lineage;
- immutable typed Claims, world validity, record time, source Event, proposer,
  confidence, scope/privacy, versions, Claim Edges, verified exact Evidence
  references, and affected Beliefs;
- the selected Belief segment, every alternative, probability, exact clocks,
  scope/privacy, versions, normalized Claim/Edge lineage and Evidence roots;
- ordered Belief history with normalized replay lineage, validator runs, and
  derived change-reason codes;
- explicit unresolved conflicts; and
- accepted append-only corrections, marked `PROJECTED` only when the new Claim
  and `CORRECTS` Edge appear in the selected normalized replay lineage,
  otherwise `ACCEPTED_PENDING_PROJECTION`.

### `GET /v1/events/{event_id}`

The exact Event route requires the same `X-Engram-Memory-Capability`, checked
before path or query parsing, but returns a separate
`engram.inspector-event-detail/draft-v1` envelope with the same local access
profile and `authority_evaluated: false`. The path requires one canonical
UUIDv7 and accepts no query string. The route reads the immutable admitted Event
wire from `engram.event_admission_records` in the same scoped, read-only,
repeatable-read PostgreSQL transaction as the relational Event row and optional
normalized MCAP reference projections. It returns immutable Event provenance
and signed Evidence-reference metadata without returning the payload, evidence
bytes or locator, admission receipts, policy contents, or capability.

Evidence references preserve their signed repeated-field order and carry a
numeric `reference_ordinal` equal to their array index. An
`exact_mcap_available` flag is true only when the same transaction finds an
exact normalized MCAP projection whose ordinal, Evidence identity, topic,
time selector, and frame selector match the signed reference. A missing
projection leaves the signed reference visible and prevents the UI from
offering an exact MCAP action; a mismatched projection fails as invalid stored
state. The flag proves only the central normalized binding. It does not prove
that the separate localhost evidence catalog is configured or that the private
event-plus-ordinal Evidence endpoint can currently open the segment.

The Event detail is an admitted exact-wire metadata projection, not current
payload-schema revalidation. Durable admissions may reference different
historical schema-registry snapshots, while the current Inspector process does
not yet resolve those snapshots by stored receipt. Structural Event decoding
and stored receipt/projection binding checks therefore protect this private read
without claiming that the current registry reproduced the original
schema-admission receipt or that the read reran Ed25519 signature verification.
The UI labels the stored signature as not locally verified. Add versioned
registry-snapshot resolution and explicit signature-verification policy before
promoting this route to an accepted public contract.

An authorized hidden, missing, or unadmitted Event returns HTTP 404
`ENGRAM_NOT_FOUND`. A malformed or noncanonical identity or any query string
returns HTTP 400 `ENGRAM_INVALID_ARGUMENT`; missing, duplicate, or invalid
capabilities return HTTP 403 `ENGRAM_MEMORY_ACCESS_DENIED`; unavailable storage
returns HTTP 503; and mismatched durable Event/admission/projection state returns
HTTP 500 `ENGRAM_INVALID_STORED_STATE`. The route returns one complete Event or
fails; it has no partial/truncation response.

### `GET /v1/model-proposals/{event_id}`

This query-free private Draft route requires the same
`X-Engram-Memory-Capability`, authorized before path interpretation. The
canonical UUIDv7 must resolve to one exact admitted
`engram.model.proposal.recorded` Event in the current RLS Scope. Unlike generic
Event detail, this narrower projection revalidates the current `draft-0001`
model-run schema, exact field set, proposal-batch shape, UUIDs, bounded
at-most-one-Claim/no-alternative/full-frame profile, artifact-set digest, and
normalized output digest. A non-model Event returns 404; malformed stored model state fails
closed with 500.

The response includes exact model/projector/input/prompt/schema/output
identities, prompt and schema versions, runtime, calibration domain, sampling
and safety JSON receipts, token/media counters, latency, micro-US-dollar direct
cost, cache status, domain-policy epoch/digest, and the immutable model-run
Event receipt. It then reads the exact causal-parent Event and requires the
declared signed Evidence ordinal before returning its time/frame/topic window
and normalized-MCAP/Rerun availability.

The truth boundary is part of the machine contract, not decorative UI copy:
`model_output_kind` is always `PROPOSAL`, `belief_status` is always
`NOT_A_BELIEF`, and `direct_belief_materialization_allowed` is always `false`.
Disposition `PROPOSED` with candidate output maps to
`PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED`; an empty output maps to
`NO_CANDIDATE_CLAIMS`; either quarantine maps to `QUARANTINED_NO_CLAIM`. This
Event read view does not independently inspect the Claim/edge aggregate. It
reads no Belief and asserts no adjudication or Authority. It does not claim a
released cross-snapshot API, model-registry health, decoded Evidence semantics,
or production authorization.

The route performs two immutable exact-Event reads: the requested model-run
Event and its declared causal-parent source Event. It performs no Belief or
Belief-history read, lineage-membership check, or ambiguity resolution. Each
read is independent, so this Draft route makes no released cross-snapshot
consistency claim.

For the three lineage routes, the raw query is limited to 4,096 bytes. Results
are limited to 256 Claims, 1,024 lineage Edges, 128 Belief revisions, and 256
Entity links/corrections. Overflow returns HTTP 413
`ENGRAM_RESOURCE_LIMIT` without a partial envelope. Malformed identities/times
return HTTP 400 `ENGRAM_INVALID_ARGUMENT`; missing, duplicate, or invalid
capabilities return HTTP 403
`ENGRAM_MEMORY_ACCESS_DENIED`; an authorized hidden or missing resource returns
HTTP 404 `ENGRAM_NOT_FOUND`; unavailable storage returns HTTP 503; and
inconsistent canonical state returns HTTP 500 `ENGRAM_INVALID_STORED_STATE`.
The Entity index and all lineage responses are `Cache-Control: no-store` and
vary on the memory capability.

This is not an accepted OpenAPI/EMP contract and has no generated bindings or
production Authority adapter. The current automated backend evidence is
software-fixture based; run an attended fresh migrated PostgreSQL fixture,
cross-scope/RLS matrix, and root gates before formal M2-009 completion.
No current test composes the central Event projection with the separate local
SQLite/catalog Evidence resolver, and the accepted product resource
`GET /v1/evidence/{id}` remains unimplemented. Causal parents are returned as
IDs, not navigable Event links, and this read adds no graph-wide cycle proof.
The Entity route is also deliberately limited to exact `owned_by` /
`OWNED_BY_V1`; it does not yet implement the product specification's general
current/historical property or location inspection. Entity rows have no
canonical privacy-class field, so the envelope returns no Entity-level value
instead of deriving one from related records.

The schema also has no append-only history for mutable Entity projection
fields. With `recorded_as_of`, the response therefore sets
`entity.projection_record_time_evaluated: false` and clears Entity type, status,
names, retirement, scopes, privacy, and aliases instead of leaking the current
row into a historical explanation. Entity ID/creation plus record-filtered
identity hypotheses and merge/split lineage remain. Without a record cut the
flag is `true` and the current header/aliases are returned. This is an explicit
source gap, not historical Entity reconstruction.

### `POST /v1/memory:compile`

The optional current-memory adapter additionally requires trusted server-side
scope. Clients cannot set tenant, site, principal, on-behalf-of, purpose, or
privacy context:

```text
ENGRAM_MEMORY_PRINCIPAL_ID
ENGRAM_MEMORY_ON_BEHALF_OF_ID
ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES=PERSONAL,SITE_INTERNAL
```

All three must be present with the five ownership variables. A partial memory
configuration fails startup; with all three absent only the memory route
returns HTTP 503. The exact request has seven fields and rejects unknown or
missing fields, including a missing `world_at`:

```json
{
  "task_id": "01930000-0000-7000-8000-000000000a01",
  "entity_hints": ["01930000-0000-7000-8000-000000000601"],
  "predicates": ["owned_by"],
  "world_at": "2026-08-05T12:00:00Z",
  "max_items": 20,
  "max_text_bytes": 65536,
  "formats": ["STRUCTURED", "PLANNER_TEXT", "BEHAVIOR_TREE_BLACKBOARD"]
}
```

The bounded prototype accepts only current `owned_by`, 1–100 entity hints and
items, at most 65,536 text bytes, and the complete tied three-view format set.
It executes the parameterized `engram-query` plan inside the trusted
repeatable-read/RLS transaction, resolves the exact matching latest
`belief_history` snapshot, verifies that snapshot against the current Belief
and history Claim relationships, and resolves Evidence citations through the
Claim source Event. Any missing/out-of-site hint, unsupported predicate,
historical field, client-supplied scope, or budget that would omit required
uncertainty fails closed.

The response is the native `engram-compiler::CompiledMemory` serialization:
one snapshot/query receipt plus `structured`, grounded `planner_text`, and
`blackboard` views. `DISPUTED` and `UNKNOWN` remain explicit and
non-actionable. For the compiler's inspectable-candidate invariant, a disputed
entity-valued Belief exposes the first stable alternative as a candidate while
its actionability mask still forbids acting on it. The snapshot fingerprint
binds trusted scope, normalized request, exact current Belief values and
versions, history identity/time, Claim lineage, and citations. Expiry is the
latest included history generation plus one day; risk-dependent expiry remains
formal M6 work.

Run the disposable PostgreSQL 18 integration tracer after building the API:

```bash
tests/memory_compile_api.sh
```

It proves actionable Bob ownership, non-actionable disputed/unknown ownership,
history Claim/Evidence lineage, tied views, byte-identical replay, and
scope/budget/injection/historical/client-RLS rejection. This is a local
`owned_by` product-spine adapter, not generic M6 retrieval, authorization,
snapshot, compiler, or task completion.

### `POST /v1/action-proposals:evaluate`

Evaluates the current persisted `owned_by` Belief for one bounded action:

```json
{
  "subject_entity_id": "01920000-0000-7000-8000-000000000601",
  "intended_recipient_id": "01920000-0000-7000-8000-000000000603",
  "action": "handoff_item",
  "repairs": {
    "inspect": true,
    "ask_authorized_person": true
  }
}
```

The actor installed by `ENGRAM_ACTOR_ID` must be a persisted robot. The client
cannot send policy, Authority, risk, planner, identity, or expiry results;
unknown JSON fields are rejected. The generic `handoff_item` request must omit
`robot_id` and its returned `proposal.execution_target` is `null`. The
deterministic procedure pilot instead evaluates this exact body:

```json
{
  "subject_entity_id": "01920000-0000-7000-8000-000000000601",
  "intended_recipient_id": "01920000-0000-7000-8000-000000000603",
  "action": "put_away_personal_item",
  "robot_id": "robot_b",
  "repairs": {
    "inspect": true,
    "ask_authorized_person": true
  }
}
```

For `put_away_personal_item`, `robot_id` is required and must be exactly
`robot_a` or `robot_b`. This is the server-owned simulator profile recorded in
the execution target, not the PostgreSQL actor UUID installed by
`ENGRAM_ACTOR_ID`. The protected pilot action receives a fixed server-owned
simulated Authority receipt for this localhost flow; the client cannot supply
it, and it is not a real Authority grant. The versioned starter policy supports
only the bounded handoff and simulated procedure actions; an unrelated action
such as `enter_medication_storage` is deterministically denied before Authority
or memory is evaluated.

One repeatable-read transaction loads the current Belief, latest history
snapshot and lineage, calls `engram_decision::evaluate`, then inserts the
server-generated UUIDv7 Action proposal, exact Belief/history/Claim links, and
Authorization Decision. The response shape is:

```text
{
  proposal: {
    proposal_id, subject_entity_id, intended_recipient_id, action,
    execution_target: null | {
      procedure_id, procedure_version, source_procedure_hash, binding_hash,
      robot_id, robot_manifest_version, adapter_id, adapter_version
    },
    created_at
  },
  decision: {
    decision_id, final_decision, reason_codes, expires_at, stages,
    input_snapshot_hash, policy_version, authority_epoch,
    belief: {
      belief_id, belief_history_id, claim_ids, selected_owner, status,
      projection_version, adjudicator_version
    }
  }
}
```

IDs and UTC whole-millisecond times are strings. A provisional selected owner
matching the intended recipient returns `USE`. Mismatch never returns `USE`;
disputed ownership follows available `INSPECT`, authorized `ASK`, then
`ABSTAIN`. The exact stage trace preserves `NOT_EVALUATED` after policy denial.

### `POST /v1/procedure-runs:execute`

Executes only the exact runtime target tied to a still-current `USE` Decision
for `put_away_personal_item`:

```json
{
  "proposal_id": "<server proposal UUIDv7>",
  "decision_id": "<server decision UUIDv7>",
  "robot_id": "robot_b",
  "idempotency_key": "two-robot-pilot-b"
}
```

The flat response is the exact durable run receipt:

```text
{
  capability, replayed, runtime_replayed, idempotency_key,
  proposal_id, decision_id, execution_id,
  procedure_id, procedure_version, source_procedure_hash,
  robot_id, robot_manifest_version,
  adapter_id, adapter_version, binding_hash, status,
  operator_projection: {
    schema_version: 1, revision: 0,
    termination: {kind: COMPLETED} |
      {kind: SAFE_STOPPED, cancellation_id, evidence_ref},
    effect_verdict_at_termination: ACHIEVED | NOT_ACHIEVED | UNKNOWN,
    effects: [{sequence, effect, expected, verdict, reason_code, evidence_refs}],
    compensation: {needed: UNKNOWN, reason_codes, action_authorized: false},
    late_evidence: {
      apply_as: APPEND_AND_REPROJECT,
      fresh_authorization_required: true,
      may_change, cannot_change
    }
  },
  steps: [{
    sequence, slot, skill_id, skill_version, status,
    expected_effect, observed_effects, checkpoint,
    recovery: null | {failure_code, action, attempt, bounded}
  }],
  outcome: {
    outcome_id, status, started_at, ended_at,
    observed_effects, evidence_refs
  }
}
```

New terminal receipts always persist projection schema 1 at revision 0 and
reconnect replays those exact bytes. Legacy immutable response receipts may
omit `operator_projection`; absence does not authorize a client to infer effect
quality from `status`. `SAFE_STOPPED` describes verified execution termination,
while `effect_verdict_at_termination` preserves aggregate uncertainty that may
not map to a named effect row. The ordered rows independently preserve achieved
observations and keep conflicting, failed-but-unverified, or unattempted effects
`UNKNOWN`. A failed command alone is not proof that its physical effect did not
occur. Compensation remains unknown and unauthorized, including when an
unmapped observation makes the aggregate verdict unknown despite achieved named
effects. The late-evidence object states the future append-and-reproject
boundary. The assessment routes below append bounded later revisions and read
the latest projection, but do not attach evidence or dispatch compensation.

`capability` is `DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT` for the default
adapter or `OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT` for the exact bundled
software fixture. The in-process simulator returns `evidence_refs: []`; a
successful fixture run returns four synthetic `fixture://` references. Those
references prove fixture-observation lineage only, not physical evidence.
One canonical
`put_away_personal_item@7` source procedure binds to distinct server-owned
profiles: Robot A uses `rgb_inspect`, `parallel_jaw_grasp`,
`differential_drive_nav`, and `parallel_jaw_place`; Robot B uses
`depth_inspect`, `vacuum_pick`, `omni_nav`, and `vacuum_release`. Source hashes
match, while manifest versions and binding hashes differ. Evaluation receipts
the selected adapter ID/version; execute must match that same identity.

The bundled software fixtures fail Robot B's first `grasp` attempt with
`GRASP_FAILED`, then
uses bounded `alternative_grasp` recovery and records the passed
`held($item)` checkpoint. The final run and Outcome are `SUCCEEDED`. Before
dispatch the service reserves the scoped idempotency key and immutable
proposal/Decision/execution target; after simulation it persists the tied
Action Outcome, runtime receipt, and response receipt. An identical replay
returns HTTP 200 with the stored response and only `replayed` changed to
`true`; it creates neither a second run receipt nor a second Outcome. Reusing
the key for a different semantic request returns HTTP 409
`ENGRAM_IDEMPOTENCY_CONFLICT`; attempting the same proposal and Decision under
an alternate key returns the same conflict rather than creating a duplicate
execution. `runtime_replayed: false` means the runtime started a new
software-fixture run; `runtime_replayed: true` means its exact durable terminal
receipt was returned without a second fixture dispatch. That runtime provenance
is retained when a later central response replay sets `replayed: true`.

The dedicated `process-exit-after-complete` software-fixture case simulates a
lost response after the runtime journal has committed the terminal receipt. The
first call returns HTTP 503 `ENGRAM_EXECUTION_RECONCILIATION_REQUIRED` with
`retryable: true` and the reserved Execution ID. Retrying the identical request
and key returns HTTP 200 with `replayed: false` and `runtime_replayed: true`,
allowing Inspector to persist one tied Outcome without redispatching the fixture
work. A subsequent identical call is the central replay: it returns
`replayed: true` while retaining `runtime_replayed: true`. A reservation whose
robot-local runtime reports only pending remains reconciliation-required and is
not automatically redispatched.

The process report may state only ordered local attempts, recovery actions, and
observations. Engram validates exact target identity, slots, skills, attempts,
declared recovery, byte/event limits, and observed effects, then constructs the
checkpoint, postcondition, canonical status, and Outcome itself. The included
process adapter is still a deterministic software fixture. No real robot,
BehaviorTree.CPP runtime, ROS action server, hardware result, or production
safety claim is exercised here.

An accepted execution whose central receipt is not yet durable returns this
exact HTTP 503 recovery envelope:

```json
{
  "error": {
    "code": "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED",
    "message": "procedure execution has no central durable receipt yet",
    "retryable": true,
    "trace_id": null,
    "related_object_ids": ["<reserved Execution UUIDv7>"],
    "suggested_recovery": "Retry the identical request and idempotency key to reconcile robot-local state without duplicate dispatch."
  }
}
```

`related_object_ids` contains exactly the one reserved Execution ID. The
caller may retry the identical execute request and idempotency key, or
use that Execution ID with the lifecycle routes below. Other HTTP statuses,
error codes, or missing, multiple, and non-UUIDv7 related IDs are not this
recovery state and must not be treated as an Execution handle.

### `POST /v1/procedure-runs:reconnect`

Observes an existing reserved run without authorizing a new start:

```json
{
  "execution_id": "<reserved Execution UUIDv7>",
  "after_cursor": "0"
}
```

`after_cursor` is the caller's last observed cursor encoded as a canonical
unsigned 64-bit decimal string from `"0"` through
`"18446744073709551615"`; JSON numbers, signs, leading zeros, fractions,
whitespace, overflow, and a cursor ahead of the runtime are rejected. Unknown
fields are rejected.

### `POST /v1/procedure-runs:cancel`

Durably records one exact cancellation request, then asks the existing runtime
for a safe stop:

```json
{
  "execution_id": "<reserved Execution UUIDv7>",
  "cancel_request_id": "<caller-generated UUIDv7>",
  "reason": "operator_requested"
}
```

The reason is exact, non-empty, unpadded text with no NUL and a maximum of 256
UTF-8 bytes. The body has no cursor and rejects unknown fields. Replaying the
same cancellation ID, actor, and reason is idempotent; changing the ID or
reason for an already-recorded cancellation returns HTTP 409
`ENGRAM_IDEMPOTENCY_CONFLICT`.

Both lifecycle routes return `execution_id` plus exactly one tagged `state`.
Every cursor remains a decimal string, including values above JavaScript's
safe-integer range:

```json
{
  "execution_id": "<UUIDv7>",
  "state": {
    "kind": "RUNNING",
    "cursor": "9007199254740993",
    "progress": {
      "source": "ROBOT_LOCAL",
      "provisional": true,
      "version": "1",
      "items": [
        {
          "kind": "STEP",
          "sequence": 1,
          "slot": "inspect_item",
          "skill_id": "depth_inspect",
          "skill_version": "1",
          "attempt": 1,
          "succeeded": true,
          "observed_effects": ["identity_verified($item)"],
          "evidence_refs": ["fixture://<Execution>/<robot>/inspect_item/1"],
          "failure_code": null
        }
      ]
    }
  }
}
```

```json
{
  "execution_id": "<UUIDv7>",
  "state": {
    "kind": "CANCEL_REQUESTED",
    "cursor": "2",
    "cancel_request_id": "<UUIDv7>",
    "progress": {
      "source": "ROBOT_LOCAL",
      "provisional": true,
      "version": "1",
      "items": [
        {
          "kind": "STEP",
          "sequence": 1,
          "slot": "inspect_item",
          "skill_id": "depth_inspect",
          "skill_version": "1",
          "attempt": 1,
          "succeeded": true,
          "observed_effects": ["identity_verified($item)"],
          "evidence_refs": ["fixture://<Execution>/<robot>/inspect_item/1"],
          "failure_code": null
        }
      ]
    }
  }
}
```

```json
{
  "execution_id": "<UUIDv7>",
  "state": {
    "kind": "RECONCILIATION_REQUIRED",
    "cursor": "0",
    "cancel_request_id": "<UUIDv7>"
  }
}
```

```text
{
  execution_id: "<UUIDv7>",
  state: {
    kind: "TERMINAL",
    cursor: "<unsigned 64-bit decimal string>",
    cancel_request_id: "<UUIDv7>" | omitted,
    receipt: <the exact flat execute response>
  }
}
```

`RUNNING` and `CANCEL_REQUESTED` always carry `progress` from the paired v4
runtime. `source` is exactly `ROBOT_LOCAL`, `provisional` is exactly `true`,
and `version` is the runtime's independent progress version encoded as a
canonical unsigned 64-bit decimal string. `items` contains only the canonical
validated `ProcedureRunEvent` projection; raw adapter events never cross this
service boundary. Progress version and lifecycle cursor advance independently,
so cancellation intent may be visible while an in-flight progress item commits.
Every reconnect reads the runtime again; the service does not cache or write
active progress to PostgreSQL.

`CANCEL_REQUESTED` also always carries its exact durable `cancel_request_id`.
All three lifecycle states above are nonterminal and never contain an Outcome. Active
progress is robot-local and provisional: exposing it inserts neither a central
procedure receipt nor an Action Outcome. `RECONCILIATION_REQUIRED` deliberately
has no `progress`, because no current validated runtime projection is available;
`TERMINAL` has only its authoritative receipt. A durable cancellation request
is not acknowledgement that work stopped. Reconnect until `TERMINAL`; only its
verified report, central receipt, and persisted Outcome are authoritative. If
completion wins the race with cancellation, the terminal receipt keeps its
actual completion status and may link the cancellation request rather than
relabeling the run `CANCELLED`. `cancel_request_id` is optional on
`RECONCILIATION_REQUIRED`: when present, central cancellation intent is durable,
while runtime acknowledgement and the execution start state remain unconfirmed.

These lifecycle controls operate only on the bounded in-process simulator or
bundled out-of-process software fixture described above. They are not a public
robot protocol, physical safe-stop mechanism, hardware result, ROS action, or
production-safety claim.

### `POST /v1/procedure-runs:assess`

Appends one immutable, actor-attributed refinement against the exact projection
cursor the caller observed:

```json
{
  "assessment_id": "<caller-generated UUIDv7>",
  "execution_id": "<terminal Execution UUIDv7>",
  "based_on": {
    "revision": 0,
    "projection_hash": "<64 lowercase hexadecimal characters>"
  },
  "assessment_gate_hash": "<gate_hash from the current assessment workspace>",
  "effect_refinements": [
    {
      "sequence": 1,
      "verdict": "ACHIEVED",
      "reason_code": "LATE_EVIDENCE_SUPPORTS_EFFECT",
      "evidence_refs": ["<reference already present in revision 0>"]
    }
  ]
}
```

The route requires `X-Engram-Assessment-Capability`. The body rejects unknown
fields. `assessment_gate_hash` must be the exact current gate returned by the
capability-bound workspace; it binds the server-owned scope and Draft policy
configuration to the observed projection cursor and immutable revision-0
evidence-reference set. A new append whose gate no longer matches returns HTTP
409 `ENGRAM_ASSESSMENT_GATE_STALE`. `effect_refinements` must be non-empty, name
distinct existing one-based effect sequences, and cite distinct non-empty
evidence references already present anywhere in the immutable revision-0
projection, including its safe-stop evidence. The other exact verdict/reason
pairs are `NOT_ACHIEVED` / `LATE_EVIDENCE_CONTRADICTS_EFFECT` and `UNKNOWN` /
`LATE_EVIDENCE_INCONCLUSIVE`.

Refinement-array order and evidence-list order carry no semantic meaning for
command identity. The command hash sorts refinements by effect sequence and
evidence identifiers lexically. Stored and returned refinements are separately
canonicalized by sequence and revision-0 first-seen evidence order. Returned
evidence lists are ordered subsequences of that frozen order, which clients
validate rather than preserving caller ordering.
PostgreSQL appends acquire transaction-scoped advisory locks in fixed global-
assessment-ID then per-Execution order.

The server derives tenant, site, actor, purpose, assigned revision, recorded
time, and projector identity. Revisions are contiguous JSON safe integers from
1 through `9007199254740991`; their order, not recorded time, defines the fold.
The response contains:

```text
{
  execution_id,
  replayed,
  assessment: {
    assessment_id, execution_id, revision, based_on,
    command_hash, projection_hash,
    actor_id, projector_id, projector_version, recorded_at,
    effect_refinements, resulting_projection
  },
  access_receipt: null | {
    receipt: {
      schema_version, decision, mechanism,
      tenant_id, site_id, actor_id, purpose, operation, execution_id,
      policy_version, evaluated_at, expires_at, configuration_hash,
      authority_evaluated, assessment_gate_hash
    },
    receipt_hash
  },
  latest: {
    execution_id,
    cursor: {revision, projection_hash},
    latest_assessment,
    current_projection
  }
}
```

Every new append carries an immutable access receipt and its canonical hash.
The receipt records `ALLOWED`, `DRAFT_LOCAL_CAPABILITY_V1`, the server-owned
scope and actor, purpose, append operation, Execution, Draft policy/configuration
identity, evaluation/expiry time, `authority_evaluated: false`, and the accepted
gate hash. The stored hash and gate binding are revalidated on reads.

An identical reuse of `assessment_id` returns the exact originally stored
assessment and its original access receipt with `replayed: true`, even when a
newer revision exists. Replay still requires a currently valid Draft capability
but deliberately does not compare the submitted gate with the current head; it
is idempotent receipt recovery, not a new append decision. A legacy schema-v6
assessment replays with `access_receipt: null`. In both cases `latest` reports
the actual current head, so an old replay cannot masquerade as a latest read.
Reusing the ID for changed content returns HTTP 409
`ENGRAM_IDEMPOTENCY_CONFLICT`. A cursor race returns HTTP 409
`ENGRAM_PROJECTION_STALE` and places the current `revision:projection_hash`
cursor after the Execution ID in `error.related_object_ids`; it is not an
automatic retry signal. Read latest, review the changed state, and make an
explicit new assessment decision.

Revision 0 remains immutable. This Interface can update only the selected
effect rows' current verdict, required reason code, and evidence-reference set;
it deterministically recomputes compensation reason codes while keeping
compensation `UNKNOWN` and `action_authorized: false`. It cannot alter effect
identity/order/text/expected flags, schema, termination, terminal aggregate,
receipt, trace, Outcome/status, or the late-evidence authorization boundary.
It admits no evidence and creates no Action, Decision, Execution, Outcome,
resumption, or compensation dispatch.

### `GET /v1/procedure-runs/{execution_id}/projection`

Requires `X-Engram-Assessment-Capability` and returns the deterministic latest
projection from the selected journal Adapter:

```text
{
  execution_id,
  cursor: {revision, projection_hash},
  latest_assessment: null | <the record at the current revision>,
  current_projection
}
```

Revision 0 returns `latest_assessment: null`. Unknown and cross-scope
Executions are indistinguishable not-found results. Unavailable persistence
fails with HTTP 503; corrupt or non-contiguous stored history fails closed with
HTTP 500. This compatibility read omits history and receipt metadata; use the
workspace route when an operator needs the auditable Draft view. There is no
evidence admission, cross-journal synchronization, or compensation Authority in
this slice.

### `GET /v1/procedure-runs/{execution_id}/assessment-workspace`

Requires `X-Engram-Assessment-Capability` and returns one fixed-snapshot
operator workspace:

```text
{
  execution_id,
  terminal_receipt,
  snapshot: {cursor, current_projection},
  append_gate: {
    gate_hash, actor_id, mechanism, policy_version,
    configuration_hash, expires_at, authority_evaluated
  },
  history: {
    snapshot_cursor,
    items: [{assessment, access_receipt: null | <access record>}],
    next_page_cursor
  },
  evidence_references: [{
    reference, origins, reuse_count, latest_reuse_revision,
    catalog_status: "RECEIPT_ONLY"
  }]
}
```

History is newest first, contiguous, and limited to 25 rows per page. Pass the
opaque `next_page_cursor` back as `?page_cursor=...` to read the next older
page. The keyed cursor is bound to tenant, site, actor, purpose, Execution, the
first page's projection snapshot, and an expiry no later than 15 minutes or the
Draft capability expiry. Concurrent appends after page one are excluded from
that pagination sequence. Reload without a cursor to obtain a new current
snapshot; never edit, decode, combine, or persist a page cursor as durable
history identity.

Each history row is hash-chain validated. New rows carry their immutable Draft
access record; a null record is accepted only as legacy compatibility and means
the historical capability decision cannot be reconstructed. The evidence
catalog enumerates references already present in the immutable terminal
receipt, their `EFFECT` or `SAFE_STOP` receipt origins, and later assessment
reuse through the fixed snapshot. `RECEIPT_ONLY` means no evidence blob,
availability check, admission decision, access grant, integrity proof, or
physical-effect proof is returned.

Operationally, load the workspace, inspect its visible `NOT AUTHORITY` boundary
and current gate, make one explicit assessment decision, and submit that exact
gate. On gate/stale-cursor conflict, discard the authoring state and reload; do
not rebase or blind-retry. Only an ambiguous dispatched request may retry the
same sealed ID, gate, cursor, and content. For rollback after schema version 7
has accepted rows, disable workspace/append traffic while preserving both
assessment and access-receipt rows. Do not drop, delete, rewrite, or backfill
them; keep tolerant readers or repair through a reviewed forward migration.

### `POST /v1/action-outcomes:commit`

Commits an observed Outcome only for a still-current `USE` Decision:

```json
{
  "proposal_id": "<server proposal UUIDv7>",
  "decision_id": "<server decision UUIDv7>",
  "started_at": "2026-08-05T10:00:00.000Z",
  "ended_at": "2026-08-05T10:00:01.000Z",
  "status": "SUCCEEDED",
  "observed_effects": [
    {
      "effect_type": "handoff_completed",
      "resource_id": "01920000-0000-7000-8000-000000000601",
      "observed_value": "recipient=bob"
    }
  ]
}
```

This generic commit route rejects a proposal with a non-null
`execution_target`; targeted procedure Decisions execute only through
`POST /v1/procedure-runs:execute`.

The transaction reloads the immutable proposal/Decision inputs, reconstructs
the original pure trace, locks the current Belief projection, and calls
`engram_decision::commit` with the current internal policy, Authority state,
expiry, and latest Belief/history snapshot. Only the resulting non-cloneable
execution receipt can create the core Outcome. A non-`USE`, expired, policy-
changed, Authority-changed, or Belief-changed Decision returns HTTP 409 and no
`action_outcomes` row. Success returns:

```text
{
  execution: {
    execution_id, proposal_id, decision_id, committed_at, input_snapshot_hash
  },
  outcome: {outcome_id, status, started_at, ended_at, observed_effects}
}
```

The generic handoff path has no separate execution-receipt table. Its execution
receipt is therefore returned but not separately durable; the immutable Outcome
remains tied to its Action proposal and Decision by the existing foreign key.

The relational `evaluation_result_kind` enum has no `NOT_EVALUATED`. Required
lower-stage columns use conservative `ERROR` storage sentinels when an upper
policy denial short-circuits them; the response and deterministic replay trace
remain authoritative and preserve exact `NOT_EVALUATED`. Required prototype
risk columns use fixed `risk_budget = 0.0` and `risk_upper_bound = 1.0`, while
the validity receipt is explicitly marked `prototype_not_calibrated`; none of
these numbers participates in the Decision or claims MemTrust calibration.

Run the real PostgreSQL tracer after building the binary:

```bash
tests/ownership_projection_api.sh
```

It uses the existing migrations and proves current Bob/history Alice-to-Bob,
a later-recorded Alice Claim cannot overwrite the world-time transfer,
`beliefs_current`, `belief_history`, and both lineage tables are populated,
identical replay is `UNCHANGED`, and a material Bob reprojection is
`PROJECTED` without changing `belief_id`.

Run the connected action tracer:

```bash
tests/action_loop_api.sh
```

It projects Alice→Bob through the real ownership endpoint, persists and commits
Bob `USE` to one `SUCCEEDED` Outcome, rejects Alice mismatch execution, proves
protected policy-deny dominance, exercises disputed `INSPECT|ASK|ABSTAIN`, and
reprojects changed Bob lineage before proving stale commit rejection with no
additional Outcome row.

Errors use the prototype shape:

```json
{
  "error": {
    "code": "ENGRAM_INVALID_ARGUMENT",
    "message": "human-safe message",
    "retryable": false,
    "trace_id": null,
    "related_object_ids": [],
    "suggested_recovery": "Correct the request and retry."
  }
}
```

## Deferred production boundary

The public-test key and one static registry entry are fixtures, not device
identity or a production schema service. Batch/gRPC append, tenant/site caller
authentication/authorization, key rotation and revocation, dynamic schema
registration, pagination snapshots, production durable/remote event-to-MCAP
locator resolution,
connection pooling/timeouts, validator-result tables, evidence-dependency
roots, recorded-as-of projection, transactional outbox, calibrated
adjudication/MemTrust, Cedar bundles, materialized Authority grants/epochs,
durable generic handoff execution receipts, outcome event/outbox re-entry,
idempotent generic commit, assessment-history retention/export, evidence
admission and read authorization, accepted assessment-Authority policy,
edge-journal upgrade/recovery,
cross-journal synchronization, normalized database errors, TLS, observability,
concurrency/fault/scale/security suites, root gates, hosted CI, and static UI
hosting remain follow-up work. Compensation need, current assurance, evidence
attachment, and any compensating or resumed Execution require separate accepted
contracts; the present assessment Interface refines effect rows only.

## Import-scoped native identity explanations

The archived draft identity explanation contract and its response limits are
available in the `pre-god-mode-archive` tag under
`specs/homewalk-demo/v1/native-identity-explanation.md`.

Native identity startup also requires the separately pinned
`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE` /
`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256` descriptor, alongside the
pre-issued native MemoryRead subject/secret. It installs a keyless reader and
existing-only catalog; it does not change the receiving JSON or grant write
authority. The linked contract lists exact fields and limits. Focused results
through receipt24 are recorded in the task report; final gates remain pending.


## Retained measurement explanations

`GET /v1/homewalk/imports/{import_id}/measurements` exposes source times, optional
uncertainty, exact source selectors and signed/installed artifact references via
the current MemoryRead owner. The Entities page offers a separately cancellable
measurement read. Missing uncertainty remains unavailable; the response never
claims canonical observations. Install both
`ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_FILE` and
`ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_SHA256` alongside the existing native
reader opt-ins. Partial settings refuse startup. The archived contract, descriptor, limits
and rollback procedure are available in the `pre-god-mode-archive` tag under
`specs/homewalk-demo/v1/native-measurement-explanation.md`.
