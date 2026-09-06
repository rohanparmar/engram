# Additive reviewed-import inputs

Status: Engram-owned, unreleased C-02 contract creation. Descriptor 13 adds
messages without modifying v1 import, review, mapping, Event or Skill bytes.
See `proto/engram/v1/homewalk_review_inputs.proto` for allocated fields.

## Decision and owner boundaries

Original campaign C-02 creates the missing machine interfaces; E-04 requires
external identity mappings and E-05 requires explicit human teaching and
qualified spatial observations. These are separate facts, not additional
interpretations of an identity CONFIRM_NEW/SAME review. The user's recorded
additive implementation approvals cover this local contract creation, not
Homewalk-native acceptance, measured qualification or protocol release.

All four payloads bind the exact session/package/revision, signed batch Event,
batch payload SHA-256 and standalone candidate payload SHA-256 (without its
enclosing tag/length). These are not Event hashes or reserialized evidence.
Receivers must correlate them with current retained source-policy receipts,
authenticated tenant/site/producer/purpose and canonical evidence selections.
Decoding alone performs none of these owner checks.

- `HomewalkObservedIdentityDeclaration` asserts PUBLIC_OBSERVED provenance under
  a registered BRIDGE source. It binds SUBJECT or ENTITY_VALUE to the exact
  candidate slot and native observed sources. Keys are session-local, scoped
  by the server producer and identity kind; assertion IDs are not object IDs.
  OBJECT excludes Person. No private-simulator provenance is inferred from ID
  spelling; the receiving owner must verify actual native CAPTURE members.
- `HomewalkIdentityMappingEffect` is a BRIDGE/SERVICE-authored receipt of real
  canonical owner effects, not a caller command. Its enclosing signed Event ID
  is the mapping receipt ID; identity history row IDs remain distinct. This
  version is SUBJECT-only with a real assessment/hypothesis. CONFIRM_NEW,
  SAME and canonical RemainUnresolved require a resolution receipt; REJECT
  does not. SAME requires a merge; compensation requires a previous receipt.
  ENTITY_VALUE may be declared but cannot borrow SUBJECT assessment/effects.
- `HomewalkPredicateTeaching` is an explicit HUMAN assertion of `owned_by` or
  `normal_location`, binding signed Scope, subject, exact entity value, source
  selections, validity and optional correction lineage. A canonical Person
  UUID remains independent of observed OBJECT declarations. This assertion-only
  version does not translate identity rejection into predicate retraction;
  retraction retains its separate canonical validation/history path.
- `HomewalkObservationMeasurement` is signed by an explicitly configured
  SERVICE measurement owner, not MODEL or an ordinary HUMAN reviewer. It binds
  exact clock/frame/quality artifact references, source selections, measurement
  time/validity and explicit uncertainty. Optional canonical metric Region3D
  bounds each require a finite nonnegative error bound in the same source
  frame. It contains no root IDs, confidence, qualification boolean or caller
  thresholds. The receiver resolves independent roots and applies its own
  configured limits; absent limits or unsupported geometry remain UNKNOWN.

The new closed wire profile requires known fields in generated serialization
order, exact re-encoding equality, at most 1 MiB, 4096 field occurrences and
eight message levels, with bounded identifiers and ordered evidence selections.
This profile applies only to these payloads. Signed Event wire is retained
verbatim and is never normalized. Registration in a new schema profile must
not rewrite existing five-entry source or one-entry model-binding registries.

`review_input_schema_registrations()` exposes exactly the four new entries;
`reviewed_source_schema_registrations()` explicitly composes the original five
entries and those four. Its full nine-entry registry receipt is distinct even
for an unchanged EvidenceObject. A receiving owner must preserve the original
full registry identity on retry/read, not merely match an individual schema
entry. Current policy checks remain mandatory. The v1 source route does not
automatically accept this v2 profile. Mapping-effect ingress is owner-only;
a valid BRIDGE payload cannot manufacture actual identity effects.

Rust and Python expose `decode_observed_identity_declaration`,
`decode_identity_mapping_effect`, `decode_predicate_teaching`, and
`decode_observation_measurement`. They verify shape only. In particular an
absent optional `clock_uncertainty_ns` remains absent, not measured zero;
missing geometry, precision inputs or receiver limits cannot qualify a Claim.

Synthetic codec fixtures are not signatures, qualification results, canonical
owner effects, native/device execution or cross-repository acceptance evidence.
