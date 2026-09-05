# EMP-RFC proposed: Local proposer model binding

- **Status:** Draft; approved bounded campaign implementation, not a protocol release
- **Authors:** Engram contributors
- **Created:** 2026-09-06
- **Discussion:** Persistent-memory campaign C-01/C-02 approvals recorded by maintainer
- **Supersedes:** None
- **Superseded by:** None

## Summary

Add `HomewalkModelBinding`, a closed local registration assertion reusing the
existing `ModelManifest`, and a Hub-owned append-once binding index. This binds
an immutable model ID/version/artifact identity and allowed MODEL actor to a
signed, admitted registrar Event. It does not activate or qualify a model,
establish source permission, create Claims, or implement `PutModelManifest`.

## Motivation

Original campaign E-02/E-03 and C-02 require attributable MODEL proposals.
`HomewalkCandidateAssessment.model_binding_event_id` must resolve to retained
registration evidence, not a caller-minted ID. Canonical M4-001 and M4-007 remain
TODO with unfinished dependencies; this is the maintainer-assigned bounded
local prerequisite, not acceptance of those tasks.

## Detailed design

Descriptor 0012 adds a standalone payload and no RPC. Exact old Event bytes,
old ModelManifest consumers, descriptor baselines and source routes are unchanged.
The binding version is `engram.homewalk-model-binding/v1`.

The local profile requires a UUIDv7 Model ID and MODEL actor, canonical
`ProposerVersion`, SHA-256 content identity, known ordered capabilities including
CLAIM_PROPOSAL, exactly the `proposer` role, ordered modalities/privacy classes,
and explicit provider, protocol, license metadata and artifact location metadata.
Opaque Struct and calibration fields are forbidden before decoding. Metadata is
an operator assertion, not verified license compliance, artifact availability,
measured performance or calibration. Artifact locations are never fetched.

Only for this new profile, `ModelManifest.content_hash` identifies SHA-256 of
exact Homewalk MODEL artifact bytes. The owner separately retains SHA-256 of the
exact nested ModelManifest wire. Neither is the legacy VLM model/projector-set
digest. Canonical known-wire equality prohibits normalization or hidden fields.

A closed operator-owned JSON registrar profile explicitly selects HUMAN or
SERVICE and exact tenant/site/purpose/privacy. HUMAN review capability and BRIDGE
import capability confer no registrar status. An immutable local profile and
model/version index are stored under existing scoped PostgreSQL ownership.
Registration and canonical Event append share one transaction. Exact retries
resolve to the original Event; same model/version with another Event conflicts.

Resolution is read-only and transaction-local: current persisted policy,
exact signed retained admission/receipt identity, registered registrar/profile,
MODEL actor, assessment model ID/version, exact batch/candidate digests, MODEL
artifact version/hash and prompt/input provenance must agree. A receipt is
historical provenance, never a reusable permit. The import owner must separately
recheck operational grants, evidence, calibration, identity and review before
any Claim or projection effect.

## Compatibility

Additive Draft payload/schema registration only. The existing five source
registrations remain unchanged and do not admit registration through HTTP.
Generated Rust/Python/TypeScript/C++ outputs come from pinned canonical sources.
Unknown fields/enums, duplicate/noncanonical encoding and unsupported profiles
fail closed. No existing protobuf field, Skill hash domain or route changes.

## Security, privacy, and safety

MODEL cannot self-register even if a cryptographic source policy allows its key
to sign the payload type. Registrar actor role must match the immutable actor
registry and configured profile. Wrong site/purpose/privacy, stale policy and
corrupt admission/index data fail closed, including on cold retry. Profiles and
bindings are append-only, forced-RLS and not readable by `engram_readonly`.
No policy rotation, retention change, model promotion or physical effect occurs.

## Validation and observability

Public contract tests cover closed/bounded wire, exact identity and role ceiling.
Public store tests exercise cold retry, conflict atomicity, denied MODEL
registration, resolver provenance, stale policy and corrupt index rejection.
Database tests separately exercise immutable/RLS machine contracts. Errors are
stable/redacted; source text, locations and license assertions are not logged.
Task report records observed commands and all unavailable acceptance evidence.

## Migration

Apply additive migration 0032 before opening the new owner. No backfill and no
reinterpretation of existing Events. Disable the new composition to roll back;
retain historical Events/indexes. Old readers/writers remain unchanged. This
local candidate cannot rotate its pinned source policy or registrar profile.

## Alternatives

Trusting the assessment ID without registration fabricates provenance. Reusing
the legacy artifact-set hash would change its meaning. A generic production
registry or HTTP registration route adds unnecessary authority and scope.

## Unresolved questions

Production signed activation/policy lifecycle, artifact/license verification,
calibration domain qualification and Homewalk client/runtime interoperability
remain separate unaccepted work. No real registrar/model/key is provisioned by
these source changes. This slice does not complete E-02/E-03/C-02 or M4 tasks.

## Decision

Maintainer explicitly approved bounded campaign implementation and this local
seam. Draft status and all production/interoperability gates remain unchanged;
non-conflicted review and fixed-revision delivery evidence are required before
the lane is merged. This author does not claim RFC release acceptance.
