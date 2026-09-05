# C-02 Homewalk import/review contract

- Status: unreleased implementation draft under the approved bounded campaign.
- Scope: new import/review command schemas and compatibility fixtures only.
- Human gate: [maintainer campaign approval](../campaigns/persistent-memory/APPROVALS.md), 2026-09-05.
- Canonical source: `proto/engram/v1/homewalk_demo.proto`.
- Full contract and limitations: `specs/homewalk-demo/v1/README.md`.

## Decision

Keep protobuf authoritative and project binary messages through the separately
named HTTP contract. Do not create a parallel JSON Event, Claim, evidence or
Skill IR schema. Existing exact-wire append and accepted EMP-RFC 0003 remain
unchanged. The new import/review profile is closed, bounded and explicitly
versioned; its serializer restriction does not alter legacy opaque Event relay.
Exact request digests are domain-separated SHA-256, independent of Event BLAKE3,
source-package SHA-256 and existing procedure/projection hash suites.

Retain source Homewalk IDs unchanged. Select evidence by admitted Event ID and
signed ordinal. Typed HUMAN review binds exact candidate/batch/source/revision
and explicit unresolved outcomes; shape validation never confers source trust,
identity resolution, truth, consent or action Authority.

## Compatibility and rejected alternatives

Append descriptor baseline 8; preserve baselines 1–7, old Event registrations,
existing services, generated tool versions and golden Event bytes. Regenerate
Rust, Python, C++ and TypeScript from canonical proto. Compare breaking behavior
against the immutable pre-change revision, not a self-selected new baseline.

Rejected: ad-hoc JSON as a competing domain schema; silent protobuf unknown-field
dropping; source labels converted into UUIDs; caller scope treated as authority;
in-memory digest comparison presented as durable idempotency; fixture responses
presented as implemented HTTP import or actual Swift interoperability.

## Delivery boundary

This draft does not freeze all of C-02, C-03, canonical milestone acceptance or
EMP release policy. Remaining operation families, source admission, durable
stages and Homewalk runtime evidence are separately listed in the
[C-02 report](../task-reports/C-02.md). The maintainer's approval is recorded;
no repeated human-approval request is introduced by this staged implementation.

## Additive operation-contract continuation

Under the same recorded maintainer approval, `homewalk_operations.proto` adds
world/compilation, episode, procedure lifecycle/applicability, MODEL candidate
batch and separately versioned simulator message families. Descriptor baseline 9
preserves 1–8. `api/homewalk-operations-v1.openapi.yaml` projects binary operation
arms with independently assigned capability headers; no route is activated here.

The restricted map-free profile reuses canonical Scope, exact nanosecond time,
ScalarValue and Belief, forbidding their Struct escape fields only in this new
profile. Source age must bind the read snapshot; content identity never implies
source qualification. Runtime procedure/binding identity remains the existing
engram-skill BLAKE3 recipe, not a newly invented protobuf/JSON equivalence.
Compiled output has an explicitly new SHA-256 exact-content profile; existing
compiler outputs and fixture-v4 dispatch/digests remain unchanged.

Receipt/reply consumers check shape, source/request membership and digests;
they do not verify server authenticity, persisted effects, current policy or
actual review/validation. Procedure body registration, qualified profiles and
simulator execution are separate owner implementations, not hidden in artifact
references. Source observations and evaluator success remain distinct.

Review added an exact request digest to procedure mutation replies. The critical
profile therefore advances to `engram.homewalk-operations/v2` and descriptor 10,
explicitly rejecting unreleased v1 while preserving its baseline 9 bytes. The
separate simulator adapter and import/review versions remain v1. The exact-wire
operation identity recipe includes the version string; its hash-domain label
does not change. World correlation enforces half-open validity in both snapshots.
