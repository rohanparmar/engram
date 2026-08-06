# EMP-RFC 0000: EventEnvelope admission and immutable-content semantics

- **Status:** Draft
- **Authors:** Rohan Parmar (proposal owner)
- **Created:** 2026-08-05
- **Discussion:** [rohanparmar/engram#7](https://github.com/rohanparmar/engram/pull/7)
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes production admission semantics for the current unreleased
`engram.v1.EventEnvelope` draft. It standardizes:

- an inclusive 1,048,576-octet limit on each decompressed serialized envelope,
  checked before Protobuf decode;
- raw RFC 9562 UUIDv7 for public durable object identifiers, while keeping trace
  and HLC node identifiers in distinct domains;
- explicit `source_sequence` presence, coupled to the robot ID/boot tuple while
  retaining zero as a valid first sequence;
- producer, first-durable-recorder, and later Hub receipt-time ownership;
- exact `(event_type, type_url, schema_version)` payload registration with a
  unique match, bounded payload validator, redacted diagnostics, and a separate
  untrusted quarantine boundary for unknown schemas;
- canonical ordering and validation of at most 256 causal-parent identifiers;
- at most 256 evidence references, 4,096 aggregate metadata nodes, and 32
  recursive metadata containers per envelope;
- structural evidence-reference and coordinate-frame consistency, trace,
  integrity-metadata, privacy, and retention validation; and
- immutable-content field membership: fields 1–17 and 20–21 are content, while
  fields 18 `content_hash` and 19 `signature` are cleared to avoid
  self-reference.

The proposal adds the backward-compatible field
`SchemaRegistryEntry.event_type = 10` so the semantic binding is explicit. It
does **not** change any existing field number, wire type, enum number, package,
service, or frozen M0-005 fixture byte. It does not publish EMP v1, choose the
production canonical byte representation, select hashing or signature suites,
approve keys, deploy a schema registry, or implement a durable event ledger.
Those remain in their owning tasks.

This document is a proposal only. Until the RFC process is completed and a
non-conflicted maintainer records acceptance, the accompanying M1-001 code and
protocol text are implementation-review material, not accepted EMP semantics.

## Motivation

The product specification requires every event to carry identifiers, source
sequence, observed and recorded times, uncertainty, HLC, registered event and
payload types, causal parents, evidence references, trace, integrity metadata,
privacy, and retention. It also requires a maximum envelope size, but supplies
no numeric value.

The M0-004 draft materialized those fields without production validation
semantics. M0-005 froze one interoperable 901-byte event and a 757-byte content
projection, but explicitly limited its rules to one map-free, known-only test
profile. In particular, M0-005 deferred production time ownership, general
event validation, canonical content semantics, and unknown-field behavior.

M1-001 must resolve those gaps before M1-002 can implement portable integrity
and before M1-003/M1-004 can durably accept events. The candidate implementation
made public semantic choices while filling the gaps:

1. it selected 1 MiB despite the numeric source gap;
2. it selected 256 causal parents, 256 evidence references, 4,096 metadata
   nodes, and 32 nested metadata containers despite absent source values;
3. it made causal-parent ordering an admission invariant;
4. it made event type part of an explicit three-part registry binding and
   required the registration to validate payload bytes;
5. it narrowed unknown-schema behavior at canonical acceptance;
6. it generalized the golden profile's content field membership;
7. it assigned first-durable-recorder ownership to `recorded_at`;
8. it made duplicate exact registry entries a fail-closed configuration error
   and redacted schema-key strings from every default debug/error surface;
9. it made an outer evidence coordinate frame agree with a nested 3D frame when
   both are present;
10. it coupled explicit `source_sequence` presence to the robot identity tuple;
    and
11. it defined surrounding whitespace as a fixed ASCII set rather than a
    runtime-dependent Unicode trim operation.

Those choices affect producers, relays, validators, ledgers, hashes, replay,
and compatibility. Under `GOVERNANCE.md`, `CONTRIBUTING.md`, and
`docs/decisions.md`, an engineering ledger or task report cannot authorize
them. A public RFC is therefore required even though the wire change is
additive, the frozen event stays compatible, and EMP remains unreleased.

### Source gaps

The following facts are absent or intentionally unresolved in the supplied
machine and prose sources:

- the maximum envelope byte value and whether it is globally fixed or
  site-configurable;
- maximum causal-parent/evidence-reference counts and recursive metadata
  node/depth limits;
- a production canonicalization algorithm for maps, `Struct`, floating point,
  unknown fields, duplicate wire fields, and embedded `Any` payloads;
- whether causal parents are an ordered list or a set with canonical ordering;
- precise quarantine storage, retention, promotion, and replay rules for
  unknown schemas;
- how `event_type` maps to registered payload schemas and whether one payload
  schema may authorize multiple semantic event types;
- whether duplicate exact registry keys are invalid configuration and which
  evidence coordinate-frame field is authoritative when both are present;
- whether robot sequence presence is coupled to the robot identity tuple, and
  whether generated APIs should expose explicit presence;
- the portable definition of surrounding whitespace for protocol strings;
- production signature-profile requirements and key lifecycle; and
- a released EMP version-negotiation boundary.

This RFC exposes those gaps rather than attributing invented answers to the
source specification.

## Detailed design

### 1. Admission sequence and envelope-size boundary

An accepting edge or Hub path performs these operations in order:

1. enforce the containing transport's compressed and decompressed batch limits;
2. isolate the exact serialized bytes for each `EventEnvelope`;
3. reject any envelope longer than 1,048,576 octets before Protobuf decode;
4. preflight bounded repeated fields and recursive evidence metadata without
   allocating the typed message;
5. decode a typed view while retaining the exact original bytes;
6. apply structural checks and invoke the bounded validator registered for the
   exact event/payload schema triple;
7. apply the active integrity/source-profile checks defined by M1-002; and
8. only then attempt an idempotent durable ledger append.

Exactly 1,048,576 octets is accepted by the size boundary. The measurement is
the individual decompressed serialized envelope, including unknown and
duplicate wire fields. Compression ratio, gRPC message size, event-batch count,
evidence-upload size, and stored media size are independent limits.

Oversized envelopes are rejected without partial decode, truncation, projection,
or canonical ledger write. High-bandwidth media belongs in the evidence store,
not in an oversized event payload.

The same pre-decode boundary rejects more than 256 causal parents, more than
256 evidence references, more than 4,096 aggregate map-entry/list-value nodes
across `evidence_refs[].metadata`, or more than 32 recursively nested
`Struct`/`ListValue` containers. Validation of an already constructed typed
message applies the same limits. These exact values are proposals requiring RFC
approval, not values recovered from the product specification.

For a caller-constructed typed message, recursive collection limits are checked
before any recursive encoded-size traversal. The size calculation is therefore
performed only after metadata depth and node count are proven bounded. Unknown
wire groups are limited to 32 levels during allocation-free preflight.

### 2. Identifier domains

The following public durable object fields contain raw 16-byte RFC 9562 UUIDv7
values:

- `event_id`;
- `tenant_id`;
- `site_id`;
- `source_actor_id`;
- present `robot_id` and `robot_boot_id`;
- every `causal_parent_ids` element; and
- every `evidence_refs[].evidence_id`.

ULIDs, text UUIDs, presentation prefixes such as `evt_`, arbitrary UUID
versions, and personal-name-derived identifiers are invalid in those fields.
Presentation prefixes remain a UI/log concern.

`robot_id`, `robot_boot_id`, and `source_sequence` are all absent for a non-robot
source. For a robot source, both IDs are valid UUIDv7 values and
`source_sequence` is present. Any partial tuple is invalid.

`trace_id` is a required non-zero 16-byte distributed-trace identifier and is
not interpreted as a UUID. HLC `node_id` is required non-empty opaque bytes and
is not interpreted as a UUID. Content hashes, schema descriptor hashes,
signature key IDs, and signature bytes remain in their own byte domains.

### 3. Source sequence and stateful idempotency

`source_sequence` is a proto3 `optional uint64` monotonic within a robot
boot/session. Explicit zero is a valid first value and is distinct from absence.
Stateless validation couples presence to `robot_id` and `robot_boot_id` as
described above.

Stateless envelope validation checks the robot tuple shape but cannot prove
monotonicity. M1-003 and M1-004 must transactionally enforce unique `event_id`
and `(robot_id, robot_boot_id, source_sequence)` and return duplicate/gap
results without creating duplicate effects.

### 4. Time and HLC ownership

The source producer sets `observed_at` to when it says the event happened and
sets `clock_uncertainty_ms`. Validators preserve those values through clock
skew rather than silently correcting source history.

The component that first durably records the immutable event sets
`recorded_at` exactly once before integrity metadata is computed:

- for an offline edge event, this is the successful local durable commit;
- for a direct Hub producer, this is the Hub's initial ledger commit.

A later Hub receipt, queue time, replication time, database-ingestion time, or
projection time is transport/operational metadata stored separately. A relay
must not rewrite `recorded_at`.

`observed_at`, `recorded_at`, and any present signature time must be valid
Protobuf timestamps. The validator does not require `recorded_at >= observed_at`
because the clock and uncertainty domains may differ. Both retain nanosecond
wire precision; adapters that cannot round-trip it must reject or store a
lossless representation.

Every envelope requires an HLC with signed physical milliseconds, unsigned
logical counter, non-empty node ID, and unsigned source-clock uncertainty. The
HLC uncertainty and the envelope uncertainty are distinct and need not be
equal.

### 5. Event type, schema version, and payload registry

`event_type` and `schema_version` are required exact non-empty strings without
surrounding ASCII whitespace. `payload` and its `Any.type_url` are required.
For this Draft, surrounding whitespace is exactly ASCII HT (`U+0009`), LF
(`U+000A`), VT (`U+000B`), FF (`U+000C`), CR (`U+000D`), or space (`U+0020`) at
either edge. Non-ASCII code points, including NBSP and EM SPACE, are ordinary
content and are never trimmed or normalized. Signature algorithm and coordinate
frame strings use the same fixed boundary rule.

Canonical ledger acceptance requires an exact registry match on:

```text
(event_type, payload.type_url, schema_version)
```

The proposal adds `SchemaRegistryEntry.event_type = 10`; a registry never
infers this binding by comparing `event_type` with the message name in
`Any.type_url`. Aliases, version fallback, inference from payload bytes, and
guessing are forbidden.

Exactly one registration may match the requested triple. No match returns an
unregistered-schema result; more than one match returns an ambiguous/duplicate
registration result before any validator runs. Registration administration is
responsible for persistent uniqueness, while the candidate's static registry
adapter independently detects duplicates rather than selecting the first entry.

Resolution alone is insufficient. The exact registration supplies a
descriptor-aware or otherwise exact validator that decodes the raw `Any.value`
bytes under a bounded depth/collection policy and applies schema-specific
rules. Only that callback's success produces a schema-validated wrapper. The
embedded value may be empty only if the exact registered schema and validator
permit its default instance. This stage still does not verify content hashes,
signatures, source trust, authorization, or durable append.

Typed errors may retain the exact bounded schema key for programmatic recovery
and quarantine routing, but default `Debug` and `Display` formatting must not
emit its attacker-controlled strings. Stable diagnostics expose an error family
and bounded byte-length metadata only; raw event types, versions, and type URLs
must not become log text or metric labels.

An unknown schema returns a typed unsupported/unregistered-schema result and is
not accepted into the canonical event ledger or projected. Site policy may:

- reject and discard it under audited policy; or
- retain the exact bounded wire in a physically/logically separate quarantine
  with an untrusted status and reason.

Quarantine is not canonical acceptance. Quarantined bytes cannot produce
beliefs, authorization inputs, content trust, or duplicate-safe durable
sequence acknowledgement until a registered schema and integrity profile
validate them. Promotion, if permitted by the accepted design, must be an
auditable revalidation and append operation that preserves the original bytes
and original event identity.

### 6. Causal parents and evidence references

An envelope carries at most 256 causal parents. Each is a UUIDv7, cannot equal
the event's own ID, appears once, and is transmitted in strictly increasing
unsigned bytewise lexicographic order. Admission rejects duplicates or
out-of-order values rather than sorting an already signed event. This treats
causal membership as set-like while giving producers one stable outer ordering.

An envelope carries at most 256 evidence references. Their order remains
content-significant and is not normalized. Each reference requires a UUIDv7
evidence ID. Whole-object references may omit all selectors. For bounded
selectors:

- an end time requires a start time and cannot precede it;
- an end frame requires a start frame and cannot precede it;
- 2D and 3D regions are mutually exclusive;
- all region coordinates are finite;
- extents are non-negative/ordered; and
- a 3D region names a non-empty coordinate frame without surrounding ASCII
  whitespace.

The outer `EvidenceReference.coordinate_frame` is optional and, when present,
has no surrounding ASCII whitespace. A nested `Region3D.coordinate_frame`
remains required. If both fields are non-empty, they must be byte-for-byte
equal; admission rejects conflicting frame claims rather than choosing one
silently.

Across `evidence_refs[].metadata`, at most 4,096 map-entry/list-value nodes and
32 recursively nested `Struct`/`ListValue` containers are admitted. The counts
are aggregate across the envelope rather than reset per reference. The
pre-decode scanner and typed validator use the same node/depth model.

Payload schemas and later evidence-catalog validation may impose additional
kind-specific constraints. Envelope validation does not claim evidence exists,
is authorized, or has a matching content hash.

### 7. Trace, integrity metadata, privacy, and retention

`trace_id` is exactly 16 non-zero bytes. Before integrity metadata is added,
`content_hash` is empty; once present, it is exactly 32 bytes. A present
signature requires that 32-byte hash and has non-empty algorithm, key ID,
value, and a valid signed time. M1-002 defines permitted algorithms, keys,
trust, rotation, revocation, and profiles.

`privacy_class` and `retention_class` must be known non-`UNSPECIFIED` enum
values. They are independent: privacy controls visibility/routing and retention
controls lifecycle. An accepting path cannot silently substitute schema-registry
defaults after an immutable event is constructed.

### 8. Immutable-content projection

The production content projection preserves the typed values and ordering of:

- fields 1 through 17; and
- fields 20 and 21.

It clears only:

- field 18, `content_hash`; and
- field 19, `signature`.

This prevents hash self-reference and preserves the M0-005 golden profile.
`recorded_at`, causal-parent order, evidence-reference order, privacy, and
retention remain content. Compression, batch hashes, RPC headers, retry counts,
queue offsets, and later receipt timestamps are outside the envelope and not
content.

This RFC fixes field membership only. It does not declare ordinary
deterministic Protobuf serialization to be a universal canonical byte format.
M1-002 must specify the production canonical byte representation, including
maps, `Struct`, floating point, duplicate fields, unknown fields, and embedded
`Any` payloads, under its own required acceptance evidence.

### 9. Lossless forwarding and typed mutation

Admission retains the exact bounded input bytes alongside the typed view. A
relay that makes no semantic change forwards those original bytes under the
applicable trust policy. It must not claim that Prost or another typed
decode/re-encode preserves unknown fields or duplicate encoding choices.

A typed mutation creates new event content. It requires a new event identity as
applicable, revalidation, recomputed content hash, and a new signature. Old
integrity metadata cannot be reused.

## Compatibility

### Wire and generated clients

The proposal appends `SchemaRegistryEntry.event_type = 10` and changes
`EventEnvelope.source_sequence = 7` from implicit proto3 scalar presence to
explicit `optional` presence without changing its field number or wire type.
The candidate sequence-2 descriptor SHA-256 is:

```text
03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416
```

The exact 11-file source-tree receipt is
`13442e11f27e0f8a53f17c2f7b69826e586adfd0b44bcdebaa2ace3e668bc5aa`.
All pinned language bindings regenerate for the additive registry field,
explicit scalar presence, or comments. The source-sequence generated API changes
to a presence-aware surface, but its varint wire encoding is unchanged. Older
readers ignore field 10 and existing registry messages remain decodable, but an
empty event-type binding is invalid under this proposal and requires migration
before acceptance. The frozen 901-byte event and 757-byte content fixture
already encode nonzero source sequence and remain byte-compatible.

The repository's immutable-base Buf FILE policy classifies implicit-to-explicit
scalar presence as a cardinality break even though the wire type is unchanged.
The full `proto-check` therefore stops at that comparison against
`678c99495c47923d3388eebcf3b800cba4485043`. Source/generator policy, descriptor
build and binding, manifest history, syntax, byte-idempotence, reservation
checks, and negative controls pass separately. Accepting the generated-API break
or revising this proposal is an explicit RFC compatibility decision, not a gate
to bypass.

### Behavioral compatibility

The admission behavior is stricter. Existing writers may be rejected if they:

- emit more than 1 MiB per decompressed envelope;
- exceed the proposed causal/evidence/metadata count or nesting limits;
- use non-UUIDv7 durable IDs;
- send only one member of the robot identity tuple;
- omit required typed message fields or classifications;
- send duplicated or noncanonical causal-parent order;
- use an unregistered exact event-type/payload-type/schema-version triple or a
  payload that fails its registered validator, or configure duplicate exact
  registry entries;
- send invalid evidence ranges, non-finite geometry, or conflicting coordinate
  frames; or
- send malformed trace/integrity metadata, including a signature without a
  content hash.

Because EMP is `DRAFT_NOT_RELEASED`, this does not break a published stable
version. It is still a public semantic change and must not merge merely because
Buf reports wire compatibility.

### Version negotiation and failure behavior

M12-001 owns the first released EMP version-negotiation contract. Until then,
the draft admission profile must be explicit in configuration and diagnostics.
Unsupported semantics fail closed with typed errors; callers must not retry a
deterministic invalid event indefinitely.

Quarantine and rejection do not acknowledge canonical durable append. Batch
responses preserve per-event status and the highest truly durable source
sequence. A client can upload a supported schema/config update and retry only
through the accepted revalidation path.

### Storage compatibility

M1-001 adds no database migration. The existing normalized M0-007 event rows do
not preserve full raw envelope bytes, unknowns, nanoseconds, or repeated-field
order and therefore cannot claim lossless replay. M1-003 and M1-004 must store
the original Protobuf bytes plus indexed fields through forward migrations or
new edge schema.

No existing accepted event is rewritten or backfilled from a lossy projection.

## Security, privacy, and safety

The pre-decode size, repeated-count, metadata-node, metadata-depth, and unknown
group-depth bounds limit direct allocation and stack-amplification surfaces.
Raw size counts unknown fields that a typed decoder might discard. Batch
decompression must also have independent anti-zip-bomb limits; these envelope
bounds are not sufficient transport defense.

Constructed typed messages apply metadata count/depth checks before Prost's
recursive encoded-size traversal. This prevents an over-depth caller-built tree
from reaching that traversal before the validator returns a resource error.
Dropping an arbitrarily deep generated message remains the constructing caller's
responsibility and is not a wire-admission path.

Exact three-part schema lookup prevents attacker-controlled payload bytes from
being interpreted under a guessed or fallback descriptor. The registration's
validator must bound decode resources as well as check the decoded schema;
returning success without decoding the payload is non-conforming. Quarantine
must isolate untrusted bytes, disable projection/model/authorization use,
enforce retention and tenant scope, and expose auditable promotion. Schema
registration itself is a privileged, versioned operation outside M1-001.
Duplicate exact registrations fail closed in the static candidate adapter, but
the callback trait cannot make an arbitrary external registry implementation or
validator honest; deployed registry storage, uniqueness constraints, validator
catalogs, and rollout policy remain later integration work.

Canonical causal ordering and immutable-content membership reduce equivalent
outer-message representations that could otherwise create divergent hashes or
duplicate identity. They do not replace M1-002 canonicalization or signature
verification.

Required privacy and retention values prevent a zero/unknown enum from silently
defaulting into a more permissive route. Exact original-wire retention can
contain sensitive payloads and unknown fields; storage, visibility, deletion,
legal hold, and quarantine lifecycle must enforce the event's tenant/site and
accepted policy. Telemetry must never log payload bytes, personal identifiers,
signatures, or unrestricted URIs.

This proposal does not change authorization order, deny dominance, authority
epochs, policy evaluation, or physical-action permission. An admitted event is
history, not truth or authorization. Models cannot use quarantine or accepted
events to bypass validation/adjudication. No physical effect is authorized by
this RFC.

Required review domains are at least protocol/domain, compatibility, security,
privacy/retention, and edge/Hub ledger operations. The maintainer must identify
the actual reviewers in the RFC discussion. No reviewer or human approval is
claimed in this draft.

## Validation and observability

RFC acceptance requires review evidence that every normative choice and source
gap is resolved or explicitly deferred without contradiction. Implementation
acceptance remains separate and requires:

- positive admission of the frozen golden wire;
- byte-exact original-wire retention;
- byte-exact preservation of the golden immutable-content projection;
- exact event-type/payload-type/schema-version mismatch rejection and decoded
  payload schema failure;
- required-ID and UUIDv7 negative tests;
- robot/sequence presence tuple, timestamp, HLC, trace, classification,
  signature-shape, causal ordering, evidence interval, geometry, and
  non-finite-value negatives;
- exactly-at-limit acceptance and over-limit rejection on raw wire before
  decode and on newly constructed typed events;
- causal/evidence count plus aggregate metadata node/depth limit tests at and
  over the boundary, including registered payload-resource rejection;
- direct unknown-group depth 32/33 coverage, a constrained-stack constructed
  metadata regression, duplicate-registry rejection, borrowed-key and
  registration debug redaction, fixed ASCII-boundary behavior, redacted
  schema-key error formatting, and coordinate-frame conflict rejection;
- unknown-field size accounting and lossless-forwarding tests;
- generated-source idempotence and immutable descriptor-history checks;
- cross-language M0-005 conformance; and
- later M1-003/M1-004 transaction tests proving invalid/quarantined events do
  not advance durable source acknowledgement.

The current M1-001 port contains 26 focused Rust tests covering the named error
families, payload decoding, redacted diagnostics, raw-wire retention, immutable
projection, registry ambiguity, coordinate frames, and resource boundaries.
Focused Rust tests, strict Clippy, locked workspace tests, docs, root lint, and
four-language conformance pass on provisional closeout base
`678c99495c47923d3388eebcf3b800cba4485043`. Cargo.lock, generated bindings,
the generated manifest, and the sequence-2 descriptor reproduce byte-for-byte
with the pinned tools. Every separable Protobuf stage passes, but the full gate
correctly rejects the proposed implicit-to-explicit presence API change as
described above. These results must be repeated after the final PR #18 head is
integrated and on any later review head. Even complete implementation evidence
cannot substitute for RFC acceptance.

Operational implementations should emit tenant-safe metrics by stable error
code for accepted, rejected, quarantined, oversized, malformed,
unregistered-schema, and ambiguous-registration outcomes. Size histograms use
bounded buckets. Schema type, event type, actor, tenant, site, trace, URI,
payload, and raw error details must not become unbounded or sensitive metric
labels. Logs return a safe error code and trace correlation without payload or
raw schema-key strings. M0-009 owns shared telemetry conventions.

Replay validation must be able to show which admission profile, schema entry,
integrity profile, and validator versions accepted an event. An unknown schema
promotion records its original quarantine receipt and exact revalidation
evidence. The current `SchemaRegistry` callback returns only success/failure and
`SchemaValidatedEventEnvelope` deliberately carries no registry snapshot,
descriptor hash, validator version, admission profile, or integrity profile.
It is therefore a schema-stage value, not a durable admission receipt. The
bounded receipt schema and identifier formats remain an implementation blocker
that must be resolved in this RFC or explicitly assigned to an owning task
before M1-001 can be accepted.

## Migration

### Governance and merge order

1. Continue public review in
   [pull request #7](https://github.com/rohanparmar/engram/pull/7).
2. Have a maintainer assign the next permanent EMP-RFC number and required
   reviewers.
3. Resolve all blocking questions and record an explicit maintainer decision.
4. Only after acceptance, update M1-001 implementation/docs to reference the
   accepted RFC and satisfy its final obligations.
5. Run all local and CI acceptance gates on the exact implementation head.
6. Merge the accepted RFC and implementation in the reviewed order; do not mark
   M1-001 `DONE` before both governance and implementation evidence exist.

The RFC may be reviewed with the implementation candidate to test feasibility,
but code does not make the RFC accepted and a Draft RFC does not make code
mergeable as final EMP semantics.

### Runtime rollout

After RFC acceptance:

1. provision exact schema-registry entries and producer-side validation;
2. run bounded shadow validation on non-production/public-test fixtures and
   tenant-safe counters to identify incompatible producers;
3. update edge and direct-Hub producers to canonical causal ordering and the
   size boundary;
4. enable reject/quarantine behavior before enabling any projection from new
   producers;
5. deploy M1-003/M1-004 storage that retains exact wire before durable
   acknowledgement; and
6. enable M1-002 integrity enforcement only with accepted canonicalization and
   key policy.

No lossy database backfill is permitted. Existing accepted history remains
immutable. If a draft producer is incompatible, repair the producer and append
new valid events rather than rewriting accepted events.

### Rollback

Before RFC acceptance or merge, revert the M1-001 candidate and temporary draft
receipt together. No external state has been created.

After acceptance, implementation rollback may return services to the last
compatible version during an incident, but it cannot rewrite accepted events
or silently adopt semantics contrary to the accepted RFC. A permanent semantic
change or supersession requires another RFC. Quarantined bytes remain isolated
and governed by their recorded retention policy during rollback.

## Alternatives

### Use the transport's default message limit

Rejected in the proposal because transport defaults vary by runtime and cover
whole RPC messages rather than individual decompressed envelopes. They do not
give cross-language event semantics or protect batch decomposition.

### Choose 256 KiB or 4 MiB

Both are credible. 256 KiB further constrains edge memory but may push moderate
typed metadata out of line. 4 MiB aligns with a common gRPC default but leaves
less headroom for batching and encourages evidence in payloads. The current
1 MiB proposal is a conservative midpoint, not benchmark-derived evidence; the
maintainer must approve or revise it.

### Make the limit site-configurable

Rejected in the proposal for canonical admission because the same event could
be valid at one site and invalid at another, complicating sync, replay, and
content trust. Sites may negotiate stricter transport/batch limits, but raising
the canonical per-envelope maximum would require protocol-version semantics.

### Rely on the 1 MiB bound without collection/depth caps

Rejected in the proposal because a bounded byte string can still encode many
small repeated messages or deeply nested containers, amplifying allocations
and recursion before semantic rejection. The proposed counts are conservative
design values, not benchmark-derived proof; reviewers may revise them while
preserving an explicit pre-decode policy.

### Register only payload type URL and schema version

Rejected because two semantic event types can intentionally share one payload
message while requiring different authorization, validation, projection, or
retention treatment. Inferring semantic equality from the Protobuf message name
would collapse that distinction. A separate many-to-many binding message is a
credible wire alternative to the proposed singular field and remains an RFC
review choice.

### Accept ULIDs or any UUID version

Rejected because the product specification already selects binary UUIDv7 for
public durable identifiers. Multiple domains weaken validation and sorting
consistency. Trace and HLC node identifiers remain explicitly separate.

### Preserve causal-parent insertion order

Credible and unresolved. It preserves author intent and avoids rejecting
existing writers, but semantically equivalent parent sets can receive different
content hashes. The current proposal selects sorted unique UUID bytes. An
alternative accepted RFC could instead declare order semantic or canonicalize
only inside M1-002; reviewers must decide before acceptance.

### Sort causal parents during admission

Rejected because sorting after an event is signed mutates content and can hide
a producer bug. Producers should emit canonical order before integrity metadata;
admission should validate rather than rewrite.

### Accept unknown schemas directly without projection

Rejected in the proposal because it treats unvalidated bytes as canonical
durable events and can advance source acknowledgement before the system can
interpret or validate them. The product specification mentions this policy,
so narrowing it to separate quarantine is a substantive choice requiring
explicit compatibility/security review.

### Hash exact raw wire, including integrity fields

Rejected due to hash/signature self-reference and encoding malleability. Raw
wire remains the lossless forwarding/storage artifact; a separately defined
content projection feeds M1-002 canonicalization.

### Exclude or rewrite `recorded_at`

Rejected in the proposal because the golden edge-durable vector already treats
it as content and replay needs the first durable record time. A later Hub receipt
is useful operational data but belongs outside immutable content.

### Keep implicit proto3 scalar presence for `source_sequence`

Rejected in the proposal because it collapses absent with explicit zero and
permits a non-robot event to carry an indistinguishable sequence value. The
unreleased Draft instead uses proto3 `optional`, couples presence to the robot
tuple, and retains zero as a valid first sequence. The frozen fixture already
encodes a nonzero sequence, so its bytes do not change.

## Unresolved questions

1. Does the maintainer accept the global 1 MiB inclusive maximum, or require a
   different evidence-backed value?
2. Does the maintainer accept the 256 causal-parent, 256 evidence-reference,
   4,096 metadata-node, and 32 metadata-container limits and their aggregate
   counting model, or require benchmark-backed alternatives?
3. Are causal parents normatively a sorted set, an ordered list, or a set
   canonicalized only by M1-002?
4. Does canonical acceptance always reject unknown schemas, and what exact
   storage, retention, acknowledgement, promotion, and replay semantics govern
   quarantine?
5. Does the maintainer accept the exact three-part registry key and additive
   singular `SchemaRegistryEntry.event_type = 10`, unique-match/duplicate-error
   rule, and redacted default diagnostics, or require a separate many-to-many
   event-type/schema binding?
6. Is first-durable-recorder ownership of `recorded_at` correct for every direct
   Hub, offline edge, relay, and imported-history path?
7. Does the maintainer accept explicit source-sequence presence coupled to the
   robot ID/boot tuple, with explicit zero remaining valid?
8. Which signature fields are structurally required before M1-002 profile
   enforcement, and may an unsigned profile reach the canonical ledger?
9. Which unknown/duplicate/map/`Struct`/floating-point behaviors will M1-002
   canonicalization accept, reject, or normalize?
10. Is the outer evidence coordinate frame optional with exact equality to a
    present nested Region3D frame, or should one field be removed or made solely
    authoritative in a future schema revision?
11. Which protocol, compatibility, security, privacy, and ledger reviewers does
   the maintainer require, and is any explicit locked-decision human approval
   necessary beyond normal RFC acceptance?
12. What permanent EMP-RFC number should replace the temporary number, and
    should pull request #7 remain the canonical discussion URL?
13. What bounded immutable receipt must identify the registry snapshot, exact
    schema/descriptor, validator versions, admission profile, and integrity
    profile for replay, and which task owns its persistence?
14. Does the maintainer accept the fixed six-code-point ASCII boundary rule and
    opaque non-ASCII content, or require a stricter ASCII grammar?

## Decision

**Pending.** Public discussion exists in pull request #7, but no maintainer
decision, permanent RFC number, required-reviewer set, review approval, or
locked-decision human approval has been recorded. This Draft must not be
described as accepted, implemented policy, task acceptance, or release
authority.

A non-conflicted maintainer must complete this section with status, date,
reviewers, required human approval, rationale, resolved/deferred questions, and
follow-up obligations after the public RFC process.
