# EMP Protobuf contracts

Hand-edited Engram Memory Protocol sources live here. Generated bindings belong
under `gen/` and are never edited directly.

## Contract status

The eleven files under `proto/engram/v1/` are an explicit **bootstrap draft**
derived from sections 03 and 04 of `Engram_Product_Spec_v1.0.md`. The original
machine-readable Protobuf bundle referenced by the flattened specification was
not supplied and an exhaustive local provenance search found no recoverable
copy. These files are therefore not recovered originals and are not a published
or released stable EMP v1 contract, even though the prose-selected package is
`engram.v1`.

The public RPC signatures in `services.proto` intentionally follow section 04,
including the direct `SyncMessage` stream envelope and direct domain-message
responses. Inline `buf:lint:ignore` directives suppress only the exact
request/response naming or reuse violation on each prose-mandated RPC; there is
no file-wide exception. Descriptor assertions lock every method's message and
streaming shape. All other `STANDARD` lint rules remain enabled.

The bootstrap also makes prose-named geometry, privacy context, authority, and
commitment surfaces explicit. Geometry currently has typed 2D and 3D region
variants; opaque meshes remain evidence artifacts until a later accepted
contract defines their representation. Frame locators retain scalar presence,
so frame zero is distinguishable from an omitted locator. Action outcomes use
an observed-effect type rather than the proposal-only expected-effect carrier.

## Generation and provenance

`buf.gen.yaml` pins both upstream versions and BSR rebuild revisions for Rust,
Python plus Python type stubs, C++, and TypeScript. `versions.lock` additionally
records BSR image digests, immutable upstream commits, sources, and licenses.
Version plus revision are the executable BSR pins; the digests are audit
evidence because `buf.gen.yaml` does not accept container digests.

Remote generation requires the Buf Schema Registry and is not an offline-
hermetic path. Committed output and its hash manifest keep normal consumers from
needing the BSR. A future air-gapped workflow must mirror the exact generators;
it must not silently fall back to floating local plugins.

Use:

```bash
just proto          # regenerate all four language boundaries
just proto-lint     # Buf STANDARD lint with the documented RPC exceptions
just proto-build    # Buf image plus independent protoc compilation
just proto-breaking # compare with the immutable base-accepted draft descriptor
just proto-check    # full positive, negative, idempotence, and boundary gate
```

## Deliberate draft typing boundaries

`google.protobuf.Any` is permitted only at `EventEnvelope.payload`; its
`type_url` must resolve through the schema registry, and an unknown type may be
quarantined rather than guessed. `google.protobuf.Struct` is used for
namespaced metadata and for still-provisional action, skill, model/policy, and
validator context surfaces. Those latter uses are visible draft typing debt,
not evidence of stable core semantics. Struct's internal map must not be used as
cross-language canonical hash input.

Protobuf-ES emits `int64` and `uint64` fields as JavaScript `bigint`. ProtoJSON
represents those values as decimal strings; TypeScript consumers must not
coerce sequence numbers, byte sizes, epochs, or budgets to `number`.

The gate parses every generated Python/Python-stub file, parses Rust through
non-mutating `rustfmt` emit mode, parses TypeScript with Node, and verifies the
C++ generated include graph. It intentionally does not add or link the four
language runtimes. Exact runtime dependency selection, imports/linking, golden
bytes, and cross-runtime semantic conformance belong to `M0-005`.

## Evolution boundaries

Field allocation and immutable draft-descriptor policy are documented in
[`compatibility/README.md`](compatibility/README.md). `M0-005` owns golden event
bytes, semantic cross-runtime conformance, canonical hash input, and unknown-
field tests. In particular, typed Prost messages do not preserve arbitrary
unknown fields through decode/re-encode; that task must retain original bytes or
use a reflection/dynamic path rather than claiming naïve typed round trips work.

Deterministic serialization is not a cross-language canonical format. Generator
pins and `btree_map=.` reduce drift but do not define Engram content hashes.
The string `VerificationPlanningResponse.recommended_steps` field is an
explicitly provisional bootstrap surface; `M5` owns the typed verification DAG
instead of M0-004 inventing it from incomplete prose.
`M3-001` owns the unreleased Draft operational handshake and exact-version
selection contract used to develop Edge and Hub sync implementations.
`M12-001` owns the stable-v1 freeze, support window, public release policy, and
creation of the first honestly named released compatibility baseline.
