# Native identity explanations in Inspector

Status: implementation documentation for the bounded E07 identity consumer. The
`engram.native-identity-explanation/draft-v1` representation is a local draft
contract, not a protocol release or native-platform qualification approval.

## Request and authorization

`GET /v1/homewalk/imports/{import_id}/identity` reads one retained import. The ID
must be a canonical lowercase, hyphenated RFC-variant UUIDv7. Query strings
(including an empty query), nonempty bodies and any `Content-Encoding` header
are rejected. The existing `X-Engram-Memory-Capability` header is checked before
semantic path or body parsing. An authenticated body has a two-second deadline;
the existing read owner has a separate 30-second deadline including mutex wait.

The server-installed MemoryRead subject and secret authorize the scoped read.
The HTTP capability, ownership operator and MemoryRead subject have distinct
roles. A request cannot install authority, choose another tenant/purpose, borrow
Import permission, or supply a measurement profile. Native source and current
consent checks remain in the existing owner, after explanation buffering and
before read completion. Reads do not normalize, repair or write canonical state.

Success and route errors use `Cache-Control: no-store` and
`Vary: X-Engram-Memory-Capability`. Missing/wrong capability returns 403
`ENGRAM_MEMORY_ACCESS_DENIED`; invalid input returns 400
`ENGRAM_INVALID_ARGUMENT`; an absent configured owner returns 503
`ENGRAM_NOT_CONFIGURED`. Owner failures use the existing Inspector error envelope
and mappings without disclosing protected source details or credentials.

## Response and presentation

| Field | Meaning |
| --- | --- |
| `contract_version` | `engram.native-identity-explanation/draft-v1` |
| `import_id` | Exact requested retained import UUID |
| `checked_at` | Trusted current database evaluation time: decimal-string `seconds`, integer `nanos`, and `rfc3339` |
| `canonical_observations_available` | Always `false` in this representation |
| `identity_checks` | At most 256 candidate checks; complete serialized response at most 1 MiB, otherwise refused |

Each check includes retained `candidate_id` and `external_identity_id`, plus
`status`: `CURRENT`, `UNAVAILABLE`, `NO_LONGER_CURRENT`, `REJECTED`, or
`UNRESOLVED`. `observed_entity_id`, `resolved_entity_id` and `hypothesis_id` are
nullable and populated only from the owner's current mapping proof. Their
absence is not replaced with guessed identifiers.

The Entities page has a selected-import explanation section. It does not infer
an association between an arbitrary selected Entity and an import. Lookalike or
unresolved candidates remain visible as unresolved; reversal must cease to
present the old mapping as current. A current mapping is not a qualified Belief,
a freshness judgment, an independent evidence root, or permission to act. No
observation digest, uncertainty value or historical world cut is fabricated.

## Local startup

Use the existing [Inspector startup instructions](../../../services/inspector-api/README.md)
and server-scoped `ENGRAM_DATABASE_URL`, `ENGRAM_TENANT_ID`, `ENGRAM_SITE_ID`,
`ENGRAM_ACTOR_ID`, `ENGRAM_PURPOSE`, and `ENGRAM_LOCAL_MEMORY_CAPABILITY` settings.
Native reads additionally require
`ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT` and
`ENGRAM_INSPECTOR_NATIVE_READ_SECRET`, plus
`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE` and
`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256`. Any of these four Inspector
settings opts in and requires the complete configuration; shared Hub settings
alone do not enable this reader. The subject is a canonical UUIDv7; the
secret is an already-issued MemoryRead capability header value. Startup never
issues that capability. Keep both values server-side; only the separate Inspector
HTTP capability belongs in its existing local client authentication flow.

The installation reuses these exact pinned file/hash pairs:

- `ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_FILE` / `ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256`
- `ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE` / `ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256`
- `ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_FILE` / `ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_SHA256`

See [local receiving](local-receiving.md) and [native installation](native-installation.md)
for their existing closed descriptor and provenance requirements. Inspector scope
must match the retained source profile. Native-only composition does not construct
a human-teaching store. With all four Inspector native settings absent, the native owner
remains off. Partial or invalid opt-in fails startup with a value-free message;
installation is bounded to 30 seconds. Do not copy secrets into URLs, reports or
handoff bundles. The configured loader and HTTP consumer passed a synthetic PostgreSQL test;
final gates and the non-UTF-8 partial-setting regression remain pending.

## Requirements and remaining proof

This advances campaign [E-07](../../../docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl)
scoped explanations and integrated [IP-M02](../../../docs/planning/2026-09-10-integrated-product/PRODUCT_SPEC.md)
current alternatives/mappings/reversal. The original campaign scheduling and
completion rules remain intact; the user assigned this bounded implementation.
Full E07 also requires typed world/history/diff queries, exact evidence openings,
source age, conflicts and snapshot semantics. This endpoint does not close those
requirements or real Homewalk/device acceptance. Observed checks, failures and
pending gates are recorded in the [task report](../../../docs/task-reports/E-07-identity-consumer-20260911.md).

## Retained review navigation

The separate nullable `review_hypothesis_id` is implemented in source. It names
an exact retained mapping only after the canonical mapping owner validates that
receipt with normalized evidence and returns a non-`UNAVAILABLE` result. It may
remain present for `UNRESOLVED`, `REJECTED` and `NO_LONGER_CURRENT`; it does not
make their mapping current. Missing owner/normalization and other unavailable
fallbacks return null. For `CURRENT`, it equals the current `hypothesis_id`.

The UI validates this distinction and links retained non-current reviews to the
existing independently capability-gated identity workflow. This navigation does
not select an Entity or fetch alternatives outside the source read transaction.
The actual unresolved consuming RED is retained; subsequent scoped PostgreSQL
checks passed for current, unresolved, rejected, lookalike and reversal cases.
These synthetic results do not establish real device acceptance.

## Separately pinned identity-reader descriptor

`ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE` names a bounded 64 KiB exact
JSON file pinned by its lowercase SHA256 setting. Its closed contract is
`engram.local-native-identity-reader/v1`; the existing receiving JSON is unchanged.
The canonical decoder is
[identity_read.rs](../../../services/hub/src/homewalk/startup/identity_read.rs).
Every field below is required; unknown fields are rejected.

| Fields | Meaning |
| --- | --- |
| `contract_version`, `source_profile_sha256` | Exact version and installed source-profile digest |
| `signer_actor_id`, `valid_from_seconds`, `valid_from_nanos`, `valid_until_seconds`, `valid_until_nanos` | Existing SERVICE identity and validity retained by current owner checks; no private signing key |
| `model_registrar_profile` | `{path, sha256}` pin to existing closed registrar profile, matching tenant/site/purpose/privacy |
| `privacy_pairs` | Explicit `{native, engram}` pairs, with canonical Engram enum names |
| `entity_privacy_scope` | Existing Entity privacy scope values |
| `merge_minimum_probability`, `merge_probability_tolerance` | Existing typed policy parameters; this read installation does not authorize or perform merges |
| `catalog_manifest`, `evidence_root` | Exact `{path, sha256}` local catalog manifest and absolute original evidence root |
| `mcap_limits` | All 14 positive finite limits below, with no caller overrides |

The MCAP limit ceilings are `max_file_bytes` 67,108,864; `max_record_bytes`
16,777,216; `max_chunks` 1,024; `max_decoded_chunk_bytes` 67,108,864;
`max_total_decoded_chunk_bytes` 268,435,456; `max_schema_records` 4,096;
`max_schema_bytes` 33,554,432; `max_channel_records` 4,096;
`max_message_records` 1,000,000; `max_message_bytes` 268,435,456;
`max_metadata_records` 4,096; `max_metadata_bytes` 33,554,432;
`max_string_bytes` 65,536; `max_attachment_records` 1,024.

Startup constructs a keyless mapping reader and attaches an existing-only MCAP
catalog. It does not register a model, index evidence or create normalization.
The catalog pins each locator's content, reopens original bytes, and requires an
exact existing Event-reference binding. Index/publication are refused; binding
verification uses a READ ONLY transaction. Other catalog reads use existing
SELECT/scoped-session operations. A monotonic native read-only mode refuses
import and human-teaching mutation entrypoints before staging or effects, even
after replacing its mapping owner. Existing signed writer construction remains.
