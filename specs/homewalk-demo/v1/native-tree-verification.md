# Native tree verification document and receiving consistency

Status: unreleased Engram-owned C-02 contract creation and pure E-03 receiver.
Not native execution, source qualification, ZIP verification, Swift compatibility,
cross-repository acceptance, or complete campaign acceptance.

The [machine schema](../../../config/schema/homewalk-tree-verification-document-v1.schema.json)
defines `engram.homewalk-tree-verification-document/v1`, an original retained
role-7 document. The path above is resolved relative to this file by consumers;
its repository location is `config/schema/homewalk-tree-verification-document-v1.schema.json`.
It serializes the pinned native receipt plus the missing original request and
materialization inputs. Homewalk defines the Rust receipt value, not this JSON
format. The existing `homewalk-fceb11b-native-verification/v1` assertion still
requires **actual successful native verification**. Receiver recomputation
supplements that producer assertion; it cannot fabricate or witness its execution.
No protobuf, Event, schema registry, route, import-v1/v2 bytes or hash recipe changes.

## Original inputs and exact retained bytes

Required projection fields are `contract_version`, `archive_sha256`,
`hash_tree_exact_sha256`, `build_request`, `leaf_bindings`,
`final_receipt_payload_profile`, and `native_receipt`. All objects are closed;
duplicate/unknown fields, missing fields (including required nulls), unknown
versions/enums and non-unsigned-integer numeric tokens fail closed. JSON Schema
alone cannot enforce duplicate occurrences or lexical integer spelling: the
receiving preflight is required. Retain original UTF-8 bytes; whitespace and key
ordering do not change decoded semantics but **do change exact document SHA-256**.
Never substitute native framed hashes, JSON selfhashes or normalized JSON bytes.

`build_request` retains original schema version, algorithm, canonicalization,
session, parent receipt, privacy, applicability and degradation. Original request
privacy is not the tree/receipt's strictest-leaf label. Session and the original
request's privacy/applicability/degradation must agree with the typed native
package index. The independent request digest binds the original values.

The surrounding admitted producer assertion retains source scope, import
revision, native profile, actor/verifier/export-policy identities and signed
document selections. This document does not replace or redefine those types.
The projection is a separately retained sidecar, not a member of an archive whose
exact digest it contains. It cannot overwrite an existing native receipt file.

## Exhaustive materialization

`leaf_bindings` has one entry per canonical tree leaf, in order with contiguous
`leaf_index` values. Each entry contains exactly `leaf_index`, `member_path`,
`offset_bytes`, `length_bytes`. The locator is the exact archive/index identity
plus unique original member path, never a logical ID, label, filesystem path,
media timestamp, decoded pixel or invented Engram Entity ID.

The caller supplies original tree/projection bytes, an exact archive SHA-256,
typed `PackageIndex`, and a borrowed complete path-to-decoded-bytes map including
`index/package-index.json`. The pure receiver checks exact index bytes, every
indexed member's full SHA-256 and uncompressed size, exact path-set coverage,
and the native member-count/decoded-byte ceilings. It does not parse or attest
the ZIP, compression or HMAC: the native archive owner must independently do so.

The opaque result retains `index_exact_sha256`, computed by the typed index
owner from the actual canonical index bytes checked above. Receipt composition
must match that digest to the actual archive's index. The separately retained
`archive_sha256` is a supplied projection label, not a hash computed from ZIP
bytes by this tree verifier; that label alone cannot bind the checked materials.

Each range is a nonempty checked half-open slice of original **uncompressed
member bytes**, with overflow and containment checks. Rehash the actual selected
bytes, compare the native leaf length/hash, and forbid privacy downgrade relative
to the bound source. The final leaf must be an entire indexed `RECEIPT` member.
All seven classes, exact canonical leaf order, unique logical identities,
sorted/unique parents, native metadata restrictions, every node/coordinate,
odd-node duplication, content/final roots, tree identity and both receipts are
independently checked. A selected proof or copied root cannot pass.

Logical records requiring reserialization, concatenation or non-retained derived
bytes are **remaining materialization implementation work**. No logical-ID
prefix selects a transformation. Missing ranges return unsupported/pending;
the exact-range receiver does not complete the campaign by narrowing acceptance.
The native `INDEX` class can name a clock/media index; it need not be the final
package index, which can create a receipt/content-root self-reference.

Full-tree consistency covers all declared tree leaves. It neither proves that
every archive member is a Merkle leaf nor that repeated selections are independent
physical roots. Source meaning, privacy access/retention, consent, qualification,
identity, current authorization and Claims remain separate owner checks.

## Final payload profiles

No parser fallback or permissive extra keys are allowed. The explicit discriminator
selects exactly one profile:

| `final_receipt_payload_profile`                           | Exact accepted payload                                                                                     |
| --------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `engram.homewalk-final-package-receipt-json/v1`           | Closed JSON: `content_root_sha256`, `status` exactly `PASS`.                                               |
| `engram.homewalk-final-package-receipt-golden-v2-json/v1` | Same plus `fixture_id` exactly `homewalk-golden-v2`.                                                       |
| `engram.homewalk-final-package-receipt-test-text/v1`      | Exact ASCII `final-package-receipt\ncontent_root_sha256=<64 lowercase hex>\n`; no inferred payload status. |

The payload root and leaf metadata binding must both equal the independently
computed content root. Hash the **exact payload bytes**, including whitespace,
before adding the final leaf. This check matters because pinned native build
hashes bind final-leaf metadata but do not parse its payload. The native verification
receipt must still be PASS for every profile. Synthetic examples here are not
native or device receipts.

## Hash and receipt rules

The source pin is Homewalk `fceb11b0879f276d4a7094dfaada74a9c7df1810`:

- [Request, leaf, tree and build algorithms](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/hash_tree.rs#L350)
  use u64-BE lengths for both label and value, u64-BE integer values, lowercase
  ASCII hex digests and separate leaf/node/content-root/final-root/identity/receipt
  domains. This is not the package-layout u32-label framing.
- [Verification receipt](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/hash_tree.rs#L796)
  hashes operation, normalized input and expected/actual roots on PASS. Its parent,
  privacy, applicability and degradation are copied metadata, so the receiving
  owner checks them against the independently validated build receipt separately.
- [Native full verification](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/hash_tree.rs#L872)
  can return `Ok(FAIL)`; successful call completion is not PASS. This success-only
  projection requires no failing subtree and exact status, operation ID, input,
  both roots, digest and every metadata field. Check the embedded build receipt
  too; do not rely on native verification to compare all its fields.
- [Sealing](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/seal.rs#L337)
  checks layout/tree request metadata and the final receipt's member binding, but
  does not supply generic bindings for the other leaf classes.

## Trusted budgets and pure result

`verify_full_hash_tree(NativeTreeInputs, NativeTreeLimits)` is the public pure seam.
Budgets are supplied by a trusted receiving owner, never by untrusted JSON:

- `max_document_bytes`: each original tree/projection or parsed final JSON payload.
- `max_json_nodes`: cumulative JSON values, containers and object keys across
  those documents; `max_json_depth`: root depth 1, children/key depth +1, hard
  receiving preflight ceiling 64. Typed collection allocation follows preflight.
- `max_leaves`: each leaf/binding array, also capped by native 1,000,000.
- `max_tree_nodes`: total nodes in the stored full tree and each independently
  rebuilt tree, checked before allocating those rows; native levels remain ≤21.
- `max_parent_digests`: each leaf parent array, also capped by native 1,024.
- `max_member_bytes`: sum of the complete supplied member bytes including index,
  also capped by the native archive decoder's 67,108,864-byte ceiling.
- `max_selected_bytes`: cumulative materialized bytes. Repeated bindings charge
  again, even if their source member is cached; this is not independent-root count.
- `max_leaf_bytes`: each selected leaf, capped by native 1,073,741,824.

The new depth ceiling and caller-budget mechanism are explicitly Engram receiving
decisions under the approved bounded campaign, not claimed original native limits.
No default silently skips data. Exceeding a ceiling returns `ResourceLimit`.
Opaque immutable `NativeTreeConsistency` exposes checked identities/counts only;
it is not an execution, source-authentication, qualification or permission receipt.
Diagnostics and default Debug representations do not expose hostile source values.

## Compatibility, evidence and handoff

The Python oracle and payloads are independently Engram-authored from the primary
recipes; no native implementation or fixture payload is vendored. Source fixture
licenses do not license unrelated implementation code. The oracle's archive
identity is deliberately synthetic: tests exercise decoded member consistency,
not ZIP construction, MCAP validity, captured data or a Homewalk runtime.

The contract manifest records schema, implementation, oracle and fixture hashes.
Homewalk must eventually consume the exact full Engram implementation revision,
this document/schema hash, unchanged source-verification/native profile and
descriptor identities, native full pin, selected final-payload profile, trusted
receiver-budget profile/hash and fixture-manifest hash. There is no joint freeze
or acceptance until the actual consumer exports and compatibility tests run.
