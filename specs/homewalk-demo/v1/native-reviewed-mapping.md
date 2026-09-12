# Native reviewed SUBJECT mapping receiving profile

Status: unreleased bounded E-04 first effects checkpoint. No default activation,
protocol release, accepted task status or native/cross-repository qualification.

## Trusted configuration decision

The owner is installed explicitly at startup and is absent from the existing
`NativeImportOwner::from_local_sources` default. It receives a SERVICE signing
actor/key with a finite validity interval, the existing model-binding owner
context, and exact receiving privacy pairs. Construction never installs an Actor,
source policy, key, model or authority. Every emitted mapping Event must pass
actual current source-policy and schema admission in the effects transaction.
External mapping-effect ingress remains prohibited.

A privacy pair is an explicit operator-reviewed allowlist entry consisting of
one exact native privacy label and one exact Engram evidence privacy class. It is
not an enum conversion or a native claim that the two labels are equivalent.
The owner checks the actual AR and selected parent against those pairs, their
current retained EvidenceObjects and the independently current evidence-read
policy. Missing pairs deny use; no inferred rank permits a different pair.
Native AR/index/session/parent no-downgrade checks remain independently required.
PUBLIC_OBSERVED describes observed-identity provenance only and is never a
privacy-policy input.

The synthetic integration profile explicitly permits only native `RESTRICTED`
paired with Engram `PRIVACY_CLASS_SENSITIVE_PERSONAL`, scoped to the fixture's
tenant/site/operator/purpose. This is an approved synthetic receiving rule, not a
recommendation for real household deployment or a relaxation of either policy.
All other pairs are denied. Current evidence, retention and native consent checks
still run before/after original-byte I/O and after effects under the same
transaction's current-consent lock. No reusable use token is produced.

## Implementation scope

SUBJECT and native OBJECT only; BODY, UNKNOWN and other native kinds cannot
become Object or Person. Original admitted AR DOCUMENT bytes bind through the
fully verified index to the actual selected manifest MCAP parent. The existing
selected-member invariant is unchanged. A distinct ancillary read does not
fabricate a manifest artifact or diagnostic role.

Canonical Entity, hypothesis, resolution and reversible merge owners retain
their guards. MODEL probability distributions remain proposals under their
original MODEL attribution; the exact separate HUMAN identity review performs
resolution. REJECT has no resolution receipt; UNRESOLVED uses canonical
RemainUnresolved. Actual source-bound mapping effects do not qualify Claims,
project Beliefs or make an import COMPLETE.

Entity `PrivacyScope` is a separate explicit trusted receiving input. It is not
derived from a native label, EvidenceObject classification, display name or
purpose. The synthetic operator chooses only `native-fixture-private`. The
explicit recorded canonical `MergePolicy` uses threshold 1 and zero tolerance;
this preserves canonical hypothesis policy binding but never activates automatic
merging. Actual identity probability comes only from the signed MODEL assessment.

Original native anchor IDs are artifact-local. Exact retries reuse the same
retained declaration. A different declaration cannot silently adopt a previously
indexed session-local external ID; explicit reviewed continuity/correction is
required before that case can proceed. A second observed anchor may propose a
HUMAN-reviewed SAME match to an existing canonical Entity.

The first effects checkpoint exercises CONFIRM_NEW, REJECT, UNRESOLVED and exact
retry through actual PostgreSQL owners. The SAME branch reuses canonical merge
semantics but its joined second-anchor scenario remains NOT_RUN at this
checkpoint. Superseding reviews/correction/reversal fail closed until their
canonical compensation and downstream Claim lineage are composed and tested.
Other slots and identity kinds remain unsupported, not coerced to OBJECT.

## Configured local writer

`engram-hub-local` accepts the explicit pair
`ENGRAM_HUB_LOCAL_NATIVE_IDENTITY_WRITER_FILE` and
`ENGRAM_HUB_LOCAL_NATIVE_IDENTITY_WRITER_SHA256`, in addition to
[native receiving](local-receiving.md). An explicit local MCAP catalog/root and
catalog capability are required; writer configuration without native receiving
or that evidence owner fails before listeners open.

The closed [writer schema](../../../config/schema/homewalk-local-native-identity-writer-v1.schema.json)
is `engram.local-native-identity-writer/v1`. It contains the canonical
`LocalHomewalkContext` source-profile fingerprint (not the raw profile file
SHA-256), an `identity` object, and a separate pinned `signing_key` file. The
`identity` fields match the canonical settings used by the
[keyless reader](native-identity-explanation.md#local-startup): SERVICE signer
actor, finite key-validity seconds/nanos, model-registrar profile pin, exact
privacy pairs, Entity privacy scope, and merge threshold/tolerance. This reuses
the same canonical validators. The descriptor and raw 32-byte Ed25519 secret
must each be regular private files (0600), without symlinks, and match their
SHA-256 pins. Do not put private material in Git or process arguments.

Startup only composes the existing owner. The SERVICE actor/key, registrar,
source policy, HUMAN review, consent and capability grants must already be
legitimately installed. No defaults provision these prerequisites. Installing
the writer does not opt into MODEL Claim creation or upgrade qualification.
Import retries can create the reviewed SUBJECT/OBJECT mapping through the
existing canonical owners; PLACE and superseding identity operations still
need their own supported composition.
