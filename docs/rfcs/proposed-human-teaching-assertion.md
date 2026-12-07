# EMP-RFC proposed: Explicit HUMAN teaching prior

- **Status:** Proposed / DRAFT_NOT_RELEASED
- **Authors:** Engram campaign implementation agent
- **Created:** 2026-09-08
- **Discussion:** `task/C-02-human-teaching-assertion`; no release review yet
- **Supersedes:** None
- **Superseded by:** None

## Summary

Add one separately named/versioned `HomewalkHumanTeachingAssertion` containing
contract version, unchanged teaching v1 and explicitly present source confidence.
No original message, registry, Claim API, admission or projector is widened.

## Motivation

Original campaign C-02 and E-05 (`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`)
assign canonical contracts and signed human teaching: a teacher statement can
support ownership/preference; pixels alone cannot. C-03 keeps ownership separate
from Authority. The preserved interface checklist (`docs/campaigns/persistent-memory/sources/INTERFACES.md`)
is a proposal, not an existing machine schema. The implementation specification (`docs/campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md`)
requires typed teaching through Event → Claim → validation → Belief, not a direct
write. Canonical `NewClaim` requires `initial_confidence: Probability`, and its
HUMAN `Proposer` does not contain model/runtime/calibration fields. Teaching v1
has no confidence. Treating absence as 1, copying a MODEL score or counting an
identity review as predicate teaching would invent evidence.

## Detailed design

The canonical consumer contract, `specs/homewalk-demo/v1/human-teaching.md`,
pins all fields, names, descriptor/source hashes and limits. `initial_confidence`
is optional on the protobuf wire to preserve presence, mandatory in this closed
profile, finite and zero-inclusive. Its provenance is the newly signed HUMAN
source Event and explicit number; no additional calibration or actor field is
invented. Canonical Claim provenance must later use the actual admitted Event
and actor, not payload claims about who signed. The separately asserted HUMAN
Claim may be proposed independently of MODEL qualification; this contract does
not create either Claim or its qualification receipt.

## Compatibility

Append descriptor 14 and regenerate Rust, Python, C++ and TypeScript bindings.
Existing descriptors 1–13, source registrations and old fixture bytes remain
unchanged. EMP stays draft; no protocol version release. Old readers reject the
new root and new readers reject bare teaching v1. One shared private scanner root
retains exact old acceptance and bounds; caller limits cannot reset at nesting.
No new registry is silently combined with a previously signed/receipted profile.

## Security, privacy, and safety

The HUMAN must sign the entire new enclosing Event. Existing signature, exact
wire, source-role precedence and current authorization/consent are unchanged.
Decoders accept no authority, identity, qualification or policy boolean. Receiver
checks must be transaction-bound across future effects, not stale prechecks.
There are no new retention rules, source ceilings, physical effects or external
transfers. The recorded blanket approvals (`docs/campaigns/persistent-memory/APPROVALS.md`)
and coordinator's bounded assignment cover contract creation, not release,
empirical qualification, source activation or cross-repository acceptance.

## Validation and observability

Independent raw-wire fixtures test explicit zero, signed-zero bit preservation,
absence/nonfinite/out-of-range priors, nested original teaching, malformed and
unknown fields, duplicate/noncanonical encodings, size and shared resource caps.
Rust/Python expose matching typed contract errors; the Rust payload validator
retains typed resource failures. Existing consumer suites and descriptor breaking
checks protect compatibility. No telemetry, runtime effect or source-authentication
result is inferred from these pure synthetic tests.

## Migration

No migration, backfill or startup activation. A future reviewed receiving profile
must explicitly select this one-entry registry identity and current HUMAN source
policy. Homewalk must pin descriptor 14 and implement its own authenticated new
Event writer; the old v1 teaching remains supported without reinterpretation.
Rollback removes only this unactivated profile; historical evidence stays intact.

## Alternatives

Adding confidence to teaching v1 would change its closed decoding semantics.
Defaulting confidence or borrowing MODEL confidence invents HUMAN testimony.
Requiring full MODEL qualification would conflate a separate HUMAN assertion with
the MODEL candidate. Reusing a generated decoder without whole-wrapper preflight
would lose aggregate/depth limits. None meets the assigned bounded seam.

## Unresolved questions

Future E-05 must specify the source-bound qualification receipt and frozen profile,
real native/frame/time/identity evidence, append-only Claim/Edge transaction and
replay with the projector. C-03 empirical profiles, Homewalk/Swift compatibility,
device/legal evidence, release review and full campaign acceptance remain open.
No `LOCAL_UNQUALIFIED` or generic-v0 starter exception is proposed here.

## Decision

Not accepted or released. Independent Standards/Spec review and maintainer decision
remain separate from implementation. Canonical task statuses remain unchanged.
