# Homewalk consumer contract: import/review slice

Status: **unreleased, partial C-02**. Canonical newly authored definitions are
[`homewalk_demo.proto`](../../../proto/engram/v1/homewalk_demo.proto); the HTTP
projection is [`homewalk-demo-v1.openapi.yaml`](../../../api/homewalk-demo-v1.openapi.yaml).
Neither file is a recovered original. Existing EMP machine contracts and
[accepted Event admission](../../../docs/rfcs/0003-event-envelope-admission.md)
take precedence. [Maintainer approval](../../../docs/campaigns/persistent-memory/APPROVALS.md)
permits this bounded work; it does not create runtime or cross-repository evidence.

## Implemented seam versus future operations

Rust `engram_core::homewalk_demo` and Python `engram.homewalk_demo` implement
closed **import request and review payload shape validation**, exact request
retention/digest and same-key digest comparison. They are pure, offline functions.
Generated messages additionally declare staged receipts, external mapping
projections and typed failures. Receipt generation/validation and the HTTP
routes are **not implemented** in this slice. Receipt types do not establish
that a journal, mapping or projection exists.

E-02 must register exact payload schemas and independently scoped sources;
E-03 must atomically persist/reconcile the import journal and its effects;
E-04/E-05 must resolve external mappings and validate exact source/review
bindings. None of those gates is replaced by a successfully decoded message.

Episode, world-query/compiler, procedure lifecycle and separately versioned
simulator-adapter operations still require their C-02 contracts/fixtures. There
is no complete C-02 freeze, no C-03 qualification freeze, and no claim that
those dependencies have passed. This is the first reviewable creation slice.

## Closed wire profile

HTTP import bodies use `application/x-protobuf`, not protobuf JSON. Each new
message is bounded to 1,048,576 bytes inclusive before decoding; transport must
also enforce that limit before buffering. No compression is supported here.
The version and mapping version are exact, case-sensitive strings. Unknown
versions or critical fields are never ignored.

For **only** `HomewalkImportRequest` and `HomewalkReviewReceipt`, the v1 wire
profile requires ascending field-number order, shortest varints and lengths,
one occurrence per singular field, omission of implicit default values, and
the declared repeated-field order. Nested source selections obey the same
rules. An optional present ordinal zero is encoded and retained. No maps,
Struct, Any or signed Event is embedded in either closed message. Unknown tags,
unknown enum numbers, groups, duplicates, alternate encodings and malformed
UTF-8 fail closed. Introducing another critical field requires another command
version; additive EMP descriptor compatibility alone is not consumer acceptance.

Both pinned language encoders produce this restricted profile, independently
checked against shared fixture bytes. Rust compares the parsed known-field
encoding with the exact input; Python first discards unknown fields from its
temporary view, then compares. A mismatch is rejected, never normalized and
accepted. This is **not** a general assertion that protobuf serialization is
canonical, and it does not define Event or procedure hashing.

Signed Events continue through existing exact-wire `AppendEvents.event_wires`
or HTTP `eventWires`. Never decode Event JSON and reconstruct a signed wire.
Opaque forwarding preserves unknown-bearing original wires; that does not make
them eligible for integrity verification or admission. Existing Rust schema
inspection, Python canonical admission and separate lossless relay have their
existing distinct behavior. Existing Event fixtures/descriptor hashes are unchanged.

## Import identity, scope and references

Every Engram ID is a raw 16-byte RFC 9562 UUIDv7. Homewalk session/candidate IDs
are unchanged opaque UTF-8 strings, 1..256 bytes without Unicode Cc controls.
They are not labels, private simulator IDs, hashes of labels or Engram UUIDs.
No trimming, case folding or Unicode normalization is performed. Unknown
identifier namespaces remain a producer-policy decision, not inferred trust.

Package, manifest, exact reviewed-batch and exact candidate digests are 32-byte
SHA-256 values. The batch digest binds **retained exact candidate-batch bytes**,
not display text or another serialization. E-02 must define/register those
candidate-batch bytes before any actual import. The package digest does not
replace the manifest digest or signed Event integrity hash.

Source/review Event ID lists contain 1..256 distinct IDs in strict byte order.
Source selections contain 1..256 distinct `(event_id, ordinal)` pairs, ordered
by ID then ordinal; each ordinal is present and at most 255. An import selection
must name a source Event in that same request. The Hub must subsequently load
the exact admitted Event and resolve its signed evidence reference by ordinal;
the client cannot substitute a URL, selector, byte range or unsigned annotation.
All references must be visible under current authenticated scope and consent.

The positive imported revision is a uint64, including values above 2^53; do
not pass it through a JavaScript floating-point number. Corrections use a new
immutable revision. Authentication supplies tenant/site, actor/producer
namespace and purpose; no request-body field confers them. The server checks
those against the signed source/review Events and current policy.

Two persistent uniqueness constraints are required in E-03:

- `(tenant, site, producer namespace, caller idempotency key)` binds one exact
  request digest for its lifetime, even if a new package digest is supplied.
- `(tenant, site, producer namespace, source session, imported revision)` binds
  one immutable import/request/package. A different caller key cannot create a
  second logical import or silently replace that revision.

Request identity is `SHA256("ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V1\0" || exact_body)`.
The domain is literal ASCII with NULs; the complete received body is the final
component, so no length delimiter is needed. Source package/session/revision
are included through that exact body. A same-key digest mismatch returns
`digest_conflict`. The pure `reconcile_digest` helper only performs this
comparison; the caller must hold the journal transaction/lock. It does not
reserve the key or provide concurrency/crash/idempotency acceptance by itself.

## Review and staged receipts

The review binds session/package/imported revision, exact batch and candidate
digests, external candidate identity, signed source selections and explicit
decision. CONFIRM_SAME requires a target UUIDv7. CONFIRM_NEW, REJECT and
UNRESOLVED forbid a target; CONFIRM_NEW/REJECT also forbid alternatives.
Alternatives are 0..256 distinct ordered UUIDv7 values excluding the target.
An optional superseded review Event preserves correction lineage.

E-02's proposed registry triple is `engram.homewalk.review.recorded`,
`type.googleapis.com/engram.v1.HomewalkReviewReceipt`, `homewalk-review-v1`.
It is **not registered or activated here**. Its bounded validator must call the
closed decoder; the append/identity workflow must verify the currently admitted
HUMAN source, exact batch/candidate membership and scope/evidence bindings.
A valid HUMAN signature alone is not review of other bytes; a model cannot
author review or Authority. Review neither resolves an identity on its own nor
turns ownership/permission teaching into an action grant.

Staged import phases preserve partial durable progress: STARTED,
EVIDENCE_PENDING, REVIEW_PENDING, READY_TO_PROJECT, COMPLETE, QUARANTINED,
FAILED. A later failure cannot roll back previously admitted immutable Events.
Reconciliation checks actual remote/local receipts before creating effects;
HTTP success or deserialization is not COMPLETE. COMPLETE requires all stages
required by the exact request, current evidence/review eligibility, committed
identity/Claim effects and verified projection receipts. Unresolved review
cannot silently become a resolved import. Pending/outcome-unknown is not success.

The declared receipt is a projection of the journal. Its hash is
`SHA256("ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V1\0" || receipt_without_receipt_sha256)`
using the same restricted known-field profile (no maps/Structs). Receipt
generation/verification remains E-03 work; consumers must not infer integrity
from the presence of this field. Scope is server-reported, not a new capability.
All receipt repeated fields are bounded to 256. Mapping records reference the
once-allocated **observed identity and hypothesis**, not a mutable final merge
winner, and retain source/review/mapping/reversal Event lineage.

## Transport and errors

The declared import routes require an independently scoped import capability,
separate from review, evidence, memory and simulator capabilities. Authenticate
before path/body interpretation or storage access. Reject duplicate credentials,
query parameters and unsupported media types; never put credentials in URLs.
Loopback configuration stays closed. A phone/nonlocal export needs its own
approved encrypted/authenticated transport, not public Inspector exposure.
All responses are bounded, `Cache-Control: no-store`, with capability-aware
`Vary`. Errors never echo request bytes, identifiers, paths, credentials or
private evidence. Restriction/revocation is not successful preview fallback.

`HomewalkFailure` combines the existing `EngramErrorCode` with a closed campaign
reason. Unsupported contracts use PROTOCOL_VERSION_MISMATCH; malformed input
uses INVALID_ARGUMENT; changed content uses HASH_MISMATCH + DIGEST_CONFLICT;
missing evidence uses EVIDENCE_MISSING. Other declared reasons retain their
separate canonical policy/authority/runtime meaning and need operation-specific
pairing tests when their operations are implemented. `retryable` means reconcile
the same key when eligible, never allocate a replacement execution/import key.

## Fixture provenance and consumer handoff

`fixtures/commands.json` contains 65 synthetic positive/negative wires made
by the small independent writer in `tests/homewalk_demo/generate_fixtures.py`,
not by either production decoder. Both Rust and Python construct the golden
request independently and exercise the shared failures and request digests.
The real existing Event integrity/relay seam is separately exercised.

The base64 container `fixtures/teaching-selection.json.base64` preserves all
26,188 original bytes (including the absence of a final newline) from
[Homewalk's synthetic fixture](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/fixtures/homewalk/golden-v2/source/teaching-selection.json).
Decoded SHA-256: `f3e1ca1a808c6af5defc29ee34728f848fcd27a0615df97c431d552fdb3df4ac`.
Its own fixture-data CC0 notice is retained in `fixtures/Homewalk-LICENSE.txt`;
this is not a license claim about Homewalk implementation/proto code.

The pinned [marker](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/markers.proto),
[time](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/time.proto)
and [privacy](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/privacy.proto)
sources were inspected read-only. No Homewalk implementation was vendored.
Session/device-monotonic ns is not UTC; import time cannot refresh it. Preserve
clock/segment/mapping receipt, optional zero and exact selector/byte-range hashes.
Homewalk privacy enums cannot be ordinal-cast into Engram classifications.
DEGRADED/missing modalities in the producer fixture stay missing, not qualified
geometry. Ownership, normal-location and permission markers are HUMAN_REPORTs,
not verified observations, resolved identities or Authority.

The [C-02 report](../../../docs/task-reports/C-02.md) records the exact tested
implementation revision and handoff tuple after the fixed-revision gate. Homewalk
must consume that exact tuple for **this slice only** and independently retain
its actual Swift/bridge/revision evidence. Swift serialization, device capture,
runtime import and joint campaign acceptance are NOT_RUN here.
