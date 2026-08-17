# Draft Edge-Hub synchronization contract

> **Status: `DRAFT_NOT_RELEASED`.** This page describes the unaccepted M3-001
> candidate. The governing proposal is
> [`EMP-RFC 0000: Resumable Edge-Hub synchronization semantics`](../rfcs/proposed-m3-001-sync-protocol.md).
> It is not a released EMP contract and does not enable production sync.

While the RFC remains Draft, it is the single source for proposed semantics;
this page is its implementer-facing projection. A contradiction is resolved in
the RFC and both files are updated in the same change rather than allowing two
contracts to diverge.

## Contract boundary

`engram.v1.EngramMemoryService.Synchronize` is one long-lived bidirectional gRPC
stream. One stream is bound to one authenticated tenant, site, robot, and robot
boot. Transport identity and server-owned Scope are authoritative;
`SyncHello.robot_manifest` and `robot_boot_id` are checked assertions, not
authentication.

The current Protobuf messages are bootstrap Draft allocations. Their field
numbers, enum numbers, and oneof tags must be preserved, but an allocated field
does not by itself settle the semantics below. M3-006 still owns production
mTLS/workload identity, and M12-001 owns stable EMP negotiation and release.
The local candidate's authenticated wrapper still enforces certificate-backed
mTLS at stream admission; that live check does not close M3-006's production
identity and key-lifecycle acceptance.

## Stream state and direction

The candidate state sequence is:

```text
AWAITING_HELLO -> NEGOTIATED -> DRAINING -> CLOSED
       |              |             |
       +--------------+-------------+-> TERMINAL_ERROR
```

- In `AWAITING_HELLO`, the Edge sends exactly one `HELLO`. The Hub answers only
  with `HELLO_ACK` or terminal `ERROR`. No application effect is permitted.
- In `NEGOTIATED`, only messages authorized by the selected exact Draft version
  are accepted.
- `GOODBYE` enters `DRAINING`; no new work begins.
- A reconnect always starts a new handshake. There is no mid-stream
  renegotiation.
- Production negotiation needs a Hub session ID and ordered session epoch. A
  concurrent stream for the same Scope is atomically rejected or supersedes the
  older epoch; a superseded stream cannot create new effects.
  `SyncHelloAck.session` now carries the candidate `SyncSession`, but the
  arbitration authority and persistence checks remain unaccepted. The Hub
  persists the exact selected version with the session identity; it cannot be
  changed or inferred from the inspectable session fields.

The initial `HELLO` has an empty envelope session ID. `HELLO_ACK` replies to its
message ID, and the acknowledgement envelope session ID equals the nested new
session ID. A pre-negotiation terminal error has no session. Every later message
must carry exactly the active session ID.

| Edge to Hub | Hub to Edge |
|---|---|
| `HELLO` | `HELLO_ACK` |
| `EVENT_BATCH` | `EVENT_ACK` |
| `EVIDENCE_MANIFEST`, `EVIDENCE_UPLOAD_COMPLETE` | `EVIDENCE_MANIFEST_ACK`, `EVIDENCE_UPLOAD_TICKET`, `EVIDENCE_DURABILITY_ACK` |
| `SNAPSHOT_REQUEST` | `SNAPSHOT_CHUNK` |
| `ARTIFACT_PACKAGE_ACK`, `BACKPRESSURE_ACK`, `HEARTBEAT` | `POLICY_UPDATE`, `MODEL_UPDATE`, `RISK_PROFILE_UPDATE`, `SCHEMA_UPDATE` |
| `ERROR`, `GOODBYE` | `TOMBSTONE`, `HEARTBEAT`, `BACKPRESSURE`, `ERROR`, `GOODBYE` |

An unsupported direction is a protocol error. Hub requests for Edge-originated
snapshots are not part of this candidate.

## Version handshake

The Edge offers 1–32 unique `ProtocolVersion` values. Although the wire field
can carry any string, candidate validation admits `canonical_semver` only as a
canonical strict SemVer string of 1–128 ASCII octets with no build metadata.
Each numeric core component is bounded to an unsigned 64-bit integer so every
implementation orders the same admitted set.
The Hub forms the exact string intersection within its
configured compatible major, selects the highest SemVer precedence, and returns
it as `selected_version`. The current configured value is `1.0.0-draft.2`, with
`1.0.0-draft.1` retained as the legacy heartbeat/Goodbye shape; both remain
`DRAFT_NOT_RELEASED`. Runtime observations are emitted, required, and persisted
only when the exact selected version is `1.0.0-draft.2`. Under selected
`1.0.0-draft.1`, the Edge emits the legacy additive-default bodies and the Hub
accepts them without creating runtime-observation rows. Same-major compatibility
never enables this feature. Deprecated top-level string version fields are not
candidate negotiation authority. The Edge accepts a returned `selected_version`
only when it is both in the exact offer sent on that Hello and in the current
local build's supported-version set; a peer cannot use an arbitrary same-major
value to disable feature validation.

The repository's same-major compatibility check is only a preflight. It does
not prove that a peer implements this stream contract. No exact intersection,
including an incompatible-major-only offer, returns terminal
`ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH` before any application effect.
Empty, duplicate, malformed, non-canonical, non-ASCII, oversized, or
build-metadata-bearing offers fail terminally with
`ENGRAM_ERROR_CODE_INVALID_ARGUMENT`. The Hub never selects a value outside the
exact mutual set.

### HTTP compatibility boundary for runtime observations

The existing `/v1/sync` response and its OpenAPI/browser contract remain
preserved for existing callers. Runtime-observation connectivity, queue, disk,
degraded, and artifact facts belong on an additive `/v2/sync` Draft surface;
they must not be added as required fields to v1 or change the meaning of an
existing v1 field. The additive v2 route, schema, and browser consumer implement
that boundary without claiming a released EMP compatibility guarantee.

## Artifact-version handshake profile

`SyncHello.local_artifact_versions` and
`SyncHelloAck.site_artifact_versions` use a bounded comparison profile. A
collection contains at most 256 entries. Each `name` and `version` is 1–256
bytes of visible ASCII (`0x21`–`0x7e`), each `content_hash` is exactly 32 bytes,
and names are unique within the collection. Input order is not authoritative;
validated in-process values are canonicalized by ascending artifact name. An
empty collection is valid.

The Edge inventory is an unauthenticated assertion only. It cannot select or
suppress a Hub result. Every successful `HELLO_ACK` contains the Hub's complete
configured current site snapshot, including entries that match the Edge
assertion; it is not a server-computed diff. The Edge treats the validated
snapshot as comparison-only update hints. Neither field proves installed
state, authorizes package download or signature acceptance, or permits staging
or activation of a policy, model, risk profile, or schema.

Hints are opportunistic handshake output only. The candidate sends no idle
push or artifact poll, and the daemon retains its existing no-local-work gate:
it does not open a stream solely to refresh hints. A site snapshot change after
the latest successful handshake becomes visible only on a later handshake
triggered by unrelated Event/Evidence work or reconnect. The daemon retains
the latest validated snapshot only in process; `/health` publishes only its
observed flag, generation, and entry count, never artifact names, versions, or
hashes. This observation is not readiness, degraded-mode, persistence, or
activation authority.

This sync profile is intentionally separate from the Draft
`RobotManifest.software_versions` validator. Their current token rules are not
interchangeable, and converging them requires an explicit accepted contract
rather than validator reuse by implication.

Rust compatibility within this unreleased Draft is explicit:
`build_hello` retains its pre-M3-004 five-argument wrapper, while
`build_hello_with_artifact_versions` is the assertion-aware builder.
`LocalSyncRunSummary` now contains a `Vec<ArtifactVersion>` and therefore no
longer implements `Copy`; this is a source compatibility break for exhaustive
struct literals/patterns and `Copy` bounds. No released EMP API is changed.

## Event lane

### Exact-wire batch

The Event lane carries the exact ordered serialized bytes of each
`EventEnvelope`. Typed decode/re-encode is not lossless forwarding and cannot
replace the original signed bytes. `SyncEventBatch.event_wires` carries the
candidate input, `events` is deprecated, `uncompressed_event_bytes` declares
the bounded aggregate, and `prior_cursor` binds the resume attempt.

Only `COMPRESSION_NONE` is supported. Gzip and Zstandard stay allocated but are
rejected until negotiated compressed/decompressed limits exist.

Candidate limits are:

| Limit | Value |
|---|---:|
| Event count | 1–64 |
| Exact bytes per Event | at most 1,048,576 octets |
| Aggregate exact Event bytes | at most 4,194,304 octets |

The ordered batch hash is:

```text
SHA-256(
  "engram.append-events.batch-hash/draft-v1\0"
  || event_count_u64_be
  || repeated(event_length_u64_be || exact_event_wire)
)
```

Reusing a batch ID with a different ordered body is a terminal idempotency
conflict. A whole-batch failure produces no receipt and advances no cursor.

### Ordered partial results

`SyncEventAck.sync_results` contains one `SyncEventResult` for every input in
input order, plus the exact batch ID/hash and `committed_cursor`. Each result
states its zero-based input index, safely decoded Event ID, SHA-256 of the exact
Event wire, status/reason/error, and item receipt. Missing, extra, duplicate,
reordered, or mismatched indices, IDs, hashes, or receipts invalidate the
acknowledgement. The legacy `results` field is deprecated and is not candidate
cursor evidence.

| Existing status | Candidate handling |
|---|---|
| `ACCEPTED` | Advances a contiguous prefix only with an item-bound `HUB_DURABLE` receipt. |
| `DUPLICATE` | Advances only when the Hub proves the same Scope, sequence, identity, and exact wire are already durable. |
| `RETRYABLE_ERROR` | Never advances; retry the exact bytes. |
| `REJECTED` | Does not advance until an accepted durable skip/correction authority exists. |
| `QUARANTINED` | Is not canonical acceptance and does not advance in this Draft. |

After a partial result, the Edge atomically records valid receipts and the new
cursor, then retries unresolved exact bytes under a new batch ID/hash. It never
mutates an Event or sequence to bypass a gap.

Example: `ACCEPTED`, `RETRYABLE_ERROR`, `ACCEPTED` for sequences 0, 1, and 2
produces watermark 2 but a logical next required sequence of 1. Once exact
sequence 1 becomes durable, the already retained sequence-2 result binding
allows the checkpoint to move to 3.

## Receipts, watermarks, and cursors

These terms are not interchangeable:

- `LOCALLY_DURABLE`: exact local commit only.
- `HUB_DURABLE`: an exact Hub item and its production receipt were committed
  atomically, or the Hub proved an exact duplicate.
- `DurableWatermark`: greatest durable source sequence; lower gaps may remain.
- `ContiguousCheckpoint`: all lower sequences are resolved under accepted
  cursor-advancing rules.
- `SyncCursor`: opaque Hub token for one scoped `ContiguousCheckpoint`.
- `CONTIGUOUSLY_ACKNOWLEDGED`: the Edge atomically stored applicable item
  receipts and the cursor.
- `RECLAIMABLE`: Hub durability plus a separate current retention permission.

The candidate `HubDurabilityReceipt` binds receipt and operation IDs, object
digest, durable-object IDs, session ID, Hub persistence time, explicit
authority, and signature. For an Event item, operation ID equals batch ID,
object digest equals its exact-wire SHA-256, and durable-object IDs contains
exactly its Event ID.

The proposed strict profile rejects unknown/duplicate/non-canonical receipt
wire, encodes known fields 1–7 in ascending order with `signature` omitted, and
uses pure RFC 8032 Ed25519 over:

```text
"ENGRAM\0SYNC_HUB_RECEIPT\0DRAFT1\0"
|| receipt_wire_length_u64_be
|| canonical_receipt_fields_1_through_7
```

`Signature.algorithm` is exactly `Ed25519`, and `signed_at` equals
`persisted_at`. M3-006 must map `key_id` to authenticated Hub workload authority
and accepted key lifecycle. Until this profile and mapping are accepted and
implemented, `AUTHENTICATED_HUB` remains
`PRODUCTION_AUTHORITY_UNAVAILABLE`. A local receipt is never promoted or used
to advance a production cursor.

`SyncCursor` carries an opaque token, optional
`durably_resolved_through_source_sequence`, inspectable Scope bindings, and the
checkpoint receipt ID. Only the validated opaque token is resume authority;
the inspectable values are fail-closed cross-checks. Absent sequence means none
is contiguously durable, while present zero acknowledges sequence zero. A
watermark is diagnostic only; it never authorizes resume, compaction, or
deletion.

Deprecated scalar sequence fields cannot distinguish absent from valid zero
and are not cursor evidence. Heartbeat scalar sequences are diagnostic
watermarks only. The candidate cursor fields still require accepted token,
receipt, Scope, and lifecycle validation before production use.

## Reconnect cases

| Case | Required behavior |
|---|---|
| Disconnect before ack | Present the last persisted cursor and resend identical unresolved bytes. |
| Ack received, local cursor transaction uncertain | Present the older cursor and resend; Hub returns exact-duplicate receipts for durable items. |
| Partial batch | Persist valid receipts, advance only the contiguous prefix, retry unresolved items in a new batch. |
| Missing lower sequence | Return `ENGRAM_ERROR_CODE_SEQUENCE_GAP`; do not advance beyond it. |
| Same identity or sequence, different wire | Terminal integrity/idempotency conflict; never `DUPLICATE`. |
| Invalid or wrong-Scope cursor | Fail closed; never silently reset to zero. |
| Clean stream close | Not a durability receipt; reconnect if unresolved local work remains. |

Ordering across multiple historical boot backlogs and the audited cursor-reset
procedure remain unresolved human decisions.

## Runtime observations and lifecycle

The M3-011D Draft adds a bounded `EdgeRuntimeObservation` to an Edge-originated
`SyncHeartbeat`. It reports source facts for the Event outbox, optional
Evidence queue, available bytes on the filesystem containing the Edge ledger,
the accepted M3-010 degraded-mode snapshot, and the canonical local artifact
assertions already offered during `HELLO`. Event usage is scoped to the exact
tenant/site/robot/boot and bounded before any Event body materialization; an
over-limit or unavailable observer is explicitly `UNKNOWN`. Queue counts and
bytes and available disk bytes are observations only; the Hub does not apply a
pressure threshold or manufacture a health classification. A subsystem outside
the local configuration is `NOT_REPORTED`. Both differ from a reported zero.
The Edge reads at most the 16,385-row sentinel and reports `UNKNOWN` above the
exact 16,384-item observation ceiling.

The Inspector projection preflights at most 16,384 retained runtime rows and
an aggregate 16 MiB of canonical body bytes before materializing any body.
Exceeding either ceiling fails the complete response; it never publishes a
partial fleet projection.

The first accepted heartbeat in a negotiated local sync session uses producer
revision `1`. Every subsequent new fact must use exactly the previous maximum
revision plus one, with checked arithmetic before persistence; the explicit
clean `SyncGoodbye` therefore follows the last accepted fact. Exact scoped
message-identity/digest replay is resolved before new-fact revision checks, and
an exact replay returns the retained fact without advancing the maximum.
Revision reuse, gaps, decreases, overflow, changed content under an existing
identity, observations after Goodbye, and a superseded lease fail closed. An
abrupt connection loss appends no Goodbye.

Runtime diagnostic text, including `SyncGoodbye.safe_reason` and degraded
guidance/recovery text, is printable ASCII only: every byte is in `0x20..0x7e`
and the UTF-8 byte length is at most 1,024. Invalid text is rejected before it
can be persisted or projected. This bound does not turn transport loss into a
synthetic lifecycle fact.

Lifecycle words in the Inspector have deliberately narrow evidence bases:

- `ONLINE` means the exact active session has a persisted accepted heartbeat,
  displayed with both its source observation time and Hub record time. It does
  not claim the robot is reachable now.
- `OFFLINE` means the exact active session has a persisted explicit clean
  Goodbye. The preceding heartbeat may explain its last reported runtime
  snapshot, but does not change the close fact.
- `UNKNOWN` covers no active-session observation, abrupt loss, an ambiguous
  multi-boot robot, and invalid or conflicting retained state. Elapsed time,
  head-update time, and source timestamps never synthesize `OFFLINE`. A malformed
  retained row quarantines only its exact visible boot as `UNKNOWN`; valid boots
  in the same bounded fleet response remain available.

Plaintext observations retain `LOCAL_DEVELOPMENT_ONLY`. A live stream accepted
by the workload-authentication wrapper stores `transport_profile=WORKLOAD_MTLS`.
The M3-011D Inspector/API renders that stored fact as
`profile: WORKLOAD_MTLS` with
`authentication: HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED`.
`HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED` means that the Hub recorded the observation after
live stream admission; it is not independent cryptographic attestation of the
canonical observation against the SQL-capable application role. RLS, the
scoped writer, immutable triggers, and the operation digest provide database
consistency, not signer-origin proof. This transport provenance is not command
Authority. Artifact entries remain `DECLARED_ASSERTION`; they do not prove
installed, verified, staged, or activated state. Retry and Pause remain outside
this read contract and require a separately authorized, append-only, audited
command path.

Three provenance designs were compared for this read slice: session binding to
the authenticated Scope/lease/revision/digest (necessary for admission and
replay, but insufficient as durable cryptographic proof); independent signing
and verification of each canonical observation (complete, but blocked until
accepted M3-006/M0-011 key issuance, rotation, revocation, and verification
lifecycle); and the truthful Hub-recorded profile selected here. The exact
future trigger for independent attestation is an accepted downstream contract
that consumes a retained observation outside the live stream as cryptographic
evidence, especially to authorize a protected action or cross-node replay. It
must add signer/key identity, a signature over the canonical digest, and a
verification receipt/status; existing rows must not be retroactively upgraded.

The Draft API value change is limited to the rendered authentication label:
`WORKLOAD_MTLS_AUTHENTICATED` is replaced by
`HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED`; the stored database value and
`profile: WORKLOAD_MTLS` remain unchanged, as does the plaintext pair. Because this
surface is `DRAFT_NOT_RELEASED`, callers matching the old literal must update,
but no released EMP or Protobuf compatibility promise changes. Certificate
denial creates no observation, rotation creates a separately admitted session,
transport loss creates no synthetic row, and a valid SQL replay or insert still
does not become an attestation. Before publication the candidate may be
reverted as one slice; after publication retain migration `0025` and its rows,
remove only transport/reader/UI projection if needed, and never rewrite or
reinterpret retained provenance.

Runtime history is writer-bounded per exact robot boot and visible purpose at
16,384 observations and 16 MiB of canonical bodies across sessions. The Hub
checks that budget under the Scope advisory lock before a new insert, while
preserving exact replay at the boundary; the database trigger applies the same
rule to direct application-role writes. Exhaustion is terminal, non-retryable
`SYNC_BACKPRESSURE` for that boot. The preserved `/v1/sync` preflight does not
count this additive runtime domain; `/v2/sync` reads only the bounded active
session. A new boot may resume observation capture without deleting or
reinterpreting prior rows.
Runtime observations require one concrete purpose. Wildcard-purpose Sync
sessions negotiate the highest exact mutually supported version that does not
enable runtime observations—currently Draft `.1`—so the unchanged Event and
Evidence lanes remain usable. Hub runtime capture and direct application-role
runtime inserts both fail closed. The database trigger also requires the
referenced session to have the same concrete purpose as the runtime row; a
concrete row cannot be attached to a wildcard or different-purpose session.
This keeps the per-visible-purpose writer bound exact without an unbounded
cross-purpose scan.

## Evidence boundary

`EvidenceManifest.descriptors` advertises descriptor-only metadata; the legacy
full-object field is deprecated. `EvidenceManifestAck` returns per-item
`UPLOAD_REQUIRED`, `ALREADY_DURABLE`, `REJECTED`, or `RETRYABLE_ERROR` results.
`ALREADY_DURABLE` requires a valid Hub receipt. `EVIDENCE_UPLOAD_TICKET` grants
a bounded transfer capability. `UPLOAD_ATTEMPTED`, `UPLOAD_COMPLETED`, Evidence
admission, `HUB_DURABLE`, and `RECLAIMABLE` are separate facts.

A production ticket needs authenticated Scope, ticket ID, Evidence ID, expected
hash/size, method, endpoint/issuer/audience, issue/expiry time, maximum bytes,
header allowlist, redirect/TLS policy, and replay rules. The candidate binds
ticket/Evidence IDs, hash/size, method, URI, issue/expiry, byte ceiling, and
required headers. `EvidenceUploadComplete` reports transfer only;
`EvidenceDurabilityAck` separately binds Evidence identity/hash/durable bytes to
a Hub receipt. Ticket URIs, headers, and tokens are never logged or followed
outside approved policy.

Endpoint issuer/audience, redirect/TLS, header allowlist, digest, signature, and
replay validation remain unaccepted. Production ticket issuance and upload
therefore fail closed until M1-005 accepts Evidence admission, locator, privacy,
consent, and retention semantics and M3-006 supplies workload identity. Upload
completion alone never permits local reclamation.

## Snapshots, packages, and tombstones

Snapshot request/chunk messages transport bytes only. They do not prove
integrity, projection Scope, completeness, freshness, or atomic activation.
M2-006 and later projection work own those semantics.

Policy, model, risk-profile, and schema messages are offers, not activation
commands. Candidate offers carry package ID, content hash, byte size, expiry,
dependencies, URI, and signature; `ArtifactPackageAck` reports the package
status and current/previous versions:

```text
OFFERED -> DOWNLOADED -> VERIFIED -> STAGED -> ACTIVATED
                               \-> REJECTED       \-> ROLLED_BACK
```

`apply_immediately` is deprecated and cannot bypass signature, dependency and
compatibility checks, staging, canary/shadow evaluation, last-known-good
rollback, or human approval. Package signature/digest/expiry/dependency and
state-transition validation remain unaccepted. M7-009 owns policy rollout,
M8-011 model packaging/rollback, M4-005 prompt/schema registration, and M3-005
sync-client application.

A tombstone transports an already authorized deletion fact. It does not create
retention/deletion authority or prove propagation completion. M13-003 owns
retention, redaction, deletion, and completion semantics.

## Backpressure

Only the authenticated Hub may issue a directive. `SyncBackpressure` carries
directive ID, ordered revision, lane, expiry, superseded ID, retry delay, Event
count/byte and Evidence-byte limits, and a bounded safe reason. The envelope
session binds Scope and issuer. `retry_after_ms` is a delay, not a TTL;
`expires_at` is the lifetime.

`SyncBackpressureAck` records `APPLIED`, `REJECTED`, `SUPERSEDED`, or `EXPIRED`
for the exact ID/revision. Expiry restores negotiated defaults unless a newer
valid revision applies. Replayed or reordered directives do not restore older
state. Issuer-time, revision persistence, composition, and acknowledgement
validation remain unaccepted.

- Reducing an Event-count batch stays from 1 through one less than the
  negotiated maximum.
- Pausing Evidence never pauses committed Event metadata.
- Metadata-only transfer does not claim payload completion.
- Retain-local does not claim Hub durability.
- Drop-policy-permitted requires the latest accepted retention authority at
  deletion time.

No directive can silently drop Event metadata, weaken safety or authorization,
or make an item reclaimable.

### Local-development semantic candidate

The M3-004C candidate is an opt-in, in-memory subset of this Draft surface. It
is enabled only inside `AuthenticatedSyncHandler` after workload mTLS
authorization succeeds. The shipped local Hub refuses a backpressure
configuration unless its complete workload-mTLS group is also present; the
plaintext branch cannot attach the profile. The Edge rejects a directive unless
its client connection was configured for workload mTLS.

The bounded Hub issues at most one revision in a session, on the first accepted
Event batch or Heartbeat. It sends an independently initiated
`SyncBackpressure` with an empty `in_reply_to_message_id` before the ordinary
Event acknowledgement. It never waits for `SyncBackpressureAck` before sending
that ordinary acknowledgement; this preserves progress with the transport's
capacity-one response channel. The Edge routes and acknowledges intervening
directives while continuing to wait for the exact ordinary response.

This candidate supports only:

- `REDUCE_BATCH_SIZE` on `EVENTS`, count only, from 1 through one less than the
  negotiated maximum. The current in-flight batch is unchanged; subsequent
  staging reads the effective count again.
- `PAUSE_EVIDENCE_UPLOAD` on `EVIDENCE`. It delays selection of a new Evidence
  item only when the Evidence lane was negotiated and local upload was
  configured, while the Event loop continues to poll and drain metadata. It
  does not interrupt an in-flight HTTP upload or change a durability milestone.

Directive IDs are UUIDv7, revision is nonzero and monotonic, the first
supersedes field is empty, and a later revision must name the current ID. Safe
reason is 1–1024 bytes without NUL or line breaks. `retry_after_ms` must be zero
because retry scheduling is not implemented. A valid expiry may already have
elapsed or be no more than ten minutes in the future; expiry restores negotiated
defaults. The Edge caches every admitted outcome, including `SUPERSEDED` and
`REJECTED`, separately from the active/head ordering state. Exact replay of any
cached directive returns the original Ack identity and status without changing
state, including after later revisions. The session admits at most 64 unique
outcomes and fails closed before one could be evicted. A lower revision is
acknowledged `SUPERSEDED`, a higher revision naming the wrong predecessor is
`REJECTED` without state change, and same-revision changed body or envelope
identity fails closed. `METADATA_ONLY`, `RETAIN_SELECTED_LOCALLY`, and
`DROP_POLICY_PERMITTED_PAYLOADS` are acknowledged `REJECTED` and have no local
effect even when already expired. In particular, this candidate has no deletion
or reclaim authority. The Edge selects `APPLIED` versus `EXPIRED` against its
receipt time. Because the Ack has no authenticated Edge receipt timestamp, the
Hub accepts either status with no error and does not reinterpret it against the
Hub's later receive clock.

The Hub validates acknowledgement session, operation digest, directive
ID/revision, trace, and reply binding. `APPLIED` and `EXPIRED` carry no error;
`REJECTED` requires a bounded non-retryable `SYNC_BACKPRESSURE` error. The
single-revision Hub rejects `SUPERSEDED` because it cannot have issued the
newer directive that would make that status truthful. A reconnect constructs a
new controller at negotiated defaults; the Hub must reissue policy in the new
session.

This is not arbitrary idle push, persisted revision state, dynamic Event-byte
control, directive composition, mid-upload cancellation, production policy, or
an accepted RFC. Without an Event or Heartbeat, the current transport has no
safe delivery opportunity for an Evidence-only pause.

### Audited operator Pause stream candidate

M3-011H adds a separate durable operator path without changing the process-
local M3-004C profile. The exact unreleased `1.0.0-draft.2` version is the only
current operator-Pause capability. It is checked by its own feature predicate;
same-major compatibility and the runtime-observation predicate are not Pause
authority. Workload mTLS, exact non-wildcard purpose, and a configured Evidence
lane are also mandatory. On `1.0.0-draft.1`, the Hub emits no operator
directive and leaves the audited request pending toward expiry.

The Hub polls on an accepted Heartbeat or Event batch. It commits a revision-1
`DISPATCHED` outcome, obtains directive fields only from a second exact writer
call in a new transaction, then emits `PAUSE_EVIDENCE_UPLOAD` before the
ordinary Event acknowledgement when both are present. The directive carries
the stored command trace, reason, whole-millisecond expiry, current session,
and UUIDv7 directive identity. Pending, expired, session-limited, terminal, or
unsupported requests expose no wire identity. Events continue, only selection
of new Evidence waits, and an in-flight upload is never cancelled.

The existing Edge controller validates and applies the directive, then returns
its exact Ack. After envelope/state validation, the Hub commits the Ack message
ID, operation digest, status, session, directive ID, and revision through the
narrow database writer before caching it in memory. This revision-1 Hub still
rejects `SUPERSEDED` as untruthful for its own emitted command, although the
database enum retains that future-compatible status. A reconnect cannot
redispatch the old session-bound directive because committed dispatch history
is not pending work.

## Errors and authority gaps

Version mismatch, identity/Scope mismatch, forbidden direction, message or
batch identity conflict, and integrity conflict are terminal. Backpressure,
temporary storage unavailability, and a recoverable sequence gap are retryable
without cursor advancement. `stream_terminal`, the error code, and transport
closure must agree. A gRPC success or close is never an item receipt.

Every consequential message carries bounded trace identity. Message IDs are
unique per authenticated direction and deduplication window. An exact retry
reuses the same ID and body and receives the prior semantic outcome; the same
ID with a different body is terminal. `in_reply_to_message_id` binds replies,
`session_id` binds negotiated traffic, and `operation_digest` is intended to
bind the exact body before typed decode:

```text
SHA-256(
  "ENGRAM\0SYNC_OPERATION\0DRAFT1\0"
  || body_field_tag_u32_be
  || body_wire_length_u64_be
  || exact_nested_body_wire
)
```

The tag is `(oneof_field_number << 3) | 2`; the raw nested-message wire excludes
the outer key/length and all other envelope fields. Missing/multiple bodies,
duplicate singular envelope fields, malformed lengths, or a non-32-byte digest
fail before application. Same ID/different digest is terminal
`ENGRAM_ERROR_CODE_HASH_MISMATCH`; same ID/same digest replays the prior
semantic result. The public ID format, authenticated journal, and retention
window remain unresolved, so these fields alone are not production authority.

The candidate has these explicit status labels:

- `DRAFT_NOT_RELEASED`
- `LOCAL_DEVELOPMENT_ONLY`
- `PRODUCTION_AUTHORITY_UNAVAILABLE`
- `RFC_REQUIRED`
- `HUMAN_APPROVAL_REQUIRED`
- `FORMAL_DEPENDENCY_BLOCKED`

The additive Proto and generated bindings are candidate machine shapes recorded
in current append-only Draft baseline 7
(`proto/compatibility/draft-baselines/0007-sync-runtime-observation.binpb`,
manifest sequence 7). Historical baseline 0004 remains preserved candidate
evidence; neither baseline accepts the runtime semantics.
Production sync remains unavailable until the RFC is accepted, M1-006/M2-006
dependencies close, Hub receipt persistence exists, security/authority gaps
close, and conformance plus compatibility evidence passes. Protocol v1
publication, retention/consent changes, policy/risk activation, and model
production promotion retain their human approval gates.

## Candidate conformance cases

`tests/fixtures/sync/` currently provides manifest-bound, language-neutral Draft
scenarios for version selection, cursor zero presence, partial Event retry,
operation replay/conflict, Evidence milestones, package staging, and
backpressure revision. They do not run an Edge/Hub, verify receipt signatures,
validate the raw-`SyncMessage` operation-digest preimage, or establish production
authority.

The complete conformance suite must cover:

- state/message direction and handshake ordering;
- exact version intersection and incompatible-major terminal failure;
- exact-wire hash/order/count/byte limits and NONE-only compression;
- ordered partial results and every status/retry rule;
- sequence zero, unavailable cursor, watermark gaps, and contiguous advancement;
- item receipt atomicity and local-receipt non-promotion;
- every reconnect row above;
- expired/replayed/wrong-Scope tickets and backpressure directives;
- package download without activation; and
- bounded, redacted diagnostics with trace continuity.

The listed fixture cases and generated-Python shape checks are implemented and
locally exercised by this candidate. The remaining matrix cases, receipt and
cursor cryptographic validators, running Edge/Hub, 72-hour offline run,
production identity, chaos durability, performance, and stable compatibility
have not been implemented or observed.
