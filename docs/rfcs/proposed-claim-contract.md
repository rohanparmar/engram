# Proposed append-only Claim contract

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the missing public semantics required to complete M2-002.
An Engram Claim is an immutable, defeasible assertion. It is not a current
Belief and never grants physical-action Authority. A correction, contradiction,
redaction receipt, or lifecycle change appends new history; it does not rewrite
or delete the original Claim.

The proposal adds per-Claim model provenance, embodiment applicability, and an
authority receipt to the draft EMP Claim message. It also makes duplicate Scope
fields consistent and requires exact nanosecond-preserving persistence beside
lossy database query projections.

Until this RFC is accepted, implementations may retain these fields in explicit
internal typed columns, but must not hide them in `metadata`, change the public
Protobuf, or claim EMP interoperability.

## Motivation

The M2-002 task requires source Event, Actor, and model provenance, embodiment
constraints, and an authority epoch. The current draft `engram.v1.Claim` cannot
represent the model receipt, embodiment constraints, or authority binding.
It also repeats Site, privacy, and time concepts between top-level fields and
`Scope` without defining consistency rules.

The relational bootstrap is useful but not lossless for the draft EMP value
surface. PostgreSQL `timestamptz` and `interval` cannot reconstruct Protobuf
nanoseconds or Duration semantics, PostGIS geometry does not retain the EMP
shape discriminator and coordinate frame, and bytes and spatial-pose values are
absent. Those gaps must remain visible rather than being relabeled as complete.

## Detailed design

### Claim meaning and immutability

A Claim records what one proposer asserted, when Engram learned it, when it was
said to apply to the world, and the exact provenance and applicability attached
at append time. Acceptance proves only that the record is structurally valid
and authorized for storage. It does not establish truth, currentness,
permission, or safe physical applicability.

`claim_id` is immutable. `recorded_at` is assigned by the durable recorder.
Every other field participates in duplicate classification. An exact retry
returns the original receipt and record time. Reuse of a Claim ID with different
content is a conflict. Lifecycle changes use a new Claim or a typed Claim edge.

### Typed value and time

Exactly one `ScalarValue` arm is required. All eleven draft EMP arms remain
distinct. Implementations reject unknown arms and non-finite floating-point
values. World-valid time is half-open `[start, end)` with a finite start and an
optional end strictly later than the start. Record time is independent: a late
report may validly describe earlier world history.

Canonical durable storage retains exact Protobuf bytes or an equivalently
specified lossless representation, including seconds and nanoseconds. Database
timestamps, ranges, intervals, JSON, and spatial columns are query projections
only and must be checked against the canonical value. Legacy rows whose lost
precision cannot be recovered retain an explicit legacy contract version.

### Scope and privacy consistency

The top-level `Claim.site_id` must equal `Claim.scope.site_id`.
`Claim.privacy_class` must equal `Claim.scope.privacy_class`. Claim world-valid
time and optional Scope-valid time remain separate: the former states when the
assertion applies; the latter limits where or when the record may be used.

The candidate keeps one exact purpose, matching `Scope.purpose`, and a bounded
set of exact visibility groups. Storage admission requires the Claim's Site,
source Event, proposing Actor, subject Entity, and any Entity-valued object to
be visible in the authenticated tenant, Site, and purpose. Privacy entitlement
and visibility-group authorization remain separate policy work; storing a class
never proves a caller may read it.

### Model provenance

Add a per-Claim model receipt rather than relying on a response-level model:

```proto
message ClaimModelProvenance {
  ArtifactVersion model = 1;
  bytes input_hash = 2;
  bytes prompt_hash = 3;
}
```

It is required exactly when `proposer_type` is `MODEL` and absent otherwise.
Model Claims enter as `PROPOSED`; model output cannot directly materialize a
Belief or a more authoritative initial status.

### Embodiment applicability

Add an explicit wrapper around the existing `EmbodimentRequirement` vocabulary:

```proto
message ClaimEmbodimentApplicability {
  repeated EmbodimentRequirement all_of = 1;
}
```

An absent wrapper or empty `all_of` means portable semantic knowledge. Every
present requirement is conjunctive. M2-002 retains the exact immutable
requirements but does not evaluate compatibility. A later compiler evaluates
them against a versioned RobotManifest immediately before physical use. Scope
controls where memory may be used; embodiment applicability controls whether a
physical realization is compatible. They are not interchangeable.

The wrapper narrows the imported minimum/maximum vocabulary by rejecting the
`ScalarValue.entity_id` arm. Capability bounds describe comparable values,
not Entity identity; admitting hidden Entity references here would also bypass
the normalized Claim/Entity merge-lineage contract. A future capability that
needs an Entity association must add an explicit typed, normalized relation
rather than smuggling identity through a range bound.

### Authority receipt

Add an explicit optional historical binding:

```proto
message ClaimAuthorityReceipt {
  bytes authority_id = 1;
  uint64 authority_epoch = 2;
}
```

Absence means the Claim is not authority-bound. Presence requires a valid
Authority identifier; epoch zero is a valid unsigned value, not an absence
sentinel. The receipt says only which historical Authority context accompanied
the assertion. It is never a grant. Protected dispatch must load current
Authority and reauthorize at commit time.

### Proposed Claim additions

After acceptance, append fields without renumbering existing ones:

```proto
ClaimModelProvenance model_provenance = 18;
ClaimEmbodimentApplicability embodiment = 19;
ClaimAuthorityReceipt authority_receipt = 20;
```

Generated bindings must be rebuilt from canonical Protobuf. No generated file
is hand-edited.

## Compatibility

The current Protobuf is explicitly an unreleased bootstrap draft. Readers must
still treat unknown fields as opaque. New writers use a versioned Claim storage
contract; old relational rows remain version zero and are not upgraded to exact
nanosecond or value fidelity by inference.

The additive database migration must preserve existing rows and immutable
history. Rollback after application is a forward corrective migration and
compatible binary, never deletion or mutation of Claims.

## Security, privacy, and safety

Foreign keys prove referential integrity, not RLS visibility. Typed Hub writes
and fixed-path invoker triggers must fail closed for missing, hidden,
cross-Site, purpose-incompatible, or sidecarless source records without
revealing which parent failed.

Claim storage does not evaluate truth or Authority. An authority receipt does
not bypass Cedar, current Authority, robot state, MemTrust, decision expiry, or
commit-time reauthorization. Embodiment requirements do not authorize a motor
command and cannot make an incompatible trajectory portable.

## Validation and observability

Acceptance requires:

- exhaustive or property coverage for all ScalarValue arms and exact time;
- append/get/list round trips for every arm;
- exact retry and conflicting retry tests;
- hidden-parent and wrong-scope nondisclosure tests;
- append-versus-Entity-merge serialization;
- immutable UPDATE, DELETE, and TRUNCATE rejection;
- legacy migration preservation; and
- full replay showing late-arriving world history without losing earlier
  record-time knowledge.

Logs and stable errors must not contain Claim values, identifiers, scope tokens,
database statements, or constraint names.

## Migration

1. Add the versioned lossless Claim storage fields and constraints.
2. Preserve existing rows as legacy version zero.
3. Deploy a writer that appends only the new contract and classifies exact
   retries before current-state admission checks.
4. Validate on fresh PostgreSQL 18, regenerate the schema snapshot, then deploy
   readers that prefer canonical version-one values.
5. Amend the public Protobuf and regenerate bindings only after RFC acceptance.

## Alternatives

- **Store required fields in metadata:** rejected because it is untyped,
  unauditable, and cannot support protocol compatibility.
- **Treat every Claim as authority-bearing:** rejected because historical truth
  and current permission are separate safety domains.
- **Use robot Scope as embodiment compatibility:** rejected because visibility
  and physical applicability answer different questions.
- **Rewrite the bootstrap schema:** rejected because applied migrations and
  immutable history require a forward-only change.

## Unresolved questions

- Whether Claim predicates need a namespaced grammar and normalization profile.
- Whether source privacy may be downgraded and which policy authorizes it.
- Exact covariance, quaternion, and cross-frame validation for SpatialPose.
- Whether the authority receipt also needs a policy snapshot identifier.
- The accepted wire location for `EmbodimentRequirement` if importing
  `skill_ir.proto` creates an undesirable dependency direction.
- The complete Claim-edge lifecycle state machine, owned by M2-003/M2-008.

## Decision

Pending review and approval by a non-conflicted maintainer. This draft does not
change EMP, authorize deployment, or make M2-002 complete.
