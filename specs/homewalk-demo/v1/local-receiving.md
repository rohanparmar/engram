# Explicit local receiving startup

Status: proposed, local-only, not released. This is Engram-owned trusted startup
configuration, not a producer payload, source policy, participant consent,
qualification result or physical Authority. Original C-02/E-02/E-03 requirements
and the existing v2 import and separate HUMAN admission contracts remain binding.

## Explicit HUMAN image teaching

For the separately approved personal profile, use
[personal-device receiving/v6](#personal-device-receiving-v6) below.

The additive closed
[receiving/v5 schema](../../../config/schema/homewalk-local-receiving-v5.schema.json)
requires the four existing Boolean source flags, a complete `native_import`, and
`image_teaching: {"entity_privacy_scope": ["captured-human-teaching"]}`. The token
shown is a synthetic example; the operator must choose the actual canonical
Entity privacy scope. It is never inferred from PrivacyClass or a participant
grant. Scope values are 1–256 distinct ASCII-graphic tokens, each 1–256 bytes,
preserved in caller order. No wildcard meaning or new permission is conferred.

Use `contract_version: "engram.local-homewalk-receiving/v5"` with the same private
receiving file/hash environment pair and existing supported startup commands.
The native image path supports the separately pinned 2271d48 installation/v4,
current-authority/v4 and original input tuple. Startup refuses other native
profiles before opening listeners. Original v1–v4 configurations
retain their prior route behavior. Migration 0043 adds immutable teaching-effect
correlation; migrate through the normal supported database command before launch.

The explicit configuration mounts HUMAN image source admission, canonical
consumption and authorized queries described by the
[image-teaching contract](../../../api/homewalk-image-teaching-v1.openapi.yaml).
The new HUMAN Event type must be legitimately installed in current source policy,
with its own HUMAN actor/key and Review grant; Import and MemoryRead controllers
remain separately scoped. Evidence retrieval additionally requires the existing
same-actor MemoryRead/EvidenceRead pair and configured original MCAP catalog.
Startup creates none of these sources, keys, grants, consent or identities.

The keyless receiving mode may mount reads using its existing-only native owner;
it does not open the new HUMAN append owner. A stored teaching is HUMAN PROPOSED
testimony, with no independently qualified observation or automatic Belief.

## Opt-in and compatibility

The real `engram-hub-local` binary accepts the all-or-none pair
`ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_FILE` and
`ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_SHA256`. The former is an absolute UTF-8
path, the latter exactly 64 lowercase hexadecimal characters. Both the existing
Homewalk source-profile pair and the explicit source-policy pair remain required.
The profile must match the Hub tenant, site, principal and purpose. Omitting the
new pair preserves the old launch, original eight routes and native-uninstalled
behavior. An empty, partial, non-UTF-8 or invalid pair never falls back.

The original v1 pinned JSON conforms to
`config/schema/homewalk-local-receiving-v1.schema.json`. Every object is closed;
duplicate keys fail even though JSON Schema alone cannot express that check.
`contract_version` is `engram.local-homewalk-receiving/v1`.
`human_teaching_assertions` is an explicitly required Boolean, never defaulted.
Optional `native_import` may be absent/null. At least one receiver must be chosen.

- Native mode mounts the existing owner on the original
  `POST /v2/homewalk/imports` and original protobuf/version headers. It still
  stops at REVIEW_PENDING; no Claim, mapping, projection or COMPLETE is added.
- HUMAN mode separately mounts `POST /v1/homewalk/human-teaching-assertions`,
  using `engram.homewalk-human-teaching-admission/v1`. Existing HUMAN signature,
  REVIEW capability, source-policy and exact Event checks are unchanged. The
  five/nine-entry registries remain unchanged. Mounting does not make an old
  installed policy accept the new Event type; no policy is upgraded or reset.
- Both may be selected. HUMAN-only startup needs no native artifacts or receiver
  database credential. No issuance, rotation or consent administration route is
  exposed by this configuration.

### Explicit aa9 source assertion profile

The additive closed schema `config/schema/homewalk-local-receiving-v2.schema.json`
requires `contract_version: "engram.local-homewalk-receiving/v2"` and both Boolean
fields `human_teaching_assertions` and `aa9_source_verification`. The original v1
schema and parser reject the new field even when false. V2 never defaults a missing
selection. Optional `native_import` retains the complete original nested schema;
at least one of these three receivers must be selected. For aa9 assertions alone:

```json
{
  "contract_version": "engram.local-homewalk-receiving/v2",
  "human_teaching_assertions": false,
  "aa9_source_verification": true
}
```

Pin this private file with the same receiving environment pair. App credentials,
canonical scope, exact installed source policy and a current BRIDGE Import grant
are still required; aa9-only startup needs no native artifact or consent-receiver
credential. The keyless Inspector never opens this append owner. The route is
`POST /v1/homewalk/source-verifications/aa9aad6`, contract header
`engram.homewalk-aa9-source-admission/v1`, media type `application/x-protobuf`,
and the existing `X-Engram-Import-Capability` header. Send the original complete
signed Event bytes, bounded to 1 MiB. Exact Event-ID/byte replay returns DUPLICATE.
Wrong or revoked actor roles are refused before polling the body and canonical
append rechecks current authorization. Responses are value-free on failure and
`no-store`; exact receipts, headers and status codes are in
`api/homewalk-aa9-source-v1.openapi.yaml`.

The one-entry registry requires the exact Event triple and assertion profile
pair in `config/schema-registry/homewalk-aa9-source-verification-v1-validator.json`.
It reuses the unchanged `HomewalkSourceVerification` descriptor, with a distinct
outer schema version and immutable validator identity. Historical five/nine-entry
registries, signed Events, policy and 161-byte schema receipts are not rewritten.
This retains an aa9 BRIDGE assertion; native material verification, installed
verifier/export authentication, current participant consent and memory semantics
remain separate. Existing native v2 import still requires fceb and refuses aa9.

## Native installation fields

`native_import` requires `document_manifest`, `document_root`, `evidence_access`,
`world_profile`, `installation`, `consent_authority`, `receiver_connection` and
`limits`. A pin has exactly `path` and `sha256`. Artifact pins additionally have
`name` and `version`; all three artifact identity values must match the retained
installation descriptor. `installation` requires descriptor, verifier and
export-policy artifacts plus an explicit `maximum_artifact_bytes`; the optional
HMAC secret is a private pinned file, required/forbidden according to the existing
canonical descriptor. Verifier bytes are retained, never executed.

Existing canonical readers validate the document manifest, WorldMemoryProfile,
installation and consent authority. The installation's Engram tenant/site/purpose,
producer namespace and **canonical** source-profile fingerprint bind to the
trusted context. Native opaque tenant/site IDs keep their own source syntax;
they are not converted to Engram UUIDs. The consent authority's independent
`source_purpose` is not the import-use purpose. Its Engram tenant/site must match.

`evidence_access` contains 1–4096 unique canonical UUIDv7 evidence IDs with exact
root ID, relative locator and privacy class. Existing locator validation rejects
traversal. Lookup/source/privacy checks allow only OpenEventReference for the
trusted context and exact entry; no wildcard or index privilege is granted.
This is an explicit storage allowlist, not current source or participant consent.
The native owner still re-resolves current source, capability and consent before
reads and under its existing final transaction checks. Configured limits do not
reset aggregate budgets. The schema specifies all fifteen positive material
ceilings and the artifact cap; depth 64 and parent count 1024 preserve existing
parser clamps. JSON nodes 4,000,000 and tree nodes 2,000,001 are conservative
local receiving ceilings, not measured resource or native qualification evidence.

## Source-only aa9 native receiving

Receiving `engram.local-homewalk-receiving/v2` also permits an explicitly pinned
`engram.homewalk-native-installation/v2` descriptor with exact Homewalk revision
`aa9aad6a476f25ed869e459bd1fc2b495bc46d0f` and native profile
`homewalk-aa9aad6-native-verification/v1`. It must be paired with
`engram.current-consent-authority/v2` and the same native revision. The original
v1 installation/authority pair remains supported; mixed pairs and installation
v2 under receiving v1 are rejected before native evidence-reader construction.
No existing authority bytes, enrollment hashes or retained receipts are rewritten.

Use [installation v2](../../../config/schema/homewalk-native-installation-v2.schema.json)
and [authority v2](../../../config/schema/homewalk-current-consent-authority-v2.schema.json).
All other pinned configuration fields, source policy, opaque verifier/export
artifacts, HMAC-versus-NOT_CONFIGURED mode, private credentials, consent commands,
limits and startup checks are unchanged. New authority bytes require their own
legitimate signed enrollment under that exact authority hash; startup does not
create one. This does not grant consent or qualify a native executable.

The resulting public [source-only import](native-import-client.md#source-only-import-without-model-input)
verifies the exact source closure without invoking MODEL, identity or Claim
owners. An old v2 semantic import cannot substitute an aa9 source-only request.
The required world-profile pin remains a startup dependency of the existing
combined native owner; it is not used to infer source-only qualification.

For [source-only selected evidence](native-import-client.md#source-only-selected-evidence),
also configure the existing local MCAP catalog with the exact source Event member
evidence IDs, whole-original hashes, relative paths and privacy classes. Use
`ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST`, `ENGRAM_HUB_LOCAL_EVIDENCE_ROOT` and its
existing explicit `ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY`. Startup indexes only the
declared originals. Source import resolves their signed selectors and creates
canonical reference bindings. Subsequent selected-evidence GETs require those
existing bindings and both current MemoryRead/EvidenceRead grants; they do not
repair missing bindings. The static catalog configuration is not participant
consent or a substitute for either Homewalk read grant.

## Explicit unsigned app source profile

Receiving `engram.local-homewalk-receiving/v3` requires all three explicit
booleans: `human_teaching_assertions`, `aa9_source_verification`, and
`app_source_verification`. Set the latter to true for
`POST /v1/homewalk/source-verifications/8f16d1b` with transport header
`engram.homewalk-app-source-admission/v1`. The original signed Event must use
schema `homewalk-source-verification-8f16d1b-v1`, payload version
`engram.homewalk-source-verification/v3` and native profile
`homewalk-8f16d1b-app-verification/v1`. See the
[app admission contract](../../../api/homewalk-app-source-v1.openapi.yaml).

For source import, supply the complete `native_import` fields above with
[installation v3](../../../config/schema/homewalk-native-installation-v3.schema.json)
and [consent authority v3](../../../config/schema/homewalk-current-consent-authority-v3.schema.json),
both pinning source `8f16d1ba6fe126491ec7607e3101cafb6a4f423d`. Native package
authentication must be NOT_CONFIGURED (1); the installation requires
SignedExport and refuses HMAC input. Source signatures and current permission
are independent requirements. Distinct authority bytes require a legitimate
signed enrollment under that authority; no old enrollment is converted.
App consent source/command wrappers use v2 as described in
[the local operator](local-operator.md#original-consent-sources-and-signed-journal-commands).
Inspector loading remains read-only.

The existing source-only import/evidence paths and v1 request/receipt hashes are
reused. The authenticated retained Event registration selects app versus aa9
composition without parser fallback. The app composition verifies the ten native
documents plus original source inventory, all 15 MCAP channels (including empty
ones), headers/clocks, raw RGB extraction, acquisition/privacy context, terminal
receipts and original checkpoint byte ranges. Its limits include 128 distinct
original hashes, 64 MiB original/archive bytes, 1 MiB inventory, topic payload
caps and three concurrent blocking material/projection operations. Cancellation
does not release a permit while its blocking work continues. Current consent,
source policy, installation and evidence are rechecked before release.

The pinned producer declares catalog `0da8d72a5c5f51df9e2c502b0c57bb4fa0b1ff19db11bdfd1be5b16fb53d0202`
in Swift and original records, while its generated catalog declares
`d0157a049adf53dd46e0d422531637eb1cc2b3893124fc15d090b45800f3300c`.
This closed compatibility profile retains that discrepancy and checks exact
topic mappings plus descriptor `d790cb97c0decda739fc2ad335b34cb2469bc0a15cec61a08df021df81d2d583`.
It does not assert that the two catalog hashes are equivalent. Original path
preimages for capability/checkpoint scope are unavailable; recorded equality
and checkpoint byte consistency do not establish native recovery or authority.
Unbounded clock uncertainty stays unbounded. No image points become geometry,
and no opaque system checkpoint becomes a registered or qualified model.

The retained August 8f publication is historical and its original consent has
expired. Its pure material interoperability test is distinct from a configured
current SOURCE_VERIFIED run, which requires a new legitimately authorized input.
Later Homewalk source commits need their own accepted pin; changing a build
string is not an upgrade path. Candidate-free teaching, qualified observation
and joint LOOP-A/B remain unfinished.

### Explicit 2271d48 app source

The separately registered source is
`2271d4846bd3dd2ddcad544d68ef7118fefadfe2`, with original publication report
`4a8a6596fa4e9e11d238d3d0c3646a6e484a05e7`. Use
[receiving v4](../../../config/schema/homewalk-local-receiving-v4.schema.json)
with all four required booleans. The new `app_2271d48_source_verification` flag
enables `POST /v1/homewalk/source-verifications/2271d48`; the three prior flags
retain their meanings. The transport remains `engram.homewalk-app-source-admission/v1`.
Its signed Event uses outer schema `homewalk-source-verification-2271d48-v1`,
payload `engram.homewalk-source-verification/v4`, native profile
`homewalk-2271d48-app-verification/v1`, and native NOT_CONFIGURED (1).

Source import requires [installation v4](../../../config/schema/homewalk-native-installation-v4.schema.json)
and [authority v4](../../../config/schema/homewalk-current-consent-authority-v4.schema.json)
with that exact full revision. Previous receiving versions cannot select this
installation. The same source-only command, evidence reads, bounded full material
composition and current access rechecks apply. The projector revision is checked
against the selected profile; relabeling original 2271 bytes as 8f is refused even
though the manifest input hashes are unchanged. Inspector still mounts no source
mutation route. The old catalog discrepancy, unknown uncertainty and qualification
limits above remain explicit; this profile does not accept a later catalog fix.

The retained fixture is an original **SYNTHETIC** producer publication, with
separately labeled Engram corpus wrapper and synthetic assertion references.
Its original history can be enrolled with the explicit
[current-consent v2 contract](current-consent-owner.md): retain the original
historical corpus separately and authenticate a complete new current grant for
each participant. Admit all exact signed sources before enrollment, using the
[operator v3 wrapper](local-operator.md#original-consent-sources-and-signed-journal-commands) and authority/v4.
The current corpus must preserve every original record and withdrawal. Startup
does not create these grants or turn a repository receipt into current permission.
Do not rewrite the original corpus or invent artifact bytes for the pure
fixture's synthetic assertion hashes.

Configured Hub and installed-client tests at runtime
`8d9d6deed3ce427019ab13c311a478a58a0844e9` reach SOURCE_VERIFIED with unchanged
2271 originals and separately authored synthetic current authority. They cover
lost-response reconciliation, cold restart, original RGB reads, missing/corrupt
files and public participant withdrawal. This is distinct from actual participant
provisioning, physical capture qualification and joint LOOP-A/B acceptance.

## Credential and file boundary

Native mode requires distinct app-only and receiver-only PostgreSQL logins on
the **same explicit literal loopback IP and port**. DNS names, multi-host
failover, Unix sockets, zero ports and differing `hostaddr` overrides are denied
for this new native mode. The observed database name, server address and port
must also match. Merely matching Docker-internal server values is insufficient.
HUMAN-only app connections retain the existing local-host validation.

The explicitly administered [runtime-login operator](local-operator.md#runtime-credentials)
provides the supported creation path after canonical migration 0042. It creates
one exact private-audited app/receiver pair in a dedicated local cluster, checks
real credentials and password refusal, and leaves scope/policy/consent/grant
provisioning to their existing owners. Startup itself remains read-only.

The app login must be a member of `engram_app` and not the receiver role; the
receiver must be a member of `engram_consent_receiver` and not the app role.
Actual session/current user must agree. Direct or inherited SUPERUSER, CREATEDB,
CREATEROLE, REPLICATION, BYPASSRLS, `engram_owner` and predefined `pg_` privileged
roles are rejected. The receiver credential is passed only to the existing
CurrentConsentJournal, never to app SQL or an engine callback. Runtime owner
authorization remains mandatory; a startup check is not a reusable permit.

The app preflight is read-only and requires the **already installed exact source
policy bytes** before either append-once store constructor can run. Missing or
different policy is an error. Startup creates no role, actor, source key, grant,
policy, participant enrollment or consent history. Authorized provisioning must
precede launch through the existing owners; this contract does not authorize it.
The public [local consent operator](local-operator.md#original-consent-sources-and-signed-journal-commands)
provides the source/journal composition with original signed inputs. Migration
0041 supplies scoped source SELECT to the receiver role; never add app membership
to work around missing source access.

New pinned files are bounded, nonempty regular files; final-component symlinks
and FIFOs are refused. Paths are at most 4096 UTF-8 bytes, without NUL/CR/LF.
Configuration, receiver DSN and HMAC files require Unix permissions with no group
or other bits (for example 0600); unsupported platforms fail closed for private
files. This checks permissions, not the operating-system UID. Config is at most
1 MiB; document manifest 1 MiB; world/authority 64 KiB each; descriptor 16 KiB;
receiver DSN 8 KiB; HMAC secret 32–128 bytes per its canonical owner; each retained
artifact at most the configured 1–64 MiB cap. Reads have a two-second deadline
and a three-job bound, with permits retained until blocking I/O actually ends.
Overall receiver construction has a fifteen-second deadline. Values, credentials
and paths never enter new startup errors; all setup finishes before listeners.

Pins are read once and retained immutably until restart. Replacing a setup file
does not silently rotate an active owner; restart with changed bytes under an
old hash fails. Actual evidence files and current consent remain live checks.
Do not put DSNs or capability tokens in URLs, logs, this document or manifests.

## MCAP, restart and acceptance limits

Native DOCUMENT input uses the new pinned document manifest/root and allowlist.
MCAP additionally uses the existing explicitly configured local evidence catalog
(`ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST`, `ENGRAM_HUB_LOCAL_EVIDENCE_ROOT`,
`ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY`). That separate legacy catalog remains its
original contract, not a newly SHA-pinned startup file. Exact original MCAP hash,
signed selector and current catalog checks remain the existing owner's boundary.
No automatic catalog, source or native mapping installation is inferred.

The author tests actual local processes and disposable PostgreSQL with synthetic
signed sources: DOCUMENT retry/restart, actual MCAP selector, unchanged default,
explicit HUMAN route selection, current withdrawal after load/restart, missing
policy, hostile files/configuration and privileged/shared credentials. HUMAN
startup tests demonstrate route composition and unchanged authorization errors;
new signed HUMAN Event admission is covered by its separate admission suite, not
claimed as a new process-level positive here. Completed-response restart is not
the full import interruption/crash matrix. See the task report for exact outputs,
fixed revision and skipped gates. Homewalk must consume the integrated revision
and pinned existing protobuf/HTTP contracts; this local test is not Swift,
native executable, device, empirical qualification or cross-repo acceptance.

## Personal-device receiving v6

The approved local personal profile is explicit in the closed
[receiving/v6 schema](../../../config/schema/homewalk-local-receiving-v6.schema.json).
Its native owner uses installation/v5, producer
`3def75fba38da3eb7006c2d34ff1dc32da73018e`, validator
`29ffae6dfa284302d71dab7f95ab2da521aa3bd0` and publication
`58e01bcce8708864d186b99d700b31f62d079011`. This remains the acknowledged
combination. Later producer builds and differently named preparation receipts
require separate compatibility evidence; a moving branch is not a supported pin.

Participant consent is `NOT_REQUIRED` only under the
[approved personal decision](../../../docs/campaigns/persistent-memory/APPROVALS.md#2026-09-13-personal-device-scope).
The installation retains four independently hashed artifacts: descriptor,
verifier, export policy and the approved personal policy. The fourth policy must
bind the exact source-profile fingerprint, tenant, site, purpose, namespace,
controller and native operator, along with restricted privacy, manual export,
manual deletion and HUMAN confirmation. Descriptor/version and all artifact
identity, scope and time checks remain mandatory. Missing participant plumbing
never selects personal applicability.

Receiving/v6 requires `human_teaching_assertions`,
`personal_source_verification`, `image_teaching` and `native_import` explicitly.
Use `personal_source_verification: true` to enable the separate signed BRIDGE
source route. `image_teaching.entity_privacy_scope` has the same explicit canonical
Entity scope rules as v5. The closed `native_import` contains only
`document_manifest`, `document_root`, `evidence_access`, `world_profile`,
`installation` and `limits`. The installation contains the four artifact pins
and `maximum_artifact_bytes`. It has no HMAC field. No participant receiver
connection or consent-authority field is accepted; `limits.max_corpus_bytes`
is exactly zero. Other resource ceilings are unchanged. Personal capture policy,
privacy receipt and personal export receipt each have a 1 MiB ceiling even when
the general document budget is larger.

Provision the local scope, exact source policy and capabilities with the existing
[supported operator](local-operator.md). Source policy must independently allow
the CAPTURE EvidenceObject Event, the personal BRIDGE verification registration
and the HUMAN image-teaching Event, with legitimate keys. The personal registration
is `homewalk-source-verification-personal-3def75f-v1`, payload version
`engram.homewalk-source-verification/v5`, native profile
`homewalk-3def75f-personal-verification/v1` and native authentication
`NOT_CONFIGURED`. Its exact document roles are 1–8, 11, 12 and 13. Native
NOT_CONFIGURED does not waive the Engram Event signature. Issue Import, HUMAN
Review, MemoryRead and EvidenceRead capabilities separately. Startup provisions
none of these identities, policies, keys or grants.

Migrate through 0044 with the existing database command. Launch the same
`engram-hub-local` binary with the usual source-profile, source-policy and
receiving-file/hash environment pairs and the app-role database credential.
On first use, start without the optional MCAP catalog, admit the signed original
EvidenceObject Events through `/v1/homewalk/sources`, then stop and restart with
`ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST`, `ENGRAM_HUB_LOCAL_EVIDENCE_ROOT` and the
separate explicit local catalog credential. Catalog startup indexes existing
admitted EvidenceObjects; retained files alone are insufficient. Every later
restart uses the same retained originals and database, without reseeding.
The private catalog credential remains with the operator; producer and memory
clients receive only their separately scoped current capabilities.

The [personal source admission](../../../api/homewalk-personal-source-v1.openapi.yaml),
[source import/v2](../../../api/homewalk-source-import-v2.openapi.yaml),
[image teaching/v2](../../../api/homewalk-image-teaching-v2.openapi.yaml) and
[source evidence/v2](../../../api/homewalk-source-evidence-v2.openapi.yaml)
contracts define the public operations. The new transport and request/receipt
hash domains are explicit; participant v1 and old verified-import contracts keep
their original requirements. A fresh installed client must select the personal
operation, never infer it from missing consent fields or retry a denied read
under a different profile.

Configured tests over the exact synthetic producer originals prove source import,
separately signed HUMAN PROPOSED teaching, cold Hub/database restart, current
query and original image evidence, and independent memory/evidence grant
revocation. This is local receiver acceptance with synthetic authority. It does
not establish phone capture, a qualified physical observation, correction/reversal
or the Homewalk-owned joint LOOP-A/B result.

## Personal correction and history receiving v7

The local correction candidate uses migration 0045 and the separately pinned
[`engram.local-homewalk-receiving/v7` schema](../../../config/schema/homewalk-local-receiving-v7.schema.json).
Retain every personal/v6 field and add
`"image_history_contract": "engram.homewalk-image-teaching-history/v1"`.
Recompute the receiving file's SHA256 for startup. The source profile, native
installation, imports, Entity/index identities and grants keep their original
identities across this receiving-file change.

Before the original teaching, the installed source policy must already permit
`engram.homewalk.human.image.teaching.corrected` for its HUMAN author. The
append-once policy owner cannot upgrade a previously installed policy that lacks
this permission. Receiving/v7 and schema registration do not grant it.

The [correction/history contract](../../../api/homewalk-image-correction-v1.openapi.yaml)
adds separate signed HUMAN admission, exact correction consumption and history
reads. Current REVIEW and controller IMPORT authorize consumption; independent
MemoryRead and EvidenceRead authorize subsequent reads. Participant consent
remains NOT_REQUIRED under the approved personal profile. Source authentication,
retention, revocation and explicit HUMAN confirmation remain enforced.

The original HUMAN confirms the same OBJECT, original exact interval, a different
existing ACTIVE PLACE, a new explicit confidence and rationale. The receiver
appends HUMAN PROPOSED Claim/CORRECTS/original DERIVED_FROM/audit in one transaction.
The original testimony and image remain queryable in the new history contract.
The current history selection is attributed testimony, not a Belief or a
qualified observation. Withdrawal and identity reassignment remain unavailable.

Keep migration 0045's selective read fence during executable rollback. An old
v1/v2 image-teaching read refuses a corrected object's history, including after
waiting for an in-flight correction. The previous receiver returns a value-free
DIGEST_CONFLICT/409 from its canonical lineage check; the new receiver returns
UNSUPPORTED_CONTRACT/400 for the selected corrected roots. Separate uncorrected
objects remain readable by name and ID. Explicit history reads check the
complete bounded chain and current permissions, rather than filtering hidden
history into an empty success. Validation status and remaining work are recorded
in the [correction task report](../../../docs/task-reports/E-05-homewalk-teaching-correction-20260914.md).

## Personal b830c82 receiving v8

The b830 successor has a separate closed
[receiving/v8 schema](../../../config/schema/homewalk-local-receiving-v8.schema.json)
and [installation/v6 descriptor](../../../config/schema/homewalk-native-installation-v6.schema.json).
It pairs producer and manifest validator
`b830c82f0c329e7ca0c84efc737ae5a42aad641d` with the original export published at
`6ee6017f0eb5e46165c45cceb9ed854f50c5aff6`. The original 3def/29ff installation
and admission receipts retain their exact identities. Neither a 92632ec build
nor a moving producer branch selects this successor.

Use the same explicit startup/install commands, app database, source and evidence
owners, four retained artifact pins, controller policy and resource limits as
personal receiving/v7. Select `engram.local-homewalk-receiving/v8` and retain the
required `image_history_contract: engram.homewalk-image-teaching-history/v1`.
The installation descriptor must independently select
`engram.homewalk-native-installation/v6`, the full b830 producer revision above
and `homewalk-b830c82-personal-verification/v1`. Recompute the descriptor reference
and receiving-file SHA256 after creating that explicit configuration. Mixing the
old installation and new receiving file, or the new installation and old
receiving file, is rejected. This is separate installation of a provenance
profile; it does not migrate old imports into the new source identity.

The signed BRIDGE route is
`POST /v1/homewalk/source-verifications/personal-b830c82`, using the existing
`engram.homewalk-personal-source-admission/v1` transport header. Its exact schema
is `homewalk-source-verification-personal-b830c82-v1`, payload contract
`engram.homewalk-source-verification/v6`, and native profile
`homewalk-b830c82-personal-verification/v1`. The Event type and payload type URL
remain `engram.homewalk.source.verification.recorded` and
`type.googleapis.com/engram.v1.HomewalkSourceVerification`. Personal document
roles 1–8, 11, 12, 13 and native authentication `NOT_CONFIGURED` remain mandatory.
The original package, manifest-validator input map and MCAP STREAM_INDEX build
revision are checked together. Relabeling an old assertion or installation does
not repair different original producer bytes.

Source-import/v2, image-teaching/v2, source-evidence/v2 and correction/history/v1
keep their existing public calls, current authorization and hash domains. Use
the public personal SDK/CLI operations described in
[the client contract](native-import-client.md#personal-b830c82-source-pair).
The approved policy still requires source authentication, current controller/read
authorization, manual retention rules, revocation and separate HUMAN teaching
confirmation. Participant fields, HMAC and a participant corpus remain invalid.
This compatibility profile provides no empirical clock/frame/quality or model
qualification and is not a Homewalk-owned joint acceptance result.

### Personal bounded 22ba9d8 receiving v9

The bounded personal profile pins producer
`22ba9d8782713267f78d9e222faa77fe8a51889e`, manifest validator and policy
implementation `ba71580688d9a646d18f4684c08a93c5e6209bb9`, and publication
`0f2c467dbc9fcc6bf07713539d5d3b7e6e3866e6` separately. Use
[receiving/v9](../../../config/schema/homewalk-local-receiving-v9.schema.json)
and [installation/v7](../../../config/schema/homewalk-native-installation-v7.schema.json).
Retain the same explicit local source policy, BRIDGE/HUMAN sources, controller,
read capabilities, persistence and operator provisioning described above. Startup
creates no authority. Participant consent is NOT_REQUIRED only under the
approved installed personal policy; source authentication, retention, revocation
and explicit HUMAN teaching remain required.

`POST /v1/homewalk/source-verifications/personal-bounded-22ba9d8` requires the
existing `engram.homewalk-personal-source-admission/v1` transport, outer schema
`homewalk-source-verification-personal-bounded-22ba9d8-v1`, payload contract
`engram.homewalk-source-verification/v7`, and native profile
`homewalk-22ba9d8-personal-bounded-verification/v1`. The public SDK signer and
`decode_personal_bounded_source_verification` select this tuple explicitly.
Personal source-import/v2, HUMAN teaching/v2 and correction/history/v1 retain
their canonical owners, hashes and semantic meanings.

The native document manifest uses `engram.local-native-documents/v2` with the
same closed fields as v1. Its operator `maximum_document_bytes` is at most
1,073,741,824 and may be tighter. Archive input is at most 1 GiB, each source MCAP
at most 512 MiB, and each other document at most 256 MiB. MCAP aggregate decoded
chunks/message bytes are at most 512 MiB; individual records and chunks remain
at most 64 MiB. All selected-profile inventory, count, clock, frame and image
budgets remain enforced. Selected output remains at most 64 MiB and 256 messages.
Old document, receiving, installation and source versions retain their limits;
mixed profiles fail closed. Use an optimized receiver build for the bounded
source; the 20-second material, 30-second receiver and 35-second SDK deadlines
remain unchanged. Local execution measurements are recorded in the task report,
not a hardware capacity guarantee.

Bounded evidence requires the separately selected
[source-evidence/v3 representation](../../../api/homewalk-source-evidence-v3.openapi.yaml).
The resource remains `/v2/homewalk/source-imports/{import}/evidence/{event}/{ordinal}`
and its `/mcap` suffix, matching the teaching's original `evidence_path`.
`X-Engram-Homewalk-Contract` and returned metadata must be
`engram.homewalk-source-evidence/v3`. Only original `file_bytes` has the larger
512 MiB ceiling; neither the evidence body nor each selected message gets a
larger allowance. Legacy v1/v2 headers are refused by the bounded owner.
Metadata never authorizes a later read; every read rechecks current permissions,
original bytes and revocation. No version upgrade or cached fallback occurs.

The complete producer fixture contains a 508,680,740-byte archive and
155,779,484-byte original MCAP. Its 21,629 source paths retain 21,628 distinct
original digests and 171 lineage groups with two roots. Those groups preserve
original acquisition correlation and never create independent evidence. This is
producer-authored synthetic input; supplied actor/HUMAN provisioning remains
synthetic. The pinned clock uncertainty is unbounded. Physical capture,
measurement/model qualification and the Homewalk-owned joint runner remain
separate acceptance requirements. Inspector identity-reader/v1 still has its
64 MiB source ceiling; this bounded receiver selection does not widen it.


## Personal image identity receiving/v10

Receiving/v10 retains the exact bounded 22ba9d8 producer, ba715806 validator,
installation/v7, private pins and limits from receiving/v9. It additionally
requires `"image_identity_contract":"engram.homewalk-human-image-identity/v1"`.
Use the [closed configuration schema](../../../config/schema/homewalk-local-receiving-v10.schema.json).
No previous version mounts the new routes. The migration set must include
0046; the normal explicit bootstrap-admin `db-up` applies it forward without
rewriting existing history. Do not run migrations with an application credential.

The HUMAN source policy must explicitly include
`engram.homewalk.human.image.identity.asserted` in its sorted allowed-event list.
Existing immutable installed policies are not silently widened or replaced.
A receiver whose installed policy lacks that permission cannot admit the new
source; use the existing legitimate provisioning process for the chosen scope.
Startup does not issue credentials, create actors, change retention, grant
consent or promote a model. Controller IMPORT and current HUMAN REVIEW are both
required when consuming a decision. Historical reads use independent current
MEMORY_READ and source/evidence authorization; revoking a write grant does not
erase historical identities or grant memory access.

The [public operations and acceptance case](native-import-client.md#standalone-human-image-identities--receivingv10-draft)
separate a retained identity from teaching and observation. New creation allocates
canonical Entity and NAME alias IDs; selecting an existing identity checks its
current active type, privacy and purpose. Same names do not merge. GET reopens
existing effects and originals without normalization or repair. The original
source clock uncertainty remains unchanged.
