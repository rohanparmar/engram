# Pinned native session-manifest consistency

This approved, unreleased C-02/E-03 consumer slice implements Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810` SESSION_MANIFEST and the actual
MANIFEST_VALIDATION_RECEIPT dictionary returned by the native Python validator.
It adds no Event registration, HTTP route, database effect, consent authority or
native qualification. The [import/review RFC](../../../docs/rfcs/proposed-homewalk-import-review-contract.md)
and [campaign approval](../../../docs/campaigns/persistent-memory/APPROVALS.md)
remain authoritative; no original task is promoted to accepted/DONE here.

## Rust interface

`engram_core::homewalk_native_manifest` exposes:

- `ManifestParseLimits::new(maximum_bytes, maximum_depth)`: explicit trusted
  byte budget and supported nesting depth 1..64, checked before allocation of
  parsed objects. There is no implicit unlimited/default parse profile.
- `decode_session_manifest(bytes, limits)`: opaque `NativeSessionManifest`
  after complete supported-profile intrinsic schema, reference and hash checks.
- `ManifestValidationInputs::pinned_fceb11b()`: immutable installed identities
  of the exact five native input files, not caller-asserted digest matches.
- `decode_manifest_validation_receipt(bytes, &manifest, &inputs, limits)`:
  opaque correlated receipt facts, never proof that a producer executed.

Manifest getters preserve original session/site/participant/artifact IDs,
artifact content hashes/counts/stream references/roles/privacy, status,
applicability/degraded/parent lineage, original creation time and its native
microsecond comparison key. Complete privacy-label canonical bytes are available
for later exact correlation; they are not an authorization token. Receipt getters
preserve its original operation/session/path/root and raw/native receipt hashes.
Returned types have no public or Deserialize construction path, and Debug/errors
do not disclose source records. No original path is opened by these consumers.

## Intrinsic native semantics

The manifest consumer covers every required field and native conditional shape,
all nested unknown/duplicate-field rejection, native version/ID syntax and scope,
ordered unique IDs/model tuples/clock segments/lineage, exact required-versus-
available capabilities, stream/clock/artifact/interruption references, source
privacy ordering and temporal conditions. OPEN/FINALIZED/ABORTED/PARTIAL and
APPLICABLE/DEGRADED/NOT_APPLICABLE remain distinct. Missing optional extensions
are accepted, as are up to 32 correctly named scalar `x-...` extensions.

The native session and privacy schemas are intersected: sessions require 1..64
participants, while PUBLIC privacy labels allow no subjects. Thus PUBLIC session
manifests are intrinsically invalid at this pin; this is not a new Engram privacy
policy. Exact privacy target/site/subjects must match the session, CAPTURE must
occur in allowed purposes, and the complete privacy label's own `label_id` must
match its canonical preimage. A self-consistent UNKNOWN, DENIED or WITHDRAWN
consent label can be valid metadata; none grants current access. Native privacy
validation does not establish current consent, expiry or revocation completeness.

Actual native maxima are preserved: participants/streams 64, clocks/models 32,
segments per clock 1,024, artifacts/interruptions 4,096, ordinary artifact/privacy
lineage 128, and extensions 32. Native unbounded scalar strings and narrowing
lineage remain limited by the explicit input byte budget, not invented native
collection caps. Character limits count Unicode scalar characters, not UTF-8
bytes. Byte count is a declaration until the evidence/archive owners verify it.

### Native hash and representation profile

The separate raw SHA-256 covers every original byte, including pretty printing.
The manifest self-hash uses native Python sorted compact JSON, default
`ensure_ascii=True`, excluding only `manifest_sha256`. The privacy label ID uses
the same encoding excluding only `label_id`. Receipt self-hashing excludes only
`receipt_sha256`; its operation ID separately hashes the exact native identity
object. None of these is RFC 8785, the integer-only package-index profile, an
Event BLAKE3 hash or an import request digest.

The existing AR Python-compatible encoder is now a shared private module,
unchanged in behavior. Integer versus float identity, complete integer token
`-0` versus floating `-0.0`/`-0e-0`, Python exponent formatting and Unicode
escaping remain intact. The scratch correction never modifies retained bytes.
Each consumer independently owns shape/duplicate/numeric validation before the
shared encoder. The old AR fixtures and public regression suite remain required.

This receiving profile explicitly supports integer tokens within i64/u64 and
finite f64 floating encodings. JSON Schema integer fields also accept
mathematically integral floating encodings when exactly convertible within the
field's supported u64 range; `2^64` is rejected before a saturating cast. Larger
Python integers are refused rather than rounded. Rust strings support Unicode
scalar values; lone escaped surrogate strings that Python can retain are outside
this receiving representation and fail closed. This is a supported-profile
limitation, not an assertion that the native schema forbids those values.

### Native time comparisons

The private `homewalk_native_timestamp::timestamp_micros` helper validates
RFC3339 calendar/offset syntax using the already locked chrono 0.4.45. The core
adds only that direct dependency edge with default features disabled and `std`
enabled; Cargo regenerates the corresponding root/fuzz dependency lists without
changing any upstream package/version. Workspace feature unification still
requires the parent's new combined gate.

Native date/time schema syntax permits T/t, nonempty decimal fractions and an
explicit timezone. Manifest/privacy fields actually passed through Python
`parse_utc` require uppercase Z or an explicit offset; fractional seconds truncate
to microseconds before comparison. Pre-epoch keys use whole seconds plus positive
subsecond micros, not floating-point Unix conversion. Local years 1..9999 and
valid offsets can produce comparison keys outside UTC years 1..9999: the native
manifest/privacy owners return aware datetimes unchanged. The separate consent
owner's `astimezone(UTC)` restriction must not be silently applied here.

The embedded consent decision timestamp is schema-only at the pinned manifest
owner; its lowercase `z` is accepted for validation without rewriting its original
string/hash. It is not mistaken for one of the fields actually parsed by native
`parse_utc`. Leap seconds, impossible calendar dates/offsets and naive times are
rejected according to the native supported schema/owner intersection.

## Actual manifest-validation receipt

The [closed receipt schema](manifest-validation-receipt-v1.schema.json) describes
the actual existing `validate()` fields; it is an Engram consumer profile, not a
claim that an upstream receipt schema or bridge producer exists. Shape alone is
insufficient: the consumer checks versions, PASS/zero exit, `media_payload_reads`
zero, all seven counts, exact manifest/session/privacy/applicability/degraded/
parent metadata, original paths, operation identity and receipt self-hash.
Native generated count fields use integer JSON tokens; alternate float count
serialization does not pass this exact-output profile.

The [input-pin contract](native-manifest-inputs.json) records SHA-256 values
independently read from all five exact native `INPUT_PATHS`: manifest schema,
privacy schema, session proto, original example and contract documentation.
These immutable compiled pins cannot be replaced by a caller digest map.
The original manifest's relative path adds its exact raw digest to the expected
map; no missing/extra/changed entry is accepted. Native assignment overwrites a
preexisting path. This fixed-source receiving profile permits that collision
only when the actual manifest bytes retain the compiled input digest; otherwise
it would erase pinned source provenance. The restriction is explicit receiving
policy, not a changed description of upstream assignment behavior.

`repository_root` and `manifest_path` remain original source provenance. Root is
an absolute POSIX string; manifest path is relative with no empty/dot/parent
components or NUL. Neither must exist on the receiver, and neither authorizes
local I/O. This is receipt/document consistency, not proof that a source held the
native `session-manifest.validate` capability or performed its claimed work.

## Primary sources and evidence limits

All sources below are pinned primary reads; no upstream implementation/example
is copied into the repository. Engram-authored synthetic vectors use Python's
standard library as an independent canonical hash and datetime oracle.

- [Native manifest schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/session-manifest.schema.json)
  and [privacy-label schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/privacy-label.schema.json)
  own the native fields, conditionals and intrinsic limits.
- [Manifest validator](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/session_manifest_contract.py#L169)
  owns self-hashing, ordering, scope, capabilities/references and actual receipt
  construction at lines 381–427.
- [Privacy validation](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/privacy_contract.py#L140)
  owns label self-hash/ordering and its aware datetime behavior.
- [Consent time owner](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/consent_records_contract.py#L248)
  documents the distinct normalize-to-UTC behavior, not adopted globally here.

An explicitly ignored source-read test can consume a temporary exact original
example and an independently generated Python oracle receipt to test the valid
same-byte input collision. The source example is not redistributed or included
in the evidence archive. This is our Rust consumer running on inspected source
bytes, not Homewalk execution, Swift/device acceptance or a native validation
receipt produced by an authorized runtime.

The Hub still must authenticate current sources/verifier/export configuration,
read authorized exact evidence, verify archive/index/full tree/member bindings,
resolve current consent and perform commit-time rechecks before constructing any
native qualification. These pure consumers cannot advance an import to COMPLETE
or create Claims, identity mappings, projections, physical authority or a release.
