# EMP-RFC 0000: Resumable Edge-Hub synchronization semantics

- **Status:** Draft
- **Authors:** Rohan Parmar (proposal owner)
- **Created:** 2026-08-14
- **Discussion:** [Pull request #66](https://github.com/rohanparmar/engram/pull/66)
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the first complete semantic contract for the unreleased
`engram.v1.EngramMemoryService.Synchronize` bidirectional stream. It defines:

- one authenticated Edge boot/session per stream;
- an explicit handshake and stream state machine;
- exact-version selection from an exact Edge/Hub intersection;
- exact-wire, uncompressed Event batches with ordered partial results;
- a distinction between a gap-bearing durable watermark and an opaque,
  contiguous resume cursor;
- item-bound Hub durability receipts and effect-safe retry behavior;
- reconnect, sequence-gap, terminal-error, and graceful-close behavior;
- capability, authority, lifetime, and acknowledgement requirements for
  Evidence tickets and backpressure directives; and
- transport-only handling for snapshots and versioned artifact packages; and
- a bounded M3-011D runtime-observation fact path with explicit lifecycle,
  provenance, read-bound, liveness, and Authority limits.

The current Protobuf package, service, method, fields, enum values, and oneof
arms remain allocated by the append-only Draft compatibility baseline. This
proposal does not publish EMP v1, accept those allocations' unresolved
semantics, enable production synchronization, authorize Evidence retention or
deletion, activate a policy, risk profile, model, schema, or snapshot, or turn a
local-development receipt into Hub authority.

This document and [`docs/protocol/sync.md`](../protocol/sync.md) are
`DRAFT_NOT_RELEASED`. Until a non-conflicted maintainer accepts this RFC, they
are implementation-review material rather than accepted EMP semantics. Formal
M3-001 completion also remains blocked while M1-006 and M2-006 are `TODO`.

## Motivation

The product specification locks the broad shape of synchronization:
bidirectional gRPC streaming, resumable batches, at-least-once delivery,
idempotent effects, Hub persistence before durable acknowledgement, priority
classes, backpressure, artifact downloads, tombstones, and boot/sequence
tracking. `FR-SYN-001` requires queued Events and Evidence to resume after a
disconnect; `NFR-CMP-001` requires compatible public minor releases and safe
failure for incompatible majors.

The additive candidate in `proto/engram/v1/sync.proto` now allocates canonical
version strings, presence-aware opaque cursors, sessions, exact Event wires, Hub
receipts, Evidence acknowledgements, package acknowledgements, backpressure
identity/lifetime/acknowledgement, and envelope reply/digest fields. Those
machine shapes expose the missing seam, but their validation, authority, state
machine, retry rules, and activation effects remain proposed here rather than
accepted protocol semantics. Deprecated scalar cursors and typed Event fields
remain allocated for compatibility and are not production evidence.

Without one reviewed contract, independently correct implementations could
acknowledge different facts, skip a source gap, activate an unapproved package,
or reclaim local Evidence after a transport success rather than a durable Hub
fact. Those are public semantic and safety choices, so governance requires an
RFC.

### Existing authority and source gaps

The following constraints already outrank this proposal:

- Event delivery is at least once and application effects are idempotent.
- An Edge commits an Event locally before acknowledging its source adapter.
- A Hub persists an Event before acknowledging Hub durability.
- Source sequence is scoped to robot identity and robot boot identity; zero is
  valid.
- Committed Event metadata is never silently dropped.
- Conflicts remain separate facts; synchronization never applies
  last-write-wins to physical truth.
- Non-development transport uses mTLS, and tenant/site/robot scope is enforced.
- Existing Protobuf field numbers, enum numbers, and oneof tags cannot be
  reused or renumbered.

The following are not supplied by an accepted source:

- the cursor token encoding, integrity profile, lifetime, and reset procedure;
- whether a rejected or quarantined Event can ever unblock a contiguous
  cursor;
- production Hub receipt deterministic encoding, validation, signing
  authority, and key lifecycle;
- multi-boot backlog ordering;
- stream operation-digest/message-ID profiles and deduplication lifetime;
- Evidence ticket endpoint authority, manifest hash, upload-result validation,
  and Evidence durability authority;
- snapshot integrity and activation semantics;
- package signature, dependency, staging, and activation authority;
- backpressure precedence, cancellation, issuer-time, and acknowledgement
  validation; and
- stable EMP capability negotiation and publication policy, which M12-001
  owns.

## Detailed design

### 1. Scope and terminology

This proposal uses these facts precisely:

| Term | Meaning |
|---|---|
| `LOCALLY_DURABLE` | The Edge committed the exact Event or Evidence metadata locally. It says nothing about the Hub. |
| `UPLOAD_ATTEMPTED` | An ephemeral transfer attempt occurred. It is not durable authority. |
| `UPLOAD_COMPLETED` | Payload transfer completed under a ticket. It does not prove canonical Hub admission or retention eligibility. |
| `HUB_DURABLE` | The Hub atomically persisted an exact item and its item-bound production receipt, or proved an exact duplicate of that fact. |
| `DurableWatermark` | The greatest source sequence known `HUB_DURABLE`; lower gaps may remain. |
| `ContiguousCheckpoint` | Every sequence through the optional durable-through value is resolved by an accepted cursor-advancing rule. |
| `SyncCursor` | An opaque Hub-issued token plus inspectable Scope and checkpoint bindings for one `ContiguousCheckpoint`. |
| `CONTIGUOUSLY_ACKNOWLEDGED` | The Edge transactionally persisted the applicable Hub receipts and the resulting `SyncCursor`. |
| `RECLAIMABLE` | An item is `HUB_DURABLE` and the latest accepted retention decision independently permits reclamation. |

"Sent", "uploaded", "HTTP success", "RPC success", and "received" must not be
used as synonyms for `HUB_DURABLE` or `RECLAIMABLE`.

### 2. Stream identity and states

One stream represents exactly one authenticated tenant, site, robot, and robot
boot. The transport identity and server-owned Scope are authoritative. The
`RobotManifest` and boot ID in `SyncHello` are assertions checked against that
authority; they do not authenticate the stream.

The proposed state machine is:

| State | Permitted behavior |
|---|---|
| `AWAITING_HELLO` | The Edge sends exactly one `HELLO`. The Hub may answer only `HELLO_ACK` or a terminal `ERROR`. No application effect is allowed. |
| `NEGOTIATED` | The selected exact Draft version and limits govern allowed application messages. |
| `DRAINING` | A valid `GOODBYE` was sent; only outstanding acknowledgements, `ERROR`, or the peer's `GOODBYE` may follow. No new work begins. |
| `CLOSED` | The transport closed after graceful completion or a retryable network loss. |
| `TERMINAL_ERROR` | A protocol, identity, scope, or non-recoverable integrity conflict closed the stream. The same stream is not resumed. |

Renegotiation within a stream is forbidden. A reconnect creates a new stream,
performs a new handshake, and presents the last transactionally persisted
`SyncCursor` for the same Scope.

`SyncHelloAck.session` carries a Hub-issued `SyncSession` with session ID,
monotonically ordered epoch, and inspectable Scope bindings. The Hub must
atomically reject a concurrent stream for the same Scope or supersede the older
epoch; an older stream cannot create new effects after supersession. The fields
exist, but their authority and persistence checks remain unaccepted, so
production concurrent-stream arbitration remains unavailable.

The Hub persists the exact selected version beside the session ID/epoch and
Scope. Its absence from the inspectable `SyncSession` fields does not permit a
receiver to change or infer the negotiated version.

The initial `HELLO` envelope has an empty `session_id`.
`HELLO_ACK.in_reply_to_message_id` equals the `HELLO.message_id`, and both the
acknowledgement envelope and `SyncHelloAck.session` carry the new session ID. A
pre-negotiation terminal `ERROR` replies to the `HELLO` and has no session. Every
later message carries exactly the active session ID; mismatch is terminal.

The proposed message directions are:

| Direction | Message bodies |
|---|---|
| Edge to Hub | `HELLO`, `EVENT_BATCH`, `EVIDENCE_MANIFEST`, `EVIDENCE_UPLOAD_COMPLETE`, `SNAPSHOT_REQUEST`, `ARTIFACT_PACKAGE_ACK`, `BACKPRESSURE_ACK`, `HEARTBEAT`, `ERROR`, `GOODBYE` |
| Hub to Edge | `HELLO_ACK`, `EVENT_ACK`, `EVIDENCE_MANIFEST_ACK`, `EVIDENCE_UPLOAD_TICKET`, `EVIDENCE_DURABILITY_ACK`, `SNAPSHOT_CHUNK`, `POLICY_UPDATE`, `MODEL_UPDATE`, `RISK_PROFILE_UPDATE`, `SCHEMA_UPDATE`, `TOMBSTONE`, `BACKPRESSURE`, `HEARTBEAT`, `ERROR`, `GOODBYE` |

An unsupported direction is a protocol error. Whether a future Hub may request
an Edge-originated diagnostic snapshot is an extension, not an inference from
the existing `SNAPSHOT_REQUEST` name.

### 3. Version negotiation

`SyncHello.protocol_versions` contains 1–32 unique `ProtocolVersion` values.
Although the wire field can carry any string, candidate validation admits each
`canonical_semver` only as a canonical strict SemVer string of 1–128 ASCII
octets with no build metadata and requires each numeric core component to fit
an unsigned 64-bit integer. The Hub forms the exact string intersection
within its configured compatible major, selects the highest SemVer precedence,
and returns it in `SyncHelloAck.selected_version`. The current repository
advertises `1.0.0-draft.2` followed by legacy `1.0.0-draft.1`; both remain
`DRAFT_NOT_RELEASED`. Exact selected `.2` requires and persists the additive
runtime heartbeat/Goodbye fields. Exact selected `.1` requires the legacy
additive-default shape and creates no runtime-observation row. Same-major
compatibility alone never enables those fields. The deprecated top-level string
version fields are not candidate negotiation authority.

Major-version compatibility is a necessary preflight, not negotiation. The
existing same-major helper does not authorize an arbitrary same-major peer. If
there is no exact intersection, including when the only offered versions have
an incompatible major, the Hub returns
`ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH` as a terminal error before any
application effect. Empty, duplicate, malformed, non-canonical, non-ASCII,
oversized, or build-metadata-bearing offers fail terminally with
`ENGRAM_ERROR_CODE_INVALID_ARGUMENT`. The Hub never selects a value outside the
exact mutual set.

Capability negotiation beyond exact version selection is unresolved. Stable
minor-version behavior and first EMP publication remain M12-001 work and
require the release process's human approval.

### 4. Event batches and exact bytes

The synchronization Event lane uses ordered exact serialized
`EventEnvelope` bytes. A receiver must not treat a decoded-and-re-encoded typed
message as the signed input. The additive `SyncEventBatch.event_wires` field is
the candidate input, `events` is deprecated, `uncompressed_event_bytes` declares
the aggregate for bounded preflight, and `prior_cursor` binds the attempted
resume point. These fields are Draft allocations, not accepted semantics.

The candidate accepts only `COMPRESSION_NONE`. `COMPRESSION_GZIP` and
`COMPRESSION_ZSTD` remain allocated but unsupported until capability,
compressed-size, decompressed-size, and expansion-ratio rules are accepted.

The proposed candidate reuses the M1-006 limits and hash profile:

- 1 to 64 Event wires per batch;
- at most 1,048,576 octets per exact Event wire;
- at most 4,194,304 aggregate Event-wire octets per batch; and
- SHA-256 over:

```text
"engram.append-events.batch-hash/draft-v1\0"
|| event_count_u64_be
|| repeated(event_length_u64_be || exact_event_wire)
```

The limits and hash remain Draft choices. Batch identity is bound to the
ordered exact body. Reusing a batch ID for different bytes is a terminal
idempotency conflict. A transport or whole-batch validation failure produces no
item receipt and advances no cursor.

### 5. Ordered partial results

`SyncEventAck.sync_results` contains exactly one `SyncEventResult` per input wire
in input order. `input_index` is the zero-based position, `event_id` matches the
safely decoded input, and `event_wire_sha256` is SHA-256 over that exact wire.
The acknowledgement repeats the exact batch ID/hash, and each cursor-advancing
result carries its own receipt. Missing, extra, duplicate, reordered, or
mismatched indices, IDs, hashes, results, or receipts invalidate the
acknowledgement. The legacy `results` field is deprecated and is not candidate
cursor evidence.

The allocated `EventAppendStatus` values have these proposed cursor effects:

| Status | Required fact | Cursor effect |
|---|---|---|
| `ACCEPTED` | Exact item became `HUB_DURABLE`. | May advance a contiguous prefix. |
| `DUPLICATE` | Hub proved the same identity, Scope, sequence, and exact wire were already durable. | May advance a contiguous prefix. |
| `RETRYABLE_ERROR` | No terminal durable result was established. | Never advances; retry exact bytes. |
| `REJECTED` | Canonical admission failed. | Does not advance in this Draft. |
| `QUARANTINED` | Bytes may exist outside the canonical ledger. | Does not advance in this Draft. |

`REJECTED` and `QUARANTINED` therefore fail closed and can block a boot's
contiguous checkpoint. An accepted operator-controlled skip, durable
non-canonical resolution, or source correction protocol is needed before
either can unblock synchronization; this RFC does not invent that authority.

After a partial result, the Edge transactionally stores every valid receipt,
advances only through the contiguous durable prefix, and retries unresolved
exact wires. A retry containing a subset uses a new batch ID and hash. It never
changes Event bytes or source sequence to make progress.

For example, outcomes `ACCEPTED`, `RETRYABLE_ERROR`, `ACCEPTED` for source
sequences 0, 1, and 2 produce durable watermark 2 but a checkpoint whose next
required sequence is 1. When exact sequence 1 later becomes durable, the Hub
may issue a checkpoint whose next required sequence is 3 because the receipt
for sequence 2 was already retained.

### 6. Hub durability receipts and cursors

`SyncEventAck` carries the acknowledged batch ID/hash, ordered item results, and
the resulting `committed_cursor`. `ACCEPTED` and `DUPLICATE` are
cursor-advancing only when the result's `HubDurabilityReceipt` was created
atomically with that exact durable fact. For an Event result:

- `operation_id` equals the Event batch ID;
- `object_digest` equals `event_wire_sha256`;
- `durable_object_ids` contains exactly the result's Event ID;
- `session_id` resolves to the negotiated `SyncSession` and its Scope;
- `persisted_at` is separate Hub receipt time;
- `authority` is `AUTHENTICATED_HUB` for a production receipt; and
- `signature` covers the strict receipt encoding below.

The proposed Draft receipt profile rejects unknown fields, duplicate singular
fields, non-minimal varints, malformed/non-normalized timestamps, empty required
identities, and non-canonical encodings before typed use. It deterministically
encodes known receipt fields 1–7 in ascending field order with `signature`
omitted and signs:

```text
"ENGRAM\0SYNC_HUB_RECEIPT\0DRAFT1\0"
|| receipt_wire_length_u64_be
|| canonical_receipt_fields_1_through_7
```

The candidate algorithm is pure RFC 8032 Ed25519. `Signature.algorithm` is
exactly `Ed25519`, and `Signature.signed_at` equals `persisted_at`. M3-006 must
bind `Signature.key_id` to an authenticated Hub workload and accepted validity
and revocation state. The profile and trust mapping remain proposed: until they
are accepted and implemented, `AUTHENTICATED_HUB` is
`PRODUCTION_AUTHORITY_UNAVAILABLE`.

A local-development acknowledgement is a different fact. It must never be
replaced, relabelled, or migrated in place as a production Hub receipt, and it
cannot advance a production cursor.

`DurableWatermark` may report the maximum durable source sequence for
diagnostics but never authorizes deletion, resume, or compaction. `SyncCursor`
contains an opaque token, optional `durably_resolved_through_source_sequence`,
inspectable tenant/site/robot/boot bindings, and `checkpoint_receipt_id`. Only
the validated opaque token is resume authority; inspectable fields are
fail-closed cross-checks. Absence of the optional sequence means no sequence is
contiguously durable; present zero means sequence zero is. For any value below
`u64::MAX`, the logical next required sequence is the value plus one. Exhaustion
at `u64::MAX` requires an accepted boot-completion rule.

The Hub validates cursor integrity, Scope, session compatibility, and receipt
on every reconnect. The Edge persists the `committed_cursor` and applicable
receipt atomically before reporting `CONTIGUOUSLY_ACKNOWLEDGED` locally.

The existing scalar `last_acknowledged_source_sequence`,
`next_required_source_sequence`, and `highest_durable_source_sequence` fields
cannot represent unavailable separately from valid zero. They remain allocated
and deprecated where the candidate replaces them; none is production cursor
evidence. `SyncHeartbeat` scalar sequences are diagnostic watermarks only.

### 7. Reconnect and gap behavior

The following cases are normative proposals:

1. **Disconnect before an acknowledgement:** reconnect with the last persisted
   cursor and resend identical unresolved bytes. Exact repeats have no duplicate
   application effect.
2. **Acknowledgement received but local transaction uncertain:** reconnect with
   the older cursor and resend. The Hub returns an exact-duplicate receipt for
   the already durable item.
3. **Partial batch:** persist valid result/receipt bindings, advance only the
   contiguous prefix, and retry unresolved items in a new exact batch.
4. **Sequence gap:** return `ENGRAM_ERROR_CODE_SEQUENCE_GAP`; do not advance
   beyond the gap. The missing lower sequence is sent first.
5. **Identity reuse with different bytes:** return a terminal idempotency or
   integrity conflict. It is never classified as `DUPLICATE`.
6. **Cursor integrity or Scope failure:** fail closed without silently resetting
   to zero. Recovery requires an accepted, audited cursor-reset procedure.
7. **Network loss after `GOODBYE`:** reconnect only if durable local work remains
   unresolved; a clean transport close is not a durability receipt.

Whether one stream may drain Events from older boot sessions, and the ordering
among multiple boot backlogs, remain unresolved. A current boot assertion must
not be treated as authority over all historical boots.

### 8. Runtime observations and lifecycle

M3-011D adds a bounded `EdgeRuntimeObservation` to an Edge-originated
`SyncHeartbeat` and records explicit lifecycle facts from `SyncGoodbye`. The
observation reports source facts for the Event outbox, optional Evidence queue,
available bytes on the filesystem containing the Edge ledger, the accepted
M3-010 degraded-mode snapshot, and the canonical local artifact assertions
already offered during `HELLO`. Event usage is scoped to the exact
tenant/site/robot/boot and bounded before any Event body materialization; an
over-limit or unavailable observer is explicitly `UNKNOWN`. Queue counts and
bytes and available disk bytes are observations only: the Hub applies no
pressure threshold and manufactures no health classification. A subsystem
outside local configuration is `NOT_REPORTED`; both differ from a reported
zero. The Edge reads at most the 16,385-row sentinel and reports `UNKNOWN`
above the exact 16,384-item observation ceiling.

The Inspector projection is also bounded: it preflights at most 16,384
retained runtime rows and an aggregate 16 MiB of canonical body bytes before
materializing any body. Exceeding either ceiling fails the complete response;
it never publishes a partial fleet projection. The projection is additive at
HTTP: the existing `/v1/sync` response remains Hub-facts-only, while runtime
connectivity, queue/disk, degraded, and declared-artifact facts belong on the
Draft `/v2/sync` surface. This preserves the v1 response and does not claim a
released EMP or Protobuf compatibility guarantee.

The first accepted heartbeat in a negotiated local sync session uses producer
revision `1`. Every subsequent new fact uses exactly the previous maximum plus
one, with checked arithmetic before persistence; the explicit clean
`SyncGoodbye` follows the last accepted fact. Exact scoped message-identity and
digest replay is resolved before new-fact revision checks, and an exact replay
returns the retained fact without advancing the maximum. Revision reuse, gaps,
decreases, overflow, changed content under an existing identity, observations
after `Goodbye`, and a superseded lease fail closed. Abrupt connection loss
appends no `Goodbye`.

Runtime diagnostic text, including `SyncGoodbye.safe_reason` and degraded
guidance/recovery text, is printable ASCII only: every byte is in `0x20..0x7e`
and the UTF-8 byte length is at most 1,024. Invalid text is rejected before it
can be persisted or projected. This bound does not turn transport loss into a
synthetic lifecycle fact.

Inspector lifecycle words have narrow evidence bases:

- `ONLINE` means the exact active session has a persisted accepted heartbeat,
  shown with both its source observation time and Hub record time. It does not
  claim that the robot is reachable now.
- `OFFLINE` means the exact active session has a persisted explicit clean
  `Goodbye`. Its preceding heartbeat may explain the last runtime snapshot but
  does not change the close fact.
- `UNKNOWN` covers no active-session observation, abrupt loss, an ambiguous
  multi-boot robot, and invalid or conflicting retained state. Elapsed time,
  head-update time, and source timestamps never synthesize `OFFLINE`.

Plaintext observations retain `LOCAL_DEVELOPMENT_ONLY`. A live stream accepted
by the workload-authentication wrapper stores the server-owned
`transport_profile=WORKLOAD_MTLS`; the M3-011D Inspector/API renders
`profile: WORKLOAD_MTLS` with
`authentication: HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED`.
The Draft rendered authentication label changes from
`WORKLOAD_MTLS_AUTHENTICATED` to
`HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED`; the stored
database value and `profile: WORKLOAD_MTLS` remain unchanged. Because this
surface is `DRAFT_NOT_RELEASED`, callers matching the old literal must update,
but no released EMP or Protobuf compatibility promise changes. The live
certificate check at stream admission does not close M3-006's production
identity and key-lifecycle acceptance.
That label means only that the Hub recorded the observation after live stream
admission. It is not independent cryptographic attestation of the canonical
observation against the SQL-capable application role. RLS, scoped writes,
immutable triggers, and operation digests provide database consistency, not
signer-origin proof. Artifact entries remain `DECLARED_ASSERTION`; they do not
prove installed, verified, staged, or activated state.

The append path bounds visible-purpose history for one exact robot boot across
sessions to 16,384 observations and 16 MiB of aggregate canonical bodies. The
Hub and the direct-SQL trigger enforce the same budget under the Scope lock;
exact replay remains available at the boundary, while a new over-limit write is
terminal non-retryable `SYNC_BACKPRESSURE`. The preserved `/v1/sync` preflight
does not depend on this additive runtime domain, and `/v2/sync` selects only the
bounded active session. A later retention/summary design must be forward-only.
Runtime observations require one concrete purpose: the Hub rejects wildcard
capture and the unpublished table constraint rejects direct wildcard inserts.
This prevents one cross-purpose row from bypassing or forcing an unbounded scan
of every concrete visible-purpose budget. The direct-SQL trigger additionally
requires the referenced session to carry the same concrete purpose as the row,
so a concrete observation cannot be attached to a wildcard or different-purpose
session. Wildcard sessions select the highest exact mutual version without the
runtime feature—currently Draft `.1`—and retain their existing Event and
Evidence behavior.

This slice records authenticated session lifecycle, not continuous presence or
a stale/expiry lease. The daemon does not open an idle stream solely to refresh
heartbeat state. Any heartbeat cadence, reachability expiry, or liveness lease
requires a separate accepted contract; retained facts must not be
reinterpreted as present-tense reachability. Retry and Pause remain outside
this read contract and require a separately authorized, append-only, audited
command path. Runtime transport provenance never grants physical-action
Authority.

### 9. Evidence manifest and upload boundary

`EvidenceManifest.descriptors` advertises descriptor-only metadata; the legacy
full-object field is deprecated. `EvidenceManifestAck.results` reports, per
Evidence ID/hash, `UPLOAD_REQUIRED`, `ALREADY_DURABLE`, `REJECTED`, or
`RETRYABLE_ERROR`. `ALREADY_DURABLE` is valid only with an authenticated exact
`HubDurabilityReceipt`. An `EvidenceUploadTicket` grants a time-limited transfer
capability. None of the manifest or ticket facts is a retention decision.

A production ticket must bind the authenticated Scope, ticket ID, Evidence ID,
expected content hash and size, method, approved endpoint/issuer/audience,
expiry, maximum bytes, safe header allowlist, redirect/TLS policy, and replay
rules. The candidate ticket binds ticket/Evidence IDs, Evidence hash/size,
method, issue/expiry time, URI, maximum bytes, and required headers.
`EvidenceUploadComplete` reports only transfer completion and object version;
`EvidenceDurabilityAck` separately binds ticket, Evidence identity/hash, durable
bytes, and a Hub receipt. Upload URI and header strings must not be logged,
reflected, or followed across an unapproved redirect.

The candidate still lacks an accepted endpoint issuer/audience, redirect/TLS,
header allowlist, manifest-hash, upload-result, receipt-signing, and replay
validation profile. M1-005 must accept the Evidence selector, locator,
admission, privacy, consent, and retention contract; M3-006 must supply
production workload identity. Until then, production Evidence ticket issuance
and upload fail closed. `UPLOAD_COMPLETED` does not make an object
`RECLAIMABLE`.

### 10. Snapshots and artifact packages

`SNAPSHOT_REQUEST` and `SNAPSHOT_CHUNK` transport bytes only. A completed
transfer does not prove snapshot integrity, projection authority, atomic
assembly, freshness, or activation. Those semantics remain blocked on M2-006
and the owning projection work.

Policy, model, risk-profile, and schema update messages are package offers. Each
candidate offer includes package ID, `ArtifactVersion` content hash, byte size,
expiry, dependencies, download URI, and signature. `ArtifactPackageAck` reports
the package status plus current and previous artifact versions. A recipient may
move a package through these facts:

```text
OFFERED -> DOWNLOADED -> VERIFIED -> STAGED
                               \-> REJECTED
STAGED -> ACTIVATED -> ROLLED_BACK
```

Download or signature transport does not imply `ACTIVATED`.
`apply_immediately` is deprecated and cannot bypass approved signing,
dependency/compatibility checks, staging, canary/shadow evaluation, or human
approval. The package signature preimage, dependency compatibility, expiry,
and state-transition validators remain unresolved. Policy rollout belongs to
M7-009, model packaging/rollback to M8-011, prompt/schema registration to
M4-005, and sync-client application to M3-005. Locked policy/risk activation
and production model promotion require their explicit human approvals.

A tombstone similarly transports an authorized deletion fact; it does not
invent deletion authority or prove propagation completion. Retention,
redaction, deletion, consent, and completion-state semantics remain M13-003
work and require the applicable human approval.

### 11. Backpressure

Only an authenticated Hub may issue `BACKPRESSURE`. `SyncBackpressure` now
carries directive ID, monotonically ordered revision, lane, expiry, optional
superseded ID, retry delay, recommended Event count, Event/Evidence byte limits,
and a safe reason. The envelope session binds Scope and issuer. The Edge returns
`SyncBackpressureAck` for the same ID/revision with `APPLIED`, `REJECTED`,
`SUPERSEDED`, or `EXPIRED`.

`retry_after_ms` is a retry delay, not directive lifetime; `expires_at` is the
lifetime. On expiry, the Edge returns to negotiated defaults unless a newer
valid revision applies. Reordering or replay cannot restore an older revision.
Exact issue-time, issuer-key, revision persistence, directive-composition, and
acknowledgement validation remain unaccepted, so the fields alone are
insufficient production authority.

The allocated directives have these invariant limits:

- `REDUCE_BATCH_SIZE` clamps the active size within one and the negotiated hard
  maximum;
- `PAUSE_EVIDENCE_UPLOAD` never pauses Event metadata;
- `METADATA_ONLY` sends metadata without claiming payload completion;
- `RETAIN_SELECTED_LOCALLY` cannot turn local retention into Hub durability;
  and
- `DROP_POLICY_PERMITTED_PAYLOADS` requires a separately accepted, current
  retention decision at deletion time.

Safety/authorization Events, corrections/revocations, action outcomes, and
semantic Event metadata retain their specified priority. No backpressure
directive can authorize silent Event loss, weaken a safety decision, or delete
payload under stale or absent retention authority.

### 12. Errors, message identity, and diagnostics

Every consequential message carries a trace ID. Trace IDs, message IDs, error
details, receipt identifiers, and metric labels must remain bounded and must not
expose tenant, robot, Event, Evidence, URI, header, token, or package secrets by
default.

Every `SyncMessage.message_id` is unique within its authenticated direction and
deduplication window. An uncertain exact retry reuses the same message ID and
exact body, and a state-changing receiver replays the prior semantic outcome.
Reuse with a different body is a terminal conflict. Replies bind the request's
message ID through `in_reply_to_message_id` rather than relying on stream order.
After negotiation, `session_id` must equal the active `SyncSession`. The
32-byte `operation_digest` is SHA-256 over:

```text
"ENGRAM\0SYNC_OPERATION\0DRAFT1\0"
|| body_field_tag_u32_be
|| body_wire_length_u64_be
|| exact_nested_body_wire
```

`body_field_tag_u32_be` is the numeric Protobuf key
`(oneof_field_number << 3) | 2`. `exact_nested_body_wire` is the raw
length-delimited message payload extracted under fixed bounds before typed
decode; the outer field key/length and every other envelope field are excluded.
The receiver rejects absent/multiple body arms, duplicate singular envelope
fields, malformed lengths, and a digest other than exactly 32 bytes before
application. Reusing a message ID with the same digest replays the prior
semantic result; reusing it with a different digest is terminal
`ENGRAM_ERROR_CODE_HASH_MISMATCH`.

The public message-ID format, authenticated journal binding, and retention
window remain unresolved. Until accepted and durably implemented, these fields
alone are not idempotency authority.

`SyncError.stream_terminal` must agree with the error taxonomy. Protocol
version mismatch, identity/Scope mismatch, forbidden direction, incompatible
message reuse, and integrity conflict are terminal. Backpressure, temporary
storage unavailability, and a recoverable sequence gap are retryable without
advancing affected items. A gRPC status or clean close never substitutes for an
item receipt.

## Compatibility

This RFC does not release the descriptor. The candidate adds the types and
fields described above, deprecates unsafe scalar cursor, typed Event, full
Evidence-object, and `apply_immediately` fields, regenerates bindings, and
records append-only Draft compatibility history. Historical sync checkpoint
`0004-sync-protocol.binpb` remains preserved; the current additive M3-011D
checkpoint is sequence 7,
`proto/compatibility/draft-baselines/0007-sync-runtime-observation.binpb`,
with its entry in `proto/compatibility/draft-baselines/manifest.jsonl`. Every
earlier and new allocation remains allocated and preserved; `reserved` applies
only after a field or name is removed. Candidate allocation is compatibility
evidence, not semantic RFC acceptance or production authority.

Old readers must preserve unknown fields when forwarding exact bytes or reject
the unsupported capability; decode/re-encode is not lossless forwarding. New
writers must not send an additive feature until the exact negotiated version
authorizes it. An Edge accepts the Hub's selected version only when it appears
in both the exact Hello offer and the current local supported-version set; an
arbitrary same-major value is not feature authority. The first implementation
accepts only `COMPRESSION_NONE`.

Any unavoidable breaking change requires an accepted RFC and a new versioned
package or the migration required by the accepted compatibility policy. M12-001
owns stable version negotiation, the first released descriptor baseline, and
protocol publication.

## Security, privacy, and safety

Production synchronization requires mTLS workload identity and server-owned
tenant/site/robot Scope before handshake assertions are evaluated. That work is
not present in this documentation slice and remains M3-006. A local trusted
Scope adapter may exercise the Draft state machine only when it is explicitly
`LOCAL_DEVELOPMENT_ONLY` and loopback-bound.

All counts, byte lengths, nested messages, decompression, hashes, tickets,
redirects, retries, queues, and diagnostic strings require bounded processing.
An attacker-controlled manifest, package URL, header, reason, or identifier
must not become an SSRF target, credential sink, unbounded allocation, log
injection, or high-cardinality metric.

This proposal grants no physical-action Authority. It does not relax default
deny, policy-before-model authorization, reauthorization at commit, retention,
consent, legal hold, or deletion rules. Human approval remains required before
publishing protocol v1, changing a locked retention/consent decision,
activating a policy or risk profile where specified, promoting a model to
production, or changing the locked at-least-once Event-delivery decision.

## Validation and observability

The language-neutral `tests/fixtures/sync/` candidate currently covers exact
mutual version selection, incompatible-major failure, absent-versus-zero cursor,
partial Event retry, operation replay/conflict, Evidence transfer-versus-
durability, package staging without activation, and backpressure revision
supersession without reclamation authority. Its manifest binds the fixture
bytes. These are deterministic `DRAFT_NOT_RELEASED` reference scenarios, not a
running Edge/Hub, raw-`SyncMessage` operation-digest validator, production
receipt verifier, mTLS authority, or acceptance of the RFC.

Acceptance requires conformance fixtures that cover:

- legal and illegal message directions in every stream state;
- exact intersection, malformed versions, no intersection, and incompatible
  major negotiation;
- exact-wire hash, order, size boundaries, typed-field rejection, and every
  unsupported compression value;
- ordered partial results, result/body mismatches, exact duplicates, identity
  conflicts, retryable failures, rejection, quarantine, and source gaps;
- sequence zero, absent cursor, watermark-with-gap, contiguous checkpoint, and
  cursor Scope/integrity failures;
- every reconnect case in this RFC, including acknowledgement/local-commit
  uncertainty;
- item receipt atomicity and local-receipt non-promotion;
- expired, replayed, wrong-Scope, and conflicting Evidence tickets and
  backpressure directives;
- artifact download without activation and rollback to last known good; and
- bounded redacted errors, trace continuity, and transport termination.

Compatibility validation has two independent checks. Breaking comparison uses
the target branch's latest immutable baseline, currently
`0003-append-events-exact-wire.binpb`; appending a candidate descriptor cannot
legalize a breaking change. Source/descriptor binding retains the historical
sync checkpoint `0004-sync-protocol.binpb` and proves the current M3-011D
candidate equals `0007-sync-runtime-observation.binpb` with manifest sequence 7
and its hashes. Baseline 0004 remains historical candidate evidence; baseline
0007 is the current additive checkpoint, not accepted or released semantics.
The eventual M3-012
matrix must prove 72-hour offline recovery, no acknowledged Event loss, no
duplicate effects, and the reconnect/catch-up failure cases. Those results have
not been observed by this RFC and are not claimed.

Metrics distinguish attempted, transferred, locally durable, Hub durable,
contiguously acknowledged, retryable, terminal, and reclaimable facts. A
watermark gauge must not be labelled as a cursor. Logs record bounded reason
codes and trace correlation, never raw payload, ticket, header, or authority
material.

## Migration

1. Accept the RFC and assign its permanent number and reviewers.
2. Review the additive candidate fields, generated bindings, and immutable
   Draft baseline 0007 against the accepted decision, retaining historical
   baseline 0004. Any further change remains additive or appends a new Draft
   baseline; no allocation is rewritten.
3. Implement Hub receipt persistence before enabling production
   acknowledgement; retain local-only receipts as separate historical facts.
4. Deploy a Hub that understands both the old Draft shape and the new
   capability while failing closed for production use of the old shape.
5. Deploy Edge clients that negotiate the exact new Draft version and persist
   applicable Hub receipts plus cursor atomically.
6. Enable Evidence, snapshots, packages, backpressure, and tombstones only
   after each owning authority contract is accepted and implemented.
7. Complete M12-001 release review before publishing a stable EMP baseline.

Rollback disables new capability negotiation and retains exact outbox items,
receipts, and cursors. It never rewrites a production receipt as local-only,
deletes unresolved data, or silently resets a cursor.

## Alternatives

- **Use the greatest durable source sequence as the cursor.** Rejected because
  a higher durable item can coexist with a lower gap.
- **Send typed `EventEnvelope` messages.** Rejected because decode/re-encode can
  lose the exact signed wire and unknown fields.
- **Accept any same-major version.** Rejected because major compatibility alone
  does not prove an implemented sync capability.
- **Acknowledge only whole batches.** Rejected because one bad item would force
  replay of unrelated durable items and hide exact partial state.
- **Let `REJECTED` or `QUARANTINED` advance automatically.** Rejected for this
  Draft because neither status proves canonical durable acceptance or an
  accepted skip authority.
- **Treat upload completion as Evidence durability.** Rejected because transfer,
  admission, persistence, and retention are distinct facts.
- **Activate a signed package immediately.** Rejected because signature
  verification does not supply compatibility, policy, risk, or human approval.
- **Treat `retry_after_ms` as backpressure expiry.** Rejected because retry
  scheduling and authority lifetime are independent.

## Unresolved questions

1. Will the proposed Draft receipt encoding and Ed25519 profile be accepted,
   how will it version, and what exact key lifecycle and lifetime apply?
2. What token protection, expiry, rotation, and audited reset process govern a
   `SyncCursor`?
3. Which accepted durable fact, if any, allows `REJECTED` or `QUARANTINED` to
   stop blocking a contiguous checkpoint?
4. How are multiple historical boot-session backlogs selected and ordered?
5. Will the proposed operation-digest profile be accepted, and what message-ID
   format, authenticated journal, and bounded deduplication window apply?
6. What validation and supersession policy makes candidate session ID/epoch
   authoritative for concurrent streams?
7. Which capability-negotiation mechanism accompanies exact version selection?
8. What accepted M1-005 validation and authority profile governs the candidate
   Evidence manifest, ticket, completion, durability, privacy, consent, and
   retention fields?
9. What integrity manifest, chunk bounds, projection Scope, and atomic
   activation receipt define a snapshot?
10. Which authorization roles and transition rules make each candidate package
    acknowledgement status valid?
11. How do candidate backpressure revisions compose, cancel, bind issue time
    and issuer authority, and validate acknowledgements?
12. Are the proposed 64-Event, 1 MiB per-Event, and 4 MiB aggregate limits the
    accepted public sync profile?
13. Which domain, security, safety, privacy, and compatibility reviewers are
    required, and which decisions require separate explicit human approval?

## Decision

Pending. A non-conflicted maintainer must record acceptance, rejection, or
withdrawal, the date, reviewers, required human approvals, rationale, and
follow-up tasks. Draft publication or candidate code does not constitute
acceptance or authorize a protocol release.
