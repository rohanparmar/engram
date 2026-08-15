# Proposed EMP event-integrity profile

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-10
- **Discussion:** [Draft PR #34](https://github.com/rohanparmar/engram/pull/34)
- **Source-policy continuation:** [Draft PR #35](https://github.com/rohanparmar/engram/pull/35)
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the first portable integrity profile for the Draft
`engram.v1.EventEnvelope`. It defines a schema-specific canonical outer
encoding, a BLAKE3-256 immutable-content hash, Ed25519 signatures, derived key
identifiers, bounded key-version windows, an owning verification result, and a
bounded immutable source-policy evaluator whose digest/epoch-bound match result
must still pass a current-policy check before ledger eligibility.

The proposal deliberately does not treat any Protobuf runtime's deterministic
serialization option as a canonical format. It preserves exact registered
`Any.value` bytes, rejects noncanonical outer wire, and reproduces the
independent M0-005 golden event without changing its content hash or signature.

This RFC remains `Draft`. M1-002 remains `TODO` because M1-001 and M0-011 are
not `DONE` and no authorized maintainer has approved this integrity profile.
EMP-RFC 0003 accepts the related EventEnvelope admission semantics, but not this
proposal. The implementation is a bounded candidate, not released EMP semantics
or permission for durable acceptance.

## Motivation

The EventEnvelope contract fixes immutable field membership but intentionally
does not define portable bytes, hash framing, a signature suite, or key
lifecycle. Protobuf explicitly separates deterministic serialization from
cross-runtime canonical serialization. Hashing a generated runtime's output can
therefore let language, version, map ordering, unknown fields, duplicate fields,
or floating-point behavior change an event identity.

Engram needs Rust and Python producers and verifiers to agree exactly, reject
outer-wire ambiguity, detect mutation of payload, time, actor, and evidence
selectors, and support an adjacent key rotation without granting source trust.
The result must remain attached to the exact schema-validated event it proves.

## Detailed design

### Scope and stage order

The profile applies only after the M1-001 schema stage returns an exact-wire
`SchemaValidatedEventEnvelope`. The stages are:

1. preserve and schema-validate exact inbound bytes under an immutable registry
   snapshot;
2. require those bytes to match the canonical outer encoding below;
3. compute canonical immutable-content bytes and BLAKE3-256;
4. verify Ed25519 metadata, selected key identity, key validity, and signature;
5. return one owning wrapper containing the schema result and integrity result,
   or have the source-policy evaluator select the exact registered key and
   perform the same strict verification internally;
6. apply exact source binding, key lifecycle, and event-type capability, then
   return one owning policy-match wrapper;
7. atomically compare its digest and epoch with current authenticated policy,
   then apply replay and sequence rules; and
8. persist exact wire and reviewed receipts before acknowledgement.

Step 6 now has a bounded Rust candidate. M1-003 also has a local-development
SQLite mechanics candidate for steps 7 and 8, but production append still
fails closed because there is no authenticated active-policy authority. M1-004
and the production half of M1-003 remain open. A successful signature,
policy-match receipt, or local-candidate commit is not current source
admission, durable production admission, evidence availability, truth, or
physical-action Authority. M0-011 is a threat-model dependency; it does not own
source policy.

The candidate Python adapter implements the same exact-wire boundary only for
the checked-in Draft `EvidenceObject` registration. It is not a general Python
schema registry and does not replace the M1-001 Rust admission provenance.

### Draft source-policy snapshot

Profile `engram.event-source-admission/draft-m1-002-v1` compiles at most 1 MiB
of exact JSON bytes into one immutable `SourceAdmissionPolicySnapshot`. The
compiler requires its Draft status, nonzero monotonic policy epoch, effective
time, and the exact SHA-256 of the integrity profile manifest; at most 4,096
strictly sorted unique source records; at most 256 strictly sorted unique
event-type capabilities per source; and at most 64 key versions per source.
Capabilities use the EventEnvelope exact-text rule, including opaque non-ASCII
content and a literal asterisk. Matching is exact and never expands the
asterisk as a wildcard. Unknown fields, malformed UUIDv7 scope
identifiers, weak or noncanonical Ed25519 keys, duplicate source bindings,
public-key reuse across sources, overlapping key intervals, and unsupported
lifecycle shapes fail closed.

Each source record binds tenant, site, source actor, and an optional robot
exactly. Each key ID derives from its public key. `ACTIVE` and `RETIRED` keys
may match signatures only inside their half-open validity interval; gaps are
allowed, while overlap is rejected. A Retired interval must end no later than
the snapshot effective time. `REVOKED` and `COMPROMISED` keys match no validly
signed event under the evaluated snapshot. Compromise is deliberately deny-all
rather than pretending the Draft can reconstruct pre-compromise trust.

`SourceAdmissionPolicySnapshot::evaluate` consumes a
`SchemaValidatedEventEnvelope`. It requires a signature, resolves the exact
source and derived key ID internally, invokes strict integrity verification,
and only after successful cryptographic verification exposes lifecycle denial
or checks the exact event-type capability. Success returns a non-`Clone`,
non-`Copy` `SourcePolicyMatchedEventEnvelope` owning the exact wire, schema
receipt, integrity receipt, and policy-match receipt. It deliberately does not
expose the snapshot registry bytes. Receipt format 1 exposes the profile, exact
policy SHA-256, monotonic policy epoch, and applied lifecycle only by borrow.
The result proves only a match under those bytes; M1-003 must reject it unless
the append transaction confirms the digest and epoch are currently activated.

The checked-in fixture snapshot has SHA-256
`b3f5147beb428dd0b28b8aacda6243fa63589e6401964206949c3dcf57a4aa82`
and contains only the public RFC 8032 fixture key. Its explicit status is
`draft-candidate-not-approved`. The compiler does not authenticate, distribute,
activate, or roll back policy bytes, and no production caller is wired to this
fixture. It therefore cannot mint ledger eligibility. Those operational
authorities remain unresolved governance work.

### Canonical outer encoding

Profile `engram.event-integrity/draft-m1-002-v1` uses
`engram-schema-specific-protobuf-v1`. It is a handwritten encoding of the
current `EventEnvelope` and its reachable outer messages. Generated
`SerializeToString(deterministic=true)`, Prost `encode`, and equivalent runtime
options are not canonicality authorities.

Before content hashing or verification, the implementation encodes the entire
typed envelope, including fields 18 and 19 when present, using these rules and
requires byte-for-byte equality with the exact retained input:

- known fields appear once in ascending field-number order, except repeated
  values and map entries described below;
- field keys and integer values use the shortest permitted Protobuf varint;
- length-delimited sizes use the shortest varint and exact contained length;
- ordinary proto3 scalar defaults are omitted;
- an explicitly present `optional` scalar is encoded even when its value is
  zero;
- an explicitly present message is encoded even when its body is empty;
- repeated values retain transmitted semantic order and are never sorted;
- strings are their exact UTF-8 bytes, without Unicode normalization;
- signed `int32`/`int64` values use ordinary Protobuf two's-complement varints;
- fixed-width IEEE-754 values use little-endian wire bits;
- ordinary double `+0.0` and `-0.0` both normalize to omitted default fields;
- region doubles must already be finite under schema admission;
- `google.protobuf.Struct` map entries sort by unsigned UTF-8 key bytes;
- the map entry remains present for an empty `Struct` key, but its field 1 key
  is omitted as an ordinary empty proto3 string default;
- a `google.protobuf.Value.number_value` must be finite and retains its exact
  IEEE-754 bits, including the sign of zero, because it is a oneof value;
- other `Value` oneof scalars retain presence even at their scalar default;
- `Struct` and `ListValue` recurse under the M1-001 depth and node budgets; and
- unknown fields, duplicate known fields, non-minimal outer encodings, and
  non-profile field order are rejected by the exact comparison.

The reviewed RFC and code define the full field/type procedure. The profile
manifest at `config/event-integrity/draft-m1-002-profile.json` is the immutable
declared-configuration artifact carried by receipts, including domains and
framing; its digest is not binary or source-code attestation. Adding or changing
an outer field or reachable message requires a new reviewed integrity profile;
silently falling back to a generated serializer is forbidden.

### `Any.value` boundary

`payload.type_url` is canonically encoded as an ordinary outer string.
`payload.value` is different: after exact registered schema validation, it is
an opaque byte string and its bytes are copied without decoding or
re-encoding. Payload unknown fields, duplicates, field order, and minimality
are therefore accepted only when the selected schema validator accepts them,
and every byte remains content-significant. Two semantically equivalent
payload encodings may intentionally produce different event hashes.

This rule prevents the integrity layer from inventing payload semantics or
discarding schema-version data. A future registry profile may require a stricter
payload encoding, but it must do so at schema admission and identify that
validator in the schema receipt.

The bounded Python adapter scans the raw outer envelope before Protobuf decode
and scans the raw bundled `EvidenceObject` before its payload decode. It applies
the M1-001 1 MiB, 256 causal-parent, 256 evidence-reference, 4,096 aggregate
metadata-node, depth-32, and unknown-group boundaries without first allocating
the typed collection or recursively canonicalizing metadata. Malformed outer
wire reports an envelope decode failure; malformed registered payload wire
reports an invalid payload. This mirrors the candidate boundary without
claiming a general Python registry.

### Immutable content bytes and hash

Canonical content is the same schema-specific encoding with fields 18
`content_hash` and 19 `signature` omitted. Fields 1 through 17 and 20 through 21
remain content. In particular, `recorded_at`, causal-parent and evidence order,
privacy, and retention are bound.

Compression, RPC metadata, queue offsets, batch digests, retries, database
identifiers, later receipt timestamps, and other transport/storage metadata are
not EventEnvelope fields and are excluded.

The BLAKE3-256 preimage is:

```text
"ENGRAM\0GOLDEN_EVENT_HASH\0V1\0"
|| uint64_be(canonical_content_length)
|| canonical_content_bytes
```

The compatibility-era domain name is retained because the independent vector
already commits to it. It is the domain of this Draft profile; a future profile
that changes any rule must use a new domain and cannot reuse the version.

### Signature and key identity

The only algorithm in this profile is Ed25519. A workload/device key signs the
following preimage:

```text
"ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0"
|| uint32_be(32)
|| content_hash
|| uint32_be(len("Ed25519"))
|| "Ed25519"
|| uint32_be(len(key_id))
|| key_id
|| int64_be(signed_at.seconds)
|| uint32_be(signed_at.nanos)
```

`key_id` is the first 16 bytes of BLAKE3-256 over the raw 32-byte Ed25519 public
key. `signed_at` must equal `recorded_at` exactly, including nanoseconds. The
candidate signs only an unsigned schema-validated envelope and emits exact
custom-canonical signed wire, which is schema-admitted again before verify. If
adding integrity metadata would exceed the 1 MiB envelope boundary, signing
fails instead of emitting wire that cannot be re-admitted.

A selected key record contains the key and one half-open validity interval
`[not_before, not_after)`. Signing and verification require `signed_at` inside
that interval. Adjacent old/new intervals support rotation without an overlap
or gap at their shared boundary. Verification also derives the selected public
key ID and requires it to match the event before cryptographic verification.

Verification is strict. Rust uses the pinned `ed25519-dalek` `is_weak` and
`verify_strict` APIs, explicitly requires the public key's compressed `y` to
be canonical, and rejects low-order public keys and signature `R` points.
Python explicitly rejects the complete 14-encoding low-order set from
the pinned [C2SP CCTV Ed25519 validation vectors](https://github.com/C2SP/CCTV/tree/5ea85644bd035c555900a2f707f7e4c31ea65ced/ed25519vectors),
requires canonical compressed-point `y` encodings for the public key and `R`,
and requires `S` to be less than the Ed25519 group order before invoking the
backend. The backend still rejects canonical encodings that do not represent
valid points. These checks match the Rust strict rejection scope without
adding another cryptography implementation or dependency.

The 14 literals were manually transcribed without transformation or generated
code from the upstream README's low-order-point table at that commit (blob
`a6a638c82308edd5bb57989de558da6124d101ef`) and preserved in its displayed
order. The upstream BSD-3-Clause terms permit source and binary redistribution,
with or without modification, when the copyright notice, conditions, and
disclaimer are retained, and prohibit using contributor names for endorsement
without prior permission. The repository `NOTICE` retains the complete required
text and attribution; Engram claims no endorsement.

The bounded source-admission continuation now performs public verification-key
lookup, exact workload/source binding, current snapshot lifecycle denial, and
signed-only capability eligibility. It compiles caller-selected exact bytes; it
does not authenticate an issuer, distribute or activate a trust store, resolve
historical re-evaluation, or implement emergency operations. M0-011 supplies
threat-model input only. Private-key generation and KMS/HSM custody remain later
operational-security/release work; quarantine storage and routing remain
M1-004/M1-006 work.

### Owning result and receipt

Rust verification consumes `SchemaValidatedEventEnvelope` and returns
`IntegrityVerifiedEventEnvelope`. The wrapper owns the exact wire, typed event,
schema receipt, and a private non-`Clone`, non-`Copy` integrity receipt. It
offers only borrowed access and no method that extracts ordinary mutable parts.

Python returns an analogous owning wrapper and exposes receipt fields only on
that wrapper; it does not export a detachable receipt class. Python cannot
enforce move semantics, so its admitted wrapper retains immutable bytes and
returns only detached typed copies to callers.

Receipt format 1 contains:

- format version 1;
- SHA-256 of the exact integrity-profile manifest;
- SHA-256 of the exact signed outer wire;
- verified BLAKE3 content hash;
- derived 16-byte key ID; and
- exact signed-at seconds and nanoseconds.

The manifest SHA-256 for this candidate is fixed in the Rust and Python known
vectors. It identifies declared profile configuration, not the compiled
implementation. Diagnostics redact event, key, hash, wire, and receipt values.
The source-policy evaluator additionally collapses unknown source, unknown key,
and invalid-signature outcomes into one non-disclosing authentication error;
specific lifecycle or capability denials require a valid signature first.
The M1-003 local candidate freezes one provisional SQLite encoding: schema
receipt 161 bytes, integrity receipt 125 bytes, and source-policy receipt 42
bytes, with explicit big-endian signed-time, epoch, and lifecycle fields plus
separate profile strings. That encoding is scoped
`local-development-only`, remains unreleased, and is not automatically the Hub
or cross-node representation. M1-004 coordination and an accepted migration
decision remain required before the RFC can treat it as durable protocol state.

## Compatibility

The profile preserves the independent M0-005 fixture:

```text
signed outer wire length  = 901
canonical content length  = 757
content hash              = 7c06023974bbe1e608ccb416fd7374547f11843ad2e08726f77c84a6ee5cc27a
key ID                    = 6c31041268f471609c79f5f2dbcc38e4
signed outer wire SHA-256 = 3f4f2c822f2602d5a623538dc5d51ec9cf04f903f0c2933e307d66c77c90c3c7
```

Compatibility is byte/profile based, not serializer based. A reader that does
not implement the exact profile fails closed. Previously tolerated outer
unknown fields, duplicate fields, alternative field order, or non-minimal
encodings are rejected by integrity even if schema decoding retained them.
Payload wire variants remain distinct but verifiable when their exact schema
validator admits them.

An empty `Struct` map key is a cross-runtime edge case: the map entry and value
remain content, while the empty key field is omitted. The frozen signed-wire
aggregate for that case is
`7e960f70fffc4eac4d067b599cb7d40a93301c736efd26a7e3378298b865e714` in
both Rust and Python.

This is a Draft profile over an unreleased protocol. There is no stable-reader
or deployed migration claim. A later outer schema change requires negotiation
and a new profile/version/domain rather than a silent encoder update.

## Security, privacy, and safety

The hash binds every immutable envelope field but does not prove that a value is
true, permitted, available, or safe. Signature verification runs after schema
validation and before source authorization and ledger admission. An attacker
cannot use a valid key for a different key ID or validity window, but this
candidate does not decide which source may use a key.

Exact outer-wire comparison prevents ignored outer fields, duplicates, and
non-minimal aliases from sharing one integrity identity. Opaque payload binding
prevents unknown payload bytes from being discarded by the integrity layer.
Finite metadata enforcement prevents NaN payloads with unstable cross-runtime
representations. M1-001 owns the limit definitions; the bounded Python adapter
now enforces matching limits before its outer and registered-payload decodes.

No private key, credential, event, evidence, hash, or signature is logged by the
candidate. The checked-in Ed25519 seed is an RFC test fixture only and must
never be used as a production key. The profile causes no physical dispatch,
model promotion, policy activation, retention change, or real-site deployment.
Those actions still require their specified human approvals.

## Validation and observability

Acceptance evidence for the candidate includes:

- the independent fixed signed event/content/hash/signature vector in Rust and
  Python;
- exact signed-wire equality across both implementations;
- payload, recorded-time, source-actor, and evidence-reference tamper cases;
- unknown outer wire and non-finite metadata rejection;
- all 14 pinned C2SP low-order encodings in public-key and signature-`R`
  positions, plus noncanonical point and scalar rejection;
- inclusive and over-limit Python raw-wire cases for 1 MiB size, outer
  collections, metadata nodes/depth, unknown groups, malformed varints, and
  truncated lengths before decode;
- an empty-`Struct`-key cross-language signed-wire aggregate;
- a 64-case seeded cross-language aggregate over actor, evidence, time,
  payload-size, UTF-8 map ordering, nested values, finite numbers, and oneof
  negative-zero mutations;
- old/new adjacent key intervals, stale-key rejection, and cross-key rejection;
  and
- strict Rust/Python package dependency declarations and repository gates.

Stable error families distinguish canonical content, metadata, key ID,
validity, signed-time, content-hash, and signature failures without embedding
attacker-controlled values. Production metrics must use those bounded families,
not event IDs, source strings, key IDs, or hashes as labels.

## Migration

No production rollout is authorized by this Draft. If accepted after M1-001,
the M0-011 threat-model dependency, and review of the M1-002 source-admission
candidate:

1. freeze and publish the accepted profile manifest and vectors;
2. accept an authenticated source-policy issuance, distribution, activation,
   and rollback authority, then issue workload/device key records and validity
   windows;
3. deploy schema admission and verify-only support before requiring signatures;
4. update producers to emit the custom-canonical signed bytes;
5. deploy atomic exact-wire plus three-stage receipt persistence;
6. enable source authorization, replay, and sequence policy; and
7. require the profile only after compatibility telemetry shows all supported
   writers and readers agree.

Rollback disables this profile at the policy boundary and returns affected
events to explicit quarantine/retry. It must not reinterpret a failed event as
unsigned, mutate signed bytes, reuse integrity metadata after mutation, delete
committed audit history, or widen key validity.

## Alternatives

### Generated deterministic Protobuf serialization

Rejected. It is not a cross-language canonical format and does not specify
stable behavior across implementations or versions.

### Hash exact complete outer wire

Rejected because `content_hash` and `signature` would create self-reference.
Hashing exact wire after merely clearing bytes also leaves generated runtime
behavior in the canonical path.

### Decode and canonicalize registered payload messages

Rejected for this profile. The integrity layer would need every schema's
semantics and could discard unknown forward-compatible data. Exact opaque bytes
keep that decision at registered schema admission.

### JSON/JCS or a new non-Protobuf envelope

Deferred. Either would break the frozen protocol/vector and add a second public
representation. A future EMP version may choose one through a separate RFC.

### Caller-supplied key IDs and unbounded keys

Rejected. Key IDs are derived from public keys, and a selected key version must
have an explicit validity window. Source authorization still remains separate.

### Detachable integrity receipt

Rejected. A copied success token can be applied to a different or mutated event
unless every caller re-establishes the association. The verified wrapper owns
both stage results and exact wire.

## Unresolved questions

1. How will this integrity profile implement the accepted EMP-RFC 0003
   generated-interface and immutable-content boundaries without mutating exact
   event wire?
2. Which authority creates, authenticates, distributes, activates, and revokes
   immutable source-policy snapshots after applying the M0-011 threat model?
3. Should a newer revoked or compromised snapshot retroactively invalidate an
   event matched under a retained older snapshot, or only govern new
   admission decisions?
4. The candidate is signed-only and exposes no unsigned ledger-eligibility
   path. Will maintainers retain that rule for every canonical source profile?
5. Will opaque payload wire variants remain permitted for every registered
   schema, or must selected validators require schema-specific canonical bytes?
6. What stable identifier and negotiation mechanism selects an accepted
   integrity profile on ingest and replay?
7. What database/wire schema persists schema, integrity, and source-policy
   match receipts atomically with exact event bytes?
8. Which reviewers and human approvals are required before this Draft can
   become an accepted EMP RFC?

## Decision

Pending. No non-conflicted maintainer decision, reviewer set, permanent RFC
number, completed M0-011 threat-model dependency, accepted M1-002 source-policy
authority, or deployment authorization has been recorded. The implementations
and evidence remain candidates while M1-001, M0-011, and M1-002 stay `TODO`.
