# Local model binding (unreleased additive profile)

`engram.homewalk-model-binding/v1` is a local operator assertion, not a model
activation, performance/license verification, calibration or source capability.
See [the Draft RFC](../../../docs/rfcs/proposed-local-model-binding.md).

The canonical payload is `proto/engram/v1/homewalk_model_binding.proto`, pinned
by Draft descriptor 0012 and its validator manifest. Old `ModelManifest`, Event,
candidate, assessment and source-route contracts retain their original bytes
and meanings. This payload is not accepted on Homewalk HTTP source routes.

## Closed payload

`contract_version` is exact; `manifest` is the existing `ModelManifest`; the
proposing actor must be a UUIDv7 MODEL actor. The manifest requires UUIDv7
`model_id`, a canonical ASCII-graphic `ProposerVersion` of 1–256 bytes and an
exact 32-byte content hash. Only in this new profile that hash means SHA-256 of
exact Homewalk MODEL artifact bytes. A separate SHA-256 of the exact nested
manifest wire is retained in the binding index. Neither replaces the legacy
VLM model/projector artifact-set digest.

Capabilities are 1–12 known distinct ascending enum values and must include
CLAIM_PROPOSAL. Roles must equal `["proposer"]`. No learned belief writer or
action-authorizing role exists here. Modalities are 1–16 distinct ascending
ASCII-graphic tokens; privacy classes are distinct ascending nonzero known
values. Provider, serving protocol, license and artifact location are explicit
1–256 byte ASCII-graphic metadata assertions; `structured_output_supported`
must be true. This initial profile forbids all Struct and calibration fields.
No metadata location is fetched and no compliance claim follows from decoding.

Before protobuf decoding, the new two-level wire profile rejects unknown or
forbidden tags, counts each field and packed enum item (4096 maximum), bounds
metadata fields (256 bytes), and enforces the 1 MiB outer payload ceiling.
Known-message byte equality then rejects duplicates, nonminimal varints,
unknown values, implicit-default encodings and reordered fields. Rust and
Python run the same 17 independently generated synthetic vectors.

## Trusted local composition

`LocalModelBindingContext::decode_profile` accepts an operator-owned JSON file
with exactly `contract_version` (`engram.local-model-registrar/v1`),
`admission_scope` (`local-development-only`), UUIDv7 `tenant_id`, `site_id`,
`registrar_actor_id`, `registrar_actor_type` (`HUMAN` or `SERVICE`), exact bounded
`purpose` (never `*`) and canonical enum name `privacy_class`. At most 4096 bytes;
unknown fields fail. Its exact bytes are hash-pinned on first open. Even a
whitespace-only profile change requires an explicit future lifecycle design;
this local owner has no rotation fallback. No executable configuration or real
registrar/model identity is provisioned by this slice.

Only explicitly configured trusted Hub composition may call
`LocalModelBindingStore::open_local_candidate` and `register_exact`. A HUMAN
review grant or BRIDGE import grant does not confer registrar status. The
immutable Actor registry must match both configured registrar type and MODEL
proposer type. Registration Event signature/current policy/scope/privacy are
checked by existing owners. Registration has no robot identity, evidence or
causal-parent payload shortcuts. Event append and binding index share one
transaction; model/version identity cannot move across purposes. Exact retry
returns the original identity; new Event/content under that model/version fails
without partial Event/outbox/index effects.

`resolve(assessment_event_id)` and the internal caller-transaction seam read
retained assessment, batch and binding Events. They validate original exact
schema snapshots (five-entry source registry versus one-entry binding registry),
all original admission receipts, current persisted source policy, source
attribution and immutable Actor/index fields. No append occurs during reads.
Assessment model ID/version/actor and exact batch/candidate/MODEL-artifact
version/hash must agree. Returned `ModelProvenance` retains explicit input and
prompt hashes; it is not a permission or qualification receipt. Current
controller grants, producer correlations, evidence/consent, calibrated
confidence, identity and review remain import-owner checks before any Claim.

## Delivery limits

Migration 0032 adds scoped append-only registrar-profile and binding indexes;
the canonical Event store remains the manifest truth. Reads are fail-closed on
missing attribution, corrupt index/admission data or unavailable current policy.
No HTTP registration, production `PutModelManifest`, model promotion, calibration,
Homewalk runtime/Swift acceptance, Claim or Belief is implemented by this slice.
