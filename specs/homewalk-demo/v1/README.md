# Homewalk consumer contracts: unreleased v1

Status: **unreleased Engram contract candidate; joint C-02 acceptance pending**.
Canonical newly authored definitions are `proto/engram/v1/homewalk_demo.proto`
and `proto/engram/v1/homewalk_operations.proto`; binary HTTP projections are
`api/homewalk-demo-v1.openapi.yaml` and `api/homewalk-operations-v1.openapi.yaml`.
Neither file is a recovered original. Existing EMP machine contracts and
[accepted Event admission](../../../docs/rfcs/0003-event-envelope-admission.md)
take precedence. [Maintainer approval](../../../docs/campaigns/persistent-memory/APPROVALS.md)
permits this bounded work; it does not create runtime or cross-repository evidence.

## Implemented seam versus future operations

Rust `engram_core::homewalk_demo` and Python `engram.homewalk_demo` implement
closed import/review shape validation, exact request retention/digest and
same-key digest comparison. Receipt consumers check scope/request/package/hash,
bounded mapping lineage and COMPLETE-stage shape. `homewalk_operations` in both
languages checks the operation families below and success-reply correlation.
These are pure offline functions. Server receipt generation, actual journal
effects and HTTP routes are **not implemented by these consumers**.

The opt-in [E-02 runtime](../../../docs/task-reports/E-02.md) registers exact
payload schemas and independently scoped sources. The
[E-03 runtime](../../../docs/task-reports/E-03.md) persists/reconciles the import
journal through STARTED/EVIDENCE_PENDING, with current authorization on reads.
Configured MCAP catalogs reopen/hash source bytes and resolve the exact signed
selector; missing bytes stay pending and corruption is quarantined. Verified
IDs are historical stage evidence, not a read grant or independent-frame count.
Native-session verification and downstream effects remain incomplete;
E-04/E-05 must resolve external mappings and validate exact source/review
bindings. None of those gates is replaced by a successfully decoded message.

Episode, world-query/compilation, procedure lifecycle, candidate batch and the
separately versioned simulator now have typed contracts and Rust/Python vectors.
No Homewalk/Swift or C-03 qualification freeze is inferred from local decoding.

## Closed wire profile

HTTP import bodies use `application/x-protobuf`, not protobuf JSON. Each new
message is bounded to 1,048,576 bytes inclusive before decoding; transport must
also enforce that limit before buffering. No compression is supported here.
The version and mapping version are exact, case-sensitive strings. Unknown
versions or critical fields are never ignored.

For **only the newly defined Homewalk messages**, the v1 wire
profile requires ascending field-number order, shortest varints and lengths,
one occurrence per singular field, omission of implicit default values, and
the declared repeated-field order. Nested source selections obey the same
rules. An optional present ordinal zero is encoded and retained. No maps,
Struct, Any or signed Event is permitted in these closed messages. Canonical
nested ScalarValue.json_value and Belief.actionability_summary are forbidden
in the operation profile; this does not restrict their existing consumers. Unknown tags,
unknown enum numbers, groups, duplicates, alternate encodings and malformed
UTF-8 fail closed. Introducing another critical field requires another command
version; additive EMP descriptor compatibility alone is not consumer acceptance.

Both pinned language encoders produce this restricted profile, independently
checked against shared fixture bytes. Rust compares the parsed known-field
encoding with the exact input; Python first discards unknown fields from its
temporary view, then compares. A mismatch is rejected, never normalized and
accepted. This is **not** a general assertion that protobuf serialization is
canonical, and it does not define Event or procedure hashing.

Signed Events continue through existing exact-wire `AppendEvents.event_wires`
or HTTP `eventWires`. Never decode Event JSON and reconstruct a signed wire.
Opaque forwarding preserves unknown-bearing original wires; that does not make
them eligible for integrity verification or admission. Existing Rust schema
inspection, Python canonical admission and separate lossless relay have their
existing distinct behavior. Existing Event fixtures/descriptor hashes are unchanged.

## Import identity, scope and references

Every Engram ID is a raw 16-byte RFC 9562 UUIDv7. Homewalk session/candidate IDs
are unchanged opaque UTF-8 strings, 1..256 bytes without Unicode Cc controls.
They are not labels, private simulator IDs, hashes of labels or Engram UUIDs.
No trimming, case folding or Unicode normalization is performed. Unknown
identifier namespaces remain a producer-policy decision, not inferred trust.

Package, manifest, exact reviewed-batch and exact candidate digests are 32-byte
SHA-256 values, with no additional hash domain. The batch digest binds the
**retained exact standalone candidate-batch payload bytes**, not the enclosing
Event or display text. A candidate digest binds the exact nested candidate
message bytes, excluding the surrounding protobuf field tag and length.
Only after closed-profile validation proves byte-for-byte decode/reencode
equality may a consumer extract and encode that candidate to recover those
bytes. Never reconstruct a signed Event for this check. E-02 registers the closed
candidate-batch source schema; admission alone does not validate its evidence.
The package digest does not
replace the manifest digest or signed Event integrity hash.

Source/review Event ID lists contain 1..256 distinct IDs in strict byte order.
Source selections contain 1..256 distinct `(event_id, ordinal)` pairs, ordered
by ID then ordinal; each ordinal is present and at most 255. An import selection
must name a source Event in that same request. The Hub must subsequently load
the exact admitted Event and resolve its signed evidence reference by ordinal;
the client cannot substitute a URL, selector, byte range or unsigned annotation.
All references must be visible under current authenticated scope and consent.

The positive imported revision is a uint64, including values above 2^53; do
not pass it through a JavaScript floating-point number. Corrections use a new
immutable revision. Authentication supplies tenant/site, actor/producer
namespace and purpose; no request-body field confers them. The server checks
those against the signed source/review Events and current policy.

Two persistent uniqueness constraints are required in E-03:

- `(tenant, site, producer namespace, caller idempotency key)` binds one exact
  request digest for its lifetime, even if a new package digest is supplied.
- `(tenant, site, producer namespace, source session, imported revision)` binds
  one immutable import/request/package. A different caller key cannot create a
  second logical import or silently replace that revision.

Request identity is `SHA256("ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V1\0" || exact_body)`.
The domain is literal ASCII with NULs; the complete received body is the final
component, so no length delimiter is needed. Source package/session/revision
are included through that exact body. A same-key digest mismatch returns
`digest_conflict`. The pure `reconcile_digest` helper only performs this
comparison; the caller must hold the journal transaction/lock. It does not
reserve the key or provide concurrency/crash/idempotency acceptance by itself.

## Review and staged receipts

The review binds session/package/imported revision, exact batch and candidate
digests, external candidate identity, signed source selections and explicit
decision. CONFIRM_SAME requires a target UUIDv7. CONFIRM_NEW, REJECT and
UNRESOLVED forbid a target; CONFIRM_NEW/REJECT also forbid alternatives.
Alternatives are 0..256 distinct ordered UUIDv7 values excluding the target.
An optional superseded review Event preserves correction lineage.

E-02's proposed registry triple is `engram.homewalk.review.recorded`,
`type.googleapis.com/engram.v1.HomewalkReviewReceipt`, `homewalk-review-v1`.
It is **not registered or activated here**. Its bounded validator must call the
closed decoder; the append/identity workflow must verify the currently admitted
HUMAN source, exact batch/candidate membership and scope/evidence bindings.
A valid HUMAN signature alone is not review of other bytes; a model cannot
author review or Authority. Review neither resolves an identity on its own nor
turns ownership/permission teaching into an action grant.

Staged import phases preserve partial durable progress: STARTED,
EVIDENCE_PENDING, REVIEW_PENDING, READY_TO_PROJECT, COMPLETE, QUARANTINED,
FAILED. A later failure cannot roll back previously admitted immutable Events.
Reconciliation checks actual remote/local receipts before creating effects;
HTTP success or deserialization is not COMPLETE. COMPLETE requires all stages
required by the exact request, current evidence/review eligibility, committed
identity/Claim effects and verified projection receipts. Unresolved review
cannot silently become a resolved import. Pending/outcome-unknown is not success.

The declared receipt is a projection of the journal. Its hash is
`SHA256("ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V1\0" || receipt_without_receipt_sha256)`
using the same restricted known-field profile (no maps/Structs). Receipt
generation and verification of actual effects remain E-03 work. The pure receipt
decoder verifies this digest and bindings, not server authenticity or real effects.
Scope is server-reported, not a new capability.
All receipt repeated fields are bounded to 256. Mapping records reference the
once-allocated **observed identity and hypothesis**, not a mutable final merge
winner, and retain source/review/mapping/reversal Event lineage.
`accepted_event_ids` is the ordered subset of the request's source Event IDs,
not a union with review IDs. COMPLETE covers all requested source IDs and all
requested review IDs through mappings, and requires evidence, mapping, Claim and
projection IDs. FAILED/QUARANTINED require a failure and may preserve prior effects.

## Operation profile

`HomewalkOperation.contract_version` is exactly `engram.homewalk-operations/v2`.
The unreleased v1 at descriptor 9 is superseded and explicitly rejected. Version 2
adds exact procedure mutation-request binding at descriptor 10; prior descriptor
bytes are immutable. Import/review and the independent simulator adapter remain
v1. The operation hash profile below is unchanged: the exact version string is
part of its input, so versions cannot share a request identity.
Its exact-wire identity is
`SHA256("ENGRAM\0HOMEWALK_OPERATION\0V1\0" || exact_operation_wire)`.
`decode_operation` checks shape; `decode_reply(reply, request, caller_scope)` also
checks success-family correlation. Caller scope must come from trusted current
authentication. A standalone failure has no correlation digest and is not accepted
by that success decoder; its association belongs to the authenticated exchange.
Procedure mutation replies must carry the exact request digest; candidate/source
identity alone is not correlation of validation or approval. World replies must
contain `world_at` in every returned Belief's half-open valid interval, including
the diff-before snapshot. Requesting text/blackboard requires compilation with
exactly the requested formats; unrequested compiled formats are rejected.

All Scope IDs are UUIDv7 when present; tenant/site/purpose/privacy are required,
privacy is a known nonzero canonical value, groups are ordered unique opaque IDs
bounded to 256. Timestamp seconds/nanos use protobuf's exact supported range;
intervals have a start and an optional strictly later end. No microsecond conversion.
All unqualified integer enum values and missing required message fields fail closed.

| Family | Contract meaning and hard limits |
|---|---|
| World query | Reuses QueryMemoryRequest in a restricted subset: exact caller scope/context, task/description, sorted output formats, latency 1..60000 ms, evidence count 1..256 and token budget 1..65536. Its old time_scope is absent: this wrapper owns exact world/recorded cuts. Targets are 1..32 complete keys sorted by encoded key. max_items 1..256 bounds each snapshot; max_bytes 1..1048576 bounds the whole reply. Current forbids recorded cuts; historical requires one, diff requires strictly ordered before/after cuts and include_historical_state. |
| World read | Exact keys and canonical typed Belief, history/revision, source observations and unresolved identity alternatives. Missing Belief is explicit missing projection with no invented lineage. Each source selection is preserved; age is exact nonnegative evaluated_at minus observed_at. Evaluation equals read_at; recorded/computed timestamps cannot follow it. USE needs clock qualification and, for spatial predicates, frame qualification. Identity/artifact existence, real review and freshness eligibility remain owner checks. |
| Compilation | Optional derived CompiledViews, ordered unique formats 1..3, exact UTF-8 content, SHA-256 content identity, pinned compiler and expiry strictly after read_at. Structured/blackboard use application/json; text uses text/plain; charset=utf-8. This new hash recipe does not change existing compiler outputs. E-08 must validate/render semantics, preserve citations, enforce actual token budgets and invalidate derived views on source lifecycle changes. Content decoding alone is not semantic validation. |
| Episode | Read-only canonical history index: episode/task/planner session/scope/goal, initial sources, model/runtime/prompt/tool pins, snapshots, ordered unique execution steps and unfinished commitments. Steps and ID lists are bounded to 256. Terminal known Outcomes need IDs; an unknown delivery may not yet have one. Effect ACHIEVED needs observations, independent of command termination: a cancelled prefix can achieve an effect, and SUCCEEDED can have effect UNKNOWN. |
| Procedure | Candidate references exact registered engram-skill source and source episode/outcome/evidence; validation binds source/target/execution/Outcome/independent observations; activation additionally names distinct validation and HUMAN approval Events plus simulation scope/profile. Lifecycle is a derived view, not a model-assigned promotion. Lists are bounded to 256, failures to 16. Pure checks do not prove actual validation, HUMAN admission or current applicability. |
| Applicability | Query pins task, memory snapshot, candidate IDs, robot, recovery profile and evaluation time. Reply binds request digest; USE requires nonempty ACTIVE_SIM procedures without unmet conditions. Correlation restricts procedures to requested IDs/caller scope and requires expiry after evaluation. Current policy, capabilities, freshness and real qualification remain runtime checks. |
| Simulator | Exact `engram.homewalk-simulator/v1` target with source/binding/robot-manifest/scene/runtime/recovery pins and SIMULATED provenance. START_OR_GET binds proposal, Decision, deadline and at most 32 ordered parameters. GET/CANCEL/GET_OBSERVATIONS forbid all start-target fields; cancel needs a cancellation UUID; only observation retrieval accepts a cursor. Durable receipt phase, termination and observed effect remain distinct. Correlation checks execution/command identity, cancel receipt presence and exact returned cursor increment. Actual cancel Event binding and at-most-one Outcome are owner checks. |
| MODEL candidate batch | Session/package/import revision, exact model input and model/runtime/prompt/tool/schema pins, 1..256 ordered external candidates. Each has typed value, interval, source selections, quality profile and explicitly present uncertainty_ppm 0..1000000. Spatial candidates require source frame; traversable requires finite validity. Missing qualification remains a proposal, not SUPPORT. Registering this Event payload and retaining exact bytes is E-02 work. |

The seven predicate/profile pairs are the existing uppercase `*_V1` profiles
for owned_by, normal_location, observed_at, inside, on, in_room and traversable.
Traversable is Boolean; the other six values are entity identities. Never conflate
observed_at with normal_location or interpret ownership/permission as Authority.
Belief lists/alternatives are bounded and ordered; unknown/disputed/redacted cannot
carry selected facts, and disputed requires alternatives. Exact source roots,
qualification receipts and current evidence lifecycle still require owner validation.

World snapshot identity is
`SHA256("ENGRAM\0HOMEWALK_WORLD_READ\0V1\0" || read_without_snapshot_sha256)`.
START_OR_GET command identity is
`SHA256("ENGRAM\0HOMEWALK_SIMULATOR_COMMAND\0V1\0" || command_without_command_sha256)`;
get/cancel/observations retain that original start digest. Wire parameter names are
ASCII `[a-z][a-z0-9_]{0,63}` and values only UUID entities, Booleans or integers
within +/-1,000,000,000. These are transport bounds, not qualified actuator limits.
No client endpoint, executable, arbitrary text/JSON or private simulator ID is accepted.

Artifact references carry kind, bounded name/version, 32-byte content hash and
owner hash profile, never a URL/payload. Model/runtime/prompt/tool/scene/robot/world/
recovery/clock/frame/projection/schema artifacts use SHA-256 of exact retained bytes.
Procedure source and binding instead preserve the existing engram-skill v0 BLAKE3
recipes: `BLAKE3(domain || NUL || serde_json::to_vec(owner_struct))`, domains
`engram.skill.procedure.v0` and `engram.skill.binding.v0`. Do not hash arbitrary
JSON or protobuf and call it the existing procedure identity. Registration and
canonical ProcedureVersion mapping remain E-10 owner work; a reference cannot
submit an unregistered executable. Hash matching does not confer qualification.

## Transport and errors

The declared import routes require an independently scoped import capability,
separate from review, evidence, memory and simulator capabilities. Authenticate
before path/body interpretation or storage access. Reject duplicate credentials,
query parameters and unsupported media types; never put credentials in URLs.
Loopback configuration stays closed. A phone/nonlocal export needs its own
approved encrypted/authenticated transport, not public Inspector exposure.
All responses are bounded, `Cache-Control: no-store`, with capability-aware
`Vary`. Errors never echo request bytes, identifiers, paths, credentials or
private evidence. Restriction/revocation is not successful preview fallback.

`HomewalkFailure` combines the existing `EngramErrorCode` with a closed campaign
reason. Unsupported contracts use PROTOCOL_VERSION_MISMATCH; malformed input
uses INVALID_ARGUMENT; changed content uses HASH_MISMATCH + DIGEST_CONFLICT;
missing evidence uses EVIDENCE_MISSING. Other declared reasons retain their
separate canonical policy/authority/runtime meaning. Both consumers enforce this
exact mapping (all other pairs fail): invalid argument/incompatible robot →
INVALID_ARGUMENT; unsupported contract → PROTOCOL_VERSION_MISMATCH; untrusted
source → UNAUTHORIZED; revoked consent → POLICY_DENIED; scope mismatch →
SCOPE_DENIED; digest conflict → HASH_MISMATCH; missing evidence → EVIDENCE_MISSING;
ambiguous identity/unqualified geometry/stale precondition/outcome unknown →
DEGRADED_MODE; expired decision → DECISION_EXPIRED; unavailable model →
MODEL_UNAVAILABLE; unavailable runtime → RETRYABLE. `retryable` means reconcile
the same key when eligible, never allocate a replacement execution/import key.

## Fixture provenance and consumer handoff

`fixtures/commands.json` contains 83 synthetic positive/negative wires made
by the small independent writer in `tests/homewalk_demo/generate_fixtures.py`,
not by either production decoder. Both Rust and Python construct the golden
request independently and exercise the shared failures and request digests.
The real existing Event integrity/relay seam is separately exercised.
`fixtures/responses.json` adds 47 independent receipt cases and
`fixtures/operations.json` adds operation and request/reply cases, regenerated
by their corresponding `tests/homewalk_demo/generate_*.py` scripts. All synthetic
artifact names/digests are shape-test data, not installed or qualified artifacts.

The base64 container `fixtures/teaching-selection.json.base64` preserves all
26,188 original bytes (including the absence of a final newline) from
[Homewalk's synthetic fixture](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/fixtures/homewalk/golden-v2/source/teaching-selection.json).
Decoded SHA-256: `f3e1ca1a808c6af5defc29ee34728f848fcd27a0615df97c431d552fdb3df4ac`.
Its own fixture-data CC0 notice is retained in `fixtures/Homewalk-LICENSE.txt`;
this is not a license claim about Homewalk implementation/proto code.

The pinned [marker](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/markers.proto),
[time](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/time.proto)
and [privacy](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/proto/homewalk/v2/privacy.proto)
sources were inspected read-only. No Homewalk implementation was vendored.
Session/device-monotonic ns is not UTC; import time cannot refresh it. Preserve
clock/segment/mapping receipt, optional zero and exact selector/byte-range hashes.
Homewalk privacy enums cannot be ordinal-cast into Engram classifications.
DEGRADED/missing modalities in the producer fixture stay missing, not qualified
geometry. Ownership, normal-location and permission markers are HUMAN_REPORTs,
not verified observations, resolved identities or Authority.

The [C-02 report](../../../docs/task-reports/C-02.md) records the exact tested
implementation revision and handoff tuple after the fixed-revision gate. Homewalk
must consume that exact tuple for **this slice only** and independently retain
its actual Swift/bridge/revision evidence. Swift serialization, device capture,
runtime import and joint campaign acceptance are NOT_RUN here.

## Native verification and explicit inference continuation

`homewalk_ingest.proto` adds closed, unreleased source-verification and MODEL
assessment assertions, and `engram.homewalk-import/v2`. Descriptor 11 is additive;
descriptors 1–10, signed CandidateBatch v1, and import/review v1 bytes, validators
and digest meanings remain unchanged. Original v1 HTTP routes remain unchanged;
the explicit v2 journal and additive source routes are separately named below.
The native and assessment assertions now have role-bound source registrations:
BRIDGE import grants may submit native assertions and MODEL import grants may
submit assessments, each requiring its own explicit active source-policy Event
permission and exact registered signature. Descriptor 11 and the separate
`config/schema-registry/homewalk-ingest-v1-validator.json` pin bounded shape
validation. Field occurrences and individual packed enum items share the supplied
collection budget before typed allocation. Existing candidate/review validator
identities remain unchanged. Assertion admission is not model registration or
implemented native verification. The separately implemented
[local model-binding profile](model-bindings.md) supplies bounded signed
registration and read-only provenance resolution; it does not activate models.
`fixtures/ingest.json` is an independent synthetic wire corpus, not Homewalk
execution or measured qualification. Generated bindings cover four languages.

The same closed protobuf profile, 1 MiB bound, UUIDv7, 1–256-byte opaque IDs,
presence-sensitive ordinal and 256-element bounds apply. No map, Struct, arbitrary
document body, endpoint, executable or secret is introduced. Missing critical
fields/versions fail closed; no missing probability is defaulted or normalized.

### Native producer assertion

`engram.homewalk-source-verification/v1` binds the original contract set at
Homewalk `fceb11b0879f276d4a7094dfaada74a9c7df1810`, named
`homewalk-fceb11b-native-verification/v1`. The verifier and export-policy
ArtifactVersion hashes mean SHA-256 of exact retained bytes. The receiving owner
must authorize the actual admitted exporter/verifier, check current policy and
consent, bind exact retained native documents and independently resolve imported
evidence. A correctly shaped assertion cannot supply any of that authority.

Native hash meanings are deliberately separate:

| Field | Meaning at the pinned native contract |
|---|---|
| `archive_sha256` | Exact deterministic HOMEWALK_ZIP_V1 archive bytes |
| document `exact_sha256` | Exact complete retained document/member bytes |
| `manifest_self_sha256` | Canonical JSON excluding the manifest's own hash field |
| `index_self_sha256` | Canonical index JSON excluding its own index hash field |
| `logical_root_sha256` | Native framed ordered package-entry metadata digest |
| `content_merkle_root_sha256`, `final_merkle_root_sha256`, `tree_sha256` | Distinct native hash-tree identities, not the logical package digest |
| `seal_receipt_sha256`, `verification_receipt_sha256` | Native domain-framed receipt hashes, not arbitrary JSON byte hashes |

The primary owners are the pinned
[manifest validator](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/session_manifest_contract.py#L169),
[package layout](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/layout.rs#L512),
[archive verifier](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/verify.rs#L649)
and [tree verifier](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/hash_tree.rs#L872).
At that revision, direct `verify_package` compares/copies root fields rather
than rebuilding the tree. Its PASS alone cannot assert FULL_HASH_TREE: compose
the native tree owner and check its receipt status, not just a successful call.
Manifest validation alone reports no media reads. A selected-leaf proof is not
whole-tree verification. No native implementation is vendored here.

All ten document roles are required once, in role order, and point to distinct
signed selections: archive, manifest, index, seal, package verification, tree,
tree verification, manifest validation, consent and export. Archive byte count
and exact hash must agree with its document. All four aspects are explicit and
ordered: MANIFEST, INDEX, ARCHIVE_MEMBERS, FULL_HASH_TREE. Incomplete/failed native
verification cannot author this successful-assertion profile; retain its original
failure evidence separately and leave the import pending/quarantined as eligible.
Authentication distinguishes NOT_CONFIGURED from VERIFIED; the latter is native
HMAC authentication, not Engram Ed25519 Event admission. No HMAC secret travels
in this contract. NOT_CONFIGURED requires an independently approved signed-export
trust policy, never silent relabeling as authenticated.

Member bindings preserve original manifest artifact IDs and exact file size/hash,
ordered by signed selection. Multiple selections of one member must agree on
size/hash; these are not independent physical evidence roots. Actual membership
in the retained manifest/archive remains an owner check, not a string match.
If a document and member share the same signed (Event, ordinal), their exact
byte hash and count must also agree; cross-list contradictions fail decoding.

### Model assessment assertion

`engram.homewalk-assessment/v1` references the exact candidate batch Event and
batch/candidate bytes. `initial_confidence_ppm` is explicitly present in
0..1,000,000 and converts to canonical Probability by division by 1,000,000.
Candidate `uncertainty_ppm` and HUMAN review are separate quantities; neither is
its substitute. The canonical ModelId, proposer version and exact admitted
model-binding Event must resolve through trusted registration and match the
batch's existing artifact/input pins. A caller cannot mint a registration by
choosing a UUID. The separate [local binding owner](model-bindings.md) implements
that bounded registration and resolution seam; artifact/license/calibration
qualification and composition into reviewed Claim ingestion remain pending.

UNQUALIFIED omits all calibration fields. CALIBRATED requires an exact retained
profile, domain and signed evaluation-receipt selection, but is still a MODEL
assertion until those inputs are independently qualified. A profile reference
alone is not empirical calibration. Both modes remain PROPOSED inputs, never
accepted Beliefs or Authority.

The explicit identity distribution has NEW_ENTITY first with true oneof value,
then distinct known UUIDv7 IDs in order, and explicitly present 0..1,000,000 ppm
probabilities. Total mass is 1,000,000 within an explicit 0 or 1 ppm tolerance,
matching the canonical Entity maximum 1e-6. No uniform/one-hot distribution is
invented. The identity owner still rejects a known alternative equal to the
once-allocated observed Entity and applies canonical scope/hypothesis rules.
Conversion to the canonical owner is binary64 `ppm / 1,000,000`, with ordered
addition in the retained distribution order. Both the exact integer mass bound
and the unchanged canonical binary64 mass/tolerance check must pass. For example,
999999 ppm with tolerance 1 ppm lies just outside the canonical floating-point
tolerance and is rejected; consumers must neither normalize it nor widen the
tolerance. Python uses ordered addition, not its compensated `sum()` algorithm.

### Import v2 identity and correlation

The v2 wrapper requires a valid unchanged v1 request plus distinct, listed native
verification, candidate-batch and assessment Event IDs. Its source-ID aggregate
remains bounded by v1, so mandatory roles reduce the possible assessment count.
For this wrapper only, `source_package_sha256` explicitly means exact archive
bytes, and `source_manifest_sha256` means the complete manifest member bytes,
not its self-digest. The request identity is
SHA-256(`ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V2\0` || exact wrapper bytes).
No existing v1 digest/key is converted, and changed bytes under a permanent key
remain a conflict in the explicitly versioned journal. The shared permanent
caller key and session/revision namespace prevent an implicit v1/v2 upgrade.

`decode_import_verification` checks session/revision, exact archive/manifest
hashes, the complete selected-member set and document source-ID membership.
It does not prove the actual admitted Event ID/actor, current access, native
verification, model binding or durable effects. The local Rust review owner
separately reopens retained signed sources under a current controller grant,
checks source attribution, Actor roles, current policy and every selected member
and native-document ordinal, then returns correlated review inputs. It is not
current consent, native execution, model qualification, a Claim permission or
import completion. The opt-in local Hub exposes separate POST
`/v2/homewalk/imports` and GET `/v2/homewalk/imports/{import_id}` routes under
the exact v2 contract header; see `api/homewalk-import-v2.openapi.yaml`.
They retain exact correlated pending receipts across reconnects. Current
BRIDGE/HUMAN controller checks precede body reads and guard transaction commit.
Existing v1 routes remain unchanged. Homewalk must not send v2 commands to v1
routes or interpret MCAP verification as COMPLETE. Reviewed identity, qualified
Claim and projection stages remain incomplete; local v2 routing is not native
or cross-repository acceptance.

### Correlated import-v2 receipt profile

Reuse `HomewalkImportReceipt` with exact `contract_version =
"engram.homewalk-import/v2"`. Identity is SHA-256 of
`ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V2\0` followed by the closed receipt with
`receipt_sha256` omitted. `request_sha256` binds the exact entire verified-import
wrapper under its V2 request domain, never the inner V1 digest. The archive hash
must match the nested request and returned Scope must exactly equal the trusted
caller's expected Scope.

Rust/Python `homewalk_ingest::decode_verified_import_receipt` (Python uses `.`)
take the validated wrapper and trusted Scope. `VERIFIED_IMPORT_RECEIPT_DOMAIN`
exposes the exact seal prefix for the journal owner. Both retain the existing
1 MiB closed profile, known phase, positive receipt revision, ordered bounded
UUID lists, mapping/review membership and COMPLETE requirements. COMPLETE needs
every requested source, verified evidence, resolved mappings, Claims and
projection receipts without failure. Declared effect IDs do not prove those
effects exist; current source/consent/qualification and durable truth remain
owner checks. No v1 decoder, mapping version, signed Event or descriptor changes.

`fixtures/verified-responses.json` has 51 independent positive/negative cases.
`generate_responses.py --verified` selects it; the default still verifies the
original 47 v1 cases byte-for-byte. Wrong domain, inner V1 digest and changed
outer assessment references are rejected even with otherwise valid fields.

### Explicit reviewed-source admission v2

`POST /v2/homewalk/sources` and `POST /v2/homewalk/reviews` require the exact
`engram.homewalk-source-admission/v2` header and use the nine-entry composite
registry. Original v1 routes retain their five-entry ceiling. The additions
are BRIDGE-signed observed-identity declarations and observation measurements,
and HUMAN-signed predicate teaching. The fourth new payload, a canonical
identity-mapping effect, is never accepted from these caller routes. All still
require current scoped grants, immutable Actor identity and explicit active
source-policy permissions; a declaration is not verified native membership,
and a measurement is not a qualified model/frame/quality profile.

Cold retained-source readers select each Event's original complete schema
receipt, then check original integrity/source-policy receipts, indexed Event
fields, exact source bytes and current policy. Mixed five/nine-entry records
are supported without changing their original receipts or producer identity.
Exact retries never upgrade historical admission. Teaching remains separate
from identity review; source admission creates no Claims, mappings or Beliefs.
See `api/homewalk-sources-v2.openapi.yaml`. Native provenance, qualification,
reviewed effects and actual Homewalk consumer acceptance remain separate gates.

## Import-scoped native identity explanations

See the [draft native identity explanation contract](native-identity-explanation.md) for the
Inspector route, selected-import UI, server-installed MemoryRead startup settings,
response limits and remaining acceptance boundaries. This addition does not change
the historical proof or qualification status above.

Native identity startup also requires the separately pinned
`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE` /
`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256` descriptor, alongside the
pre-issued native MemoryRead subject/secret. It installs a keyless reader and
existing-only catalog; it does not change the receiving JSON or grant write
authority. The linked contract lists exact fields and limits. Focused results
through receipt24 are recorded in the task report; final gates remain pending.


## Import-scoped measurement explanations

The [native measurement explanation contract](native-measurement-explanation.md)
adds an explicitly configured source-time/uncertainty consumer beside identity
reads. Retained SERVICE measurements and conservative candidate reasons remain
separate from canonical observations. Original source selectors, exact times and
signed versus installed artifacts stay visible; missing uncertainty is not zero.

## Candidate-free HUMAN image teaching

The additive [image-teaching HTTP contract](../../../api/homewalk-image-teaching-v1.openapi.yaml)
and [canonical payload](../../../proto/engram/v1/homewalk_image_teaching.proto)
provide explicit OBJECT_INSTANCE + PLACE creation/selection and attributed
normal_location memory. [Receiving/v5](local-receiving.md#explicit-human-image-teaching)
and the [public Python client](native-import-client.md#human-image-teaching-client)
are separately selected. This is local draft implementation, not a released EMP
profile or joint LOOP-A/B acceptance; delivery evidence is in the
[task report](../../../docs/task-reports/E-05-homewalk-image-teaching-20260913.md).

The new HUMAN source triple is
`engram.homewalk.human.image.teaching.asserted`,
`type.googleapis.com/engram.v1.HomewalkHumanImageTeaching`, and
`homewalk-human-image-teaching-v1`. The one-entry registry and baseline 0019 are
explicit. Existing registries, signed sources, source policy and native profile
pins are not upgraded by admitting this payload.

After a source-only import is SOURCE_VERIFIED, a separately authenticated HUMAN
creates a new complete Event. Each endpoint explicitly chooses CREATE_DISTINCT
(name plus alias-valid interval) or SELECT_EXISTING (an exact already returned
canonical ID). CREATE_DISTINCT allocates Entity and sourced NAME alias IDs once;
even identical names produce distinct identities. Selection requires the exact
active visible OBJECT_INSTANCE or PLACE and installed Entity privacy scope.
Both choices carry no MODEL candidates, distributions or invented AR anchors.
Optional normalized raw-buffer image points are finite 2D HUMAN selections;
they supply no metric geometry, extent, clock accuracy or qualification.

The image is bound to an original signed source Event/reference ordinal within
that import, exact original message/header/pixel hashes and dimensions. The full
original selector is enforced before narrowing to exactly one RGB message.
The message must belong to the exact `/homewalk/v2/rgb` protobuf channel and
`homewalk.v2.topics.v1.RgbFrame` protobuf schema, with an APPLICABLE original
header. An RGB-shaped opaque payload on another channel is not a teaching image.
No nearest/first-frame substitution or duplicate match is allowed. The producer's
original unresolved confirmations remain unchanged supporting provenance; they
are never rewritten as this later HUMAN decision. Current 2271d48 installation,
exact original material, current source policy and consent still apply.

Consumption atomically creates/selects both endpoints, optional aliases, one
canonical HUMAN PROPOSED Claim and its complete DERIVED_FROM source relation,
then retains their immutable correlation under migration 0043. Claim world
validity preserves nanoseconds; NAME alias validity must explicitly fit the
existing microsecond owner. A finite prior in [0,1] is required, including zero.
No Belief is forced or source-import phase advanced. TEACHING_STORED is this
operation's state. Lost-response reconciliation repeats the same Event bytes and
import/Event pair, rechecking current permission and exact prior effects.

Fresh MemoryRead queries accept exactly one full name or canonical object ID.
Name matches retain multiple object IDs and all their bounded teachings, including
the original naming testimony; they do not choose a usual-location winner.
Every query reopens existing canonical state and original evidence under current
authorization and consent. Reads do not repair missing indexes or return a cached
prefix on failure. Responses distinguish HUMAN/PROPOSED testimony from physical
observation, preserve record/world times and original optional uncertainty, and
link the existing separately authorized source-evidence MCAP interface. The
returned container can include other messages permitted by the source selector;
the exact teaching image is identified by its hashes and original coordinates.

Receiver acceptance for this slice covers original producer RGB with separately
synthetic current authority, fresh installed signing/client operations, immutable
retry, cold restart, name query, exact evidence, missing/corrupt material and
public participant withdrawal. Qualification of an independently observed change,
identity correction/reversal composition and Homewalk-owned joint acceptance
remain separate unfinished work; the original campaign criteria are unchanged.

The [fresh memory tool commands](native-import-client.md#fresh-memory-tool-command)
expose these exact authorized reads to a new conversational consumer. The runner
injects credentials privately; the model supplies only query terms or returned
canonical references. Acceptance requires deterministic query/history and exact
evidence first, then an empty-conversation consumer whose answer cites those
fresh results. Repeat after restart and after denial: no denied facts may be
reused from prior output. Commands preserve the existing HUMAN/PROPOSED and
unqualified-observation boundary. Receiver tests, a fresh conversational run and
the Homewalk-owned joint LOOP-A/B run remain separately evidenced cases.
