# EMP-RFC PROPOSED-M1-005: MCAP evidence catalog semantics

- **Status:** Proposed; unaccepted
- **Implementation task:** `M1-005` (`TODO`)
- **Authors:** Engram contributors
- **Created:** 2026-08-05
- **Discussion:** To be assigned
- **Supersedes:** None
- **Superseded by:** None
- **Normative force:** None until accepted by the RFC process

## Summary

M1-005 must let an event resolve exact, replayable MCAP evidence without copying
the blob into SQL. The product spec fixes MCAP as the raw-evidence container,
S3-compatible storage as the site object-store default, and the site as the
default sovereignty boundary. It does not yet define enough detail for two
independent implementations to choose the same messages, persist nanosecond
timestamps losslessly, or interpret a frame range identically.

This proposal records the decisions that must be made before implementation.
Every decision below remains **OPEN**. Candidate directions are review aids,
not product policy. The accompanying fixture records only MCAP-native facts and
must not be treated as an EventEnvelope evidence-selector oracle.

## Motivation and source facts

The [MCAP format specification](https://mcap.dev/spec) defines each Message with
distinct `log_time` and `publish_time` timestamps. A Timestamp is an unsigned
64-bit nanosecond value relative to a user-understood epoch. Message Index and
Chunk Index records index `log_time`, not `publish_time`. Schema and Channel
records must precede references to them. MCAP can also carry unchunked messages,
and its Summary and Summary Offset sections are optional.

The [MCAP implementation notes](https://mcap.dev/spec/notes) describe remote
range reads as a primary use of indexes, but do not specify Engram's interval
boundaries, evidence frame vocabulary, stable URI, authorization, privacy, or
resource limits. The [MCAP registry](https://mcap.dev/spec/registry) defines
well-known encodings; it does not turn an encoded message into an Engram event.

Engram's current PostgreSQL evidence-segment timestamps are microsecond
projections. They cannot represent arbitrary MCAP nanoseconds. Existing
`frame_start` and `frame_end` fields also lack a declared clock, channel, or
inclusivity rule. Implementing against those fields now would silently freeze
public semantics that the source documents do not settle.

## Hard boundary for the contract fixture

The committed synthetic fixture contains one JSON Schema, two channels, and
four messages in physical file order. It deliberately includes:

- different `log_time` and `publish_time` values on every message;
- file order that is not sorted by `log_time`;
- two messages with the same `log_time`;
- nanoseconds that would be truncated by microsecond-only persistence; and
- interleaved channels with independent sequences.

Its expected receipt preserves channel-definition order, physical message
order, both timestamps, sequence, raw payload bytes, record offsets, and
digests. It does **not** contain `start_time`, `end_time`, `frame_start`,
`frame_end`, a durable object locator, or an EventEnvelope selector. No such
semantic field may be derived from this fixture until this RFC is accepted.

## Decisions required before implementation

### D1 — Timestamp axis for selection and display: OPEN

Evidence available now:

- MCAP indexes and chunk bounds are based on `log_time`.
- MCAP retains `publish_time` independently and requires it to equal
  `log_time` only when publish time is unavailable.
- Either clock may move backwards relative to physical file order, and their
  epochs are user-understood rather than universally guaranteed to be Unix.

Choices requiring an explicit decision:

1. Select by `log_time`; preserve and display `publish_time` as provenance.
2. Select by `publish_time`; accept that standard MCAP indexes may not directly
   accelerate the query.
3. Make the clock axis explicit on every selector and reject an omitted axis.
4. Define a profile-specific epoch and conversion rule, including behavior when
   the epoch is unknown.

Review must also decide deterministic tie handling and whether physical file
order, per-channel sequence, or another key breaks equal-time ties. A sensible
implementation direction is to use the native indexed clock while retaining
both values, but that direction is not adopted here.

### D2 — Time-range boundaries: OPEN

The selector must declare whether it is `[start,end)`, `[start,end]`,
`(start,end]`, or point-based. Review must settle:

- whether `end` is exclusive or inclusive;
- whether an absent end means a point, an unbounded interval, or invalid input;
- whether `start == end` is empty or selects an exact timestamp;
- whether a message exactly on either boundary is included;
- whether interval overlap means message timestamp inclusion or media-span
  overlap; and
- how range conversion behaves when viewer or storage APIs have coarser time.

Half-open ranges match existing database range guidance and compose without
double-counting adjacent windows. That is evidence for review, not an accepted
MCAP selector rule.

### D3 — Frame semantics: OPEN

MCAP has no generic `frame_start`/`frame_end` Message fields. Engram must define
what a frame number names before persisting one. At minimum, review must choose:

- decoded media-frame ordinal, MCAP message ordinal, publisher sequence, or a
  schema-specific embedded frame identifier;
- zero- or one-based numbering;
- inclusive or exclusive end;
- the scope of the ordinal: evidence object, channel, media track, chunk, or
  recording session;
- behavior for interleaved channels, dropped frames, duplicate sequences,
  variable-frame-rate media, and messages that contain multiple frames; and
- whether time and frame selectors must both match, one takes precedence, or
  conflicting selectors are rejected.

The fixture's `file_order` is an observation about record order only. It is not
an Engram frame number.

### D4 — Exact nanosecond persistence: OPEN

No implementation may claim lossless replay after storing MCAP time only in
PostgreSQL `timestamptz`. Review must select a durable, order-preserving
representation for unsigned 64-bit nanoseconds and the clock epoch, such as:

- `numeric(20,0)` plus an explicit clock/epoch discriminator;
- a checked seconds/nanoseconds pair plus an epoch discriminator; or
- raw unsigned bytes plus indexed projections.

The decision must cover bounds, comparison and indexing, language conversions,
JSON/API representation, migrations, and explicit rejection of unsupported
epochs. Microsecond display projections may exist, but must never replace the
lossless source value.

The policy-neutral fixture receipt uses canonical unsigned decimal strings for
its exact MCAP nanoseconds so ordinary cross-language JSON readers preserve the
oracle. That receipt-only compatibility rule does not select any D4 database or
public API representation.

### D5 — Stable local and S3 locator form: OPEN

Durable identity and a transient read mechanism must be separate concepts.
Review must define:

- the canonical scheme and normalization for site-local objects;
- whether local locators are content-addressed, relative to a configured
  evidence root, or use another stable object identifier;
- the canonical S3 bucket/key form, percent encoding, Unicode normalization,
  endpoint/region identity, and whether a version ID is mandatory;
- whether mutable bucket/key references are allowed and, if so, how digest
  verification prevents substitution;
- whether the content digest covers the entire MCAP byte stream and which
  algorithm is authoritative; and
- relocation semantics when a site root, bucket, or endpoint changes.

Absolute workstation paths, ambient `file://` authority, and presigned HTTPS
URLs are poor durable identities, but this RFC does not invent replacement URI
syntax. The product spec's BLAKE3 default and the current evidence table's
SHA-256 field also require an explicit reconciliation. This fixture's SHA-256
manifest is test-artifact integrity only, not that product decision.

### D6 — Resource caps and failure behavior: OPEN

An untrusted MCAP reader needs bounded work before it reads record lengths,
decompresses chunks, parses schemas, downloads remote bytes, or materializes a
catalog. Review must set profile-specific defaults and configuration bounds for:

- total object bytes and remote bytes read;
- record, chunk, attachment, schema, metadata, and message payload bytes;
- schema, channel, chunk, attachment, and message counts;
- compression ratio and total decompressed bytes;
- nesting or decoder allocation where an encoding permits it;
- wall time, seek/range-request count, redirects, and concurrency; and
- catalog rows and diagnostics retained for one object.

The decision must state stable error codes, whether partial catalogs are ever
visible, and whether limit breaches quarantine or reject the object. Limits in
the fixture test parser protect only that test process and are not candidates
for production defaults.

### D7 — Presigned URL handling: OPEN

Presigned URLs are expiring bearer capabilities, not stable evidence IDs.
Review must decide:

- which trusted component may mint or accept one;
- whether callers submit a stable locator and receive a fresh read capability,
  or may submit an external presigned URL;
- maximum lifetime, allowed methods, headers, byte ranges, and redirect policy;
- endpoint allow-listing, TLS requirements, DNS rebinding and SSRF defenses;
- cache and retry behavior after expiry;
- whether credentials are ever persisted, included in telemetry, returned in
  errors, or exposed to the viewer; and
- how authorization, retention, deletion, and audit are rechecked on refresh.

At minimum, logs and durable catalog fields should not retain bearer query
parameters. Even that minimum remains proposed until the security review
accepts a concrete redaction and capability-flow contract.

### D8 — Privacy and off-site default deny: PARTLY LOCKED, mechanism OPEN

The product invariant and `NFR-PRV-001` already require personal raw video/audio
to remain inside the site by default. M1-005 may not weaken that rule. Still
open are:

- the exact classification of local, site, and off-site endpoints;
- the explicit approval object, approver authority, purpose, modality, scope,
  expiry, revocation, and audit receipt;
- whether a read, copy, cache, viewer stream, redirect, or presign refresh is an
  off-site transfer;
- default behavior when classification, policy, identity, or audit storage is
  unavailable; and
- controls for derived thumbnails, decoded frames, temporary files, backups,
  and observability payloads.

Until accepted policy exists, an unknown destination or missing approval must
deny transfer. The synthetic fixture contains no personal data and does not
exercise or satisfy the required privacy-routing test.

### D9 — Minimum MCAP compatibility profile: OPEN

Review must name the required format and behavior rather than claiming "MCAP
support" generically. The profile must decide:

- supported MCAP major versions and forward-compatible record extensions;
- unchunked and chunked records;
- indexed and unindexed files, including remote behavior without indexes;
- `zstd`, `lz4`, and uncompressed chunks;
- CRC absent, valid, and invalid behavior;
- duplicate Schema/Channel rules and unknown/private records;
- minimum message and schema encodings;
- attachments, metadata, incomplete files, and explicit recovery mode; and
- at least two independent-reader/writer conformance receipts.

The committed fixture proves only one well-formed MCAP v0, unchunked,
uncompressed, unindexed JSON shape with unavailable CRCs. Passing it is
necessary fixture evidence and explicitly insufficient for M1-005 completion.

## Compatibility

This proposal changes no protocol, database, API, or existing fixture. Its
fixture is additive and policy-neutral. An accepted RFC may require a new
fixture profile; it must not reinterpret an older raw-facts receipt in place.

Before implementation, compatibility review must cover old/new readers,
catalog migrations, unsigned timestamp representation in every generated SDK,
locator normalization, hash-algorithm transition, and viewer behavior for
unknown selector semantics. Unknown or ambiguous semantics must fail closed
rather than guess.

## Security, privacy, and safety

The implementation threat model must include path traversal and symlink races,
SSRF and redirect escape, bearer URL leakage, mutable-object substitution,
malicious record lengths, decompression bombs, decoder allocation, corrupt
indexes, schema abuse, and cross-site cache confusion. Content verification
must occur before a catalog becomes authoritative. A hash match proves byte
identity, not authorization or safe decoding.

Raw evidence access must be independently authorized at read time. Event access
must not imply blob access, and a viewer must not receive a stronger capability
than the caller's scope. No M1-005 behavior can authorize a physical action.

## Validation and observability

The contract lane supplies:

- deterministic generation and a SHA-256 manifest;
- an expected raw-facts receipt with both timestamps and physical order;
- an independent standard-library parser used only for fixture validation;
- one-bit shape-preserving corruption detection;
- truncated/oversized-record and undefined-channel negative tests; and
- explicit provenance that no upstream fixture bytes or real-world data were
  copied.

M1-005 remains `TODO`. Completion still requires the task graph's indexer,
local/S3/presigned read paths, exact viewer selection, changed-content
detection, missing/corrupt handling, privacy routing, accepted semantics, and a
completion report.

## Migration

None in this proposal. An accepted design that adds durable catalog fields must
ship an append-only migration and a backfill plan. Backfill must preserve source
MCAP values, distinguish unavailable data from zero, bind catalog rows to the
object digest, and remain restartable. Rollback must not discard nanoseconds or
replace a stable locator with an expired capability URL.

## Alternatives not selected by this proposal

- Implement against the current database columns and document behavior later:
  rejected because it silently decides lossy time and range semantics.
- Reuse physical MCAP message order as frame order: rejected because channels
  interleave and MCAP does not define that as media-frame identity.
- Store only a presigned URL: rejected because it is expiring authority rather
  than stable identity.
- Claim compatibility from one fixture: rejected because it omits chunks,
  indexes, compression, CRC validation, remote access, and other encodings.

These rejections guard scope. They do not select among the open choices above.

## Unresolved questions

All D1-D9 decisions are unresolved. Required reviewers include protocol,
database, security/privacy, storage/operations, viewer, and adapter owners. A
maintainer must assign a permanent RFC number and record each selected option,
reason, compatibility cost, tests, and rollback before changing the status.

## Decision

**Pending.** No maintainer approval or product-policy decision is represented
by this document or its fixture.
