# Native measurement explanation — local draft

This import-scoped Inspector read exposes retained SERVICE measurement inputs
and the existing conservative candidate qualification. It does not create a
canonical observation, Belief, evidence root, identity mapping or Authority.
It is a bounded implementation of integrated IP-M06 and campaign E-07; broader
query/history/context and positive qualification acceptance remain open.

## Request and current authority

`GET /v1/homewalk/imports/{import_id}/measurements` requires the existing
`X-Engram-Memory-Capability` header. Never place the capability in a URL.
The installation supplies the MemoryRead subject, scope and source/consent
owners. The caller cannot select an Entity, evaluation time, profile or threshold.
Capability authentication precedes semantic path parsing and body polling.
The path is an exact canonical UUIDv7. Queries, Content-Encoding and nonempty
bodies are refused; authenticated body ingestion has a two-second deadline.
The owner deadline is 30 seconds, including its mutex wait.

Current access and exact native source checks run through the existing consuming
MemoryRead owner. The already decoded explanation and installed artifact refs
are returned together; no second metadata read or canonical write grants access.
The existing keyless reader cannot import, teach, create mappings, index evidence
or repair missing catalog bindings. Withdrawal requires a fresh refusal.

Responses and refusals carry `Cache-Control: no-store` and
`Vary: X-Engram-Memory-Capability`. Refusals are generic: invalid request 400,
current denial 403, resource limit 413, invalid stored state 500, missing
installation/storage 503. A missing measurement profile is 503. A valid installed
profile whose artifacts or SERVICE allowlist differ preserves the owner's
UNKNOWN/profile-mismatch explanation when the source itself remains admitted.

## Retained representation

The closed representation is `engram.native-measurement-explanation/draft-v1`;
`api/openapi.yaml` defines every required field. At most 256 candidates, 256
measurement Events and 256 source selectors per Event are returned. Complete
serialized UTF-8 JSON is at most 1 MiB; oversized results refuse as a whole.
These response limits do not claim an equivalent resident-memory quota.

- `checked_at` is the trusted database evaluation time. `measured_at` and
  `measurement_valid_time` retain signed source time separately.
- Exact times retain decimal seconds, integer nanoseconds and consistent RFC3339.
  All uint64 values use canonical decimal strings. Unknown uncertainty is null;
  explicit zero remains the string `0`. No future age is clamped to zero.
- Each measurement preserves its Event ID, actor ID, exact Event-wire SHA256,
  full candidate tuple, selected source Event/ordinal pairs, frame, six-coordinate
  bounds, optional errors, and signed clock/frame/quality artifact references.
  Ordinal zero is a valid explicit selector. Source selectors are not independent
  evidence roots or download URLs.
- `installed_measurement_artifacts` contains clock, frame and quality references
  separately from the source's signed references. Each uses existing full enum
  names, exact hash profile, artifact name/version and lowercase content hash.
  A configured artifact is not empirical qualification.
- Candidate verdicts preserve every owner reason, including native/model/identity
  restrictions. Geometry/freshness success cannot override UNKNOWN qualification.
  Candidates sort by ID; sources sort by candidate ID then Event UUID.
- `canonical_observations_available` is always false. Request digest, world-profile
  digest and source-policy digest preserve their distinct owner-defined recipes;
  none is relabeled as a raw Event digest or independent-root count.

## Explicit local installation

The existing native identity reader installation remains required. Optionally add
both `ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_FILE` and
`ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_SHA256`. Both absent preserve
identity-only startup. Either present requires both plus the complete native reader
configuration; empty and non-UTF-8 settings refuse startup before listening.

The pinned closed descriptor is `engram.local-native-measurement-reader/v1`,
at most 64 KiB. It supplies `source_profile_sha256`, an explicit unique canonical
UUIDv7 `service_actor_ids` list of 1..256 items, and `clock`, `frame`, `quality`
entries each containing `path`, exact-byte `sha256`, and full artifact `reference`.
The source fingerprint is the canonical LocalHomewalkContext profile fingerprint,
not the raw source-profile file hash. It must match the installed native context.

Artifact files retain existing closed `engram.homewalk-clock-limits/v1`,
`engram.homewalk-frame-limits/v1`, and `engram.homewalk-quality-limits/v1` contracts.
Each is 1..16,384 bytes; its file pin and reference content hash must both match.
`MeasurementProfile::from_retained` validates exact kinds, versions, names,
finite limits and the SERVICE allowlist. No defaults, model promotion, source role
issuance or new qualification thresholds are supplied by this consumer.

Rollback removes the two measurement variables together and restarts Inspector,
or restores the preceding binary/configuration pair. Retained source data and
reviews are not deleted. No schema migration, EMP/protobuf release, generated
client change, new external dependency or redistribution terms are introduced.
The existing workspace validators dependency is promoted from test-only to
runtime scope for the canonical verdict/version; its version stays pinned.
Implementation is original repository work under its existing Apache-2.0 license.
Fixture checks do not qualify real Homewalk capture, clocks, models or devices.

## Validation status

Implementation and acceptance evidence are tracked in
`docs/task-reports/E-07-measurement-consumer-20260911.md`. No completed runtime,
browser or real-capture acceptance is inferred from this draft contract alone.
