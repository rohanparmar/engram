# Native MODEL proposed-Claim receiver profile

Unreleased Engram-owned C-02/E-03/E-04 clarification. This opt-in profile stores
unqualified proposals, not testimony, source qualification, accepted Beliefs or
Homewalk acceptance. Original source files, released precedence and native
`fceb11b0879f276d4a7094dfaada74a9c7df1810` bytes remain unchanged.

## Explicit receiving configuration

`NativeIdentityMappingOwner::with_proposed_claims(NativeProposedClaimPolicy)` is
an immutable trusted startup opt-in. Existing constructors create no Claims.
There is no HTTP installation or policy activation. `from_trusted_local` takes
the actual `LocalHomewalkContext`, an explicit canonical `ClaimScope`, and at
most 8192 original UTF-8 JSON bytes. All fields below are required, string-valued;
unknown or duplicate fields are refused. Whitespace changes change the hash.

| Field | Required value |
| --- | --- |
| `contract_version` | `engram.native-proposed-normal-location/v1` |
| `status` | `LOCAL_UNQUALIFIED` |
| `predicate` | `normal_location` |
| `subject_type` / `value_type` | `OBJECT_INSTANCE` / `PLACE` |
| `source_role` / `evidence_relation` | `MODEL` / `DERIVED_FROM` |
| `world_profile_sha256` | lowercase SHA-256 of exact current unqualified world-profile bytes |
| `model_binding_event_id` | UUIDv7 of independently signed current MODEL binding |

The candidate's `quality_profile.artifact` must be name
`engram.native-proposed-normal-location`, version `1`, hash SHA-256 of those
exact receiving bytes. This is applicability for storing an unqualified
proposal; MCAP pixels do not establish a taught preference. Native label pairs,
Engram Evidence privacy, canonical Entity PrivacyScope and Claim Scope are
distinct checks, not conversions or Authority. Claim tenant/site/purpose and
privacy must match the receiving context. Both canonical endpoints must have
the explicit receiving Entity privacy scope and current site/purpose visibility.

## Source-to-effect transaction

The existing READ COMMITTED native import owner retains current consent locks,
installation and exact admitted MODEL/HUMAN/CAPTURE/BRIDGE inputs. The unchanged
selected-member invariant requires every candidate selector to be a genuine
selected manifest artifact. It independently opens actual MCAP messages and
the ancillary AR DOCUMENT, checks each native/Evidence privacy pair and binds
the exact native OBJECT anchor to the original observed Entity. BODY/UNKNOWN
never becomes Object/Person. Repeated source reads use the existing aggregate
input budget; all selectors are reopened, not only the identity observation.

The value must be an explicit `canonical_value.entity_id` naming an independently
created canonical PLACE. Import never creates that value, resolves a label, or
derives an Entity UUID. The original `hw:place:shelf` external-value fixture stays
unsupported. The Claim retains the original observed subject even after SAME.
Only separate identity decisions CONFIRM_NEW/SAME enter this first Claim lane.
REJECT/UNRESOLVED retain the existing canonical mapping behavior without new
Claims; those decisions do not fabricate predicate acceptance or resolutions.

Canonical ClaimStore appends `PROPOSED` with the actual MODEL assessment Event
and actor, current resolved model/input/prompt provenance, exact candidate world
time, explicit `initial_confidence_ppm / 1_000_000`, and no Authority receipt.
Identity probabilities, uncertainty and HUMAN identity review are not the Claim
prior. Every exact source Event/reference ordinal gets canonical `DERIVED_FROM`,
never SUPPORTS. Actual HUMAN SAME then uses the complete real affected-Claim
set through the unchanged canonical owner; the SERVICE effect is signed and
admitted before 0033 indexing. Final original/current checks precede commit;
any denial rolls back Claim, Edges, mappings and effects together.

## Stable identity and compatibility

For each framed field, encode its byte length as unsigned 64-bit big-endian,
then the field bytes. Hash domain plus framed fields with SHA-256.

- Claim domain: ASCII `engram.native-proposed-claim/v1` then NUL. Fields:
  tenant UUID bytes, site UUID bytes, UTF-8 purpose, UTF-8 producer namespace,
  actual assessment Event UUID bytes, exact standalone candidate SHA-256.
- Edge domain: ASCII `engram.native-proposed-evidence-edge/v1` then NUL. Fields:
  Claim UUID bytes, evidence Event UUID bytes, unsigned 32-bit big-endian ordinal.
- Result UUID: first six bytes of the actual assessment UUID; byte 6 is
  `0x70 | (digest[0] & 0x0f)`; byte 7 is `digest[1]`; byte 8 is
  `0x80 | (digest[2] & 0x3f)`; bytes 9..15 are digest bytes 3..9.

This derives only Claim/Edge IDs, never Events or Entities. Mutable receiving
policy is excluded from identity: changed content conflicts rather than creating
a parallel assertion. Retry reopens sources/current consent and returns the
same immutable Claim/Edge bytes, including after the observed Entity is merged.
Receipts may retain actual Claim IDs while still `REVIEW_PENDING`; there are no
projection receipts, COMPLETE status or task-acceptance changes.

Homewalk must consume this exact local profile revision and
[`native-proposed-claims.json`](fixtures/native-proposed-claims.json) if opting in,
alongside the separately pinned existing descriptor/handoff. No protobuf,
accepted migration, old fixture or default nine-profile meaning changes.
The real generic projection owner refuses these Homewalk-derived Claims with
`SourceQualificationRequired`; a HUMAN teaching/qualification owner remains
separate. This local fixture does not establish cross-repository acceptance.

## Disjoint-selector compatibility vector

[`native-proposed-multiselector.json`](fixtures/native-proposed-multiselector.json)
is an additive synthetic overlay on the unchanged native mapping and proposed
Claim fixtures. Its SHA-256 is
`f538b2666baa8a5e3d4a544ec512b7c1129475dda80f1b49926ca9b59dad17aa`.
Two separately signed CAPTURE Events select disjoint frames `[0,1)` and `[1,2)`
from the same genuine selected manifest MCAP. Both exact selectors are included
in the signed source assertion, candidate, MODEL assessment and HUMAN review;
only the first is the BRIDGE identity observation. The second therefore requires
its own Claim-source opening and aggregate charge. Native original bytes, roles,
consent, receiving profile and MODEL prior do not change. These selectors remain
**one evidence root**, never independent corroboration or qualification.

Independent Python vectors pin both DERIVED_FROM Edge IDs and the 45,612-byte
aggregate: assertion 1541, consent corpus 2782, native documents 33552, selected
members 1714, selected MCAP catalog reads 1714, ancillary AR 2595, identity parent
MCAP read 857 and extra Claim MCAP read 857. At 45,611 the public owner refuses
before mapping I/O. Missing originals remain evidence-pending; hash mismatch is
terminal quarantine. Extra-source policy denial and post-effect denial roll back
canonical Claims, Edges, mapping/identity effects and newly normalized segments.
This vector is a local receiver compatibility requirement, not a new protocol
version or evidence that Homewalk has consumed the contract.

## Cold-owner reconstruction evidence

The additive `cold_owner` tests discard every admission, native import, identity
mapping, current-consent and catalog owner and their database connections after
a real two-selector MODEL Claim import. Fresh public constructors consume the
retained exact command, trusted local configuration, private IMPORT credential,
original native files and existing database records. The cold path neither
re-enrolls consent, registers MODEL bindings, admits original sources nor indexes
MCAP again. Unchanged retries return byte-identical receipts and preserve the
actual Claim, two DERIVED_FROM Edges, identity and normalized Segment inventory.

Missing extra originals append EVIDENCE_PENDING and recovery revisions without
rewriting earlier effects; tampered bytes remain terminal quarantine. Missing
ancillary AR bytes, a current withdrawal, participant-controller signing-key
expiry and independently issued IMPORT-capability expiry deny new effects.
The expiry cases use actual database time and original public enrollment/grant
issuance, not accepted-row edits or a caller-supplied clock.

This is **cold-owner reconstruction, not operating-system process restart**.
The existing local binary does not install mapping/Claim receiving configuration;
no such product/startup contract is added here. Complete E-03 restart/interruption
acceptance, correction/reversal and positive qualification remain separate.
Profile, descriptor, native roles, original fixture hashes and task statuses do
not change. See `docs/task-reports/E-03-native-cold-owner.md` for exact evidence.
