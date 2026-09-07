# Native source-observation consumer

This additive, unreleased Engram consumer reads `AR_ANCHOR` 1.0.0 JSON at
Homewalk revision `fceb11b0879f276d4a7094dfaada74a9c7df1810`. It is not an
Engram Event schema, native validation receipt, identity decision or permission.
Existing protobuf descriptors, Event bytes, v1 routes, Skill hash domains and
source-admission registrations are unchanged. ROOMPLAN remains a separate
continuation; this checkpoint exposes no placeholder ROOMPLAN type.

## Interface and authority boundary

`engram_core::homewalk_native_observations::decode_ar_anchor(exact_bytes,
maximum_bytes)` returns an opaque `NativeAnchorArtifact` or a value-free typed
error. The caller supplies a nonzero byte budget before JSON decoding. Returned
artifacts and anchors have no public constructor or deserialization bypass.
They preserve the original session/artifact/source IDs, self hash, raw hash,
native anchor ID/kind and actual classification source/semantic role. Debug
output is redacted. Labels are neither exported as identity keys nor converted
to canonical Entity IDs. BODY remains BODY; it is not an Engram object/Person.

All native object shapes are closed, with required fields, duplicate-key
rejection, intrinsic bounds and exact transform-reference correlation. Native
IDs are checked against the pinned native schema, never trimmed, normalized or
interpreted using a private-simulator namespace heuristic. Classification must
actually be `APPLE_ARKIT` / `SOURCE_OBSERVATION`. The rigid-matrix epsilon is the
pinned Swift validator's intrinsic `1e-9`, not a claimed measured precision.
The native inclusive anchor validity boundary is retained.

These checks prove only document shape, self-hash consistency and intrinsic
references. A self-consistent caller-written document is not trusted evidence.
The receiving owner must independently bind current authorized CAPTURE bytes,
the original signed EvidenceObject, exact native package/index membership,
consent, source policy, transforms and qualification. No graph is resolved,
package validated, identity allocated, belief written or dispatch enabled here.

## Exact native self hash

The native Python owner hashes `json.dumps(material, sort_keys=True,
separators=(",", ":"), allow_nan=False).encode()` after removing only
`artifact_sha256`. Default `ensure_ascii=True` is significant. Raw input may
remain pretty-printed; its separate SHA-256 covers every original byte. This is
not RFC 8785, the integer-only package-index profile, or an Event/request hash.

The private shared native JSON encoder preserves integer versus float identity (`1`
versus `1.0`), signed floating zero, Python exponent formatting and UTF-16 JSON
escapes. In particular, the integer token `-0` hashes as Python integer `0`,
while `-0.0` and exponent forms such as `-0e-0` remain floating `-0.0`. After
closed JSON validation, a quote/escape-aware lexical pass adjusts only complete
integer `-0` tokens in a scratch parsing buffer to compensate for serde_json's
float classification. No retained byte, raw digest, string or exponent sign is
changed. Native JSON Schema integer fields also accept mathematically integral
float encodings; the checked typed conversion does not rewrite hash material.
`serde_json`'s existing pinned dependency enables `float_roundtrip` because an
independent decimal regression otherwise decoded one ULP incorrectly. No
package/version/lock change is made. Cargo feature unification means this parser
feature also applies to other workspace users of that dependency; the complete
combined gate must verify compatibility, not borrow prior-checkpoint results.

## Primary sources and fixture provenance

Read-only authenticated source inspection used the fixed Homewalk revision:

- [AR schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/ar-anchor-artifact.schema.json)
  owns the closed fields, native IDs, bounds and source classification.
- [Native Python validator](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/spatial_artifact_contract.py#L137)
  owns self hashing, scope, freshness and actual graph-resolution checks.
- [Swift spatial contracts](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/apps/ios-capture/Sources/HomeWalkCapture/SpatialArtifactContracts.swift)
  own native Codable records and intrinsic rigid/reference checks.
- [JSON Schema numeric semantics](https://json-schema.org/understanding-json-schema/reference/numeric)
  distinguish mathematical integers from their JSON lexical encoding.

The seven base vectors, nine signed-zero controls and eight collection-endpoint
hash recipes are independently Engram-authored synthetic data, regenerated
by `tests/homewalk_demo/generate_native_observations.py`. Python's standard
library provides the independent hash oracle. No Homewalk implementation or
example is copied: the upstream CC0 notice is scoped to
`fixtures/homewalk/golden-v2`, not the spatial `examples/` directory. Inspection
does not prove Homewalk/Swift/device execution or cross-repository acceptance.

Collection recipes independently pin hashes for actual anchor counts
0/1/65,536/65,537 and lineage counts 0/1/128/129. Rust builds the complete
documents, matches their exact raw hashes against Python, then calls the public
decoder with sufficient byte budget. This avoids committing giant duplicated
raw fixtures without omitting inclusive-limit or overflow evidence.
