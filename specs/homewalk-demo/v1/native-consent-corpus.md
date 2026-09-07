# Retained native consent corpus consistency

`engram.homewalk-consent-corpus/v1` is an additive, unreleased Engram-owned
auxiliary envelope. It retains three original record arrays (`participants`,
`consents`, `revocations`) and an explicit `contract_version`. Embedded records
retain native `schema_version: 1.0.0`. The closed machine schema is
[`homewalk-consent-corpus-v1.schema.json`](../../../config/schema/homewalk-consent-corpus-v1.schema.json).
This is not a replacement native document role, signed Event, source admission,
consent policy, or native contract-test receipt.

## Interface and authority

`decode_consent_corpus(exact_bytes, maximum_bytes)` returns opaque
`ConsentCorpusConsistency`; `evaluate_consistency(&corpus, &ConsentRequest)`
returns opaque `HistoricalConsentEvaluation` or a value-free typed error. The
caller supplies a nonzero byte budget, capped by the receiving profile at
64 MiB. Native collection maxima remain 64 participants, 4096 consents and
4096 revocations. All records are validated before any successful result.
The original input bytes, array ordering, scope and raw hash remain available.
There is no public corpus/result constructor, deserialization bypass, current
`authorized` Boolean, capability constructor or side effect. Debug/error text
is redacted. Explicit receipt bytes and participant getters are restricted
source data and must not be placed in ordinary logs.

The output reproduces the original native per-request receipt, including its
historical `AUTHORIZED` field. That field means only that the supplied corpus
produces that historical decision under its supplied request. It does not prove
the participant, attestation evidence, representative, verification receipt,
audit history or corpus is authentic, legally sufficient, complete or current.
The evaluator does not perform native capability/root authorization. The Hub
must separately establish trusted authority, exact scope/operation/purpose/zone,
complete participant/revocation coverage, current snapshot identity/epoch and
freshness, and re-evaluate current consent before any effects commit. An old
receipt or caller-selected non-revoked list cannot supply those facts.

## Preserved native semantics

- Participant IDs and aliases are unique, site/session scoped, and self-hashed.
  Alias hashes bind tenant/site/session/participant/value with the native domain.
  OPTIONAL is a capture-UX label, never implied consent. Schema-only participant
  applicability/created time is retained, not relabeled current authorization.
- Consent binds the exact participant record; validates explicit authority
  metadata, sorted purposes/modalities/zones/lineage and all native closed fields;
  and retains GRANTED versus DENIED. Effective time precedes exclusive expiry;
  retention cannot exceed consent expiry. A retention expiry preceding effective
  time is native-valid record data but cannot authorize use at that effective
  time. The receiver does not silently strengthen the original interval rule.
- Consent array order is `(effective UTC microseconds, consent_id)`. Evaluation
  selects the greatest effective tuple not after commit; a later DENIED record
  cannot fall back to an older grant. Every named participant needs an explicit
  grant for the exact purpose and ALLOW zone. Expiry is exclusive.
- Revocations bind exact prior consent and participant, require all eight
  protected operations, native scope/purpose conditions, authority, timestamps,
  audit/event/head, deletion identity/queue and both record/operation hashes.
  Revocation arrays use nondecreasing effective/ID order. Native validation does
  not forbid duplicate revocation IDs/records or require each audit prior head
  to equal the preceding supplied record's new head; this consumer does not
  invent either guarantee. Lineage is the native sorted unique digest set, not
  proof of complete ancestry. QUEUED is not proof of executed deletion.
- An effective ALL or matching-purpose revocation blocks the participant even
  if a later grant exists. A revocation after planning and at/before commit is
  `RevocationRace`; one effective at/before planning is `ConsentRevoked`.
  These typed errors preserve the native distinction without revealing IDs.

## Hash and representation domains

Raw envelope SHA-256 covers every retained byte. Record/receipt hashing uses
the original Python sorted compact JSON with default `ensure_ascii=True`, not
RFC 8785 or reserialized signed Event bytes. Hash material retains mathematical
integer versus float encodings, Python integer `-0` normalization, floating
signed zero and Unicode escaping. Complete alias, consent, audit, deletion,
revocation and request-receipt preimages follow the pinned native owners.

The receiving representation supports Unicode scalar values; lone escaped
surrogates are unsupported, not a claim that Python's native JSON reader rejects
them. Native session-time integer fields accept integral floating encodings;
their actual mathematical value must satisfy the native maximum
9223372036854775000 without truncation or rounding into range.

Date-time values retain original strings in hash material. Receiving lexical
support is RFC3339 with local years 1–9999, T/t, explicit offset and no leap
seconds. Comparison uses exact integer UTC microseconds, truncating fractional
digits as Python does, including before the epoch. Source `parse_utc` fields
also require representable UTC years 1–9999 because the native owner calls
`astimezone(UTC)`. Participant `created_at_utc` is schema-only: lowercase z and
valid local timestamps spilling outside that UTC-year range are allowed. Native
request parsing alone accepts some broader ISO forms; unsupported receiving
lexical forms are an explicit receiving restriction, not newly invalid native
records. No captured clock or physical-time qualification is inferred.

## Source and compatibility provenance

Read-only inspection pins Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810`:

- [Consent source owner](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/consent_records_contract.py)
  defines hashes, record validation, ordering and per-request evaluation.
- [Participant schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/participant-record.schema.json),
  [consent schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/consent-record.schema.json),
  and [revocation schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/consent-revocation.schema.json)
  define native closed fields and intrinsic collection/number limits.
- [Participant-consent contract](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/docs/contracts/participant-consent.md)
  distinguishes technical provenance, actual authority and deletion execution.

The Rust implementation, JSON schema and synthetic Python oracle are authored
for Engram. No upstream implementation/example bytes are vendored and no license
for unrelated Homewalk paths is inferred from the golden-v2 CC0 fixture notice.
Homewalk must consume the exact Engram contract/schema/fixture hashes recorded
in the eventual reviewed delivery lock; the source pin and contract name alone
are not cross-repository acceptance. Original recovered source bundle, canonical
task statuses, EMP descriptors, routes, Event signatures, source-policy rules,
retention behavior and native producer code are unchanged.
