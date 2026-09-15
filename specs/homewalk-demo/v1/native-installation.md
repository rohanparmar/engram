# Trusted native installation descriptor v1

Status: additive unreleased Engram-owned receiving contract under the recorded
campaign approval. Contract version: `engram.homewalk-native-installation/v1`.
This is immutable trusted-startup configuration, not an HTTP command, native
execution receipt, current-consent proof, qualification or production activation.
No existing protocol, source admission, retention rule or campaign status changes.

## Preserve the producer artifacts

`proto/engram/v1/common.proto` defines `ArtifactVersion` as name, version and
content hash; it assigns no body encoding or executable kind.
`HomewalkSourceVerification` in `homewalk_ingest.proto` and the main consumer
profile require exact retained SHA-256 bytes for `verifier_artifact` and
`export_policy`. They do not define those bodies as JSON measurement profiles.
This installation therefore keeps **both producer bodies opaque** and adds one
separately identified Engram descriptor. Hash equality does not prove their
provenance, meaning, execution or native qualification.

Pinned Homewalk revision: `fceb11b0879f276d4a7094dfaada74a9c7df1810`.
Native profile: `homewalk-fceb11b-native-verification/v1`.
The pinned [privacy owner](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/privacy_contract.py#L95)
defines an in-process `Capability`, and its
[authorization function](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/privacy_contract.py#L205)
requires exact native scope, operation, allowed purpose, applicability, historical
GRANTED label state and exclusive retention expiry. Neither these inspected
sources nor the pinned
[privacy contract](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/docs/contracts/privacy-scopes.md)
defines a serialized export-policy artifact mapped to Engram `ArtifactVersion`.
This bounded source gap is not filled by inventing such a producer body. No
upstream executable is downloaded, vendored or run by this installation.

## Closed descriptor

Canonical JSON shape: `config/schema/homewalk-native-installation-v1.schema.json`.
There is no new Event registration, protobuf field, generated binding or DB table.
The exact descriptor bytes have their own trusted `ArtifactVersion`; its name
and version equal the body fields and its SHA-256 is independent of both native
artifact hashes. Names/versions preserve the existing C-02 opaque identifier rule:
1..256 UTF-8 bytes, no Unicode control characters, no normalization.

Required fields are:

- `contract_version`, `name`, `version`, exact `homewalk_revision` and
  `native_profile` above.
- Canonical UUIDv7 `engram_tenant_id`/`engram_site_id`, exact `engram_purpose`,
  `producer_namespace` and lower-hex `source_profile_sha256`. Purpose/producer
  are 1..256 ASCII-graphic bytes; Engram purpose cannot be `*`.
- Original `native_tenant_id` (`tenant:` plus a 3..64-character lower-case native
  token), `native_site_id` (`hw:v2:site:` plus the zero 32-hex parent, `:`, nonzero
  lower-hex 32-character local ID), and native `native_export_purpose` from the
  pinned purpose enumeration. Never infer these IDs from Engram UUID bytes or
  conflate a native export purpose with the Engram operation purpose.
- Complete `verifier_artifact`/`export_policy` triples: `name`, `version`,
  `content_sha256`. All three fields must equal their retained artifact reference;
  each hash is recomputed over actual body bytes before copying them.
- Sorted unique `verification_actor_ids`, 1..256 canonical UUIDv7 strings.
  These are eligible SERVICE identities, not caller-granted authority. Actual
  SERVICE identity, original BRIDGE admission role, signed Event and current
  source-policy provenance come from the retained admission owner.
- `valid_from`/`valid_until`, each exact `{seconds,nanos}` in the protobuf year
  0001..9999 range with nanoseconds 0..999999999. Start must precede end. Receiving
  owner time must be in `[valid_from, valid_until)` before I/O and before effects.
- One closed tagged `authentication` object described below.

Unknown, duplicate, missing, null or incorrectly typed fields fail closed.
Runtime additionally enforces byte budgets, ordered timestamps/actors, exact
references/hashes and out-of-band secrets; JSON Schema alone cannot establish
these. JSON Schema lengths count code points, so runtime enforces UTF-8 bytes.

## Authentication and receiving budgets

`HMAC_SHA256_V1` requires `key_id` (1..128 native lower-case token characters,
first alphanumeric) and a separate trusted 32..128-byte `NativeHmacSecret`.
It matches a signed assertion with native authentication `VERIFIED`.
`SIGNED_EXPORT_ASSERTION_WITH_NATIVE_AUTH_NOT_CONFIGURED_V1` has no additional
fields, forbids a secret, and matches assertion `NOT_CONFIGURED`. Both require
the currently admitted signed SERVICE/BRIDGE assertion; the second mode is an
explicit signed-export trust installation, never HMAC success or a native
signature. No wire field, URL, caller key or `allow` Boolean selects authority.

The public constructor accepts the exact descriptor and both retained bodies,
an optional opaque secret, and a trusted per-artifact receiving ceiling between
1 byte and 64 MiB inclusive. The descriptor ceiling is 16 KiB. All three inputs
must be nonempty and pass their budgets **before any hash, parse or copy**.
These are Engram receiver resource limits, not upstream executable format limits.
The result owns immutable checked bytes and references; it does not reread paths.
Debug/errors redact contents, key IDs and secrets. No secret getter or serializer
is provided; this contract makes no secure-erasure claim.

## Owner composition and lifecycle

Default store configuration must remain unavailable (`None`). The public
constructor and descriptive getters confer no permission. The crate-private
`bind(context, RetainedReviews, owner_time)` derives the verification Event from
the retained request's exact Event ID, checks the installation's current-context
profile/scope/purpose, retained actor, exact artifact triples and authentication
mode, and borrows the immutable installation. It returns the decoded assertion
and configured native scope/purpose/authentication inputs, not an import permit.

The actual owner must independently compare those inputs to retained manifest,
archive, full-tree/package receipts, historical export/consent and complete
current-consent material. It must freshly resolve current source admission and
bind again after I/O, then recheck installation owner time, controller grant,
current-consent epoch and effects at the serialized commit boundary.
`recheck_review_controller` alone does not refresh the exporter assertion.

No HTTP install or hot reload is provided. Rotation/removal requires quiescing
the old owner: stop new work, resolve or abort in-flight transactions, establish
their durable outcomes, then construct the replacement. Killing a process alone
does not prove an already submitted DB commit failed. Multi-process immediate
key/policy revocation needs a separately designed current installation epoch and
commit serialization; this immutable minimum does not claim that behavior.

## Handoff and acceptance limits

Homewalk must consume the exact new descriptor revision/hash recorded in the
Engram contract manifest, preserve its native pinned revision/profile and keep
both original artifact bodies exact and opaque. There is no new Swift marker or
Event wire schema. The independent fixture is explicitly synthetic, including
non-UTF-8 native body bytes; it proves receiving behavior, not an authentic build.

Still required: authentic retained verifier/export-policy bytes and their body
semantics/provenance, current approved actor/key bindings, real secret or explicit
signed-export installation, exact native-to-Engram mapping, actual successful
native execution evidence, complete fresh consent/revocation state and separate
measurement qualification. Local tests do not certify these inputs, Homewalk
execution, real-site policy activation, C-02/E-03 or cross-repository acceptance.

## Explicit personal installation v5

The approved local personal-device scope has a separate constructor and closed
descriptor: `NativeVerifierInstallation::from_personal_retained` and
`config/schema/homewalk-native-installation-v5.schema.json`. It fixes producer
`3def75fba38da3eb7006c2d34ff1dc32da73018e`, assertion
`homewalk-3def75f-personal-verification/v1`, native purpose `EXPORT` and the
signed-export/native-NOT_CONFIGURED mode. It accepts no HMAC secret. All earlier
descriptor versions reject the new `personal_policy` field, including null;
missing or mixed personal pairing never falls back to participant semantics.

The fourth retained artifact, `personal_policy`, has its own exact
`ArtifactVersion` and schema
`config/schema/homewalk-personal-device-policy-v1.schema.json`. It is separate
from both opaque producer artifacts and from the original per-session Homewalk
policy. Its name/version/hash match the retained reference and descriptor. Its
tenant, site, purpose, namespace, source-profile digest and native tenant/site
must equal the installation. It binds one canonical controller Actor and one
canonical native operator token in that native site. The latter is a source
identifier, not an enrolled participant or proof of device ownership.

The fixed applicability is `NOT_REQUIRED`, capture scope is
`LOCAL_IPHONE_PERSONAL_OBJECT_PLACE`, privacy is `RESTRICTED`, retention is
`UNTIL_MANUAL_DELETION`, transfer is `MANUAL_EXPORT_ONLY`, and teaching requires
`HUMAN_CONFIRMATION_REQUIRED`. The proposal digest references the settled human
choice recorded in `docs/campaigns/persistent-memory/APPROVALS.md`; a digest in
JSON does not itself establish human approval. Only the trusted operator may
supply this configuration under that approval. Neither these declarations nor
the constructor grant current source/controller/read capabilities.

All four inputs are charged before any hash, parse or copy. Personal policy
bytes are bounded by both the trusted per-artifact ceiling and 16 KiB. Unknown,
duplicate, null, missing, malformed, unsupported and mismatched fields refuse.
The immutable source-binding method also requires the installed controller;
ordinary Event/source admission, installation validity and artifact/authentication
checks remain in force. Debug remains redacted. Rotation follows the same
quiescence/outcome procedure above.

The constructor alone grants no permission and activates no listener. The explicit
[receiving/v6 owner](local-receiving.md#personal-device-receiving-v6) now composes
this installation with personal source-import/v2 and the
[v2 teaching/query/evidence operations](native-import-client.md#personal-device-source-and-memory-operations).
Configured tests over the agreed synthetic producer originals demonstrate source
import, separately signed HUMAN PROPOSED teaching, installed-client reads, cold
Hub/database restart and independent read-grant revocation. Full root validation,
personal conversational acceptance, physical qualification and Homewalk-owned
joint LOOP-A/B remain pending. Existing participant startup, journal and source
import paths retain their original requirements and reject personal selection.
