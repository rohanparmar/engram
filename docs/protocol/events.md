# Proposed event envelope contract

!!! warning "Draft semantics pending RFC review"

    The rules on this page are the M1-001 implementation proposal described by
    [`EMP-RFC 0000`](../rfcs/0000-event-envelope-admission.md). The RFC is
    `Draft` and is under public review in
    [pull request #7](https://github.com/rohanparmar/engram/pull/7), but it has
    no permanent number or maintainer decision and does not yet authorize
    accepted EMP semantics or task completion.

`engram.v1.EventEnvelope` is the immutable unit admitted to the Engram event
ledger under the proposed M1-001 contract. This page does not rename the draft
as a released `v1` or claim governance acceptance.

The machine-readable field allocation is
[`proto/engram/v1/event.proto`](https://github.com/generalrobotics/engram/blob/main/proto/engram/v1/event.proto). The frozen
M0-005 compatibility profile remains documented in
[`golden-event.md`](golden-event.md).

## Admission boundary

An acceptance path must apply these steps in order:

1. Decompress the containing transport or batch under its negotiated limits.
2. Isolate the exact serialized bytes for each `EventEnvelope`.
3. Reject an envelope longer than **1,048,576 octets (1 MiB)** before decode.
   Exactly 1,048,576 octets is allowed.
4. Before allocating the typed message, preflight bounded outer collections,
   recursive evidence metadata, and unknown-group nesting described below.
5. Decode the Protobuf message while retaining the original bytes for lossless
   persistence and forwarding.
6. Apply the structural checks, resolve an exact event/schema registration, and
   have its bounded validator decode and validate the raw `Any.value` bytes;
   return the fixed schema-stage receipt only after success.
7. Apply the active integrity and source-policy profile before ledger acceptance.
8. Atomically retain the exact wire and all three stage receipts with durable
   append.

The 1 MiB value is an M1-001 proposal because the supplied product specification
required a limit but supplied no number. It remains an open RFC choice. The
proposal keeps the event lane compact while high-bandwidth media remains in the
evidence store. Compressed size, gRPC message size, event-batch count, and
evidence-upload size are separate limits. An oversized envelope is rejected,
not truncated.

The candidate Rust boundary exposes `SchemaAdmission`,
`MAX_EVENT_ENVELOPE_BYTES`, `decode_and_validate`, and `validate_event` from
`engram_core::event`. The wire-oriented path checks the raw length and
allocation-amplifying fields before Prost decode, then retains the exact bytes in
`SchemaValidatedEventEnvelope`. That name is deliberate: the wrapper proves
structural and registered-payload validation only. It does not prove content
hashes, signatures, source trust, authorization, or durable append. It carries
a fixed schema-stage receipt identifying the admission profile, registry
snapshot, selected entry, descriptor, and validator manifest. It carries no
integrity result or durable acknowledgement, so it is not by itself a durable
admission receipt.

For an already constructed typed message, borrowed `validate_event` checks
recursive collection counts and depth before calling Prost's recursive
`encoded_len`. It returns no receipt because the caller can mutate the event
afterward. Owned `SchemaAdmission::validate` instead retains the first exact
encoding, then converges through the same wire preflight, decode, and validation
profile as inbound bytes before returning the typed event and receipt in one
wrapper. Explicitly leaving that wrapper discards the receipt. This ordering and
ownership are part of the resource and provenance boundary: caller-constructed
hostile metadata receives a typed resource error before unbounded size
traversal, every emitted receipt describes validators that ran, and no
transferable receipt can outlive the value it describes.

## Identifiers and sequence

All public durable object identifiers use RFC 9562 UUIDv7 in their raw 16-byte
binary representation. Engram does not admit ULIDs in UUID fields. Human-facing
prefixes such as `evt_` and `ev_` exist only in logs and UI.

| Field | Rule |
|---|---|
| `event_id` | Required UUIDv7; globally unique, immutable, and never reused. |
| `tenant_id`, `site_id`, `source_actor_id` | Required UUIDv7 scope and provenance identifiers. |
| `robot_id`, `robot_boot_id` | Both absent for a non-robot source or both UUIDv7 for a robot source. Their presence is coupled to `source_sequence`. |
| `source_sequence` | Proto3 `optional uint64`: absent with the non-robot tuple, present and monotonic within a robot boot/session. Explicit zero is valid. Replay/ledger admission, not shape validation, enforces uniqueness and monotonicity. |
| `causal_parent_ids` | At most 256 UUIDv7 values, never the event itself, unique, and strictly increasing by unsigned bytewise lexicographic order. The transmitted order is immutable content. |
| `evidence_refs[].evidence_id` | Required UUIDv7. Multiple selectors may refer to the same evidence object. |
| `trace_id` | Required non-zero 16-byte distributed-trace identifier. It is not interpreted as a UUID. |
| HLC `node_id` | Required non-empty opaque bytes chosen by the clock implementation; it is not interpreted as a UUID. |
| `content_hash` | Empty before integrity metadata is added, otherwise exactly 32 bytes. It is not an object ID. |

The Hub separately enforces uniqueness of `event_id` and the product-spec
idempotency key `(robot_id, robot_boot_id, source_sequence)`. Message validation
cannot prove monotonicity without prior ledger state.

## Exact-wire batch transport candidate

The M1-006 candidate projects `AppendEvents` over generated gRPC bindings and
HTTP without treating a decoded-and-re-encoded envelope as its signed bytes.
The existing typed `events` field remains allocated but is deprecated for this
path; callers send each exact message in `event_wires`. This is an additive
Draft change, recorded in draft compatibility baseline 3, not a released EMP
guarantee.

The draft batch hash is SHA-256 over:

```text
"engram.append-events.batch-hash/draft-v1\0"
|| event_count_u64_be
|| repeated(event_length_u64_be || exact_event_wire)
```

The local candidate permits 64 events, 1 MiB per event, and 4 MiB of decoded
wire per batch; only `COMPRESSION_NONE` is accepted. HTTP additionally caps the
base64 JSON representation at 6 MiB and requires the exact header
`Idempotency-Key: sha256:<padded-base64-batchHash>`. The header is a strict
binding to the ordered exact event-wire batch, not to the other request-context
fields, and is not yet a persisted response journal. An uncertain retry is
effect-safe only with the identical key and request body; it can return
`DUPLICATE` instead of replaying the earlier `ACCEPTED` response.

The gRPC boundary requires one valid W3C `traceparent`, rejects `tracestate`
and binary trace fields, and scans the uncompressed unary protobuf frame before
the generated decoder allocates repeated values. That scan enforces the 5 MiB
message ceiling plus the event count, per-wire, and aggregate-wire limits. It
rejects malformed protobuf and the deprecated typed `events` field before
Prost decoding.

Each result preserves input order and exposes an explicit status, stable Draft
reason code, and `LOCAL_DEVELOPMENT_ONLY` admission scope. The highest durable
source sequence is the greatest sequence accepted or identified as an exact
duplicate in this batch; it is not a contiguous synchronization cursor. The
scalar gRPC contract cannot distinguish an unavailable value from valid source
sequence zero, while HTTP omits the field when no durable sequence exists.
Empty `update_hints` mean no refresh hint is available, not that the active
artifacts were authenticated.
Whole-request gRPC failures expose the stable reason enum name through the
ASCII `engram-append-reason-code` metadata key and, after trace validation, the
trace ID through `engram-trace-id`. Per-event failures retain the reason and
trace ID in their ordered result. The boundary emits the allowlisted
`hub.persist` server span; no new product metric is asserted by this Draft.
The request context is only an assertion checked against trusted server Scope;
this code does not implement workload identity, authorization, mTLS, or
production policy/schema authority.

## Time ownership

`observed_at` is when the source says the event happened. The producer sets it
and its `clock_uncertainty_ms`; consumers preserve both even during clock skew.

`recorded_at` is when Engram first durably recorded the immutable event. For an
offline edge event this is the successful local durable commit; for a direct
Hub producer it is the Hub ledger commit. The first durable recorder sets the
field exactly once before integrity metadata is computed. A later Hub receipt,
queue, or database-ingestion timestamp is transport metadata and must be stored
separately rather than rewriting `recorded_at`.

Both timestamps are required valid Protobuf timestamps with nanosecond wire
precision. Their numeric ordering is not an admission invariant: clock skew is
represented rather than silently repaired. A relational adapter that cannot
round-trip nanoseconds must reject or explicitly use a lossless representation.

Every event also carries an HLC with signed physical milliseconds, an unsigned
logical counter, a non-empty node identifier, and its own source-clock
uncertainty. The HLC uncertainty and envelope uncertainty are distinct fields;
validators must not force equality or conflate them.

## Payload and schema registry

`event_type` and `schema_version` are required non-empty exact strings without
surrounding ASCII whitespace. `payload` is a required `google.protobuf.Any`.
For this Draft, the boundary set is exactly HT (`U+0009`), LF (`U+000A`), VT
(`U+000B`), FF (`U+000C`), CR (`U+000D`), and space (`U+0020`). Non-ASCII code
points such as NBSP and EM SPACE are opaque content; no runtime Unicode trim or
normalization is permitted. Signature algorithms and coordinate frames use the
same rule.

Ledger acceptance requires an exact registry match on:

```text
(event_type, payload.type_url, schema_version)
```

`SchemaRegistryEntry.event_type` makes the semantic binding explicit; it is not
inferred from `Any.type_url`. Aliases, version fallback, and payload guessing
are forbidden. Exactly one registration may claim a triple: zero matches return
`UnregisteredSchema`, while multiple matches make the registry configuration
invalid before any event or payload callback is processed. Registry resolution
must select a descriptor-aware or otherwise exact bounded validator.
That validator decodes the raw `Any.value` bytes and applies schema-specific
rules before the outer wrapper can be constructed. An empty Any value may still
be a valid default instance only if that exact registered schema and validator
permit one.

`SchemaAdmission` compiles one in-process immutable registration snapshot. Each
registration supplies the exact descriptor SHA-256 and the SHA-256 of an ordered
validator/version/configuration manifest. Successful validation returns receipt
format 1 with five fixed SHA-256 fields:

- admission-profile manifest;
- sorted registry snapshot;
- selected schema entry, binding the exact three-part key and its two artifact
  digests;
- descriptor set; and
- validator manifest.

The profile and bundled EvidenceObject validator manifests live under
`config/event-admission/` and `config/schema-registry/`. Hash preimages, domains,
the independent known vector, and task ownership are normative in
[`EMP-RFC 0000`](../rfcs/0000-event-envelope-admission.md). Receipt diagnostics
redact every digest. These digests identify declared artifact bytes; they are
not compiled-binary attestation or proof that a privileged registration is
honest. M1-002 adds the non-optional integrity result;
M1-003/M1-004 own atomic persistence of both receipts with exact event wire.

The exact bounded schema key remains available to error handlers for recovery or
quarantine routing. Default `Debug` and `Display` output redacts those
attacker-controlled strings and emits only stable error families and bounded
byte-length metadata; event type, schema version, and type URL must not become
raw log text or metric labels.

The product protocol allows site policy to reject, quarantine, or retain an
unknown schema without projection. That does not make it a valid accepted
event: the validation boundary returns `UnregisteredSchema`, and a quarantine
path may retain the original untrusted bytes and reason separately.

## Evidence selectors, privacy, and retention

An envelope carries at most 256 evidence references. Each requires a UUIDv7
evidence ID. End time or end frame requires its corresponding start, and an end
cannot precede its start. A whole-object reference may omit all bounds.
Two-dimensional and three-dimensional regions are mutually exclusive;
coordinates must be finite, extents ordered, and a 3D region must name a
non-empty coordinate frame without surrounding ASCII whitespace. The outer
`EvidenceReference.coordinate_frame` is optional and ASCII-boundary-stable.
When it and a nested `Region3D.coordinate_frame` are both present, they must be
byte-for-byte equal; conflicting frame claims are rejected. Evidence-reference
order is content-significant and is never reordered after integrity metadata
exists.

Across `evidence_refs[].metadata`, the candidate admits at most 4,096 map-entry
or list-value nodes and at most 32 recursively nested `Struct`/`ListValue`
containers. The wire boundary enforces these aggregate limits before typed
decode, and `validate_event` enforces the same limits for an already-constructed
message before recursive size calculation. Unknown Protobuf groups are limited
to 32 nested groups at the wire preflight boundary. Registered payload
validators receive the same default depth and collection budget;
payload-specific schemas may enforce stricter limits.

`privacy_class` and `retention_class` are required known enum values;
`UNSPECIFIED` and unknown future numeric values are rejected by this admission
contract. They control independent concerns: privacy governs visibility and
routing, while retention governs lifecycle. Neither silently defaults from the
registry after the event has been constructed.

## Immutable content projection

The content projection preserves fields 1 through 17 and 20 through 21 exactly
and clears only:

- field 18, `content_hash`; and
- field 19, `signature`.

In particular, `recorded_at`, all evidence-reference ordering, causal-parent
ordering, privacy, and retention are content. Compression, batch hashes, RPC
headers, queue offsets, retry counts, and later Hub receipt timestamps are
transport metadata outside the envelope and outside this projection.

This field-membership rule avoids hash self-reference and preserves the M0-005
golden fixture. It is not a claim that ordinary deterministic Protobuf encoding
is a universal canonical format. The bounded M1-002 candidate in the
[`proposed event-integrity profile`](../rfcs/proposed-event-integrity-profile.md)
instead uses a handwritten schema-specific encoder. It orders known outer
fields explicitly, uses shortest varints, sorts `Struct` keys by UTF-8 bytes,
defines finite/zero floating-point behavior, rejects unknown or duplicate outer
wire, and binds registered `Any.value` payload bytes opaquely and exactly. The
proposal remains `Draft`; it is not accepted EMP semantics.

Typed decode/re-encode is not lossless forwarding. The original validated wire
must remain available. Any typed mutation creates new content and requires new
integrity metadata; it cannot reuse the old hash or signature.

At this schema-validation stage, a signature is structurally valid only when a
32-byte `content_hash` is also present. M1-001 still does not hash a Prost
re-encoding. The M1-002 integrity candidate consumes that schema wrapper,
requires exact outer wire to match its profile encoder, and returns an owning
schema-plus-integrity wrapper.

The bounded M1-002 Rust continuation compiles exact bytes for Draft profile
`engram.event-source-admission/draft-m1-002-v1`, then consumes the schema
wrapper and returns a non-forgeable `SourcePolicyMatchedEventEnvelope`. It
requires an exact tenant/site/source/optional-robot registration, derives key
identity from the configured Ed25519 public key, rejects ambiguous source or
key reuse, performs strict integrity verification before exposing lifecycle
state, applies the immutable key lifecycle and half-open validity interval, and
only then grants the exact event-type capability. Capabilities follow the
EventEnvelope exact-text rule, including opaque non-ASCII content and a literal
asterisk. Matching is exact, so the asterisk has no wildcard semantics. The returned wrapper exposes only upstream event
proofs plus a receipt bound to the policy SHA-256 and monotonic epoch; it does
not expose the multi-source registry bytes. Revoked and compromised keys fail
closed under the evaluated snapshot. Before authentication succeeds, unknown
source bindings, unknown key IDs, and malformed or invalid signatures all
return the same non-disclosing source-authentication error. Lifecycle and
capability errors are available only for an authenticated event.

That implementation remains a Draft evaluator, not an activated trust store or
ledger-eligibility proof. M1-003 must atomically compare the receipt digest and
epoch with current authenticated policy; a stale or unapproved match must fail
before append. It grants neither truth nor physical-action Authority. M0-011
supplies its threat-model dependency rather than owning source/key authority;
snapshot issuance/signing/distribution still requires an accepted operational
decision, and replay plus persistence remain M1-003/M1-004 work.

## Draft edge-ledger storage candidate

The bounded M1-003 Rust candidate adds a namespaced SQLite schema and accepts
only `SourcePolicyMatchedEventEnvelope`; the caller-assembled raw-event append
seam is removed. `EdgeLedger::open` is the production-shaped mode and append
fails closed because no authenticated active-policy authority exists.
`open_local_candidate` plus `append_local_candidate` is a separate,
explicitly `local-development-only` path for the unapproved fixture. Its
result cannot be treated as authenticated policy activation or task
completion.

The local path uses verified WAL mode, `synchronous=FULL`, a bounded busy
timeout, and one `BEGIN IMMEDIATE` transaction to compare the candidate policy
digest and epoch, classify an exact duplicate, insert the immutable row, and
commit before constructing an acknowledgement. Freshness precedes duplicate
handling. A duplicate requires the same event ID, robot/boot/sequence tuple,
and exact signed wire. Identity reuse with different immutable bytes fails
closed. Update, delete, `INSERT OR REPLACE`, and upsert mutation paths are
guarded at the schema boundary.

Open performs a bounded SQLite `quick_check(1)`, and the ledger exposes an
explicit passive-checkpoint status seam with busy, WAL-frame, and checkpointed-
frame counts. Reads return a typed admission scope; localhost CLI and HTTP
projections serialize it as `LOCAL_DEVELOPMENT_ONLY` beside every stored event
and append result.

Each row stores the exact original signed Protobuf, the full indexed envelope
projection, the local-only admission scope, policy digest and epoch, and three
versioned receipts. Candidate receipt bytes are:

- schema: `u8 format || five SHA-256 digests` (161 bytes);
- integrity: `u8 format || three SHA-256 digests || key_id[16] || i64 seconds
  big-endian || u32 nanos big-endian` (125 bytes); and
- source policy: `u8 format || policy SHA-256 || u64 epoch big-endian || u8
  lifecycle` (42 bytes), with lifecycle values Active=1, Retired=2, Revoked=3,
  and Compromised=4.

Integrity and source-policy profile strings are stored separately. Public
diagnostics redact exact wire, identifiers, profiles, policy identity, and
receipt bytes. Full-domain unsigned source sequences and policy epochs use
fixed-width 20-digit text because SQLite integers are signed 64-bit.

This is not a released cross-node receipt or migration contract. Existing
lossy `edge_events` prototype databases fail closed because missing receipts
cannot be invented. M1-004 must coordinate any Hub representation. A process
kill after local acknowledgement, two-writer idempotency, logical
`SQLITE_FULL`, stale candidate rotation, full-`u64` order, and direct SQL
mutation paths have focused candidate tests; power-loss, real filesystem
ENOSPC, stress, and authenticated production-policy freshness remain later
acceptance work.

The direct SQLite stack is pinned to `rusqlite 0.39.0` with `bundled` and
`fallible_uint`, resolving `libsqlite3-sys 0.37.0` and SQLite 3.51.3. This is the
smallest upstream Rust release line bundling SQLite's fix for the documented
WAL-reset writer/checkpointer race; SQLite 3.50.2 in the prior pin is within the
upstream-declared likely affected range. See SQLite's
[WAL-reset notice](https://www.sqlite.org/wal.html#the_wal_reset_bug) and
[3.51.3 release log](https://sqlite.org/releaselog/3_51_3.html). Concurrent
append is tested only after deterministic schema/policy initialization; first-
open contention is not part of the writer race proof.
