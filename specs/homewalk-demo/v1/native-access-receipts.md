# Native historical consent and export receipt consumers

Status: unreleased Engram-owned C-02 receiving contracts, not current consent,
export permission, native execution or complete E-03/cross-repository acceptance.
The maintainer's [bounded campaign approval](../../../docs/campaigns/persistent-memory/APPROVALS.md)
covers creating these contracts. Existing EMP, exact signed Events, schema
registries, import-v1/v2 identities and source-policy precedence are unchanged.

## Explicit source-family binding

The ten-document native assertion did not finalize serialized families for roles
9 and 10. This additive receiving profile selects actual native **per-request**
outputs, with operation exactly `EXPORT`:

| Signed document role | Exact native family | Engram machine schema |
| --- | --- | --- |
| 9 `CONSENT_RECEIPT` | `consent_records_contract.py::evaluate_request` | `config/schema/homewalk-native-consent-receipt-v1.schema.json` |
| 10 `EXPORT_RECEIPT` | `privacy_contract.py::authorize_access` | `config/schema/homewalk-native-export-receipt-v1.schema.json` |

Both preserve original fields and `schema_version: "1.0.0"`, without a new wire
wrapper. Neither a contract-test summary nor the iOS seal/publication receipt is
an access decision. The exact Homewalk source pin is
`fceb11b0879f276d4a7094dfaada74a9c7df1810`:

- [Consent per-request evaluation and hash recipes](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/consent_records_contract.py#L461).
- [Privacy access decision](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/privacy_contract.py#L205).
- [Participant alias and canonical scope forms](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/participant-record.schema.json).

These links identify inspected sources, not redistribution permission. Fixtures
and oracle implementations here are independently Engram-authored synthetic
values; no Homewalk implementation, private corpus or native execution is vendored.

## Intrinsic checks and distinct hashes

`decode_consent_receipt(exact_bytes, maximum_bytes)` yields opaque
`HistoricalConsentReceipt`; `decode_export_receipt` yields opaque
`HistoricalExportReceipt`. Closed typed JSON rejects duplicate, missing and
unknown fields, nulls, non-boolean booleans and unknown versions/enums. Each
result retains the SHA-256 of the exact supplied UTF-8 bytes. That digest is
distinct from the native canonical JSON receipt digest.

Consent requires native AUTHORIZED/true/EXPLICIT_CONSENT_ACTIVE_AT_COMMIT,
RESTRICTED privacy, one to 64 sorted unique participant IDs with one common
nonzero site scope, the same number of unique valid aliases, sorted lowercase
consent-record digests, and a valid explicit zone ID. Aliases retain participant
order; they are not independently sorted. Hashes retain native nondecreasing
ordering: this consumer does not invent hash uniqueness or infer that a supplied
digest proves the corresponding consent record exists.

Recompute operation identity from exactly `operation`, `purpose`,
`participant_ids`, `consent_record_sha256`, `zone_id`, `commit_at_utc`, encoded
using Python sorted compact JSON, ASCII escaping and UTF-8. Its identifier is
`consent-access-` plus the first 24 lowercase SHA-256 hex characters. Separately
recompute the whole native receipt excluding only `operation_receipt_sha256`;
this includes the operation ID, aliases and plan timestamp. A correctly rehashed
outer receipt with a wrong operation ID still fails.

Export requires native AUTHORIZED/true, exact EXPORT operation, a supported
purpose, canonical tenant/site IDs, a valid original evaluation timestamp and
lowercase complete-label digest. Its self-hash covers every field except
`operation_receipt_sha256`. The selected purpose may be any of the eight native
purposes; the trusted receiving owner must separately authorize that purpose.

The receiving time representation is explicitly RFC3339 with `T` or `t`, an
uppercase `Z` or numeric `HH:MM` offset, a valid calendar date and no leap second.
Original strings remain unchanged for hashes; comparisons match Python aware
datetime microseconds, truncating excess fractional digits before comparison,
including before 1970. Consent commit cannot precede plan; equal microseconds
are allowed. Native consent explicitly converts to UTC, so its resulting UTC
year must remain 1..9999. Native privacy retains aware datetimes and does not
perform that conversion: export accepts valid local-year timestamps whose UTC
comparison key crosses that range. Do not silently conflate the two functions.
Broader ISO forms accepted by native Python requests are unsupported
**receiving representations**, not retrospectively declared invalid upstream.
JSON Schema is insufficient for duplicate detection, calendar/range details,
ordering, cross-field comparisons and either hash; executable checks are required.

The trusted caller supplies a nonzero byte ceiling at most 1,048,576 bytes.
The complete input is charged before JSON parsing; the ceiling is inclusive.
This is a new bounded receiving profile, not a claimed upstream receipt-file cap.
No unknown data, filesystem path, process or network I/O is interpreted. Errors
and default Debug output omit participant IDs, aliases, scopes and source bytes.
Explicit getters are sensitive data for an already-authorized owner, not logs.

## Mandatory receiving owner checks still separate

A consistent historical receipt does not authenticate its producer or establish
current permission. Before effects, the real owner must independently:

1. Resolve every exact signed document through current source admission and
   evidence access/visibility checks; bind verifier/export-policy ArtifactVersions
   to exact trusted configuration. Require actual native verification assertions
   and the complete independently checked archive/index/manifest/tree.
2. Validate original participant, consent and revocation records and scope. Bind
   role 9's selected participant IDs, aliases and consent-record digests to those
   actual records and the manifest/session, not caller claims.
3. Bind role 10's complete-label digest to the manifest's actual privacy object,
   exact tenant/site/session/participants and trusted export capability, purpose
   and exclusive retention expiry. A label's GRANTED state is not a revocation
   authority.
4. Obtain a trusted, complete, fresh current consent state and reevaluate it at
   commit; recheck source/evidence/current consent after I/O and before effects.
   Caller-selected nonrevoked records cannot establish revocation completeness.

These owners remain implementation work. The two opaque receipt types expose no
permission conversion, current-authorized boolean, Claim, qualification receipt
or completed import stage. In particular a valid old AUTHORIZED receipt cannot
override a later revocation. Prior imported immutable history is not rewritten.

Homewalk must consume these exact schema/profile/fixture file hashes at the next
reviewed combined Engram implementation revision, retaining the native pin above.
The currently published `HOMEWALK_HANDOFF.json` remains pinned to implementation
`178ad3e` until a new reviewed delivery explicitly replaces it. Local oracle
agreement is not Swift, device, Homewalk runtime or joint campaign acceptance.
