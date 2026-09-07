# Native package receipt consistency

Unreleased Engram consumer profile `engram.homewalk-package-receipts/v1`.
Document roles 4 and 5 remain the original Homewalk `1.0.0` seal and actual
`verify_package` receipt objects; this profile introduces no wrapper or source
success flag. Canonical shape is
`config/schema/homewalk-package-receipts-v1.schema.json` (individual definitions
`seal` and `verification`). Cross-document and framed-hash checks are mandatory
in addition to JSON Schema. Unknown, duplicate and missing fields fail closed,
including required fields whose value is null.

## Inputs and limits

`homewalk_native_seal::verify_package_receipts` accepts both exact original
receipt byte streams, the opaque complete `NativeArchive`, its opaque
`NativeTreeConsistency`, algorithm authentication input and an explicit
1..=1,048,576-byte receiving ceiling applied separately to each receipt.
No paths are opened and no producer-supplied limits are trusted. The complete
archive/index owners retain their 64 MiB archive/decoded-byte and 65,536-member
execution ceilings. The tree result retains the exact digest of the canonical
index bytes it checked, which bind its complete validated member map. The seal
consumer must match this digest to the actual archive's checked index. The
separately retained archive digest is a supplied projection label, not a digest
computed by the tree verifier; comparing only that label cannot prevent a tree
from another index/member set from being substituted.

Native serialized unsigned integers must be represented as decimal integer JSON
tokens supported by `u64`, not floats, negative values or overflow. This is a
bounded receiving representation, not a change to upstream JSON Schema's
mathematical integer definition. Whitespace/key order may vary; exact retained
byte SHA-256 remains distinct from all framed receipt hashes. Native nullable
metadata, original session IDs, destination paths and working-directory digests
are preserved. Paths and keys are sensitive provenance; Debug/errors redact them.
The native destination grammar requires a nonempty filename before `.homewalk`;
an enclosing directory cannot supply it (`a/.homewalk` is invalid). Nonempty
dot-prefixed filenames such as `a/..homewalk` remain supported by that grammar.

## Recomputed identities and copied metadata

Both seal hashes start with `homewalk-package-seal-receipt\0v1\0`. Each field
is framed as u64 big-endian label length, label bytes, u64 big-endian value
length and value bytes. Decimal byte/count strings are ASCII, not binary u64.

Unsigned seal field order is schema version, archive profile, session ID,
destination path, working-directory SHA-256, logical root, hash-tree root,
index self-hash, archive exact hash and archive byte count. Final seal order is
unsigned receipt hash, archive hash, authentication algorithm, authentication
key ID, signature hex, publication disposition and each sorted metadata
difference. Null authentication contributes empty strings to its three fields.
Operation identity is `package-seal-` plus the first 24 final digest hex digits.

Verification uses `homewalk-package-verification-receipt\0v1\0`, framing
operation `verify`, archive hash, seal receipt hash, decimal member count and
authentication status in that order. Its operation ID is `package-verify-`
plus the first 24 digest hex digits.

A matching receipt hash alone is insufficient. Every session, privacy,
applicability, degraded-state, lineage, archive/hash/size, index/logical/tree
identity, total uncompressed byte count, member count, status and operation ID
is checked against actual checked inputs. Seal `required_space_bytes` is
independently recomputed as twice the actual non-index decoded byte sum plus
1,024 times non-index member count plus 1,048,576, retaining the native schema
maximum 135,266,304. This is a source algorithm value, not an Engram disk-space
measurement. Metadata differences must be the ordered, distinct native enum
set of size 0..3. Native `PUBLISHED` and `ALREADY_PUBLISHED` remain distinct.

The pre-finalization working-directory digest additionally binds journal,
recovery-checkpoint, stream-open and finalizable inputs not retained by these
two receipts. It remains producer provenance; this consumer does not claim to
independently verify recovery, publication durability or original capture.

## Authentication is not Authority

Algorithm input explicitly distinguishes `NotConfigured` from
`Hmac { expected_key_id, secret }`. The latter requires the exact configured key
ID, the native `HMAC_SHA256_V1` algorithm and a 32..=128-byte secret. HMAC covers
`homewalk-package-seal-authentication\0v1\0` followed by the framed
`signed_receipt_sha256` field. Its value must equal the recomputed unsigned
seal hash. RustCrypto's verification interface compares the tag; there is no
hand-rolled cryptographic primitive. Auth without a secret, secret without
auth, wrong ID, wrong secret and invalid key lengths all fail closed.

The opaque result reports `NotConfigured` or `HmacMatched`, never import
permission. Matching an arbitrary supplied secret is not trusted source
authentication. The Hub must resolve the exact key and its current scope from
server-owned configuration. Unsigned export requires an independently approved
signed-export trust policy; it is never upgraded to HMAC authentication.
Native HMAC is separate from Engram Ed25519 Event admission and does not witness
Homewalk executable verification. Current source policy, retained verifier and
export-policy artifacts, consent/revocation, exact ten-document membership,
identity qualification and staged Claims remain receiving-owner work.

## Primary-source provenance and dependencies

Read-only source pin: Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810`:

- [Seal framing, authentication and space computation](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/seal.rs).
- [Actual package verification and copied metadata](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/verify.rs).
- [Native seal shape](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/package-seal.schema.json).
- [Native verification shape](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/package-verification.schema.json).

The Rust consumer, Python oracle, synthetic data and receiving schema are
Engram-authored, not vendored native implementation or licensed native fixtures.
No Homewalk checkout execution, Swift/device run or cross-repository acceptance
is claimed. The independent oracle composes actual synthetic ZIP64 archives and
full tree projections; it does not convert those inputs into real captures.

Dependencies add direct edges only to already-locked `hmac = 0.13.0` and aliased
`sha2 = 0.11.0` (`sha2-auth`), both MIT OR Apache-2.0 as verified in their installed
crate manifests. Existing `sha2 = 0.10.9` remains unchanged. Actual root and fuzz
Cargo resolution changes no package version, checksum or source pin. Hashing
and native authentication do not change EMP, generated bindings, HTTP or DB
contracts, original recovered sources or canonical task acceptance.
