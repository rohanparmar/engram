# Pinned native package-index consumer

This unreleased Engram decoder checks the native index format at Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810`. It is an index-consistency consumer,
not a native verifier, authentication receipt, source admission, current consent,
archive/member read, FULL_HASH_TREE proof, device qualification or Claim permit.
An otherwise consistent index may describe bytes that do not exist.

## Public seam and resource ownership

`engram_core::homewalk_native_index::decode_package_index(wire,
maximum_manifest_bytes)` requires a nonzero explicit caller byte budget before
JSON parsing. The authenticated document owner must supply its own bounded
server-configured limit. There is no default, path, URL or capability argument.
Returned index and member fields are private, with immutable metadata getters;
default index diagnostics are redacted and errors carry no document values.

The decoder preserves exact original bytes, requires canonical JSON equality,
and rejects duplicate/unknown keys, missing fields, noncanonical integers and
unsupported constants. All sizes remain exact `u64`; no binary64 conversion is
used. It checks native entry/path/parent/extension limits, checked aggregate
sizes, content-addressed paths, kind/media/compression rules, one matching
session manifest, artifact session scope, privacy and applicability. Entry paths
and parent digests must already be strictly ordered; input is never normalized.

The native format limits are 65,536 entries, 240-byte paths, 128 parents per
entry, 32 extensions, 68,719,476,736 uncompressed bytes per entry,
549,755,813,888 total stored/uncompressed bytes, and compression ratio 100.
These metadata limits are not the separate native archive-runtime limit 64 MiB.
Successful parsing does not authorize either amount of physical I/O.

Unique path lookup is exact. The native builder/schema do **not** require unique
artifact IDs across different paths. Artifact lookup therefore returns none,
one entry, or `AmbiguousArtifact`; it never chooses a first match. A later native
origin owner must resolve/reject ambiguity before constructing any private proof.

## Hash recipes

- `exact_sha256`: plain SHA-256 of the complete original index bytes.
- `index_sha256`: SHA-256 of canonical JSON excluding **only** `index_sha256`.
- `content_sha256`: SHA-256 after the native
  `homewalk-package-logical-content\0v1\0` domain. Each frame is big-endian
  u32 label-byte-count, label bytes, big-endian u64 value-byte-count, value bytes.
  Digest values are lowercase ASCII hexadecimal, not raw 32-byte digests. Entry
  uncompressed size is encoded as eight big-endian bytes. Exact source field
  order includes ordered entries, parents and extension names; stored sizes,
  compression and parent receipt are deliberately outside this logical digest.

The pinned [layout algorithm](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/layout.rs)
and [index schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/package-index.schema.json)
jointly define these checks. Native builders sort their output; this consumer
rejects noncanonical received ordering instead of repairing retained bytes.
No native implementation is vendored. The existing
[assertion contract](README.md#native-producer-assertion) retains all ten document
roles and all four independent verification aspects; index parsing cannot fulfill
the other owners. In particular direct native `verify_package` copying root fields
does not substitute for reconstructing and verifying the whole hash tree.

## Fixture provenance and evidence

The original [golden index](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/fixtures/homewalk/golden-v2/package-index.json)
is retained as `fixtures/native-package-index.base64` because its original JSON
has **no trailing newline**. Decoding that base64 yields raw SHA-256
`fec86d65b92ec14089581f0cdd51e0f532082bd38fd3e1bab9b3a7cb42e7e947`,
self-hash `15e1488cdaeec1531442a0b316db49c2d5c17eeff6351ce07f9dac515550be9e`,
and logical hash `29f724bd2337e54a803e8d8d1e7b5ec4f90391b35b07300cad881f6a2283a9ae`.
The fixture-specific [CC0 notice](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/fixtures/homewalk/golden-v2/LICENSE.txt)
was re-read before copying; the existing retained notice is
`fixtures/Homewalk-LICENSE.txt` (SHA-256
`cce11ce38941803d2fcaeb6d128ed8d7fbe41ae5d0aea91925f2c1a0df002341`).
This grant covers synthetic fixture data, not Homewalk implementation code.

`tests/homewalk_demo/generate_native_index_vectors.py` independently implements
the native framing recipe using Python's integer/JSON/hash primitives. It first
reproduces the original canonical golden bytes, then produces eleven disclosed
synthetic variants in `fixtures/native-index-vectors.json`. No generated Engram
codec or production decoder is imported. Rust consumes these independent wires;
large resource endpoint controls are built at test runtime, not large committed
blobs. Format consistency and fixture tests do not establish actual Homewalk,
native archive execution, device evidence or cross-repo acceptance.
