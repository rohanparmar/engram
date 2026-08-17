# Draft golden EventEnvelope profile

The accepted production admission and immutable-content field contract is
described in the [event envelope contract](events.md) and linked EMP-RFC 0003.
That acceptance does not release EMP v1 or broaden this page beyond the frozen
M0-005 compatibility profile and test vector.

`engram-golden-event-v1` is the frozen interoperability profile created
by `M0-005`. It proves that the four generated draft runtimes agree on one
signed `EventEnvelope`; it is **not** the released Engram Memory Protocol v1 or
a general canonicalization rule for arbitrary Protobuf messages.

The canonical source remains `proto/engram/v1/`. The fixture freezes one useful
compatibility vector while `M1-001` owns event semantics and `M1-002` owns the
production hashing and signing policy. Changing this vector or its rules
requires explicit compatibility review and, for public semantics, an RFC.

## Frozen content

The envelope contains:

- UUID-shaped binary IDs, two causal parents, and two evidence references;
- an image `EvidenceObject` packed in `google.protobuf.Any`;
- observed and edge-recorded timestamps plus a Hybrid Logical Clock;
- optional frame presence proving that frame zero differs from absence;
- 64-bit values above JavaScript's safe-integer limit, represented as `bigint`
  by Protobuf-ES;
- privacy and retention classes; and
- a BLAKE3-256 content hash and pure RFC 8032 Ed25519 signature.

The public seed in `golden_event.public-test-key.json` is RFC 8032 section 7.1
TEST 1. It is labelled **PUBLIC TEST ONLY** and must never be treated as a
credential or reused outside interoperability tests.

## Canonical content and hash

Only this frozen profile uses the following algorithm:

1. Start from the typed `EventEnvelope` after profile validation.
2. Set field 18, `content_hash`, to empty so proto3 omits it.
3. Clear field 19, `signature`, including all signature metadata.
4. Deterministically serialize every other field. The embedded
   `EvidenceObject` is independently known-only and deterministically encoded.
5. Hash this exact preimage with BLAKE3-256:

```text
"ENGRAM\0GOLDEN_EVENT_HASH\0V1\0"
|| uint64-big-endian(len(canonical_content_bytes))
|| canonical_content_bytes
```

The fixture's canonical content is 757 bytes and its content hash is:

```text
7c06023974bbe1e608ccb416fd7374547f11843ad2e08726f77c84a6ee5cc27a
```

Everything except fields 18 and 19 is signed content. In particular,
`recorded_at` is included because this fixture models an edge-durable record
time. This does not decide whether a later Hub receipt time is event content;
`M1-001` must distinguish producer, edge, and Hub timestamps explicitly.

Deterministic Protobuf serialization is safe here only because the profile
forbids maps and `Struct` presence, non-finite floating-point values, unknown
fields, and noncanonical wire encodings. It is not promoted to a universal EMP
canonical format.

## Signature

After setting `content_hash`, populate this metadata:

```text
algorithm = "Ed25519"
key_id = first 16 bytes of BLAKE3-256(public_key)
signed_at = 1785853802 seconds, 223456789 nanos
```

Sign this exact preimage with pure RFC 8032 Ed25519, without an external hash or
Ed25519ph:

```text
"ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0"
|| uint32-big-endian(32)
|| content_hash
|| uint32-big-endian(len(UTF-8 algorithm))
|| UTF-8 algorithm
|| uint32-big-endian(len(key_id))
|| key_id
|| int64-big-endian(signed_at.seconds)
|| uint32-big-endian(signed_at.nanos)
```

The key ID is `6c31041268f471609c79f5f2dbcc38e4`. The frozen signature
is:

```text
a2ab9fcf75bd9e62b7cf6e89d88c8f2c62c5515d1fe4c9976b6f159253bb666
9658cbf695c6911a1cb6f741276dbee074a8e9305362cb51e77b6245a3832a207
```

Signature metadata is intentionally outside the content hash but inside the
signature preimage. Changing `signed_at`, `algorithm`, or `key_id` therefore
keeps the content hash stable and invalidates the signature.

## Accepted wire and unknown fields

The frozen verifier accepts only an exact known-only deterministic encoding.
It parses the outer event, discards unknown fields on a detached copy,
deterministically re-encodes it, and requires byte equality with the input. It
also requires the exact Any URL
`type.googleapis.com/engram.v1.EvidenceObject`, parses the Any value, removes
unknowns, and requires an exact deterministic re-encoding. `Struct` metadata
and non-finite evidence geometry are profile violations.

Unknown-bearing events are rejected for hash/signature verification, but relay
code still has to forward them without data loss. Each runtime therefore uses a
`LosslessEnvelope` with two separate surfaces:

- an immutable copy of the original wire bytes for forwarding; and
- a detached typed view for inspection.

There is no wrapper mutation API. Once a caller edits the detached view it is a
new envelope and cannot be forwarded as the original. A typed decode/re-encode
is never the forwarding path: the frozen top-level unknown fixture happens to
round-trip in Python, C++, and TypeScript, while Prost drops it. The conformance
gate explicitly proves that the immutable original bytes survive in all four
runtimes.

## Negative fixtures

The suite rejects mutations to actor, evidence, payload, time, content hash,
signature bytes, and signature time. It also rejects truncation, the wrong Any
type, and unknown fields at the outer event, nested evidence-reference, and Any
payload levels. A correctly rehashed and resigned Region3D fixture proves that
non-finite evidence geometry is rejected before trust evaluation. Each runtime
also exercises NaN, positive infinity, and negative infinity independently in
all six Region3D min/max x/y/z coordinates. Expected error classes are committed in
`golden_event.negative.json`.

Every runtime also checks the standard BLAKE3 empty-input digest and RFC 8032
empty-message generation and verification vector before it evaluates Engram's
fixture. This separates algorithm integration failures from profile failures.

## Runtime and dependency boundary

All direct runtime dependencies are exact pins and all transitive resolutions
are committed:

| Runtime | Exact direct dependencies | Lock authority |
|---|---|---|
| Rust | `blake3 1.8.6`, `ed25519-dalek 2.2.0`, `prost 0.14.1`, `prost-types 0.14.1`, `tonic 0.14.1`, `tonic-prost 0.14.1` | `Cargo.lock` |
| Python | `blake3 1.0.9`, `cryptography 50.0.0`, `protobuf 7.35.1` | `uv.lock` |
| TypeScript | `@bufbuild/protobuf 2.13.0`, `@noble/hashes 2.2.0`, Node Ed25519; exact TypeScript tooling | `pnpm-lock.yaml` |
| C++ | Protobuf 35.1, Abseil 20250512.1, BLAKE3 1.8.5 portable C, Monocypher 4.0.3 RFC 8032 optional module | `tests/conformance/cpp/dependencies.lock.json` |

The Rust BLAKE3 patch pin and the separately reviewed portable-C conformance
pin are intentionally independent; this refresh does not reinterpret or
silently advance the C++ provenance lock.

The C++ fetcher restricts HTTPS hosts and redirects, pins archive byte size,
expanded byte size, member count, root directory, and SHA-256, and rejects path
traversal, hard links, special files, escaping symlinks, unsafe cache symlink
boundaries, and unexpected dependencies. A warm verified cache supports
`just conformance-offline`; cold CI still requires the pinned upstream archives.
Archive signatures, an immutable internal mirror, full license policy, SBOM,
and vulnerability enforcement remain `M0-011` work.

## Running the gate

```text
just golden-fixtures-check
just conformance-lint
just conformance
just conformance-offline
```

`just conformance` regenerates the fixture in a temporary directory, validates
its SHA-256 manifest, compiles or type-checks every runtime, runs every positive
and negative test, compares an exact executed-negative-case receipt, and
compares the emitted bytes, semantic projection, hash, signature, and lossless
forwarding output across all four languages. Its cache path is physically
canonicalized beneath the repository's canonical `.cache/`; lexical traversal
and symlink escapes have negative tests.
