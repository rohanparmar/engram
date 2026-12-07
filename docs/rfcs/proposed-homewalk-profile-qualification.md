# C-03: local profiles and qualification separation

- Status: unreleased implementation draft under the bounded campaign approval.
- Created: 2026-09-05.
- Human scope: recorded approval (`docs/campaigns/persistent-memory/APPROVALS.md`).
- Canonical configuration: `config/demo/`, consumed by `engram-core`.
- Supersedes: none; existing EMP, starter projections and Skill IR remain intact.

## Summary and motivation

C-03 assigns creation of profiles, not fabrication of measured inputs. An exact
configuration hash proves content identity, not source qualification, capability
availability, consent or Authority. Separate these facts in both the loader and
the operator-facing missing-input inventory.

## Detailed design

Two immutable closed JSON profiles retain exact-byte SHA-256 identities. The
seven existing world predicates keep their existing independent semantics.
Unknown freshness/clock bounds remain absent. Recovery remains SIMULATED,
LOCAL_UNQUALIFIED, non-automatically-activating and without a primitive catalog.
The 40-triple minimum is source-backed; resource budgets are not invented.

A separate closed body-requirements profile checks canonical RobotManifest
capability status, frame and privacy support, payload and clearance. The
`homewalk_limits_v1` extension names integer grams/millimetres explicitly;
unknown legacy Struct keys cannot substitute for a qualified declaration.
Exact schema and limits are in `config/demo/README.md`.

## Compatibility

No old RobotManifest hash/signature meaning, v0 Skill IR hash, fixture-v4
restriction, Event signing or legacy validator changes. No generated binding
change, source policy activation or canonical task-status edit. The new checker
does not wrap or replace existing fixture binding; integration belongs to the
explicit Homewalk owner path, never a permissive fallback.

## Security, privacy and safety

Parsing cannot issue a qualified handle, activate a model/policy/robot, start
simulation, grant permission or widen retention. Missing measurements and
artifact availability stay distinct from missing approval. Typed errors and
Debug output do not echo private configuration. Current server-owned policy,
consent, scoped body and evidence checks remain necessary at use time.

## Validation and observability

Public decoder/checker tests cover malformed/duplicate/unknown inputs,
self-qualification/activation rejection, exact-byte hash changes, independent
predicate bounds, missing artifact roles and incompatible body domains/limits.
These are local synthetic structural checks, not C-03 qualification or actual
cache/dispatch acceptance. The task report records the remaining delta.

## Migration and alternatives

Additive, no database migration or deployment required. Rejected: invented
numeric tolerances, `qualified: true` as Authority, guessing opaque capability
units, changing old hashes, and treating a successful fixture binding as proof
of a qualified Homewalk body or simulator.

## Unresolved evidence

Measured scene/frame/clock profiles, robot body/clearance manifests, bounded
primitive catalog and stop guarantees, actual runtime/model assets with
privacy/license manifests, and fair evaluation budgets are not supplied here.
E-05/E-08/E-11/E-13/E-14 must connect owner-verified qualification and current
full dependency comparison. Hash drift alone is not cache invalidation proof.

## Decision

The maintainer approved this bounded design, not empirical qualification or
release acceptance. Implementation review and exact test evidence are recorded
separately; no additional approval request is inferred from missing source data.
